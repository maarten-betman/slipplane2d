# slipplane2d

Slope stability for soft soil by limit equilibrium, planned as the companion
of [isotache1d](https://github.com/maarten-betman/isotache1d): a stability
check on the settled geometry, the pore pressure and the undrained shear
strength that the settlement model computed, at every load stage.

**Status: under construction.** Geometry, water, strength models and
Bishop's method with a grid search are built and tested (work packages 0 to
4 of the plan). They can be used from Rust; the case file, the command line
program and the Python package are not there yet.

Planned:

- Bishop, Uplift-Van and Spencer, each with a search for the critical slip
  plane
- Mohr-Coulomb, SHANSEP and Su table shear strength
- pore pressure from head lines, degrees of consolidation, or a computed
  field
- construction stages, loads, constraints on the slip plane
- coupling with isotache1d: factor of safety against time
- Monte Carlo over strength parameters
- a command line program and a Python package

The scope follows Deltares D-Stability, which is also the reference for the
comparison. Not planned: finite elements, 3D, deformations, a user
interface.

## Documents

- [`docs/requirements.md`](docs/requirements.md): requirements, the design
  of the coupling with isotache1d, and the validation plan
- [`PLAN.md`](PLAN.md): work packages and open decisions
- [`CLAUDE.md`](CLAUDE.md): conventions and rules for changes
- [`docs/theory/geometry.md`](docs/theory/geometry.md): geometry and slices
- [`docs/theory/water.md`](docs/theory/water.md): pore pressure and free water
- [`docs/theory/strength.md`](docs/theory/strength.md): strength models and yield stress
- [`docs/theory/bishop.md`](docs/theory/bishop.md): Bishop, the grid search and its checks
- [`benchmarks/README.md`](benchmarks/README.md): benchmark results and their sources
- [`docs/guide/limitations.md`](docs/guide/limitations.md): limitations

## Licence

MIT, see [`LICENSE`](LICENSE).
