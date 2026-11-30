# First run with the CLI

This page runs the example case from the command line and reads its
output. Build the program first: [Installation](installation.md).

## The case

`examples/embankment.toml` describes this cross-section:

| Part | Value |
|---|---|
| Ground level | 0 m, from x = -40 to 40 m |
| Peat | from the surface to -2 m on the left and -4 m on the right; SHANSEP below the water, Mohr-Coulomb above it |
| Clay | below the peat to -8 m; SHANSEP |
| Sand | -8 to -12 m; Mohr-Coulomb |
| Embankment | 3 m high, crest from x = -4 to 4 m, toes at x = -10 and 10 m |
| Water | phreatic level at -0.5 m |
| State | POP of 10 kPa in the peat and in the clay |
| Search | Bishop, 33 x 25 centres and 15 tangent lines, sliding to the right |

Every part of the file has a comment. The rules are on the page
[Case file reference](../guide/case-file.md).

## Check

`check` reads and validates the file without computing:

```
$ slipplane check examples/embankment.toml
examples/embankment.toml: ok (4 soils, 4 polygons, with water, a search of 12375 circles)
```

A file with a mistake is refused with a message that names the part. `run`
refuses the same files with the same message.

## Run

```
$ slipplane run examples/embankment.toml
Bishop, grid search: 12375 circles, 1584 without a result, grid extended 0 times
factor of safety  1.287   (slides to the right)
circle            centre (9.00, 5.50), radius 10.50, lowest point -5.00
body              x = -1.20 to 17.94, 42 slices
note: the base angle was limited in 1 slices
6 files written to out
```

| Line | Meaning |
|---|---|
| `grid search` | The number of circles tried, how many have no result (above the ground, too shallow, sliding the other way), and how often the grid was extended because the lowest value lay on its edge |
| `factor of safety` | Of the critical circle: available over mobilised shear strength |
| `circle` | Its centre, radius and lowest point. The lowest point is at -5 m, in the clay |
| `body` | Where the sliding body starts and ends on the surface, and its number of slices |
| `note` | What the method did to slices: here the base angle of one slice at the toe was limited, see [Bishop](../theory/bishop.md#two-limits) |

## Draw the result

```
$ python3 scripts/plot.py out embankment.png
```

![The example case with its critical circle and the centres of the search](../assets/figures/embankment.png)

The figure shows the soils, the phreatic line, the critical circle with
its slices, and the centres of the grid coloured by their lowest factor of
safety. The script needs matplotlib and reads the files in `out`.

## The files

`run` writes CSV files to the directory `out`, or to the directory given
with `-o`. `--no-files` writes nothing.

| File | Content |
|---|---|
| `result.csv` | One line: factor of safety, direction, the circle, the moments, counts |
| `slices.csv` | One line per slice: geometry, weight, stresses, strength, soil |
| `overview.csv` | Every circle of the search with its factor of safety, or the reason it has none |
| `polygons.csv`, `surface.csv`, `lines.csv` | The cross-section and the water lines, for the plot script |

First lines of `slices.csv` (shortened):

```
slice,x_left,x_right,base_left,base_right,top_mid,width,alpha_deg,weight,sigma_v,u,sigma_v_eff,sigma_n_eff,tau,soil,model,...
0,-1.198,-0.780,3.000,1.679,3,0.418,-72.44,4.968,11.888,0,11.888,4.636,2.954,fill,mohr_coulomb,...
1,-0.780,-0.362,1.679,0.746,3,0.418,-65.87,13.446,32.173,0,32.173,15.286,9.738,fill,mohr_coulomb,...
```

All columns are described on the page [Command line](../guide/cli.md#output-files).

## Other methods and more stages

| Command | Shows |
|---|---|
| `slipplane run examples/uplift.toml` | Uplift-Van with its search on a dike with a high head in the sand below it |
| `slipplane run validation/acads/3a.toml` | Spencer with a search for a slip plane along a weak layer |
| `slipplane run examples/stages.toml` | An embankment in two lifts as six stages |
| `slipplane coupled examples/coupled/settlement.toml examples/coupled/coupling.toml` | The factor of safety against time on an isotache1d settlement case |
| `slipplane mc examples/embankment.toml` | Monte Carlo over the strength parameters |

The page [Examples](../examples/index.md) shows the result of each.
