# Implementation plan

Read `CLAUDE.md` and `docs/requirements.md` first. Do the work packages in
order; each ends with `cargo test --release` and
`cargo clippy --workspace --all-targets -- -D warnings` clean, the
documentation updated, and one commit. Stop and ask the owner at the points
marked **ASK**.

## Current state

Done: WP0 to WP8.

- WP0: workspace with `crates/core` (`slipplane2d`) and `crates/cli`
  (binary `slipplane`, a stub until WP5), the error type, CI
  (`.github/workflows/rust.yml`). Decisions 4 and 5 were not answered by
  the owner; the recommendations are in use (separate repository; names as
  recommended). Availability of the names on crates.io and PyPI is still
  not checked; do that before WP11.
- WP1: geometry (G1, G2, G5 and the single-stage part of G3), slip planes
  as circle or polyline, slices with weight, line of action, base angle and
  total vertical stress. The phreatic line is already used for the unit
  weights; the rest of the water model is WP2. G4 (slip direction) belongs
  to the methods and is fixed in WP4, see convention 1 in `CLAUDE.md`.

- WP2: water (W1, W2, W4, W5): phreatic line, reference lines with a
  head on each side, suction, free water as forces on the slices, a
  `Field` on verticals and pore pressure from it in chosen soils. The
  tier 1 check "equal water on both sides leaves F unchanged" needs
  Bishop and comes with WP4.

- WP3: strength and state (S1 to S6, S8): Mohr-Coulomb with dilatancy,
  SHANSEP, Su table, su given directly, a second model above the phreatic
  line, state points and state lines (POP, OCR, yield stress), yield
  stress and su from a field. The formulas were checked against the
  D-Stability manual 2024.01, sections 5.1 and 6.1 to 6.3, which could be
  downloaded and read this time.

- WP4: Bishop on one circle, the grid search with the moving grid, the
  safety overview (M1, M4 to M6, Q1, Q4, Q5, G4). Checked against closed
  forms, an independent Python calculation (`validation/bishop-reference`)
  that reproduces Taylor's stability numbers, and ACADS 1(a) and 1(c);
  see `benchmarks/README.md`. Taylor's table and the ACADS report were
  not opened themselves; the benchmark page says what was.

- WP5: the TOML case file, `slipplane run` and `check`, the CSV output
  files, `scripts/plot.py`, the example `examples/embankment.toml`
  (IO1, IO2, IO4). The ACADS cases are case files in `validation/acads`.
  Two parts of Q3 were pulled forward from WP10 because the example
  needed them: minimum depth and minimum length of a slip plane.

- WP6: done in the isotache1d repository (its WP13, commit `113c05e`,
  merged to main with its pull request 55, not tagged). What WP7 can use:
  - per cell: `u_hydro`, `sig_tot`, `layer` (index in the layers of the
    section), next to `z0`, `depth`, `u`, `sig_eff`, `eps`, `eps_vp`,
    `sig_yield` and `su`;
  - `SectionResult::state(section, it)` and
    `load_step_state(section, i, Side)`: all verticals with surface,
    load and fill height; the load step states are not interpolated;
  - the same as files with `output.state = true` (`state_t<t>.csv`,
    `state_step<t>_before.csv`, `_after.csv`) and in Python.
  - The yield stress was already in isotache1d (its WP12, done there on
    2026-11-29) and is not exactly C12: `max-stress` (default) is the
    largest effective stress so far, `isotache` the larger of that and
    `sigp0 * exp(eps_vp / (b - a))`. A coupled run that wants strength
    gain by ageing needs `settings.yield_stress = "isotache"` in the
    settlement case. isotache1d also computes `su` itself for soils with
    `shansep`; WP7 has to say which of the two is used (decision 1).
  - "After" a load step is one time step (`dt0`) later, not a fully
    undrained state.
  - A tag `v*` in isotache1d publishes to PyPI. Until the owner tags,
    the coupling crate depends on a commit.

