//! Bishop's simplified method on a circle, and the grid search for the
//! critical circle.
//!
//! Moment equilibrium about the centre of the circle, with the vertical
//! equilibrium of every slice (D-Stability manual 2024.01, section 7.4):
//!
//! ```text
//! F = R * sum(tau_i * l_i) / |M_driving|
//! tau_i = (c_i + sigma_v'_i * tan(phi_i)) / (1 + tan(alpha_i) * tan(phi_i) / F)
//! ```
//!
//! For an undrained soil `tau_i = su_i`.

use crate::error::{positive, require, Error, Reject};
use crate::geometry::{Geometry, Point, TOL_GAP};
use crate::load::{Loads, StageData};
use crate::slice::{slices_of_body, sliding_bodies, Slice};
use crate::slip::{Circle, SlipPlane};
use crate::strength::{base_strength_from, BaseStrength, State};
use crate::water::Water;
use std::collections::HashMap;

/// The iteration for `F` stops when two values differ less than this.
pub const F_TOLERANCE: f64 = 1e-8;
const MAX_ITERATIONS: usize = 200;
/// The grid is extended at most this many times.
const MAX_MOVES: usize = 200;

/// Everything of one stage that a slip plane is computed on.
#[derive(Clone, Copy, Debug)]
pub struct Stage<'a> {
    pub geometry: &'a Geometry,
    pub water: Option<&'a Water>,
    pub state: Option<&'a State>,
    /// loads and degrees of consolidation
    pub loads: Option<&'a Loads>,
    /// The stages before this one. The yield stress at a point is never
    /// below the yield stress an earlier stage had there, which is at
    /// least its effective vertical stress.
    pub history: &'a [StageData],
    /// Lines no slip plane may cross (a sheet pile wall, a structure).
    pub forbidden: &'a [Vec<Point>],
}

/// A forbidden line from its points: at least two, finite, no two in a
/// row at the same place. It may be vertical.
pub fn forbidden_line(points: &[(f64, f64)]) -> Result<Vec<Point>, Error> {
    require(points.len() >= 2, || format!("forbidden line: a line needs at least 2 points, got {}", points.len()))?;
    require(points.iter().all(|p| p.0.is_finite() && p.1.is_finite()), || "forbidden line: a coordinate is not finite".to_string())?;
    require(points.windows(2).all(|w| w[0] != w[1]), || "forbidden line: two points in a row are at the same place".to_string())?;
    Ok(points.iter().map(|&(x, y)| Point::new(x, y)).collect())
}

/// The direction the body slides in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// towards -x
    Left,
    /// towards +x
    Right,
    /// whichever way the driving moment turns
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// largest slice width [m]
    pub max_slice_width: f64,
    /// Slip planes that slide the other way are rejected.
    pub direction: Direction,
    /// Smallest depth of a slip plane [m]: the height of its highest
    /// slice, from the middle of the base to the surface. Shallower slip
    /// planes are rejected. 0: no check.
    pub min_depth: f64,
    /// Smallest length of a slip plane along its base [m]. 0: no check.
    pub min_length: f64,
    /// The entry point, the end of the slip plane on the active (high)
    /// side, must have its x in this interval. `None`: no check.
    pub entry_zone: Option<(f64, f64)>,
    /// The same for the exit point, the end on the passive side.
    pub exit_zone: Option<(f64, f64)>,
    /// Spencer only: the angle between two slice bases next to each
    /// other must be at least this [degrees]; 180 is a straight line.
    /// 0: no check.
    pub min_base_angle: f64,
    /// Spencer only: at least this share (0 to 1) of the points of the
    /// thrust line must lie inside the body. 0: no check.
    pub min_thrust_inside: f64,
}

impl Settings {
    pub fn validate(&self) -> Result<(), Error> {
        require(positive(self.max_slice_width), || {
            format!("the maximum slice width must be positive, got {}", self.max_slice_width)
        })?;
        require(self.min_depth.is_finite() && self.min_depth >= 0.0, || {
            format!("the minimum depth must be zero or more, got {}", self.min_depth)
        })?;
        require(self.min_length.is_finite() && self.min_length >= 0.0, || {
            format!("the minimum length must be zero or more, got {}", self.min_length)
        })?;
        for (zone, name) in [(self.entry_zone, "entry"), (self.exit_zone, "exit")] {
            if let Some((lo, hi)) = zone {
                require(lo.is_finite() && hi.is_finite() && hi >= lo, || {
                    format!("the {name} zone must run from a lower to a higher x, got {lo} to {hi}")
                })?;
            }
        }
        require((0.0..=180.0).contains(&self.min_base_angle), || {
            format!("the minimum angle between slice bases must be from 0 to 180 degrees, got {}", self.min_base_angle)
        })?;
        require((0.0..=1.0).contains(&self.min_thrust_inside), || {
            format!("the share of the thrust line inside the body must be from 0 to 1, got {}", self.min_thrust_inside)
        })
    }
}

