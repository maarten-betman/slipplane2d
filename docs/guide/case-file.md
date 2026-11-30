# Case file and command line

A case is one TOML file: soils, geometry, water, state, settings, and either one slip circle or a search. `slipplane check` validates it, `slipplane run` computes it. The example `examples/embankment.toml` shows every part with comments; this page gives the rules.

Units are m, kPa and kN/m3. `x` is horizontal, elevations are positive upwards. A polyline is a list of `[x, elevation]` points with increasing x.

## Commands

```
slipplane check <case.toml>                  # read and validate, compute nothing
slipplane run <case.toml> [-o out] [--no-files]
python3 scripts/plot.py out [figure.png]     # draw the result (needs matplotlib)
```

From the repository the first two are `cargo run --release -- check ...` and `cargo run --release -- run ...`.

`check` and `run` refuse the same files, with the same message. A file that is accepted can still end without a result: a circle above the ground, or a search in which every circle is rejected. That is reported by `run` as `slip plane rejected` or `no slip plane`, with the reason.

A coupled run on an isotache1d settlement case, `slipplane coupled`, has [its own page](coupled.md).

## The example

![The example case: embankment on peat and clay, critical circle and the centres of the search](../assets/figures/embankment.png)

`slipplane run examples/embankment.toml` gives a factor of safety of 1.287 for a circle with centre (9.0, 5.5) and radius 10.5, out of 12 375 circles. The figure is drawn by `scripts/plot.py` from the files of that run.

## Soils

```toml
[[soil]]
name = "clay"
gamma_unsat = 15.0      # above the phreatic line
gamma_sat = 15.0        # below it
strength = { model = "shansep", s = 0.25, m = 0.80 }
strength_above = { model = "mohr_coulomb", c = 2.0, phi = 20.0 }   # optional
```

| `model` | Fields | Strength |
| --- | --- | --- |
| `mohr_coulomb` | `c`, `phi` (degrees), optional `psi` (default `phi`) | Drained, see [Strength](../theory/strength.md) |
| `shansep` | `s`, `m` | `s * sigma_v' * (sigma_y' / sigma_v')^m` |
| `su_table` | `table` as `[sigma_v', su]` points, optional `m` (default 1) | Table at the yield stress, scaled over `m` |
| `su` | `su`, optional `y_ref` (default 0) and `increase` (default 0, kPa per metre below `y_ref`) | Given directly |

`strength_above` applies where the base of a slice lies at or above the phreatic line, and everywhere in a case without water.

## Geometry

Two forms, which can be combined:

- **Layers under a surface**, as in an isotache1d case file: `surface` and `[[layer]]` blocks from top to bottom, each with a `soil` and the polyline of its `base`. A base is constant beyond the ends of its polyline, and a layer may pinch out.
- **Polygons**: `[[polygon]]` blocks with a `soil` and `points`. The first point is not repeated and the direction does not matter.

The example uses layers for the subsoil and one polygon for the fill. All polygons together must fill the cross-section without overlap and without gaps; see [Geometry](../theory/geometry.md) for the rules and the messages.

## Water

```toml
[water]
phreatic_level = -0.5                         # or: phreatic = [[x, y], ...]
suction = false                               # optional
[[water.reference_line]]                      # optional, from the top down
line = [[-40.0, -8.0], [40.0, -8.0]]
head = [[-40.0, 0.5], [40.0, 0.5]]            # or head_above and head_below
```

Without `[water]` there is no pore pressure and all soil has its unsaturated weight. The phreatic line, every reference line and every head line must span the whole model; a shorter line is refused when the file is read. How the pore pressure follows from the lines is on the [Water](../theory/water.md) page.

## State

```toml
[state]
kind = "pop"                # "pop", "ocr" or "yield_stress"
[[state.point]]             # a value for the whole polygon the point lies in
x = -30.0
y = -6.0
value = 10.0
[[state.line]]              # values along a line, [x, value] points
line = [[-40.0, -1.0], [40.0, -1.0]]
value = [[-40.0, 15.0], [40.0, 15.0]]
```

Without `[state]`, and wherever no point or pair of lines gives a value, the soil is normally consolidated. The state is used by `shansep` and `su_table`.

## Settings

| Field | Default | Meaning |
| --- | --- | --- |
| `method` | `"bishop"` | `"bishop"` (circles) or `"spencer"` (any slip plane) |
| `max_slice_width` | 0.5 | Largest slice width in m |
| `direction` | `"both"` | `"left"`, `"right"` or `"both"`; circles that slide the other way are skipped |
| `min_depth` | 0 | Slip planes whose highest slice is lower than this are skipped; 0 is no check |
| `min_length` | 0 | Slip planes shorter than this along their base are skipped; 0 is no check |

