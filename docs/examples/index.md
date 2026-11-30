# Examples

The repository ships worked examples in the directory `examples/`. Each is
a case file that runs as it is and has a comment at every part. Soil
parameters are illustrative, not site data.

| Example | Shows | Factor of safety |
|---|---|---|
| `embankment.toml` | Bishop with a grid search on an embankment on peat and clay | 1.287 |
| `uplift.toml` | Uplift-Van with its search on a dike with a high head in the sand below | 1.064 |
| `stages.toml` | An embankment in two lifts as six stages, with degrees of consolidation and a traffic load | 1.000 to 1.559 |
| `coupled/` | The factor of safety against time on an isotache1d settlement case | lowest 1.165 |
| `staged-construction/` | Settlement, strength gain and stability of an embankment in three lifts, with and without waiting periods | lowest 1.105; 0.985 without waiting |
| `marine-reclamation/` | A reclamation on a seabed at -7 m CD: fill sprayed in water, drains up to the toe of the final slope, a surcharge, and the slope trimmed to 1:3 | lowest 1.186; 1.544 after trimming, 0.484 with drains to the crest only; 0.22 m of settlement in 50 years |
| `stability.ipynb` | A notebook tour of the Python package on these cases | |

A case with Spencer is `validation/acads/3a.toml`, see
[Spencer](../theory/spencer.md).

## Embankment on peat and clay

```
slipplane run examples/embankment.toml
python3 scripts/plot.py out embankment.png
```

![The example case with its critical circle and the centres of the search](../assets/figures/embankment.png)

An embankment of 3 m on peat over soft clay over sand. The peat and the
clay are undrained (SHANSEP) with a POP of 10 kPa; the peat above the
water and the fill are drained. The search computes 12 375 circles that
slide to the right, where the peat is thicker. The critical circle touches
-5 m, in the clay, with a factor of safety of 1.287.
[First run with the CLI](../getting-started/quickstart.md) reads the
output line by line.

![Lowest factor of safety per centre of the grid](../assets/figures/bishop_overview.png)

The second figure shows the lowest factor of safety of every centre of the
grid. The minimum lies inside the grid, so the search did not end on a
bound.

`slipplane mc examples/embankment.toml` varies the strength ratio and the
POP of the peat and the clay: P5 1.082, P50 1.281 and P95 1.522, see
[Monte Carlo](../guide/monte-carlo.md).

## Dike with uplift

```
slipplane run examples/uplift.toml
```

![The uplift example with the slip plane of Uplift-Van](../assets/figures/uplift.png)

A dike on 2 m of crust and 3 m of soft clay over sand, with the river at
+4 m. The head in the sand is +2.5 m at the toe, which leaves 1.4 kPa of
effective stress at the base of the clay there. The slip plane of
Uplift-Van follows the base of the clay over 3.3 m and gives 1.064. A grid
search with Bishop on the same case gives 1.119.

![Stresses along the slip plane of the uplift example](../assets/figures/theory_stresses.png)

The effective stress, and with it the strength, is nearly zero where the
slip plane runs along the base of the clay. See
[Uplift-Van](../theory/uplift-van.md).

## Embankment in two lifts

```
slipplane run examples/stages.toml
python3 scripts/plot.py out/6_traffic stages.png
```

![Factor of safety of the stages of the staged example](../assets/figures/stages_fs.png)

| Stage | Factor of safety |
|---|---|
| before | 25.9 (nearly level ground) |
| lift 1 placed (peat 20 %, clay 10 % consolidated) | 1.064 |
| lift 1 consolidated | 1.559 |
| lift 2 placed (peat 50 %, clay 30 %) | 1.000 |
| lift 2 consolidated | 1.165 |
| traffic, 13 kPa, not consolidated | 1.004 |

Every lift lowers the factor of safety and consolidation raises it. The
strength gained under the first lift is carried to the later stages
through the yield stress.

![The last stage of the staged example: traffic load on the embankment](../assets/figures/stages.png)

See [Loads, consolidation and stages](../theory/loads-and-stages.md).

## Coupled with a settlement calculation

```
slipplane coupled examples/coupled/settlement.toml examples/coupled/coupling.toml
python3 scripts/plot_stages.py out coupled.png
```

![Factor of safety against time and the stage with the lowest value](../assets/figures/coupled.png)

An embankment of 4 m in three lifts of 20 days on peat over soft clay, with
drains. isotache1d computes the settlement; every stage of the stability
model has the settled geometry, the pore pressure and the strength of its
time. The factor of safety is lowest when a lift is complete: 1.303, 1.165
and 1.356. At 10 000 days it is 1.938 with 2.32 m of settlement. See
[Coupled run with isotache1d](../guide/coupled.md).

![P5 to P95 of the factor of safety against time](../assets/figures/coupled_mc.png)

`slipplane coupled-mc` on the same two files draws the settlement and the
strength parameters together: at day 140 the factor of safety has a P5 of
0.926 and a P95 of 1.367.

## Staged construction

```
python3 examples/staged-construction/run.py
```

![Fill height, settlement, excess pore pressure and factor of safety against time, with and without waiting periods](../assets/figures/staged_construction.png)

An embankment of 5 m, built as a working platform, drains and three
lifts, computed with both models: the
settlement, the strength gain under the embankment and the factor of
safety, with waiting periods between the lifts and without.
[Read more](staged-construction.md).

## Marine reclamation

```
python3 examples/marine-reclamation/run.py
```

![Settled cross-sections of the reclamation with their critical circles](../assets/figures/marine_reclamation_section.png)

A reclamation on soft marine clay with the seabed 7 m under water: fill
sprayed in layers of 0.5 m, a platform at +1 m CD, drains up to the toe
of the final slope, a surcharge, and the slope trimmed from 1:8 to 1:3.
The thickness of the fill makes up for the settlement, and the
surcharge and the drains keep the settlement after hand-over below
0.30 m in 50 years.
[Read more](marine-reclamation.md).
