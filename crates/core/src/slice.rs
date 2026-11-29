//! Slices of the body between a slip plane and the surface.
//!
//! Slice boundaries fall on every vertex of the geometry, of the phreatic
//! line and of the slip plane, on every crossing of the slip plane with a
//! polygon edge or the phreatic line, and on the x given by the caller
//! (load edges); wider slices are divided into equal parts. Inside a slice
//! the base is the straight line between its two end points on the slip
//! plane (the chord of a circle), and all quantities belong to that base.

use crate::error::{positive, require, Error, Reject};
use crate::geometry::{area_moment, clip, sort_dedup, Geometry, Point, Polyline, TOL, TOL_GAP};
use crate::slip::SlipPlane;

#[derive(Clone, Debug, PartialEq)]
pub struct Slice {
    pub x_left: f64,
    pub x_right: f64,
    /// elevation of the slip plane at the left and the right side
    pub base_left: f64,
    pub base_right: f64,
    /// middle of the base: strength and stresses are evaluated here
    pub x_mid: f64,
    pub base_mid: f64,
    /// elevation of the surface above the middle of the base
    pub top_mid: f64,
    pub width: f64,
    /// length of the base
    pub base_length: f64,
    /// Angle of the base with the horizontal [rad], positive when the base
    /// rises towards +x. It does not depend on the direction of sliding.
    pub alpha: f64,
    /// weight of the soil in the slice per metre of cross-section [kN/m]
    pub weight: f64,
    /// x of the line of action of the weight
    pub x_weight: f64,
    /// Total vertical stress at the middle of the base [kPa]: the weight
    /// of the soil column above that point.
    pub sigma_v: f64,
    /// polygon and soil at the middle of the base
    pub polygon: usize,
    pub soil: usize,
}

/// Where the slip plane enters and leaves the soil: the x of the two ends
/// of the sliding body. Rejected when the slip plane cuts off no body or
/// more than one, leaves the model through a side or the base, or does not
/// start and end on the surface.
pub fn sliding_range(geometry: &Geometry, plane: &SlipPlane) -> Result<(f64, f64), Error> {
    let (plane_lo, plane_hi) = plane.x_range();
    let lo = plane_lo.max(geometry.x_min());
    let hi = plane_hi.min(geometry.x_max());
    if hi - lo < TOL_GAP {
        return Err(Error::Rejected(Reject::NoSoil));
    }
    let mut roots = Vec::new();
    for w in geometry.surface().windows(2) {
        plane.crossings(w[0], w[1], &mut roots);
    }
    roots.retain(|&x| x >= lo - TOL && x <= hi + TOL);
    sort_dedup(&mut roots, TOL);
    let is_root = |x: f64| roots.iter().any(|&r| (r - x).abs() < TOL_GAP);
    let mut xs = roots.clone();
    xs.extend([lo, hi]);
    sort_dedup(&mut xs, TOL_GAP);

    // the stretches of x where the slip plane lies below the surface
    let depth = |x: f64| match (geometry.surface_y(x), plane.y_at(x)) {
        (Some(top), Some(base)) => top - base,
        _ => 0.0,
    };
    let mut bodies: Vec<(f64, f64)> = Vec::new();
    for w in xs.windows(2) {
        if depth(0.5 * (w[0] + w[1])) > TOL_GAP {
            match bodies.last_mut() {
                // two stretches that only touch the surface between them are one body
                Some(last) if last.1 == w[0] && depth(w[0]) > TOL_GAP => last.1 = w[1],
                _ => bodies.push((w[0], w[1])),
            }
        }
    }
    let (a, b) = match bodies[..] {
        [] => return Err(Error::Rejected(Reject::NoSoil)),
        [one] => one,
        _ => return Err(Error::Rejected(Reject::CutsSurface)),
    };
    if let SlipPlane::Polyline(_) = plane {
        // the whole polyline must be the base of the body
        if !is_root(plane_lo) || !is_root(plane_hi) {
            return Err(Error::Rejected(Reject::EndsNotOnSurface));
        }
        if a - plane_lo > TOL_GAP || plane_hi - b > TOL_GAP {
            return Err(Error::Rejected(Reject::CutsSurface));
        }
    }
    // an end that is not on the surface is on a side of the model, or it
    // is the end of a circle that lies too deep to come out
    for (end, side) in [(a, geometry.x_min()), (b, geometry.x_max())] {
        if !is_root(end) {
            let on_side = (end - side).abs() < TOL_GAP;
            return Err(Error::Rejected(if on_side { Reject::LeavesModel } else { Reject::EndsNotOnSurface }));
        }
    }

    // the slip plane must stay above the base of the model
    let mut xs = vec![a, b];
    for w in geometry.base().windows(2) {
        plane.crossings(w[0], w[1], &mut xs);
    }
    if let SlipPlane::Polyline(line) = plane {
        xs.extend(line.points().iter().map(|p| p.x));
    }
    xs.retain(|&x| x >= a && x <= b);
    sort_dedup(&mut xs, TOL_GAP);
    let below = |x: f64| match (plane.y_at(x), geometry.base_y(x)) {
        (Some(y), Some(base)) => y < base - TOL_GAP,
        _ => true,
    };
    if xs.windows(2).any(|w| below(0.5 * (w[0] + w[1]))) || xs.iter().any(|&x| below(x)) {
        return Err(Error::Rejected(Reject::LeavesModel));
    }
    Ok((a, b))
}

