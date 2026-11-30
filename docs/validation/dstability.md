# D-Stability

Tier 3 of the validation plan: the same case in D-Stability and here, compared on three levels. Per slice the stresses and the strength on one slip plane, the factor of safety on that slip plane, and the factor of safety after a search. Accepted: 0.5 % per slice, 0.005 on a slip plane, 0.01 after a search, or the difference explained.

The numbers on this page are written by `validation/dstability/compare.py` into `validation/dstability/public/comparison.csv`; the test `crates/cli/tests/dstability.rs` holds them. How to run it, and how to run more cases, is in `validation/dstability/README.md`.

## What was compared

Computed D-Stability files that are public: the test data of Deltares GEOLib. `compare.py` turns each calculation in such a file into a case file, and runs it.

| File | Saved by | What it is |
| --- | --- | --- |
| `Tutorial_v2024_1.stix` | D-Stability 2025.01 | The tutorial of the manual: a dike of clay with a core, on clay and peat over sand. Daily conditions, then high water with a traffic load that the clay has consolidated 10 % under, a high head in the sand and a reference line above it. SHANSEP below the water, POP and a yield stress in state points, POP on state lines with a jump |
| `Tutorial_v2023_1.stix` | D-Stability 2023.00 | The same, three of the calculations; the same numbers to four decimals |
| `example_1.stix` | D-Stability 2023.00 | A bank of one soil, Mohr-Coulomb with a dilatancy angle of zero above the water |

The 17 cases of our own (`validation/dstability/cases/`) wait for a run in D-Stability; see below.

## Results

Factor of safety in the last stage. "On its slip plane" is ours on the slip plane D-Stability ended on, with slices of 0.05 m.

| File | Calculation | D-Stability | On its slip plane | Difference | Our search | Difference |
| --- | --- | --- | --- | --- | --- | --- |
| Tutorial | Bishop, one circle | 1.2851 | 1.2847 | -0.0004 | | |
| Tutorial | Bishop, grid search | 1.0043 | 1.0036 | -0.0007 | 1.0038 | -0.0005 |
| Tutorial | Spencer, one slip plane | 1.7606 | 1.7312 | -0.0294 | | |
| Tutorial | Spencer, search | 1.0849 | 1.0787 | -0.0062 | 1.0638 | -0.0211 |
| example_1 | Bishop, grid search (two scenarios) | 1.5336 | 1.5279 | -0.0056 | 1.5291 | -0.0044 |
| example_1 | Bishop, one circle | 1.5415 | 1.5350 | -0.0064 | | |

Per slice on the slip plane of D-Stability, the largest difference along the slip plane as a share of the largest value there (and the median). Our value is the mean of our slices over the slice of D-Stability.

| Calculation | Total stress | Pore pressure | Effective stress | Yield stress | `su` |
| --- | --- | --- | --- | --- | --- |
| Tutorial, Bishop, one circle | 0.16 % (0.01) | 0.13 % (0.02) | 0.22 % (0.01) | 0.19 % (0.00) | 0.16 % (0.01) |
| Tutorial, Bishop, grid search | 0.21 % (0.03) | 0.17 % (0.04) | 0.36 % (0.02) | 0.19 % (0.02) | 0.21 % (0.02) |
| Tutorial, Spencer, one slip plane | 0.02 % (0.00) | 0.04 % (0.00) | 0.08 % (0.00) | 0.59 % (0.00) | 0.47 % (0.00) |
| Tutorial, Spencer, search | 0.03 % (0.00) | 0.03 % (0.00) | 0.03 % (0.00) | 0.13 % (0.00) | 0.16 % (0.00) |
| example_1, Bishop, one circle | 2.27 % (0.12) | | 2.27 % (0.12) | | |

## What this shows

**Bishop is accepted on the tutorial.** On the circle of D-Stability the factor of safety differs 0.0004 and 0.0007, after our own grid search 0.0005, and no slice differs more than 0.36 %. The high water stage has most of what a case can have: two stages, a load with a degree of consolidation, a head in the sand, state points and state lines, undrained and drained strength. So these agree with D-Stability 2025.01: weights and stresses, pore pressure from heads, the excess pore pressure of a load, the yield stress carried from one stage to the next, SHANSEP.

**Spencer differs, by the forces between the slices.** The stresses and the strength per slice agree as for Bishop (one slice of 0.6 %), so the difference is in the method. D-Stability writes one inclination for the whole force between two slices, water included (4.3 degrees on the fixed slip plane, forces up to 950 kN/m). Here the water pressure on the side of a slice is horizontal and the inclination holds for the effective force (15.0 degrees on the same slip plane); see [Spencer](../theory/spencer.md) for why. On these two slip planes, with the river against the dike, that gives 0.006 and 0.029 less than D-Stability. Our own search ends 0.021 below the slip plane D-Stability found, so it is not above it. This is recorded and not tuned away. The cases `spencer-dry` and `spencer-water` are there to confirm it: without water the two programs should agree.

**example_1 differs by its slices.** That file was computed with slices of about 1 m, 17 on its circle. With slices of 0.05 m we are 0.006 below it; with slices of 1 m we give 1.5422 against 1.5415. A test shows both. The differences per slice are those of a mean over 1 m of a curved base.

## What had to change to run the tutorial

Three things in a D-Stability file had no place in a case file. They are now options, off by default (see [the case file](../guide/case-file.md)):

- A state line has a value above and one below it (`value_below`), and the value of the highest line holds above it and that of the lowest below it (`extend = true`).
- State points of different kinds in one stage (`kind` in a point).
- A yield stress in a state point holds at the point; its layer gets the POP that gives it there (`at_point = true`). Without it, the yield stress is the value in the whole polygon. This is what made the first comparison of the tutorial's Bishop circle come out 0.015 too low.

Also learned: a layer may lie inside another one in D-Stability (the core of the dike); `stix.py` cuts the layer around it in two.

## Open

- **Uplift-Van has no comparison yet.** The tutorial has it only with design values and as a probabilistic run, and `ResultExample.stix` of the same test data, which has one, holds state lines of different kinds, a tree, a geotextile and a nail. The cases `uplift-van` and `uplift-van-search` are ready to be run. The same holds for the search that puts the passive centre on its lower bound (see [Uplift-Van](../theory/uplift-van.md)).
- **A circle that cuts off two bodies** (`bishop-ditch`): we take the lowest factor of safety, D-Stability the largest body. Not compared yet.
- The table of the 17 cases of our own in `validation/dstability/README.md` has our numbers only.
- The resisting moment of the end sections for undrained soil (manual 7.3.2.2) is not built, and the comparison does not need it: Bishop agrees on the undrained soil of the tutorial without it.
- State points and state lines in one stage agree on the tutorial, where a slip plane does not pass a layer with a state point next to a state line; the interpolation to zero that the manual warns for was not met.
