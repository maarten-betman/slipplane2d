# slipplane2d

Slope stability for soft soil by limit equilibrium, planned as the companion
of [isotache1d](https://github.com/maarten-betman/isotache1d): a stability
check on the settled geometry, the pore pressure and the undrained shear
strength that the settlement model computed, at every load stage.

**Status: under construction.** Bishop's method with a grid search, and
Uplift-Van and Spencer with a search for the slip plane, work from a TOML
case file, with Mohr-Coulomb, SHANSEP and Su table strength and pore
pressure from head lines, and so does the coupled run on an isotache1d
settlement case, with loads, degrees of consolidation, construction stages
and constraints on the slip plane, from the command line and from Python
and with a Monte Carlo over the strength parameters (work packages 0 to
13 of the plan). Compared with D-Stability on its own tutorial, Bishop
agrees within 0.001 and Spencer is up to 0.03 lower by a known difference
in the method; Uplift-Van has not been compared yet
([the comparison](docs/validation/dstability.md)). A trial embankment that
failed (Muar) comes out at 1.07, one that stood (Ballina, coupled) at 1.76
and more ([validation overview](docs/validation/index.md)).

```
cargo run --release -- run examples/embankment.toml
python3 scripts/plot.py out embankment.png
```

![Example: embankment on peat and clay with its critical slip circle](docs/assets/figures/embankment.png)

A coupled run: the factor of safety of an embankment built in three lifts,
on the settled geometry and with the pore pressure and strength of each
moment.

```
cargo run --release -- coupled examples/coupled/settlement.toml examples/coupled/coupling.toml
python3 scripts/plot_stages.py out coupled.png
```

![Example: factor of safety against time for an embankment in three lifts](docs/assets/figures/coupled.png)

Uplift below a dike: the slip plane of Uplift-Van follows the base of the
clay, where the head in the sand leaves no strength.

```
cargo run --release -- run examples/uplift.toml
python3 scripts/plot.py out uplift.png
```

![Example: dike on soft clay over sand, slip plane with a horizontal part](docs/assets/figures/uplift.png)

Stages in one file: an embankment in two lifts, with degrees of
consolidation and a traffic load.

```
cargo run --release -- run examples/stages.toml
python3 scripts/plot.py out/6_traffic stages.png
```

![Example: the last of six stages, traffic on the embankment](docs/assets/figures/stages.png)

From Python (built from source, see [`docs/guide/python-api.md`](docs/guide/python-api.md));
[`examples/stability.ipynb`](examples/stability.ipynb) is a notebook tour:

```python
import slipplane_stability as sp

res = sp.run("examples/embankment.toml")
res.fs                 # 1.287
res.slices["tau"]      # NumPy array, one value per slice
```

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
- [`docs/getting-started/`](docs/getting-started/installation.md): installation and a first run with the command line and with Python
- [`docs/guide/case-file.md`](docs/guide/case-file.md): the case file
- [`docs/guide/cli.md`](docs/guide/cli.md): the commands and the output files
- [`docs/guide/monte-carlo.md`](docs/guide/monte-carlo.md): Monte Carlo runs
- [`docs/examples/index.md`](docs/examples/index.md): the examples with their figures
- [`docs/theory/index.md`](docs/theory/index.md): overview of the theory
- [`docs/guide/coupled.md`](docs/guide/coupled.md): the coupled run, its coupling file and its output files
- [`docs/guide/python-api.md`](docs/guide/python-api.md): the Python package
- [`docs/theory/coupling.md`](docs/theory/coupling.md): what a coupled stage is made of
- [`docs/theory/geometry.md`](docs/theory/geometry.md): geometry and slices
- [`docs/theory/water.md`](docs/theory/water.md): pore pressure and free water
- [`docs/theory/strength.md`](docs/theory/strength.md): strength models and yield stress
- [`docs/theory/bishop.md`](docs/theory/bishop.md): Bishop, the grid search and its checks
- [`docs/theory/uplift-van.md`](docs/theory/uplift-van.md): Uplift-Van, its search and its checks
- [`docs/theory/spencer.md`](docs/theory/spencer.md): Spencer, the search for a slip plane and its checks
- [`docs/theory/loads-and-stages.md`](docs/theory/loads-and-stages.md): loads, degrees of consolidation, stages and constraints
- [`docs/theory/montecarlo.md`](docs/theory/montecarlo.md): Monte Carlo, alone and joint with the settlement model
- [`docs/validation/index.md`](docs/validation/index.md): the validation overview, with the field cases
- [`docs/validation/dstability.md`](docs/validation/dstability.md): the comparison with D-Stability, and [`validation/dstability/README.md`](validation/dstability/README.md): how to run it
- [`benchmarks/README.md`](benchmarks/README.md): benchmark results and their sources
- [`docs/guide/limitations.md`](docs/guide/limitations.md): limitations

## Licence

MIT, see [`LICENSE`](LICENSE).