/// The slices of the body above `plane`, from left to right.
///
/// `phreatic`: soil below it has its saturated unit weight; `None` means
/// no water, all soil unsaturated. It must reach over the whole body.
/// `max_width`: largest slice width [m]. `extra_x`: more slice boundaries,
/// such as load edges; those outside the body are ignored.
pub fn slices(
    geometry: &Geometry,
    plane: &SlipPlane,
    phreatic: Option<&Polyline>,
    max_width: f64,
    extra_x: &[f64],
) -> Result<Vec<Slice>, Error> {
    require(positive(max_width), || format!("the maximum slice width must be positive, got {max_width}"))?;
    let (a, b) = sliding_range(geometry, plane)?;
    if let Some(line) = phreatic {
        require(line.x_min() <= a && line.x_max() >= b, || {
            format!(
                "the phreatic line ({} to {}) does not reach over the slip plane ({a} to {b})",
                line.x_min(),
                line.x_max()
            )
        })?;
    }

    let mut xs: Vec<f64> = geometry.vertex_xs().to_vec();
    xs.extend_from_slice(extra_x);
    for (ip, poly) in geometry.polygons().iter().enumerate() {
        let (lo, hi) = geometry.x_range_of(ip);
        if hi < a || lo > b {
            continue;
        }
        let n = poly.points.len();
        for i in 0..n {
            plane.crossings(poly.points[i], poly.points[(i + 1) % n], &mut xs);
        }
    }
    if let Some(line) = phreatic {
        xs.extend(line.points().iter().map(|p| p.x));
        for w in line.points().windows(2) {
            plane.crossings(w[0], w[1], &mut xs);
        }
    }
    if let SlipPlane::Polyline(line) = plane {
        xs.extend(line.points().iter().map(|p| p.x));
    }
    // boundaries closer than TOL_GAP to each other or to an end are merged
    xs.retain(|&x| x.is_finite() && x > a + TOL_GAP && x < b - TOL_GAP);
    xs.push(a);
    sort_dedup(&mut xs, TOL_GAP);
    xs.push(b);

    let mut bounds = vec![a];
    for w in xs.windows(2) {
        let n = ((w[1] - w[0]) / max_width - 1e-9).ceil().max(1.0) as usize;
        for k in 1..n {
            bounds.push(w[0] + (w[1] - w[0]) * k as f64 / n as f64);
        }
        bounds.push(w[1]);
    }

    let leaves = || Error::Rejected(Reject::LeavesModel);
    let mut out = Vec::with_capacity(bounds.len() - 1);
    let (mut body, mut tmp, mut wet) = (Vec::new(), Vec::new(), Vec::new());
    for w in bounds.windows(2) {
        let (xl, xr) = (w[0], w[1]);
        let yl = plane.y_at(xl).ok_or_else(leaves)?;
        let yr = plane.y_at(xr).ok_or_else(leaves)?;
        let width = xr - xl;
        let x_mid = 0.5 * (xl + xr);
        let base_mid = 0.5 * (yl + yr);
        let water = match phreatic {
            Some(line) => Some((line.y_at(xl).ok_or_else(leaves)?, line.y_at(xr).ok_or_else(leaves)?)),
            None => None,
        };

        let (mut weight, mut moment) = (0.0, 0.0);
        for (ip, poly) in geometry.polygons().iter().enumerate() {
            let (lo, hi) = geometry.x_range_of(ip);
            if hi <= xl || lo >= xr {
                continue;
            }
            // the part of the polygon inside the slice and above its base
            clip(&poly.points, 1.0, 0.0, -xl, &mut body);
            clip(&body, -1.0, 0.0, xr, &mut tmp);
            clip(&tmp, -(yr - yl), width, (yr - yl) * xl - width * yl, &mut body);
            let (area, m) = area_moment(&body);
            if area <= 0.0 {
                continue;
            }
            // and of that, the part below the phreatic line
            let (area_wet, m_wet) = match water {
                Some((wl, wr)) => {
                    clip(&body, wr - wl, -width, width * wl - (wr - wl) * xl, &mut wet);
                    area_moment(&wet)
                }
                None => (0.0, 0.0),
            };
            let soil = &geometry.soils()[poly.soil];
            weight += soil.gamma_unsat * (area - area_wet) + soil.gamma_sat * area_wet;
            moment += soil.gamma_unsat * (m - m_wet) + soil.gamma_sat * m_wet;
        }

        let polygon = geometry.polygon_at(x_mid, base_mid).ok_or_else(leaves)?;
        out.push(Slice {
            x_left: xl,
            x_right: xr,
            base_left: yl,
            base_right: yr,
            x_mid,
            base_mid,
            top_mid: geometry.surface_y(x_mid).ok_or_else(leaves)?,
            width,
            base_length: width.hypot(yr - yl),
            alpha: (yr - yl).atan2(width),
            weight,
            x_weight: if weight > 0.0 { moment / weight } else { x_mid },
            sigma_v: geometry.total_vertical_stress(x_mid, base_mid, phreatic)?,
            polygon,
            soil: geometry.polygons()[polygon].soil,
        });
    }
    Ok(out)
}

impl Slice {
    /// The base as two points, left and right.
    pub fn base(&self) -> (Point, Point) {
        (Point::new(self.x_left, self.base_left), Point::new(self.x_right, self.base_right))
    }
}
