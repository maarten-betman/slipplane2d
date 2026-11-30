# Marine reclamation: fill in water, drains and a trimmed slope

A reclamation on soft marine clay, with the seabed 7 m under water. The
fill is sprayed in thin layers until it comes near the water level, a
platform is placed on it, vertical drains are installed from the
platform, and a surcharge follows. The slopes are flat while the clay is
weak. After a waiting period the slope is trimmed back to 1:3 for the
revetment.

The design has two targets: the fill is at +3 m CD at the end of a life
of 50 years, and it settles at most 0.30 m in those 50 years. The level
of the surcharge, the spacing of the drains and the waiting period are
what the designer can change to get there.

The drains go on to the toe line of the final slope. The clay under the
final slope then consolidates under the flat construction slope, and
the strength it gains carries the steep slope later. The example
computes the case twice: with the drains to the final toe, and with the
drains to the final crest only. Soil parameters are illustrative, not
site data.

![Settled cross-sections of the reclamation with their critical circles](../assets/figures/marine_reclamation_section.png)

## The case

| | |
|---|---|
| Seabed | -7 m CD, level |
| Water level | 0 m CD |
| Upper marine clay | -7 to -11 m CD |
| Lower marine clay | -11 to -19 m CD, on sand (drained) |
| Fill | 18 kN/m3 above water, 20 kN/m3 saturated, \( \varphi \) = 32.5 degrees |
| Strength of the clay | SHANSEP, \( S \) = 0.25, \( m \) = 0.8; POP 5 kPa (upper) and 15 kPa (lower) |
| Drains | 1.0 m triangular, to the sand, from the left end of the model to x = 30 m |
| Final section | +3 m CD, crest at x = 0, slope 1:3, toe at x = 30 m |
| Construction slopes | 1:8 |

| Step | Level | Day |
|---|---|---|
| Sprayed in water, 12 layers of 0.5 m, one every 3 days | -1.5 m CD or above | 0 to 34 |
| Waiting | | 34 to 48 |
| Fill to the platform, crest at x = 34 m | +1 m CD | 48 to 68 |
| Drains installed from the platform | | 75 |
| Surcharge, crest at x = 4 m | +4.5 m CD at day 486 | 96 to 186 |
| Waiting period | | 186 to 486 |
| Slope trimmed to 1:3, top graded | +3 m CD after 50 years | 486 to 506 |

The platform reaches 4 m past the final toe, so that the drains can be
installed up to it. A slope of 1:7 gave a factor of safety of 1.09
during spraying in a trial run that is not part of the example; 1:8
gives 1.22.

