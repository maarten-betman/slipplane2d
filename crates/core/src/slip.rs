//! Slip planes: a circle (Bishop), two circles with a horizontal part
//! between them (Uplift-Van) or a polyline (Spencer). Only the shape is
//! here; where it cuts the geometry is in `slice`.

use crate::error::{positive, require, Error};
use crate::geometry::{integral, Point, Polyline, TOL};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle {
    pub xc: f64,
    pub yc: f64,
    pub r: f64,
}

/// Two circles that touch the same horizontal line, and the part of that
/// line between the two centres: the slip plane of Uplift-Van. From left
/// to right it is the lower left quarter of the left circle, the
/// horizontal part, and the lower right quarter of the right circle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DualCircle {
    /// centre of the left circle
    pub xl: f64,
    pub yl: f64,
    /// centre of the right circle
    pub xr: f64,
    pub yr: f64,
    /// elevation of the horizontal part
    pub tangent: f64,
}

impl DualCircle {
    pub fn left(&self) -> Circle {
        Circle { xc: self.xl, yc: self.yl, r: self.yl - self.tangent }
    }

    pub fn right(&self) -> Circle {
        Circle { xc: self.xr, yc: self.yr, r: self.yr - self.tangent }
    }

    /// Finite numbers, both centres above the tangent line, the right
    /// centre not left of the left one.
    pub fn validate(&self) -> Result<(), Error> {
        let d = self;
        require([d.xl, d.yl, d.xr, d.yr, d.tangent].iter().all(|v| v.is_finite()), || {
            "slip plane of two circles: a coordinate is not finite".to_string()
        })?;
        require(positive(d.yl - d.tangent) && positive(d.yr - d.tangent), || {
            format!("slip plane of two circles: both centres ({} and {}) must lie above the tangent line ({})", d.yl, d.yr, d.tangent)
        })?;
        require(d.xr >= d.xl, || {
            format!("slip plane of two circles: the right centre (x = {}) lies left of the left centre (x = {})", d.xr, d.xl)
        })
    }
}

/// A slip plane gives one elevation per x. For a circle that is its lower
/// half.
#[derive(Clone, Debug, PartialEq)]
pub enum SlipPlane {
    Circle(Circle),
    Dual(DualCircle),
    Polyline(Polyline),
}

/// Area under the lower half of a circle between `a` and `b`.
fn circle_integral(c: &Circle, a: f64, b: f64) -> f64 {
    // primitive of sqrt(r^2 - t^2)
    let f = |x: f64| {
        let t = (x - c.xc).clamp(-c.r, c.r);
        0.5 * (t * (c.r * c.r - t * t).max(0.0).sqrt() + c.r * c.r * (t / c.r).asin())
    };
    c.yc * (b - a) - (f(b) - f(a))
}

/// x of the points where the lower half of a circle meets the closed
/// segment `pq`, as far as they lie between `x_lo` and `x_hi`.
fn circle_crossings(c: &Circle, p: Point, q: Point, x_lo: f64, x_hi: f64, out: &mut Vec<f64>) {
    let (dx, dy) = (q.x - p.x, q.y - p.y);
    let (fx, fy) = (p.x - c.xc, p.y - c.yc);
    let a = dx * dx + dy * dy;
    if a == 0.0 {
        return;
    }
    let b = 2.0 * (fx * dx + fy * dy);
    let cc = fx * fx + fy * fy - c.r * c.r;
    let disc = b * b - 4.0 * a * cc;
    if disc < 0.0 {
        return;
    }
    let s = disc.sqrt();
    // the stable form of the two roots
    let qq = -0.5 * (b + if b >= 0.0 { s } else { -s });
    let mut roots = [qq / a, if qq != 0.0 { cc / qq } else { f64::NAN }];
    if disc == 0.0 {
        roots[1] = f64::NAN;
    }
    let eps = TOL / a.sqrt();
    for t in roots {
        if t >= -eps && t <= 1.0 + eps {
            let t = t.clamp(0.0, 1.0);
            let x = p.x + t * dx;
            // lower half of the circle only
            if p.y + t * dy <= c.yc + TOL && x >= x_lo && x <= x_hi {
                out.push(x);
            }
        }
    }
}

