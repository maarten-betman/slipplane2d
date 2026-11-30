# Water

Pore pressure comes from a phreatic line, optionally from heads on reference lines, and optionally from a field on verticals that replaces both inside chosen soils. Water above the surface loads the surface. All lines are polylines with increasing x; a head is given as an elevation in m.

## Phreatic line

Below the phreatic line the pore pressure is hydrostatic: \( u = \gamma_w\,(y_w - y) \), \( y_w \) being the phreatic level, with \( \gamma_w \) = 9.81 kN/m3. Above it the pore pressure is zero. Soil below the line has its saturated unit weight, soil above it the unsaturated one.

With suction switched on, the same line continues above the phreatic level, so the pore pressure there is negative.

## Reference lines

A reference line is a line in the cross-section on which the head is known. It has two heads: one for the soil above it and one for the soil below it. They are usually equal; two values allow a jump of head across the line.

Along a vertical the head is piecewise linear in elevation:

| Stretch of the vertical | Head |
| --- | --- |
| Phreatic level down to the first reference line | From the phreatic level to the head above that line |
| Between two reference lines | From the head below the upper line to the head above the lower line |
| Below the lowest reference line | The head below that line, constant |

With \( h \) the head, the pore pressure is \( u = \gamma_w\,(h - y) \). Since \( y \) is linear along the vertical, a linear head is the same as a linear pore pressure. Without suction a negative result is set to zero.

Reference lines are given from the top down. Two lines may touch but not cross. A reference line that lies at or above the phreatic level at some x is not used at that x.

Lines and heads are not extrapolated. A point at an x that the phreatic line, a reference line above the point or its head line does not reach gives an error.

This is the rule of the D-Stability manual 2024.01, section 5.1.1 (equations 5.1 and 5.2), with two additions: a reference line may have a different head on each side, and the head below the lowest reference line is stated as constant, which the manual leaves open.

## Field on verticals

A field holds values at points on verticals: per vertical a list of elevation and value, from the top down. The value at a point is interpolated first along the two verticals next to the point, at the elevation of the point, and then in x between them.

Nothing is extrapolated. The point must lie between the first and the last vertical, and on both verticals between the highest and the lowest point.

A field can be made clamped (`Field::clamped`). Above the highest and below the lowest point of a vertical its end value then holds; in x nothing changes. This is for verticals that each run from the top to the base of the soil but end at different elevations, as the settled verticals of a [coupled run](coupling.md) do: between two of them the soil reaches higher than the lower one.

A pore pressure field is given together with the soils it covers. Inside those soils it replaces the pressure from the phreatic line and the reference lines; elsewhere the lines are used. A point in a covered soil that the field does not reach gives an error. The field is the full pore pressure in kPa, not the excess over hydrostatic.

The phreatic line still decides the unit weight of the soil and the free water, also inside the soils of the field.

## Example

![Stresses at the slice bases along the critical slip plane of the uplift example](../assets/figures/theory_stresses.png)

The figure shows the total vertical stress, the pore pressure and their difference at the slice bases of the uplift example (`examples/uplift.toml`). The sand below the clay has a reference line with a head above the ground level of the polder. Where the slip plane runs along the base of the clay the pore pressure nearly equals the total stress: 1.4 kPa of effective stress is left.

## Free water

Where the phreatic line is above the surface, the water presses on the surface with \( \gamma_w \) times its depth, normal to the surface. Per slice this gives:

| Quantity | Value |
| --- | --- |
| Vertical force, downwards | Mean pressure on the top of the slice times its width |
| Horizontal force, towards +x | Mean pressure times the rise of the surface over the slice |
| Point of action | The centroid of the pressure along the top of the slice |
| Total vertical stress at the base | Soil column plus \( \gamma_w \) times the water depth above the middle of the slice |

A slice boundary is placed where the phreatic line crosses the surface, so the depth is linear inside a slice.

Water against a vertical step in the surface (a quay wall under water) gives a horizontal force on the slice at the high side of the step, on the part of the face above the slip plane.

### Check: Archimedes

The water pressure all around a body adds up to the weight of the water it displaces, and has no horizontal resultant. For the sliding body that is the free water on top plus the pore pressure on the base. The tests compute both sums from the slices and compare them with \( \gamma_w \) times the area of the body below the phreatic line, for a slope with the water above the crest, half way up and below the toe, and for a quay wall with a circle under the wall and one that comes out through its face. Vertical and horizontal sums agree to 1e-9 of the buoyancy.

## References

- Deltares (2023). D-Stability user manual, version 2024.01.
