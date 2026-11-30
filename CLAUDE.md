# slipplane2d

2D limit-equilibrium slope stability for soft soil, in Rust: Bishop,
Uplift-Van and Spencer with a search for the critical slip plane, drained
and undrained shear strength, and a coupling that takes settled geometry,
pore pressure and undrained shear strength from an
[isotache1d](https://github.com/maarten-betman/isotache1d) run. Comparable
in scope to Deltares D-Stability.

The requirements are in `docs/requirements.md`, the roadmap in `PLAN.md`.
Work through the plan one work package at a time.

**Status:** WP0 to WP14 are done: geometry, slices, water, strength, Bishop
with the grid search, Uplift-Van and Spencer with their search, loads,
degrees of consolidation, stages and constraints, the case file and the
command line program, the coupled run on an isotache1d settlement
case with any of the three methods, the Python package (WP11 and
WP11b), Monte Carlo (WP13) and the comparison with D-Stability (WP12)
as far as public computed files go: Bishop agrees, Spencer differs by
a known cause, Uplift-Van and our own 17 cases wait for the owner's
D-Stability runs; WP14 added the field cases (Muar, James Bay,
Ballina coupled), the documentation site and the validation overview.
WP6 (the state that
isotache1d hands over) was done in the isotache1d repository. See
"Current state" in `PLAN.md`.

## Commands

```
cargo test --release                              # must pass before and after every change
cargo run --release -- run examples/embankment.toml   # example case: result on screen + CSV files in out/
cargo run --release -- check <case.toml>          # validate a case file without computing
cargo run --release -- coupled examples/coupled/settlement.toml examples/coupled/coupling.toml   # coupled run
cargo run --release -- coupled <settlement.toml> <coupling.toml> --check   # validate both files
cargo run --release -- mc examples/embankment.toml   # Monte Carlo: P5/P50/P95 of the factor of safety
cargo run --release -- coupled-mc examples/coupled/settlement.toml examples/coupled/coupling.toml   # joint Monte Carlo, 80 s
cargo clippy --workspace --all-targets -- -D warnings

# Python bindings (not part of plain `cargo test`; need Python and maturin, in a virtual environment)
cd crates/py && maturin develop --release && python -m pytest python/tests
cd examples && jupyter execute stability.ipynb --output /tmp/stability.ipynb   # the notebook must run; CI does this

python3 scripts/plot.py out [figure.png]          # draw the files of a run (needs matplotlib)
python3 scripts/plot_stages.py out [figure.png]   # draw the files of a coupled run
python3 validation/bishop-reference/reference.py  # rewrite reference.csv (pure Python, under 10 s)

# Documentation site (Zensical; needs `pip install -r docs-requirements.txt`)
zensical build --clean --strict                   # must pass; CI runs this
zensical serve                                    # preview on localhost:8000
python3 docs/scripts/figures.py                   # the figures of the pages and the numbers they quote (needs the Python package)
python3 docs/scripts/figures.py coupled_mc        # the joint Monte Carlo figure, 80 s
python3 docs/scripts/merge_references.py          # after changing a page's References section

# Comparison with D-Stability (needs Python 3.11 and `pip install d-geolib`; see validation/dstability/README.md)
python3 validation/dstability/make_cases.py       # cases/*.toml and stix/*.stix (stix/ is not in git)
python3 validation/dstability/fetch_public.py     # the public computed files into stix/public/
python3 validation/dstability/compare.py <computed.stix> [--cases dir] [--csv file]   # needs target/release/slipplane
```

## Layout

Cargo workspace, as isotache1d.

- `crates/core` (`slipplane2d`): the model, no third-party dependencies
  - `src/geometry.rs` soils, polygons and their validation (`Geometry::new`),
    conversion from layers with base polylines (`Geometry::from_layers`),
    the soil column at an x, the total vertical stress at a point
  - `src/bishop.rs`   Bishop on a circle (`bishop`), the grid search with
    the moving grid and the safety overview (`bishop_search`), `Stage`
  - `src/spencer.rs`  Spencer on any slip plane (`spencer`), its search
    area and search (`spencer_search`)
  - `src/uplift.rs`   Uplift-Van on two circles with a horizontal part
    (`uplift_van`), its search area and search (`uplift_van_search`)
  - `src/optimise.rs` the seeded optimiser of the two searches
    (differential evolution), not public
  - `src/montecarlo.rs` seeded draws of the strength parameters
    (`MonteCarlo`, `Variation`), `statistics`, `in_parallel`
  - `src/load.rs`     uniform and line loads (`Loads`), excess pore
    pressure from degrees of consolidation, what a stage hands to the
    next (`StageData`)
  - `src/slip.rs`     slip planes: circle, two circles with a horizontal
    part (`DualCircle`) or polyline
  - `src/slice.rs`    where a slip plane cuts the soil (`sliding_bodies`) and
    the slices above it (`slices`)
  - `src/strength.rs` strength models (`Strength`), the yield stress of a
    stage (`State`), strength at the base of a slice (`base_strength`)
  - `src/water.rs`    phreatic line, reference lines with heads, free
    water, `Field` on verticals and pore pressure from it
  - `src/error.rs`    `Error::{InvalidInput, Rejected, NoSlipPlane}`, the reasons to
    reject a slip plane (`Reject`) and the validation helpers
  - `tests/`          geometry and slices against plane geometry and hand
    calculations (`geometry.rs`, `slices.rs`), heads, fields and free water
    (`water.rs`, with Archimedes on the sliding body), every strength
    model against its formula (`strength.rs`), Bishop against closed
    forms, `reference.py` and ACADS 1(a) and 1(c) (`bishop.rs`), Spencer
    against the infinite slope, Fredlund and Krahn and ACADS 3, and its
    optimiser against brute force (`spencer.rs`), Uplift-Van against
    Bishop, a hand calculation, the submerged weight and brute force
    (`uplift.rs`), loads, consolidation, the yield stress through
    stages and the constraints by hand (`loads.rs`), Monte Carlo
    against the lognormal closed form (`montecarlo.rs`), one test per
    validation rule
    and per reason to reject (`validation.rs`)
- `crates/couple` (`slipplane-couple`): a stage of the stability model
  from a state of an isotache1d run; depends on `core` and on the
  `isotache1d` crate (a git dependency on a commit, see `PLAN.md`)
  - `src/lib.rs`      `Coupling` (fill, strengths, options) and its
    checks, `Coupling::verticals`, `build_stage` (settled geometry, unit
    weights, pore pressure field, `su` and yield stress fields, the
    stress check), `coupled_run` (the stages in time, Bishop) and
    `coupled_run_with` (any method, with `Extras`: loads and forbidden
    lines of the coupling), `coupled_monte_carlo` (one realisation
    drives both models)
  - `tests/coupling.rs` a wide load against the settlement run itself
    (total stress, mass, pore pressure, `su`), unloading, the reference
    time, the verticals, the pattern in time, the two routes, the
    other methods, extra loads and forbidden lines against a plain
    stage, one test per rule
- `crates/cli` (`slipplane-cli`, binary `slipplane`): serde, toml and clap
  live here
  - `src/input.rs`    TOML schema, converted to core types (`Case`)
  - `src/output.rs`   the summary on the screen and the CSV files
  - `src/montecarlo.rs` Monte Carlo on a case: the stages of a
    realisation, the table, `montecarlo.csv` and `realisations.csv`
  - `src/coupled.rs`  the coupling file, `CoupledCase` (reads the
    settlement case with the `isotache-cli` crate), the table of stages,
    `stages.csv` and a directory per stage
  - `tests/cases.rs`  the example, the ACADS cases, the output files, one
    entry per rule of the case file (`bad_cases()`,
    `bad_spencer_cases()` for a Spencer case and
    `bad_uplift_van_cases()` for an Uplift-Van case), and `check`
    against `run`
  - `tests/stages.rs` the staged example, its files, one entry per rule
    of loads, stages and constraints (its own `bad_cases()`), `check`
    against `run`
  - `tests/dstability.rs` the comparison with D-Stability: our 17
    cases stay valid, `public/comparison.csv` is what the program
    gives, the acceptance per calculation, and the slice width as the
    cause on `example_1`
  - `tests/montecarlo.rs` the Monte Carlo of the example, seeds, the
    search per realisation, the files, the rules, and the joint run
    from its two files
  - `tests/coupled.rs` the coupled example (its factors of safety), its
    files, one entry per rule of the coupling file (`bad_couplings()`),
    `--check` against a run
- `crates/py` (`slipplane-stability`, Python module
  `slipplane_stability`): PyO3 bindings
  - `src/lib.rs`      `run`, `run_stages`, `check`, `coupled`;
    `StageResult` and `CoupledResult`; the calculation releases the GIL
  - `LICENSE`         copy of the root `LICENSE` (MIT), so that it ships
    in the wheel and sdist; keep them equal
  - `python/tests/`   pytest smoke tests
  - excluded from `default-members`, so `cargo test` works without Python
- `.github/workflows/python.yml`: builds the package, runs its tests and
  executes the notebook on pull requests; nothing is published
- `examples/stability.ipynb`: notebook tour of the Python package,
  committed without outputs
- `examples/embankment.toml`: the example case, with every part of the
  case file commented; a CLI test holds its factor of safety (1.287)
- `examples/uplift.toml`: a dike on soft clay over sand with a high
  head, Uplift-Van with its search; a CLI test holds its factor of
  safety (1.064) and that Bishop gives more;
  `docs/assets/figures/uplift.png` is its figure
- `examples/stages.toml`: an embankment in two lifts as six stages, with
  degrees of consolidation and a traffic load; a CLI test holds its
  factors of safety; `docs/assets/figures/stages.png` is its last stage
- `examples/coupled/`: `settlement.toml` (an isotache1d case: an
  embankment in three lifts) and `coupling.toml`, with every key
  commented; a CLI test holds its factors of safety
- `examples/staged-construction/`: settlement, strength gain and
  stability of an embankment built as a working platform, drains
  installed from it and three lifts, with and without waiting periods: `settlement.toml`, `coupling.toml` and `run.py`, which needs
  the Python packages of both models, draws the three
  `docs/assets/figures/staged_construction*.png` and prints the numbers
  of `docs/examples/staged-construction.md`; a CLI test holds its
  factors of safety
- `examples/marine-reclamation/`: a reclamation on a seabed at -7 m CD:
  fill sprayed in water in layers, a platform, drains up to the toe of
  the final slope, a surcharge and the slope trimmed to 1:3.
  `settlement.toml` gives the fill as levels (`level`, `level_at`),
  which isotache1d fits to the settlement when it reads the case, and
  has a `[design]` table: at most 0.30 m of settlement in the 50 years
  after trimming (`isotache residual`, `isotache design`).
  `coupling.toml`; `run.py` (two minutes) also runs the case with
  drains to the crest only, draws the three
  `docs/assets/figures/marine_reclamation*.png` and prints the numbers
  of `docs/examples/marine-reclamation.md`; a CLI test holds its
  factors of safety, its levels and its residual settlement
- `scripts/plot.py`: draws the files of `slipplane run`;
  `docs/assets/figures/embankment.png` is its figure of the example.
  `scripts/plot_stages.py`: the factor of safety against time of a
  coupled run and its lowest stage; `docs/assets/figures/coupled.png`
- `.github/workflows/rust.yml`: tests and clippy on pull requests and on
  pushes to main
- `docs/theory/geometry.md`: the rules of geometry and slices;
  `docs/theory/water.md`: pore pressure and free water;
  `docs/theory/strength.md`: strength models and yield stress;
  `docs/theory/bishop.md`: Bishop, the grid search and its checks;
  `docs/theory/uplift-van.md`: Uplift-Van, its search and its checks;
  `docs/theory/spencer.md`: Spencer, its search and its checks;
  `docs/theory/loads-and-stages.md`: loads, consolidation, stages and
  constraints;
  `docs/theory/montecarlo.md`: Monte Carlo, alone and joint;
  `docs/theory/coupling.md`: what a coupled stage is made of;
  `docs/guide/python-api.md`: the Python package;
  `docs/validation/dstability.md`: the comparison with D-Stability;
  `docs/guide/case-file.md`: the case file; `docs/guide/cli.md`: the
  commands and the output files; `docs/guide/monte-carlo.md`: Monte
  Carlo runs; `docs/guide/coupled.md`: the coupled run, the coupling
  file and its output; `docs/guide/limitations.md`: what the package
  does not do

- `validation/acads/`: ACADS problems 1(a), 1(c) (Bishop), 3(a) and 3(b)
  (Spencer) as case files, with `reference.csv` (published values, their
  source, the accepted range); a CLI test runs them
- `validation/fredlund-krahn/case1.toml`: the homogeneous slope of
  Fredlund and Krahn (1977) with the circle of the paper; a CLI test
  runs it with Spencer and with Bishop
- `validation/bishop-reference/`: `reference.py`, an independent
  calculation in pure Python (phi = 0 stability numbers, Bishop on one
  circle), and its output `reference.csv`; the Bishop tests quote it
- `validation/dstability/`: the comparison with D-Stability. `stix.py`
  (a case as a `.stix` file and back, the results of a computed file;
  Deltares GEOLib), `make_cases.py` (writes `cases/*.toml`, 17 cases,
  and `stix/*.stix`; change the script, not the cases), `compare.py`
  (runs the program on a computed `.stix` file: slices, factor of
  safety on its slip plane, own search), `fetch_public.py`; `public/`
  holds the cases `compare.py` made from the D-Stability tutorial and
  `example_1.stix` of GEOLib's test data, and `comparison.csv`, which
  `crates/cli/tests/dstability.rs` holds against the program. No
  `.stix` file is committed. The page is `docs/validation/dstability.md`
- `validation/james-bay/`: the planned James Bay dyke (Duncan and
  Wright 2005 as restated in the Slide2 manual), `circular.toml` and
  `noncircular.toml`, `reference.csv`; a CLI test runs them
- `validation/muar/`: the Muar trial embankment at failure with the
  input of El-Ramly et al. (2004), `at-failure.toml`, `reference.csv`;
  a CLI test runs it at two heights
- `validation/ballina/`: `settlement.toml` (isotache1d's calibrated
  Ballina case with one fill) and `coupling.toml` (published strength
  ratios); a CLI test holds that it stays stable
- `benchmarks/README.md`: benchmark results, their sources, and the
  not-reproduced table
- `docs/`: the documentation site, configured in `zensical.toml`,
  published to GitHub Pages by `.github/workflows/docs.yml` on every
  push to main. `docs/index.md` is the home page,
  `docs/validation/index.md` the validation overview (per case: source,
  what was compared, result, blind or calibrated), with a page per
  field case. A link from a page to a file outside `docs/` goes to
  GitHub. The figures of the field cases are drawn by `scripts/plot.py`
  and `scripts/plot_stages.py`. The layout follows the site of
  isotache1d: Getting started (`docs/getting-started/`), Theory with
  an overview (`docs/theory/index.md`), User guide, Examples
  (`docs/examples/index.md`), Validation, References. Formulas are
  LaTeX between `\(` `\)` and `\[` `\]` (MathJax,
  `docs/javascripts/mathjax.js`), never in backticks or code blocks.
  `docs/scripts/figures.py` draws the other figures in
  `docs/assets/figures/` with the Python package and prints the
  numbers quoted with them. `docs/references.md` is generated by
  `docs/scripts/merge_references.py`; edit the References section of
  a page, not this file

## Units

m, kPa, kN/m3. `GAMMA_W = 9.81`. Elevation `y` is positive upwards, `x`
is horizontal. Compression and compressive stress are positive. These are
the units of isotache1d; isotache1d's depth `z` (positive downwards from
the original surface) is converted to elevation in the coupling crate and
nowhere else.