impl Settings {
    /// The constraints on the body above a slip plane: `min_depth` and
    /// `min_length`.
    pub(crate) fn check_body(&self, slices: &[Slice]) -> Result<(), Error> {
        if self.min_depth > 0.0 && slices.iter().all(|slice| slice.top_mid - slice.base_mid < self.min_depth) {
            return Err(Error::Rejected(Reject::TooShallow));
        }
        if self.min_length > 0.0 && slices.iter().map(|slice| slice.base_length).sum::<f64>() < self.min_length {
            return Err(Error::Rejected(Reject::TooShort));
        }
        Ok(())
    }

    /// The entry and the exit zone, once the direction of sliding is
    /// known: `left` when the body slides to the left.
    pub(crate) fn check_zones(&self, slices: &[Slice], left: bool) -> Result<(), Error> {
        let (first, last) = (slices[0].x_left, slices[slices.len() - 1].x_right);
        let (entry, exit) = if left { (last, first) } else { (first, last) };
        for (zone, x) in [(self.entry_zone, entry), (self.exit_zone, exit)] {
            if zone.is_some_and(|(lo, hi)| x < lo || x > hi) {
                return Err(Error::Rejected(Reject::OutsideZone));
            }
        }
        Ok(())
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            max_slice_width: 0.5,
            direction: Direction::Both,
            min_depth: 0.0,
            min_length: 0.0,
            entry_zone: None,
            exit_zone: None,
            min_base_angle: 0.0,
            min_thrust_inside: 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SliceResult {
    pub slice: Slice,
    pub strength: BaseStrength,
    /// Base angle in the sense of the sliding [rad]: positive where the
    /// weight drives. It is `alpha` for sliding to the left and `-alpha`
    /// for sliding to the right.
    pub alpha_d: f64,
    /// shear strength at the base [kPa]
    pub tau: f64,
    /// effective normal stress at the base [kPa]
    pub sigma_n_eff: f64,
    /// The base angle was limited to `atan(tan(phi)/F)/2 - 45 degrees` in
    /// the formula for `tau`.
    pub alpha_limited: bool,
    /// The effective normal stress came out negative and was set to zero,
    /// so `tau` is the cohesion alone.
    pub no_tension: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BishopResult {
    pub circle: Circle,
    /// factor of safety: available over mobilised shear strength
    pub fs: f64,
    /// `Left` or `Right`
    pub direction: Direction,
    /// Moment of the weight and the free water about the centre [kNm/m],
    /// positive for sliding to the left.
    pub driving_moment: f64,
    /// moment of the shear strength along the circle [kNm/m]
    pub resisting_moment: f64,
    pub iterations: usize,
    pub slices: Vec<SliceResult>,
}

/// `tau`, the effective normal stress and the two flags for one slice.
pub(crate) fn shear(b: &BaseStrength, alpha_d: f64, fs: f64) -> (f64, f64, bool, bool) {
    if b.undrained {
        return (b.c, b.sigma_v_eff - b.c / fs * alpha_d.tan(), false, false);
    }
    let tan_m = b.tan_phi / fs;
    let limit = 0.5 * tan_m.atan() - std::f64::consts::FRAC_PI_4;
    let limited = alpha_d < limit;
    let tan_a = alpha_d.max(limit).tan();
    let tau = (b.c + b.sigma_v_eff * b.tan_phi) / (1.0 + tan_a * tan_m);
    // sigma_n' = sigma_v' - tau/F * tan(alpha) must not be negative
    let sigma_n = b.sigma_v_eff - tau / fs * tan_a;
    if sigma_n < 0.0 {
        (b.c, 0.0, limited, true)
    } else {
        (tau, sigma_n, limited, false)
    }
}

/// Factor of safety of one circle. When the circle cuts off more than one
/// body (see `sliding_bodies`) each is computed and the lowest factor of
/// safety is returned.
pub fn bishop(stage: &Stage, circle: Circle, settings: &Settings) -> Result<BishopResult, Error> {
    let plane = SlipPlane::circle(circle.xc, circle.yc, circle.r)?;
    let mut best: Option<BishopResult> = None;
    let mut first = None;
    for body in sliding_bodies(stage.geometry, &plane)? {
        match bishop_body(stage, circle, &plane, body, settings) {
            Ok(result) => {
                if best.as_ref().is_none_or(|b| result.fs < b.fs) {
                    best = Some(result);
                }
            }
            Err(Error::Rejected(why)) => first = first.or(Some(why)),
            Err(other) => return Err(other),
        }
    }
    best.ok_or(Error::Rejected(first.unwrap_or(Reject::NoSoil)))
}

fn bishop_body(
    stage: &Stage,
    circle: Circle,
    plane: &SlipPlane,
    body: (f64, f64),
    settings: &Settings,
) -> Result<BishopResult, Error> {
    settings.validate()?;
    let s = stage.slices(plane, body, settings)?;
    let strengths = stage.strengths(&s)?;

    // clockwise about the centre: positive turns the body to the left
    let (mut driving, mut scale) = (0.0, 0.0);
    for slice in &s {
        let weight = slice.weight * (slice.x_weight - circle.xc);
        let water = slice.top_vx() - slice.top_v() * circle.xc + slice.top_hy() - slice.top_h() * circle.yc;
        driving += weight + water;
        scale += (slice.weight + slice.top_v().abs() + slice.top_h().abs()) * circle.r;
    }
    if driving.abs() <= 1e-10 * scale {
        return Err(Error::Rejected(Reject::NoDrivingMoment));
    }
    let direction = if driving > 0.0 { Direction::Left } else { Direction::Right };
    if settings.direction != Direction::Both && settings.direction != direction {
        return Err(Error::Rejected(Reject::WrongDirection));
    }
    settings.check_zones(&s, driving > 0.0)?;
    let sign = if driving > 0.0 { 1.0 } else { -1.0 };

    let resisting = |fs: f64| -> f64 {
        circle.r * s.iter().zip(&strengths).map(|(slice, b)| shear(b, sign * slice.alpha, fs).0 * slice.base_length).sum::<f64>()
    };
    let mut fs = 1.0;
    let mut iterations = 0;
    loop {
        iterations += 1;
        let next = resisting(fs) / driving.abs();
        if !next.is_finite() {
            return Err(Error::Rejected(Reject::NoConvergence));
        }
        // no strength at all: F = 0, and nothing to iterate on
        let done = (next - fs).abs() < F_TOLERANCE || next <= 0.0;
        fs = next.max(0.0);
        if done {
            break;
        }
        if iterations >= MAX_ITERATIONS {
            return Err(Error::Rejected(Reject::NoConvergence));
        }
    }

    let at = fs.max(1e-12);
    let results = s
        .into_iter()
        .zip(strengths)
        .map(|(slice, strength)| {
            let alpha_d = sign * slice.alpha;
            let (tau, sigma_n_eff, alpha_limited, no_tension) = shear(&strength, alpha_d, at);
            SliceResult { slice, strength, alpha_d, tau, sigma_n_eff, alpha_limited, no_tension }
        })
        .collect();
    Ok(BishopResult { circle, fs, direction, driving_moment: driving, resisting_moment: fs * driving.abs(), iterations, slices: results })
}

/// `n` values from `min` to `max`, equally spaced.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub min: f64,
    pub max: f64,
    pub n: usize,
}

impl Range {
    fn step(&self) -> f64 {
        if self.n > 1 {
            (self.max - self.min) / (self.n - 1) as f64
        } else {
            0.0
        }
    }

    fn value(&self, i: i64) -> f64 {
        self.min + i as f64 * self.step()
    }

    fn validate(&self, name: &str) -> Result<(), Error> {
        require(self.min.is_finite() && self.max.is_finite(), || format!("{name}: the range must be finite"))?;
        require(self.n >= 1, || format!("{name}: the range needs at least one value"))?;
        require(self.max >= self.min, || format!("{name}: the maximum {} is below the minimum {}", self.max, self.min))?;
        require(self.n == 1 || self.max > self.min, || format!("{name}: {} values need a maximum above the minimum", self.n))?;
        require(self.n > 1 || self.max == self.min, || {
            format!("{name}: one value cannot span {} to {}; give more values or one number", self.min, self.max)
        })
    }
}

/// Centres on a grid and tangent lines: every circle has a centre of the
/// grid and touches one of the horizontal tangent lines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BishopGrid {
    pub xc: Range,
    pub yc: Range,
    /// elevations of the tangent lines
    pub tangent: Range,
    /// Extend the grid by one step, as often as needed, while the lowest
    /// factor of safety lies on its edge. Only for a range with at least
    /// three values.
    pub move_grid: bool,
}

impl BishopGrid {
    pub fn validate(&self) -> Result<(), Error> {
        self.xc.validate("centres in x")?;
        self.yc.validate("centres in y")?;
        self.tangent.validate("tangent lines")
    }
}

/// One circle of the search: its factor of safety, or why it has none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trial {
    pub circle: Circle,
    pub outcome: Result<f64, Reject>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SearchResult {
    /// the circle with the lowest factor of safety
    pub best: BishopResult,
    /// The safety overview: every circle that was tried, in a fixed order
    /// (by x of the centre, then y, then tangent line).
    pub trials: Vec<Trial>,
    /// number of times the grid was extended
    pub moves: usize,
    /// The lowest factor of safety lies on the edge of the centres in x,
    /// of the centres in y, or of the tangent lines: the search ended on a
    /// bound, and a lower value may exist outside it.
    pub on_edge_xc: bool,
    pub on_edge_yc: bool,
    pub on_edge_tangent: bool,
}

impl SearchResult {
    pub fn on_edge(&self) -> bool {
        self.on_edge_xc || self.on_edge_yc || self.on_edge_tangent
    }
}

type Key = (i64, i64, i64);

/// Compute `keys` on all cores. The result has the order of `keys`, so it
/// does not depend on the number of threads.
fn evaluate(stage: &Stage, grid: &BishopGrid, settings: &Settings, keys: &[Key]) -> Result<Vec<Trial>, Error> {
    let one = |&(i, j, k): &Key| -> Result<Trial, Error> {
        let (xc, yc) = (grid.xc.value(i), grid.yc.value(j));
        let circle = Circle { xc, yc, r: yc - grid.tangent.value(k) };
        if !positive(circle.r) {
            return Ok(Trial { circle, outcome: Err(Reject::NoSoil) });
        }
        match bishop(stage, circle, settings) {
            Ok(result) => Ok(Trial { circle, outcome: Ok(result.fs) }),
            Err(Error::Rejected(why)) => Ok(Trial { circle, outcome: Err(why) }),
            Err(other) => Err(other),
        }
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(keys.len().max(1));
    let chunk = keys.len().div_ceil(threads).max(1);
    let parts: Vec<Result<Vec<Trial>, Error>> = std::thread::scope(|scope| {
        let handles: Vec<_> = keys.chunks(chunk).map(|part| scope.spawn(move || part.iter().map(one).collect())).collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_else(|_| Err(Error::InvalidInput("a search thread stopped unexpectedly".into()))))
            .collect()
    });
    let mut out = Vec::with_capacity(keys.len());
    for part in parts {
        out.extend(part?);
    }
    Ok(out)
}

/// All circles of the grid; the one with the lowest factor of safety is
/// computed once more for its slices. Of equal factors of safety the first
/// in the order of `SearchResult::trials` wins.
pub fn bishop_search(stage: &Stage, grid: &BishopGrid, settings: &Settings) -> Result<SearchResult, Error> {
    grid.validate()?;
    settings.validate()?;
    let ranges = [grid.xc, grid.yc, grid.tangent];
    // index box of each range; it grows when the grid moves
    let mut lo = [0i64; 3];
    let mut hi = ranges.map(|r| r.n as i64 - 1);
    let mut done: HashMap<Key, Trial> = HashMap::new();
    let mut moves = 0;
    let (best_key, on_edge) = loop {
        let mut keys = Vec::new();
        for i in lo[0]..=hi[0] {
            for j in lo[1]..=hi[1] {
                for k in lo[2]..=hi[2] {
                    if !done.contains_key(&(i, j, k)) {
                        keys.push((i, j, k));
                    }
                }
            }
        }
        let trials = evaluate(stage, grid, settings, &keys)?;
        done.extend(keys.into_iter().zip(trials));

        let mut best: Option<(Key, f64)> = None;
        for i in lo[0]..=hi[0] {
            for j in lo[1]..=hi[1] {
                for k in lo[2]..=hi[2] {
                    if let Some(Trial { outcome: Ok(fs), .. }) = done.get(&(i, j, k)) {
                        if best.is_none_or(|b| *fs < b.1) {
                            best = Some(((i, j, k), *fs));
                        }
                    }
                }
            }
        }
        let Some((key, _)) = best else {
            let mut reasons: Vec<String> = Vec::new();
            for trial in done.values() {
                if let Err(why) = trial.outcome {
                    let text = why.to_string();
                    if !reasons.contains(&text) {
                        reasons.push(text);
                    }
                }
            }
            reasons.sort();
            return Err(Error::NoSlipPlane(format!(
                "the search has no slip circle that can be computed; all {} were rejected: {}",
                done.len(),
                reasons.join("; ")
            )));
        };
        let index = [key.0, key.1, key.2];
        let mut on_edge = [false; 3];
        let mut moved = false;
        for d in 0..3 {
            let (at_lo, at_hi) = (index[d] == lo[d], index[d] == hi[d]);
            on_edge[d] = at_lo || at_hi;
            if on_edge[d] && grid.move_grid && ranges[d].n >= 3 && moves < MAX_MOVES {
                if at_lo {
                    lo[d] -= 1;
                }
                if at_hi {
                    hi[d] += 1;
                }
                moved = true;
            }
        }
        if !moved {
            break (key, on_edge);
        }
        moves += 1;
    };

    let circle = done[&best_key].circle;
    let best = bishop(stage, circle, settings)?;
    let mut keys: Vec<Key> = done.keys().copied().collect();
    keys.sort_unstable();
    let trials = keys.iter().map(|k| done[k]).collect();
    Ok(SearchResult {
        best,
        trials,
        moves,
        on_edge_xc: on_edge[0],
        on_edge_yc: on_edge[1],
        on_edge_tangent: on_edge[2],
    })
}

impl<'a> Stage<'a> {
    pub fn new(geometry: &'a Geometry) -> Self {
        Stage { geometry, water: None, state: None, loads: None, history: &[], forbidden: &[] }
    }

