# Muar trial embankment

A trial embankment on soft marine clay at Muar, Malaysia, built in 1989 until it failed, in a prediction exercise: the height at failure had been predicted beforehand by many groups, with a wide scatter. It failed when 5.4 m of fill had been placed; with 0.7 m of settlement it stood 4.7 m above the ground. A limit-equilibrium model is right when it gives a factor of safety near 1.0 for that embankment.

**Blind**: the input of one published stability analysis, run once, nothing fitted.

## Input

All from El-Ramly, Morgenstern and Cruden (2004), text, table 1 and figures 2 and 3, unless stated. They cite the report of the Asian Institute of Technology (1989) and Brand and Premchitt (1989), which were not found in an open source.

| | Value |
| --- | --- |
| Embankment | 4.7 m above the ground at failure, base about 55 m wide, slopes 2 horizontal to 1 vertical |
| Ground | at +2.5 m; 2.0 m of weathered crust, 6.0 m of very soft clay, 9.5 m of soft clay |
| Bulk unit weight | crust 15.5, very soft clay 14.0, soft clay 16.0 kN/m3 |
| Field vane, 9 soundings | crust `15.73 * elevation + 2.79` kPa, clay `-1.77 * elevation + 7.21` kPa |
| Bjerrum's correction | 0.75 for the crust, 0.80 for the clay (means) |
| Fill strength | 60 kPa, from three undrained triaxial tests |
| Fill unit weight | 20.5 kN/m3, from Indraratna, Balasubramaniam and Balachandran (1992) |

The crest width is not in these sources; the model has the base of 55 m less two slopes. The berm that stood on three sides of the embankment is not in the model: the failure was on the fourth side. There is no water in the model: the strengths are undrained and the unit weights are bulk.

## Result

| Embankment height above the ground | El-Ramly et al., Bishop | slipplane2d, Bishop with grid search |
| --- | --- | --- |
| 4.7 m, as it failed | 1.11 (mean of a Monte Carlo run, standard deviation 0.15) | 1.066 |
| 3.3 m | 1.42 (deterministic) | 1.377 |

![Muar trial embankment at failure with its critical circle](../assets/figures/muar.png)

The factor of safety at failure is 1.07, and 1.38 with 1.4 m less fill. Both are 3 to 4 % below the paper, which searched its slip circle in a spreadsheet and does not print it. The critical circle here reaches 8.5 m below the ground, to -6.0 m, and comes out 12 m beyond the toe.

## What the result rests on

The same case with one thing changed, to show what decides the answer. These are not predictions.

| Change | Factor of safety |
| --- | --- |
| None | 1.066 |
| No correction of the vane strength | 1.235 |
| Fill with `c` = 19 kPa and `phi` = 26 degrees (the values of Indraratna et al. 1992) instead of 60 kPa | 0.769 |
| Fill of sand, `c` = 0 and `phi` = 30 degrees | 0.648 |

The very soft clay has 5 to 14 kPa below a fill that weighs 96 kPa: the embankment stood as long as it did on its crust and on the strength of its own fill. The factor of safety of 1.07 therefore says as much about the 60 kPa chosen for the fill as about the method. The embankment failed with a crack through the fill and the crust (Indraratna et al. 1992); a crack is not in the model.

## Not done: the coupled run

The plan asked for a second run of this case: settlement with isotache1d up to failure, then stability on the settled state. It was not made. The open sources give Cam-clay parameters and a compression ratio per layer, but no profile of the vertical yield stress, no coefficient of consolidation, no construction record of fill against time, and no SHANSEP parameters. Each would have to be assumed, and the result would be a fit. They are in the proceedings of the 1989 symposium.

## Files

`validation/muar/at-failure.toml` is the case, `reference.csv` the published values with the range the test accepts (`muar_embankment_against_its_reference_file`). The numbers of the two tables come from that case with the change named; the figure is drawn by `scripts/plot.py`.

## References

- El-Ramly, H., Morgenstern, N.R. and Cruden, D.M. (2004). Probabilistic stability analysis of an embankment on soft clay. *57th Canadian Geotechnical Conference*, session 3F. `https://members.cgs.ca/documents/conference2004/articles/G15.415.pdf`
- Indraratna, B., Balasubramaniam, A.S. and Balachandran, S. (1992). Performance of test embankment constructed to failure on soft marine clay. *Journal of Geotechnical Engineering* 118(1), 12-33. Read in the copy of the University of Wollongong repository, a scan.
- Brand, E.W. and Premchitt, J. (1989). Comparison of the predicted and observed performance of the Muar test embankment. *Symposium on Trial Embankments on Malaysian Marine Clays*. Not opened.
