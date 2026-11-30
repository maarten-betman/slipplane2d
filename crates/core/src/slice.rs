//! Slices of the body between a slip plane and the surface.
//!
//! Slice boundaries fall on every vertex of the geometry, of the phreatic
//! line, of the reference lines and of the slip plane, on every crossing of
//! the slip plane with a polygon edge, the phreatic line or a reference
//! line, where the phreatic line crosses the surface, and on the x given by
//! the caller (load edges); wider slices are divided into equal parts. Inside a slice
//! the base is the straight line between its two end points on the slip
//! plane (the chord of a circle), and all quantities belong to that base.

use crate::error::{positive, require, Error, Reject};
use crate::geometry::{area_moment, clip, integral, proper_crossing, sort_dedup, Geometry, Point, GAMMA_W, TOL, TOL_GAP};
use crate::water::Water;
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
    /// of the soil column above that point plus the free water on it.
    pub sigma_v: f64,
    /// pore pressure at the middle of the base [kPa]
    pub u: f64,
    /// Free water on the slice: the pressure normal to the surface, as a
    /// vertical force, positive downwards [kN/m], and a horizontal force,
    /// positive towards +x [kN/m]. The horizontal force includes the water
    /// against a vertical step of the surface at a side of the slice; the
    /// step belongs to the slice on its high side.
    pub water_v: f64,
    pub water_h: f64,
    /// Moments of those forces about the origin, to place them: the sum of
    /// vertical force times x, and of horizontal force times y [kN].
    pub water_vx: f64,
    pub water_hy: f64,
    /// Loads on the slice (`Loads`), as the water forces above: the
    /// vertical force, positive downwards, the horizontal force towards
    /// +x, and their moments about the origin. Zero until a stage puts
    /// its loads on the slices; `sigma_v` and `u` then hold the stress
    /// and the excess pore pressure of the loads as well.
    pub load_v: f64,
    pub load_h: f64,
    pub load_vx: f64,
    pub load_hy: f64,
    /// polygon and soil at the middle of the base
    pub polygon: usize,
    pub soil: usize,
}

/// Every body the slip plane cuts off, as the x of its two ends, from left
/// to right. A circle can cut off more than one: it comes out at the
/// surface and goes in again at a ditch or a berm, or it passes through
/// the toe of a steep slope and goes on below the ground in front of it.
///
/// A body is left out when it reaches a side of the model, when its slip
/// plane goes below the base of the model, or when it does not end on the
/// surface. With no body left the result is the reason of the first one.
/// A polyline is given as one body: it is rejected when it comes above the
/// surface on its way or does not start and end on it.
pub fn sliding_bodies(geometry: &Geometry, plane: &SlipPlane) -> Result<Vec<(f64, f64)>, Error> {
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
                // two stretches with soil above the slip plane between them are one body
                Some(last) if last.1 == w[0] && depth(w[0]) > TOL_GAP => last.1 = w[1],
                _ => bodies.push((w[0], w[1])),
            }
        }
    }
    if bodies.is_empty() {
        return Err(Error::Rejected(Reject::NoSoil));
    }
    if let SlipPlane::Polyline(_) = plane {
        // the whole polyline must be the base of one body
        if !is_root(plane_lo) || !is_root(plane_hi) {
            return Err(Error::Rejected(Reject::EndsNotOnSurface));
        }
        if bodies.len() > 1 || bodies[0].0 - plane_lo > TOL_GAP || plane_hi - bodies[0].1 > TOL_GAP {
            return Err(Error::Rejected(Reject::CutsSurface));
        }
    }

    let check = |&(a, b): &(f64, f64)| -> Result<(), Reject> {
        // an end that is not on the surface is on a side of the model, or
        // it is the end of a circle that lies too deep to come out
        for (end, side) in [(a, geometry.x_min()), (b, geometry.x_max())] {
            if !is_root(end) {
                let on_side = (end - side).abs() < TOL_GAP;
                return Err(if on_side { Reject::LeavesModel } else { Reject::EndsNotOnSurface });
            }
        }
        // the slip plane must stay above the base of the model
        let mut xs = vec![a, b];
        for w in geometry.base().windows(2) {
            plane.crossings(w[0], w[1], &mut xs);
        }
        match plane {
            SlipPlane::Polyline(line) => xs.extend(line.points().iter().map(|p| p.x)),
            SlipPlane::Dual(d) => xs.extend([d.xl, d.xr]),
            SlipPlane::Circle(_) => {}
        }
        xs.retain(|&x| x >= a && x <= b);
        sort_dedup(&mut xs, TOL_GAP);
        let below = |x: f64| match (plane.y_at(x), geometry.base_y(x)) {
            (Some(y), Some(base)) => y < base - TOL_GAP,
            _ => true,
        };
        if xs.windows(2).any(|w| below(0.5 * (w[0] + w[1]))) || xs.iter().any(|&x| below(x)) {
            return Err(Reject::LeavesModel);
        }
        Ok(())
    };
    let mut first = None;
    let mut good = Vec::new();
    for body in &bodies {
        match check(body) {
            Ok(()) => good.push(*body),
            Err(why) => first = first.or(Some(why)),
        }
    }
    match (good.is_empty(), first) {
        (true, Some(why)) => Err(Error::Rejected(why)),
        _ => Ok(good),
    }
}

