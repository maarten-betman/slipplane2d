//! Spencer's method on any slip plane, and the search for the critical
//! slip plane with a seeded optimiser.
//!
//! Every slice is in equilibrium of horizontal and vertical forces, and
//! the body as a whole in equilibrium of moments. The forces between the
//! slices all have the same inclination `theta` (Spencer, 1967). With
//! the interslice force of the left part on the right part
//! `(E, s E tan(theta))`, `s` = +1 for sliding to the left and -1 for
//! sliding to the right, a slice gives
//!
//! ```text
//! E_right - E_left = H - s N sin(alpha_d) + s T cos(alpha_d)
//! N (cos(alpha_d) + tan(theta) sin(alpha_d)) = W + V + s tan(theta) H + T (tan(theta) cos(alpha_d) - sin(alpha_d))
//! T = (c l + (N - u l) tan(phi)) / F
//! ```
//!
//! with `W` the weight, `V` and `H` the water forces (down and towards
//! +x), `N` the total normal force and `T` the shear force on the base,
//! which act in the middle of the base. `F` and `theta` follow from two
//! conditions: the interslice force is zero at the far end, and the moment
//! of all forces on the body is zero.
//!
//! `E` is the effective interslice force. The water pressure on the two
//! sides of a slice is a horizontal force of its own and is part of `H`,
//! next to the free water on the top: water carries no shear, so the
//! inclination does not apply to it. Without this a slope under water
//! does not come out as a slope with its submerged weight.

use crate::bishop::{Direction, Settings, Stage};
use crate::error::{positive, require, Error, Reject};
use crate::slice::{slices_of_body, sliding_bodies, Slice};
use crate::slip::SlipPlane;
use crate::strength::{base_strength, BaseStrength};
use crate::water::Water;

/// The two equilibrium conditions are met when the rest force and the
/// rest moment, relative to the loads on the body, are below this.
pub const EQUILIBRIUM_TOLERANCE: f64 = 1e-10;
const MAX_ITERATIONS: usize = 60;

