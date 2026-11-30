# Staged construction: settlement, strength gain and stability

An embankment of 5 m on soft soil cannot be built in one go: the soil is
not strong enough yet. Built in lifts, each lift consolidates the soil,
the soil gains strength, and the next lift becomes possible. Construction
starts with a working platform, from which the vertical drains are
installed. This example
follows that through with both models: isotache1d computes the settlement
and the strength gain, slipplane2d the stability at every moment.

The same embankment is computed twice, with waiting periods between the
lifts and without. Soil parameters are illustrative, not site data.

![Fill height, settlement, excess pore pressure and factor of safety against time, with and without waiting periods](../assets/figures/staged_construction.png)

## The case

| | |
|---|---|
| Ground | level at 0 m, water table at -0.5 m |
| Peat | 0 to -3 m |
| Clay | -3 to -10 m, on sand (drained) |
| Embankment | 5 m of fill, crest 10 m wide, slopes 1:3, toes at x = ±20 m |
| Fill | 18 kN/m3 above water, 20 kN/m3 saturated, \( \varphi \) = 32.5 degrees |
| Drains | 1.0 m triangular, x = ±24 m, to the sand, installed at day 30 from the working platform |
| Strength | SHANSEP: peat \( S \) = 0.40, \( m \) = 0.85; clay \( S \) = 0.25, \( m \) = 0.80; POP 10 kPa |

| Step | Fill to [m] | With waiting [day] | Without waiting [day] |
|---|---|---|---|
| Working platform | 1.0 | 0 to 10 | 0 to 10 |
| Drains installed | | 30 | 30 |
| Lift 1 | 2.5 | 40 to 70 | 40 to 70 |
| Lift 2 | 3.75 | 190 to 220 | 70 to 100 |
| Lift 3 | 5.0 | 340 to 370 | 100 to 130 |

The platform and the drains are the same in both schedules; they differ
in the 120 days of waiting after lift 1 and after lift 2.

The files are in
[`examples/staged-construction/`](https://github.com/maarten-betman/slipplane2d/tree/main/examples/staged-construction):
`settlement.toml` is an isotache1d case with the schedule with waiting,
`coupling.toml` gives the strengths and the search. The script `run.py`
makes the schedule without waiting from the same file.

## Settlement

The second panel of the figure shows the settlement at the centre. The
platform alone, on soil without drains, gives 0.11 m in 29 days. Once the
drains are in, the settlement speeds up, and each lift gives a new branch
of the curve. With waiting the settlement is 1.47 m before the second
lift, 1.99 m before the third and 2.64 m after 10 000 days. Without
waiting the end value is the same; the settlement only comes sooner.

The third panel shows the largest excess pore pressure at the centre.
Under the platform it stays at 19 kPa until the drains are installed: in
20 days without drains nothing drains away. With waiting it is 29, 27 and
20 kPa when the three lifts are complete, and it has dropped to 13 and
8 kPa before the next lift starts. Without waiting the three lifts add up:
51 kPa at day 130.

!!! note
    The embankment settles 2.6 m and the fill is not topped up in the
    model: the crest ends 2.4 m above the original ground level. To keep a
    crest level, add lifts to the settlement case.

## Strength gain

![Undrained shear strength against depth at three verticals and four times](../assets/figures/staged_construction_strength.png)

The undrained shear strength of a cell follows from its effective vertical
stress \( \sigma'_v \) and its yield stress \( \sigma'_y \):

\[
s_u = S\,\sigma'_v \left( \frac{\sigma'_y}{\sigma'_v} \right)^m
\]

Both come from the settlement run. While the excess pore pressure
dissipates, the effective stress rises, and once it passes the yield stress
the strength rises with it. The figure shows the strength with waiting, at
the start and at three later times.

| Place | Depth [m] | Start [kPa] | Day 189 [kPa] | Day 339 [kPa] | Day 10 000 [kPa] |
|---|---|---|---|---|---|
| Centre, x = 0 | 1.5 (peat) | 5.5 | 16.1 | 23.6 | 31.4 |
| | 6.0 (clay) | 7.6 | 11.4 | 16.7 | 22.2 |
| Under the slope, x = 12 m | 1.5 | 5.5 | 15.7 | 17.0 | 16.8 |
| | 6.0 | 7.6 | 10.2 | 12.7 | 14.0 |
| Near the toe, x = 17 m | 1.5 | 5.5 | 7.4 | 7.4 | 7.2 |
| | 6.0 | 7.6 | 8.1 | 8.8 | 9.2 |

Days 189 and 339 are the last day before the second and the third lift.

- **The gain is where the load is.** Under the crest the strength of the
  peat rises from 5.5 to 31.4 kPa. Near the toe it hardly changes.
- **The peat gains sooner than the clay.** It is more permeable, so its
  pore pressure is gone sooner. In the clay the strength at day 189 has
  risen most near its top and its base, where the water has the shortest
  way out.
- **A slip circle passes through all three zones.** That is why the
  stability gains less than the strength under the crest suggests.

## Stability

![Settled cross-section and critical circle when a lift is complete](../assets/figures/staged_construction_section.png)

The lowest panel of the first figure shows the factor of safety against
time. It drops while a lift is placed and rises while the soil
consolidates.

| Moment | With waiting | Without waiting |
|---|---|---|
| Platform complete, no drains yet | 1.537 (day 10) | 1.537 (day 10) |
| Lift 1 complete | 1.105 (day 70) | 1.105 (day 70) |
| Before lift 2 | 1.494 (day 189) | |
| Lift 2 complete | 1.182 (day 220) | 1.014 (day 100) |
| Before lift 3 | 1.361 (day 339) | |
| Lift 3 complete | 1.209 (day 370) | 0.985 (day 130) |
| Day 10 000 | 1.349 | 1.352 |

The platform of 1 m stands on the soil as it is, without drains, with a
factor of safety of 1.54. A first layer of 2 m on soil without drains
would not stand (0.85 in a trial run that is not part of the example):
that is why the platform is thin and the drains come
before the first lift.

With waiting the factor of safety is 1.1 or more at every moment, and
lowest when the first lift is complete. Without waiting the second lift
brings it to 1.01 and the third below 1: the embankment cannot be built
that way. After the pore pressure is gone both schedules end at the same
factor of safety.

The cross-sections show the settled geometry and the critical circle with
the shear strength at the base of every slice. Under the crest the peat
has gained strength; the part of the circle beside the embankment has
not.

## What the example leaves out

- **No lateral deformation.** The settlement model is one-dimensional per
  vertical. A factor of safety near 1.1 is where a real embankment shows
  horizontal movement and squeeze, which add settlement.
- **Drains are installed at once**, at day 30, over the whole width.
- **The waiting periods were chosen by trial.** The model does not find a
  schedule; it checks one.
- **No margin for uncertainty.** `slipplane coupled-mc` gives the spread
  for random soil parameters, see [Monte Carlo](../guide/monte-carlo.md).
- **The fill is not topped up**, see the note above.

See [Limitations](../guide/limitations.md) and
[Coupled stage](../theory/coupling.md).

## Run

From the repository root, with the command line program:

```
slipplane coupled examples/staged-construction/settlement.toml examples/staged-construction/coupling.toml
python3 scripts/plot_stages.py out staged.png
```

The whole example, with both schedules and the three figures of this page:

```
python3 examples/staged-construction/run.py
```

The script needs the Python packages of both models, `slipplane_stability`
and `isotache_settlement` (the Python package of isotache1d), numpy and
matplotlib. It prints the numbers of this page. A CLI test holds the
factors of safety (`staged_construction_example_holds_its_numbers`).