/// The ends of the body the slip plane cuts off; of several bodies (see
/// `sliding_bodies`) the one with the largest area.
pub fn sliding_range(geometry: &Geometry, plane: &SlipPlane) -> Result<(f64, f64), Error> {
    let bodies = sliding_bodies(geometry, plane)?;
    let area = |body: &(f64, f64)| integral(geometry.surface(), body.0, body.1) - plane.integral(body.0, body.1);
    let mut best = bodies[0];
    for body in &bodies[1..] {
        if area(body) > area(&best) {
            best = *body;
        }
    }
    Ok(best)
}

/// The slices of the body above `plane`, from left to right. Of several
/// bodies (see `sliding_bodies`) the one with the largest area; use
/// `slices_of_body` to choose.
///
/// `water`: soil below the phreatic line has its saturated unit weight;
/// `None` means no water, all soil unsaturated and no pore pressure. The
/// phreatic line must reach over the whole body.
/// `max_width`: largest slice width [m]. `extra_x`: more slice boundaries,
/// such as load edges; those outside the body are ignored.
pub fn slices(
    geometry: &Geometry,
    plane: &SlipPlane,
    water: Option<&Water>,
    max_width: f64,
    extra_x: &[f64],
) -> Result<Vec<Slice>, Error> {
    require(positive(max_width), || format!("the maximum slice width must be positive, got {max_width}"))?;
    let body = sliding_range(geometry, plane)?;
    slices_of_body(geometry, plane, body, water, max_width, extra_x)
}