## Numerical conventions that must not change silently

Conventions 0, 1, 3, 6 and 7 are fixed (WP1), 5 and 10 in WP2, 11 in WP3,
2, 4 and 9 (searches) in WP4, 8 and 14 in WP7, 15 in WP8, 16 in WP9, 17 and 18 in WP10, 19 in WP13; WP12 added the state options to 11. The others are fixed in the
work package that first needs them, written down here with their value,
and tested.

0. **Tolerances and slices.** Two points closer than `TOL` = 1e-9 m are
   one point. A gap or an overlap between polygons up to `TOL_GAP` =
   1e-6 m is accepted, a layer thinner than that is pinched out, and slice
   boundaries closer than that are merged. The base of a slice is the
   straight line between its two end points on the slip plane (the chord
   of a circle); weight, angle, length and the middle of the base all
   belong to that line. The weight is the exact area of every polygon
   inside the slice above that line, split at the phreatic line.
1. **Slice base angle and direction of sliding.** `alpha` is
   `atan2(y_right - y_left, width)` of the base: positive when the base
   rises towards +x, whatever the direction of sliding. The driving
   moment about the centre is positive when it turns the body to the
   left (towards -x). The methods use `alpha_d`, `alpha` for sliding to
   the left and `-alpha` for sliding to the right, so a mirrored case
   gives the same result.
