//! Loads on the surface, excess pore pressure from degrees of
//! consolidation, and what an earlier stage hands to a later one.
//!
//! A load does three things (D-Stability manual 2024.01, sections 5.2,
//! 5.3, 7.3.1.3 and 9):
//!
//! - it is a force on the slice it stands on, so it drives the slide;
//! - it raises the total vertical stress in the soil below it, spread
//!   over a width that grows with depth;
//! - where the soil has not consolidated under it, part of that stress is
//!   excess pore pressure: `(1 - U) * sigma_load` below the phreatic line.
//!
//! The weight of a soil that was placed in the stage gives excess pore
//! pressure in the same way, per soil below it.

use crate::error::{positive, require, Error};
use crate::geometry::{Geometry, Polyline, GAMMA_W, TOL};
use crate::slice::Slice;
use crate::strength::State;
use crate::water::Water;

/// A line load without spread is spread over this width [m].
pub const MIN_SPREAD_WIDTH: f64 = 0.01;

/// A load on the surface between two x, in kPa.
#[derive(Clone, Debug, PartialEq)]
pub struct UniformLoad {
    pub x_start: f64,
    pub x_end: f64,
    /// magnitude [kPa], downwards
    pub q: f64,
    /// Spread angle with the vertical [degrees]: below the load its
    /// stress acts on a width that grows by `tan(spread)` per metre of
    /// depth on each side.
    pub spread: f64,
    /// Degree of consolidation under this load per soil, as (soil,
    /// percentage). A soil that is not listed is fully consolidated.
    pub consolidation: Vec<(usize, f64)>,
}

/// A load on a line across the section, in kN per metre.
#[derive(Clone, Debug, PartialEq)]
pub struct LineLoad {
    /// Where it acts: on the surface or inside the soil.
    pub x: f64,
    pub y: f64,
    /// magnitude [kN/m]
    pub force: f64,
    /// Angle with the vertical [degrees]: 0 is straight down, positive
    /// leans towards +x.
    pub angle: f64,
    /// spread angle about its direction [degrees]
    pub spread: f64,
    /// as for `UniformLoad`
    pub consolidation: Vec<(usize, f64)>,
}

/// The weight of soil `load` has consolidated to `degree` per cent in
/// soil `soil`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoilConsolidation {
    pub load: usize,
    pub soil: usize,
    pub degree: f64,
}

/// The loads of a stage and its degrees of consolidation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Loads {
    pub uniform: Vec<UniformLoad>,
    pub line: Vec<LineLoad>,
    pub consolidation: Vec<SoilConsolidation>,
}

fn degrees(list: &[(usize, f64)], n_soils: usize, name: &str) -> Result<(), Error> {
    for (i, &(soil, degree)) in list.iter().enumerate() {
        require(soil < n_soils, || format!("{name}: consolidation {i} names soil {soil}, but there are {n_soils} soils"))?;
        require((0.0..=100.0).contains(&degree), || {
            format!("{name}: a degree of consolidation is between 0 and 100 per cent, got {degree}")
        })?;
        require(list[..i].iter().all(|other| other.0 != soil), || format!("{name}: soil {soil} has two degrees of consolidation"))?;
    }
    Ok(())
}

fn spread_ok(spread: f64, name: &str) -> Result<(), Error> {
    require((0.0..90.0).contains(&spread), || format!("{name}: the spread angle must be from 0 to below 90 degrees, got {spread}"))
}

/// The part of a load that is still pore pressure in `soil`.
fn undissipated(list: &[(usize, f64)], soil: usize) -> f64 {
    list.iter().find(|entry| entry.0 == soil).map_or(0.0, |entry| 1.0 - entry.1 / 100.0)
}

impl UniformLoad {
    /// Increase of the total vertical stress at a point [kPa].
    pub fn stress(&self, geometry: &Geometry, x: f64, y: f64) -> f64 {
        let (Some(y_start), Some(y_end)) = (geometry.surface_y(self.x_start), geometry.surface_y(self.x_end)) else {
            return 0.0;
        };
        let tan = self.spread.to_radians().tan();
        let lo = self.x_start - (y_start - y).max(0.0) * tan;
        let hi = self.x_end + (y_end - y).max(0.0) * tan;
        if x < lo || x > hi {
            return 0.0;
        }
        self.q * (self.x_end - self.x_start) / (hi - lo)
    }
}