/// The slices of one body of `sliding_bodies`.
pub fn slices_of_body(
    geometry: &Geometry,
    plane: &SlipPlane,
    (a, b): (f64, f64),
    water: Option<&Water>,
    max_width: f64,
    extra_x: &[f64],
) -> Result<Vec<Slice>, Error> {
    require(positive(max_width), || format!("the maximum slice width must be positive, got {max_width}"))?;
    let phreatic = water.map(Water::phreatic);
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
            // where the free water starts and ends
            for s in geometry.surface().windows(2) {
                if let Some(p) = proper_crossing(w[0], w[1], s[0], s[1]) {
                    xs.push(p.x);
                }
            }
        }
    }
    for r in water.map_or(&[][..], Water::reference_lines) {
        for line in [&r.line, &r.head_above, &r.head_below] {
            xs.extend(line.points().iter().map(|p| p.x));
        }
        for w in r.line.points().windows(2) {
            plane.crossings(w[0], w[1], &mut xs);
        }
    }
    match plane {
        SlipPlane::Polyline(line) => xs.extend(line.points().iter().map(|p| p.x)),
        SlipPlane::Dual(d) => xs.extend([d.xl, d.xr]),
        SlipPlane::Circle(_) => {}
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
        let levels = match phreatic {
            Some(line) => Some((line.y_at(xl).ok_or_else(leaves)?, line.y_at(xr).ok_or_else(leaves)?)),
            None => None,
        };

        let (mut weight, mut moment) = (0.0, 0.0);
        for (ip, poly) in geometry.polygons().iter().enumerate() {
            let (lo, hi) = geometry.x_range_of(ip);
            // beside the slice, or wholly below its base: no part of it
            // is in the slice
            if hi <= xl || lo >= xr || geometry.y_top_of(ip) <= yl.min(yr) {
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
            let (area_wet, m_wet) = match levels {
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
        let soil = geometry.polygons()[polygon].soil;
        let top_mid = geometry.surface_y(x_mid).ok_or_else(leaves)?;
        let mut sigma_v = geometry.total_vertical_stress(x_mid, base_mid, phreatic)?;
        let (mut u, mut water_v, mut water_h, mut water_vx, mut water_hy) = (0.0, 0.0, 0.0, 0.0, 0.0);
        if let (Some(water), Some((wl, wr))) = (water, levels) {
            u = water.pressure_in(Some(soil), x_mid, base_mid)?;
            sigma_v += GAMMA_W * (0.5 * (wl + wr) - top_mid).max(0.0);
            // Free water on the top. The surface and the phreatic line are
            // straight inside a slice and do not cross, so the depth is
            // linear. The top at the sides is taken from inside the slice,
            // which avoids the two values at a vertical step.
            let rise = geometry.surface_y(xl + 0.75 * width).ok_or_else(leaves)?
                - geometry.surface_y(xl + 0.25 * width).ok_or_else(leaves)?;
            let (tl, tr) = (top_mid - rise, top_mid + rise);
            let (dl, dr) = ((wl - tl).max(0.0), (wr - tr).max(0.0));
            if dl + dr > 0.0 {
                // point of action: the centroid of the pressure trapezium
                let t = (dl + 2.0 * dr) / (3.0 * (dl + dr));
                let p = GAMMA_W * 0.5 * (dl + dr);
                water_v = p * width;
                water_vx = water_v * (xl + t * width);
                water_h = p * (tr - tl);
                water_hy = water_h * (tl + t * (tr - tl));
            }
            // Water against a vertical step at a side: on the part of the
            // face above the slip plane, if this slice is the high side.
            for (x, level, base, this_is_left) in [(xl, wl, yl, false), (xr, wr, yr, true)] {
                let Some((left, right)) = geometry.surface_step(x) else { continue };
                let high_is_left = left > right;
                if high_is_left != this_is_left {
                    continue;
                }
                let lo = left.min(right).max(base);
                let hi = left.max(right).min(level);
                if hi > lo {
                    let force = GAMMA_W * 0.5 * ((level - lo).powi(2) - (level - hi).powi(2));
                    let moment = GAMMA_W * (level * 0.5 * (hi * hi - lo * lo) - (hi.powi(3) - lo.powi(3)) / 3.0);
                    let sign = if high_is_left { -1.0 } else { 1.0 };
                    water_h += sign * force;
                    water_hy += sign * moment;
                }
            }
        }
        out.push(Slice {
            x_left: xl,
            x_right: xr,
            base_left: yl,
            base_right: yr,
            x_mid,
            base_mid,
            top_mid,
            width,
            base_length: width.hypot(yr - yl),
            alpha: (yr - yl).atan2(width),
            weight,
            x_weight: if weight > 0.0 { moment / weight } else { x_mid },
            sigma_v,
            u,
            water_v,
            water_h,
            water_vx,
            water_hy,
            load_v: 0.0,
            load_h: 0.0,
            load_vx: 0.0,
            load_hy: 0.0,
            polygon,
            soil,
        });
    }
    Ok(out)
}

impl Slice {
    /// Free water and loads together: the vertical force on the top,
    /// the horizontal force, and their moments about the origin.
    pub fn top_v(&self) -> f64 {
        self.water_v + self.load_v
    }

    pub fn top_h(&self) -> f64 {
        self.water_h + self.load_h
    }

    pub fn top_vx(&self) -> f64 {
        self.water_vx + self.load_vx
    }

    pub fn top_hy(&self) -> f64 {
        self.water_hy + self.load_hy
    }

    /// The base as two points, left and right.
    pub fn base(&self) -> (Point, Point) {
        (Point::new(self.x_left, self.base_left), Point::new(self.x_right, self.base_right))
    }
}