2. **Factor of safety.** Available over mobilised shear strength, the same
   along the whole slip plane, for all methods. Bishop:
   `F = R sum(tau l) / |M_d|` with
   `tau = (c + sigma_v' tan(phi)) / (1 + tan(alpha_d) tan(phi) / F)`,
   `sigma_v'` at the middle of the base, `l` the length of the chord,
   and `M_d` from the slice weights at their lines of action plus the
   free water. Fixed-point iteration from 1 until two values differ less
   than `F_TOLERANCE` = 1e-8, at most 200 steps.
3. **Where strength is evaluated.** At the middle of the slice base, with
   the soil found there. A point on the boundary between two polygons
   belongs to the upper one.
4. **Tension and negative effective stress.** As D-Stability: in the
   formula for `tau` the angle is not taken below
   `atan(tan(phi)/F)/2 - 45 degrees`, and when
   `sigma_n' = sigma_v' - tau/F tan(alpha_d)` is negative it is set to
   zero and `tau = c`. Both are flagged per slice (`alpha_limited`,
   `no_tension`). Undrained slices are not touched.
5. **Interpolation of fields.** First along the two verticals next to the
   point, between the points of each vertical (cell centres), then in x
   between the verticals (`Field::value`). No extrapolation: outside the
   verticals, or above the highest or below the lowest point of either
   vertical, there is no value, and a pore pressure asked there in a soil
   the field covers is an error. A clamped field (`Field::clamped`, off
   by default) holds the end value of a vertical above and below it; in
   x it does not extrapolate either.