!!! warning
    In a slope of soil without cohesion the lowest factor of safety belongs to a slip plane of no depth, with `F = tan(phi) / tan(slope)`. A search then ends on a sliver at the surface. Give `min_depth` to look for the deeper circles; the example does so, and a test shows what happens without it.

## Slip circle, slip plane or search

Exactly one of the four tables `[circle]`, `[plane]`, `[search]` and `[spencer_search]`. With Bishop: `[circle]` or `[search]`.

```toml
[circle]
xc = 10.0
yc = 8.0
r = 12.0
```

```toml
[search]
xc = { min = 4.0, max = 20.0, n = 33 }
yc = { min = 3.5, max = 15.5, n = 25 }
tangent = { min = -8.0, max = -1.0, n = 15 }   # elevations of the tangent lines
move_grid = true                               # default
```

A range is `{ min, max, n }` or one number. Every combination of a centre and a tangent line is one circle. See [Bishop](../theory/bishop.md) for the search and for what the moving grid does and does not do.

With `method = "spencer"`: `[circle]`, or one slip plane through given points, or a search for the slip plane.

```toml
[plane]
points = [[41.85, 27.75], [44.0, 26.5], [63.5, 27.0], [73.31, 40.0]]
```

The points go from left to right, at least two, and the first and the last lie on the surface.

```toml
[spencer_search]
seed = 1            # default 0; the same seed gives the same search
population = 40     # default 40, at least 4
generations = 60    # default 80, at least 1

[[spencer_search.point]]    # entry: on the surface, x between 30 and 43
from = [30.0, 27.75]
to = [43.0, 27.75]

[[spencer_search.point]]    # a point of the slip plane: on the line from `from` to `to`
from = [36.0, 26.51]
to = [50.0, 26.51]

[[spencer_search.point]]    # exit: on the surface again
from = [62.0, 40.0]
to = [83.0, 40.0]
```

One `[[spencer_search.point]]` per point of the slip plane, from left to right, at least two. The first and the last point lie on the surface, so only the x of their `from` and `to` counts. The search computes `population * (generations + 1)` slip planes. See [Spencer](../theory/spencer.md). `validation/acads/3a.toml` and `3b.toml` are complete cases.

## What `run` prints

```
Bishop, grid search: 12375 circles, 1584 without a result, grid extended 0 times
factor of safety  1.287   (slides to the right)
circle            centre (9.00, 5.50), radius 10.50, lowest point -5.00
body              x = -1.20 to 17.94, 42 slices
note: the base angle was limited in 1 slices
```

Notes follow when the base angle was limited or tension was cut off in some slices, and a warning when the lowest factor of safety lies on the edge of the grid.

For Spencer (`slipplane run validation/acads/3b.toml`):

```
Spencer, one slip plane
factor of safety  1.278   (slides to the left)
interslice forces inclined at 10.7 degrees
slip plane        (41.85, 27.75) (44.00, 26.50) (63.50, 27.00) (73.31, 40.00)
body              x = 41.85 to 73.31, 128 slices
note: tension was cut off in 4 slices (shear strength is the cohesion alone there)
note: the thrust line lies outside the body at 15 of 127 slice boundaries
```

A search adds a warning when a point of the slip plane lies at an end of its search line.

## Output files

All are CSV with a header line, written to the directory of `-o` (default `out`).

| File | Content |
| --- | --- |
| `result.csv` | One line: factor of safety, direction, circle, driving and resisting moment, number of slices and of slices with a note, number of circles, grid moves, and whether the minimum lies on an edge |
| `slices.csv` | Per slice: position, base, width, base angle, weight, total and effective vertical stress, pore pressure, effective normal stress, shear strength, soil, model, `c`, `tan_phi`, yield stress, and the two notes |
| `overview.csv` | Only for a search: every circle with its factor of safety, or the reason it has none |
| `polygons.csv`, `surface.csv`, `lines.csv` | The cross-section and the water lines, for the plot script |

A Spencer run has no circle and writes these instead:

| File | Content |
| --- | --- |
| `result.csv` | One line: factor of safety, direction, inclination of the interslice forces in degrees, number of slices and of slices without tension, what is left of the two equilibrium conditions, number of slip planes, and whether a point lies at an end of its search line |
| `slices.csv` | As for Bishop without the base angle note, and with the horizontal interslice force on the left and the right side (`e_left`, `e_right`) and the part of it that is water (`water_left`, `water_right`) |
| `plane.csv` | The points of the slip plane |
| `thrust.csv` | The thrust line |
| `overview.csv` | Only for a search: every slip plane, one line per point, with its factor of safety or the reason it has none |
| `polygons.csv`, `surface.csv`, `lines.csv` | As above |
