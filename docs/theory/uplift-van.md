# Uplift-Van and its search

Uplift-Van is the method for a slip plane that follows a weak horizontal zone: soft soil on a sand layer with a high head, where the water pressure takes the effective stress, and with it the strength, from the base of the soft soil. A circle cannot follow such a zone. The slip plane of Uplift-Van can: two circles with a horizontal part between them (Van, 2001; D-Stability manual 2024.01, section 7.5).

![The uplift example: dike on soft clay over sand, slip plane with two circles and a horizontal part](../assets/figures/uplift.png)

## Slip plane

The two circles touch the same horizontal line, the tangent line. From left to right the slip plane is the lower left quarter of the left circle, the tangent line from below the left centre to below the right centre, and the lower right quarter of the right circle. Five numbers fix it: the two centres and the level of the tangent line. The right centre does not lie left of the left one; at the same x the horizontal part has no length.

The body is cut in three by a vertical through each centre. These two verticals are the bars. The part that drives the slide is the active part, the other the passive part: for a slide to the left the right circle is active.


![The slip plane of Uplift-Van on the uplift example, with its parts, the two bars and the forces on them](../assets/figures/uplift_scheme.png)

## Equilibrium

Each circular part is in moment equilibrium about its own centre, as in [Bishop](bishop.md), with one force more: the horizontal force on its bar. The middle part is in horizontal equilibrium. With

| Symbol | Meaning |
| --- | --- |
| \( M \) | moment of the weight and the free water of a circular part about its centre, positive when it turns the part to the left |
| \( S \) | \( \sum \tau\, l \) over the slices of a part |
| \( I \) | effective force on a bar, positive in compression |
| \( P \) | force of the pore water on a bar |
| \( d \), \( a \) | distance from the centre down to \( I \), and to \( P \) |
| \( H \) | horizontal force of the free water on the middle part, towards +x |
| \( s \) | +1 for sliding to the left, -1 to the right |

the three equations are

\[
\begin{aligned}
\text{right part:} \quad & M_r - s\,\frac{R_r S_r}{F} - I_r d_r - P_r a_r = 0 \\
\text{left part:} \quad & M_l - s\,\frac{R_l S_l}{F} + I_l d_l + P_l a_l = 0 \\
\text{middle part:} \quad & I_l + P_l + s\,\frac{S_m}{F} + H - I_r - P_r = 0
\end{aligned}
\]

Taking \( I_l \) and \( I_r \) out gives the factor of safety:

\[
F = \frac{R_l S_l / d_l + S_m + R_r S_r / d_r}{|D|}, \qquad
D = \frac{M_r - P_r a_r}{d_r} + \frac{M_l + P_l a_l}{d_l} + P_r - P_l - H
\]