The files are in
[`examples/marine-reclamation/`](https://github.com/maarten-betman/slipplane2d/tree/main/examples/marine-reclamation):
`make_case.py` writes `settlement.toml`, an isotache1d case;
`coupling.toml` gives the strengths and the search; `run.py` makes the
figures and prints the numbers of this page; `scan.py` prints the table
of the residual settlement.

## Fill placed in water

isotache1d has no free water above the surface. Free water adds the same
amount to the total stress and to the pore pressure, so the effective
stress in the clay is right without it. The fill must then load the clay
with its effective weight:

- Fill placed in water is a load of 20 - 9.81 = 10.19 kPa per metre,
  without `fill`.
- Fill placed above water is a load of 18 kPa per metre with `fill`, so
  that it loses weight when it settles below the water level
  (`submergence = true`).

The seabed is 7 m under water, so the first 7 m of fill at a place are
the first kind and the rest the second. The stability model does have
free water. It reads the loads the same way: up to the original water
depth a metre of fill is 10.19 kPa of load, above it 18 kPa. The fill is
then drawn at its real height, saturated below the water level, with the
water on top of it. See [what a coupled stage is made of](../theory/coupling.md).

## Making up for the settlement

The fill is placed to levels, and the seabed settles 2.9 m during
construction. The thickness of every stage therefore depends on the
settlement, and the settlement on the thickness. `make_case.py` runs the
settlement model, reads the settlement at every x, sets the thicknesses
and runs again, until the settlement changes less than 2 mm. That takes
five runs.

- **Spraying** stops after the first layer that brings the top to
  -1.5 m CD or above. Eleven layers of 0.5 m end at -1.56 m CD because
  the seabed has settled 0.06 m by then, so there are twelve.
- **The platform** is at +1 m CD when it is complete.
- **The surcharge** is at +4.5 m CD at the end of the waiting period.
  That takes 14.43 m of fill, and the top is at +5.39 m CD when the
  fill is complete.
- **The final level** is +3 m CD 50 years after trimming. The top is
  graded to +3.22 m CD when the slope is trimmed: 1.27 m of surcharge
  is taken off.

![Level of the fill, settlement and factor of safety against time](../assets/figures/marine_reclamation.png)

| Moment, at x = -30 m | Day | Fill [m] | Settlement [m] | Top [m CD] |
|---|---|---|---|---|
| Spraying stopped | 34 | 6.00 | 0.06 | -1.06 |
| Drains installed | 75 | 8.12 | 0.13 | +0.99 |
| Surcharge complete | 186 | 14.43 | 2.04 | +5.39 |
| Before trimming | 486 | 14.43 | 2.93 | +4.50 |
| After trimming | 506 | 13.16 | 2.93 | +3.22 |
| 50 years later | 18 756 | 13.16 | 3.16 | +3.00 |

Without drains the clay hardly settles: 0.13 m in 75 days. With the
drains and the surcharge it settles 2.8 m in the 411 days that follow.

## Residual settlement

The platform settles 0.22 m in the 50 years after trimming, against
0.30 m allowed. Clay that has carried more than it carries now creeps
slower, so what counts is how much surcharge is taken off and how far
the clay had consolidated under it. Three things set that: the level of the surcharge, the spacing of the
drains and the length of the waiting period. `scan.py` fits the fill
for twelve combinations:

| Surcharge at the end of the waiting period [m CD] | Drain spacing [m] | Waiting period [day] | Fill behind the crest [m] | Settlement in 50 years [m] |
|---|---|---|---|---|
| +3.5 | 1.2 | 300 | 13.19 | 0.44 |
| +3.5 | 1.2 | 450 | 13.32 | 0.33 |
| +3.5 | 1.0 | 300 | 13.31 | 0.33 |
| +3.5 | 1.0 | 450 | 13.40 | 0.25 |
| +4.5 | 1.2 | 300 | 14.31 | 0.33 |
| +4.5 | 1.2 | 450 | 14.44 | 0.22 |
| **+4.5** | **1.0** | **300** | **14.43** | **0.22** |
| +4.5 | 1.0 | 450 | 14.52 | 0.15 |
| +5.5 | 1.2 | 300 | 15.42 | 0.24 |
| +5.5 | 1.2 | 450 | 15.54 | 0.13 |
| +5.5 | 1.0 | 300 | 15.54 | 0.14 |
| +5.5 | 1.0 | 450 | 15.62 | 0.07 |

A surcharge to +3.5 m CD is at most 0.25 m above the level the top is
graded to (13.15 m of fill), and meets the target only with the closer
drains and the longer wait. From the first row, one metre more of
surcharge, drains at 1.0 m instead of 1.2 m, or 150 days more of waiting
each take 0.11 m off. The example uses +4.5 m CD with drains at 1.0 m
and 300 days. Nearly the same residual settlement comes from drains at
1.2 m and 450 days, or from +5.5 m CD with drains at 1.2 m and 300 days; which is cheapest depends
on the price of fill, drains and time. The table is on settlement only:
the stability of the chosen combination is checked below.

## Strength gain

![Undrained shear strength against depth at four verticals, with the drains to the toe and to the crest](../assets/figures/marine_reclamation_strength.png)

| Place | Depth below the seabed [m] | Start [kPa] | After trimming, drains to the toe [kPa] | After trimming, drains to the crest [kPa] |
|---|---|---|---|---|
| Behind the crest, x = -30 m | 2 | 3.3 | 37.8 | 37.8 |
| | 8 | 13.8 | 54.6 | 54.5 |
| Under the slope, x = 10 m | 2 | 3.3 | 34.1 | 3.4 |
| | 8 | 13.8 | 48.2 | 13.9 |
| Under the slope, x = 20 m | 2 | 3.3 | 29.1 | 3.4 |
| | 8 | 13.8 | 42.1 | 13.9 |
| At the toe, x = 28 m | 2 | 3.3 | 25.0 | 3.4 |
| | 8 | 13.8 | 35.6 | 13.8 |

The clay starts with 3 kPa at 2 m below the seabed. Where there are
drains it has 25 to 38 kPa after trimming. Where there are none, more
than a year under the fill has changed the strength only near the top
and the base of the clay, next to the sand. The strength under the final
slope comes from the weight of the construction stages that stood on
it: at x = 20 m that was the platform at +1 m CD and the slope of the
surcharge, and the final slope is at -3.7 m CD there.

## Stability

| Moment | Day | Drains to the toe | Drains to the crest |
|---|---|---|---|
| Spraying stopped | 34 | 1.226 | 1.226 |
| Platform, part in water complete | 55 | 1.217 | 1.217 |
| Drains installed | 75 | 1.221 | 1.221 |
| Surcharge complete | 186 | 1.206 | 1.049 |
| Before trimming | 485 | 1.281 | 1.121 |
| Slope trimmed to 1:3 | 506 | 1.321 | 0.515 |
| Half a year later | 686 | 1.306 | 0.525 |
| 50 years later | 18 756 | 1.307 | 1.085 |

- **Spraying.** The factor of safety falls with every layer, from 3.7
  after the first to 1.22 after the ninth, and stays there. The critical
  circle is at the toe of the flat slope, outside the drains, in clay
  that has gained nothing yet.
- **Surcharge.** The lowest value of the whole construction is 1.206,
  when the surcharge is complete, on a deep circle from the surcharge
  to the outer slope. The surcharge is placed in 90 days with its crest
  at x = 4 m; with the crest at x = 8 m and 70 days it was 1.14 in a
  trial run that is not part of the example.
- **Trimming.** With the drains to the toe the trimmed slope has 1.32,
  and 1.31 in the end. With the drains to the crest only, the same
  slope has 0.52: it cannot be cut.

## What the example leaves out

- **No lateral deformation.** The settlement model is one-dimensional
  per vertical. Soft clay under a slope with a factor of safety near 1.2
  moves sideways, and sprayed fill on very soft clay can push it up as
  a mud wave. Neither is in the model.
- **A vertical is drained or not.** The step in the settled seabed at
  x = 30 m is the end of the drains. In the field the change is
  gradual. The fill is made thicker where the seabed settles more, which
  gives the dip in its top at that place.
- **The residual settlement is that of the model.** It is creep after
  unloading, the part of the settlement model that has had the least
  checking against measurements; see the limitations of isotache1d.
- **The drains are installed in one day** and work from then on. Fill
  placed later does not change them.
- **Trimming** takes away fill down to the seabed as it has settled.
  The revetment has no weight and no strength.
- **The levels hold at x = -30 m and at the moments named.** The
  thickness is fitted per x, so the levels hold at the other places as
  well as the stations of 2.5 m allow.
- **Waves, tide and a drawdown of the water level** are not there: the
  water is at 0 m CD at all times.
- **One undrained strength for all directions**, and no strength loss
  after large strains. See [Limitations](../guide/limitations.md).

## Run

From the repository root, with the Python packages of both models
installed:

```
python3 examples/marine-reclamation/make_case.py   # writes settlement.toml, 15 s
python3 examples/marine-reclamation/run.py         # the figures and the numbers, 2 minutes
python3 examples/marine-reclamation/scan.py        # the table of the residual settlement, 4 minutes
```

or the coupled run alone:

```
slipplane coupled examples/marine-reclamation/settlement.toml examples/marine-reclamation/coupling.toml
```
