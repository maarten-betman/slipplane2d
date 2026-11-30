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

Not done yet: 1(b) (tension crack) and 1(d) (seismic load) need features that are not planned or come later; 2 (the Talbingo dam) has not been set up; 3 (the weak layer) is under Spencer below; 4 and 5 (external load, pore pressure) can be run since work package 10 but are not set up.

## Monte Carlo

Tests in `crates/core/tests/montecarlo.rs`, `crates/cli/tests/montecarlo.rs` and `crates/couple/tests/coupling.rs`.

| Case | Reference | Package | Accepted | Test |
| --- | --- | --- | --- | --- |
| `phi` = 0, `su` with a coefficient of variation of 0.25, 20 000 realisations | lognormal in closed form | median, P5, P95 and the share below 1 as the formulas give | 1 %, 2 %, 2 % and 0.012, from the sampling error | `undrained_strength_against_the_lognormal_closed_form` |
| The settlement cases of a joint run | `isotache1d::monte_carlo` with the same seed | the same percentiles of settlement | bit for bit | `the_settlement_realisations_are_those_of_isotache1d` |
| One joint realisation | its own coupled run | equal | exact | `a_joint_realisation_is_its_own_coupled_run` |
| `examples/embankment.toml`, 2000 realisations | regression values | P5 1.082, P50 1.281, P95 1.522, 0.4 % below 1 | 0.002 | `example_reproduces_its_regression_values` |

## Loads, consolidation, stages and constraints

Tests in `crates/core/tests/loads.rs`, `crates/cli/tests/stages.rs` and `crates/couple/tests/coupling.rs`; the example case is `examples/stages.toml`.

| Case | Reference | Package | Accepted | Test |
| --- | --- | --- | --- | --- |
| Stress below a uniform and a line load | formulas 9.6 and 9.9 of the D-Stability manual, by hand | equal | 1e-12 | `stress_below_a_uniform_load`, `stress_below_a_line_load` |
| Load of 21 kPa without spread, Bishop, Spencer, Uplift-Van | a block of soil of the same weight | equal | 1e-7 | `a_load_is_a_block_of_soil_with_the_same_weight` |
| Moment of loads in Bishop, `phi` = 0 | by hand | equal | 1e-7 | `loads_in_the_moment_of_bishop_by_hand` |
| Excess pore pressure under a load and under soil | by hand | equal | 1e-9 | `excess_pore_pressure_by_hand` |
| Degrees of consolidation in three layers | table 5.2 of the D-Stability manual | equal | 1e-12 | `degrees_of_consolidation_of_the_manual` |
| Yield stress carried from an earlier stage | by hand | equal | 1e-9 | `an_earlier_stage_leaves_its_yield_stress` |
| Coupled stage against a plain stage with the values of the settlement run (tier 5, two routes), at 200 and 10 000 days | each other | 1.1915 and 1.1903; 1.3468 and 1.3464 | 3 % | `a_plain_case_with_the_values_of_the_settlement_run_gives_the_same` |
| `examples/stages.toml` | regression values | 1.064, 1.559, 1.000, 1.165, 1.004 | 0.002 | `staged_example_reproduces_its_regression_values` |

ACADS problems 4 (external load) and 5 (pore pressure) are not set up yet.

## Uplift-Van

Tests in `crates/core/tests/uplift.rs`; the example case is `examples/uplift.toml`. No published benchmark for Uplift-Van was found that can be run without D-Stability, so these are identities and a hand calculation. Van (2001) was not opened.

