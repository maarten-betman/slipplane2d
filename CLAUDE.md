# slipplane2d

2D limit-equilibrium slope stability for soft soil, in Rust: Bishop,
Uplift-Van and Spencer with a search for the critical slip plane, drained
and undrained shear strength, and a coupling that takes settled geometry,
pore pressure and undrained shear strength from an
[isotache1d](https://github.com/maarten-betman/isotache1d) run. Comparable
in scope to Deltares D-Stability.

The requirements are in `docs/requirements.md`, the roadmap in `PLAN.md`.
Work through the plan one work package at a time.

**Status:** WP0 to WP3 are done (workspace, geometry, slices, water,
strength). No
factor of safety is computed yet; see "Current state" in `PLAN.md`.

## Commands

```
cargo test --release                              # must pass before and after every change
cargo clippy --workspace --all-targets -- -D warnings
```

The binary `slipplane` has no commands yet (WP5).

## Layout

Cargo workspace, as isotache1d.

- `crates/core` (`slipplane2d`): the model, no third-party dependencies
  - `src/geometry.rs` soils, polygons and their validation (`Geometry::new`),
    conversion from layers with base polylines (`Geometry::from_layers`),
    the soil column at an x, the total vertical stress at a point
  - `src/slip.rs`     slip planes: circle or polyline
  - `src/slice.rs`    where a slip plane cuts the soil (`sliding_range`) and
    the slices above it (`slices`)
  - `src/strength.rs` strength models (`Strength`), the yield stress of a
    stage (`State`), strength at the base of a slice (`base_strength`)
  - `src/water.rs`    phreatic line, reference lines with heads, free
    water, `Field` on verticals and pore pressure from it
  - `src/error.rs`    `Error::{InvalidInput, Rejected}`, the reasons to
    reject a slip plane (`Reject`) and the validation helpers
  - `tests/`          geometry and slices against plane geometry and hand
    calculations (`geometry.rs`, `slices.rs`), heads, fields and free water
    (`water.rs`, with Archimedes on the sliding body), every strength
    model against its formula (`strength.rs`), one test per validation rule
    and per reason to reject (`validation.rs`)
- `crates/cli` (`slipplane-cli`, binary `slipplane`): a stub until WP5;
  serde, toml and clap will live here
- `.github/workflows/rust.yml`: tests and clippy on pull requests and on
  pushes to main
- `docs/theory/geometry.md`: the rules of geometry and slices;
  `docs/theory/water.md`: pore pressure and free water;
  `docs/theory/strength.md`: strength models and yield stress;
  `docs/guide/limitations.md`: what the package does not do

Planned, not there yet:

- `crates/couple`: builds stages from an isotache1d result; depends on
  `core` and on the `isotache1d` crate
- `crates/py`: PyO3 bindings
- `validation/<id>/`: case files, reference values as CSV with their
  origin, `plot.py`
- `benchmarks/README.md`: benchmark results and the not-reproduced table

## Units

m, kPa, kN/m3. `GAMMA_W = 9.81`. Elevation `y` is positive upwards, `x`
is horizontal. Compression and compressive stress are positive. These are
the units of isotache1d; isotache1d's depth `z` (positive downwards from
the original surface) is converted to elevation in the coupling crate and
nowhere else.

## Numerical conventions that must not change silently

Conventions 1, 3, 6 and 7 are fixed (WP1), 5 and 10 in WP2, 11 in WP3. The others are fixed in the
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
   rises towards +x, whatever the direction of sliding. The methods apply
   the direction of sliding (to be fixed with Bishop in WP4).
2. **Factor of safety.** Available over mobilised shear strength, the same
   along the whole slip plane, for all methods; with the convergence
   tolerance of its iteration. (WP4)
3. **Where strength is evaluated.** At the middle of the slice base, with
   the soil found there. A point on the boundary between two polygons
   belongs to the upper one.
4. **Tension and negative effective stress.** Which quantity is clamped,
   and at what value; steep negative base angles in Bishop. Reported per
   slice when it happens. (WP4)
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
   it cuts off no soil, cuts off more than one body (it comes out at the
   surface and goes in again), leaves the model through a side or the
   base, or does not start and end on the surface (a polyline with an end
   off the surface, a circle whose lower half ends inside the soil).
   Touching the base of the model is allowed. Forbidden lines follow in
   WP10.
8. **Coupled strength.** In a coupled run `su` comes from the effective
   vertical stress and the yield stress of isotache1d
   (`su = S * sig_eff * (sigma_y / sig_eff)^m`, with
   `sigma_y = sigp0 * exp(eps_vp / (b - a))`), not from the slice weight,
   unless the option for the slice weight is on. See
   `docs/requirements.md`, section 4.4.
9. **Seeds.** A seed gives the same slip plane and the same Monte Carlo
   result on any number of threads. All random numbers are drawn up front
   in a fixed order.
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
  test.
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