6. **Total vertical stress at a point.** The weight of the soil column
   above it on the geometry of the stage: unsaturated unit weight above
   the phreatic line, saturated below, zero above the surface
   (`Geometry::total_vertical_stress`), plus `GAMMA_W` times the depth of
   free water above it (`Slice::sigma_v`). The stress of the loads of
   the stage is added to it (see 17). On a vertical boundary the column just right
   of it counts.
7. **Rejected, never repaired.** A slip plane is rejected (`Reject`) when
   it cuts off no soil, leaves the model through a side or the base, does
   not start and end on the surface (a polyline with an end off the
   surface, a circle whose lower half ends inside the soil), is a
   polyline that comes above the surface on its way, slides against the
   direction asked for, has no driving moment, or does not converge.
   Touching the base of the model is allowed. A circle that cuts off
   several bodies is not rejected: every body is computed and the lowest
   factor of safety counts (D-Stability takes the largest body; do not
   go back to that, it misses the critical circle of a steep slope, see
   `taylor_stability_numbers`). A slip plane that crosses a forbidden
   line of the stage inside its body is rejected too
   (`CrossesForbiddenLine`); a forbidden line may be vertical.
8. **Coupled strength.** In a coupled run `su` of a soil with SHANSEP
   comes from the effective vertical stress and the yield stress of the
   cells of isotache1d (`su = S * sig_eff^(1-m) * sigma_y^m`, a field),
   not from the slice weight, unless `su_stress` is `Slices`: then the
   yield stress is the field and the stress that of the slices. The
   yield stress is `CellState::sig_yield` of isotache1d (its
   `settings.yield_stress`), times `(tau0 / tau_ref)^(c/(b-a))` when
   `tau_ref` is given, and never below `sig_eff`. `S` and `m` are those
   of the coupling, not `shansep` of the settlement case. Both fields are
   constant from a cell to the boundary of its layer and clamped. Every
   stage also gives the factor of safety of its critical circle with the
   other choice.
