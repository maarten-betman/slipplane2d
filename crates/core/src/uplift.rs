//! Uplift-Van: two circles with a horizontal part between them, and the
//! search for the critical slip plane with the seeded optimiser.
//!
//! The body is cut in three at the two circle centres. Each circular part
//! is in moment equilibrium about its own centre, as in Bishop's method,
//! with a horizontal force on the vertical bar that separates it from the
//! middle part. The middle part is in horizontal equilibrium (Van, 2001;
//! D-Stability manual 2024.01, section 7.5). With `I` the effective force
//! on a bar (compression positive), `P` the pore water force on it, `M`
//! the moment of weight and free water about the centre (positive when it
//! turns the part to the left), `S = sum(tau l)`, `d = R - arm` the
//! distance from the centre to `I`, `a` that to `P`, `H` the horizontal
//! free water force on the middle part (towards +x) and `s` = +1 for
//! sliding to the left, -1 to the right:
//!
//! ```text
//! right part:   M_r - s R_r S_r / F - I_r d_r - P_r a_r = 0
//! left part:    M_l - s R_l S_l / F + I_l d_l + P_l a_l = 0
//! middle part:  I_l + P_l + s S_m / F + H - I_r - P_r   = 0
//!
//! F = (R_l S_l / d_l + S_m + R_r S_r / d_r) / |D|
//! D = (M_r - P_r a_r) / d_r + (M_l + P_l a_l) / d_l + P_r - P_l - H
//! ```
//!
//! and `s` is the sign of `D`. `tau` in the circular parts is that of
//! Bishop; on the horizontal part it is `c + sigma_v' tan(phi)` (or `su`).
//! The force on the passive bar acts at a third of the height of the bar;
//! where the force on the active bar acts follows from the moment
//! equilibrium of the middle part about the tangent line.

use crate::bishop::{shear, Direction, Settings, SliceResult, Stage, F_TOLERANCE};
use crate::error::{require, Error, Reject};
use crate::geometry::TOL_GAP;
use crate::optimise::{minimise, on_bound, Optimiser};
use crate::slice::{slices_of_body, sliding_bodies};
use crate::slip::{DualCircle, SlipPlane};
use crate::spencer::side_water;
use crate::strength::base_strength;

const MAX_ITERATIONS: usize = 500;
/// The iteration stops when the height of the active force changes less
/// than this [m] (and `F` less than `F_TOLERANCE`).
const ARM_TOLERANCE: f64 = 1e-8;

#[derive(Clone, Debug, PartialEq)]
pub struct UpliftVanResult {
    pub plane: DualCircle,
    /// factor of safety: available over mobilised shear strength
    pub fs: f64,
    /// `Left` or `Right`. The active circle is the one the body moves
    /// away from: the right circle for sliding to the left.
    pub direction: Direction,
    pub iterations: usize,
    /// The slices from left to right: `n_left` on the left circle, then
    /// `n_middle` on the horizontal part, the others on the right circle.
    pub slices: Vec<SliceResult>,
    pub n_left: usize,
    pub n_middle: usize,
    /// Effective horizontal force on the bar at the left and at the right
    /// centre [kN/m], positive in compression.
    pub force_left: f64,
    pub force_right: f64,
    /// pore water force on the two bars [kN/m]
    pub water_left: f64,
    pub water_right: f64,
    /// height above the tangent line at which the effective force acts [m]
    pub arm_left: f64,
    pub arm_right: f64,
    /// The moment equilibrium of the middle part asks for an active force
    /// below the tangent line or above the surface; it was put at that
    /// end of the bar.
    pub arm_limited: bool,
    /// One of the bar forces is a pull: the height of the active force
    /// was left at a third of the bar, as D-Stability does.
    pub tension: bool,
}

