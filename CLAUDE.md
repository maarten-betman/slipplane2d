# slipplane2d

2D limit-equilibrium slope stability for soft soil, in Rust: Bishop,
Uplift-Van and Spencer with a search for the critical slip plane, drained
and undrained shear strength, and a coupling that takes settled geometry,
pore pressure and undrained shear strength from an
[isotache1d](https://github.com/maarten-betman/isotache1d) run. Comparable
in scope to Deltares D-Stability.

The requirements are in `docs/requirements.md`, the roadmap in `PLAN.md`.
Work through the plan one work package at a time.

**Status: nothing is built yet.** This file states the rules the code must
follow. Commands and layout are filled in by WP0.

## Planned layout

Cargo workspace, as isotache1d.

- `crates/core`: geometry, slices, water, strength models, the three
  methods, the searches, Monte Carlo, errors; no third-party dependencies
- `crates/couple`: builds stages from an isotache1d result; depends on
  `core` and on the `isotache1d` crate
- `crates/cli`: TOML schema, `run`, `check`, `mc`, `coupled`, output files;
  serde, toml and clap live here
- `crates/py`: PyO3 bindings
- `validation/<id>/`: case files, reference values as CSV with their
  origin, `plot.py`
- `benchmarks/README.md`: benchmark results and the not-reproduced table
- `docs/`: theory, user guide, validation, limitations

## Units

m, kPa, kN/m3. `GAMMA_W = 9.81`. Elevation `y` is positive upwards, `x`
is horizontal. Compression and compressive stress are positive. These are
the units of isotache1d; isotache1d's depth `z` (positive downwards from
the original surface) is converted to elevation in the coupling crate and
nowhere else.

## Numerical conventions that must not change silently

Each of these is fixed in WP0 or in the work package that first needs it,
written down here with its value, and tested.

1. **Slice base angle and direction of sliding.** One sign convention for
   the base angle, for both slip directions.
2. **Factor of safety.** Available over mobilised shear strength, the same
   along the whole slip plane, for all methods; with the convergence
   tolerance of its iteration.
3. **Where strength is evaluated.** At the middle of the slice base, with
   the soil found there.
4. **Tension and negative effective stress.** Which quantity is clamped,
   and at what value; steep negative base angles in Bishop. Reported per
   slice when it happens.
5. **Interpolation of fields.** First along the vertical between cell
   centres, then in x between verticals. No extrapolation.
6. **Total vertical stress at a point.** The weight of the column above it
   plus spread loads, on the geometry of the stage.
7. **Rejected, never repaired.** A slip plane that leaves the model or cuts
   a forbidden line is rejected.
8. **Coupled strength.** In a coupled run `su` comes from the effective
   vertical stress and the yield stress of isotache1d
   (`su = S * sig_eff * (sigma_y / sig_eff)^m`, with
   `sigma_y = sigp0 * exp(eps_vp / (b - a))`), not from the slice weight,
   unless the option for the slice weight is on. See
   `docs/requirements.md`, section 4.4.
9. **Seeds.** A seed gives the same slip plane and the same Monte Carlo
   result on any number of threads. All random numbers are drawn up front
   in a fixed order.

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
