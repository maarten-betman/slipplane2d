# Geometry and slices

A cross-section is a set of closed polygons, each with one soil. The model checks the polygons when the geometry is built, and cuts the body above a slip plane into slices whose weight is exact for the polygons. Units are m, kPa and kN/m3; \( x \) is horizontal and the elevation \( y \) is positive upwards.

## Polygons

A polygon is a list of points; the first point need not be repeated at the end, and the direction does not matter. A geometry is accepted when:

| Rule | Message contains |
| --- | --- |
| There is at least one soil; names are not empty and not repeated; `gamma_unsat` and `gamma_sat` are positive | `no soils`, `no name`, `given twice`, `gamma_unsat`, `gamma_sat` |
| There is at least one polygon; its soil exists | `no polygons`, `soil index` |
| A polygon has at least three points, all finite, no two neighbours the same | `at least 3 points`, `not finite`, `same point` |
| A polygon does not cross or touch itself, and no edge runs back over the one before | `crosses or touches itself`, `run back` |
| A polygon has an area | `no area` |
| Polygons do not overlap | `overlap` |
| Every vertical between the left and the right end of the model meets soil as one unbroken stretch | `gap between polygons`, `folds back` |

The last rule covers three things: a hole between polygons, a strip of x without soil, and a surface that overhangs. A vertical step in the surface (a quay wall) is accepted.

A polygon may have a vertex on the edge of its neighbour where the neighbour has none. Two points closer than 1e-9 m are the same point; a gap or an overlap up to 1e-6 m is accepted.

The check works on strips. The x of all vertices and of all crossings between edges divide the model into strips in which no edge starts, ends or crosses another, so the order of the edges along a vertical is the same over the whole strip and one check in the middle of each strip is enough.

## Layers with base polylines

`Geometry::from_layers` takes a surface and layers from top to bottom, each with the polyline of its base: the form of an [isotache1d](https://github.com/maarten-betman/isotache1d) case file. The rules are those of isotache1d:

- the model spans the x-range of the surface;
- a base is constant beyond the ends of its polyline;
- a base above the base of the layer over it is lowered to it, so the layer has no thickness there;
- a layer thinner than 1e-6 m is pinched out. A layer that is pinched out over part of the width gives one polygon for each part that is left.

A test compares the soil column of the converted geometry with this rule at 1601 positions.

## Soil column and total vertical stress

The column at \( x \) lists the soils a vertical meets, from the top down. On a vertical boundary it is the column just right of the boundary; at the right end of the model the one just left of it.

The total vertical stress at a point is the weight of the column above it: the unsaturated unit weight above the phreatic line and the saturated one below it. It is zero at and above the surface. Free water on the surface is added per slice, see [Water](water.md); loads are not part of it yet. Nothing is extrapolated: a point outside the model, below its base or outside the phreatic line gives an error.

A point on the boundary between two polygons belongs to the upper polygon.

## Slip planes

A slip plane is a circle or a polyline with increasing x. Of a circle only the lower half is used. A sliding body is the soil between the slip plane and the surface, from one point where the slip plane meets the surface to the next.

A circle can cut off more than one body: at a ditch or a berm, or at the toe of a steep slope. Each body counts as a slip plane of its own; see [Bishop](bishop.md) for how they are used. A polyline is given as one body.

A slip plane, or one of the bodies of a circle, is rejected and never repaired when it:

| Reason | Example |
| --- | --- |
| does not pass below the surface | a circle above the ground |
| is a polyline that comes above the surface between its ends | a point of the polyline above the ground |
| leaves the model through a side or the base | a circle that is cut by the edge of the model |
| does not start and end on the surface | a polyline with an end below the surface; a circle with its centre so low that its lower half ends inside the soil |

A slip plane may touch the base of the model.

## Slices

![Slices above the critical circle of the example and the forces on one slice](../assets/figures/theory_slices.png)

The figure shows the 42 slices above the critical circle of the example.


Slice boundaries are placed at:

- every vertex of the geometry, of the phreatic line, of the reference lines and their head lines, and of a polyline slip plane;
- every crossing of the slip plane with a polygon edge, the phreatic line or a reference line;
- every point where the phreatic line crosses the surface;
- every x the caller adds (load edges).

Slices wider than the maximum width are divided into equal parts. Boundaries closer than 1e-6 m to each other are merged.

The base of a slice is the straight line between its two end points on the slip plane; for a circle that is the chord. All slice quantities belong to that line:

| Quantity | Definition |
| --- | --- |
| Base angle \( \alpha \) | \( \operatorname{atan2}(y_{right} - y_{left},\ b) \) with \( b \) the width: positive when the base rises towards +x, whatever the direction of sliding |
| Weight | Unit weight times the exact area of each polygon inside the slice and above the base, split at the phreatic line |
| Line of action of the weight | First moment of those areas over the weight |
| Total vertical stress | Weight of the soil column above the middle of the base, plus the free water on it |
| Pore pressure | At the middle of the base |
| Soil | The soil at the middle of the base |

Because the base of a slice of a circle is the chord, the slices together miss the slivers between the chords and the arc. The tests use this: the sum of the slice weights plus the weight of the slivers (a closed form per slice) equals the weight of the circular segment to 1e-10 kN/m. With slices of 0.05 m on a circle of 5 m radius the missing weight is below 0.01 % of the total.

When all boundaries inside a slice are straight and do not cross its base, the weight equals the total vertical stress at the middle of the base times the width. This identity is tested too.
