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
| Sprayed in water, 11 layers of 0.5 m and a last one to the level, one every 3 days | -1.5 m CD | 0 to 34 |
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
`settlement.toml` is an isotache1d case, written by hand;
`coupling.toml` gives the strengths and the search; `run.py` makes the
figures and prints the numbers of this page.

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
the first kind and the rest the second. The eleven sprayed layers are
written that way in `settlement.toml`, 5.095 kPa each. For the loads
that give a level, isotache1d makes the split itself. The stability
model does have free water. It reads the loads the same way: up to the
original water depth a metre of fill is 10.19 kPa of load, above it
18 kPa. The fill is then drawn at its real height, saturated below the
water level, with the water on top of it. See
[what a coupled stage is made of](../theory/coupling.md).

## Making up for the settlement

The fill is placed to levels, and the seabed settles 2.9 m during
construction. The thickness of every stage therefore depends on the
settlement, and the settlement on the thickness. `settlement.toml`
gives the levels, and isotache1d fits the thickness when it reads the
case ([Fill placed to a level](https://maarten-betman.github.io/isotache1d/guide/case-file/#fill-placed-to-a-level)):

```toml
# the surcharge: its top is at +4.5 m CD at the end of the waiting period
[[load]]
time = 96.0
t_end = 186.0
level = [[-420.0, 4.5], [4.0, 4.5], [32.0, 1.0]]
level_at = 486.0
fill = { gamma_unsat = 18.0, gamma_sat = 20.0 }
```

That takes five runs of the settlement model. `isotache levels` prints
the loads it found.

- **Spraying** stops at -1.5 m CD. Eleven layers of 0.5 m end at
  -1.56 m CD because the seabed has settled 0.06 m by then; the last
  layer is 0.06 m and brings the top to the level.
- **The platform** is at +1 m CD when it is complete.
- **The surcharge** is at +4.5 m CD at the end of the waiting period.
  That takes 14.43 m of fill, and the top is at +5.39 m CD when the
  fill is complete.
- **The final level** is +3 m CD 50 years after trimming. The top is
  graded to +3.22 m CD when the slope is trimmed: 1.27 m of surcharge
  is taken off. The slope ends at -7 m CD at x = 30 m; beyond it all
  fill is taken away.

![Level of the fill, settlement and factor of safety against time](../assets/figures/marine_reclamation.png)

| Moment, at x = -30 m | Day | Fill [m] | Settlement [m] | Top [m CD] |
|---|---|---|---|---|
| Spraying stopped | 34 | 5.56 | 0.06 | -1.50 |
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
the clay had consolidated under it. Three things set that: the level
of the surcharge, the spacing of the drains and the length of the
waiting period.

The target is in the case file, and isotache1d checks it and solves for
it ([residual and design](https://maarten-betman.github.io/isotache1d/guide/cli/#residual-and-design)):

```toml
[design]
residual_from = 506.0     # the slope is trimmed
residual_to = 18756.0     # 50 years later
residual_max = 0.30
xs = [-100.0, -60.0, -30.0, -10.0, 0.0]
```

```
isotache residual examples/marine-reclamation/settlement.toml
isotache design examples/marine-reclamation/settlement.toml --vary level --load 14 --min 3.3 --max 5.5
isotache design examples/marine-reclamation/settlement.toml --vary spacing --min 0.8 --max 1.6
isotache design examples/marine-reclamation/settlement.toml --vary wait --load 15 --min -250 --max 200
```

`residual` gives 0.224 m at x = -100 m, 0.223 m at x = -30 m and
0.171 m at the crest. `design` changes one thing until the largest of
them is 0.30 m, with the rest of the case as it is:

| Changed | In the example | Gives 0.30 m | Range tried, and the residual settlement at its ends |
|---|---|---|---|
| Level of the surcharge at the end of the waiting period | +4.5 m CD | +3.76 m CD | +3.3 m CD: 0.35 m; +5.5 m CD: 0.13 m |
| Spacing of the drains | 1.0 m | 1.15 m | 0.8 m: 0.15 m; 1.6 m: 0.62 m |
| Waiting period with the surcharge | 300 days | 214 days | 50 days: 0.68 m; 500 days: 0.13 m |

So the example has room on each of the three: the surcharge could be
0.74 m lower, the drains 0.15 m wider apart, or the waiting period 86
days shorter, one at a time. Which to take depends on the price of
fill, drains and time. Installing the drains later makes it worse: at
day 100, 125 and 150 in place of day 75 the residual settlement is
0.231, 0.240 and 0.255 m (`--vary install --min 75 --max 150 --table 4`).

These runs are on settlement only. A change must be checked for
stability with the coupled run, as the next section does for the
example.

## Strength gain

![Undrained shear strength against depth at four verticals, with the drains to the toe and to the crest](../assets/figures/marine_reclamation_strength.png)

| Place | Depth below the seabed [m] | Start [kPa] | After trimming, drains to the toe [kPa] | After trimming, drains to the crest [kPa] |
|---|---|---|---|---|
| Behind the crest, x = -30 m | 2 | 3.3 | 37.8 | 37.8 |
| | 8 | 13.8 | 54.5 | 54.5 |
| Under the slope, x = 10 m | 2 | 3.3 | 34.1 | 3.4 |
| | 8 | 13.8 | 48.1 | 13.9 |
| Under the slope, x = 20 m | 2 | 3.3 | 29.1 | 3.4 |
| | 8 | 13.8 | 42.0 | 13.9 |
| At the toe, x = 28 m | 2 | 3.3 | 24.6 | 3.4 |
| | 8 | 13.8 | 35.1 | 13.8 |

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
| Spraying stopped | 34 | 1.213 | 1.213 |
| Platform, part in water complete | 57 | 1.215 | 1.215 |
| Drains installed | 75 | 1.221 | 1.221 |
| Surcharge complete | 186 | 1.186 | 1.048 |
| Before trimming | 485 | 1.264 | 1.120 |
| Slope trimmed to 1:3 | 506 | 1.544 | 0.484 |
| Half a year later | 686 | 1.537 | 0.497 |
| 50 years later | 18 756 | 1.562 | 1.099 |

- **Spraying.** The factor of safety falls with every layer, from 3.4
  after the first to 1.22 after the ninth, and stays there. The critical
  circle is at the toe of the flat slope, outside the drains, in clay
  that has gained nothing yet.
- **Surcharge.** The lowest value of the whole construction is 1.186,
  when the surcharge is complete, on a deep circle from the surcharge
  to the outer slope. Placing it in 110 days in place of 90 gives 1.195
  in a trial run that is not part of the example.
- **Trimming.** With the drains to the toe the trimmed slope has 1.54,
  and 1.56 in the end. With the drains to the crest only, the same
  slope has 0.48: it cannot be cut.

## What the example leaves out

- **No lateral deformation.** The settlement model is one-dimensional
  per vertical. Soft clay under a slope with a factor of safety near 1.2
  moves sideways, and sprayed fill on very soft clay can push it up as
  a mud wave. Neither is in the model.
- **A vertical is drained or not.** The step in the settled seabed at
  x = 30 m is the end of the drains. In the field the change is
  gradual. The fill is thicker where the seabed settles more, which
  gives the small step in its top at that place.
- **The residual settlement is that of the model.** It is creep after
  unloading, the part of the settlement model that has had the least
  checking against measurements; see the limitations of isotache1d.
- **The drains are installed in one day** and work from then on. Fill
  placed later does not change them.
- **Trimming** ends the slope at -7 m CD at the toe, on the fill that
  stands in the settled seabed there, and takes away all fill beyond
  it. The revetment has no weight and no strength.
- **The levels hold at the moments named**, at the points where
  isotache1d reads the settlement (at most 2.5 m apart), to about a
  millimetre; between them to centimetres. The fill is not topped up
  after a stage.
- **Waves, tide and a drawdown of the water level** are not there: the
  water is at 0 m CD at all times.
- **One undrained strength for all directions**, and no strength loss
  after large strains. See [Limitations](../guide/limitations.md).

## Run

From the repository root, with the Python packages of both models
installed:

```
python3 examples/marine-reclamation/run.py         # the figures and the numbers, 2 minutes
```

or the coupled run alone:

```
slipplane coupled examples/marine-reclamation/settlement.toml examples/marine-reclamation/coupling.toml
```
