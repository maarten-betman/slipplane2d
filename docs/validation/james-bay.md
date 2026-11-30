# James Bay dyke

A dyke of 12 m with a berm, planned on a crust and two soft clays in Quebec and studied for its reliability by Christian, Ladd and Baecher (1994). It was not built to failure; it is here because the same cross-section has a published factor of safety for circles and a much lower one for a slip plane that follows the weak clay, which is what a search for a slip plane of any shape is for.

**Sources.** The cross-section and the undrained strengths are those of figure 7.16 of Duncan and Wright (2005), *Soil Strength and Slope Stability*, as restated with coordinates and a table of soil properties in the Slide2 Slope Stability Verification Manual of Rocscience, problem 75. The book and the paper of Christian, Ladd and Baecher were not opened; the published values below are quoted from the manual. Not blind and not calibrated: the published parameters, run once.

| Soil | Unit weight (kN/m3) | Strength |
| --- | --- | --- |
| Fill | 20.0 | `c` = 0, `phi` = 30 degrees |
| Clay crust | 20.0 | `su` = 41 kPa |
| Marine clay | 18.8 | `su` = 34.5 kPa |
| Lacustrine clay | 20.3 | `su` = 31.2 kPa |

There is no water in the model: the strengths are undrained and the unit weights are total.

!!! note "Levels read from the result, not from the figure"
    The figure of the manual prints whole metres: crest 31, berm 25, ground 19, layer bases 15 and 7. The slip circle the manual reports ends at (2.267, 30.500) and (158.668, 18.500), half a metre below those levels. With crest 30.5, berm 24.5, ground 18.5 and layer bases 14.5 and 6.5 the same circle ends at exactly those two points here. The case files use these levels. With the whole metres the circle of the manual gives 1.438 instead of 1.464.

## Results

| | Duncan and Wright | Slide2 | slipplane2d |
| --- | --- | --- | --- |
| Circle, own search (Bishop) | 1.45 | 1.468 | 1.451 |
| The circle of the manual, centre (89.281, 139.375), radius 139.374: Bishop | | 1.468 | 1.464 |
| The same circle: Spencer | | 1.464 | 1.461 |
| Slip plane of any shape, own search (Spencer) | 1.17 | 1.167 | 1.165 |

![James Bay dyke: critical circle](../assets/figures/james-bay-circular.png)

![James Bay dyke: critical slip plane of nine points](../assets/figures/james-bay-noncircular.png)

The grid search moved its grid 23 times and ends on a circle that touches the base of the model, with a centre 17 m lower than that of the manual and a factor of safety 0.013 lower than on the manual's circle.

The slip plane of nine points runs along the base of the lacustrine clay for 80 m. It enters the crest at x = 12.7 and leaves the ground at x = 150.4; the manual gives 13.3 and 151.2. A first search with four corner points gave 1.25: the two ends of the slip plane need the room to curve.

## Files

`validation/james-bay/circular.toml` and `noncircular.toml` are the case files, `reference.csv` holds the published values and the range the test accepts (`james_bay_dyke_against_its_reference_file`). The figures are drawn by `scripts/plot.py` from the files of `slipplane run`.

## References

- Christian, J.T., Ladd, C.C. and Baecher, G.B. (1994). Reliability applied to slope stability analysis. *Journal of Geotechnical Engineering*, ASCE. Not opened.
- Duncan, J.M. and Wright, S.G. (2005). *Soil Strength and Slope Stability*. Wiley. Not opened.
- Rocscience. *Slide2 Slope Stability Verification Manual*, problem 75. `https://www.rocscience.com/assets/verification-and-theory/Slide2/Slide_SlopeStabilityVerification.pdf`
