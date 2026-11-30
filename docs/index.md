# slipplane2d

slipplane2d computes the stability of slopes in soft soil by limit
equilibrium: the factor of safety of a slip plane, and the slip plane with
the lowest one. It is the companion of
[isotache1d](https://maarten-betman.github.io/isotache1d/), a settlement
model. A coupled run takes the settled cross-section, the pore pressure and
the undrained shear strength from a settlement calculation and gives the
factor of safety at every load stage.

The solver is written in Rust. It is used through the command line program
`slipplane` or through the Python package `slipplane_stability`. A case is
one TOML file.

![The example case: embankment on peat and clay with its critical slip circle](assets/figures/embankment.png)

## What the model does

- **Three methods.** Bishop on circles with a grid search, Uplift-Van on
  two circles with a horizontal part, and Spencer on a slip plane of any
  shape. Each has a search for the critical slip plane.
- **Strength.** Mohr-Coulomb, SHANSEP, an Su table and an undrained
  strength given directly, with POP, OCR or yield stress from state points
  and state lines.
- **Water.** Pore pressure from a phreatic line and reference lines with
  heads, free water on the surface, and degrees of consolidation for loads
  and for layers of soil.
- **Loads and stages.** Uniform and line loads, construction stages that
  remember the yield stress, forbidden lines and constraints on the slip
  plane.
- **Coupling with isotache1d.** The factor of safety against time on a
  settlement case: settled geometry, pore pressure and strength gain come
  from the settlement run.
- **Monte Carlo.** P5, P50 and P95 of the factor of safety for random
  strength parameters, alone and joint with the settlement model.

The scope follows Deltares D-Stability. The theory pages give the equations
as they are in the code: [theory overview](theory/index.md).

## What the model does not do

- No finite elements, no deformations and no 3D.
- No reinforcement (geotextiles, nails), no earthquake loads, no trees.
- No FORM or other reliability method than Monte Carlo.
- No user interface.
- Not published on crates.io or PyPI: it is built from
  [the repository](https://github.com/maarten-betman/slipplane2d).

Read [Limitations](guide/limitations.md) before using results.

## Example results

The repository ships the example case `examples/embankment.toml`: an
embankment of 3 m on peat over soft clay, with the peat base dipping from
2 m depth on the left to 4 m on the right. A grid search of 12 375 circles
gives a factor of safety of 1.287 (figure above, drawn by
`scripts/plot.py`).

![Factor of safety against time of the coupled example and its lowest stage](assets/figures/coupled.png)

The coupled example, `examples/coupled/`, builds an embankment of 4 m in
three lifts on the same soils with isotache1d. The factor of safety is
lowest when a lift is complete, 1.165 after the second lift, and rises
while the soil consolidates. The figure is drawn by
`scripts/plot_stages.py`.

!!! note "Illustrative parameters"
    The soil parameters in the examples and in the tests are illustrative.
    They are not site data and the results are not a prediction for any
    site. The validation cases name the source of their parameters.

## Where to go next

| You want to | Page |
|---|---|
| Build the program | [Installation](getting-started/installation.md) |
| Run the example from the command line | [First run with the CLI](getting-started/quickstart.md) |
| Run the example from Python | [First run with Python](getting-started/python.md) |
| See worked cases | [Examples](examples/index.md) |
| Follow settlement, strength gain and stability of a staged embankment | [Staged construction](examples/staged-construction.md) |
| Follow a reclamation in water: sprayed fill, drains, a surcharge and a trimmed slope | [Marine reclamation](examples/marine-reclamation.md) |
| Write your own case | [Case file reference](guide/case-file.md) |
| Look up a command or an output file | [Command line](guide/cli.md), [Python API](guide/python-api.md) |
| Follow stability during construction | [Coupled run with isotache1d](guide/coupled.md) |
| Get a range instead of one number | [Monte Carlo](guide/monte-carlo.md) |
| Know the equations | [Theory](theory/index.md) |
| Know how the model was checked | [Validation](validation/index.md) |

## Licence

slipplane2d is released under the MIT licence. The licence text is in the
file `LICENSE` in the repository.
