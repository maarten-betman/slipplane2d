//! Monte Carlo over the strength parameters of the soils.
//!
//! Per soil and per realisation one standard normal number is drawn for
//! each of: cohesion, friction angle, `S`, `m`, `su` and POP, in that
//! order, whether the soil uses them or not. The value in the case is the
//! mean; the spread is a coefficient of variation.
//!
//! - `c`, `phi`, `S`, `m`, `su`: lognormal, the value times
//!   `exp(s z - s^2 / 2)` with `s^2 = ln(1 + cov^2)`. `phi` stays below
//!   89 degrees and the dilatancy angle at or below `phi`; `m` at or
//!   below 1. `su` is the strength of the `su` model (with its increase
//!   with depth) and the values of an Su table.
//! - POP: normal, a factor `1 + cov z`, cut off at zero.
//!
//! A soil has the same parameters everywhere in one realisation. All
//! numbers are drawn before anything is computed, so a seed gives the
//! same result on any number of threads, and switching one variation on
//! leaves the draws of the others as they were.

use crate::error::{require, Error};
use crate::geometry::Soil;
use crate::optimise::Rng;
use crate::strength::Strength;

/// Coefficients of variation of one soil. 0 keeps a parameter fixed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Variation {
    /// cohesion
    pub c: f64,
    /// friction angle
    pub phi: f64,
    /// `S` of SHANSEP
    pub s: f64,
    /// `m` of SHANSEP and of an Su table
    pub m: f64,
    /// `su` of the `su` model and of an Su table
    pub su: f64,
    /// POP of the state points in polygons of this soil
    pub pop: f64,
}

impl Variation {
    fn all(&self) -> [f64; 6] {
        [self.c, self.phi, self.s, self.m, self.su, self.pop]
    }

    pub fn is_zero(&self) -> bool {
        self.all().iter().all(|v| *v == 0.0)
    }
}

/// The standard normal numbers of one soil in one realisation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draw {
    pub c: f64,
    pub phi: f64,
    pub s: f64,
    pub m: f64,
    pub su: f64,
    pub pop: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MonteCarlo {
    /// number of realisations
    pub realisations: usize,
    pub seed: u64,
    /// (index of the soil, its coefficients of variation)
    pub variations: Vec<(usize, Variation)>,
}

/// The soils of one realisation.
#[derive(Clone, Debug, PartialEq)]
pub struct Realised {
    pub soils: Vec<Soil>,
    /// factor on the POP of every soil; 1 where it does not vary
    pub pop: Vec<f64>,
    /// A parameter was held at its limit: `phi`, `m` or POP.
    pub clamped: bool,
}

/// Factor with mean 1 and the given coefficient of variation, lognormal,
/// for a standard normal `z`. Exactly 1 when `cov` is 0.
pub fn lognormal_factor(cov: f64, z: f64) -> f64 {
    let s2 = (1.0 + cov * cov).ln();
    (s2.sqrt() * z - 0.5 * s2).exp()
}

