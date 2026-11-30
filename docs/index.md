# slipplane2d

2D limit-equilibrium slope stability for soft soil, written in Rust, with a command line program and a Python package. It is the companion of [isotache1d](https://maarten-betman.github.io/isotache1d/), a settlement model: a coupled run takes the settled cross-section, the pore pressure and the undrained shear strength from a settlement calculation and gives the factor of safety at every load stage.

![The example case: embankment on peat and clay with its critical slip circle](assets/figures/embankment.png)

## What it does

- Bishop on circles with a grid search, Uplift-Van on two circles with a horizontal part, and Spencer on a slip plane of any shape, each with a search for the critical slip plane
- Mohr-Coulomb, SHANSEP and Su table strength, with POP, OCR or yield stress from state points and state lines
- pore pressure from a phreatic line and reference lines with heads, with degrees of consolidation for loads and for layers of soil
- uniform and line loads, construction stages that remember the yield stress, forbidden lines and constraints on the slip plane
- a coupled run on an isotache1d settlement case: the factor of safety against time
- Monte Carlo over the strength parameters, alone and joint with the settlement model

The scope follows Deltares D-Stability. Not there: finite elements, 3D, deformations, reinforcement, earthquake loads, a user interface.

## Where to start

| | |
| --- | --- |
| Run a case | [Case file and command line](guide/case-file.md) |
| Stability during construction, from a settlement calculation | [Coupled run](guide/coupled.md) |
| From Python | [Python package](guide/python.md) |
| What a result rests on | The theory pages, starting with [geometry and slices](theory/geometry.md) |
| How far to trust it | [Validation](validation/index.md) and [limitations](guide/limitations.md) |

```
cargo run --release -- run examples/embankment.toml
python3 scripts/plot.py out embankment.png
```

The package is not on crates.io or PyPI; it is built from [the repository](https://github.com/maarten-betman/slipplane2d).
