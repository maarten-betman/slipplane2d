# slipplane2d

2D limit-equilibrium slope stability for soft soil, in Rust: Bishop,
Uplift-Van and Spencer with a search for the critical slip plane, drained
and undrained shear strength, and a coupling that takes settled geometry,
pore pressure and undrained shear strength from an
[isotache1d](https://github.com/maarten-betman/isotache1d) run. Comparable
in scope to Deltares D-Stability.

The requirements are in `docs/requirements.md`, the roadmap in `PLAN.md`.
Work through the plan one work package at a time.

**Status:** WP0 to WP5 are done: geometry, slices, water, strength, Bishop
with the grid search, the case file and the command line program. WP6
(the state that isotache1d hands over) is done in the isotache1d
repository. See
"Current state" in `PLAN.md`.

## Commands

```
cargo test --release                              # must pass before and after every change
cargo run --release -- run examples/embankment.toml   # example case: result on screen + CSV files in out/
cargo run --release -- check <case.toml>          # validate a case file without computing
cargo clippy --workspace --all-targets -- -D warnings

python3 scripts/plot.py out [figure.png]          # draw the files of a run (needs matplotlib)
python3 validation/bishop-reference/reference.py  # rewrite reference.csv (pure Python, under 10 s)
```

## Layout

Cargo workspace, as isotache1d.

- `crates/core` (`slipplane2d`): the model, no third-party dependencies
  - `src/geometry.rs` soils, polygons and their validation (`Geometry::new`),
    conversion from layers with base polylines (`Geometry::from_layers`),
    the soil column at an x, the total vertical stress at a point
  - `src/bishop.rs`   Bishop on a circle (`bishop`), the grid search with
    the moving grid and the safety overview (`bishop_search`), `Stage`
  - `src/slip.rs`     slip planes: circle or polyline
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
    forms, `reference.py` and ACADS 1(a) and 1(c) (`bishop.rs`), one test per validation rule
    and per reason to reject (`validation.rs`)
- `crates/cli` (`slipplane-cli`, binary `slipplane`): serde, toml and clap
  live here
  - `src/input.rs`    TOML schema, converted to core types (`Case`)
  - `src/output.rs`   the summary on the screen and the CSV files
  - `tests/cases.rs`  the example, the ACADS cases, the output files, one
    entry per rule of the case file, and `check` against `run`
- `examples/embankment.toml`: the example case, with every part of the
  case file commented; a CLI test holds its factor of safety (1.287)
- `scripts/plot.py`: draws the files of `slipplane run`;
  `docs/assets/figures/embankment.png` is its figure of the example
- `.github/workflows/rust.yml`: tests and clippy on pull requests and on
  pushes to main
- `docs/theory/geometry.md`: the rules of geometry and slices;
  `docs/theory/water.md`: pore pressure and free water;
  `docs/theory/strength.md`: strength models and yield stress;
  `docs/theory/bishop.md`: Bishop, the grid search and its checks;
  `docs/guide/case-file.md`: the case file, the commands and the
  output files; `docs/guide/limitations.md`: what the package does not do

- `validation/acads/`: ACADS problems 1(a) and 1(c) as case files, with
  `reference.csv` (published values, their source, the accepted range);
  a CLI test runs them
- `validation/bishop-reference/`: `reference.py`, an independent
  calculation in pure Python (phi = 0 stability numbers, Bishop on one
  circle), and its output `reference.csv`; the Bishop tests quote it
- `benchmarks/README.md`: benchmark results, their sources, and the
  not-reproduced table

Planned, not there yet:

- `crates/couple`: builds stages from an isotache1d result; depends on
  `core` and on the `isotache1d` crate
- `crates/py`: PyO3 bindings
- `validation/<id>/`: case files, reference values as CSV with their
  origin, `plot.py`

## Units

m, kPa, kN/m3. `GAMMA_W = 9.81`. Elevation `y` is positive upwards, `x`
is horizontal. Compression and compressive stress are positive. These are
the units of isotache1d; isotache1d's depth `z` (positive downwards from
the original surface) is converted to elevation in the coupling crate and
nowhere else.

## Numerical conventions that must not change silently

Conventions 0, 1, 3, 6 and 7 are fixed (WP1), 5 and 10 in WP2, 11 in WP3,
2, 4 and 9 (searches) in WP4. The others are fixed in the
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
   the field covers is an error.
6. **Total vertical stress at a point.** The weight of the soil column
   above it on the geometry of the stage: unsaturated unit weight above
   the phreatic line, saturated below, zero above the surface
   (`Geometry::total_vertical_stress`), plus `GAMMA_W` times the depth of
   free water above it (`Slice::sigma_v`). Spread loads (WP10) are added
   to it. On a vertical boundary the column just right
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
   `taylor_stability_numbers`). Forbidden lines follow in WP10.
8. **Coupled strength.** In a coupled run `su` comes from the effective
   vertical stress and the yield stress of isotache1d
   (`su = S * sig_eff * (sigma_y / sig_eff)^m`, with
   `sigma_y = sigp0 * exp(eps_vp / (b - a))`), not from the slice weight,
   unless the option for the slice weight is on. See
   `docs/requirements.md`, section 4.4.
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
    state lines are not extrapolated. `strength_above` applies at and
    above the phreatic line and everywhere without water. An su field
    replaces undrained models only.
12. **Constraints on a slip plane.** `min_depth`: the highest slice,
    from the middle of its base to the surface, must be at least this
    high; `min_length`: the sum of the base lengths must be at least
    this. Both are 0 (off) by default and then change nothing. A slip
    plane that fails is rejected (`TooShallow`, `TooShort`), per body.
13. **Case file.** `check` and `run` refuse the same files with the same
    message: everything a run can reject as input is checked when the
    file is read. That is why water lines must span the whole model in a
    case file, though the core only needs them where a slip plane asks.
    A valid case without a result (`Rejected`, `NoSlipPlane`) is not a
    bad file.

## Rules for changes

- Every new feature needs a test against a closed-form solution or an
  independent calculation, not only a regression number.
- Tolerances are set from the precision of the reference before the test is
  run. If a verification test fails, the change is wrong; do not loosen the
  tolerance. A benchmark that does not come out goes into
  `benchmarks/README.md` with its cause.
- The core crate stays free of third-party dependencies.
- No `unwrap()`/`panic!` on user input. Core functions that take input
  return `Result<_, Error>`; a new input field gets a validation rule and a
  test, and a new field of the case file an entry in `bad_cases()` of
  `crates/cli/tests/cases.rs` and a line in `docs/guide/case-file.md`.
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
