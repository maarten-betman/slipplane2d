# Coupled run

```
slipplane coupled <settlement.toml> <coupling.toml> [-o out] [--no-files] [--check]
```

A coupled run computes slope stability on the states of an isotache1d settlement case: one stage per time, on the settled geometry, with the pore pressure and the strength of that time. What it does is in [the theory page](../theory/coupling.md).

It takes two files:

- the settlement case, exactly as `isotache run` reads it (see the user guide of isotache1d);
- a coupling file with what the stability calculation needs on top: the fill, the strength of every soil, the search.

Geometry, water table, loads and time grid are not given twice. Soil names link the two files.

`--check` reads and checks both files without computing. It refuses the same files as a run, with the same message. `--no-files` prints the result and writes nothing.

## The example

`examples/coupled/` holds a settlement case and its coupling file: an embankment of 4 m in three lifts of 20 days on peat over soft clay, with drains.

```
slipplane coupled examples/coupled/settlement.toml examples/coupled/coupling.toml
python3 scripts/plot_stages.py out docs/assets/figures/coupled.png
```

```
coupled run: 45 verticals, 10 stages, Bishop, grid search
stage      t [day]  state                   F   F slices  settled [m]  circle (xc, yc, r)
    0       20.000  ramp_end            1.303      1.293        0.312  (12.00, 3.00, 7.00)
    1       60.000  time                1.879      1.861        0.757  (12.00, 4.00, 9.00)
    2      119.000  time                2.150      2.129        0.932  (12.00, 3.00, 8.00)
    3      140.000  ramp_end            1.165      1.156        1.168  (10.00, 5.00, 11.00)
    4      200.000  time                1.484      1.470        1.544  (10.00, 5.00, 11.00)
    5      299.000  time                1.673      1.658        1.710  (10.00, 4.00, 10.00)
    6      320.000  ramp_end            1.356      1.348        1.782  (9.00, 6.00, 13.00)
    7      400.000  time                1.516      1.507        1.961  (9.00, 6.00, 13.00)
    8     1000.000  time                1.725      1.712        2.146  (9.00, 6.00, 12.00)
    9    10000.000  time                1.938      1.921        2.323  (9.00, 6.00, 12.00)
lowest factor of safety 1.165 at t = 140.000 days
total vertical stress, stability minus settlement: at most 21.6 kPa (at x = 2.00, y = -9.95: 192.7 against 171.0)
```

![Factor of safety against time and the stage with the lowest value](../assets/figures/coupled.png)

The factor of safety is lowest when a lift is complete and rises while the soil consolidates. The second lift governs. The last line says that at the base of the clay under the crest the column of soil weighs 21.6 kPa more than the stress isotache1d computed there: the embankment is narrow against the depth, and isotache1d spreads its load.

A CLI test holds these numbers (`example_reproduces_its_regression_values`). Soil parameters are illustrative.

## The coupling file

### [fill]

Every load of the settlement case is drawn as this soil.