/// x of the point where the segment `ab` of a slip plane meets the closed
/// segment `pq`; nothing when they are parallel.
fn segment_crossing(a: Point, b: Point, p: Point, q: Point, out: &mut Vec<f64>) {
    let (rx, ry) = (b.x - a.x, b.y - a.y);
    let (sx, sy) = (q.x - p.x, q.y - p.y);
    let den = rx * sy - ry * sx;
    if den.abs() <= 1e-14 * rx.hypot(ry) * sx.hypot(sy) {
        return;
    }
    let t = ((p.x - a.x) * sy - (p.y - a.y) * sx) / den;
    let s = ((p.x - a.x) * ry - (p.y - a.y) * rx) / den;
    let (et, es) = (TOL / rx.hypot(ry), TOL / sx.hypot(sy));
    if t >= -et && t <= 1.0 + et && s >= -es && s <= 1.0 + es {
        out.push(a.x + t.clamp(0.0, 1.0) * rx);
    }
}

impl SlipPlane {
    /// A circle with a finite centre and a positive radius.
    pub fn circle(xc: f64, yc: f64, r: f64) -> Result<Self, Error> {
        require(xc.is_finite() && yc.is_finite(), || format!("slip circle: the centre ({xc}, {yc}) is not finite"))?;
        require(positive(r), || format!("slip circle: the radius must be positive, got {r}"))?;
        Ok(SlipPlane::Circle(Circle { xc, yc, r }))
    }

    /// Two circles and the horizontal part between them, see `DualCircle`.
    pub fn dual(dual: DualCircle) -> Result<Self, Error> {
        dual.validate()?;
        Ok(SlipPlane::Dual(dual))
    }

    /// A slip plane through the given points, x increasing.
    pub fn polyline(points: &[(f64, f64)]) -> Result<Self, Error> {
        Ok(SlipPlane::Polyline(Polyline::new("slip plane", points)?))
    }

    /// Smallest and largest x of the slip plane.
    pub fn x_range(&self) -> (f64, f64) {
        match self {
            SlipPlane::Circle(c) => (c.xc - c.r, c.xc + c.r),
            SlipPlane::Dual(d) => (d.xl - d.left().r, d.xr + d.right().r),
            SlipPlane::Polyline(p) => (p.x_min(), p.x_max()),
        }
    }

    /// Elevation of the slip plane at `x`; `None` outside its x-range.
    pub fn y_at(&self, x: f64) -> Option<f64> {
        match self {
            SlipPlane::Circle(c) => {
                let dx = x - c.xc;
                (dx.abs() <= c.r).then(|| c.yc - (c.r * c.r - dx * dx).max(0.0).sqrt())
            }
            SlipPlane::Dual(d) => {
                if x >= d.xl && x <= d.xr {
                    return Some(d.tangent);
                }
                let c = if x < d.xl { d.left() } else { d.right() };
                let dx = x - c.xc;
                (dx.abs() <= c.r).then(|| c.yc - (c.r * c.r - dx * dx).max(0.0).sqrt())
            }
            SlipPlane::Polyline(p) => p.y_at(x),
        }
    }

    /// Area under the slip plane between `a` and `b`, both inside its
    /// x-range: the integral of its elevation.
    pub(crate) fn integral(&self, a: f64, b: f64) -> f64 {
        match self {
            SlipPlane::Circle(c) => circle_integral(c, a, b),
            SlipPlane::Dual(d) => {
                let (m1, m2) = (a.max(d.xl).min(b), b.min(d.xr).max(a));
                circle_integral(&d.left(), a, m1) + d.tangent * (m2 - m1).max(0.0) + circle_integral(&d.right(), m2.max(m1), b)
            }
            SlipPlane::Polyline(line) => integral(line.points(), a, b),
        }
    }

    /// x of the points where the slip plane meets the closed segment `pq`.
    /// A segment that lies along the slip plane gives nothing; its end
    /// points are vertices and are slice boundaries already.
    pub(crate) fn crossings(&self, p: Point, q: Point, out: &mut Vec<f64>) {
        match self {
            SlipPlane::Circle(c) => circle_crossings(c, p, q, f64::NEG_INFINITY, f64::INFINITY, out),
            SlipPlane::Dual(d) => {
                circle_crossings(&d.left(), p, q, f64::NEG_INFINITY, d.xl, out);
                if d.xr - d.xl > TOL {
                    segment_crossing(Point::new(d.xl, d.tangent), Point::new(d.xr, d.tangent), p, q, out);
                }
                circle_crossings(&d.right(), p, q, d.xr, f64::INFINITY, out);
            }
            SlipPlane::Polyline(line) => {
                for w in line.points().windows(2) {
                    segment_crossing(w[0], w[1], p, q, out);
                }
            }
        }
    }
}