The sign of \( D \) is the direction of sliding. \( \tau \) in the circular parts is that of Bishop, with its limit on the base angle and its tension cut-off. On the horizontal part \( \tau = c + \sigma'_v \tan\varphi \), or \( s_u \). \( F \) is on both sides and is found by iteration from 1, until two values differ less than 1e-8.

The pore water force on a bar is the pore pressure integrated from the tangent line to the surface, as for the sides of a slice in [Spencer](spencer.md).

## Where the bar forces act

- The force on the passive bar acts at a third of the height of the bar above the tangent line.
- The force on the active bar acts where the moments on the middle part about the tangent line ask for it: \( I_{act}\, h_{act} = I_{pas}\, h_{pas} \), with \( h \) the height of a bar force above the tangent line, plus the moments of the pore water on the two bars and of the free water on the middle part. The weight of the middle part and the reaction below it are taken to cancel.

\( h_{act} \) depends on \( F \) and \( F \) on \( h_{act} \); they are iterated together, the arm to 1e-8 m. Two cases are flagged in the result:

- **`tension`**: one of the bar forces is a pull. The active force stays at a third of its bar, as in D-Stability.
- **`arm_limited`**: the moments put the active force below the tangent line or above the surface. It is put at that end of the bar. D-Stability does not describe a limit.

A slip plane whose iteration does not settle in 500 steps has no result.

## What is computed and what is not

Only a body that reaches over both centres is computed. A body that lies on one circle only is a circle of Bishop; it is rejected here ("the sliding body does not reach over both circle centres"). When the slip plane cuts off several bodies, the lowest factor of safety of those that qualify counts.

With both centres at the same place the two bars are one, their forces cancel, and the method is Bishop.

## Search

The search area is a rectangle for each centre and a band for the tangent line: five values. A bound with one number fixes a value. The optimiser is the one of the Spencer search, differential evolution with a seed; D-Stability uses a particle swarm, so the two need not find the same slip plane. A slip plane with the right centre left of the left centre has no result and is skipped.

- **Seed.** The same seed gives the same search on any number of threads.
- **Cost.** `population * (generations + 1)` slip planes.
- **Bounds.** When a value of the best slip plane lies on a bound of its interval, the result says so.
- **Overview.** Every slip plane that was computed is kept with its factor of safety or the reason it has none.

!!! warning
    The search tends to put the passive centre as low as the search area allows. A low centre gives a small circle that leaves the ground steeply. Bishop's formula limits the base angle of such slices (see [Bishop](bishop.md)), so the steepness costs nothing, while the arc and the weight on it become smaller. In the example the factor of safety is 1.053 with the passive centre allowed down to 0.5 m above the ground, 1.064 from 3 m (the example as it is) and 1.107 from 10 m; change the lower bound of `left.y` in `examples/uplift.toml` to see it. The formulas are those of D-Stability, so expect the same there. Choose the lower bound of the passive centre on purpose, and read the warning about bounds.

## The example

`examples/uplift.toml`: a dike on 2 m of crust and 3 m of soft clay over sand, with the river at +4 m. The head in the sand is +2.5 m at the toe, which leaves 1.4 kPa of effective stress at the base of the clay there.

| Method | Factor of safety | Slip plane |
| --- | --- | --- |
| Uplift-Van, search | 1.064 | tangent line at the base of the clay, horizontal part 3.3 m |
| Bishop, grid search on the same case | 1.119 | circle that touches the base of the clay |

## Checks

| Check | Reference | Result |
| --- | --- | --- |
| Two equal circles on one centre | Bishop on that circle, drained, undrained, with and without water | equal to 1e-7 |
| Fill with a vertical face, undrained soil, 9 m of horizontal part | by hand: closed forms for the moments and the arcs, the arm by bisection: \( F \) = 1.32574, bar forces 308.5 and 390.0 kN/m, arm 1.3185 m | 1.32574 with 0.01 m slices; forces and arm to 1e-4 |
| Slope under standing water | the same slope, dry, with its submerged weight | within 2e-4 with 0.02 m slices |
| Mirrored case | the same \( F \), forces and arms on the other side | to 1e-7 |
| Clay lifted by the head in the sand | no strength on the horizontal part in the polder; the three equations above hold with the forces of the result and the pore pressure integrated by another routine | rest below 1e-4 |
| Search with three free values | brute force on 25 x 25 x 25 slip planes, ten seeds | between 2 % below and 0.05 % above it |

The hand calculation, for the slip plane with centres (-6, 3) and (3, 8) and the tangent line at -5, in soil of 16 kN/m3 with \( s_u \) = 12 kPa: \( M_r \) = 6480 and \( M_l \) = -1266.7 kNm/m, \( S_l \) = 113.89, \( S_m \) = 108 and \( S_r \) = 196.25 kN/m.

No published benchmark for Uplift-Van was found that can be run without D-Stability; the comparison with D-Stability waits for runs of our own cases, see [D-Stability](../validation/dstability.md).

## References

- Van, M.A. (2001). New approach for uplift induced slope failure. Proceedings of the 15th International Conference on Soil Mechanics and Geotechnical Engineering, Istanbul, 2285-2288. **Not opened**; the method is taken from the D-Stability manual.
- Deltares (2023). D-Stability user manual, version 2024.01, sections 7.5 and 8.6.
