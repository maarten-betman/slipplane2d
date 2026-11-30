# Validation overview

How far the model can be trusted, in five tiers of decreasing strictness. The first three check that the equations are solved correctly: against closed forms, against published benchmark problems, and against D-Stability. The last two check whether the equations describe a real slope. Per case this page gives the source, what was compared, the result, and whether the run was blind or calibrated. Every number is held by a test; `benchmarks/README.md` in the repository has the same tables with the name of each test, and the table of what was not reproduced.


![Factor of safety against its reference for every case with a published value](../assets/figures/validation_overview.png)

The figure shows every case that has a published or computed reference value: the difference between the factor of safety found here and that reference. It is drawn by `docs/scripts/figures.py`, which runs the cases.

## Tier 1: closed forms and hand calculations

Automated tests; a change that breaks one is wrong.

| What | Reference | Result |
| --- | --- | --- |
| Geometry, slices, weights | Plane geometry, hand calculation | To rounding |
| Pore pressure, free water | Heads by hand; Archimedes on the sliding body | To rounding |
| Strength models and yield stress | Their formulas | To rounding |
| Bishop, `phi` = 0 slopes | Stability numbers from an independent calculation in pure Python (`validation/bishop-reference`) | From 0.1 % below to 0.5 % above |
| Spencer | Infinite slope, dry, with cohesion, under water and with parallel flow | Within 3 % on a body of finite length |
| Uplift-Van | Two equal circles give Bishop; a hand calculation | To rounding |
| Loads, consolidation, stages | Hand calculations; a load equals a block of soil of the same weight | To rounding |
| Monte Carlo | Lognormal closed form | Within sampling error |

## Tier 2: published benchmark problems

| Case | Source | Compared | Published | Here |
| --- | --- | --- | --- | --- |
| ACADS 1(a), homogeneous slope | Giam and Donald (1989), as restated in two verification manuals | Bishop, search | 1.00 (referee), 0.987, 0.993 | 0.985 |
| ACADS 1(c), three soils | same | Bishop, search | 1.39, 1.405, 1.413 | 1.403 |
| ACADS 3(a), weak layer | same | Spencer, search | 1.24 to 1.27 (referee), 1.246 | 1.255 |
| ACADS 3(b), weak layer, given slip plane | same | Spencer | 1.34 (referee), 1.277, 1.261 | 1.278 |
| Fredlund and Krahn (1977), case 1 | The paper, as restated in the Slide2 manual | Spencer and Bishop on its circle | 2.073 and 2.080 | within 0.2 % |
| [James Bay dyke](james-bay.md) | Duncan and Wright (2005), as restated in the Slide2 manual | Bishop, search; Spencer, search for a slip plane of any shape | 1.45; 1.17 | 1.451; 1.165 |

All are run once with the published parameters.

## Tier 3: D-Stability

| Case | Source | Compared | D-Stability | Here |
| --- | --- | --- | --- | --- |
| [Tutorial of the manual](dstability.md), Bishop | Computed file in the test data of GEOLib, D-Stability 2025.01 | Slices; one circle; search | 1.2851; 1.0043 | 1.2847; 1.0038. Slices within 0.36 % |
| Tutorial, Spencer | same | Slices; one slip plane; search | 1.7606; 1.0849 | 1.7312; 1.0787 on its slip plane. Slices agree; the method differs in the water between slices |
| Uplift-Van; a circle that cuts off two bodies; 17 cases of our own | Our own `.stix` files | | not run yet | |

## Tier 4: a failure

| Case | Source | Compared | Published or observed | Here | Blind or calibrated |
| --- | --- | --- | --- | --- | --- |
| [Muar trial embankment](muar.md), built to failure | El-Ramly, Morgenstern and Cruden (2004) | Factor of safety at the height it failed, undrained with vane strengths | It failed; 1.11 in the paper | 1.07 | Blind |
| Muar, 1.4 m lower | same | Factor of safety | 1.42 in the paper | 1.38 | Blind |

One failure is not much. The result also rests on the strength chosen for the fill; the page shows by how much. Saint-Alban and Cubzac-les-Ponts, two embankments built to failure with a published effective-stress analysis, were not run: they need measured pore pressures as a field in the case file, which a plain case does not have. Lodalen, Bergambacht and the IJkdijk test were not looked up.

## Tier 5: coupled with isotache1d

| Case | Source | Compared | Expected | Here | Blind or calibrated |
| --- | --- | --- | --- | --- | --- |
| Wide load on clay | The settlement run itself | Total stress, mass, pore pressure, `su` of the coupled stage | Equal | To rounding and to the cell size | |
| Same case by two routes | The package itself | A coupled run against a plain case with state points and degrees of consolidation | Equal | 1.1915 against 1.1903, 1.3468 against 1.3464 | |
| Staged embankment, pattern in time | Ladd (1991) for the pattern | Lowest just after each lift, rising in between | The pattern | Holds | |
| [Ballina trial embankment](ballina.md) | Settlement case of isotache1d; strength from Pineda et al. (2019) | Factor of safety through construction | It stood: above 1.0 | Lowest 1.76 at the end of filling; 1.54 with the extension strength | Settlement calibrated, strength blind |
| Muar, coupled | | | | Not done: no open source for the yield stress profile, the consolidation parameters and the construction record | |

## What this adds up to

Bishop is checked from closed forms up to D-Stability and can be relied on within the limits of the method. Spencer agrees with published values and differs from D-Stability by up to 0.03 where there is much water, for a reason that is known and not yet confirmed by a run without water. Uplift-Van is checked against Bishop and by hand only. The coupling is checked against the settlement model and against a plain case, and gives a sensible answer on one embankment that stood. One embankment that failed comes out at 1.07.

The [limitations](../guide/limitations.md) list what the model does not do.
