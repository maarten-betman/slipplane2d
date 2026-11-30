# Theory overview

This page states in brief what the model solves. The other theory pages give
the detail:

- [Geometry and slices](geometry.md): polygons, slip planes, and the slices
  above a slip plane.
- [Pore pressure and free water](water.md): the phreatic line, heads on
  reference lines, fields on verticals, water on the surface.
- [Strength and yield stress](strength.md): Mohr-Coulomb, SHANSEP, the Su
  table, and the state that gives the yield stress.
- [Bishop and the grid search](bishop.md): circles, moment equilibrium.
- [Uplift-Van](uplift-van.md): two circles with a horizontal part, for a
  weak zone under uplift.
- [Spencer](spencer.md): a slip plane of any shape, full equilibrium.
- [Loads, consolidation and stages](loads-and-stages.md): loads, degrees of
  consolidation, the yield stress through stages, constraints.
- [Coupled stage](coupling.md): how a state of an isotache1d run becomes a
  stage of the stability model.
- [Monte Carlo](montecarlo.md): the spread of the factor of safety.

## What is solved

The model is a limit-equilibrium model. A cross-section is a set of
polygons, each with one soil. A slip plane cuts off a body of soil. The
body is divided into vertical slices, and the equilibrium of the slices
gives the shear stress that the slip plane must carry. The factor of safety
compares that with the shear strength.

![Slices above the critical circle of the example and the forces on one slice](../assets/figures/theory_slices.png)

On a slice act its weight \( W \), the water and the loads on its top, the
normal force \( N \) and the shear force \( T \) on its base, and the
forces of the neighbouring slices on its sides. The three methods differ in
which equilibrium conditions they satisfy and in what they assume about the
forces between slices.

## Factor of safety

The factor of safety \( F \) is the number by which the shear strength must
be divided to bring the body into equilibrium. It is the same along the
whole slip plane, for all methods:

\[
T_i = \frac{\tau_i\, l_i}{F}
\]

with \( \tau_i \) the shear strength at the base of slice \( i \) and
\( l_i \) the length of that base. A value below 1 means that the slope
cannot be in equilibrium on that slip plane.

## Shear strength

The strength is evaluated at the middle of the base of every slice, with
the soil found there. A drained soil follows Mohr-Coulomb,

\[
\tau = c' + \sigma'_n \tan\varphi'
\]

with the effective normal stress \( \sigma'_n \) from the equilibrium of
the slice. An undrained soil has a strength that does not depend on the
normal stress, from SHANSEP:

\[
s_u = S\,\sigma'_v \left( \frac{\sigma'_y}{\sigma'_v} \right)^m
\]

Here \( \sigma'_v = \sigma_v - u \) is the effective vertical stress: the
weight of the soil column, water and loads above the point, minus the pore
pressure. \( \sigma'_y \) is the yield stress, the largest effective
vertical stress the soil has carried. It comes from a POP or an OCR, from
an earlier stage, or from the settlement model in a coupled run.

![Stresses at the slice bases along the critical slip plane of the uplift example](../assets/figures/theory_stresses.png)

The figure shows these stresses along the slip plane of the uplift example.
Under the polder the head in the sand takes nearly all effective stress
from the base of the clay, and with it the strength.

## The three methods

| | Bishop | Uplift-Van | Spencer |
|---|---|---|---|
| Slip plane | circle | two circles with a horizontal part | any shape |
| Equilibrium | moments of the body, vertical forces per slice | moments of each circular part, horizontal forces of the middle part | horizontal forces, vertical forces and moments |
| Forces between slices | horizontal | horizontal, on the two bars | inclined at one angle \( \theta \) |
| Unknowns | \( F \) | \( F \) and the height of the active bar force | \( F \) and \( \theta \) |
| Search | grid of centres and tangent lines | differential evolution on five values | differential evolution on the points of the slip plane |
| Use for | most slopes | soft soil on a sand layer with a high head | a slip plane along a weak layer |

For Bishop the factor of safety is

\[
F = \frac{R \sum_i \tau_i\, l_i}{|M_d|}, \qquad
\tau_i = \frac{c_i + \sigma'_{v,i} \tan\varphi_i}{1 + \tan\alpha_i \tan\varphi_i / F}
\]

with \( R \) the radius, \( M_d \) the driving moment about the centre and
\( \alpha_i \) the base angle of the slice. \( F \) is on both sides and is
found by iteration.

## The search

A search computes many slip planes and keeps the one with the lowest factor
of safety. The grid search of Bishop computes every combination of a centre
and a tangent line; the other two use a seeded optimiser. Every slip plane
that was tried is kept with its factor of safety, or with the reason it has
none: a slip plane that cannot be computed is rejected, never repaired.

![Lowest factor of safety per centre of the grid of the example](../assets/figures/bishop_overview.png)

## Stages and coupling

A case can hold several stages. The yield stress of a stage is never below
the yield stress an earlier stage had at the same point, so soil that
consolidated under a load keeps its strength gain.

In a coupled run every stage is built from a state of an isotache1d
settlement calculation: the cells give the settled geometry, the pore
pressure and the yield stress. The result is a factor of safety against
time.

![Factor of safety against time of the coupled example and its lowest stage](../assets/figures/coupled.png)

## Conventions

| Quantity | Convention |
|---|---|
| Units | m, kPa, kN/m3; \( \gamma_w \) = 9.81 kN/m3 |
| Coordinates | \( x \) horizontal, elevation \( y \) positive upwards |
| Stress | compression positive |
| Base angle \( \alpha \) | positive when the base rises towards +x |
| Driving moment | positive when it turns the body to the left (towards -x) |
| Direction of sliding | to the left or to the right; a mirrored case gives the same result |

## References

- Bishop, A.W. (1955). The use of the slip circle in the stability analysis of slopes. *Géotechnique* 5(1), 7-17. Not opened; the formulation is that of the D-Stability manual.
- Deltares (2023). D-Stability user manual, version 2024.01.
- Ladd, C.C. and Foott, R. (1974). New design procedure for stability of soft clays. *Journal of the Geotechnical Engineering Division*, ASCE, 100(7), 763-786. Not opened; the SHANSEP formula is that of the D-Stability manual.
- Spencer, E. (1967). A method of analysis of the stability of embankments assuming parallel inter-slice forces. Géotechnique 17(1), 11-26. Not opened; the equations here are derived from the three equilibrium conditions and the assumption named above.
- Van, M.A. (2001). New approach for uplift induced slope failure. Proceedings of the 15th International Conference on Soil Mechanics and Geotechnical Engineering, Istanbul, 2285-2288. **Not opened**; the method is taken from the D-Stability manual.
