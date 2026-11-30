# Case file reference

A case is one TOML file: soils, geometry, water, state, settings, and either one slip circle or a search. `slipplane check` validates it, `slipplane run` computes it; the commands and the files they write are on the page [Command line](cli.md). The example `examples/embankment.toml` shows every part with comments; this page gives the rules.

Units are m, kPa and kN/m3. `x` is horizontal, elevations are positive upwards. A polyline is a list of `[x, elevation]` points with increasing x.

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
| `shansep` | `s`, `m` | \( s_u = S\,\sigma'_v\,(\sigma'_y / \sigma'_v)^m \) |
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
extend = false              # default; true holds the value of the outer lines above and below them
[[state.point]]             # a value for the whole polygon the point lies in
x = -30.0
y = -6.0
value = 10.0
# kind = "yield_stress"     # a kind of its own for this point
# at_point = true           # with a yield stress: it holds at the point, the polygon gets the POP that gives it
[[state.line]]              # values along a line, [x, value] points
line = [[-40.0, -1.0], [40.0, -1.0]]
value = [[-40.0, 15.0], [40.0, 15.0]]
# value_below = [[-40.0, 20.0], [40.0, 20.0]]   # the value just below the line, when it jumps there
```

Without `[state]`, and wherever no point or pair of lines gives a value, the soil is normally consolidated. The state is used by `shansep` and `su_table`.

| Key | Default | Meaning |
| --- | --- | --- |
| `extend` | `false` | Above the highest state line its value holds, below the lowest line its `value_below` (or its value). Without it there is no value outside the lines |
| `kind` in a point | that of `[state]` | POP in one polygon and a yield stress in another. State lines always have the kind of `[state]` |
| `at_point` in a point | `false` | Only with a yield stress: the value is the yield stress at the point itself, and the polygon gets the POP \( \text{value} - \sigma'_v \) of that point, not below zero. Without it the value is the yield stress in the whole polygon |
| `value_below` in a line | the `value` | The value just below the line. On the line and above it `value` holds |

`extend`, `at_point` and `value_below` are what D-Stability does with its state lines and state points; a case made from a D-Stability file has them (see [the comparison](../validation/dstability.md)).

## Settings

| Field | Default | Meaning |
| --- | --- | --- |
| `method` | `"bishop"` | `"bishop"` (circles), `"uplift_van"` (two circles with a horizontal part) or `"spencer"` (any slip plane) |
| `max_slice_width` | 0.5 | Largest slice width in m |
| `direction` | `"both"` | `"left"`, `"right"` or `"both"`; circles that slide the other way are skipped |
| `min_depth` | 0 | Slip planes whose highest slice is lower than this are skipped; 0 is no check |
| `min_length` | 0 | Slip planes shorter than this along their base are skipped; 0 is no check |
| `entry_zone` | none | `[x_min, x_max]`: the end of the slip plane on the active (high) side must lie in it |
| `exit_zone` | none | The same for the end on the passive side |
| `min_base_angle` | 0 | Spencer only: smallest angle in degrees between two slice bases next to each other (180 is straight); 0 is no check |
| `min_thrust_inside` | 0 | Spencer only: smallest share, 0 to 1, of the thrust line inside the body; 0 is no check |

!!! warning
    In a slope of soil without cohesion the lowest factor of safety belongs to a slip plane of no depth, with \( F = \tan\varphi / \tan\beta \) for a slope angle \( \beta \). A search then ends on a sliver at the surface. Give `min_depth` to look for the deeper circles; the example does so, and a test shows what happens without it.

## Loads, consolidation and forbidden lines

```toml
[[load]]                 # uniform load on the surface
x_start = -2.5
x_end = 2.5
q = 13.0                 # kPa
spread = 30.0            # degrees with the vertical, default 0
consolidation = { peat = 0.0, clay = 0.0 }   # per soil, in per cent; a soil that is not named: 100

[[line_load]]            # kN per metre, on the surface or in the soil
x = 0.0
y = 3.0
force = 50.0
angle = 0.0              # with the vertical, positive leans towards +x; default 0
spread = 30.0            # default 0
# consolidation = { ... } as for a load

[[consolidation]]        # the weight of soil `load` has consolidated for `degree` per cent in `soil`
load = "lift 1"
soil = "peat"
degree = 20.0

[[forbidden_line]]       # no slip plane may cross it; it may be vertical
points = [[9.0, 0.5], [9.0, -6.0]]
```

A load is a force on the slices it stands on, it raises the vertical stress below it over a width that grows with `spread`, and what a soil has not consolidated of it is excess pore pressure. See [loads and stages](../theory/loads-and-stages.md). Degrees of consolidation need `[water]`.

!!! note
    A line load without spread adds its stress in a column of 0.01 m, which no slice base meets in its middle: it then drives the slide but adds no stress. Give it a spread angle.

## Stages

```toml
[[stage]]
name = "lift 1 placed"
polygon = [{ soil = "lift 1", points = [[-10.0, 0.0], [10.0, 0.0], [7.0, 1.5], [-7.0, 1.5]] }]
consolidation = [
    { load = "lift 1", soil = "peat", degree = 20.0 },
    { load = "lift 1", soil = "clay", degree = 10.0 },
]

[[stage]]
name = "lift 1 consolidated"
consolidation = []
```

Without `[[stage]]` a case is one stage. With it, every stage is run with the same settings and the same slip circle, slip plane or search, and gives its own result.

A stage starts as a copy of the stage before it; the first as a copy of the top level of the file. What a stage gives replaces that part whole:

| Key in a stage | Replaces |
| --- | --- |
| `surface`, `layer` | the layers under a surface (give both) |
| `polygon` | all polygons |
| `water` | phreatic line and reference lines |
| `load`, `line_load`, `consolidation`, `forbidden_line` | that list; `[]` empties it |
| `state` | see below |

`[state]` is the exception: it belongs to the stage that gives it and is not copied to the next. Later stages remember it through the yield stress, which never drops below the yield stress an earlier stage had at the same place. Give POP or OCR in the stage whose stress they belong to, usually the first.

`name` is optional (`stage 1`, `stage 2`, ...), must be unique and has no slash or comma. A stage that ends without a slip plane is reported with its reason; the other stages are still run. `examples/stages.toml` is a complete case.

## Slip circle, slip plane or search

Exactly one of the six tables `[circle]`, `[plane]`, `[uplift_van]`, `[search]`, `[spencer_search]` and `[uplift_van_search]`. With Bishop: `[circle]` or `[search]`.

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

With `method = "uplift_van"`: one slip plane of two circles, or a search for it.

```toml
[uplift_van]
left = [-8.0, 4.0]      # centre of the left circle
right = [14.0, 12.0]    # centre of the right circle
tangent = -5.0          # level of the horizontal part
```

Both centres lie above the tangent line, and the right centre does not lie left of the left one.

```toml
[uplift_van_search]
left = { x = [-30.0, 15.0], y = [3.0, 20.0] }    # rectangle of the left centre
right = { x = [-5.0, 26.0], y = [5.0, 25.0] }    # rectangle of the right centre
tangent = [-7.0, -2.0]                           # band of the tangent line
seed = 1            # default 0
population = 40     # default 40
generations = 80    # default 80
```

A bound is `[min, max]`, or one number to fix the value. The search computes `population * (generations + 1)` slip planes; those with the right centre left of the left one have no result. See [Uplift-Van](../theory/uplift-van.md), also for the choice of the rectangle of the passive centre. `examples/uplift.toml` is a complete case.

## Monte Carlo

A soil can have a `variation` and the case a table `[monte_carlo]`. `run` and `check` ignore both, apart from checking them. They are described on the page [Monte Carlo](monte-carlo.md).