#[derive(Clone, Debug, PartialEq)]
pub struct SpencerSlice {
    pub slice: Slice,
    pub strength: BaseStrength,
    /// base angle in the sense of the sliding [rad], see `SliceResult`
    pub alpha_d: f64,
    /// shear strength at the base [kPa]
    pub tau: f64,
    /// effective normal stress at the base [kPa]
    pub sigma_n_eff: f64,
    /// The effective normal force came out negative: the slice has its
    /// cohesion only.
    pub no_tension: bool,
    /// Horizontal interslice force at the left and the right side of the
    /// slice [kN/m]: the push of the left part on the right part, positive
    /// in compression. Effective force and water pressure together.
    pub e_left: f64,
    pub e_right: f64,
    /// the part of `e_left` and `e_right` that is water pressure [kN/m]
    pub water_left: f64,
    pub water_right: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpencerResult {
    pub plane: SlipPlane,
    /// factor of safety: available over mobilised shear strength
    pub fs: f64,
    /// Inclination of the interslice forces [rad]. Positive: the lower
    /// part carries the upper part, as on a plain slope.
    pub theta: f64,
    /// `Left` or `Right`
    pub direction: Direction,
    pub iterations: usize,
    pub slices: Vec<SpencerSlice>,
    /// The thrust line: where the horizontal interslice force (effective
    /// force and water pressure together) acts on each boundary between
    /// two slices, from left to right, as (x, y). A boundary with no force
    /// to speak of is left out.
    pub thrust: Vec<(f64, f64)>,
    /// What is left of the two conditions, relative to the loads.
    pub force_residual: f64,
    pub moment_residual: f64,
}

/// Loads and strength of one slice, as the equations need them.
struct Row {
    /// vertical load: weight and water on top [kN/m]
    wv: f64,
    /// horizontal load, towards +x [kN/m]: free water on the top and the
    /// water pressure on the two sides
    h: f64,
    /// pore water force on the base [kN/m]
    u: f64,
    /// cohesion or su times the base length [kN/m]
    cl: f64,
    tan_phi: f64,
    sin: f64,
    cos: f64,
    /// base length
    l: f64,
}

/// Normal and shear force on the base for a given `F` and `theta`, and
/// whether the slice is in tension.
fn base_forces(r: &Row, s: f64, fs: f64, tan_theta: f64) -> (f64, f64, bool) {
    let solve = |k: f64| {
        let t0 = r.cl / fs - r.u * k;
        let den = r.cos + tan_theta * r.sin - k * (tan_theta * r.cos - r.sin);
        let n = (r.wv + s * tan_theta * r.h + t0 * (tan_theta * r.cos - r.sin)) / den;
        (n, t0 + n * k)
    };
    let (n, t) = solve(r.tan_phi / fs);
    if r.tan_phi > 0.0 && n - r.u < 0.0 {
        // no friction, and the pore pressure does not lower the cohesion
        let (n, t) = solve(0.0);
        (n, t, true)
    } else {
        (n, t, false)
    }
}

/// Force of the pore water on the vertical side at `x`, from `y_base` up
/// to the surface [kN/m], and that force times the height it acts at.
fn side_water(stage: &Stage, water: &Water, x: f64, y_base: f64) -> Result<(f64, f64), Error> {
    let level = water.level(x)?;
    let mut breaks: Vec<f64> = vec![level];
    for r in water.reference_lines() {
        breaks.extend(r.line.y_at(x));
    }
    let (mut force, mut moment) = (0.0, 0.0);
    for part in stage.geometry.column(x) {
        let (lo, hi) = (part.y_bot.max(y_base), part.y_top);
        if hi - lo <= 1e-9 {
            continue;
        }
        let soil = Some(stage.geometry.polygons()[part.polygon].soil);
        let mut ys = vec![lo, hi];
        ys.extend(breaks.iter().copied().filter(|&y| y > lo && y < hi));
        ys.sort_by(f64::total_cmp);
        for w in ys.windows(2) {
            // straight between the lines; a field gets pieces of half a metre
            let n = ((w[1] - w[0]) / 0.5).ceil().max(1.0) as usize;
            let dy = (w[1] - w[0]) / n as f64;
            if dy <= 1e-9 {
                continue;
            }
            let mut u1 = water.pressure_in(soil, x, w[0] + 1e-9)?;
            for i in 0..n {
                let (y1, y2) = (w[0] + dy * i as f64, w[0] + dy * (i + 1) as f64);
                let u2 = water.pressure_in(soil, x, if i + 1 == n { w[1] - 1e-9 } else { y2 })?;
                force += 0.5 * (u1 + u2) * dy;
                moment += dy * (u1 * (2.0 * y1 + y2) + u2 * (y1 + 2.0 * y2)) / 6.0;
                u1 = u2;
            }
        }
    }
    Ok((force, moment))
}

struct Body<'a> {
    slices: &'a [Slice],
    rows: Vec<Row>,
    s: f64,
    /// point the moments are taken about
    origin: (f64, f64),
    scale_force: f64,
    scale_moment: f64,
}

impl Body<'_> {
    /// Rest force and rest moment, relative to the loads.
    fn residuals(&self, fs: f64, theta: f64) -> (f64, f64) {
        let tan_theta = theta.tan();
        let (xo, yo) = self.origin;
        let (mut force, mut moment) = (0.0, 0.0);
        for (r, sl) in self.rows.iter().zip(self.slices) {
            let (n, t, _) = base_forces(r, self.s, fs, tan_theta);
            let (sin_a, cos_a) = (self.s * r.sin, r.cos);
            let fx = -n * sin_a + self.s * t * cos_a;
            let fy = n * cos_a + self.s * t * sin_a;
            force += r.h + fx;
            moment += (sl.x_mid - xo) * fy - (sl.base_mid - yo) * fx;
            moment -= sl.weight * (sl.x_weight - xo);
            moment -= sl.water_vx - sl.water_v * xo;
            moment -= sl.water_hy - sl.water_h * yo;
        }
        (force / self.scale_force, moment / self.scale_moment)
    }
}