impl LineLoad {
    /// Increase of the total vertical stress at a point [kPa].
    pub fn stress(&self, x: f64, y: f64) -> f64 {
        let (sin, cos) = self.angle.to_radians().sin_cos();
        let (dx, dy) = (x - self.x, y - self.y);
        // along the load and across it
        let depth = dx * sin - dy * cos;
        let across = dx * cos + dy * sin;
        if depth < 0.0 {
            return 0.0;
        }
        let width = (2.0 * depth * self.spread.to_radians().tan()).max(MIN_SPREAD_WIDTH);
        if across.abs() > 0.5 * width {
            return 0.0;
        }
        self.force * cos / width
    }
}

impl Loads {
    pub fn is_empty(&self) -> bool {
        self.uniform.is_empty() && self.line.is_empty() && self.consolidation.is_empty()
    }

    /// Every rule of the loads on this geometry.
    pub fn validate(&self, geometry: &Geometry) -> Result<(), Error> {
        let n = geometry.soils().len();
        let (x_min, x_max) = (geometry.x_min(), geometry.x_max());
        for (i, l) in self.uniform.iter().enumerate() {
            let name = format!("uniform load {i}");
            require(l.x_start.is_finite() && l.x_end.is_finite() && l.x_end > l.x_start, || {
                format!("{name}: it must end right of where it starts, got {} to {}", l.x_start, l.x_end)
            })?;
            require(l.x_start >= x_min && l.x_end <= x_max, || {
                format!("{name}: it runs from {} to {}, outside the model ({x_min} to {x_max})", l.x_start, l.x_end)
            })?;
            require(positive(l.q), || format!("{name}: the magnitude must be positive, got {}", l.q))?;
            spread_ok(l.spread, &name)?;
            degrees(&l.consolidation, n, &name)?;
        }
        for (i, l) in self.line.iter().enumerate() {
            let name = format!("line load {i}");
            require(l.x.is_finite() && l.y.is_finite(), || format!("{name}: its place is not finite"))?;
            let top = geometry.surface_y(l.x);
            require(top.is_some(), || format!("{name}: x = {} is outside the model ({x_min} to {x_max})", l.x))?;
            let top = top.unwrap_or(l.y);
            require(l.y <= top + 1e-6 && geometry.base_y(l.x).is_some_and(|base| l.y >= base), || {
                format!("{name}: the point ({}, {}) is not on the surface or in the soil (surface at {top})", l.x, l.y)
            })?;
            require(positive(l.force), || format!("{name}: the magnitude must be positive, got {}", l.force))?;
            require(l.angle.is_finite() && l.angle.abs() < 90.0, || {
                format!("{name}: the angle with the vertical must be between -90 and 90 degrees, got {}", l.angle)
            })?;
            spread_ok(l.spread, &name)?;
            degrees(&l.consolidation, n, &name)?;
        }
        for (i, c) in self.consolidation.iter().enumerate() {
            let name = format!("consolidation {i}");
            require(c.load < n && c.soil < n, || format!("{name}: it names soil {} and {}, but there are {n} soils", c.load, c.soil))?;
            require((0.0..=100.0).contains(&c.degree), || {
                format!("{name}: a degree of consolidation is between 0 and 100 per cent, got {}", c.degree)
            })?;
            require(self.consolidation[..i].iter().all(|o| (o.load, o.soil) != (c.load, c.soil)), || {
                format!("{name}: the same pair of soils is given twice")
            })?;
        }
        Ok(())
    }

    /// The x where a load starts or ends: slice boundaries.
    pub fn edges(&self) -> Vec<f64> {
        let mut xs: Vec<f64> = self.uniform.iter().flat_map(|l| [l.x_start, l.x_end]).collect();
        xs.extend(self.line.iter().map(|l| l.x));
        xs
    }

    /// Increase of the total vertical stress at a point by all loads [kPa].
    pub fn stress(&self, geometry: &Geometry, x: f64, y: f64) -> f64 {
        self.uniform.iter().map(|l| l.stress(geometry, x, y)).sum::<f64>() + self.line.iter().map(|l| l.stress(x, y)).sum::<f64>()
    }

