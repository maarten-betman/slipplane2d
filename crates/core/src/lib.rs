//! 2D limit-equilibrium slope stability for soft soil.
//!
//! - `geometry`: soils, polygons and their validation, conversion from
//!   layers given by base polylines, the soil column and the total vertical
//!   stress at a point
//! - `slip`:     slip planes: a circle or a polyline
//! - `slice`:    slices of the body above a slip plane
//! - `strength`: shear strength models, the yield stress state, strength at
//!   the base of a slice
//! - `water`:    phreatic line, reference lines with heads, free water, pore
//!   pressure from a field on verticals
//! - `load`:     uniform and line loads, excess pore pressure from
//!   degrees of consolidation, what a stage hands to the next
//! - `montecarlo`: seeded draws of the strength parameters, and the
//!   statistics of the factors of safety
//! - `bishop`:   Bishop's method on a circle and the grid search
//! - `uplift`:   Uplift-Van on two circles with a horizontal part, and
//!   its search
//! - `spencer`:  Spencer's method on any slip plane, and its search
//! - `error`:    the error type; nothing here panics on user input
//!
//! Units: m, kPa, kN/m3. `x` is horizontal, elevation `y` is positive
//! upwards.

pub mod bishop;
pub mod error;
pub mod geometry;
pub mod load;
pub mod montecarlo;
mod optimise;
pub mod slice;
pub mod slip;
pub mod spencer;
pub mod strength;
pub mod uplift;
pub mod water;

pub use bishop::{
    bishop, bishop_search, forbidden_line, BishopGrid, BishopResult, Direction, Range, SearchResult, Settings, SliceResult, Stage, Trial,
    F_TOLERANCE,
};
pub use error::{Error, Reject};
pub use geometry::{ColumnPart, Geometry, Layer, Point, Polygon, Polyline, Soil, GAMMA_W, TOL, TOL_GAP};
pub use load::{LineLoad, Loads, SoilConsolidation, StageData, UniformLoad, MIN_SPREAD_WIDTH};
pub use montecarlo::{in_parallel, lognormal_factor, statistics, Draw, MonteCarlo, Realised, Statistics, Variation};
pub use slice::{slices, slices_of_body, sliding_bodies, sliding_range, Slice};
pub use slip::{Circle, DualCircle, SlipPlane};
pub use spencer::{
    spencer, spencer_search, Optimiser, SearchPoint, SpencerArea, SpencerResult, SpencerSearch, SpencerSlice, SpencerTrial,
    EQUILIBRIUM_TOLERANCE,
};
pub use uplift::{uplift_van, uplift_van_search, Interval, UpliftVanArea, UpliftVanResult, UpliftVanSearch, UpliftVanTrial};
pub use strength::{base_strength, BaseStrength, Model, State, StateKind, StateLine, StatePoint, Strength};
pub use water::{Field, ReferenceLine, Water};
