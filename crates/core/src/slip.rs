//! Slip planes: a circle (Bishop) or a polyline (Spencer). Only the shape
//! is here; where it cuts the geometry is in `slice`.

use crate::error::{positive, require, Error};
use crate::geometry::{integral, Point, Polyline, TOL};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle {
    pub xc: f64,
    pub yc: f64,
    pub r: f64,
}

/// A slip plane gives one elevation per x. For a circle that is its lower
/// half.
#[derive(Clone, Debug, PartialEq)]
pub enum SlipPlane {
    Circle(Circle),
    Polyline(Polyline),
}

impl SlipPlane {
    /// A circle with a finite centre and a positive radius.
    pub fn circle(xc: f64, yc: f64, r: f64) -> Result<Self, Error> {
        require(xc.is_finite() && yc.is_finite(), || format!("slip circle: the centre ({xc}, {yc}) is not finite"))?;
        require(positive(r), || format!("slip circle: the radius must be positive, got {r}"))?;
        Ok(SlipPlane::Circle(Circle { xc, yc, r }))
    }

    /// A slip plane through the given points, x increasing.
    pub fn polyline(points: &[(f64, f64)]) -> Result<Self, Error> {
        Ok(SlipPlane::Polyline(Polyline::new("slip plane", points)?))
    }

    /// Smallest and largest x of the slip plane.
    pub fn x_range(&self) -> (f64, f64) {
        match self {
            SlipPlane::Circle(c) => (c.xc - c.r, c.xc + c.r),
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
            SlipPlane::Polyline(p) => p.y_at(x),
        }
    }

    /// Area under the slip plane between `a` and `b`, both inside its
    /// x-range: the integral of its elevation.
    pub(crate) fn integral(&self, a: f64, b: f64) -> f64 {
        match self {
            SlipPlane::Circle(c) => {
                // primitive of sqrt(r^2 - t^2)
                let f = |x: f64| {
                    let t = (x - c.xc).clamp(-c.r, c.r);
                    0.5 * (t * (c.r * c.r - t * t).max(0.0).sqrt() + c.r * c.r * (t / c.r).asin())
                };
                c.yc * (b - a) - (f(b) - f(a))
            }
            SlipPlane::Polyline(line) => integral(line.points(), a, b),
        }
    }

    /// x of the points where the slip plane meets the closed segment `pq`.
    /// A segment that lies along the slip plane gives nothing; its end
    /// points are vertices and are slice boundaries already.
    pub(crate) fn crossings(&self, p: Point, q: Point, out: &mut Vec<f64>) {
        match self {
            SlipPlane::Circle(c) => {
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
                        // lower half of the circle only
                        if p.y + t * dy <= c.yc + TOL {
                            out.push(p.x + t * dx);
                        }
                    }
                }
            }
            SlipPlane::Polyline(line) => {
                for w in line.points().windows(2) {
                    let (a, b) = (w[0], w[1]);
                    let (rx, ry) = (b.x - a.x, b.y - a.y);
                    let (sx, sy) = (q.x - p.x, q.y - p.y);
                    let den = rx * sy - ry * sx;
                    if den.abs() <= 1e-14 * rx.hypot(ry) * sx.hypot(sy) {
                        continue;
                    }
                    let t = ((p.x - a.x) * sy - (p.y - a.y) * sx) / den;
                    let s = ((p.x - a.x) * ry - (p.y - a.y) * rx) / den;
                    let (et, es) = (TOL / rx.hypot(ry), TOL / sx.hypot(sy));
                    if t >= -et && t <= 1.0 + et && s >= -es && s <= 1.0 + es {
                        out.push(a.x + t.clamp(0.0, 1.0) * rx);
                    }
                }
            }
        }
    }
}