9. **Seeds and threads.** A seed gives the same slip plane and the same
   Monte Carlo result on any number of threads. All random numbers are
   drawn up front in a fixed order. The grid search has no random
   numbers; its circles are ordered by x of the centre, then y, then
   tangent line, and of equal factors of safety the first wins.
10. **Pore pressure from heads.** Along a vertical the head is piecewise
    linear in elevation: the phreatic level at the phreatic line,
    `head_above` and `head_below` at a reference line, constant below the
    lowest line; `u = GAMMA_W * (head - y)`. Zero above the phreatic line
    and wherever it comes out negative, unless suction is on. A reference
    line at or above the phreatic level at an x is not used there. A
    pore pressure field is the full pore pressure and replaces this
    inside the soils it covers; the phreatic line still sets unit weights
    and free water. Free water acts normal to the surface, and on a
    vertical step it acts on the slice at the high side.
11. **Strength and yield stress.** `sigma_v' = sigma_v - u` at the
    middle of the slice base, not clamped in the result; the undrained
    models use `max(sigma_v', 0)`. The yield stress is never below
    `sigma_v'`; without state the soil is normally consolidated. Formulas
    as in the D-Stability manual 2024.01: Mohr-Coulomb with dilatancy
    (6.1; default `psi = phi`, unlike D-Stability's 0), SHANSEP (6.13),
    Su table as `table(sigma_y') * (sigma_v'/sigma_y')^(1-m)` (6.18). A
    state point holds for its whole polygon and goes before state lines;
    state lines are not extrapolated. Options that are off by default
    and then change nothing, each what D-Stability does: `extend` holds
    the value of the highest state line above it and of the lowest
    below it; `value_below` of a line makes the value jump there (a
    point on the line has the upper value); a state point can have a
    kind of its own (`State::with_point`); and in the case file a yield
    stress with `at_point` holds at the point, its polygon getting the
    POP `value - sigma_v'` of that point (not below 0, `sigma_v'` from
    `StageData::effective_stress` of the stage without its state).
    `strength_above` applies at and
    above the phreatic line and everywhere without water. An su field
    replaces undrained models only.
12. **Constraints on a slip plane.** `min_depth`: the highest slice,
    from the middle of its base to the surface, must be at least this
    high; `min_length`: the sum of the base lengths must be at least
    this. Both are 0 (off) by default and then change nothing. A slip
    plane that fails is rejected (`TooShallow`, `TooShort`), per body.
    `entry_zone` and `exit_zone` are intervals of x for the end of the
    body on the active side (the right end for sliding to the left) and
    on the passive side (`OutsideZone`). Spencer only:
    `min_base_angle`, the angle between two slice bases next to each
    other is at least this, 180 being straight (`TooSharp`), and
    `min_thrust_inside`, the share of the points of the thrust line
    inside the body (`ThrustOutside`). All off by default.
13. **Case file.** `check` and `run` refuse the same files with the same
    message: everything a run can reject as input is checked when the
    file is read. That is why water lines must span the whole model in a
    case file, though the core only needs them where a slip plane asks.
    A valid case without a result (`Rejected`, `NoSlipPlane`) is not a
    bad file.

14. **Coupled stage.** Built from a `SectionState` of isotache1d
    (`build_stage`); do not change these silently:
    - The base of a vertical does not move; cell thickness is
      `h0 * exp(-eps)` (natural) or `h0 * (1 - eps)` (linear), added
      from the base up. The strains are used, not the depths (at an
      output time the two are interpolated separately).
    - Fill height is `load / gamma_unsat` of the fill of the coupling,
      on the settled surface; below `TOL_GAP` there is no fill. Loads
      with `fill` must have its unit weights. A negative total load is
      refused, below `LOAD_TOLERANCE` = 1e-6 kPa (loads fitted to a
      level do not cancel exactly). Where the original surface lies `d` below the water
      level, the first `d` metres of fill are `gamma_sat - GAMMA_W` of
      load per metre and the rest `gamma_unsat` (`fill_height`): fill
      placed in water is in the settlement case as a load of its
      submerged weight. `d` is the original depth, never the settled
      one. With the surface at or above the water level nothing
      changes, bit for bit.
    - Unit weights of a piece with compression ratio `r = A0 / A`:
      `gamma_unsat * r` and `gamma_sat * r - GAMMA_W * (r - 1)`. A layer
      is cut into bands of at most `max_band` of original thickness (the
      same number at every vertical), a band into pieces between
      verticals, merged while their ratios differ at most `merge` from
      that of the first panel of the piece. A piece ends where its band
      has no thickness.
    - Pore pressure of a cell: `GAMMA_W * max(0, level - y_now)` plus
      `u_hydro - GAMMA_W * max(0, z0 - phreatic depth)` plus the excess
      pore pressure. Points at the top (no excess) and the base (no
      excess with a drained bottom) of each vertical; clamped. The field
      covers all soils but the fill; the water table is the phreatic
      line.
    - Verticals (`Coupling::verticals`): the ends, every kink of the
      surface, the layer bases and the loads, `FACE_OFFSET` = 1e-3 m
      outside a vertical face of a load, and at most `max_spacing` apart.
    - Stages (`coupled_run`): the times asked for, the end of every ramp
      (`Moment::Before`, the state at the load step) and one time step
      after every load placed at once (`Moment::After`), in order of
      time. A stage whose search finds no circle has no result and is
      not an error.
    - The stress check compares `sig_eff + pore pressure` of every cell
      with the weight of soil and water above it in the stage.
    - Loads and forbidden lines of the coupling (`Extras`) are put on
      every stage after it is built: a line load on the settled
      surface at its x, a degree of consolidation for every piece of
      the soil it names. They do not settle the soil or change its
      yield stress, and a forbidden line does not settle.
    - Any of the three methods searches a stage (`Search`); the factor
      of safety with the other choice of `su_stress` is that of the
      same slip plane.

15. **Spencer.** Effective interslice force of the left part on the
    right part `(E, s E tan(theta))`, `s` = +1 for sliding to the left
    and -1 to the right, one `theta` for all slices. Base forces act in
    the middle of the base. The pore water pressure on the two sides of
    a slice is a horizontal load of the slice, integrated along the side
    (`side_water`); the inclination does not apply to it. Do not go back
    to one angle on the total force: the infinite slope under water and
    with parallel flow then fail. `F` and `theta` make the rest force
    and the rest moment of the body zero, to `EQUILIBRIUM_TOLERANCE` =
    1e-10 of the loads; Newton from `theta` = 0, and a slip plane that
    does not converge is rejected (`NoConvergence`). The direction of
    sliding is the sign of `sum((W + V) sin(alpha) - H cos(alpha))`. A
    drained slice with a negative effective normal force keeps its
    cohesion only (`no_tension`). `e_left`, `e_right` and the thrust
    line are effective force and water together.
    Search: a point per `SearchPoint`, the first and last on the surface;
    differential evolution rand/1/bin with F = 0.7, CR = 0.9, reflection
    at the bounds, own xorshift generator; all draws of a generation are
    made before its slip planes are computed (see 9). A slip plane
    without a result counts as infinitely bad. `on_bound` when a value
    is within 1e-3 of 0 or 1.

16. **Uplift-Van.** Slip plane: `DualCircle`, the lower left quarter of
    the left circle, the tangent line between the centres, the lower
    right quarter of the right circle. The body is cut at the two
    centres (the bars). Each circular part: moment equilibrium about its
    centre with Bishop's `tau` (see 2 and 4) and a horizontal force on
    its bar; middle part: horizontal equilibrium with
    `tau = c + sigma_v' tan(phi)` or `su`. So
    `F = (R_l S_l / d_l + S_m + R_r S_r / d_r) / |D|`,
    `D = (M_r - P_r a_r) / d_r + (M_l + P_l a_l) / d_l + P_r - P_l - H`,
    and the sign of `D` is the direction of sliding (symbols in
    `docs/theory/uplift-van.md`). The pore water on a bar is
    `side_water` of Spencer, a force of its own. The effective force on
    the passive bar acts at a third of the bar; on the active bar where
    the moments on the middle part about the tangent line put it, kept
    between the tangent line and the surface (`arm_limited`), and at a
    third when a bar force is a pull (`tension`). `F` and the arm are
    iterated together from 1 and a third, to `F_TOLERANCE` and 1e-8 m,
    at most 500 steps. Only a body that reaches over both centres is
    computed (`NotBothCircles`). Two equal circles on one centre give
    Bishop. Search: five values (left x, left y, right x, right y,
    tangent line), each in its interval, with the optimiser of 15; a
    slip plane with the right centre left of the left one has no
    result; a fixed value is never on a bound.

17. **Loads and degrees of consolidation.** A uniform load is a
    vertical force on every slice it stands on, at the middle of the
    part on that slice; a line load is a force on the slice it stands
    on when it lies on or above the slip plane, `F cos(angle)` down and
    `F sin(angle)` towards +x, `angle` with the vertical and positive
    towards +x (`Slice::load_v` and so on; the methods use `top_v()`,
    free water and loads together). Load edges are slice boundaries.
    The stress below a load is that of the D-Stability manual (9.6,
    9.9), with `MIN_SPREAD_WIDTH` = 0.01 m, added to `sigma_v` at the
    middle of the base. Excess pore pressure at a point in a soil,
    below the phreatic line only: `(1 - U)` times the stress of each
    load, plus `(1 - U)` times the effective weight (unsaturated above
    the phreatic level, submerged below) of each soil above the point,
    `U` per pair of soils; a soil that is not named has 100 %. It is
    added to `u` of the slice and to the pore water on the sides of
    slices and on the bars. In a soil with a pore pressure field the
    excess of the loads is added to the field, and that of the weight
    of soil is not: the field has it.
    Do not make the force on the slices the spread stress: a load must
    equal a block of soil of the same weight
    (`a_load_is_a_block_of_soil_with_the_same_weight`).
18. **Stages.** The yield stress at the base of a slice is at least
    the yield stress every earlier stage had at that point (same
    coordinates): what that stage's state gives on its own effective
    vertical stress, loads and excess pore pressure included, and at
    least that stress (`StageData::yield_stress`). Where the earlier
    stage had no soil it leaves nothing. In a case file a stage is a
    copy of the one before it with the parts it gives replaced whole;
    the state is not copied. A stage without a slip plane is reported
    and is not an error when the case has more than one stage.

19. **Monte Carlo.** Six standard normal numbers per soil with a
    variation and per realisation, in the order `c`, `phi`, `s`, `m`,
    `su`, `pop`, used or not, all drawn before anything is computed
    (see 9). `c`, `phi`, `s`, `m`, `su`: the value times
    `exp(sigma z - sigma^2 / 2)`, `sigma^2 = ln(1 + cov^2)`; `phi` at
    most 89 degrees, the dilatancy angle at most `phi`, `m` at most 1.
    POP: the value times `max(0, 1 + cov z)`, in state points of kind
    `pop` only, by the soil of their polygon. A coefficient of
    variation of 0 leaves a parameter bit for bit. A soil is the same
    in all stages of a realisation. The realisations run on the
    critical slip plane of the mean run unless `search` is on. The
    quantiles are linear between sorted values, over the realisations
    that have a factor of safety. Joint with isotache1d: the settlement
    draws are those of `isotache1d::monte_carlo` for the same seed
    (four per soil: permeability, b, c, POP; a test holds this bit for
    bit), the strength draws come from the stream `seed ^
    STRENGTH_STREAM`, and POP varies in the settlement case only.

## Branches

A branch is named after the work on it, in lower case with hyphens:
`wp9-uplift-van`, `fix-thrust-line`, `docs-coupled-run`. One work package
or one fix per branch. Do not use a generated name such as
`claude/determined-maxwell-4vvp2e`; when a tool hands out such a name, make
a branch with a proper name instead and open the pull request from that.

## Rules for changes

- Every new feature needs a test against a closed-form solution or an
  independent calculation, not only a regression number.
- Tolerances are set from the precision of the reference before the test is
  run. If a verification test fails, the change is wrong; do not loosen the
  tolerance. A benchmark that does not come out goes into
  `benchmarks/README.md` with its cause.
- The core crate stays free of third-party dependencies.
- A change to a result type or to the case file that Python users see
  updates `crates/py`, its tests, `docs/guide/python-api.md` and, when it
  shows there, the notebook.
- No `unwrap()`/`panic!` on user input. Core functions that take input
  return `Result<_, Error>`; a new input field gets a validation rule and a
  test, and a new field of the case file an entry in `bad_cases()` of
  `crates/cli/tests/cases.rs` and a line in `docs/guide/case-file.md`
  (for the coupling file: `bad_couplings()` of
  `crates/cli/tests/coupled.rs` and `docs/guide/coupled.md`).
- An option that is off leaves results bit-for-bit unchanged.
- Soil parameters in the examples and in tests are illustrative, not site
  data, unless a validation case names their source.
- Documentation: a number in a page comes from a script in the repository;
  rerun the script when the model changes and update the page. A value
  presented as measured or published names its source, and says so when it
  was read from a figure. A change in behaviour or input updates the user
  guide and the limitations page.
- Reference values from the literature are checked against the source
  before they go into a test; the list in `docs/requirements.md` was
  written from memory.
- Files of D-Stability that carry no licence are not committed; only what
  is derived from them (our own case files, reference numbers as CSV that
  name the file they come from).