/// `n` standard normal numbers of a seed (Box-Muller on the generator of
/// the searches).
pub fn normals(seed: u64, n: usize) -> Vec<f64> {
    let mut rng = Rng::new(seed);
    (0..n)
        .map(|_| {
            let (u1, u2) = (1.0 - rng.next(), rng.next());
            (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
        })
        .collect()
}

fn vary(strength: &Strength, v: &Variation, d: &Draw, clamped: &mut bool) -> Strength {
    let mut capped_m = |m: f64| {
        let value = m * lognormal_factor(v.m, d.m);
        if value > 1.0 {
            *clamped = true;
        }
        value.min(1.0)
    };
    match strength {
        Strength::MohrCoulomb { c, phi, psi } => {
            let angle = phi * lognormal_factor(v.phi, d.phi);
            if angle > 89.0 {
                *clamped = true;
            }
            let angle = angle.min(89.0);
            Strength::MohrCoulomb { c: c * lognormal_factor(v.c, d.c), phi: angle, psi: psi.map(|p| p.min(angle)) }
        }
        Strength::Shansep { s, m } => Strength::Shansep { s: s * lognormal_factor(v.s, d.s), m: capped_m(*m) },
        Strength::SuTable { table, m } => {
            let f = lognormal_factor(v.su, d.su);
            Strength::SuTable { table: table.iter().map(|&(stress, su)| (stress, su * f)).collect(), m: capped_m(*m) }
        }
        Strength::Su { su, y_ref, increase } => {
            let f = lognormal_factor(v.su, d.su);
            Strength::Su { su: su * f, y_ref: *y_ref, increase: increase * f }
        }
    }
}

impl MonteCarlo {
    pub fn validate(&self, soils: &[Soil]) -> Result<(), Error> {
        require(self.realisations >= 1, || "monte carlo: needs at least one realisation".into())?;
        require(self.realisations <= 10_000_000, || "monte carlo: more than 10 million realisations".into())?;
        for (i, (soil, v)) in self.variations.iter().enumerate() {
            require(*soil < soils.len(), || format!("monte carlo: variation {i} names soil {soil}, but there are {} soils", soils.len()))?;
            let name = &soils[*soil].name;
            require(self.variations[..i].iter().all(|(other, _)| other != soil), || format!("monte carlo: soil '{name}' is listed twice"))?;
            require(v.all().iter().all(|c| c.is_finite() && *c >= 0.0), || {
                format!("monte carlo: coefficients of variation of soil '{name}' must be zero or more")
            })?;
        }
        Ok(())
    }

    /// All draws, per realisation and per variation, in the fixed order.
    pub fn draws(&self) -> Vec<Vec<Draw>> {
        let per = self.variations.len();
        let z = normals(self.seed, self.realisations * per * 6);
        (0..self.realisations)
            .map(|r| {
                (0..per)
                    .map(|i| {
                        let at = (r * per + i) * 6;
                        Draw { c: z[at], phi: z[at + 1], s: z[at + 2], m: z[at + 3], su: z[at + 4], pop: z[at + 5] }
                    })
                    .collect()
            })
            .collect()
    }

    /// The soils of one realisation, from its draws (one per variation).
    pub fn realise(&self, soils: &[Soil], draws: &[Draw]) -> Realised {
        let mut out = Realised { soils: soils.to_vec(), pop: vec![1.0; soils.len()], clamped: false };
        for ((soil, v), d) in self.variations.iter().zip(draws) {
            let s = &mut out.soils[*soil];
            s.strength = vary(&s.strength, v, d, &mut out.clamped);
            if let Some(above) = &s.strength_above {
                s.strength_above = Some(vary(above, v, d, &mut out.clamped));
            }
            let pop = 1.0 + v.pop * d.pop;
            if pop < 0.0 {
                out.clamped = true;
            }
            out.pop[*soil] = pop.max(0.0);
        }
        out
    }
}

/// Run `n` jobs on all cores. The result has the order of the jobs.
pub fn in_parallel<T: Send, E: Send>(n: usize, job: impl Fn(usize) -> Result<T, E> + Sync) -> Result<Vec<T>, E> {
    let threads = std::thread::available_parallelism().map_or(1, |t| t.get()).min(n.max(1));
    let chunk = n.div_ceil(threads).max(1);
    let indices: Vec<usize> = (0..n).collect();
    let job = &job;
    let parts: Vec<Vec<Result<T, E>>> = std::thread::scope(|scope| {
        let handles: Vec<_> = indices.chunks(chunk).map(|part| scope.spawn(move || part.iter().map(|&i| job(i)).collect::<Vec<_>>())).collect();
        handles
            .into_iter()
            .map(|h| match h.join() {
                Ok(rows) => rows,
                Err(cause) => std::panic::resume_unwind(cause),
            })
            .collect()
    });
    parts.into_iter().flatten().collect()
}

/// The factors of safety of the realisations of one stage, summed up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Statistics {
    /// 5 %, 50 % and 95 % quantiles of the factor of safety
    pub p5: f64,
    pub p50: f64,
    pub p95: f64,
    pub mean: f64,
    /// share of the realisations with a factor of safety below 1.0
    pub below_one: f64,
    /// realisations with a factor of safety
    pub computed: usize,
    /// realisations without one: the slip plane was rejected, or the
    /// search found none
    pub without_result: usize,
}

/// Quantile `q` (0 to 1) of sorted values, linear between neighbours.
pub fn quantile(sorted: &[f64], q: f64) -> f64 {
    match sorted.len() {
        0 => f64::NAN,
        1 => sorted[0],
        n => {
            let pos = q.clamp(0.0, 1.0) * (n - 1) as f64;
            let i = (pos.floor() as usize).min(n - 2);
            sorted[i] + (sorted[i + 1] - sorted[i]) * (pos - i as f64)
        }
    }
}

/// Statistics of the factors of safety; `None` is a realisation without
/// a result. The shares and quantiles are over those that have one.
pub fn statistics(values: &[Option<f64>]) -> Statistics {
    let mut v: Vec<f64> = values.iter().flatten().copied().collect();
    v.sort_by(f64::total_cmp);
    let n = v.len();
    Statistics {
        p5: quantile(&v, 0.05),
        p50: quantile(&v, 0.5),
        p95: quantile(&v, 0.95),
        mean: if n > 0 { v.iter().sum::<f64>() / n as f64 } else { f64::NAN },
        below_one: if n > 0 { v.iter().filter(|f| **f < 1.0).count() as f64 / n as f64 } else { f64::NAN },
        computed: n,
        without_result: values.len() - n,
    }
}
