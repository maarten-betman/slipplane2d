//! The seeded optimiser of the searches of Spencer and Uplift-Van:
//! differential evolution on values between 0 and 1.

use crate::error::{require, Error, Reject};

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

/// xorshift64*: small, fast, and the same on every machine.
pub(crate) struct Rng(u64);

impl Rng {
    pub(crate) fn new(seed: u64) -> Self {
        // splitmix64 of the seed, so that seeds 0, 1, 2 give unrelated streams
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        Rng((z ^ (z >> 31)) | 1)
    }

    /// uniform in [0, 1)
    pub(crate) fn next(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn below(&mut self, n: usize) -> usize {
        ((self.next() * n as f64) as usize).min(n - 1)
    }
}

/// A value this close to 0 or 1 lies on the bound of its search area.
pub(crate) fn on_bound(v: f64) -> bool {
    !(1e-3..=1.0 - 1e-3).contains(&v)
}

/// Search the `dim` values between 0 and 1 with the lowest outcome.
/// Returns the best values and every trial in the order of the search.
///
/// Differential evolution (rand/1/bin, F = 0.7, CR = 0.9): every
/// generation each member is offered a mix of three others and is
/// replaced when the mix is not worse. All random numbers of a generation
/// are drawn before its trials are computed, in a fixed order, so the
/// result does not depend on the number of threads. A trial without a
/// factor of safety counts as infinitely bad.
pub(crate) fn minimise<T: Send>(
    dim: usize,
    optimiser: &Optimiser,
    evaluate: impl Fn(&[f64]) -> Result<T, Error> + Sync,
    outcome: impl Fn(&T) -> Result<f64, Reject>,
) -> Result<(Vec<f64>, Vec<T>), Error> {
    let np = optimiser.population;
    let mut rng = Rng::new(optimiser.seed);
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let evaluate_all = |candidates: &[Vec<f64>]| -> Result<Vec<T>, Error> {
        let chunk = candidates.len().div_ceil(threads).max(1);
        let evaluate = &evaluate;
        let parts: Vec<Vec<Result<T, Error>>> = std::thread::scope(|scope| {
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
    let value = |t: &T| outcome(t).unwrap_or(f64::INFINITY);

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
            if let Err(why) = outcome(t) {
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
    Ok((population.swap_remove(best), trials))
}
