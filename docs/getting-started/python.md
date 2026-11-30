# First run with Python

The package `slipplane_stability` runs the same cases as the command line
program and returns the results as NumPy arrays. Build it first:
[Installation](installation.md). The notebook `examples/stability.ipynb`
is a longer tour of the same functions.

## One case

```python
import slipplane_stability as sp

res = sp.run("examples/embankment.toml")
res.fs                     # 1.287
res.slip_plane             # {"xc": 9.0, "yc": 5.5, "r": 10.5}
print(res.summary())       # what `slipplane run` prints
```

The slices are a dict of arrays with one value per slice:

```python
s = res.slices
s["tau"]                   # shear strength [kPa]
s["sigma_v_eff"]           # effective vertical stress at the middle of the base [kPa]
s["soil"]                  # list of soil names
```

![Slices above the critical circle of the example and the forces on one slice](../assets/figures/theory_slices.png)

## A case as a dict

A case can be a dict with the layout of the case file. This changes the
example and runs it again:

```python
import tomllib

with open("examples/embankment.toml", "rb") as f:
    case = tomllib.load(f)

case["water"]["phreatic_level"] = 0.0      # water at the surface
sp.run(case).fs                            # 1.153
```

## The search

`res.overview` holds every circle that was tried:

```python
import numpy as np

o = res.overview                           # xc, yc, r, fs; NaN without a result
np.nanmin(o["fs"])                         # 1.287, the critical circle
```

![Lowest factor of safety per centre of the grid of the example](../assets/figures/bishop_overview.png)

## Stages

```python
for stage in sp.run_stages("examples/stages.toml"):
    print(stage.name, stage.fs)
```

## Coupled with a settlement case

```python
res = sp.coupled("examples/coupled/settlement.toml", "examples/coupled/coupling.toml")
res.times                  # time of every stage [day]
res.fs                     # factor of safety per stage
res.stage(3).slices        # the critical circle of stage 3
```

## Monte Carlo

```python
mc = sp.monte_carlo("examples/embankment.toml")
mc.p5, mc.p50, mc.p95      # per stage
mc.values                  # every realisation, shape (stages, realisations)
```

![Distribution of the factor of safety of the example](../assets/figures/montecarlo_hist.png)

All functions and result types are on the page
[Python API](../guide/python-api.md).
