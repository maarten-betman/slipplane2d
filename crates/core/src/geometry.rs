//! Cross-section geometry: soils, closed polygons with one soil each, and
//! what follows from them (surface, base, the soil column at an x, the
//! total vertical stress at a point).
//!
//! A `Geometry` is valid by construction: `Geometry::new` rejects polygons
//! that overlap, leave a gap or cross themselves, and a surface that folds
//! back. Layers given by base polylines, as in an isotache1d case file, are
//! converted by `Geometry::from_layers`.

use crate::error::{positive, require, Error};
use crate::strength::Strength;

/// Unit weight of water [kN/m3].
pub const GAMMA_W: f64 = 9.81;
/// Two points closer than this are the same point [m].
pub const TOL: f64 = 1e-9;
/// A gap or an overlap between polygons thinner than this is accepted, and
/// a layer thinner than this is pinched out [m].
pub const TOL_GAP: f64 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Point { x, y }
    }
}

impl From<(f64, f64)> for Point {
    fn from((x, y): (f64, f64)) -> Self {
        Point { x, y }
    }
}

fn pts(points: &[(f64, f64)]) -> Vec<Point> {
    points.iter().map(|&p| p.into()).collect()
}

/// A line that gives one elevation per x: points with strictly increasing
/// x. Used for the phreatic line, the base of a layer and a slip plane.
#[derive(Clone, Debug, PartialEq)]
pub struct Polyline {
    points: Vec<Point>,
}

impl Polyline {
    /// `name` is used in the error message.
    pub fn new(name: &str, points: &[(f64, f64)]) -> Result<Self, Error> {
        require(points.len() >= 2, || format!("{name}: a polyline needs at least 2 points, got {}", points.len()))?;
        for (i, p) in points.iter().enumerate() {
            require(p.0.is_finite() && p.1.is_finite(), || format!("{name}: point {i} is not finite"))?;
        }
        for (i, w) in points.windows(2).enumerate() {
            require(w[1].0 > w[0].0, || {
                format!("{name}: x must increase from point to point, but point {} has x = {} after x = {}", i + 1, w[1].0, w[0].0)
            })?;
        }
        Ok(Polyline { points: pts(points) })
    }

    pub fn points(&self) -> &[Point] {
        &self.points
    }

    pub fn x_min(&self) -> f64 {
        self.points[0].x
    }

    pub fn x_max(&self) -> f64 {
        self.points[self.points.len() - 1].x
    }

    /// Elevation at `x`, linear between the points. `None` outside the
    /// polyline: there is no extrapolation.
    pub fn y_at(&self, x: f64) -> Option<f64> {
        if x >= self.x_min() && x <= self.x_max() {
            Some(self.y_clamped(x))
        } else {
            None
        }
    }

    /// Elevation at `x`, constant beyond the ends. Only for the layer bases
    /// of `Geometry::from_layers`, which follow the rule of isotache1d.
    fn y_clamped(&self, x: f64) -> f64 {
        interp(&self.points, x)
    }
}

/// Linear interpolation on points with non-decreasing x, constant beyond
/// the ends. At a vertical step the value just right of it is returned.
fn interp(p: &[Point], x: f64) -> f64 {
    if x < p[0].x {
        return p[0].y;
    }
    // first point with x beyond the asked x; the segment before it holds x
    let i = p.partition_point(|q| q.x <= x);
    if i >= p.len() {
        return p[p.len() - 1].y;
    }
    let (a, b) = (p[i - 1], p[i]);
    a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x)
}

/// Area under points with non-decreasing x between `a` and `b`, both
/// inside their x-range.
pub(crate) fn integral(p: &[Point], a: f64, b: f64) -> f64 {
    let mut sum = 0.0;
    for w in p.windows(2) {
        let (lo, hi) = (w[0].x.max(a), w[1].x.min(b));
        if hi > lo {
            sum += 0.5 * (edge_y(w[0], w[1], lo) + edge_y(w[0], w[1], hi)) * (hi - lo);
        }
    }
    sum
}

