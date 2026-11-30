//! Water: the phreatic line, head lines on reference lines, free water on
//! the surface, and pore pressure from a field on verticals.
//!
//! Along a vertical the head is piecewise linear in elevation. It equals
//! the phreatic level at the phreatic line. At a reference line it is
//! `head_above` seen from above and `head_below` seen from below; between
//! two lines it is linear, and below the lowest line it is constant. The
//! pore pressure is `GAMMA_W * (head - y)`.

use crate::error::{require, Error};
use crate::geometry::{check_stacked, Geometry, Polyline, GAMMA_W, TOL};

/// A line in the cross-section on which the head is known.
#[derive(Clone, Debug, PartialEq)]
pub struct ReferenceLine {
    pub line: Polyline,
    /// head at the line for the soil above it, as an elevation [m]
    pub head_above: Polyline,
    /// head at the line for the soil below it [m]
    pub head_below: Polyline,
}

impl ReferenceLine {
    /// A reference line with the same head on both sides.
    pub fn new(line: Polyline, head: Polyline) -> Self {
        ReferenceLine { line, head_above: head.clone(), head_below: head }
    }
}

/// Values on verticals: per vertical a list of (elevation, value) from the
/// top down. A value at a point is interpolated first along the two
/// verticals next to it, then in x between them. Nothing is extrapolated:
/// the point must lie between the first and the last vertical and, on both
/// verticals, between the highest and the lowest value.
///
/// `clamped` changes the last rule: above the highest and below the lowest
/// value of a vertical its end value then holds. It is for verticals that
/// each cover the soil from top to bottom, but end at different
/// elevations, as the settled verticals of a settlement calculation do.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    xs: Vec<f64>,
    verticals: Vec<Vec<(f64, f64)>>,
    clamped: bool,
}

impl Field {
    /// `name` is used in the error message. x must increase from vertical
    /// to vertical, the elevation must decrease along a vertical.
    pub fn new(name: &str, xs: Vec<f64>, verticals: Vec<Vec<(f64, f64)>>) -> Result<Self, Error> {
        require(!xs.is_empty(), || format!("{name}: a field needs at least one vertical"))?;
        require(xs.len() == verticals.len(), || {
            format!("{name}: {} x-positions for {} verticals", xs.len(), verticals.len())
        })?;
        require(xs.iter().all(|x| x.is_finite()), || format!("{name}: an x-position is not finite"))?;
        require(xs.windows(2).all(|w| w[1] > w[0]), || format!("{name}: x must increase from vertical to vertical"))?;
        for (x, v) in xs.iter().zip(&verticals) {
            require(!v.is_empty(), || format!("{name}: the vertical at x = {x} has no values"))?;
            require(v.iter().all(|p| p.0.is_finite() && p.1.is_finite()), || {
                format!("{name}: the vertical at x = {x} has a value that is not finite")
            })?;
            require(v.windows(2).all(|w| w[1].0 < w[0].0), || {
                format!("{name}: the elevation must decrease along the vertical at x = {x}")
            })?;
        }
        Ok(Field { xs, verticals, clamped: false })
    }

    /// Let the end values of a vertical hold above and below it. Between
    /// the verticals nothing changes, and in x nothing is extrapolated.
    pub fn clamped(mut self) -> Self {
        self.clamped = true;
        self
    }

    pub fn xs(&self) -> &[f64] {
        &self.xs
    }

    fn on_vertical(&self, v: &[(f64, f64)], y: f64) -> Option<f64> {
        if y.is_nan() {
            return None;
        }
        if !(y <= v[0].0 && y >= v[v.len() - 1].0) {
            if !self.clamped {
                return None;
            }
            return Some(if y > v[0].0 { v[0].1 } else { v[v.len() - 1].1 });
        }
        // first point below y; the pair before it holds y
        let i = v.partition_point(|p| p.0 >= y);
        if i >= v.len() {
            return Some(v[v.len() - 1].1);
        }
        if i == 0 {
            return Some(v[0].1);
        }
        let (a, b) = (v[i - 1], v[i]);
        Some(a.1 + (b.1 - a.1) * (a.0 - y) / (a.0 - b.0))
    }

