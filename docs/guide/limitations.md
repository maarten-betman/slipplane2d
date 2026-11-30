# Limitations

This page lists what the package does not do, per part. What is planned is in [`PLAN.md`](https://github.com/maarten-betman/slipplane2d/blob/main/PLAN.md), what is out of scope in [the requirements](../requirements.md), section 8.

## State of the package

- Bishop on circles with a grid search, Uplift-Van and Spencer with a search work, with loads, stages and constraints, from a case file, from Rust and from Python, and so does the coupled run on an isotache1d settlement case. The Python package is not on PyPI.
- Compared with D-Stability on its tutorial: Bishop agrees, Spencer differs by a known cause, Uplift-Van has not been compared. See [the comparison](../validation/dstability.md).
- Monte Carlo over strength parameters works, alone and joint with the settlement model. FORM does not exist.
- Checked against field cases: one embankment that failed (Muar, 1.07 at failure) and one that stood (Ballina, coupled). That is thin; see [the validation overview](../validation/index.md).

## Not in the model

- No pore pressure field in a plain case file: pore pressure comes from a phreatic line and heads, or from a coupled run. Measured pore pressures in points cannot be given.
- No tension crack, no earthquake load, no reinforcement (geotextile, nails), no tree load.
- No strength that depends on the direction of the slip plane (anisotropy), no strain softening, no progressive failure.
- No three-dimensional effects: a slide of limited length is computed as if it were infinitely long.
- No partial factors or design values.

## Monte Carlo

- Parameters vary independently: no correlation between soils, between parameters, or between strength and settlement parameters of one soil.
- A soil is uniform in a realisation: no spatial variability.
- Unit weights, water, loads and geometry do not vary.
- By default all realisations use the critical slip plane of the mean run. Another slip plane can be lower in a realisation; `search = true` looks for it, at the price of a search per realisation.
- Small probabilities need many realisations. There is no FORM, no importance sampling and no model factor.
- A joint run costs a settlement run per realisation.
- POP varies only as state points of kind `pop`, and in a coupled run only in the settlement case.

## Python

- The package is built from source; no wheels are published.
- A case goes in as a dict or a file, never as objects: there are no Python classes for soils or geometry.
- The overview of a Spencer search has the factors of safety only, not the points of every slip plane; the files of the command line program have them.
- The settlement run inside `coupled` is not returned, and neither are the settlements of the realisations of `coupled_monte_carlo`. Run `isotache-settlement` on the same case to look at it.
- The settlement model inside the package is the commit this repository depends on, which need not be the installed `isotache-settlement`.

## Case file

- All stages of a case use the same settings and the same slip circle, slip plane or search area.
- Pore pressure, yield stress and `su` from a field on verticals cannot be given in a case file; they are for the coupled run.
- Water lines must span the whole model.
- Output is CSV. There is no JSON output.

## Geometry

- The surface cannot overhang, and there can be no holes in the soil. A vertical step is accepted.
- The model has no soil outside its left and right end. A slip plane that reaches a side is rejected; make the model wider.
- Gaps and overlaps between polygons up to 1e-6 m are accepted without a warning.

## Slip planes and slices

- A circle that comes out at the surface and goes in again cuts off several bodies. Each is computed and the lowest factor of safety counts. D-Stability takes the body with the largest area, so results can differ on such circles.
- The base of a slice of a circle is the chord, so the weight of the sliding body is slightly too low. The difference vanishes with the square of the slice width.
- A slice base that lies exactly on the boundary between two soils gets the upper soil.
- Loads are not yet part of the total vertical stress.

## Water

- There is no seepage calculation. Pore pressure comes from the lines and heads that are given, or from a field computed elsewhere.
- Lines, heads and fields are not extrapolated. A line that is too short gives an error at the first point that needs it, not when the case is read.
- A field needs both neighbouring verticals at the elevation of the point. Near a sloping boundary, where one vertical ends higher than the other, it has no value, unless the field is clamped (as in a coupled run): then the end value of the shorter vertical is used there.
- Water against a vertical step is included; water in a tension crack is not.

## Strength

- One undrained strength for all directions of shearing: no difference between compression, simple shear and extension.
- No strain softening and no dependence on the rate of loading.
- State lines are not extrapolated unless `extend` is on. Above the highest line, below the lowest and beyond their ends the soil is then normally consolidated, without a warning. D-Stability always holds the outer values.
- A state point gives one value to its whole polygon. A value that varies inside a polygon needs state lines or a field. A yield stress in a state point is the yield stress of the whole polygon unless `at_point` is on; D-Stability reads it as the yield stress at the point.
- State lines all have the kind of the state; only state points can have a kind of their own.
- The yield stress is not yet carried from one stage to the next; that comes with the stages.
- The default dilatancy angle is the friction angle (classic Mohr-Coulomb). D-Stability's advanced model has 0 as default.

## Loads, consolidation and stages

- A degree of consolidation is per soil, not per layer. Two layers of one material that need different degrees need two soils.
- The degree is one number for a soil: the excess pore pressure is that share of the load at every depth. A real isochrone is not uniform. A coupled run gives the pore pressure of the settlement model instead.
- Excess pore pressure is zero at and above the phreatic line.
- The stress of a load is taken at the middle of each slice base. A line load without spread adds no stress there.
- The spread of a load is not cut off at the surface of a slope, as in D-Stability.
- The horizontal part of a leaning line load acts on its slice; D-Stability's moment equation (7.8) has the vertical part only.
- The yield stress carried from an earlier stage is that stage's yield stress on its own effective stress, excess pore pressure included, not its stress at full consolidation as requirement S7 words it. Add a consolidated stage to hand over the full stress.
- Points are matched between stages by their coordinates. Soil that settled or was moved is not followed; the coupled run is for that.
- No tree loads, no earthquake.
- Entry and exit zones are intervals of x only.
- A coupled run has no `[[stage]]` and no degrees of consolidation for the weight of soil: its stages and its pore pressure come from the settlement run. Its own loads and forbidden lines are in the coupling file.

## Uplift-Van and its search

- The search tends to put the centre of the passive circle on the lower bound of its rectangle: a small, steep passive circle is cheap in Bishop's formula with its limit on the base angle. The result then depends on that bound. Choose it on purpose; see [Uplift-Van](../theory/uplift-van.md).
- Only a body that reaches over both centres is computed. A slip plane whose body lies on one circle is rejected, not computed as a circle.
- The force on the passive bar acts at a third of its height, an assumption of the method. When the moments put the active force outside its bar it is put at the end of the bar and the result says so.
- No published benchmark was run and no result of D-Stability was available: the checks are identities and a hand calculation. Two cases are ready to be run in D-Stability (`validation/dstability/cases/uplift-van*.toml`).
- The optimiser is differential evolution, where D-Stability has a particle swarm. It is seeded and repeatable, but does not prove that it found the lowest value.
- There is no grid search over two grids of centres ("two circles tangent" in D-Stability).

## Spencer and its search

- One inclination for all interslice forces. Other interslice functions (Morgenstern-Price with a half sine) are not there; published values for those differ from Spencer in the second or third decimal.
- The inclination applies to the effective interslice force; the water pressure on the sides of a slice is horizontal. D-Stability puts one angle on the total force. On the two Spencer slip planes of its tutorial, a dike at high water, that gives 0.006 and 0.029 more than here (1.085 and 1.761 against 1.079 and 1.731).
- Where the soil at the crest would have to pull, the interslice force is negative and the thrust line leaves the body. Nothing is cut off; there is no tension crack. `run` says at how many slice boundaries the thrust line lies outside the body.
- A slip plane that cannot be brought into equilibrium (a very steep exit, for example) has no result. In a search it is skipped.
- A search point moves on one line. The search cannot find a slip plane that needs a point off its line; put the lines where the plane should run, and look at the warning about points at the end of their line.
- The number of points of the slip plane is fixed by the search area.
- The optimiser is seeded and repeatable, but it does not prove that it found the lowest value. Run two seeds, or a larger population, when the result matters.
- The angle between slice bases and the share of the thrust line inside the body are off by default, where D-Stability has 120 degrees and 0.8.

## Coupled run

- The geometry moves only vertically. There is no lateral deformation, so a toe that moves outwards and the extra settlement that goes with it are not there. They matter most where the factor of safety is low.
- The coupling goes one way: a factor of safety below 1 changes nothing in the settlement run.
- The verticals of isotache1d are independent. There is no horizontal flow, so the pore pressure under a slope is a row of 1D results.
- isotache1d spreads a load through the subsoil, the stability model weighs the column above a point. Under a narrow embankment the two total stresses differ; each stage reports by how much. With `su_stress = "settlement"` the undrained strength follows the spread stress, with `"slices"` the column.
- Without `submergence = true` in the settlement case, fill that has settled below the water table keeps its full weight there and loses it here.
- The stability model has the layers of the settlement case and the fill only. A sand layer below the base of the settlement model, or soil beside it, cannot be added, and a slip circle cannot go below that base.
- All loads are drawn as one fill with one unit weight and one strength. A load that is not soil (a surcharge) is drawn as fill too. Fill that is dug away below what was placed is refused.
- A design level for the top of the fill that is kept by adding fill is not supported: the fill has the height of the load. The [marine reclamation example](../examples/marine-reclamation.md) fits the thickness of the fill to the settlement with a script.
- Fill placed in water must be in the settlement case as a load of its submerged weight up to the water level. A stage that is being placed or trimmed across the water level is drawn right only when the part in water is placed first and removed last.
- Between two verticals boundaries are straight and values linear. A layer that ends between two verticals takes, in its last wedge, values that are interpolated with the cells of another layer.
- The state at a time that is asked for is interpolated between two time steps of the settlement run. The states at the end of a ramp and after a load placed at once are not. "After" a load is one time step (`dt0`) later, not fully undrained.
- One search for all stages, in coordinates that do not settle. A stage on level ground has no meaningful slip plane.
- Loads of the coupling file do not settle the soil, and a forbidden line does not settle with it.
- A search with Uplift-Van or Spencer on a coupled stage takes seconds per stage: a few hundred polygons, and a few thousand slip planes.
- A coupled geometry has a few hundred polygons, and a search on it is some ten times slower per circle than on a plain case.
- The yield stress is the one isotache1d reports, by its `settings.yield_stress`. `S` and `m` for another rate of loading than the reference time of the settlement case need `tau_ref`.

## Bishop and the search

- Bishop's method satisfies moment equilibrium and the vertical equilibrium of the slices, not horizontal equilibrium. It is for circles only.
- The factor of safety depends on the slice width through the chords. With the default of 0.5 m the difference is small for circles of 10 m radius and more; use thinner slices for small circles.
- Water above the whole slope does not cancel exactly against the submerged weight: a difference of the order of (slice width / radius) squared remains.
- The moving grid can stop in a local minimum. Cover the area with the grid itself.
- The resisting moment of the end sections of a slide of limited length, which D-Stability can add for undrained soil, is not included.
- No tension crack, no earthquake load, no reinforcement. This holds for Spencer too.
- In soil without cohesion a search ends on a slip plane of no depth unless `min_depth` is given.
- Entry and exit zones and forbidden lines are not built yet.