/// A soil: unit weights and shear strength.
#[derive(Clone, Debug, PartialEq)]
pub struct Soil {
    pub name: String,
    /// unit weight above the phreatic line [kN/m3]
    pub gamma_unsat: f64,
    /// unit weight below the phreatic line [kN/m3]
    pub gamma_sat: f64,
    /// shear strength model
    pub strength: Strength,
    /// Another model at and above the phreatic line, and everywhere when
    /// there is no water. `None`: `strength` everywhere.
    pub strength_above: Option<Strength>,
}

impl Soil {
    pub fn new(name: &str, gamma_unsat: f64, gamma_sat: f64, strength: Strength) -> Self {
        Soil { name: name.into(), gamma_unsat, gamma_sat, strength, strength_above: None }
    }
}

/// Lines given from the top down must not cross where both exist; they
/// may touch. `what` names them in the message.
pub(crate) fn check_stacked(lines: &[&Polyline], what: &str) -> Result<(), Error> {
    for (i, pair) in lines.windows(2).enumerate() {
        let (upper, lower) = (pair[0], pair[1]);
        for x in upper.points().iter().chain(lower.points()).map(|p| p.x) {
            if let (Some(yu), Some(yl)) = (upper.y_at(x), lower.y_at(x)) {
                require(yu >= yl - TOL, || {
                    format!(
                        "{what} {} lies above {what} {i} at x = {x}; give the lines from the top down, they must not cross",
                        i + 1
                    )
                })?;
            }
        }
    }
    Ok(())
}

/// A closed polygon with one soil. The first point is not repeated at the
/// end. `Geometry` stores its polygons counter-clockwise.
#[derive(Clone, Debug, PartialEq)]
pub struct Polygon {
    /// index into the soils of the geometry
    pub soil: usize,
    pub points: Vec<Point>,
}

impl Polygon {
    pub fn new(soil: usize, points: &[(f64, f64)]) -> Self {
        Polygon { soil, points: pts(points) }
    }
}

/// A layer given by the polyline of its base, as in an isotache1d case
/// file.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    /// index into the soils
    pub soil: usize,
    pub base: Polyline,
}

/// One soil met by a vertical.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColumnPart {
    pub y_top: f64,
    pub y_bot: f64,
    /// index into `Geometry::polygons`
    pub polygon: usize,
}

#[derive(Clone, Debug)]
pub struct Geometry {
    soils: Vec<Soil>,
    polygons: Vec<Polygon>,
    /// x-range per polygon, to skip polygons quickly
    x_ranges: Vec<(f64, f64)>,
    /// highest point per polygon, for the same
    y_tops: Vec<f64>,
    /// top of the soil, x not decreasing (a vertical step repeats an x)
    surface: Vec<Point>,
    /// underside of the soil, as `surface`
    base: Vec<Point>,
    /// x of every vertex, sorted, without repeats
    vertex_xs: Vec<f64>,
}

