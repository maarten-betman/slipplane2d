# Monte Carlo

A Monte Carlo run computes the factor of safety many times, each time with strength parameters drawn around the values of the case. It gives the 5 %, 50 % and 95 % quantiles of the factor of safety, its mean, and the share of the realisations below 1.0, per stage.

## What varies

A soil with a `variation` has a coefficient of variation \( V \) (standard deviation over mean) for one or more of its parameters. The value in the case is the mean.

| Parameter | Distribution |
| --- | --- |
| `c`, `phi`, `s`, `m`, `su` | lognormal: the value times \( \exp(\sigma z - \sigma^2 / 2) \), with \( \sigma^2 = \ln(1 + V^2) \) and \( z \) standard normal |
| `pop` | normal: the value times \( 1 + V z \), cut off at zero |

`su` is the strength of the `su` model, with its increase with depth, and the values of an Su table. `phi` stays below 89 degrees, the dilatancy angle at or below `phi`, and `m` at or below 1; the result counts the realisations in which a parameter was held.

A soil has the same parameters everywhere in one realisation, and in every stage. Unit weights, water and geometry do not vary. Parameters of different soils, and different parameters of one soil, are independent.

The POP varies where it is given: in state points of kind `pop`. A state point holds for its polygon, so its POP gets the factor of the soil of that polygon. In a case with stages the POP of the first stage varies and the later stages inherit it through the yield stress.


![Distribution of the factor of safety of the example](../assets/figures/montecarlo_hist.png)

The figure shows the 2000 realisations of the example, in which the strength ratio (coefficient of variation 0.15) and the POP (0.3) of the peat and the clay vary.

## Which slip plane

By default every realisation is computed on the critical slip plane of the case with its mean values. That is fast (2000 realisations of the example in 0.3 s) and is how a probabilistic run is usually done.

With `search = true` every realisation has its own search. Its factor of safety is then never above that of the fixed slip plane, because the search can only find something lower. That is the factor of safety of the slope and not of one slip plane, at the price of a full search per realisation.

## Seed

All random numbers are drawn before anything is computed: six per soil with a variation and per realisation, in a fixed order (`c`, `phi`, `s`, `m`, `su`, `pop`), used or not. So:

- the same seed gives the same result on any number of threads;
- switching one variation on leaves the draws of the others as they were;
- more realisations go on where fewer stopped.

## Coupled with isotache1d

In a coupled run one realisation drives both models. It draws

- the settlement parameters of the soils that have a `variation` in the settlement case (`kv`, `kh`, `b`, `c` and `pop`, as `isotache mc` does), and
- the strength parameters of the soils that have a `variation` in the coupling file (`c`, `phi`, `s`, `m`, `su`).

The settlement run of that realisation gives its settled geometry, its pore pressure and its yield stress; the stability stages are built on them with its strengths. A soil that is soft in a realisation has also settled as a soft soil in it, and a low permeability shows as a high pore pressure in the same realisation.

The POP varies in the settlement case and not in the coupling, because the yield stress of a coupled run comes from the settlement model.

The settlement realisations are those `isotache1d` itself makes for the same seed: a test runs both and finds the same percentiles of settlement, bit for bit. The strength draws use another stream of the same seed, so that they are independent of the settlement draws.

Every realisation runs the settlement model once: about a second for the example, which makes 200 realisations take about 80 s on four cores.


![P5 to P95 of the factor of safety against time, joint Monte Carlo of the coupled example](../assets/figures/coupled_mc.png)

The band is widest just after a lift, when the strength rests on the yield stress and the pore pressure of the settlement run.

## Checks

| Check | Reference | Result |
| --- | --- | --- |
| The numbers and the lognormal factor | mean 0 and standard deviation 1; mean 1 and the coefficient of variation asked for | within 1 % on 200 000 and 400 000 numbers |
| A variation of zero | the soils of the case | equal, bit for bit |
| `phi` = 0, `su` with a coefficient of variation of 0.25, 20 000 realisations | lognormal in closed form: every realisation is the mean run times its factor; median \( F / \sqrt{1 + V^2} \), the 5 % and 95 % quantiles, and the share below 1 from the normal distribution | every realisation to 1e-9; median within 1 %, quantiles within 2 %, share within 0.012 |
| A variation on a parameter the soil does not have | the case itself | every realisation equal |
| A small variation | the case itself | median within 0.5 % |
| A search per realisation | the fixed slip plane | never above it |
| The settlement cases of a joint run | `isotache1d::monte_carlo` with the same seed | the same percentiles of settlement, bit for bit |
| One joint realisation | its own coupled run with its own strengths | equal |
| The same seed twice; two seeds | the same values; other values with the same median within 2 % | holds |

## Limits

- Parameters are independent. There is no correlation between soils or between parameters, and none between a strength parameter and a settlement parameter of the same soil.
- No spatial variability: a soil is uniform in a realisation.
- Unit weights, water levels, loads and geometry do not vary.
- A share below 1 of zero says only that none of the realisations failed. A small probability of failure needs many realisations, or another method: there is no FORM or importance sampling.
- A fixed slip plane is the critical one of the mean run; a realisation can have a lower one elsewhere. `search = true` finds it.