/// Factor of safety of one slip plane of two circles. Only a body that
/// reaches over both centres is computed; of several (see
/// `sliding_bodies`) the lowest factor of safety is returned.
pub fn uplift_van(stage: &Stage, dual: DualCircle, settings: &Settings) -> Result<UpliftVanResult, Error> {
    let plane = SlipPlane::dual(dual)?;
    let mut best: Option<UpliftVanResult> = None;
    let mut first = None;
    for body in sliding_bodies(stage.geometry, &plane)? {
        match uplift_van_body(stage, dual, &plane, body, settings) {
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

fn uplift_van_body(
    stage: &Stage,
    dual: DualCircle,
    plane: &SlipPlane,
    body: (f64, f64),
    settings: &Settings,
) -> Result<UpliftVanResult, Error> {
    settings.validate()?;
    if body.0 > dual.xl - TOL_GAP || body.1 < dual.xr + TOL_GAP {
        return Err(Error::Rejected(Reject::NotBothCircles));
    }
    let slices = slices_of_body(stage.geometry, plane, body, stage.water, settings.max_slice_width, &[])?;
    settings.check_body(&slices)?;
    let mut strengths = Vec::with_capacity(slices.len());
    for slice in &slices {
        strengths.push(base_strength(stage.geometry, stage.water, stage.state, slice)?);
    }
    let n_left = slices.iter().take_while(|sl| sl.x_mid < dual.xl).count();
    let n_middle = slices[n_left..].iter().take_while(|sl| sl.x_mid <= dual.xr).count();
    let (left, right) = (dual.left(), dual.right());
    let t = dual.tangent;
    let no_convergence = || Error::Rejected(Reject::NoConvergence);

    // moment of weight and free water about a centre, positive to the left
    let moment = |range: std::ops::Range<usize>, xc: f64, yc: f64| -> f64 {
        slices[range]
            .iter()
            .map(|sl| sl.weight * (sl.x_weight - xc) + sl.water_vx - sl.water_v * xc + sl.water_hy - sl.water_h * yc)
            .sum()
    };
    let m_l = moment(0..n_left, left.xc, left.yc);
    let m_r = moment(n_left + n_middle..slices.len(), right.xc, right.yc);
    let middle = &slices[n_left..n_left + n_middle];
    // free water on the middle part: its force towards +x and the moment
    // of that force about the tangent line
    let h_m: f64 = middle.iter().map(|sl| sl.water_h).sum();
    let mh_m: f64 = middle.iter().map(|sl| sl.water_hy - sl.water_h * t).sum();
    // pore water on the bars: force, and force times elevation
    let ((pw_l, mw_l), (pw_r, mw_r)) = match stage.water {
        Some(water) => (side_water(stage, water, dual.xl, t)?, side_water(stage, water, dual.xr, t)?),
        None => ((0.0, 0.0), (0.0, 0.0)),
    };
    let surface = |x: f64| stage.geometry.surface_y(x).ok_or(Error::Rejected(Reject::LeavesModel));
    let (bar_l, bar_r) = (surface(dual.xl)? - t, surface(dual.xr)? - t);
    let scale: f64 = slices.iter().map(|sl| sl.weight + sl.water_v.abs() + sl.water_h.abs()).sum::<f64>() + pw_l + pw_r;

    let denominator = |arm_l: f64, arm_r: f64| -> f64 {
        (m_r - (pw_r * right.yc - mw_r)) / (right.r - arm_r) + (m_l + (pw_l * left.yc - mw_l)) / (left.r - arm_l) + pw_r - pw_l - h_m
    };
    let (mut arm_l, mut arm_r) = (bar_l / 3.0, bar_r / 3.0);
    let far = |arm: f64, r: f64| r - arm > 1e-6 * r;
    if !far(arm_l, left.r) || !far(arm_r, right.r) {
        return Err(no_convergence());
    }
    let d0 = denominator(arm_l, arm_r);
    if d0.abs() <= 1e-10 * scale {
        return Err(Error::Rejected(Reject::NoDrivingMoment));
    }
    let direction = if d0 > 0.0 { Direction::Left } else { Direction::Right };
    if settings.direction != Direction::Both && settings.direction != direction {
        return Err(Error::Rejected(Reject::WrongDirection));
    }
    let s = if d0 > 0.0 { 1.0 } else { -1.0 };

    // sum(tau l) of the three parts
    let sums = |fs: f64| -> [f64; 3] {
        let mut out = [0.0; 3];
        for (i, (sl, b)) in slices.iter().zip(&strengths).enumerate() {
            let part = if i < n_left { 0 } else if i < n_left + n_middle { 1 } else { 2 };
            out[part] += shear(b, s * sl.alpha, fs).0 * sl.base_length;
        }
        out
    };
    let mut fs = 1.0;
    let mut iterations = 0;
    let (mut i_l, mut i_r);
    let (mut limited, mut tension);
    loop {
        iterations += 1;
        let (d_l, d_r) = (left.r - arm_l, right.r - arm_r);
        let [s_l, s_m, s_r] = sums(fs);
        let driving = s * denominator(arm_l, arm_r);
        let next = (left.r * s_l / d_l + s_m + right.r * s_r / d_r) / driving;
        if !next.is_finite() || driving <= 0.0 {
            return Err(no_convergence());
        }
        if next <= 0.0 {
            // no strength at all: F = 0, and nothing to iterate on
            (fs, i_l, i_r, limited, tension) = (0.0, 0.0, 0.0, false, false);
            break;
        }
        i_r = (m_r - (pw_r * right.yc - mw_r) - s * right.r * s_r / next) / d_r;
        i_l = (s * left.r * s_l / next - m_l - (pw_l * left.yc - mw_l)) / d_l;
        // the height of the active force from the moments on the middle
        // part about the tangent line
        let water = (mw_l - pw_l * t) - (mw_r - pw_r * t) + mh_m;
        tension = i_l <= 0.0 || i_r <= 0.0;
        let (old, wanted, bar) = match (s > 0.0, tension) {
            (true, false) => (arm_r, (i_l * arm_l + water) / i_r, bar_r),
            (false, false) => (arm_l, (i_r * arm_r - water) / i_l, bar_l),
            (true, true) => (arm_r, bar_r / 3.0, bar_r),
            (false, true) => (arm_l, bar_l / 3.0, bar_l),
        };
        let arm = wanted.clamp(0.0, bar);
        limited = arm != wanted;
        if s > 0.0 {
            arm_r = arm;
        } else {
            arm_l = arm;
        }
        if !far(arm_l, left.r) || !far(arm_r, right.r) {
            return Err(no_convergence());
        }
        let done = (next - fs).abs() < F_TOLERANCE && (arm - old).abs() < ARM_TOLERANCE;
        fs = next;
        if done {
            break;
        }
        if iterations >= MAX_ITERATIONS {
            return Err(no_convergence());
        }
    }

    let at = fs.max(1e-12);
    let results = slices
        .into_iter()
        .zip(strengths)
        .map(|(slice, strength)| {
            let alpha_d = s * slice.alpha;
            let (tau, sigma_n_eff, alpha_limited, no_tension) = shear(&strength, alpha_d, at);
            SliceResult { slice, strength, alpha_d, tau, sigma_n_eff, alpha_limited, no_tension }
        })
        .collect();
    Ok(UpliftVanResult {
        plane: dual,
        fs,
        direction,
        iterations,
        slices: results,
        n_left,
        n_middle,
        force_left: i_l,
        force_right: i_r,
        water_left: pw_l,
        water_right: pw_r,
        arm_left: arm_l,
        arm_right: arm_r,
        arm_limited: limited,
        tension,
    })
}

/// A value of a search lies between `min` and `max`; equal: it is fixed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interval {
    pub min: f64,
    pub max: f64,
}

impl Interval {
    fn at(&self, v: f64) -> f64 {
        self.min + v * (self.max - self.min)
    }

    fn validate(&self, name: &str) -> Result<(), Error> {
        require(self.min.is_finite() && self.max.is_finite(), || format!("{name}: the bounds must be finite"))?;
        require(self.max >= self.min, || format!("{name}: the maximum {} is below the minimum {}", self.max, self.min))
    }
}

/// The search area of Uplift-Van: a rectangle for each centre and a band
/// for the tangent line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UpliftVanArea {
    /// centre of the left circle
    pub xl: Interval,
    pub yl: Interval,
    /// centre of the right circle
    pub xr: Interval,
    pub yr: Interval,
    /// elevation of the tangent line
    pub tangent: Interval,
}

impl UpliftVanArea {
    fn intervals(&self) -> [Interval; 5] {
        [self.xl, self.yl, self.xr, self.yr, self.tangent]
    }

    pub fn validate(&self) -> Result<(), Error> {
        let names = ["left centre, x", "left centre, y", "right centre, x", "right centre, y", "tangent line"];
        for (interval, name) in self.intervals().iter().zip(names) {
            interval.validate(name)?;
        }
        require(self.yl.max > self.tangent.min && self.yr.max > self.tangent.min, || {
            "the centres must be able to lie above the tangent line: both rectangles lie below its lowest elevation".to_string()
        })?;
        require(self.xr.max >= self.xl.min, || "the rectangle of the right centre lies left of that of the left centre".to_string())
    }

    /// The slip plane for five values between 0 and 1, in the order left
    /// x, left y, right x, right y, tangent line.
    pub fn plane(&self, values: &[f64]) -> DualCircle {
        let v = |i: usize| self.intervals()[i].at(values[i]);
        DualCircle { xl: v(0), yl: v(1), xr: v(2), yr: v(3), tangent: v(4) }
    }
}

/// One slip plane of a search.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UpliftVanTrial {
    pub plane: DualCircle,
    pub outcome: Result<f64, Reject>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UpliftVanSearch {
    /// the slip plane with the lowest factor of safety
    pub best: UpliftVanResult,
    /// The five values between 0 and 1 of that slip plane, see
    /// `UpliftVanArea::plane`.
    pub values: Vec<f64>,
    /// The safety overview: every slip plane that was computed, in the
    /// order of the search.
    pub trials: Vec<UpliftVanTrial>,
    /// Per value: the best slip plane has it at an end of its interval,
    /// so a lower factor of safety may exist outside the search area. A
    /// fixed value is never on a bound.
    pub on_bound: Vec<bool>,
}

impl UpliftVanSearch {
    pub fn on_edge(&self) -> bool {
        self.on_bound.iter().any(|&b| b)
    }
}

/// Search the slip plane of two circles with the lowest factor of safety
/// inside `area`, with the optimiser of the Spencer search (see
/// `spencer_search`). A slip plane with the right centre left of the left
/// one, or a centre below the tangent line, has no result.
pub fn uplift_van_search(
    stage: &Stage,
    area: &UpliftVanArea,
    optimiser: &Optimiser,
    settings: &Settings,
) -> Result<UpliftVanSearch, Error> {
    area.validate()?;
    optimiser.validate()?;
    settings.validate()?;
    let evaluate = |values: &[f64]| -> Result<UpliftVanTrial, Error> {
        let plane = area.plane(values);
        if plane.validate().is_err() {
            return Ok(UpliftVanTrial { plane, outcome: Err(Reject::NoSoil) });
        }
        let outcome = match uplift_van(stage, plane, settings) {
            Ok(result) => Ok(result.fs),
            Err(Error::Rejected(why)) => Err(why),
            Err(other) => return Err(other),
        };
        Ok(UpliftVanTrial { plane, outcome })
    };
    let (values, trials) = minimise(5, optimiser, evaluate, |t: &UpliftVanTrial| t.outcome)?;
    let best = uplift_van(stage, area.plane(&values), settings)?;
    let on_bound = values.iter().zip(area.intervals()).map(|(&v, i)| i.max > i.min && on_bound(v)).collect();
    Ok(UpliftVanSearch { best, values, trials, on_bound })
}