fn cross(o: Point, a: Point, b: Point) -> f64 {
    (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
}

fn dist(a: Point, b: Point) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// Distance from `p` to the segment `ab`.
fn dist_to_segment(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    if l2 == 0.0 {
        return dist(p, a);
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / l2).clamp(0.0, 1.0);
    dist(p, Point::new(a.x + t * dx, a.y + t * dy))
}

/// Do the closed segments `ab` and `cd` cross or touch?
fn segments_touch(a: Point, b: Point, c: Point, d: Point) -> bool {
    let (d1, d2) = (cross(a, b, c), cross(a, b, d));
    let (d3, d4) = (cross(c, d, a), cross(c, d, b));
    if d1 * d2 < 0.0 && d3 * d4 < 0.0 {
        return true;
    }
    dist_to_segment(c, a, b) < TOL
        || dist_to_segment(d, a, b) < TOL
        || dist_to_segment(a, c, d) < TOL
        || dist_to_segment(b, c, d) < TOL
}

/// Point where the open segments `ab` and `cd` cross, if they do and are
/// not parallel.
pub(crate) fn proper_crossing(a: Point, b: Point, c: Point, d: Point) -> Option<Point> {
    let (rx, ry) = (b.x - a.x, b.y - a.y);
    let (sx, sy) = (d.x - c.x, d.y - c.y);
    let den = rx * sy - ry * sx;
    if den.abs() <= 1e-14 * rx.hypot(ry) * sx.hypot(sy) {
        return None;
    }
    let t = ((c.x - a.x) * sy - (c.y - a.y) * sx) / den;
    let s = ((c.x - a.x) * ry - (c.y - a.y) * rx) / den;
    let inside = |v: f64| v > 1e-12 && v < 1.0 - 1e-12;
    (inside(t) && inside(s)).then(|| Point::new(a.x + t * rx, a.y + t * ry))
}

/// Twice the signed area: positive for a counter-clockwise polygon.
fn signed_area2(p: &[Point]) -> f64 {
    let n = p.len();
    (0..n).map(|i| p[i].x * p[(i + 1) % n].y - p[(i + 1) % n].x * p[i].y).sum()
}

/// Area and its first moment about x = 0 for a polygon, both taken
/// positive for either orientation. The moment about a shifted origin
/// keeps the sums small.
pub(crate) fn area_moment(p: &[Point]) -> (f64, f64) {
    let n = p.len();
    if n < 3 {
        return (0.0, 0.0);
    }
    let x0 = p[0].x;
    let (mut a2, mut m6) = (0.0, 0.0);
    for i in 0..n {
        let (q, r) = (p[i], p[(i + 1) % n]);
        let (qx, rx) = (q.x - x0, r.x - x0);
        let c = qx * r.y - rx * q.y;
        a2 += c;
        m6 += (qx + rx) * c;
    }
    let area = 0.5 * a2;
    let moment = m6 / 6.0 + area * x0;
    if area < 0.0 {
        (-area, -moment)
    } else {
        (area, moment)
    }
}

/// The part of a polygon where `a*x + b*y + c >= 0` (Sutherland-Hodgman).
/// For a polygon that is not convex the result may have edges that run
/// back over each other; its area and moment are still right.
pub(crate) fn clip(p: &[Point], a: f64, b: f64, c: f64, out: &mut Vec<Point>) {
    out.clear();
    let n = p.len();
    for i in 0..n {
        let (q, r) = (p[i], p[(i + 1) % n]);
        let (fq, fr) = (a * q.x + b * q.y + c, a * r.x + b * r.y + c);
        if fq >= 0.0 {
            out.push(q);
        }
        if (fq > 0.0 && fr < 0.0) || (fq < 0.0 && fr > 0.0) {
            let t = fq / (fq - fr);
            out.push(Point::new(q.x + t * (r.x - q.x), q.y + t * (r.y - q.y)));
        }
    }
}

/// Elevation of the non-vertical edge `pq` at `x`.
fn edge_y(p: Point, q: Point, x: f64) -> f64 {
    p.y + (q.y - p.y) * (x - p.x) / (q.x - p.x)
}

fn push_point(line: &mut Vec<Point>, p: Point) {
    if let Some(&last) = line.last() {
        if dist(last, p) < TOL {
            return;
        }
        // drop the middle one of three points on a line
        if line.len() >= 2 {
            let before = line[line.len() - 2];
            let scale = dist(before, last) * dist(last, p);
            let forward = (last.x - before.x) * (p.x - last.x) + (last.y - before.y) * (p.y - last.y) > 0.0;
            if forward && cross(before, last, p).abs() <= 1e-12 * scale {
                line.pop();
            }
        }
    }
    line.push(p);
}

impl Geometry {
    /// Build and check a geometry. Rules, each with its own message:
    ///
    /// - at least one soil; names not empty and not repeated; unit weights
    ///   positive; strength parameters inside their range
    /// - at least one polygon; each has an existing soil, at least three
    ///   points, finite coordinates, no repeated points, an area, and does
    ///   not cross or touch itself
    /// - polygons do not overlap
    /// - every vertical between the left and the right end of the model
    ///   meets soil as one unbroken stretch: no gap between polygons and no
    ///   surface that folds back
    pub fn new(soils: Vec<Soil>, mut polygons: Vec<Polygon>) -> Result<Self, Error> {
        require(!soils.is_empty(), || "geometry has no soils".into())?;
        for (i, s) in soils.iter().enumerate() {
            require(!s.name.trim().is_empty(), || format!("soil {i} has no name"))?;
            require(soils[..i].iter().all(|o| o.name != s.name), || format!("soil '{}' is given twice", s.name))?;
            require(positive(s.gamma_unsat), || {
                format!("soil '{}': gamma_unsat must be positive, got {}", s.name, s.gamma_unsat)
            })?;
            require(positive(s.gamma_sat), || {
                format!("soil '{}': gamma_sat must be positive, got {}", s.name, s.gamma_sat)
            })?;
            s.strength.validate(&s.name)?;
            if let Some(above) = &s.strength_above {
                above.validate(&s.name)?;
            }
        }
        require(!polygons.is_empty(), || "geometry has no polygons".into())?;
        for (ip, poly) in polygons.iter_mut().enumerate() {
            require(poly.soil < soils.len(), || {
                format!("polygon {ip}: soil index {} does not exist ({} soils)", poly.soil, soils.len())
            })?;
            for (i, p) in poly.points.iter().enumerate() {
                require(p.x.is_finite() && p.y.is_finite(), || format!("polygon {ip}: point {i} is not finite"))?;
            }
            // a repeated first point at the end closes the polygon; drop it
            if poly.points.len() >= 2 && dist(poly.points[0], poly.points[poly.points.len() - 1]) < TOL {
                poly.points.pop();
            }
            let n = poly.points.len();
            require(n >= 3, || format!("polygon {ip}: a polygon needs at least 3 points, got {n}"))?;
            for i in 0..n {
                require(dist(poly.points[i], poly.points[(i + 1) % n]) >= TOL, || {
                    format!("polygon {ip}: points {i} and {} are the same point", (i + 1) % n)
                })?;
            }
            check_simple(ip, &poly.points)?;
            let a2 = signed_area2(&poly.points);
            require(a2.abs() > 2.0 * TOL_GAP * TOL_GAP, || format!("polygon {ip} has no area"))?;
            if a2 < 0.0 {
                poly.points.reverse();
            }
        }

        // Strips: between two neighbouring x of this list no edges start,
        // end or cross, so the order of the edges along a vertical is the
        // same over the whole strip and one check in the middle is enough.
        let edges: Vec<(usize, Point, Point)> = polygons
            .iter()
            .enumerate()
            .flat_map(|(ip, poly)| {
                let n = poly.points.len();
                (0..n).map(move |i| (ip, poly.points[i], poly.points[(i + 1) % n]))
            })
            .collect();
        let mut vertex_xs: Vec<f64> = edges.iter().map(|e| e.1.x).collect();
        sort_dedup(&mut vertex_xs, TOL);
        let mut xs = vertex_xs.clone();
        for (i, a) in edges.iter().enumerate() {
            for b in &edges[i + 1..] {
                if a.0 == b.0 || a.1.x.max(a.2.x) < b.1.x.min(b.2.x) || b.1.x.max(b.2.x) < a.1.x.min(a.2.x) {
                    continue;
                }
                if let Some(p) = proper_crossing(a.1, a.2, b.1, b.2) {
                    xs.push(p.x);
                }
            }
        }
        sort_dedup(&mut xs, TOL);
        require(xs.len() >= 2, || "geometry has no width".into())?;

        let mut surface: Vec<Point> = Vec::new();
        let mut base: Vec<Point> = Vec::new();
        // (y in the middle, y left, y right) of the underside and the top
        // of one stretch of a polygon along the vertical
        type Stretch = ([f64; 3], [f64; 3], usize);
        let mut stretches: Vec<Stretch> = Vec::new();
        let mut ys: Vec<[f64; 3]> = Vec::new();
        for w in xs.windows(2) {
            let (xa, xb) = (w[0], w[1]);
            let xm = 0.5 * (xa + xb);
            stretches.clear();
            for (ip, poly) in polygons.iter().enumerate() {
                ys.clear();
                let n = poly.points.len();
                for i in 0..n {
                    let (p, q) = (poly.points[i], poly.points[(i + 1) % n]);
                    if p.x.min(q.x) < xm && xm < p.x.max(q.x) {
                        ys.push([edge_y(p, q, xm), edge_y(p, q, xa), edge_y(p, q, xb)]);
                    }
                }
                ys.sort_by(|a, b| a[0].total_cmp(&b[0]));
                for pair in ys.as_chunks::<2>().0 {
                    stretches.push((pair[0], pair[1], ip));
                }
            }
            require(!stretches.is_empty(), || format!("gap between polygons: no soil at x = {xm}"))?;
            stretches.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
            for pair in stretches.windows(2) {
                let (below, above) = (pair[0], pair[1]);
                let d = above.0[0] - below.1[0];
                require(d >= -TOL_GAP, || {
                    format!("polygons {} and {} overlap at x = {xm}, y = {}", below.2, above.2, above.0[0])
                })?;
                require(d <= TOL_GAP, || {
                    format!(
                        "gap between polygons {} and {}, or a surface that folds back, at x = {xm} between y = {} and y = {}",
                        below.2, above.2, below.1[0], above.0[0]
                    )
                })?;
            }
            let (lowest, highest) = (stretches[0], stretches[stretches.len() - 1]);
            push_point(&mut surface, Point::new(xa, highest.1[1]));
            push_point(&mut surface, Point::new(xb, highest.1[2]));
            push_point(&mut base, Point::new(xa, lowest.0[1]));
            push_point(&mut base, Point::new(xb, lowest.0[2]));
        }

        let x_ranges = polygons
            .iter()
            .map(|poly| poly.points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |r, p| (r.0.min(p.x), r.1.max(p.x))))
            .collect();
        let y_tops = polygons.iter().map(|poly| poly.points.iter().fold(f64::NEG_INFINITY, |t, p| t.max(p.y))).collect();
        Ok(Geometry { soils, polygons, x_ranges, y_tops, surface, base, vertex_xs })
    }

    /// Geometry from a surface and layers from top to bottom, each with the
    /// polyline of its base, as in an isotache1d case file. The model spans
    /// the x-range of the surface. As in isotache1d a base is constant
    /// beyond the ends of its polyline, a base above the base of the layer
    /// over it is lowered to it, and a layer thinner than `TOL_GAP` is
    /// pinched out.
    pub fn from_layers(soils: Vec<Soil>, surface: &Polyline, layers: &[Layer]) -> Result<Self, Error> {
        require(!layers.is_empty(), || "geometry has no layers".into())?;
        let (x0, x1) = (surface.x_min(), surface.x_max());
        let mut top: Vec<Point> = surface.points().to_vec();
        let mut polygons = Vec::new();
        for (il, layer) in layers.iter().enumerate() {
            require(layer.soil < soils.len(), || {
                format!("layer {il}: soil index {} does not exist ({} soils)", layer.soil, soils.len())
            })?;
            let mut xs: Vec<f64> = top.iter().map(|p| p.x).collect();
            xs.extend(layer.base.points().iter().map(|p| p.x).filter(|&x| x > x0 && x < x1));
            sort_dedup(&mut xs, TOL);
            // where the base crosses the top the layer starts or ends
            let thick = |x: f64| interp(&top, x) - layer.base.y_clamped(x);
            let mut crossings = Vec::new();
            for w in xs.windows(2) {
                let (ta, tb) = (thick(w[0]), thick(w[1]));
                if (ta > TOL_GAP && tb < -TOL_GAP) || (ta < -TOL_GAP && tb > TOL_GAP) {
                    crossings.push(w[0] + (w[1] - w[0]) * ta / (ta - tb));
                }
            }
            xs.extend(crossings);
            sort_dedup(&mut xs, TOL);
            let tops: Vec<Point> = xs.iter().map(|&x| Point::new(x, interp(&top, x))).collect();
            let bases: Vec<Point> = xs
                .iter()
                .zip(&tops)
                .map(|(&x, t)| {
                    let b = layer.base.y_clamped(x);
                    Point::new(x, if t.y - b > TOL_GAP { b } else { t.y })
                })
                .collect();
            // one polygon per run of intervals in which the layer has thickness
            let active = |i: usize| tops[i].y > bases[i].y || tops[i + 1].y > bases[i + 1].y;
            let mut i = 0;
            while i + 1 < xs.len() {
                if !active(i) {
                    i += 1;
                    continue;
                }
                let mut j = i;
                while j + 1 < xs.len() && active(j) {
                    j += 1;
                }
                let mut points: Vec<Point> = Vec::new();
                for p in bases[i..=j].iter().chain(tops[i..=j].iter().rev()) {
                    if points.last().is_none_or(|&last| dist(last, *p) >= TOL) {
                        points.push(*p);
                    }
                }
                if points.len() > 1 && dist(points[0], points[points.len() - 1]) < TOL {
                    points.pop();
                }
                polygons.push(Polygon { soil: layer.soil, points });
                i = j;
            }
            top = bases;
        }
        require(!polygons.is_empty(), || "all layers are pinched out: the geometry has no soil".into())?;
        Geometry::new(soils, polygons)
    }

    pub fn soils(&self) -> &[Soil] {
        &self.soils
    }

    /// The polygons, counter-clockwise.
    pub fn polygons(&self) -> &[Polygon] {
        &self.polygons
    }

    /// Top of the soil from left to right. x does not decrease; a vertical
    /// step repeats an x.
    pub fn surface(&self) -> &[Point] {
        &self.surface
    }

    /// Underside of the soil from left to right, as `surface`.
    pub fn base(&self) -> &[Point] {
        &self.base
    }

    /// x of every vertex, sorted, without repeats.
    pub fn vertex_xs(&self) -> &[f64] {
        &self.vertex_xs
    }

    pub fn x_min(&self) -> f64 {
        self.surface[0].x
    }

    pub fn x_max(&self) -> f64 {
        self.surface[self.surface.len() - 1].x
    }

    fn inside_x(&self, x: f64) -> bool {
        x >= self.x_min() && x <= self.x_max()
    }

    /// Elevation of the surface at `x`; at a vertical step the value just
    /// right of it. `None` outside the model.
    pub fn surface_y(&self, x: f64) -> Option<f64> {
        self.inside_x(x).then(|| interp(&self.surface, x))
    }

    /// The surface just left and just right of `x`, if it has a vertical
    /// step there.
    pub fn surface_step(&self, x: f64) -> Option<(f64, f64)> {
        self.surface
            .windows(2)
            .find(|w| (w[0].x - x).abs() < TOL_GAP && (w[1].x - w[0].x).abs() < TOL)
            .map(|w| (w[0].y, w[1].y))
    }

    /// Elevation of the underside of the model at `x`, as `surface_y`.
    pub fn base_y(&self, x: f64) -> Option<f64> {
        self.inside_x(x).then(|| interp(&self.base, x))
    }

    pub(crate) fn x_range_of(&self, polygon: usize) -> (f64, f64) {
        self.x_ranges[polygon]
    }

    /// Elevation of the highest point of a polygon.
    pub(crate) fn y_top_of(&self, polygon: usize) -> f64 {
        self.y_tops[polygon]
    }

    /// The soils met by the vertical at `x`, from the top down. Empty
    /// outside the model. On a vertical boundary the column just right of
    /// it is returned, and at the right end of the model the one just left
    /// of it.
    pub fn column(&self, x: f64) -> Vec<ColumnPart> {
        let mut out = Vec::new();
        if !self.inside_x(x) {
            return out;
        }
        let at_right_end = x >= self.x_max();
        let mut ys: Vec<f64> = Vec::new();
        for (ip, poly) in self.polygons.iter().enumerate() {
            let (lo, hi) = self.x_ranges[ip];
            if x < lo || x > hi {
                continue;
            }
            ys.clear();
            let n = poly.points.len();
            for i in 0..n {
                let (p, q) = (poly.points[i], poly.points[(i + 1) % n]);
                let (lo, hi) = (p.x.min(q.x), p.x.max(q.x));
                let spans = if at_right_end { lo < x && x <= hi } else { lo <= x && x < hi };
                if spans {
                    ys.push(edge_y(p, q, x));
                }
            }
            ys.sort_by(f64::total_cmp);
            for pair in ys.as_chunks::<2>().0 {
                if pair[1] - pair[0] > TOL {
                    out.push(ColumnPart { y_top: pair[1], y_bot: pair[0], polygon: ip });
                }
            }
        }
        out.sort_by(|a, b| b.y_top.total_cmp(&a.y_top));
        out
    }

    /// Index of the polygon at a point. A point on the boundary between two
    /// polygons belongs to the upper one; `None` outside the soil.
    pub fn polygon_at(&self, x: f64, y: f64) -> Option<usize> {
        self.column(x).iter().find(|part| y >= part.y_bot - TOL && y <= part.y_top + TOL).map(|part| part.polygon)
    }

    /// Total vertical stress at a point [kPa]: the weight of the soil
    /// column above it, with the unsaturated unit weight above the phreatic
    /// line and the saturated one below it. Without a phreatic line all
    /// soil is unsaturated. Zero above the surface. Free water and loads
    /// are not in it. An error outside the model, below its base, or
    /// outside the phreatic line: nothing is extrapolated.
    pub fn total_vertical_stress(&self, x: f64, y: f64, phreatic: Option<&Polyline>) -> Result<f64, Error> {
        require(self.inside_x(x), || {
            format!("x = {x} is outside the model ({} to {})", self.x_min(), self.x_max())
        })?;
        let column = self.column(x);
        let bottom = column.last().map_or(f64::INFINITY, |part| part.y_bot);
        require(y >= bottom - TOL_GAP, || format!("the point x = {x}, y = {y} is below the base of the model"))?;
        let yw = match phreatic {
            Some(line) => Some(line.y_at(x).ok_or_else(|| {
                Error::InvalidInput(format!(
                    "the phreatic line ({} to {}) does not reach x = {x}",
                    line.x_min(),
                    line.x_max()
                ))
            })?),
            None => None,
        };
        let mut sigma = 0.0;
        for part in &column {
            let bot = part.y_bot.max(y);
            if part.y_top <= bot {
                continue;
            }
            let soil = &self.soils[self.polygons[part.polygon].soil];
            let wet = yw.map_or(0.0, |yw| (yw.min(part.y_top) - bot).max(0.0));
            sigma += soil.gamma_sat * wet + soil.gamma_unsat * (part.y_top - bot - wet);
        }
        Ok(sigma)
    }
}

/// Every pair of edges of one polygon that are not neighbours must stay
/// apart, and neighbours must not run back over each other.
fn check_simple(ip: usize, p: &[Point]) -> Result<(), Error> {
    let n = p.len();
    for i in 0..n {
        let (a, b, c) = (p[i], p[(i + 1) % n], p[(i + 2) % n]);
        let back = (b.x - a.x) * (c.x - b.x) + (b.y - a.y) * (c.y - b.y) < 0.0;
        require(!(back && dist_to_segment(c, a, b).min(dist_to_segment(a, b, c)) < TOL), || {
            format!("polygon {ip}: the edges at point {} run back over each other", (i + 1) % n)
        })?;
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            require(!segments_touch(a, b, p[j], p[(j + 1) % n]), || {
                format!("polygon {ip} crosses or touches itself: edge {i} and edge {j}")
            })?;
        }
    }
    Ok(())
}

/// Sort and drop values closer than `tol` to the one before.
pub(crate) fn sort_dedup(v: &mut Vec<f64>, tol: f64) {
    v.sort_by(f64::total_cmp);
    let mut last = f64::NEG_INFINITY;
    v.retain(|&x| {
        let keep = x - last >= tol;
        if keep {
            last = x;
        }
        keep
    });
}
