# Bishop and the grid search

Bishop's simplified method gives the factor of safety of a circular slip plane from the moment equilibrium of the whole body and the vertical equilibrium of every slice. The formulation is that of the D-Stability manual 2024.01, sections 7.3 and 7.4.

## Factor of safety

The factor of safety \( F \) is the number by which the shear strength must be divided to bring the body into equilibrium. It is the same along the whole slip plane.

\[
F = \frac{R \sum_i \tau_i\, l_i}{|M_d|}
\]

\( R \) is the radius, \( l_i \) the length of the base of slice \( i \) and \( \tau_i \) its shear strength. \( M_d \) is the driving moment about the centre.

For a drained slice the strength depends on \( F \) through the normal stress:

\[
\tau_i = \frac{c_i + \sigma'_{v,i} \tan\varphi_i}{1 + \tan\alpha_i \tan\varphi_i / F}, \qquad
\sigma'_{n,i} = \sigma'_{v,i} - \frac{\tau_i}{F}\tan\alpha_i
\]

\( \sigma'_v \) is the effective vertical stress at the middle of the base: soil column plus free water, minus pore pressure. For an undrained slice \( \tau_i = s_{u,i} \).

\( F \) is found by repeating the first formula, starting from 1, until two values differ less than 1e-8. A circle that needs more than 200 steps has no result.


![Slices above the critical circle of the example and the forces on one slice](../assets/figures/theory_slices.png)

## Driving moment and direction

\[
M_d = \sum_i W_i\,(x_{W,i} - x_c) + M_{water}
\]

\( W_i \) is the weight of the slice and \( x_W \) its line of action. \( M_{water} \) is the moment of the free water on the surface, from its vertical and horizontal forces per slice (see [Water](water.md)). Pore pressure on the base is not in it: it is in \( \sigma'_v \).

A positive \( M_d \) turns the body to the left (towards -x), a negative one to the right. The base angle \( \alpha \) of a slice is positive when the base rises towards +x; the formulas use the angle in the sense of the sliding, \( \alpha \) for sliding to the left and \( -\alpha \) for sliding to the right. A mirrored slope gives the same factor of safety.

The direction can be restricted to left or right; circles that slide the other way are then rejected. A circle without a driving moment, such as one in level ground, is rejected too.

## Two limits

Both are those of D-Stability and both are reported per slice.

**Steep negative base angles.** Where the base rises steeply against the sliding, at the toe, the formula for \( \tau \) grows without bound. The angle in that formula is therefore not taken below

\[
\alpha_{min} = \tfrac{1}{2}\arctan\!\left(\frac{\tan\varphi}{F}\right) - 45^\circ
\]

**No tension.** When the effective normal stress comes out negative it is set to zero, and \( \tau \) is the cohesion alone. This happens near the crest in soil with cohesion, and where the pore pressure exceeds the total stress.

## A circle that cuts off more than one body

A circle can cut the surface more than twice: it comes out in a ditch and goes in again, or it passes through the toe of a steep slope and goes on below the ground in front of it. Each body is a slip plane of its own. All are computed and the lowest factor of safety is the result of the circle.

!!! note
    D-Stability takes the body with the largest area. That misses the critical circle of a steep slope, whose centre lies in front of the slope: the circle through the toe also cuts off a shallow, symmetric body under the low ground, which has no driving moment but can have the larger area.

## Minimum depth and length

Two optional limits skip slip planes that are of no interest. `min_depth` asks that the highest slice, from the middle of its base to the surface, is at least that high. `min_length` asks that the base of the body is at least that long. Both are off at 0. They follow the constraints of D-Stability (manual, section 8.2.1).

In soil without cohesion the lowest factor of safety belongs to a slip plane of no depth, \( \tan\varphi / \tan\beta \). Without a minimum depth a search ends there.

## Grid search

A search computes every combination of a centre on a rectangular grid and a horizontal tangent line; the radius is the height of the centre above the tangent line. The circle with the lowest factor of safety is the result.

With the moving grid on, the grid is extended by one step on every side where the lowest value lies on its edge, and this is repeated until it does not. A range with fewer than three values does not move. The result says when the lowest value still lies on an edge, so a search that ended on a bound is visible.


![Lowest factor of safety per centre of the grid of the example](../assets/figures/bishop_overview.png)

The figure shows the lowest factor of safety of every centre of the grid of the example, over its 15 tangent lines. The lowest value, 1.287, lies inside the grid.

!!! warning
    The moving grid stops at the first minimum that is not on an edge of the circles tried so far. That need not be the lowest of the whole area. Start with a grid that covers the area where the critical circle is expected, and use the moving grid as a safeguard.

The safety overview lists every circle that was tried with its factor of safety, or with the reason it has none. The circles are computed in parallel; the result does not depend on the number of threads, and of two circles with exactly the same factor of safety the first in the order of the overview wins.

## Checks

| Check | Reference | Result |
| --- | --- | --- |
| Quarter circle behind a vertical cut, undrained | \( F = 3 \pi s_u / (2 \gamma H) \) | within 0.02 % with 5 mm slices |
| One circle, undrained | \( F = s_u R L / M \) from the slices | to machine precision |
| One circle, drained, with a phreatic line | 1.29428, Bishop written out in `validation/bishop-reference/reference.py` | 1.29428 with 0.05 m slices |
| Mirrored slope | Same \( F \), other direction | to 1e-9 |
| Water above the whole slope | \( F \) of the slope without water and with the submerged unit weight | within 4 (slice width / radius)^2 |
| Free water in front of the slope | Driving moment by hand | to 1e-8 |
| Stability numbers for \( \varphi = 0 \), slopes of 90, 75 and 60 degrees, and 30 degrees on a firm base | 3.831, 4.565, 5.247 and 6.107 from `reference.py`; the first three are 0.261, 0.219 and 0.191 as \( c / (\gamma H F) \), the values of Taylor (1937) | grid search 0.06 to 0.3 % above |
| ACADS problem 1(a) | Referee answer 1.00; Bishop 0.987 (Slide) and 0.993 (SLOPE/W) | 0.985 |
| ACADS problem 1(c), three soils | Referee answer 1.39; Bishop 1.405 (Slide) and 1.413 (SLOPE/W) | 1.403 |

Sources and what was and was not opened are in [`benchmarks/README.md`](https://github.com/maarten-betman/slipplane2d/blob/main/benchmarks/README.md).

With the default slice width of 0.5 m the factor of safety of the drained circle differs 0.03 % from the value with 0.05 m slices. A grid of 93 025 circles on ACADS 1(a) takes under a second on a machine with several cores.

## References

- Bishop, A.W. (1955). The use of the slip circle in the stability analysis of slopes. *Géotechnique* 5(1), 7-17. Not opened; the formulation is that of the D-Stability manual.
- Deltares (2023). D-Stability user manual, version 2024.01.
- Giam, P.S.K. and Donald, I.B. (1989). Example problems for testing soil slope stability programs. Civil Engineering Research Report 8/1989, Monash University. Not opened; the problems are taken from the verification manuals of Slide and SLOPE/W.
- Taylor, D.W. (1937). Stability of earth slopes. *Journal of the Boston Society of Civil Engineers* 24(3). Not opened; the stability numbers are computed by `reference.py`.
