# Spencer and the search for a slip plane

Spencer's method works on a slip plane of any shape: a circle, or a line through given points. It satisfies the equilibrium of horizontal forces, of vertical forces and of moments, where Bishop leaves the horizontal forces out. It is the method for a slip plane that follows a weak layer.

## Forces on a slice

Slices are vertical, as for [Bishop](bishop.md), and the base of a slice is a straight line. On a slice act:

| Force | Meaning |
| --- | --- |
| \( W \) | weight |
| \( V \), \( H \) | water: the free water on the top (down, and towards +x), and in \( H \) also the pore water pressure on the two vertical sides |
| \( N \) | total normal force on the base, in the middle of the base |
| \( T \) | shear force on the base, \( T = (c\,l + (N - u\,l) \tan\varphi) / F \) |
| \( E \) | effective interslice force on each side, horizontal part; its vertical part is \( E \tan\theta \) |

The inclination \( \theta \) of the interslice forces is the same for all slices. That is Spencer's assumption (Spencer, 1967).

With \( \alpha_d \) the base angle in the sense of sliding and \( s \) = +1 for sliding to the left, -1 to the right, the two force equations of a slice are

\[
E_{right} - E_{left} = H - s N \sin\alpha_d + s T \cos\alpha_d
\]

\[
N \left( \cos\alpha_d + \tan\theta \sin\alpha_d \right)
= W + V + s \tan\theta\, H + T \left( \tan\theta \cos\alpha_d - \sin\alpha_d \right)
\]

For a given \( F \) and \( \theta \) the second gives \( N \) and \( T \) of every slice, the first the interslice forces from left to right.

## Factor of safety

Two conditions fix \( F \) and \( \theta \):

- the interslice force is zero at the far end of the body;
- the moment of all forces on the body about one point is zero.

They are solved together by Newton's method, starting from horizontal interslice forces (\( \theta \) = 0) and the \( F \) that then meets the first condition. The search ends when the force and the moment that are left are below 1e-10 of the loads on the body. Both are in the result (`force_residual`, `moment_residual`).

The factor of safety is the same number as for Bishop: available over mobilised shear strength, the same along the whole slip plane. For an undrained soil \( T = s_u\, l / F \).

## Water on the sides of a slice

The inclination applies to the effective interslice force only. The pore water pressure on a side of a slice is a horizontal force: water carries no shear. It is found by integrating the pore pressure along the side, from the slip plane to the surface.

This matters. With one inclination for the total force, water pressure included, a slope under water does not come out as a slope with its submerged weight, and neither does a slope with flow parallel to it. The four infinite-slope tests hold both. D-Stability describes the interslice force as the sum of effective force and water (manual 2024.01, section 7.6), with one angle; expect small differences from it on slopes with water.

## Tension

When the effective normal force on the base of a drained slice comes out negative, the slice keeps its cohesion only (`no_tension` in the slice table), as for Bishop. Near the crest of a slope with cohesion the interslice force changes sign: the soil would have to pull. The method does not cut that off; the thrust line shows it.

## Thrust line

The thrust line is where the horizontal interslice force (effective force and water together) acts on every boundary between two slices. It follows from the moments on each slice, from left to right. Inside the body it should lie between the slip plane and the surface, usually in the lower half. Where the interslice force passes through zero the line runs away from the body; the plot script draws only the part inside it, and `run` prints at how many boundaries it lies outside.


![Fredlund and Krahn, case 1: slip circle, thrust line and the interslice force along the body](../assets/figures/spencer_forces.png)

The figure shows the thrust line and the horizontal interslice force of the homogeneous slope of Fredlund and Krahn (1977), in the units of the paper. The force is zero at both ends, as the first condition asks. Near the crest it is a small pull; the thrust line is not drawn there.

## Search

A slip plane in a search has a fixed number of points. Each point moves on its own line, from `from` to `to`, as in D-Stability (manual section 8.1.3). The first and the last point lie on the surface, at an x between the x of `from` and of `to`; the points in between lie on their line. A slip plane whose x does not increase from point to point, or that comes above the surface on its way, has no result.

The optimiser is differential evolution: a population of slip planes; every generation each plane is offered a mix of three others (\( a + 0.7\,(b - c) \), taken per point with a chance of 0.9) and is replaced when the mix is not worse. D-Stability uses a genetic algorithm; the two need not find the same plane.

- **Seed.** All random numbers of a generation are drawn before its slip planes are computed, in a fixed order. The same seed gives the same search on any number of threads.
- **Cost.** `population * (generations + 1)` slip planes.
- **Bounds.** When a point of the best slip plane lies at an end of its line, the result says so: a lower factor of safety may exist outside the search area.
- **Overview.** Every slip plane that was computed is kept with its factor of safety or the reason it has none.

A point has one line to move on, so the search area decides the shape of what can be found. In a weak layer, put the lines where the plane should run; the ACADS 3(a) case gives 1.255 with the lines along the base of the layer and 1.28 with the lines along its middle.

![ACADS 3(a): slip planes tried, the critical one and its thrust line](../assets/figures/acads-3a.png)

## Checks

| Check | Reference | Result |
| --- | --- | --- |
| Infinite slope, dry, \( c = 0 \) | \( \tan\varphi / \tan\beta \) | within 3 % (the ends are 2 % of the body) |
| Infinite slope with cohesion | \( \dfrac{c + \gamma z \cos^2\beta \tan\varphi}{\gamma z \sin\beta \cos\beta} \) | same |
| The same with flow parallel to the slope | the formula with \( u = \gamma_w z \cos^2\beta \) | same |
| The same under water | the formula with \( \gamma - \gamma_w \) | same |
| Circle in undrained soil | Bishop | within (slice width / radius) squared |
| Mirrored slope | the same \( F \) and \( \theta \) | to 1e-9 |
| Fredlund and Krahn (1977), case 1 | 2.073 (paper), 2.075 (Slide2) | 2.075 |
| ACADS 3(b), given slip surface | 1.277 (Spencer, Slide2) | 1.278 |
| ACADS 3(a), search | referee 1.24 to 1.27; 1.246 (Spencer, Slide2) | 1.255 |
| Optimiser against brute force, ten seeds | lowest of 31 x 31 x 31 slip planes | not above it, at most 1 % below, seeds within 0.1 % |

Sources and what was and was not opened: [`benchmarks/README.md`](https://github.com/maarten-betman/slipplane2d/blob/main/benchmarks/README.md).

## References

- Spencer, E. (1967). A method of analysis of the stability of embankments assuming parallel inter-slice forces. Géotechnique 17(1), 11-26. Not opened; the equations here are derived from the three equilibrium conditions and the assumption named above.
- Fredlund, D.G. and Krahn, J. (1977). Comparison of slope stability methods of analysis. *Canadian Geotechnical Journal* 14(3), 429-439. Not opened; geometry and values as restated in the Slide2 verification manual.
- Giam, P.S.K. and Donald, I.B. (1989). Example problems for testing soil slope stability programs. Civil Engineering Research Report 8/1989, Monash University. Not opened; the problems are taken from the verification manuals of Slide and SLOPE/W.
- Storn, R. and Price, K. (1997). Differential evolution: a simple and efficient heuristic for global optimization over continuous spaces. Journal of Global Optimization 11, 341-359. Not opened; the scheme used is the common "rand/1/bin".