| Case | Reference | Package | Accepted | Test |
| --- | --- | --- | --- | --- |
| Two equal circles on one centre, drained, undrained, with and without water | Bishop on that circle | equal | 1e-7 | `equal_circles_without_a_horizontal_part_give_bishop` |
| Fill with a vertical face, undrained, horizontal part of 9 m | 1.32574 by hand (closed forms, written out in the test) | 1.32574 (0.01 m slices) | 1e-5 | `undrained_soil_by_hand` |
| Slope under standing water | the dry slope with its submerged weight | within 2e-4 (0.02 m slices) | 2e-4 | `under_water_the_soil_has_its_submerged_weight` |
| Mirrored case | the same factor of safety | equal | 1e-7 | `a_mirrored_case_slides_the_other_way_with_the_same_factor` |
| Uplift below a clay layer | the three equilibrium equations, with the pore pressure on the bars integrated by another routine | rest below 1e-4 | 1e-4 | `uplift_takes_the_strength_of_the_horizontal_part` |
| Search with three free values, ten seeds | brute force, 25 x 25 x 25 | between 2 % below and 0.05 % above | that range | `the_optimiser_finds_the_brute_force_minimum` |
| `examples/uplift.toml` | regression value | 1.064; Bishop on the same case 1.119 | 0.002 | `uplift_example_reproduces_its_regression_value` |

## Spencer

Tests in `crates/core/tests/spencer.rs`; the case files are `validation/acads/3a.toml`, `3b.toml` and `validation/fredlund-krahn/case1.toml`.

Sources: the Slide2 "Slope Stability Verification Manual" of Rocscience (problems 7, 8 and 21) for the Spencer values and for the numbers of Fredlund and Krahn, and the GeoStudio "Slope Stability Verification Manual" (sections 2.7 and 2.8) for the coordinates of ACADS 3, which it prints in figure 19, and for its Morgenstern-Price values. **Neither Giam and Donald (1989) nor Fredlund and Krahn (1977), "Comparison of slope stability methods of analysis", Canadian Geotechnical Journal 14(3), was opened.**

| Case | Published | Package | Accepted | Test |
| --- | --- | --- | --- | --- |
| Fredlund and Krahn, homogeneous slope, dry, circle of the paper, Spencer | 2.073 (paper), 2.075 (Slide2) | 2.075 | within 0.2 % of those | `fredlund_and_krahn_homogeneous_slope`, `fredlund_and_krahn_case_file` |
| The same by Bishop | 2.080 (paper), 2.079 (Slide2) | 2.082 | same | same |
| ACADS 3(b), weak layer, given slip surface, Spencer | 1.277 (Slide2); Morgenstern-Price 1.261 (SLOPE/W); referee 1.34 | 1.278 | within 1 % of 1.277 | `acads_3b_weak_layer_given_slip_surface`, `acads_cases_against_their_reference_file` |
| ACADS 3(a), weak layer, search, Spencer | referee 1.24 to 1.27; 1.246 (Slide2); Morgenstern-Price 1.261 (SLOPE/W) | 1.255 | 1.24 to 1.27 | `acads_3a_weak_layer_search`, same |

The referee value of 3(b), 1.34, is not reproduced by any of the three programs; the manuals give 1.26 to 1.29 for the rigorous methods.

In 3(a) the two points of the slip plane inside the weak layer move along its base. With the lines along the middle of the layer the search gives 1.28: a search point has one line to move on (see the limitations).

Fredlund and Krahn's cases with pore pressure (`ru` and a piezometric line) and their slope with a weak layer are not done: `ru` is not an input of the package, and the manual notes that the position of the weak layer differs between the authors who analysed it.

Closed forms: the infinite slope dry, with cohesion, with flow parallel to it and under water, each within 3 % on a body whose ends are 2 % of its length (`infinite_slope_*`).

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

## D-Stability

Computed D-Stability files from the test data of Deltares GEOLib, turned into case files by `validation/dstability/compare.py`; the numbers are in `validation/dstability/public/comparison.csv` and the page is `docs/validation/dstability.md`. Test: `crates/cli/tests/dstability.rs`.