| Key | Unit | Rule |
| --- | --- | --- |
| `name` | | not empty, not the name of a soil of the settlement case |
| `gamma_unsat`, `gamma_sat` | kN/m3 | positive; equal to those of every load of the settlement case that has `fill` |
| `strength` | | a strength model, as in a [plain case file](case-file.md#soils) |
| `strength_above` | | optional, as in a plain case file |

### [[soil]]

One table per soil name of the settlement case. Unit weights come from the settlement case.

| Key | Rule |
| --- | --- |
| `name` | a soil of the settlement case; each name once; every soil of the settlement case must be there |
| `strength` | a strength model. A soil with `shansep` takes its effective stress and yield stress from the settlement run |
| `strength_above` | optional: the model at and above the water table |

### [coupling]

All keys are optional, and so is the table.

| Key | Unit | Default | Meaning |
| --- | --- | --- | --- |
| `times` | day | `output.times` of the settlement case | times of the stages that are asked for; not empty, zero or more. The run goes on to the last of them or to the end of the settlement case, whichever is later |
| `su_stress` | | `"settlement"` | effective stress in SHANSEP: `"settlement"` (of the settlement run) or `"slices"` (weight of the slice minus pore pressure) |
| `tau_ref` | day | `tau0` of the settlement case | reference time of `s` and `m`; positive |
| `max_spacing` | m | 2 | largest distance between two verticals; positive |
| `x_min`, `x_max` | m | the ends of the surface line | ends of the stability model; `x_min` below `x_max`, soil at both |
| `max_band` | m | 1 | a layer is cut into bands of at most this original thickness, each with its own unit weight; positive |
| `merge` | - | 0.005 | pieces of a band are drawn as one polygon while their compression ratios differ less than this; zero or more |

Stages at the end of every ramp and after every load that is placed at once are added to `times`.

### [settings] and the search

As in a [plain case file](case-file.md#settings). A coupled run needs a search, and the same search is used for all stages:

| `settings.method` | Search |
| --- | --- |
| `"bishop"` (default) | `[search]`, the grid of centres and tangent lines |
| `"uplift_van"` | `[uplift_van_search]` |
| `"spencer"` | `[spencer_search]` |

The search areas are in coordinates that do not settle. Give them room for the settlement of the last stage. `entry_zone` and `exit_zone` of `[settings]` work as in a plain case.

### [[load]], [[line_load]] and [[forbidden_line]]

Loads that are not in the settlement case, such as traffic, and lines no slip plane may cross. They act on every stage and do not settle the soil.

```toml
[[load]]
x_start = -2.0
x_end = 2.0
q = 13.0
spread = 30.0
consolidation = { peat = 0.0, clay = 0.0 }   # per soil of the settlement case, or the fill

[[line_load]]            # on the settled surface at x: no y
x = 0.0
force = 50.0

[[forbidden_line]]
points = [[9.0, 0.5], [9.0, -6.0]]
```

The keys are those of a [plain case](case-file.md#loads-consolidation-and-forbidden-lines), except that a line load has no `y`. In a soil that is not consolidated under a load, the stress of the load is added to the pore pressure of the settlement run. With `su_stress = "settlement"` the undrained strength does not depend on the stress of the slices, so the degree matters for drained soil and for `su_stress = "slices"` only.

### Monte Carlo

```
slipplane coupled-mc <settlement.toml> <coupling.toml> [-o out] [--no-files]
```

One realisation drives both models. The settlement parameters vary as the settlement case says (`variation = { kv, kh, b, c, pop }` in its soils), the strength parameters as the coupling file says:

```toml
[[soil]]
name = "clay"
strength = { model = "shansep", s = 0.25, m = 0.80 }
variation = { s = 0.15 }      # c, phi, s, m, su; also in [fill]

[monte_carlo]
realisations = 200   # default 1000
seed = 1
search = false       # true: a search in every realisation
```

`pop` is not a key here: the POP varies in the settlement case. `realisations` and `seed` of the coupling file hold for both models; those of the settlement case are not used. The command prints one line per stage with the factor of safety of the mean run, P5, P50, P95, the mean and the share below 1, and writes `montecarlo.csv` and `realisations.csv`. Every realisation runs the settlement model once, so count on a second per realisation and per core for a case like the example. See [Monte Carlo](../theory/montecarlo.md).

### In the settlement case

- `settings.submergence = true` makes the two models agree on the weight of fill that has gone under water.
- `settings.yield_stress` chooses the yield stress that SHANSEP uses: `"max-stress"` or `"isotache"`. Strength gain by creep at constant stress needs `"isotache"`.
- `output.xs` is not used: the coupling chooses the verticals. `output.times` gives the times when `coupling.times` is not given.
- `shansep` on a soil of the settlement case is not used either. The strength parameters of a coupled run are those of the coupling file.

## Output files

`stages.csv` has one line per stage:

| Column | Meaning |
| --- | --- |
| `stage` | number of the stage, from 0, in order of time |
| `t_day` | time of the state |
| `state` | `time` (a time asked for), `ramp_end` or `after_load` |
| `load_step_day` | for the last two: the time the load was complete or was placed |
| `factor_of_safety` | lowest factor of safety of the stage; empty when no circle of the grid could be computed |
| `xc`, `yc`, `r` | its circle; empty for Uplift-Van and Spencer, whose slip plane is in the files of the stage |
| `factor_of_safety_other` | factor of safety of that slip plane with the other choice of `su_stress` |
| `on_edge` | the lowest value lies on the edge of the grid |
| `max_settlement_m`, `x_max_settlement` | largest settlement of the original surface and where |
| `stress_difference_kPa`, `x_stress`, `y_stress` | largest difference in total vertical stress, stability minus settlement, at the cells of the settlement run, and where |

Per stage there is a directory `stage_<n>` with the [files of a plain run](case-file.md#output-files), so `python3 scripts/plot.py out/stage_3` draws that stage, and `strength_routes.csv`: per slice of the critical circle the strength with both choices of `su_stress`. A stage without a slip circle has the files of its cross-section only.

`scripts/plot_stages.py out` draws the factor of safety against time and the stage with the lowest value.