    pub fn with_loads(mut self, loads: &'a Loads) -> Self {
        self.loads = Some(loads);
        self
    }

    pub fn with_history(mut self, history: &'a [StageData]) -> Self {
        self.history = history;
        self
    }

    pub fn with_forbidden(mut self, forbidden: &'a [Vec<Point>]) -> Self {
        self.forbidden = forbidden;
        self
    }

    /// The slices of one body above a slip plane, with the loads of the
    /// stage on them. A slip plane that crosses a forbidden line, or that
    /// fails `min_depth` or `min_length`, is rejected.
    pub(crate) fn slices(&self, plane: &SlipPlane, body: (f64, f64), settings: &Settings) -> Result<Vec<Slice>, Error> {
        for line in self.forbidden {
            let mut xs = Vec::new();
            for w in line.windows(2) {
                plane.crossings(w[0], w[1], &mut xs);
            }
            if xs.iter().any(|&x| x >= body.0 - TOL_GAP && x <= body.1 + TOL_GAP) {
                return Err(Error::Rejected(Reject::CrossesForbiddenLine));
            }
        }
        let edges = self.loads.map(Loads::edges).unwrap_or_default();
        let mut slices = slices_of_body(self.geometry, plane, body, self.water, settings.max_slice_width, &edges)?;
        if let Some(loads) = self.loads {
            loads.apply(self.geometry, self.water, &mut slices)?;
        }
        settings.check_body(&slices)?;
        Ok(slices)
    }

