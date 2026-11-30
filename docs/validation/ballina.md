# Ballina trial embankment

A trial embankment of 3 m on soft estuarine clay with vertical drains at Ballina, New South Wales, built in 2013 and monitored for three years. isotache1d has it as a [settlement case](https://maarten-betman.github.io/isotache1d/validation/ballina/). Here the same settlement run drives the stability model. The embankment did not fail, so the factor of safety must stay above 1.0 through construction: a check that can only be failed, not passed with a number.

**Not blind in its settlement, blind in its strength.** The settlement case is the one isotache1d calibrated on the settlement plate. The strength parameters are published values, used once.

## Input

The settlement case is `validation/ballina/case_calibrated.toml` of isotache1d with one change: the sand drainage layer has the unit weight of the embankment fill, because a coupled run has one fill. Its load is the same.

Strength, in `validation/ballina/coupling.toml`:

| Soil | Strength | Source |
| --- | --- | --- |
| Clay, 1.5 to 10.7 m | `su` = 0.28 of the yield stress (SHANSEP with `S` = 0.28 and `m` = 1) | Pineda et al. (2019), text: 0.325 in triaxial compression and 0.235 in extension between 4 and 11 m; 0.28 is their mean |
| Crust | `c` = 15 kPa, `phi` = 34 degrees | Pineda et al. (2019), direct shear |
| Transition layer | `c` = 0, `phi` = 38 degrees | Pineda et al. (2019), sand at 11.1 to 12.3 m |
| Fill | `c` = 1 kPa, `phi` = 32 degrees | The model of Indraratna et al. (2018), table 3 |

The yield stress is that of the settlement run, which grows as the clay consolidates. The papers of Pineda et al. (2016) and Kelly et al. (2017) that these numbers come from were not opened; the 2019 paper summarises them. The ratio for the upper clay, above 4 m, is taken to be the same.

## Result

![Ballina: factor of safety against time and the stage with the lowest value](../assets/figures/ballina.png)

| Time (day) | State | Factor of safety |
| --- | --- | --- |
| 25 | sand layer placed | 4.40 |
| 54 | fill to 1.6 m | 3.21 |
| 59 | fill to 2.95 m, end of construction | 1.76 |
| 100 | | 2.05 |
| 400 | | 2.64 |
| 1091 | end of the record | 2.93 |

The factor of safety is lowest when the last lift is complete, 1.76, and rises from then on as the drains take the excess pore pressure away and the yield stress grows. With the extension strength for all of the clay (`S` = 0.235) the lowest value is 1.54, with the compression strength (0.325) it is 1.97. The embankment stood, and the model agrees with room to spare.

The critical circle at day 59 reaches 8.5 m below the ground. The stress check of the coupled run reports 21 kPa at the base of the model below the crest: the settlement model spreads the load with depth, the stability model stacks the weight (see [the coupled stage](../theory/coupling.md)).

## Files

`validation/ballina/settlement.toml` and `coupling.toml`; the test `ballina_stays_stable_through_construction` holds the lowest value, its time and the value with the extension strength. The table is what `slipplane coupled validation/ballina/settlement.toml validation/ballina/coupling.toml` prints; the figure is drawn by `scripts/plot_stages.py` from its files.

## References

- Pineda, J.A., Kelly, R.B., Suwal, L., Bates, L. and Sloan, S.W. (2019). The Ballina soft soil Field Testing Facility. *AIMS Geosciences* 5(3), 509-534. `https://aimspress.com/aimspress-data/aimsgeo/2019/3/PDF/geosci-05-03-509.pdf`
- Indraratna, B., Baral, P., Rujikiatkamjorn, C. and Perera, D. (2018). Class A and C predictions for Ballina trial embankment with vertical drains using standard test data from industry and large diameter test specimens. *Computers and Geotechnics* 93, 232-246. Read in the copy of the University of Wollongong repository.
- The sources of the settlement case are on its page in the isotache1d documentation.