| File (saved by) | Calculation | D-Stability | Package on its slip plane | Package, own search | Accepted |
| --- | --- | --- | --- | --- | --- |
| Tutorial (2025.01) | Bishop, one circle | 1.2851 | 1.2847 | | within 0.005 |
| Tutorial (2025.01) | Bishop, grid search | 1.0043 | 1.0036 | 1.0038 | within 0.005, search within 0.01 |
| Tutorial (2025.01) | Spencer, one slip plane | 1.7606 | 1.7312 | | explained: below by less than 0.035 |
| Tutorial (2025.01) | Spencer, search | 1.0849 | 1.0787 | 1.0638 | explained; the search not above the slip plane |
| example_1 (2023.00) | Bishop, grid search | 1.5336 | 1.5279 | 1.5291 | search within 0.005 |
| example_1 (2023.00) | Bishop, one circle | 1.5415 | 1.5350; 1.5422 with its slices of 1 m | | within 0.001 with slices of 1 m |

Per slice on the tutorial the largest difference in stress, pore pressure, yield stress and `su` is 0.36 % of the largest value for Bishop and 0.59 % (one slice) for Spencer; the medians are below 0.05 %. The Spencer difference is the inclination of the interslice force, which D-Stability puts on the water as well; see the page.

## Field cases

Pages: `docs/validation/james-bay.md`, `muar.md` and `ballina.md`; the overview is `docs/validation/index.md`.

| Case | Source | Published or observed | Package | Accepted | Test |
| --- | --- | --- | --- | --- | --- |
| James Bay dyke, circles (Bishop, search) | Duncan and Wright (2005) as quoted in the Slide2 manual, problem 75 | 1.45; 1.468 (Slide2) | 1.451 | 1.44 to 1.46 | `james_bay_dyke_against_its_reference_file` |
| James Bay, the circle of the manual | Slide2 manual | 1.468 (Bishop), 1.464 (Spencer) | 1.464, 1.461 | within 0.005 | same |
| James Bay, slip plane of any shape (Spencer, search) | as above | 1.17; 1.167 (Slide2) | 1.165 | 1.15 to 1.175 | same |
| Muar trial embankment at failure, 4.7 m (Bishop, search) | El-Ramly, Morgenstern and Cruden (2004) | failed; 1.11 (mean) | 1.066 | within 5 % of the paper | `muar_embankment_against_its_reference_file` |
| Muar at 3.3 m | same | 1.42 | 1.377 | within 5 % | same |
| Ballina trial embankment, coupled | isotache1d case; strength from Pineda et al. (2019) | it stood | lowest 1.763 at day 59; 1.542 with the extension strength | above 1.0 | `ballina_stays_stable_through_construction` |

The levels of the James Bay case are half a metre below the whole metres printed in the figure of the manual; they follow from the end points of the slip circle the manual reports (see the page). The book of Duncan and Wright was not opened. For Muar the proceedings of the 1989 symposium were not found; the input is that of one later paper.

## Not reproduced

| Case | Expected | Found | Cause |
| --- | --- | --- | --- |
| D-Stability tutorial, Spencer on one slip plane | 1.7606 | 1.7312 | D-Stability inclines the whole force between slices, water included; here the water on the side of a slice is horizontal (convention 15). The slices agree, so the cause is the method. To be confirmed by `spencer-dry` and `spencer-water` |
| D-Stability tutorial, Spencer search, on its slip plane | 1.0849 | 1.0787 | The same |
| Saint-Alban and Cubzac-les-Ponts test embankments (Pilot, Trak and La Rochelle 1982, as restated in the Slide2 manual, problems 11 and 13) | 1.04 and 1.24 (Pilot); 1.037 and 1.314 (Slide2, Bishop) | not run | The pore pressure is given as points or contour lines and interpolated with a spline in the manual; a case file has no pore pressure field (requirement W4) |
| Muar, coupled: settlement up to failure, then stability | failure at 5.4 m of fill | not run | No open source for the vertical yield stress, the consolidation parameters, the construction record and SHANSEP parameters |
| `ResultExample.stix` of GEOLib's test data (Bishop, Spencer and Uplift-Van) | 0.7907, 1.0902, 1.0840, 2.7981 | not run | The file has state lines of different kinds in one stage, a tree load, a geotextile and a nail, which a case file does not hold |
