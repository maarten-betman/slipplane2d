# Python API

The package `slipplane-stability` (module `slipplane_stability`) runs the same cases as the command line program and returns the results as NumPy arrays. The calculation is the Rust code; it releases the GIL.

It is not on PyPI yet. Build it from source:

```
cd crates/py
python -m venv .venv && source .venv/bin/activate
pip install maturin pytest
maturin develop --release
pytest python/tests
```

`examples/stability.ipynb` is a tour of the package: one case, a case as a dict, stages, Uplift-Van and a coupled run. Run it from the `examples` folder.

## Functions

A case is the path of a TOML [case file](case-file.md), or a dict with the same layout.

| Function | Returns |
| --- | --- |
| `run(case)` | a `StageResult`, for a case with one stage |
| `run_stages(case)` | a list of `StageResult`, one per stage |
| `check(case)` | the names of the stages; reads and validates without computing |
| `coupled(settlement, coupling)` | a `CoupledResult`; the two arguments are the settlement case of isotache1d and the [coupling](coupled.md), each a path or a dict |
| `monte_carlo(case)` | a `MonteCarloResult`: the soils with a `variation`, and `[monte_carlo]` |
| `coupled_monte_carlo(settlement, coupling)` | a `MonteCarloResult` of a coupled run, in which one realisation drives both models |

```python
import slipplane_stability as sp

res = sp.run("examples/embankment.toml")
res.fs                     # 1.287
res.slip_plane             # {"xc": 9.0, "yc": 5.5, "r": 10.5}
res.slices["tau"]          # shear strength per slice, a NumPy array
```

## StageResult

| Attribute | Content |
| --- | --- |
| `name`, `method` | name of the stage; `"bishop"`, `"uplift_van"` or `"spencer"` |
| `fs` | factor of safety; `None` when the stage has no slip plane |
| `reason` | why it has none; `None` when it has one |
| `direction` | `"left"` or `"right"` |
| `slip_plane` | dict. Bishop: `xc`, `yc`, `r`. Uplift-Van: the two centres, `tangent`, the radii, and the forces on the bars with their height. Spencer: `theta_deg`, and `points` for a slip plane through points |
| `plane` | the slip plane as the ends of the slice bases, shape (n + 1, 2) |
| `slices` | dict of arrays, one value per slice: `x_left`, `x_right`, `base_left`, `base_right`, `top_mid`, `width`, `alpha_deg`, `weight`, `sigma_v`, `u`, `sigma_v_eff`, `sigma_n_eff`, `tau`, `c`, `tan_phi`, `sigma_y` (NaN without a yield stress); `soil` and `model` are lists of names. Spencer adds `e_left` and `e_right`, Uplift-Van `part` |
| `thrust` | Spencer: the thrust line, shape (n, 2); else `None` |
| `overview` | a search: dict of arrays with every slip plane that was tried and its `fs` (NaN without a result); `None` without a search |
| `on_bound` | the lowest factor of safety lies on a bound of the search area |
| `polygons`, `surface` | the cross-section: a list of (soil name, points), and the surface line |
| `summary()` | what `slipplane run` prints |

Asking a stage without a slip plane for its slices raises `RuntimeError`.

## CoupledResult

| Attribute | Content |
| --- | --- |
| `times` | time of every stage in days |
| `fs`, `fs_other` | factor of safety per stage, and with the other choice of `su_stress`; NaN where no circle could be computed |
| `moments` | per stage `"time"`, `"ramp_end"` or `"after_load"` |
| `method` | `"bishop"`, `"uplift_van"` or `"spencer"` |
| `circles` | the critical circle per stage, shape (n, 3): `xc`, `yc`, `r`; NaN for the other methods than Bishop, whose slip plane is in `stage(i).slip_plane` |
| `max_settlement` | largest settlement of the surface per stage in m |
| `xs` | the verticals of the settlement run |
| `stage(i)` | stage `i` as a `StageResult`, with its settled cross-section |
| `len(result)` | number of stages |

## MonteCarloResult

| Attribute | Content |
| --- | --- |
| `names` | name of every stage |
| `times` | a coupled run: time of every stage in days; else `None` |
| `fs` | factor of safety with the values of the case, per stage |
| `p5`, `p50`, `p95`, `mean` | of the factor of safety over the realisations, per stage |
| `below_one` | share of the realisations below 1, per stage |
| `values` | every realisation, shape (stages, realisations); NaN without a slip plane |
| `realisations`, `clamped`, `search` | their number, how many had a parameter held at its limit, and whether every realisation was searched |

## Errors

| Exception | When |
| --- | --- |
| `ValueError` | the case is refused; the message is that of `slipplane check` |
| `OSError` | a file cannot be read |
| `RuntimeError` | the case is valid but has no slip plane (`run`); in `run_stages` and `coupled` such a stage is reported instead |

## With isotache-settlement

The two packages are separate distributions. `coupled` does not need `isotache-settlement` installed: the settlement model is compiled into this package, at the commit named in `PLAN.md`. Install `isotache-settlement` next to it to look at the settlement run itself; a case dict that works there works here as `settlement`.