/// Factor of safety of one slip plane by Spencer's method. A circle that
/// cuts off more than one body (see `sliding_bodies`) gives the lowest of
/// them.
pub fn spencer(stage: &Stage, plane: &SlipPlane, settings: &Settings) -> Result<SpencerResult, Error> {
    let mut best: Option<SpencerResult> = None;
    let mut first = None;
    for body in sliding_bodies(stage.geometry, plane)? {
        match spencer_body(stage, plane, body, settings) {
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

fn spencer_body(stage: &Stage, plane: &SlipPlane, body: (f64, f64), settings: &Settings) -> Result<SpencerResult, Error> {
    settings.validate()?;
    let extra: Vec<f64> = match plane {
        SlipPlane::Polyline(line) => line.points().iter().map(|p| p.x).collect(),
        SlipPlane::Circle(_) => Vec::new(),
    };
    let slices = slices_of_body(stage.geometry, plane, body, stage.water, settings.max_slice_width, &extra)?;
    if settings.min_depth > 0.0 && slices.iter().all(|slice| slice.top_mid - slice.base_mid < settings.min_depth) {
        return Err(Error::Rejected(Reject::TooShallow));
    }
    if settings.min_length > 0.0 && slices.iter().map(|slice| slice.base_length).sum::<f64>() < settings.min_length {
        return Err(Error::Rejected(Reject::TooShort));
    }
    let mut strengths = Vec::with_capacity(slices.len());
    for slice in &slices {
        strengths.push(base_strength(stage.geometry, stage.water, stage.state, slice)?);
    }

    // which way the loads push the body along its base
    let (mut driving, mut scale) = (0.0, 0.0);
    for sl in &slices {
        driving += (sl.weight + sl.water_v) * sl.alpha.sin() - sl.water_h * sl.alpha.cos();
        scale += sl.weight + sl.water_v.abs() + sl.water_h.abs();
    }
    if driving.abs() <= 1e-10 * scale {
        return Err(Error::Rejected(Reject::NoDrivingMoment));
    }
    let direction = if driving > 0.0 { Direction::Left } else { Direction::Right };
    if settings.direction != Direction::Both && settings.direction != direction {
        return Err(Error::Rejected(Reject::WrongDirection));
    }
    let s = if driving > 0.0 { 1.0 } else { -1.0 };

    // water pressure on the side of every slice: (force, force times height)
    let mut sides = vec![(0.0, 0.0); slices.len() + 1];
    if let Some(water) = stage.water {
        for (side, sl) in sides[1..].iter_mut().zip(&slices[..slices.len() - 1]) {
            *side = side_water(stage, water, sl.x_right, sl.base_right)?;
        }
    }

    let rows: Vec<Row> = slices
        .iter()
        .zip(&strengths)
        .enumerate()
        .map(|(i, (sl, b))| {
            let alpha_d = s * sl.alpha;
            Row {
                wv: sl.weight + sl.water_v,
                h: sl.water_h - (sides[i + 1].0 - sides[i].0),
                u: sl.u * sl.base_length,
                cl: b.c * sl.base_length,
                tan_phi: b.tan_phi,
                sin: alpha_d.sin(),
                cos: alpha_d.cos(),
                l: sl.base_length,
            }
        })
        .collect();
    let top = slices.iter().map(|sl| sl.top_mid).fold(f64::NEG_INFINITY, f64::max);
    let body = Body {
        slices: &slices,
        rows,
        s,
        origin: (0.5 * (body.0 + body.1), top + (body.1 - body.0)),
        scale_force: scale,
        scale_moment: scale * (body.1 - body.0),
    };
    let no_convergence = || Error::Rejected(Reject::NoConvergence);

    // start: horizontal interslice forces, F from the force condition
    let mut fs = 1.0;
    let mut iterations = 0;
    loop {
        iterations += 1;
        let (mut strength, mut load) = (0.0, 0.0);
        for r in &body.rows {
            let (n, t, _) = base_forces(r, s, fs, 0.0);
            strength += fs * t * r.cos;
            load += n * r.sin - s * r.h;
        }
        let next = strength / load;
        if !next.is_finite() || load <= 0.0 {
            return Err(no_convergence());
        }
        if next <= 0.0 {
            // no strength at all
            fs = 0.0;
            break;
        }
        let done = (next - fs).abs() < 1e-6 * fs;
        fs = next;
        if done {
            break;
        }
        if iterations >= 200 {
            return Err(no_convergence());
        }
    }

    // Newton on (F, theta) for the rest force and the rest moment
    let mut theta = 0.0;
    let norm = |r: (f64, f64)| r.0.abs().max(r.1.abs());
    let mut res = if fs > 0.0 { body.residuals(fs, theta) } else { (0.0, 0.0) };
    let mut newton = 0;
    while fs > 0.0 && norm(res) > EQUILIBRIUM_TOLERANCE {
        newton += 1;
        if newton > MAX_ITERATIONS {
            return Err(no_convergence());
        }
        let (df, dt) = (1e-6 * fs, 1e-6);
        let rf = body.residuals(fs + df, theta);
        let rt = body.residuals(fs, theta + dt);
        let (a, b) = ((rf.0 - res.0) / df, (rt.0 - res.0) / dt);
        let (c, d) = ((rf.1 - res.1) / df, (rt.1 - res.1) / dt);
        let det = a * d - b * c;
        if !det.is_finite() || det == 0.0 {
            return Err(no_convergence());
        }
        let step_f = -(d * res.0 - b * res.1) / det;
        let step_t = -(a * res.1 - c * res.0) / det;
        // shorten the step until it stays in range and does not make things worse
        let mut w = 1.0;
        let mut accepted = false;
        for _ in 0..30 {
            let (f_new, t_new) = (fs + w * step_f, theta + w * step_t);
            if f_new > 0.0 && t_new.abs() < 1.4 {
                let r_new = body.residuals(f_new, t_new);
                if norm(r_new).is_finite() && (norm(r_new) < norm(res) || norm(r_new) < EQUILIBRIUM_TOLERANCE) {
                    (fs, theta, res) = (f_new, t_new, r_new);
                    accepted = true;
                    break;
                }
            }
            w *= 0.5;
        }
        if !accepted {
            return Err(no_convergence());
        }
    }

    // forces per slice, interslice forces and the thrust line
    let tan_theta = theta.tan();
    let at = fs.max(1e-12);
    let mut results = Vec::with_capacity(slices.len());
    let mut thrust = Vec::new();
    // effective interslice force at the left side and its height
    let mut e_left = 0.0;
    let mut y_left = slices[0].base_left;
    for (i, ((sl, strength), r)) in slices.iter().zip(strengths).zip(&body.rows).enumerate() {
        let (n, t, no_tension) = base_forces(r, s, at, tan_theta);
        if !n.is_finite() || !t.is_finite() {
            return Err(no_convergence());
        }
        let e_right = e_left + r.h - s * n * r.sin + s * t * r.cos;
        let ((pw_left, mw_left), (pw_right, mw_right)) = (sides[i], sides[i + 1]);
        // moments about the middle of the base give the height of the
        // effective force on the right side
        let (xm, ym) = (sl.x_mid, sl.base_mid);
        let m_left = (sl.x_left - xm) * s * tan_theta * e_left - (y_left - ym) * e_left;
        let m_water = -(mw_left - pw_left * ym) + (mw_right - pw_right * ym);
        let m_ext = -sl.weight * (sl.x_weight - xm) - (sl.water_vx - sl.water_v * xm) - (sl.water_hy - sl.water_h * ym);
        let y_right = if e_right.abs() > 1e-9 * scale {
            ym + ((sl.x_right - xm) * s * tan_theta * e_right - m_left - m_water - m_ext) / e_right
        } else {
            sl.base_right
        };
        let total = e_right + pw_right;
        if total.abs() > 1e-9 * scale && i + 1 < slices.len() {
            thrust.push((sl.x_right, (e_right * y_right + mw_right) / total));
        }
        results.push(SpencerSlice {
            slice: sl.clone(),
            strength,
            alpha_d: s * sl.alpha,
            tau: fs * t / r.l,
            sigma_n_eff: (n - r.u) / r.l,
            no_tension,
            e_left: e_left + pw_left,
            e_right: e_right + pw_right,
            water_left: pw_left,
            water_right: pw_right,
        });
        (e_left, y_left) = (e_right, y_right);
    }
    Ok(SpencerResult {
        plane: plane.clone(),
        fs,
        theta,
        direction,
        iterations: iterations + newton,
        slices: results,
        thrust,
        force_residual: res.0,
        moment_residual: res.1,
    })
}

/// A bending point of a slip plane in a search lies on the line between
/// `from` and `to`. The first and the last point of the slip plane lie on
/// the surface, at an x between those of `from` and `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SearchPoint {
    pub from: (f64, f64),
    pub to: (f64, f64),
}

/// The search area of a Spencer search: one `SearchPoint` per point of
/// the slip plane, from left to right.
#[derive(Clone, Debug, PartialEq)]
pub struct SpencerArea {
    pub points: Vec<SearchPoint>,
}

impl SpencerArea {
    pub fn validate(&self) -> Result<(), Error> {
        require(self.points.len() >= 2, || {
            format!("a Spencer search needs at least 2 points (entry and exit), got {}", self.points.len())
        })?;
        for (i, p) in self.points.iter().enumerate() {
            require([p.from.0, p.from.1, p.to.0, p.to.1].iter().all(|v| v.is_finite()), || {
                format!("search point {i}: a coordinate is not finite")
            })?;
        }
        Ok(())
    }

    /// The slip plane for one value between 0 and 1 per point; `None`
    /// when x does not increase from point to point or an end is outside
    /// the model.
    pub fn plane(&self, stage: &Stage, values: &[f64]) -> Option<Vec<(f64, f64)>> {
        let last = self.points.len() - 1;
        let mut out = Vec::with_capacity(self.points.len());
        for (i, (p, v)) in self.points.iter().zip(values).enumerate() {
            let x = p.from.0 + v * (p.to.0 - p.from.0);
            let y = if i == 0 || i == last { stage.geometry.surface_y(x)? } else { p.from.1 + v * (p.to.1 - p.from.1) };
            out.push((x, y));
        }
        out.windows(2).all(|w| w[1].0 - w[0].0 > 1e-6).then_some(out)
    }
}

/// Settings of the optimiser: differential evolution on the values of the
/// search points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Optimiser {
    /// The same seed gives the same slip plane, on any number of threads.
    pub seed: u64,
    /// slip planes per generation
    pub population: usize,
    pub generations: usize,
}

impl Default for Optimiser {
    fn default() -> Self {
        Optimiser { seed: 0, population: 40, generations: 80 }
    }
}

impl Optimiser {
    pub fn validate(&self) -> Result<(), Error> {
        require(self.population >= 4, || format!("the population must be at least 4, got {}", self.population))?;
        require(self.generations >= 1, || format!("the number of generations must be at least 1, got {}", self.generations))?;
        require(self.population.saturating_mul(self.generations + 1) <= 5_000_000, || {
            "population times generations is more than 5 million slip planes".to_string()
        })
    }
}

/// One slip plane of a search.
#[derive(Clone, Debug, PartialEq)]
pub struct SpencerTrial {
    pub points: Vec<(f64, f64)>,
    pub outcome: Result<f64, Reject>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpencerSearch {
    /// the slip plane with the lowest factor of safety
    pub best: SpencerResult,
    /// the value between 0 and 1 of every search point for that slip plane
    pub values: Vec<f64>,
    /// The safety overview: every slip plane that was computed, in the
    /// order of the search.
    pub trials: Vec<SpencerTrial>,
    /// Per search point: the best slip plane has it at an end of its
    /// line, so a lower value may exist outside the search area.
    pub on_bound: Vec<bool>,
}

impl SpencerSearch {
    pub fn on_edge(&self) -> bool {
        self.on_bound.iter().any(|&b| b)
    }
}

/// xorshift64*: small, fast, and the same on every machine.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        // splitmix64 of the seed, so that seeds 0, 1, 2 give unrelated streams
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        Rng((z ^ (z >> 31)) | 1)
    }

    /// uniform in [0, 1)
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn below(&mut self, n: usize) -> usize {
        ((self.next() * n as f64) as usize).min(n - 1)
    }
}

