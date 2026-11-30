# Comparison with D-Stability

Scripts, cases and reference numbers for tier 3 of the validation plan (`docs/requirements.md`). The results and the differences are on the page `docs/validation/dstability.md`.

No file of D-Stability is in the repository. `stix/` holds what the scripts write or download and is ignored by git.

| File | What it is |
| --- | --- |
| `stix.py` | A case of slipplane2d as a `.stix` file and back, and the results in a computed `.stix` file, with Deltares GEOLib |
| `make_cases.py` | Writes the 17 comparison cases twice: `cases/*.toml` and `stix/*.stix` |
| `compare.py` | Runs slipplane2d on what a computed `.stix` file holds and prints the comparison |
| `fetch_public.py` | Downloads the computed files of GEOLib's test data into `stix/public/` |
| `cases/` | Our own comparison cases, written by `make_cases.py` |
| `public/` | The cases `compare.py` made from two public files, and `comparison.csv`, its table |

The scripts need Python 3.11 or newer and `pip install d-geolib` (written with 2.9.1, which read the files of D-Stability 2023.00 and 2025.01 here; whether your D-Stability opens what it writes is the first thing to check).

## Running our cases in D-Stability

```
cargo build --release
python3 validation/dstability/make_cases.py           # writes stix/*.stix
```

Open each file of `validation/dstability/stix/` in D-Stability, calculate all scenarios, and save it under the same name. Then:

```
python3 validation/dstability/compare.py validation/dstability/stix/*.stix --csv validation/dstability/own.csv
```

The table has one line per calculation: the factor of safety of D-Stability, ours on the slip plane D-Stability ended on, ours after our own search, and the largest and the median difference per slice. Commit `own.csv` (it names the D-Stability version of every file), not the `.stix` files.

A case with stages is written as one scenario per stage, each holding that stage and those before it: D-Stability computes the last stage of a scenario.

## Any other D-Stability file

```
python3 validation/dstability/compare.py project.stix --cases somewhere
```

compares every deterministic calculation in `project.stix` that has a result, and leaves the case files it made in `somewhere/`. `--without trees,reinforcements` leaves tree loads, geotextiles and nails out of the case instead of refusing the file.

## The public files

```
python3 validation/dstability/fetch_public.py
python3 validation/dstability/compare.py validation/dstability/stix/public/{Tutorial_v2024_1,example_1}.stix \
    --cases validation/dstability/public --csv validation/dstability/public/comparison.csv
```

rewrites `public/`. The files come from the test data of GEOLib (`https://github.com/Deltares/GEOLib`, `tests/test_data/dstability`): the tutorial of the D-Stability manual as saved by D-Stability 2025.01 (`Tutorial_v2024_1.stix`) and by 2023.00 (`Tutorial_v2023_1.stix`, the same numbers), and a small example saved by 2023.00 (`example_1.stix`). The test `crates/cli/tests/dstability.rs` holds `comparison.csv` against the program.

## The cases of `make_cases.py`

Factors of safety of slipplane2d; the column for D-Stability is empty until the files have been run.

| Case | What it compares | slipplane2d |
| --- | --- | --- |
| `bishop-dry` | one soil, cohesion and friction, no water | 2.365 |
| `bishop-water` | phreatic line through the slope, free water at the toe | 1.878 |
| `bishop-heads` | two reference lines, a high head in the sand | 1.337 |
| `bishop-shansep` | SHANSEP below the water, Mohr-Coulomb above, POP by a state point | 1.197 |
| `bishop-state-lines` | OCR from two state lines | 1.361 |
| `bishop-yield-stress` | a yield stress at a state point | 1.238 |
| `bishop-su-table` | undrained strength from a table | 1.180 |
| `bishop-load` | uniform load, spread, 30 % consolidated | 1.164 |
| `bishop-line-load` | line load, spread, 30 % consolidated | 1.123 |
| `bishop-stages` | three stages: the yield stress through a fill placed and consolidated | 0.794, 1.105 |
| `bishop-search` | the grid search | 1.127 |
| `bishop-ditch` | a circle that cuts off two bodies | 1.780 |
| `spencer-dry` | Spencer on four points, no water | 2.401 |
| `spencer-water` | the same with water: the water on the sides of the slices | 1.893 |
| `spencer-search` | the Spencer search | 2.073 |
| `uplift-van` | Uplift-Van on one slip plane | 1.256 |
| `uplift-van-search` | the Uplift-Van search | 1.077 |

## What does not go from one program to the other

`stix.py` refuses these with a message; it drops nothing in silence.

From a case to a `.stix` file:

- layers under a surface (`surface`, `[[layer]]`): write polygons
- `su` that grows with depth, two different Mohr-Coulomb sets in one soil, SHANSEP and a table with different `m` in one soil
- suction, entry and exit zones (which of zone A and B is which was not checked), a forbidden line of more than two points
- state lines without `extend = true`, a state point with a yield stress without `at_point = true`: D-Stability has only those meanings
- a degree of consolidation of a soil under its own weight
- the options of our own searches (seed, population, direction of sliding) and the slice width have no place in the file

From a `.stix` file to a case:

- tree loads, geotextiles and nails (or `--without`), earthquake, excavations and berms drawn as decorations
- state lines of different kinds in one stage
- zone A and zone B constraints, probabilistic and design-value calculations, a unit weight of water other than 9.81
- a layer inside another layer is kept: the layer around it is cut in two by a vertical line

Three things were learned about GEOLib 2.9.1: `add_soil_layer_consolidations` fails in any scenario but the first (the script adds the layer load directly), it has no argument for a yield stress in a state point (set afterwards), and a line load leans towards -x for a positive angle (from equations 9.1 and 9.2 of the manual; the case file leans towards +x).