- WP7: `crates/couple` (`slipplane-couple`) builds a stage from a state
  of an isotache1d run (`build_stage`) and runs the search over time
  (`coupled_run`); `slipplane coupled <settlement.toml> <coupling.toml>`
  with `--check`, `stages.csv` and a directory per stage;
  `examples/coupled/`, `scripts/plot_stages.py`. C1 to C4, C6 to C17, T2
  and T3. Decisions 1 to 3: the owner said "then WP7" after the
  recommendations were put to him, so they are in use: `su` from the
  stress of the settlement run by default and from the slices as an
  option (both reported), fill height `q / gamma_unsat`, reference time
  of `S` and `m` equal to `tau0` unless `tau_ref` is given.
  What differs from the requirements:
  - C5 (a design profile for the top of the fill, as a check) is not
    built.
  - C12: the yield stress is the one isotache1d reports (see WP6 above),
    not always `sigp0 * exp(eps_vp / (b - a))`.
  - T3: "just after a load step" is one time step later, and only for a
    load placed at once. A ramp has its stage at its end.
  - The pore pressure of a cell has the static pressure at the elevation
    it has now, not its initial pore pressure (C9 said "initial plus
    excess"): a cell that settled has more water above it. With
    `submergence = true` the two models then agree under a wide load
    (C8). See `docs/theory/coupling.md`.
  - The unit weight is one value per band of a layer (at most 1 m) and
    per piece between verticals, not per cell (C6).
  - `Field::clamped` was added to the core for the settled verticals.
  - isotache1d is a git dependency on commit `53a614f`, its main after
    isotache1d #58, #59 and #60 (loads that give a level, the residual
    settlement target), which the marine reclamation example needs. It
    was `113c05e` before (isotache1d #55, the state for a coupled run).
    Move to a tag once isotache1d has one.
  - Tier 5 checks done: see `benchmarks/README.md`. Not done: the two
    routes with state points and degrees of consolidation (needs WP10).

- WP8: Spencer on a circle or a polyline (`spencer`), with the thrust
  line, and the search with a seeded optimiser (`spencer_search`); case
  file `settings.method = "spencer"`, `[plane]`, `[spencer_search]`; its
  output files; the plot script draws a Spencer result (M3, M5, Q2, and
  Q4 and Q5 for this search). Done-when: the infinite slope in four
  variants, ACADS 3(a) and 3(b), Fredlund and Krahn case 1, the
  optimiser against brute force for ten seeds; see `benchmarks/README.md`.
  What differs from the plan or from D-Stability:
  - The inclination applies to the effective interslice force; the water
    on the sides of a slice is horizontal. D-Stability puts one angle on
    the total (manual 7.6). Found by the infinite slope under water,
    which fails otherwise. In WP12 expect small differences on slopes
    with water; if the comparison needs it, add an option for the total
    force.
  - The optimiser is differential evolution, not a genetic algorithm.
  - The non-circular ACADS problem that was done is 3 (weak layer); 2
    (Talbingo dam) is not set up. Fredlund and Krahn: case 1 only (`ru`
    is not an input).
  - Spencer's charts (tier 2) were not used.
  - A coupled run is still Bishop only.
  - The Spencer constraints of Q3 (angle between slice bases, share of
    the thrust line inside the body) are for WP10.

- WP9: Uplift-Van on two circles with a horizontal part (`uplift_van`,
  `SlipPlane::Dual`) and its search with the seeded optimiser
  (`uplift_van_search`); the optimiser moved to its own module and is
  shared with Spencer, whose results are unchanged; case file
  `settings.method = "uplift_van"`, `[uplift_van]`,
  `[uplift_van_search]`; its output files; `examples/uplift.toml`; the
  plot script draws an Uplift-Van result (M2, M5, Q2, and Q4 and Q5 for
  this search). Done-when: the reduction to Bishop, a hand calculation,
  the optimiser against brute force for ten seeds; see
  `benchmarks/README.md`.
  What differs from the plan or from D-Stability:
  - The equations are derived with signs (see `docs/theory/uplift-van.md`)
    where the manual works with absolute values; the direction of
    sliding is the sign of the denominator, where D-Stability calls the
    side with the larger driving moment active.
  - The free water on the middle part enters as the horizontal force on
    its surface and its moment; D-Stability writes it as a force on each
    bar above the surface (7.45, 7.46). For standing water the two are
    the same.
  - The active force is kept on its bar (`arm_limited`); the manual has
    no such limit. Tolerances are 1e-8, where the manual has 0.001.
  - The optimiser is differential evolution, not a particle swarm, and
    there is no "two circles tangent" grid search.
  - A body on one circle only is rejected (`NotBothCircles`).
  - The search puts the passive centre on the lower bound of its
    rectangle (see the warning in `docs/theory/uplift-van.md`). Check in
    WP12 whether D-Stability does the same on the same case.
  - No published benchmark; Van (2001) was not opened. The Bergambacht
    test (tier 4) is not set up.
  - The header of `result.csv` of a Spencer run had a column name with
    leading spaces (`slip_planes_without_result`); fixed.
  - A coupled run is still Bishop only.

- WP10: uniform and line loads with spread and degrees of consolidation
  (`Loads`), degrees of consolidation for the weight of a soil, stages
  with the yield stress carried over (`StageData`, `Stage::history`),
  forbidden lines, entry and exit zones, and for Spencer the angle
  between slice bases and the share of the thrust line inside the body;
  case file `[[load]]`, `[[line_load]]`, `[[consolidation]]`,
  `[[forbidden_line]]`, `[[stage]]`; `stages.csv` and a directory per
  stage; `examples/stages.toml` (L1, L2, S7, W3, T1, Q3). Done-when: hand
  calculations per feature and the two-route test of tier 5; see
  `benchmarks/README.md`.
  What differs from the requirements or from D-Stability:
  - S7: the yield stress carried over is the yield stress of the earlier
    stage on its own effective stress, with its excess pore pressure,
    not its stress "at full consolidation". Reason: a stage declared
    20 % consolidated must not hand the strength of 100 % to the next.
    The owner confirmed this on 2026-11-30 (decision 11).
  - W3, L1: degrees of consolidation are per soil, not per layer.
  - The state is not copied to the next stage in a case file; its yield
    stress is. D-Stability lets every stage have its own state points.
  - A leaning line load has its horizontal part in the equations;
    D-Stability's (7.8) has not.
  - Entry and exit zones are intervals of x. D-Stability's "circle
    constraint zone" (X and width) was not looked at in detail.
  - All stages share settings and search.
  - Not done: ACADS 4 and 5 as case files, tree loads, earthquake.
  - A coupled run is still Bishop only, and has no loads or forbidden
    lines of its own.

- WP11: `crates/py`, the Python package `slipplane-stability` (module
  `slipplane_stability`): `run`, `run_stages`, `check`, `coupled`, with a
  case as a dict or a file and results as NumPy arrays; the calculation
  releases the GIL (IO3). pytest smoke tests, `examples/stability.ipynb`,
  and `.github/workflows/python.yml`, which builds the package, runs
  the tests and executes the notebook.
  - Decisions 5 and 9, confirmed by the owner on 2026-11-30: the name
    `slipplane-stability` (free on PyPI on that day, as is
    `slipplane2d`), and two distributions with the coupling in this one.
    **Nothing is published**: the workflow has no wheel or PyPI jobs,
    and the owner wants none before WP12 is done (decision 12).
    Add them, as in isotache1d, when the owner decides on a release and
    on the name.
  - `Case::stages_from_deserializer` and `CoupledCase::from_case` were
    added to the CLI crate for the dicts.
  - Not in Python: fit or Monte Carlo (WP13), the state file of
    requirement C17 (the coupling links the crates instead), the points
    of every slip plane of a Spencer search.

- WP11b (asked for by the owner on 2026-11-30): a coupled run searches
  with any of the three methods (`Search`, `Found`,
  `coupled_run_with`), carries loads that are not in the settlement
  case and forbidden lines (`Extras`, `StageModel::add_extras`), and
  takes entry and exit zones from its settings; coupling file
  `settings.method`, `[uplift_van_search]`, `[spencer_search]`,
  `[[load]]`, `[[line_load]]`, `[[forbidden_line]]`; Python
  `CoupledResult.method`. Done-when: each against a plain stage on the
  same settled geometry, and the example unchanged with Bishop.
  - `Loads::excess` changed: the excess pore pressure of a load is now
    added in a soil with a pore pressure field too (only the excess of
    the weight of soil is left out there). No case file could have a
    field, so no result of a plain case changes.
  - `StageResult::search` is now a method (Bishop only); the field is
    `found`.
  - Not done: loads of the coupling file that settle the soil (put them
    in the settlement case), a search area that follows the settlement.

- WP13: Monte Carlo over the strength parameters (`MonteCarlo`,
  `Variation`, `statistics`), on a case (`slipplane mc`, `variation` in a
  soil, `[monte_carlo]`) and joint with the settlement model
  (`coupled_monte_carlo`, `slipplane coupled-mc`); Python `monte_carlo`
  and `coupled_monte_carlo` (P1 to P3, N6). Decision 6: Monte Carlo
  only. Done-when: zero variation reproduces the case, a seed is
  reproducible, the median is near the case for a small spread; and the
  lognormal closed form.
  - The realisations run on the critical slip plane of the mean run
    unless `search = true`. P1 does not say which; D-Stability also
    fixes the slip plane in a probabilistic run.
  - isotache1d keeps `MonteCarlo::realise` private, so the coupling
    crate repeats its rules (`CoupledMonteCarlo::sections`) and a test
    holds the two together bit for bit. If isotache1d changes its
    draws, that test fails: then follow it, or ask for a public
    function there.
  - The coupled example with 200 realisations takes 80 s; the index of
    polygons per strip of x (see the notes) would help, and was not
    built.
  - Not done: correlations, spatial variability, variation of unit
    weights or water, FORM (decide now, see decision 6).

- WP12: the comparison with D-Stability, as far as it goes without the
  owner's runs. `validation/dstability/`: `stix.py` (a case as a `.stix`
  file and back, and the results of a computed file, with GEOLib),
  `make_cases.py` (17 cases of our own, as TOML and as `.stix`),
  `compare.py` (the three levels of tier 3 for any computed file),
  `fetch_public.py`. Done-when: tier 3 acceptance or an explained
  difference per case.
  - Compared: the tutorial of the manual as saved by D-Stability 2025.01
    and 2023.00, and a small example, from the public test data of
    GEOLib. Bishop is accepted (0.0004 and 0.0007 on its circles, 0.0005
    after the search, slices within 0.36 %). Spencer is 0.006 and 0.029
    lower, with slices that agree: the inclination of the interslice
    force (convention 15), recorded and not tuned. See
    `docs/validation/dstability.md`.
  - **Not compared: Uplift-Van, a circle that cuts off two bodies, and
    the 17 cases of our own.** They need the owner to run
    `validation/dstability/stix/*.stix` in D-Stability (decision 7) and
    `compare.py` on the result.
  - The case file got four options to hold what a D-Stability file has,
    all off by default: `extend` in `[state]`, `value_below` in a state
    line, `kind` and `at_point` in a state point (convention 11). The
    first run of the tutorial was 0.015 low on Bishop because a yield
    stress in a state point is a POP at that point in D-Stability.
  - `make_cases.py` takes the TOML dict as the one source and writes
    both; the `.stix` import the plan called optional is `from_stix`,
    and `compare.py` uses it for any file.
  - The end-section moment (manual 7.3.2.2) is not needed: Bishop agrees
    on undrained soil without it. State points and lines together agree
    on the tutorial. The yield stress through stages (S7, "as it was")
    agrees on the tutorial's two stages with a load.
  - GEOLib 2.9.1: `add_soil_layer_consolidations` fails outside the
    first scenario, a yield stress in a state point has no argument, a
    positive line load angle leans towards -x. All worked around in
    `stix.py`.
  - Decision 6 (FORM) is still open: decide after the owner's runs.

