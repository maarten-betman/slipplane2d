# Limitations

The package is under construction. This page lists what the parts that exist do not do; it grows with every work package. What is planned is in [`PLAN.md`](../../PLAN.md), what is out of scope in [the requirements](../requirements.md), section 8.

## State of the package

- No factor of safety is computed yet. Geometry, slip planes, slices and water exist; strength, the methods, the case file and the command line program follow.
- The geometry is used from Rust only. There is no case file and no Python package yet.

## Geometry

- The surface cannot overhang, and there can be no holes in the soil. A vertical step is accepted.
- The model has no soil outside its left and right end. A slip plane that reaches a side is rejected; make the model wider.
- Gaps and overlaps between polygons up to 1e-6 m are accepted without a warning.

## Slip planes and slices

- A slip plane that comes out at the surface and goes in again, for example a circle through a ditch, is rejected as a whole. The part on either side of the ditch is not computed separately.
- The base of a slice of a circle is the chord, so the weight of the sliding body is slightly too low. The difference vanishes with the square of the slice width.
- A slice base that lies exactly on the boundary between two soils gets the upper soil.
- Loads are not yet part of the total vertical stress.

## Water

- There is no seepage calculation. Pore pressure comes from the lines and heads that are given, or from a field computed elsewhere.
- Lines, heads and fields are not extrapolated. A line that is too short gives an error at the first point that needs it, not when the case is read.
- A field needs both neighbouring verticals at the elevation of the point. Near a sloping boundary, where one vertical ends higher than the other, it has no value.
- Whether the interpolation between reference lines equals that of D-Stability in every detail has not been checked.
- Water against a vertical step is included; water in a tension crack is not.
