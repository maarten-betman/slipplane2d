# Command line

The program `slipplane` has five commands. From the repository, write
`cargo run --release --` in place of `slipplane`.

| Command | Does |
|---|---|
| `slipplane check <case.toml>` | reads and validates a case, computes nothing |
| `slipplane run <case.toml> [-o out] [--no-files]` | computes a case, prints the result and writes CSV files |
| `slipplane mc <case.toml> [-o out] [--no-files]` | Monte Carlo over the strength parameters, see [Monte Carlo](monte-carlo.md) |
| `slipplane coupled <settlement.toml> <coupling.toml> [-o out] [--no-files] [--check]` | stability on the states of an isotache1d settlement case, see [Coupled run](coupled.md) |
| `slipplane coupled-mc <settlement.toml> <coupling.toml> [-o out] [--no-files]` | Monte Carlo in which one realisation drives both models |

`-o` names the directory for the files (default `out`). `--no-files`
prints the result and writes nothing.

Two scripts draw the files. Both need matplotlib:

| Script | Draws |
|---|---|
| `python3 scripts/plot.py out [figure.png]` | the cross-section, the slip plane with its slices and the slip planes of the search |
| `python3 scripts/plot_stages.py out [figure.png]` | the factor of safety against time of a coupled run and its lowest stage |

## check and run refuse the same files

`check` and `run` refuse the same files, with the same message. A file
that is accepted can still end without a result: a circle above the ground,
or a search in which every circle is rejected. `run` reports that as
`slip plane rejected` or `no slip plane`, with the reason.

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

For Uplift-Van (`slipplane run examples/uplift.toml`):

```
Uplift-Van, search: 3240 slip planes, 249 without a result
factor of safety  1.064   (slides to the left)
left circle       centre (4.98, 3.00), radius 8.00
right circle      centre (8.22, 12.10), radius 17.10
horizontal part   at -5.00, 3.25 m long
body              x = -2.44 to 23.78, 60 slices
forces on the bars  left 160.7 kN/m at 1.67 m above the tangent line, right 145.0 kN/m at 1.33 m
note: the base angle was limited in 7 slices
warning: the slip plane lies on the bound of the search area (left centre y); a lower factor of safety may exist outside it
```

The forces on the bars are the effective forces between the middle part and the two circular parts. Notes follow when a bar force is a pull, or when the active force was put at an end of its bar.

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

An Uplift-Van run writes:

| File | Content |
| --- | --- |
| `result.csv` | One line: factor of safety, direction, the two centres, the tangent line and the two radii, the effective force and the pore water force on each bar, the height of the two effective forces above the tangent line, the two notes on the bars, number of slices (all, on the left circle, on the horizontal part) and of slices with a note, number of slip planes, and whether the slip plane lies on a bound of the search area |
| `slices.csv` | As for Bishop, with `part`: `left`, `middle` or `right` |
| `plane.csv` | The slip plane as the base points of its slices |
| `overview.csv` | Only for a search: every slip plane (centres and tangent line) with its factor of safety or the reason it has none |
| `polygons.csv`, `surface.csv`, `lines.csv` | As above |

A case with loads or forbidden lines also writes `loads.csv`: one line per load and per segment of a forbidden line, for the plot script. `sigma_v` and `u` in `slices.csv` include the stress and the excess pore pressure of the loads.

A case with more than one stage prints the summary of every stage and a table, and writes:

| File | Content |
| --- | --- |
| `stages.csv` | One line per stage: number, name, directory, factor of safety, direction, or the reason it has no result |
| `<number>_<name>/` | The files above for that stage; only the cross-section when the stage has no result. Draw one with `python3 scripts/plot.py out/6_traffic` |