/// Search the slip plane with the lowest factor of safety inside `area`.
///
/// Differential evolution (rand/1/bin, F = 0.7, CR = 0.9): every
/// generation each slip plane is offered a mix of three others and is
/// replaced when the mix is not worse. All random numbers of a generation
/// are drawn before its slip planes are computed, in a fixed order, so the
/// result does not depend on the number of threads.
pub fn spencer_search(stage: &Stage, area: &SpencerArea, optimiser: &Optimiser, settings: &Settings) -> Result<SpencerSearch, Error> {
    area.validate()?;
    optimiser.validate()?;
    settings.validate()?;
    require(positive(settings.max_slice_width), || "the maximum slice width must be positive".into())?;
    let dim = area.points.len();
    let np = optimiser.population;
    let mut rng = Rng::new(optimiser.seed);

    let evaluate = |values: &[f64]| -> Result<SpencerTrial, Error> {
        let Some(points) = area.plane(stage, values) else {
            return Ok(SpencerTrial { points: Vec::new(), outcome: Err(Reject::LeavesModel) });
        };
        let outcome = match SlipPlane::polyline(&points).and_then(|plane| spencer(stage, &plane, settings)) {
            Ok(result) => Ok(result.fs),
            Err(Error::Rejected(why)) => Err(why),
            // a polyline that is refused as input: two points at one place
            Err(Error::InvalidInput(_)) => Err(Reject::NoSoil),
            Err(other) => return Err(other),
        };
        Ok(SpencerTrial { points, outcome })
    };
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let evaluate_all = |candidates: &[Vec<f64>]| -> Result<Vec<SpencerTrial>, Error> {
        let chunk = candidates.len().div_ceil(threads).max(1);
        let evaluate = &evaluate;
        let parts: Vec<Vec<Result<SpencerTrial, Error>>> = std::thread::scope(|scope| {
            let handles: Vec<_> = candidates
                .chunks(chunk)
                .map(|part| scope.spawn(move || part.iter().map(|v| evaluate(v)).collect::<Vec<_>>()))
                .collect();
            handles
                .into_iter()
                .map(|h| match h.join() {
                    Ok(rows) => rows,
                    Err(cause) => std::panic::resume_unwind(cause),
                })
                .collect()
        });
        parts.into_iter().flatten().collect()
    };
    let value = |t: &SpencerTrial| t.outcome.unwrap_or(f64::INFINITY);

    let mut population: Vec<Vec<f64>> = (0..np).map(|_| (0..dim).map(|_| rng.next()).collect()).collect();
    let mut trials = evaluate_all(&population)?;
    let mut fitness: Vec<f64> = trials.iter().map(value).collect();
    for _ in 0..optimiser.generations {
        let mut candidates = Vec::with_capacity(np);
        for i in 0..np {
            // three others, all different
            let mut pick = [0usize; 3];
            for k in 0..3 {
                loop {
                    let j = rng.below(np);
                    if j != i && !pick[..k].contains(&j) {
                        pick[k] = j;
                        break;
                    }
                }
            }
            let forced = rng.below(dim);
            let mut candidate = population[i].clone();
            for (d, c) in candidate.iter_mut().enumerate() {
                let cross = rng.next() < 0.9;
                if cross || d == forced {
                    let v = population[pick[0]][d] + 0.7 * (population[pick[1]][d] - population[pick[2]][d]);
                    // back into the area by reflection
                    let v = if v < 0.0 { -v } else if v > 1.0 { 2.0 - v } else { v };
                    *c = v.clamp(0.0, 1.0);
                }
            }
            candidates.push(candidate);
        }
        let results = evaluate_all(&candidates)?;
        for (i, (candidate, result)) in candidates.into_iter().zip(&results).enumerate() {
            if value(result) <= fitness[i] {
                fitness[i] = value(result);
                population[i] = candidate;
            }
        }
        trials.extend(results);
    }

    let mut best = 0;
    for i in 1..np {
        if fitness[i] < fitness[best] {
            best = i;
        }
    }
    if !fitness[best].is_finite() {
        let mut reasons: Vec<Reject> = Vec::new();
        for t in &trials {
            if let Err(why) = t.outcome {
                if !reasons.contains(&why) {
                    reasons.push(why);
                }
            }
        }
        let text: Vec<String> = reasons.iter().map(|r| r.to_string()).collect();
        return Err(Error::NoSlipPlane(format!(
            "none of the {} slip planes of the search could be computed: {}",
            trials.len(),
            text.join("; ")
        )));
    }
    let values = population[best].clone();
    let points = area.plane(stage, &values).ok_or(Error::Rejected(Reject::LeavesModel))?;
    let result = spencer(stage, &SlipPlane::polyline(&points)?, settings)?;
    let on_bound = values.iter().map(|&v| !(1e-3..=1.0 - 1e-3).contains(&v)).collect();
    Ok(SpencerSearch { best: result, values, trials, on_bound })
}