    /// Excess pore pressure at a point in `soil` [kPa]: what the soil has
    /// not yet taken of the loads and of the weight of the soils above
    /// it. Zero at and above the phreatic line, and without water. In a
    /// soil with a pore pressure field only the loads count: the field
    /// has the weight of the soil in it.
    pub fn excess(&self, geometry: &Geometry, water: Option<&Water>, soil: usize, x: f64, y: f64) -> Result<f64, Error> {
        let Some(water) = water else { return Ok(0.0) };
        if self.is_empty() {
            return Ok(0.0);
        }
        let level = water.level(x)?;
        if y >= level {
            return Ok(0.0);
        }
        let mut u = 0.0;
        for l in &self.uniform {
            let part = undissipated(&l.consolidation, soil);
            if part > 0.0 {
                u += part * l.stress(geometry, x, y);
            }
        }
        for l in &self.line {
            let part = undissipated(&l.consolidation, soil);
            if part > 0.0 {
                u += part * l.stress(x, y);
            }
        }
        // A pore pressure field is the pore pressure under the weight of
        // the soil already; it knows nothing of the loads above.
        let entries: Vec<&SoilConsolidation> = self.consolidation.iter().filter(|c| c.soil == soil && c.degree < 100.0).collect();
        if !entries.is_empty() && !water.field_covers(soil) {
            for part in geometry.column(x) {
                let (lo, hi) = (part.y_bot.max(y), part.y_top);
                if hi <= lo {
                    continue;
                }
                let above = geometry.polygons()[part.polygon].soil;
                let Some(entry) = entries.iter().find(|c| c.load == above) else { continue };
                // effective weight: unsaturated above the phreatic level, submerged below
                let s = &geometry.soils()[above];
                let dry = (hi - lo.max(level)).max(0.0);
                let wet = (hi.min(level) - lo).max(0.0);
                u += (1.0 - entry.degree / 100.0) * (s.gamma_unsat * dry + (s.gamma_sat - GAMMA_W) * wet);
            }
        }
        Ok(u)
    }

    /// Put the loads on the slices: the forces on their tops, the stress
    /// and the excess pore pressure at the middle of their bases.
    pub(crate) fn apply(&self, geometry: &Geometry, water: Option<&Water>, slices: &mut [Slice]) -> Result<(), Error> {
        if self.is_empty() {
            return Ok(());
        }
        let last = slices.len().saturating_sub(1);
        for (i, sl) in slices.iter_mut().enumerate() {
            for l in &self.uniform {
                let (a, b) = (sl.x_left.max(l.x_start), sl.x_right.min(l.x_end));
                if b > a {
                    sl.load_v += l.q * (b - a);
                    sl.load_vx += l.q * (b - a) * 0.5 * (a + b);
                }
            }
            for l in &self.line {
                let inside = l.x >= sl.x_left && (l.x < sl.x_right || (i == last && l.x <= sl.x_right));
                let base = sl.base_left + (sl.base_right - sl.base_left) * (l.x - sl.x_left) / sl.width;
                if inside && l.y >= base - TOL {
                    let (sin, cos) = l.angle.to_radians().sin_cos();
                    sl.load_v += l.force * cos;
                    sl.load_vx += l.force * cos * l.x;
                    sl.load_h += l.force * sin;
                    sl.load_hy += l.force * sin * l.y;
                }
            }
            sl.sigma_v += self.stress(geometry, sl.x_mid, sl.base_mid);
            sl.u += self.excess(geometry, water, sl.soil, sl.x_mid, sl.base_mid)?;
        }
        Ok(())
    }
}

/// What a stage hands to the stages after it: enough to say what the
/// effective vertical stress and the yield stress were at a point.
#[derive(Clone, Debug)]
pub struct StageData {
    pub geometry: Geometry,
    pub water: Option<Water>,
    pub loads: Loads,
    /// the state points and lines of that stage
    pub state: Option<State>,
}

impl StageData {
    /// Effective vertical stress at a point in this stage [kPa]: soil,
    /// free water and loads above it, minus the pore pressure with its
    /// excess. `None` where the stage has no soil.
    pub fn effective_stress(&self, x: f64, y: f64) -> Result<Option<f64>, Error> {
        let Some(polygon) = self.geometry.polygon_at(x, y) else { return Ok(None) };
        let soil = self.geometry.polygons()[polygon].soil;
        let phreatic: Option<&Polyline> = self.water.as_ref().map(Water::phreatic);
        let mut sigma = self.geometry.total_vertical_stress(x, y, phreatic)? + self.loads.stress(&self.geometry, x, y);
        let mut u = 0.0;
        if let Some(water) = &self.water {
            sigma += water.free_water_pressure(&self.geometry, x)?;
            u = water.pressure_in(Some(soil), x, y)? + self.loads.excess(&self.geometry, Some(water), soil, x, y)?;
        }
        Ok(Some(sigma - u))
    }

    /// Yield stress at a point in this stage [kPa]: from its state, and
    /// never below its effective vertical stress. `None` where the stage
    /// has no soil.
    pub fn yield_stress(&self, x: f64, y: f64) -> Result<Option<f64>, Error> {
        let Some(stress) = self.effective_stress(x, y)? else { return Ok(None) };
        let Some(polygon) = self.geometry.polygon_at(x, y) else { return Ok(None) };
        let soil = self.geometry.polygons()[polygon].soil;
        Ok(Some(match &self.state {
            Some(state) => state.yield_stress(polygon, soil, x, y, stress)?,
            None => stress.max(0.0),
        }))
    }
}
