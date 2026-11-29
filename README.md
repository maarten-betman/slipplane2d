# slipplane2d

Slope stability for soft soil by limit equilibrium, planned as the companion
of [isotache1d](https://github.com/maarten-betman/isotache1d): a stability
check on the settled geometry, the pore pressure and the undrained shear
strength that the settlement model computed, at every load stage.

**Status: under construction.** Geometry, slices, water and strength models are built and tested
(work packages 0 to 3 of the plan); no factor of safety is computed yet.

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
- [`docs/guide/limitations.md`](docs/guide/limitations.md): limitations

## Licence

MIT, see [`LICENSE`](LICENSE).
