//! 2D limit-equilibrium slope stability for soft soil.
//!
//! - `geometry`: soils, polygons and their validation, conversion from
//!   layers given by base polylines, the soil column and the total vertical
//!   stress at a point
//! - `slip`:     slip planes: a circle or a polyline
//! - `slice`:    slices of the body above a slip plane
//! - `error`:    the error type; nothing here panics on user input
//!
//! Units: m, kPa, kN/m3. `x` is horizontal, elevation `y` is positive
//! upwards.

pub mod error;
pub mod geometry;
pub mod slice;
pub mod slip;

pub use error::{Error, Reject};
pub use geometry::{ColumnPart, Geometry, Layer, Point, Polygon, Polyline, Soil, GAMMA_W, TOL, TOL_GAP};
pub use slice::{slices, sliding_range, Slice};
pub use slip::{Circle, SlipPlane};