    /// Strength at the base of every slice, with the yield stress that
    /// the earlier stages left.
    pub(crate) fn strengths(&self, slices: &[Slice]) -> Result<Vec<BaseStrength>, Error> {
        let mut out = Vec::with_capacity(slices.len());
        for slice in slices {
            let mut floor: f64 = 0.0;
            for earlier in self.history {
                if let Some(stress) = earlier.yield_stress(slice.x_mid, slice.base_mid)? {
                    floor = floor.max(stress);
                }
            }
            out.push(base_strength_from(self.geometry, self.water, self.state, slice, floor)?);
        }
        Ok(out)
    }

    /// Pore pressure at a point in `soil`, with the excess pore pressure
    /// of the loads.
    pub(crate) fn pore_pressure(&self, water: &Water, soil: usize, x: f64, y: f64) -> Result<f64, Error> {
        let excess = match self.loads {
            Some(loads) => loads.excess(self.geometry, Some(water), soil, x, y)?,
            None => 0.0,
        };
        Ok(water.pressure_in(Some(soil), x, y)? + excess)
    }

    pub fn with_water(mut self, water: &'a Water) -> Self {
        self.water = Some(water);
        self
    }

    pub fn with_state(mut self, state: &'a State) -> Self {
        self.state = Some(state);
        self
    }
}