- WP14: field cases, the documentation site and the validation
  overview. Done-when: validation index page filled, limitations page
  complete.
  - Tier 4: Muar at failure, blind with the input of El-Ramly,
    Morgenstern and Cruden (2004): 1.07 (the paper: 1.11), and 1.38 at
    3.3 m (1.42). The result rests on the 60 kPa of the fill; the page
    shows it. James Bay (a planned dyke, not a failure): 1.451 for
    circles against 1.45, 1.165 for a slip plane of nine points against
    1.17. Its levels are half a metre below the figure of the manual,
    from the end points of the manual's circle.
  - Tier 5: Ballina, coupled on isotache1d's calibrated case with
    published strength ratios: lowest 1.76 at the end of filling, 1.54
    with the extension strength. The settlement case is a copy with one
    fill (the sand layer has the fill's unit weight).
  - **Not done:** Muar coupled (no open source for the yield stress
    profile, the consolidation parameters, the construction record and
    SHANSEP parameters; they are in the 1989 symposium proceedings);
    Saint-Alban and Cubzac-les-Ponts (need a pore pressure field in the
    case file, W4, and a spline we cannot repeat); Lodalen, Bergambacht,
    IJkdijk (not looked up). One failure is thin for tier 4.
  - The site is built with Zensical as in isotache1d (`zensical.toml`,
    `docs-requirements.txt`, `.github/workflows/docs.yml`). GitHub
    Pages needs Settings > Pages > Source: "GitHub Actions" once. Links
    from pages to files outside `docs/` go to GitHub. There is no
    references page and no getting-started section yet.

Next: the owner's D-Stability runs of WP12. After that the plan is done;
what is left is in the notes below and in `docs/requirements.md`,
section 8. Candidates: a pore pressure field in the case file (W4, opens
Saint-Alban and Cubzac-les-Ponts), FORM (decision 6), a release of the
Python package (decision 12).

Notes for later work packages:

- A circle that cuts off several bodies: all are computed and the lowest
  factor of safety counts, where D-Stability takes the largest body.
  Expect a difference from D-Stability on `bishop-ditch` when the owner
  runs it, and report it as such.
- The case file has one stage and no fields (W4, S8): fields come from a
  coupled run (WP7), stages with WP10. Output is CSV only; JSON (IO2 says
  "CSV or JSON") was not needed yet.
- The moving grid can stop in a local minimum (see the test
  `the_grid_moves_to_the_minimum`). D-Stability's rule is the same.
- D-Stability adds a resisting moment from the end sections for undrained
  soil (manual 7.3.2.2). It is not built and not in the requirements;
  the comparison of WP12 did not need it.
- Speed (N10): 93 025 circles on ACADS 1(a) with 0.5 m slices take 0.75 s
  on the build machine (4 cores), without a spatial index. A coupled
  stage has some 250 polygons; the example (2210 circles per stage, 10
  stages) takes 9 s, of which 0.8 s is the settlement run: about 3000
  circles per second. `Geometry::column` and the weight loop of the
  slices go over all polygons; an index of polygons per strip of x would
  help. Do it before Monte Carlo on coupled runs (WP13).
- State points and lines: D-Stability lets a state line interpolate to
  zero at a layer with a state point; here they do not interact. The
  tutorial has both and agrees (WP12), but no slip plane there passes
  from a layer with a point to one with lines.
- A level surface gives circles with a driving moment of rounding size
  and a factor of safety of 1e3 and more instead of `NoDrivingMoment`
  (seen in a coupled stage with level fill, although the threshold is
  already relative: 1e-10 of the loads). Harmless.
- The Slide2 verification manual of Rocscience downloads from
  `https://www.rocscience.com/assets/verification-and-theory/Slide2/Slide_SlopeStabilityVerification.pdf`
  (22 MB): ACADS 1 to 5 with Spencer values, Fredlund and Krahn, and many
  more non-circular cases for WP9 and WP10.
- `Case::run` is for Bishop and `Case::solve` for any method; the Python
  bindings use `solve`.
- The documentation site is set up (WP14).

## Open decisions

**ASK** the owner before the work package named with each one. Until an
answer is given, the recommendation stands.

| # | Decision | Recommendation | Needed before |
| --- | --- | --- | --- |
| 1 | Effective stress for SHANSEP in a coupled run: from isotache1d (C13) or from the slice weight as D-Stability does (C14) | C13 as default, C14 as option, both reported (in use since WP7) | WP7 |
| 2 | Top of the fill: settled surface plus `q / gamma_unsat` (C4), or a design level that is kept by adding fill (C5). The second needs a "maintain profile" load in isotache1d, which it does not have | C4 now, C5 as a check only (C4 in use since WP7; the check is not built) | WP7 |
| 3 | Reference time of `S` and `m` (C15): which strain rate or reference time the strength parameters belong to | 1 day unless the case says otherwise (in use since WP7: `tau0` of the settlement case unless `tau_ref` is given) | WP7 |
| 4 | Repository: this separate repository with a coupling crate, or crates inside isotache1d | Separate (this repository) | WP0 |
| 5 | Names of the crates, the binary and the Python module. The repository is `slipplane2d` | **Decided 2026-11-30:** core crate `slipplane2d`, binary `slipplane`, Python `slipplane-stability` | WP0, WP11 |
| 6 | Reliability scope: Monte Carlo only, or also FORM and fragility curves as in D-Stability | **Decided 2026-11-30:** Monte Carlo first, decide on FORM after WP13 | WP13 |
| 7 | D-Stability runs: can the owner run D-Stability for tier 3, which version, and may `.stix` files written by our own scripts be committed | **Decided 2026-11-30:** the owner runs D-Stability on cases we prepare (version still to be named); `.stix` files are not committed, only the script that writes them and the reference numbers as CSV. WP12 used public files saved by 2025.01 and 2023.00 in the meantime; the owner's runs of `validation/dstability/stix/` are still to come | WP12 |
| 8 | Later features: which of earthquake, geotextiles and design values with partial factors to plan | None for now | after WP10 |
| 9 | Python packaging: one distribution with both models, or two that work together | **Decided 2026-11-30:** two, with the coupling in this package | WP11 |
| 10 | Methods beyond D-Stability: Morgenstern-Price or Janbu, for benchmarks that quote them | Not now; Spencer covers the rigorous case | WP8 |
| 11 | Yield stress between stages (S7): the stress the earlier stage had, with its excess pore pressure, or its stress at full consolidation | **Decided 2026-11-30:** the stress it had; a consolidated stage is added to hand over the full stress | WP10 |
| 12 | When to publish the Python package | **Decided 2026-11-30:** not before the D-Stability comparison (WP12) is done | WP11 |

## Work packages

The coupling comes right after the first complete method (WP7), so the link
with isotache1d is tested end to end before the other two methods are built.
Requirement identifiers (G1, S2, C12, ...) and validation tiers refer to
`docs/requirements.md`.

| WP | Content | Done when |
| --- | --- | --- |
| 0 | Workspace, crates, CI, error type; decisions 4 and 5 | Empty workspace builds and tests in CI |
| 1 | Geometry: polygons, validation, conversion from base polylines, slices on a given slip plane, weights and total vertical stress (G1 to G5) | Tier 1 geometry checks; one test per validation rule |
| 2 | Water: phreatic line, head lines, reference lines, free water, fields on verticals (W1, W2, W4, W5) | Tier 1 water checks |
| 3 | Strength and state: Mohr-Coulomb, SHANSEP, Su table, direct `su`, state points and lines (S1 to S6, S8) | Tier 1 strength checks |
| 4 | Bishop on one circle, grid search with moving grid, safety overview (M1, M4 to M6, Q1, Q4, Q5) | Taylor's numbers, hand calculation, the circular ACADS problems |
| 5 | TOML case file, CLI `run` and `check`, output files, plot script, example case (IO1, IO2, IO4) | Example reproduces a regression value; `check` and `run` reject the same files |
| 6 | In the isotache1d repository: the four changes of section 4.5, then a tag | isotache1d tests unchanged bit for bit; closed-form test of the yield stress |
| 7 | Coupling crate: settled geometry, pore pressure and `su` fields, the run over time, CLI `coupled` (C1 to C17, T2, T3); decisions 1 to 3 | Tier 5 checks except the field cases |
| 8 | Spencer on a general slip plane, global optimiser with seed, thrust line (M3, Q2) | Infinite slope, non-circular ACADS problems, Fredlund and Krahn, optimiser against brute force |
| 9 | Uplift-Van with its search (M2, Q2) | Reduction to Bishop; an uplift example by hand |
| 10 | Uniform and line loads, stages with yield stress carried over, degrees of consolidation, constraints and forbidden lines (L1, L2, S7, W3, T1, Q3) | Hand calculations per feature; the two-route test of tier 5 |
| 11 | Python bindings and a notebook (IO3) | pytest smoke tests; the notebook runs in CI |
| 11b | Coupled run with Uplift-Van and Spencer and their searches, with loads that are not in the settlement case, and with forbidden lines and entry and exit zones; in the coupling file, the CLI and Python | Each against a plain stage on the same settled geometry; the example unchanged with Bishop |
| 12 | D-Stability comparison: `make_cases.py` with GEOLib, tutorials, own cases, optional `.stix` import | Tier 3 acceptance or an explained difference per case |
| 13 | Monte Carlo, alone and joint with isotache1d (P1 to P3) | Zero variation reproduces the deterministic result; fixed seed is reproducible; P50 near the deterministic value for small variation |
| 14 | Field cases of tier 4, Muar and one drained isotache1d case of tier 5, documentation site complete | Validation index page filled, limitations page complete |

## Order and dependencies

WP1 to WP5 in order. WP6 can start any time and must be done before WP7.
WP8, WP9 and WP10 are independent of each other after WP5. WP12 needs WP8
to WP10 and input from the owner. WP13 needs WP7. WP14 closes.

## Before the first reference value goes into a test

The literature in `docs/requirements.md`, section 7, was listed from memory.
For every benchmark: open the source, check title, year and the reference
values, and record in the test or the validation page where each value comes
from and whether it was read from a figure. The D-Stability capability list
is from the 2024.01 manual, read in part; check for a newer release before
WP12.

## Later, not planned in detail

See `docs/requirements.md`, section 8.
