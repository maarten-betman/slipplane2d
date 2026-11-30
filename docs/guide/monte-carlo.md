# Monte Carlo

A Monte Carlo run gives the 5 %, 50 % and 95 % quantiles of the factor of
safety for strength parameters that vary around the values of the case.
What varies, with which distribution, is on the theory page
[Monte Carlo](../theory/montecarlo.md).

## A case

```toml
[[soil]]
name = "peat"
# ...
variation = { s = 0.15, pop = 0.3 }   # coefficients of variation of c, phi, s, m, su, pop

[monte_carlo]
realisations = 2000   # default 1000
seed = 1              # default 0
search = false        # default; true searches the slip plane in every realisation
```

`slipplane mc` runs the case with its values, and then once per realisation with the parameters of the soils that have a `variation` drawn around those values. A parameter that is not named does not vary. `pop` needs a state point of kind `pop` in a polygon of that soil, and no state lines. `run` and `check` ignore both tables, apart from checking them.

```
Monte Carlo: 2000 realisations, seed 1, on the critical slip plane of the case
stage  name                            F       P5      P50      P95     mean     F < 1
    1  stage 1                     1.287    1.082    1.281    1.522    1.290     0.4 %
note: in 3 realisations a parameter was held at its limit (phi at 89 degrees, m at 1 or POP at 0)
```

![Distribution of the factor of safety of the example](../assets/figures/montecarlo_hist.png)

The figure shows the 2000 realisations of the example. Four in a thousand
lie below 1. It is drawn by `docs/scripts/figures.py`.

It writes `montecarlo.csv` (one line per stage: the factor of safety of the case, P5, P50, P95, mean, the share below 1, the number of realisations and of those without a slip plane) and `realisations.csv` (the factor of safety of every realisation, one column per stage).

## From Python

```python
import slipplane_stability as sp

mc = sp.monte_carlo("examples/embankment.toml")
mc.p5, mc.p50, mc.p95      # per stage
mc.below_one               # share of the realisations below 1
mc.values                  # every realisation, shape (stages, realisations)
```

## Coupled with isotache1d

```
slipplane coupled-mc <settlement.toml> <coupling.toml> [-o out] [--no-files]
```

One realisation drives both models. The settlement parameters vary as the settlement case says (`variation = { kv, kh, b, c, pop }` in its soils), the strength parameters as the coupling file says:

```toml
[[soil]]
name = "clay"
strength = { model = "shansep", s = 0.25, m = 0.80 }
variation = { s = 0.15 }      # c, phi, s, m, su; also in [fill]

[monte_carlo]
realisations = 200   # default 1000
seed = 1
search = false       # true: a search in every realisation
```

`pop` is not a key here: the POP varies in the settlement case. `realisations` and `seed` of the coupling file hold for both models; those of the settlement case are not used. The command prints one line per stage with the factor of safety of the mean run, P5, P50, P95, the mean and the share below 1, and writes `montecarlo.csv` and `realisations.csv`. Every realisation runs the settlement model once, so count on a second per realisation and per core for a case like the example.

![P5 to P95 of the factor of safety against time, joint Monte Carlo of the coupled example](../assets/figures/coupled_mc.png)

On the coupled example with 200 realisations the median is lowest when the
second lift is complete, at day 140: P50 1.125, P5 0.926 and P95 1.367,
with 15.5 % of the realisations below 1. The run with the values of the
case gives 1.165 there.

## Reading the result

- The quantiles are those of the realisations that have a factor of safety.
- A share below 1 of zero says only that none of the realisations failed.
  A small probability of failure needs many realisations.
- By default every realisation is computed on the critical slip plane of
  the case. With `search = true` every realisation has its own search,
  and its factor of safety is never above that of the fixed slip plane.
- Parameters of different soils are independent, and a soil is uniform in a
  realisation. See [Limitations](limitations.md#monte-carlo).
