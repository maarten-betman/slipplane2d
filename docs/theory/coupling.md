# Coupling with isotache1d

A coupled run takes the state of an [isotache1d](https://github.com/maarten-betman/isotache1d) settlement calculation and computes the stability of the embankment on it: on the geometry as it has settled, with the pore pressure that is left, and with the strength the soil has gained. It does so at every time that is asked for and at the moments a load is complete, so the result is a factor of safety against time.

The coupling goes one way. The settlement run does not know about the stability calculation.


![Factor of safety against time of the coupled example and its lowest stage](../assets/figures/coupled.png)

The figure shows the coupled example: an embankment in three lifts, with the factor of safety lowest when a lift is complete.

## What passes from one model to the other

isotache1d solves a row of verticals. Per vertical and time it gives, for every cell: the original depth and the depth now, the strain, the initial pore pressure, the excess pore pressure, the effective vertical stress and the yield stress. Per vertical it also gives the load on the surface. From this a stage of the stability model is built:

| Part of the stage | Comes from |
| --- | --- |
| Layer boundaries | The cells: every boundary has moved down with its material point |
| Fill | The load: height \( q / \gamma_{unsat} \) on the settled surface |
| Unit weights | The compression of each piece of a layer |
| Water table | The water table of the settlement case, unchanged |
| Pore pressure in the soft layers | The cells: static pressure at the elevation now, plus the excess pore pressure |
| Undrained shear strength | The cells: SHANSEP on their effective stress and yield stress |

## Verticals

The settlement run of a coupled case is made on verticals that the coupling chooses: at the two ends of the model, at every kink of the surface, of the layer boundaries and of the loads (toes and crests), next to every vertical face of a load, and in between so that no two are further apart than `max_spacing`. Between two verticals every boundary is a straight line and every value is interpolated linearly. Nothing is extrapolated: the stability model ends at the first and the last vertical.

A load that starts or ends with a value, such as a uniform strip, has a vertical face. A vertical stands at the face and one 1 mm outside it, so the face is drawn with a slope of 1 mm.

## Settled geometry

The base of a vertical does not move. The thickness of a cell is its original thickness times \( \exp(-\varepsilon) \) with natural strain, or \( (1 - \varepsilon) \) with linear strain, \( \varepsilon \) being the strain of the cell. Adding the cells from the base up gives the elevation of every layer boundary and of the surface.

The fill stands on the settled surface. Its height is the load divided by the unsaturated unit weight of the fill, which is the height isotache1d itself assumes when fill settles below the water table.

Where the surface lies under water at the start, fill is placed in water. isotache1d has no free water, so such fill is in the settlement case as a load of its submerged weight, without `fill` (see the [reclamation example](https://maarten-betman.github.io/isotache1d/examples/reclamation/) of isotache1d). The stage reads the load that way: with \( d \) the depth of water above the original surface, the height of a load \( q \) is

\[ h = \min\left(\frac{q}{\gamma_{sat} - \gamma_w},\, d\right) + \frac{q - (\gamma_{sat} - \gamma_w) \min\left(q / (\gamma_{sat} - \gamma_w),\, d\right)}{\gamma_{unsat}} \]

so the first \( d \) metres of fill weigh \( \gamma_{sat} - \gamma_w \) per metre and the rest \( \gamma_{unsat} \). The depth \( d \) is that of the original surface, not of the settled one: fill placed above water that settles below it keeps \( \gamma_{unsat} \) in the load, and isotache1d takes the relief off separately. A test holds the height and the total stress of both models on a seabed 4 m under water (`fill_placed_in_water_has_its_submerged_weight`). All loads are drawn as the one fill of the coupling file. A load of the settlement case that is fill (`fill = { ... }`) must have the unit weights of that fill; a load without `fill` is drawn as if it were.

## Unit weights

When soil is compressed the solids stay and the water leaves. A piece of a layer whose area in the cross-section went from \( A_0 \) to \( A \) has the compression ratio \( r = A_0 / A \) and the unit weights

\[
\gamma_{unsat}^{*} = r\,\gamma_{unsat}, \qquad
\gamma_{sat}^{*} = r\,\gamma_{sat} - (r - 1)\,\gamma_w
\]

The first keeps the weight of the piece. The second takes off the weight of the water that left: the weight of the piece is \( \gamma_{sat} A_0 - \gamma_w (A_0 - A) \).

The top of a soft layer is compressed more than its base, and the soil under the crest more than the soil next to the toe. Each layer is therefore cut into bands of at most `max_band` (1 m) of original thickness, and each band into pieces between verticals. Neighbouring pieces whose ratios differ less than `merge` (0.005) are drawn as one polygon, with the ratio of their areas together. The output names a piece `peat [0.1.2]`: layer 0 of the settlement case, band 1, piece 2.

## Pore pressure

In the soils of the settlement case the pore pressure is a field on the settled verticals. At a cell it is

\[
u = \gamma_w \max(0,\ y_w - y) + (u_{hydro} - u_{hydrostatic}) + u_{excess}
\]

with \( y \) the elevation of the cell now and \( y_w \) the water table. The middle term is zero unless the settlement case has a piezometric level per layer that differs from the water table. A cell that has moved down has more water above it than before; isotache1d works in the frame of the material and does not need that term, the stability model works in space and does.

The field has a value at the top of each vertical (no excess pore pressure) and at its base (no excess with a drained bottom, that of the lowest cell with an impervious one). Above the top and below the base of a vertical the end value holds, because between two verticals the soil reaches higher than the lower of the two.

The fill is not part of the settlement run. Its pore pressure is hydrostatic from the water table, and water that stands above a settled surface loads it as free water.

With drains the excess pore pressure of isotache1d is the average over the area of one drain. It is used as it is.

## Why the stresses agree, and where they do not

isotache1d computes the effective stress as the initial stress plus the spread load, minus the relief by submergence, minus the initial and the excess pore pressure. The stability model computes it as the weight of the settled soil and the water above a point, minus the pore pressure at that elevation. With `submergence = true` in the settlement case the two are the same bookkeeping: under a wide load they give the same effective stress, because what the fill loses by going under water, the water expelled from the soft soil and the higher static pressure at the lower elevation cancel as they should. A test holds this to the precision of one unit weight per band (`wide_load_gives_the_total_stress_of_the_settlement_run`).

They differ in two cases:

- **Load spreading.** isotache1d spreads a load through the subsoil as in an elastic half-space, on the original geometry. The stability model takes the weight of the column above a point. Under the middle of a narrow embankment the column weighs more than the spread stress, next to the toe less.
- **Submergence off.** The settlement run then keeps the full weight of fill that has gone under water, and the stability model does not.

Every stage reports the largest difference in total vertical stress between the two models at the cells of the settlement run, and where it is (`stress_difference_kPa` in `stages.csv`).

## Undrained shear strength

For a soil with SHANSEP in the coupling file the strength in a coupled stage is

\[
s_u = S\,\sigma'^{\,1-m}\,\sigma_y'^{\,m}
\]

There are two choices for the effective vertical stress \( \sigma' \):

| `su_stress` | \( \sigma' \) | \( \sigma'_y \) |
| --- | --- | --- |
| `"settlement"` (default) | of the cell of the settlement run | of the cell |
| `"slices"` | weight of the slice minus pore pressure, as in a plain case | of the cell |

The first is the default because the excess pore pressure of isotache1d belongs to the spread stress, not to the weight of the slice. Taking the slice weight with that pore pressure gives an effective stress that neither model computed. D-Stability works as the second choice. Each stage gives the factor of safety of its critical circle with the other choice as well (`factor_of_safety_other`), and `strength_routes.csv` gives both strengths per slice.

With `"settlement"`, \( s_u \) is a field on the cells; with `"slices"` the yield stress is. Both are constant from a cell to the boundary of its layer, so the values of two soils are not mixed, and linear between the cells of a layer.

The yield stress is the one of isotache1d, set there with `settings.yield_stress`: the largest effective stress so far (`"max-stress"`, the default), or also the preconsolidation stress on the reference isotache, which grows with creep (`"isotache"`). It is never below the effective stress. After unloading the effective stress drops and the yield stress stays, so the soil is overconsolidated without further input.

\( S \) and \( m \) belong to a rate of loading. With `tau_ref` the yield stress is moved from the reference time `tau0` of the settlement case to the isotache of `tau_ref`: it is multiplied by \( (\tau_0 / \tau_{ref})^{c/(b-a)} \). Without `tau_ref` nothing is moved.

Drained soils use the pore pressure field and the stresses of the slices.

## Stages in time

A coupled run has a stage at:

- every time asked for. The state there is interpolated between two time steps of the settlement run;
- the end of every ramp. All of the load is in place and nothing has drained since. This state is a time step of the settlement run itself, not interpolated;
- one time step after every load that is placed at once. The state is that of the first time step with the load (`dt0` of the settlement case), so close to undrained but not fully: near a drained boundary and around drains some pore pressure is gone already.

The factor of safety is lowest at the second and third kind and rises in between, while the soil consolidates. That is the pattern of staged construction on soft soil (Ladd, 1991).

## Loads and lines that are not in the settlement case

A coupled run can carry loads of its own (traffic on the crest) and forbidden lines (a sheet pile wall). They are put on every stage after it is built:

- A uniform load keeps its x. A line load stands on the settled surface at its x.
- A degree of consolidation is given per soil of the settlement case and holds for every piece of that soil in the stage.
- Where a soil has not consolidated under such a load, \( (1 - U) \) times the stress of the load is added to the pore pressure of the settlement run. The field of the settlement run has the weight of the soil and the fill in it, and knows nothing of these loads.
- The loads do not settle the soil and do not raise its yield stress.
- A forbidden line keeps its coordinates; it does not settle.

With the strength from the settlement run (`su_stress = "settlement"`) an undrained soil has the same strength with and without the load. With the strength from the slices, a load that is not consolidated leaves the effective stress as it was (a test holds this to 1e-9), and a consolidated load raises it by the stress of the load.

## Methods

Any of the three methods can search a coupled stage. The factor of safety "with the other choice of `su_stress`" is that of the same slip plane, whatever the method. On the example at 200 days, with the strength from the slices:

- Uplift-Van with two equal circles on the critical circle of Bishop gives Bishop's factor of safety, within 0.1 %;
- Spencer on that circle is within 5 % of Bishop;
- the slip planes that the Uplift-Van and Spencer searches find give the same factor of safety, within 3 %, on a plain stage that has the values of the settlement run as degrees of consolidation and state points.

## Limits

- **No lateral deformation.** The geometry moves only vertically. A low factor of safety is exactly where a 1D settlement model underestimates settlement and where the real toe moves outwards.
- **One way.** A factor of safety below 1 changes nothing in the settlement run.
- **Independent verticals.** There is no horizontal flow, so the pore pressure under a slope is a row of 1D results.
- **Soil outside the settlement model.** The stability model has the layers of the settlement case and the fill, nothing below or beside them.
- **No excavation.** A load that takes away more than was placed is refused.

See also [limitations](../guide/limitations.md).

## References

- Ladd, C.C. (1991). Stability evaluation during staged construction. *Journal of Geotechnical Engineering*, ASCE, 117(4), 540-615. Not opened; cited for the pattern of the factor of safety in time.
