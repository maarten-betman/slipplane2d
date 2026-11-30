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
| `method` | `"bishop"` | The only method so far |
| `max_slice_width` | 0.5 | Largest slice width in m |
| `direction` | `"both"` | `"left"`, `"right"` or `"both"`; circles that slide the other way are skipped |
| `min_depth` | 0 | Slip planes whose highest slice is lower than this are skipped; 0 is no check |
| `min_length` | 0 | Slip planes shorter than this along their base are skipped; 0 is no check |

!!! warning
    In a slope of soil without cohesion the lowest factor of safety belongs to a slip plane of no depth, with `F = tan(phi) / tan(slope)`. A search then ends on a sliver at the surface. Give `min_depth` to look for the deeper circles; the example does so, and a test shows what happens without it.

## Slip circle or search

Exactly one of the two:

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

## What `run` prints

```
Bishop, grid search: 12375 circles, 1584 without a result, grid extended 0 times
factor of safety  1.287   (slides to the right)
circle            centre (9.00, 5.50), radius 10.50, lowest point -5.00
body              x = -1.20 to 17.94, 42 slices
note: the base angle was limited in 1 slices
```

Notes follow when the base angle was limited or tension was cut off in some slices, and a warning when the lowest factor of safety lies on the edge of the grid.

## Output files

All are CSV with a header line, written to the directory of `-o` (default `out`).

| File | Content |
| --- | --- |
| `result.csv` | One line: factor of safety, direction, circle, driving and resisting moment, number of slices and of slices with a note, number of circles, grid moves, and whether the minimum lies on an edge |
| `slices.csv` | Per slice: position, base, width, base angle, weight, total and effective vertical stress, pore pressure, effective normal stress, shear strength, soil, model, `c`, `tan_phi`, yield stress, and the two notes |
| `overview.csv` | Only for a search: every circle with its factor of safety, or the reason it has none |
| `polygons.csv`, `surface.csv`, `lines.csv` | The cross-section and the water lines, for the plot script |
