# Loads, consolidation, stages and constraints

## Loads

A **uniform load** \( q \) in kPa acts on the surface between \( x_{start} \) and \( x_{end} \). A **line load** \( F \) in kN/m acts at a point on the surface or in the soil, at an angle \( \omega \) with the vertical (positive leans towards +x). A load does three things, as in D-Stability (manual 2024.01, sections 5.3, 7.3.1.3 and 9).

**It is a force on the slices.** The part of a uniform load on a slice is a vertical force at the middle of that part. A line load is a force on the slice it stands on, if it lies on or above the slip plane: \( F \cos\omega \) down and \( F \sin\omega \) towards +x. These forces enter the equations of the methods next to the weight and the free water. The edges of the loads are slice boundaries.

**It raises the total vertical stress below it**, spread over a width that grows with depth. For a uniform load with spread angle \( \delta \), at elevation \( y \):

\[
x_{lo} = x_{start} - (y_{start} - y) \tan\delta, \qquad
x_{hi} = x_{end} + (y_{end} - y) \tan\delta
\]

\[
\sigma_{load} = q\,\frac{x_{end} - x_{start}}{x_{hi} - x_{lo}}
\quad \text{for } x_{lo} \le x \le x_{hi}, \text{ else } 0
\]

\( y_{start} \) and \( y_{end} \) are the elevations of the surface at the two ends of the load.

For a line load, at a distance \( d \) along its direction and \( a \) across it:

\[
w = \max(2 d \tan\delta,\ 0.01\ \text{m}), \qquad
\sigma_{load} = \frac{F \cos\omega}{w}
\quad \text{for } |a| \le w/2 \text{ and } d \ge 0, \text{ else } 0
\]


![Spread of a uniform load and of a line load with depth](../assets/figures/loads_spread.png)

The stress is added to the total vertical stress at the middle of every slice base. The whole load arrives at every depth; the spread zone is not cut off at the surface of a slope.

**Where the soil has not consolidated under it, part of that stress is pore pressure**: \( (1 - U)\,\sigma_{load} \) below the phreatic line, with \( U \) the degree of consolidation of the soil at that point for this load. A soil that is not named has \( U \) = 100 %.

The two parts are not the same thing. The force on the slices is the load itself; the stress at the bases is the spread load. A load without spread on a slip plane that passes below a block of soil of the same weight gives the same factor of safety as that block, in all three methods; a test holds this to 1e-7.

## Degrees of consolidation for the weight of a soil

Soil that was placed in a stage is a load as well. For a pair of soils, `load` and `soil`, a degree of consolidation \( U \) says how much of the effective weight of soil `load` the soil `soil` below it has taken (manual section 5.2). At a point in `soil`, below the phreatic line:

\[
u_{excess} = \sum_{j} (1 - U_j) \left( \gamma_{unsat,j}\, h_{dry,j} + (\gamma_{sat,j} - \gamma_w)\, h_{wet,j} \right)
\]

The sum is over the soils \( j \) above the point.

\( h_{dry} \) and \( h_{wet} \) are the thickness of the loading soil above the point, above and below the phreatic level. The excess pore pressure is added to the pore pressure from the head lines. It is zero at and above the phreatic line, and in a soil whose pore pressure comes from a field.

The degrees are per soil, where D-Stability has them per layer. Give two layers of one material two soils when they need different degrees: `examples/stages.toml` does so for its two lifts.

## Stages

A case can hold several stages. Each has its geometry, water, loads and state, is run with the same settings and the same search, and gives its own result. In the case file a stage starts as a copy of the stage before it; what it gives replaces that part.

**The yield stress is carried through the stages.** At a point, the yield stress of a stage is never below the yield stress any earlier stage had at that point. The yield stress of an earlier stage is what its own state points and lines give on its own effective stress, and at least that effective stress. So:

- A POP or OCR given in the first stage holds for the stress of the first stage. Later stages do not add it again to their own, higher, stress.
- Soil that consolidated under a fill in one stage is overconsolidated when the fill is taken away in the next.
- The effective stress of an earlier stage is the one that stage has, with its excess pore pressure. A load that had consolidated for 40 % leaves 40 % of its stress as yield stress.
- A point is the same point in every stage: by its coordinates. Where an earlier stage had no soil, it leaves nothing.

This differs from the wording of requirement S7, which takes the stress of an earlier stage "at full consolidation". That would let a stage that says "20 % consolidated" give the strength of 100 % to the stage after it. To give a stage the benefit of full consolidation, add a stage that has it, as the example does.

The state itself is not copied to the next stage: it belongs to the stage that gives it.

## The example

`examples/stages.toml`: an embankment on peat and clay in two lifts.

| Stage | Factor of safety |
| --- | --- |
| before | 25.9 (nearly level ground) |
| lift 1 placed (peat 20 %, clay 10 % consolidated) | 1.064 |
| lift 1 consolidated | 1.559 |
| lift 2 placed (peat 50 %, clay 30 %) | 1.000 |
| lift 2 consolidated | 1.165 |
| traffic, 13 kPa, not consolidated | 1.004 |

![Factor of safety of the stages of the staged example](../assets/figures/stages_fs.png)

![The last stage of the example: traffic load on the embankment](../assets/figures/stages.png)

## Constraints

- **Forbidden lines** (a sheet pile wall, a structure): a slip plane that crosses one is rejected. A line that ends above the slip plane does not stop it.
- **Entry and exit zone**: the entry point is the end of the slip plane on the active, high side (the right end for a slide to the left), the exit point the other end. Each can be held to an interval of x.
- **Minimum depth and length**: see [Bishop](bishop.md).
- **Spencer only**: the smallest angle between two slice bases next to each other (180 degrees is straight; D-Stability's default is 120), and the smallest share of the points of the thrust line that lie inside the body (D-Stability's default is 0.8). Both are off by default here.

A constraint that is not given changes nothing.

## Checks

| Check | Reference | Result |
| --- | --- | --- |
| Stress below a uniform load | the formula, on the crest and on a slope; the whole load arrives at every depth | exact; integral within 0.02 of 60 kN/m |
| Stress below a line load | the formula, straight and leaning 20 degrees | exact |
| A load of 21 kPa without spread | a block of soil of 21 kPa on the same place, Bishop, Spencer and Uplift-Van, drained and SHANSEP | equal to 1e-7 |
| Moment of a uniform and a leaning line load in Bishop, \( \varphi \) = 0 | by hand | to 1e-7 |
| Excess pore pressure under a load and under the weight of a soil | by hand | exact |
| Degrees of consolidation in three layers | table 5.2 of the D-Stability manual | exact |
| Yield stress left by a load of 30 kPa, by a load consolidated for 40 %, by a POP of 20 kPa | \( \sigma' + 30 \), \( \sigma' + 12 \), \( \sigma' + 20 \), and \( s_u \) from it | exact |
| Forbidden line, zones, angle between bases, thrust line | the geometry of the slip plane | accepted on one side of the limit, rejected on the other |
| A coupled stage against a plain stage on the same geometry, with a degree of consolidation and a state point per piece of soil set to the values of the settlement run | each other (tier 5 of the requirements) | 1.1915 against 1.1903 half-way consolidation, 1.3468 against 1.3464 at the end; accepted 3 % |

## References

- Deltares (2023). D-Stability user manual, version 2024.01.
