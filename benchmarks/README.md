# Benchmarks

Results of the package against published problems and against independent calculations, and what could not be reproduced. The tests are in `crates/core/tests/`; a number here is asserted by a test with the tolerance given.

## Independent calculations

`validation/bishop-reference/reference.py` computes reference values in pure Python, without the slices of the package: thin vertical strips with the exact arc as base. `reference.csv` holds its output.

| Case | Reference | Package | Test |
| --- | --- | --- | --- |
| `phi = 0`, vertical cut: stability number `gamma H F / su` | 3.8313 | 3.843 (grid of 1 m, 0.25 m slices) | `taylor_stability_numbers` |
| `phi = 0`, 75 degrees | 4.5645 | 4.573 | same |
| `phi = 0`, 60 degrees | 5.2474 | 5.251 | same |
| `phi = 0`, 30 degrees, firm base 5 m below the toe of a 10 m slope | 6.1065 | 6.110 | same |
| Drained slope with a phreatic line, one circle | 1.29428 | 1.29428 (0.05 m slices) | `drained_slope_with_water_against_the_reference` |

Accepted for the searches: from 0.1 % below to 0.5 % above the reference (the grid cannot be below the true minimum by more than the error of the chords).

The first three stability numbers are 0.261, 0.219 and 0.191 as `c / (gamma H F)`. These are the values of Taylor (1937), "Stability of earth slopes", Journal of the Boston Society of Civil Engineers 24(3), as they are usually quoted. **Taylor's table itself was not opened**; the test compares with `reference.py` and checks that `reference.py` gives the quoted values to 0.0005.

## ACADS problems

Giam and Donald (1989), "Example problems for testing soil slope stability programs", Civil Engineering Research Report 8/1989, Monash University. **The report itself was not opened.** Geometry (coordinates printed in the figures), soil parameters and the referee answers were taken from two verification manuals that restate the problems:

- GeoStudio, "Slope Stability Verification Manual" (SLOPE/W), sections 2.1 and 2.3
- Rocscience, "Slope Stability Verification, 2D Extruded Verification" (Slide), problems 1 and 3

The two problems are case files in `validation/acads/`, with the published values and the accepted range in `reference.csv`; `slipplane run validation/acads/1a.toml` reproduces the number below.

| Problem | Referee | Bishop, Slide | Bishop, SLOPE/W | Package (Bishop, grid search) | Accepted | Test |
| --- | --- | --- | --- | --- | --- | --- |
| 1(a) homogeneous slope | 1.00 | 0.987 | 0.993 | 0.985 | 0.982 to 1.005 | `acads_1a_homogeneous_slope`, `acads_cases_against_their_reference_file` |
| 1(c) three soils | 1.39 | 1.405 | 1.413 | 1.403 | 1.38 to 1.41 | `acads_1c_three_layers` |

The package is 0.002 below the lower of the two other Bishop results in both problems. Its grid is finer (0.5 m between centres, 0.25 m between tangent lines) than the searches described in the manuals.

Not done yet: 1(b) (tension crack) and 1(d) (seismic load) need features that are not planned or come later; 2 (weak seam) and the Talbingo dam are non-circular and wait for Spencer (work package 8); 3 and 4 (pore pressure, external load) follow with work package 10.

## Coupled with isotache1d

Checks of a coupled stage against the state of the settlement run it was built from (`crates/couple/tests/coupling.rs`). The first four use one clay layer of 6 m under a fill much wider than the model, so that every vertical is the same and the settlement run is one-dimensional.

| Check | Reference | Result | Test |
| --- | --- | --- | --- |
| Total vertical stress of the two models at every cell, with submergence, during and after consolidation | isotache1d itself | within `gamma_w * band * (largest - smallest strain) / 4`: the unit weight is one value per band of 1 m | `wide_load_gives_the_total_stress_of_the_settlement_run` |
| The same at the lowest cell | By hand: initial stress, load, relief by submergence, water above the cell | within 0.1 kPa | same |
| Weight of a layer after settlement | Weight before, less the water that left | to 1e-9 (wide load) and 1e-6 (embankment) of the weight | same, `factor_of_safety_drops_at_a_lift_and_recovers` |
| Pore pressure at the base of a slice | Static pressure at that elevation plus the excess pore pressure of the cells, interpolated by hand | to 1e-9 kPa | `pore_pressure_is_static_plus_excess_at_the_settled_elevation` |
| `su` at the base of a slice | SHANSEP by hand on the effective stress and the yield stress of the cells | to 1e-6 | `su_field_is_shansep_on_the_stress_of_the_settlement_run` |
| `su` with the effective stress of the settlement run against that of the slices | Each other | within `(1 - m)` times the difference in stress, plus 1 % | same, `unloading_leaves_the_clay_overconsolidated` |
| Yield stress with a reference time of 100 days against 1 day | `(1/100)^(c/(b-a))` | to 1e-9 | `reference_time_of_the_strength_shifts_the_yield_stress` |
| Factor of safety against time for an embankment in lifts | Lowest when a lift is complete, rising in between (the pattern of staged construction, Ladd 1991, not a number from it) | holds | `factor_of_safety_drops_at_a_lift_and_recovers`, `example_reproduces_its_regression_values` |

Ladd (1991), "Stability evaluation during staged construction", Journal of Geotechnical Engineering 117(4), is quoted for the pattern only; **the paper was not opened** and no number of it is used.

Not done yet from tier 5 of the validation plan: the same case by two routes with state points and degrees of consolidation (needs work package 10), Muar, and an isotache1d validation case with drains (work package 14).

## Not reproduced

Nothing so far.

| Case | Expected | Found | Cause |
| --- | --- | --- | --- |
| | | | |
