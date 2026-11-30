# slipplane2d

2D limit-equilibrium slope stability for soft soil, written in Rust. It is
the companion of [isotache1d](https://github.com/maarten-betman/isotache1d),
a settlement model: a coupled run gives the factor of safety at every load
stage, on the settled geometry and with the pore pressure and the undrained
shear strength that the settlement model computed.

- Bishop with a grid search, Uplift-Van and Spencer with a search for the
  critical slip plane
- Mohr-Coulomb, SHANSEP and Su table shear strength, with POP, OCR or yield
  stress from state points and state lines
- pore pressure from a phreatic line and head lines, with degrees of
  consolidation
- uniform and line loads, construction stages, constraints on the slip plane
- coupling with isotache1d: factor of safety against time
- Monte Carlo over the strength parameters, alone and joint with the
  settlement model
- command line program `slipplane` and Python package `slipplane_stability`

Documentation: <https://maarten-betman.github.io/slipplane2d/>

The scope follows Deltares D-Stability. Not in the model: finite elements,
3D, deformations, reinforcement, a user interface. The package is built
from source; it is not on crates.io or PyPI.

Units: m, kPa, kN/m3. Soil parameters in the examples and tests are
illustrative, not site data, unless a validation case names their source.

## Example

```
cargo run --release -- run examples/embankment.toml
python3 scripts/plot.py out embankment.png
```

![Example: embankment on peat and clay with its critical slip circle](docs/assets/figures/embankment.png)

A coupled run on an embankment built in three lifts:

```
cargo run --release -- coupled examples/coupled/settlement.toml examples/coupled/coupling.toml
python3 scripts/plot_stages.py out coupled.png
```

![Example: factor of safety against time for an embankment in three lifts](docs/assets/figures/coupled.png)

From Python:

```python
import slipplane_stability as sp

res = sp.run("examples/embankment.toml")
res.fs                 # 1.287
res.slices["tau"]      # NumPy array, one value per slice
```

The other examples (uplift below a dike, stages in one file, settlement,
strength gain and stability of a staged construction, a marine
reclamation with fill placed in water, a notebook)
are on the [examples page](https://maarten-betman.github.io/slipplane2d/examples/).

## Validation

| Check | Result |
| --- | --- |
| Published benchmarks (ACADS, Fredlund and Krahn, James Bay) | within 1 % of the published values |
| D-Stability on its own tutorial, Bishop | within 0.001 |
| D-Stability on its own tutorial, Spencer | up to 0.03 lower, by a known difference in the method |
| D-Stability, Uplift-Van | not compared yet |
| Muar trial embankment, which failed | 1.07 |
| Ballina trial embankment, which stood (coupled) | 1.76 at its lowest |

The numbers, their sources and what was not reproduced are in the
[validation overview](https://maarten-betman.github.io/slipplane2d/validation/)
and in [`benchmarks/README.md`](benchmarks/README.md).

## Commands

```
cargo test --release                              # must pass before and after every change
cargo run --release -- run examples/embankment.toml   # example case: result on screen + CSV files in out/
cargo run --release -- check <case.toml>          # validate a case file without computing
cargo run --release -- mc <case.toml>             # Monte Carlo: P5/P50/P95 of the factor of safety
cargo run --release -- coupled <settlement.toml> <coupling.toml>      # coupled run
cargo run --release -- coupled-mc <settlement.toml> <coupling.toml>   # joint Monte Carlo
cargo clippy --workspace --all-targets -- -D warnings

# Python bindings (not part of plain `cargo test`; need Python and maturin)
cd crates/py && maturin develop --release && python -m pytest python/tests
```

## Layout

- `crates/core`: the model, no third-party dependencies
- `crates/couple`: a stage of the stability model from a state of isotache1d
- `crates/cli`: the `slipplane` binary and the TOML case file
- `crates/py`: Python bindings (PyO3)
- `examples/`: the example cases and a notebook
- `validation/`: published cases and the comparison with D-Stability
- `benchmarks/README.md`: benchmark results and their sources
- `docs/`: source of the documentation site (Zensical)
- [`docs/requirements.md`](docs/requirements.md), [`PLAN.md`](PLAN.md),
  [`CLAUDE.md`](CLAUDE.md): requirements, work packages, conventions and
  rules for changes

## Licence

MIT, see [`LICENSE`](LICENSE).
