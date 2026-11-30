# Shear strength and state

A soil has one strength model, and optionally a second one for the part at and above the phreatic line. The strength is evaluated at the middle of the base of each slice. Mohr-Coulomb, SHANSEP and the Su table follow the D-Stability manual 2024.01, sections 6.1 to 6.3; the undrained strength given directly is an addition.

## Stresses

The effective vertical stress at the middle of a slice base is the total vertical stress minus the pore pressure there:

\[
\sigma'_v = \sigma_v - u
\]

It can be negative, for example under a high head. The undrained models then use zero; the value itself is kept in the result.

## Mohr-Coulomb (drained)

\[
\tau = c' + \sigma'_n \tan\varphi'
\]

\( \sigma'_n \) is the effective normal stress on the slice base, which the limit-equilibrium method supplies. With a dilatancy angle \( \psi \) the strength is (Davis, 1968; equation 6.1 of the manual):

\[
\tau = c'\,\frac{\cos\psi\,\cos\varphi'}{1 - \sin\psi\,\sin\varphi'} + \sigma'_n\,\frac{\cos\psi\,\sin\varphi'}{1 - \sin\psi\,\sin\varphi'}
\]

For \( \psi = \varphi' \) this is the first form, and that is what a soil without \( \psi \) gets. For \( \psi = 0 \) it is \( c' \cos\varphi' + \sigma'_n \sin\varphi' \).

!!! note
    D-Stability's "Mohr-Coulomb advanced" has \( \psi = 0 \) as its default. Here the default is \( \psi = \varphi' \), the classic criterion. \( \psi \) is accepted from 0 to \( \varphi' \).

## SHANSEP (undrained)

\[
s_u = S\,\sigma'_v \left(\frac{\sigma'_y}{\sigma'_v}\right)^m
\]

and zero when \( \sigma'_v \) is zero or less. \( \sigma'_y \) is the yield stress, see below.


![SHANSEP: undrained shear strength against effective vertical stress for a POP, an OCR and on unloading](../assets/figures/theory_strength.png)

Left: the strength of a normally consolidated soil is a straight line; a POP adds most at low stress, an OCR is a constant factor. Right: a soil unloaded from a yield stress of 80 kPa keeps its strength with \( m = 1 \) and loses part of it with a lower \( m \); loaded past the yield stress it is normally consolidated again.

## Su table (undrained)

The table holds points of effective vertical stress and \( s_u \). Between points it is linear, beyond the last point it is constant, and a table without a point at zero stress is extended to the origin.

\[
s_u = s_{u,table}(\sigma'_y)\left(\frac{\sigma'_v}{\sigma'_y}\right)^{1-m}
\]

This is equation 6.18 of the manual with the yield stress as the highest effective stress the soil has had. With \( m = 1 \) the strength is the table value at the yield stress. Without a state the yield stress equals \( \sigma'_v \) and the strength is the table value at \( \sigma'_v \), for any \( m \). SHANSEP is the special case of a table that is the straight line \( S\,\sigma'_y \).

## Undrained strength given directly

\( s_u \) at a reference elevation, plus an increase per metre below it. The result is never below zero. D-Stability does not have this model; most published benchmarks state the strength this way.

## Two models in one soil

A soil may have a second model that applies where the middle of the slice base lies at or above the phreatic line, and everywhere when the case has no water. A typical use is drained strength above the water and undrained below it.

## Yield stress

The state of a stage gives the yield stress. A state has a kind, which holds for its state lines and for its state points; a point may have a kind of its own:

| Kind | Yield stress |
| --- | --- |
| POP | \( \sigma'_v + \mathrm{POP} \) |
| OCR | \( \mathrm{OCR}\,\sigma'_v \) |
| Yield stress | The value, but not below \( \sigma'_v \) |

\( \sigma'_v \) here is the effective vertical stress of the stage itself. The yield stress is never below \( \sigma'_v \), so a soil without any state is normally consolidated.

A **state point** gives its value to the whole polygon it lies in. A polygon takes at most one point. A yield stress can also be given as the yield stress at the point itself (`at_point` in the case file): the polygon then gets the POP that gives it there, \( \text{value} - \sigma'_v \) at the point and not below zero, with \( \sigma'_v \) that of the stage, its loads and excess pore pressure included. That is what D-Stability does with a yield stress in a state point.

**State lines** are lines in the cross-section with a value against x. Between two state lines the value is linear along the vertical. A line can have a second value that holds just below it (`value_below`): the value then jumps at the line, and a point on the line has the upper value. Nothing is extrapolated: above the highest line, below the lowest line and beyond the end of a line there is no value, and the soil is normally consolidated there. An extended state (`extend`, off by default) holds the value of the highest line above it and that of the lowest line below it, as D-Stability does. A state point in a polygon goes before the lines.

!!! note
    D-Stability interpolates between a state line and a layer with a state point as if the value outside the layer were zero, and warns against combining them. Here they do not interact: a polygon with a point has that value, the rest follows the lines. On the tutorial of D-Stability, which has both, the yield stress agrees within 0.2 % (see [the comparison](../validation/dstability.md)).

How the yield stress carries over from one stage to the next is on the page [Loads, consolidation and stages](loads-and-stages.md).

## Strength and yield stress from a field

A field on verticals (see [Water](water.md)) can supply the yield stress or \( s_u \) directly, in the soils it is given for. This is how a coupled run with isotache1d passes its state.

- A **yield stress field** replaces the state points and lines in its soils. The result is still not below \( \sigma'_v \).
- An **su field** replaces the undrained model in its soils. Where such a soil is drained (Mohr-Coulomb above the phreatic line) the field is not used.

A point in a covered soil that the field does not reach gives an error.

## References

- Davis, E.H. (1968). Theories of plasticity and the failure of soil masses. In *Soil Mechanics: Selected Topics* (ed. I.K. Lee), Butterworths. Not opened; the formula is equation 6.1 of the D-Stability manual.
- Deltares (2023). D-Stability user manual, version 2024.01.
- Ladd, C.C. and Foott, R. (1974). New design procedure for stability of soft clays. *Journal of the Geotechnical Engineering Division*, ASCE, 100(7), 763-786. Not opened; the SHANSEP formula is that of the D-Stability manual.