    /// The value at a point, `None` where the field does not reach.
    pub fn value(&self, x: f64, y: f64) -> Option<f64> {
        let n = self.xs.len();
        if !(x >= self.xs[0] && x <= self.xs[n - 1]) {
            return None;
        }
        let i = self.xs.partition_point(|&v| v <= x);
        if i >= n {
            return self.on_vertical(&self.verticals[n - 1], y);
        }
        let (xa, xb) = (self.xs[i - 1], self.xs[i]);
        let a = self.on_vertical(&self.verticals[i - 1], y)?;
        if x == xa {
            return Some(a);
        }
        let b = self.on_vertical(&self.verticals[i], y)?;
        Some(a + (b - a) * (x - xa) / (xb - xa))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Water {
    phreatic: Polyline,
    reference_lines: Vec<ReferenceLine>,
    suction: bool,
    field: Option<(Field, Vec<usize>)>,
}

impl Water {
    /// Hydrostatic below the phreatic line, zero above it.
    pub fn new(phreatic: Polyline) -> Self {
        Water { phreatic, reference_lines: Vec::new(), suction: false, field: None }
    }

    /// Reference lines from the top down. Two lines may touch but must not
    /// cross where both exist.
    pub fn with_reference_lines(mut self, lines: Vec<ReferenceLine>) -> Result<Self, Error> {
        let geometric: Vec<&Polyline> = lines.iter().map(|r| &r.line).collect();
        check_stacked(&geometric, "reference line")?;
        self.reference_lines = lines;
        Ok(self)
    }

    /// With suction the pore pressure above the phreatic line is negative
    /// (hydrostatic) and negative pressures below it are kept; without it
    /// they are zero.
    pub fn with_suction(mut self, suction: bool) -> Self {
        self.suction = suction;
        self
    }

    /// Pore pressure [kPa] from a field. Inside the soils listed it
    /// replaces the pressure from the phreatic line and the reference
    /// lines. `soils` are indices into the soils of the geometry.
    pub fn with_field(mut self, field: Field, soils: Vec<usize>) -> Self {
        self.field = Some((field, soils));
        self
    }

    /// The pore pressure in this soil comes from the field.
    pub fn field_covers(&self, soil: usize) -> bool {
        self.field.as_ref().is_some_and(|(_, soils)| soils.contains(&soil))
    }

    pub fn phreatic(&self) -> &Polyline {
        &self.phreatic
    }

    pub fn reference_lines(&self) -> &[ReferenceLine] {
        &self.reference_lines
    }

    pub fn suction(&self) -> bool {
        self.suction
    }

    fn at(line: &Polyline, what: impl FnOnce() -> String, x: f64) -> Result<f64, Error> {
        line.y_at(x).ok_or_else(|| {
            Error::InvalidInput(format!("{} ({} to {}) does not reach x = {x}", what(), line.x_min(), line.x_max()))
        })
    }

    /// Phreatic level at `x`.
    pub fn level(&self, x: f64) -> Result<f64, Error> {
        Self::at(&self.phreatic, || "the phreatic line".into(), x)
    }

    /// Pore pressure at a point from the phreatic line and the reference
    /// lines, without the field. A reference line at or above the phreatic
    /// level at this x is not used here.
    pub fn pressure_from_heads(&self, x: f64, y: f64) -> Result<f64, Error> {
        let yw = self.level(x)?;
        if y >= yw {
            return Ok(if self.suction { GAMMA_W * (yw - y) } else { 0.0 });
        }
        let (mut y_up, mut h_up) = (yw, yw);
        let mut head = None;
        for (i, r) in self.reference_lines.iter().enumerate() {
            let yr = Self::at(&r.line, || format!("reference line {i}"), x)?;
            if yr >= yw - TOL {
                continue;
            }
            if y >= yr {
                let h = Self::at(&r.head_above, || format!("the head above reference line {i}"), x)?;
                head = Some(if y_up - yr > TOL { h_up + (h - h_up) * (y_up - y) / (y_up - yr) } else { h });
                break;
            }
            y_up = yr;
            h_up = Self::at(&r.head_below, || format!("the head below reference line {i}"), x)?;
        }
        let u = GAMMA_W * (head.unwrap_or(h_up) - y);
        Ok(if self.suction { u } else { u.max(0.0) })
    }

    /// Pore pressure at a point in the given soil (`None`: no soil).
    pub(crate) fn pressure_in(&self, soil: Option<usize>, x: f64, y: f64) -> Result<f64, Error> {
        if let (Some((field, soils)), Some(soil)) = (&self.field, soil) {
            if soils.contains(&soil) {
                return field.value(x, y).ok_or_else(|| {
                    Error::InvalidInput(format!(
                        "the pore pressure field does not reach the point x = {x}, y = {y} in soil {soil}, which it should cover"
                    ))
                });
            }
        }
        self.pressure_from_heads(x, y)
    }

    /// Pore pressure [kPa] at a point of the geometry: from the field in
    /// the soils the field covers, else from the phreatic line and the
    /// reference lines.
    pub fn pore_pressure(&self, geometry: &Geometry, x: f64, y: f64) -> Result<f64, Error> {
        let soil = geometry.polygon_at(x, y).map(|ip| geometry.polygons()[ip].soil);
        self.pressure_in(soil, x, y)
    }

    /// Pressure of the free water on the surface at `x` [kPa]: zero where
    /// the phreatic line is below the surface.
    pub fn free_water_pressure(&self, geometry: &Geometry, x: f64) -> Result<f64, Error> {
        let top = geometry
            .surface_y(x)
            .ok_or_else(|| Error::InvalidInput(format!("x = {x} is outside the model")))?;
        Ok(GAMMA_W * (self.level(x)? - top).max(0.0))
    }
}
