//! Monte Carlo over strength parameters: the draws, the realised soils,
//! and the statistics against the closed form of a lognormal strength.

use slipplane2d::montecarlo::{normals, quantile};
use slipplane2d::{
    bishop, in_parallel, lognormal_factor, statistics, Circle, Error, Geometry, MonteCarlo, Polygon, Settings, Soil, Stage,
    Strength, Variation,
};

fn mean_sd(v: &[f64]) -> (f64, f64) {
    let m = v.iter().sum::<f64>() / v.len() as f64;
    (m, (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() - 1) as f64).sqrt())
}

/// Standard normal distribution function (Abramowitz and Stegun 7.1.26
/// on the error function, good to 1.5e-7).
fn phi(x: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.3275911 * x.abs() / std::f64::consts::SQRT_2);
    let poly = t * (0.254829592 + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
    let erf = 1.0 - poly * (-x * x / 2.0).exp();
    if x >= 0.0 { 0.5 * (1.0 + erf) } else { 0.5 * (1.0 - erf) }
}

fn soils() -> Vec<Soil> {
    vec![
        Soil::new("fill", 18.0, 20.0, Strength::MohrCoulomb { c: 2.0, phi: 30.0, psi: Some(10.0) }),
        Soil { strength_above: Some(Strength::mohr_coulomb(3.0, 20.0)), ..Soil::new("peat", 11.0, 11.0, Strength::Shansep { s: 0.4, m: 0.9 }) },
        Soil::new("clay", 15.0, 15.0, Strength::Su { su: 12.0, y_ref: -2.0, increase: 1.5 }),
        Soil::new("loam", 17.0, 17.0, Strength::SuTable { table: vec![(10.0, 8.0), (50.0, 20.0)], m: 0.8 }),
    ]
}

#[test]
fn the_numbers_are_standard_normal_and_the_factor_has_its_mean_and_spread() {
    let z = normals(42, 200_000);
    let (m, sd) = mean_sd(&z);
    assert!(m.abs() < 0.01 && (sd - 1.0).abs() < 0.01, "mean {m}, sd {sd}");
    let tail = z.iter().filter(|v| **v < -1.645).count() as f64 / z.len() as f64;
    assert!((tail - 0.05).abs() < 0.003, "{tail}");
    assert_eq!(normals(7, 5), normals(7, 5));
    assert_ne!(normals(7, 5), normals(8, 5));
    assert!(normals(0, 1000).iter().all(|v| v.is_finite()));
    assert_eq!(lognormal_factor(0.0, 1.7), 1.0);
    for cov in [0.1, 0.5] {
        let f: Vec<f64> = normals(3, 400_000).iter().map(|z| lognormal_factor(cov, *z)).collect();
        let (m, sd) = mean_sd(&f);
        assert!((m - 1.0).abs() < 0.01 && (sd - cov).abs() < 0.01 * (1.0 + cov), "cov {cov}: mean {m}, sd {sd}");
    }
}

#[test]
fn no_variation_leaves_the_soils_as_they_are() {
    let soils = soils();
    let mc = MonteCarlo { realisations: 5, seed: 1, variations: (0..4).map(|i| (i, Variation::default())).collect() };
    for draws in mc.draws() {
        let r = mc.realise(&soils, &draws);
        assert_eq!(r.soils, soils);
        assert!(r.pop.iter().all(|f| *f == 1.0) && !r.clamped);
    }
    assert!(Variation::default().is_zero() && !Variation { m: 0.1, ..Variation::default() }.is_zero());
}

#[test]
fn every_parameter_gets_its_own_factor() {
    let soils = soils();
    let v = Variation { c: 0.2, phi: 0.1, s: 0.15, m: 0.05, su: 0.25, pop: 0.3 };
    let mc = MonteCarlo { realisations: 3, seed: 9, variations: (0..4).map(|i| (i, v)).collect() };
    let draws = mc.draws();
    let (d, r) = (&draws[1], mc.realise(&soils, &draws[1]));
    let f = lognormal_factor;
    assert_eq!(r.soils[0].strength, Strength::MohrCoulomb { c: 2.0 * f(0.2, d[0].c), phi: 30.0 * f(0.1, d[0].phi), psi: Some(10.0) });
    assert_eq!(r.soils[1].strength, Strength::Shansep { s: 0.4 * f(0.15, d[1].s), m: (0.9 * f(0.05, d[1].m)).min(1.0) });
    assert_eq!(r.soils[1].strength_above, Some(Strength::MohrCoulomb { c: 3.0 * f(0.2, d[1].c), phi: 20.0 * f(0.1, d[1].phi), psi: None }));
    let fsu = f(0.25, d[2].su);
    assert_eq!(r.soils[2].strength, Strength::Su { su: 12.0 * fsu, y_ref: -2.0, increase: 1.5 * fsu });
    let ft = f(0.25, d[3].su);
    assert_eq!(r.soils[3].strength, Strength::SuTable { table: vec![(10.0, 8.0 * ft), (50.0, 20.0 * ft)], m: (0.8 * f(0.05, d[3].m)).min(1.0) });
    for i in 0..4 {
        assert_eq!(r.pop[i], (1.0 + 0.3 * d[i].pop).max(0.0));
        assert_eq!((r.soils[i].gamma_unsat, r.soils[i].gamma_sat), (soils[i].gamma_unsat, soils[i].gamma_sat));
    }

    // the limits: m at 1, phi at 89, the dilatancy angle at phi, POP at 0
    let wild = Variation { phi: 2.0, m: 2.0, pop: 3.0, ..Variation::default() };
    let mc = MonteCarlo { realisations: 400, seed: 2, variations: vec![(0, wild), (1, wild)] };
    let mut clamped = 0;
    for draws in mc.draws() {
        let r = mc.realise(&soils, &draws);
        let Strength::MohrCoulomb { phi, psi, .. } = r.soils[0].strength else { panic!() };
        let Strength::Shansep { m, .. } = r.soils[1].strength else { panic!() };
        assert!(phi <= 89.0 && psi.unwrap() <= phi && m <= 1.0 && r.pop[0] >= 0.0);
        clamped += r.clamped as usize;
    }
    assert!(clamped > 100 && clamped < 400, "{clamped}");
}

#[test]
fn the_draws_do_not_depend_on_what_varies_or_on_how_many() {
    let one = MonteCarlo { realisations: 50, seed: 4, variations: vec![(2, Variation { su: 0.2, ..Variation::default() })] };
    let all = MonteCarlo { realisations: 50, seed: 4, variations: vec![(2, Variation { su: 0.2, c: 0.3, phi: 0.1, s: 0.2, m: 0.1, pop: 0.2 })] };
    assert_eq!(one.draws(), all.draws());
    let soils = soils();
    for (a, b) in one.draws().iter().zip(all.draws()) {
        assert_eq!(one.realise(&soils, a).soils[2], all.realise(&soils, &b).soils[2], "clay has only su");
    }
    // more realisations go on where fewer stopped; another seed is another run
    let more = MonteCarlo { realisations: 80, ..one.clone() };
    assert_eq!(more.draws()[..50], one.draws()[..]);
    assert_ne!(MonteCarlo { seed: 5, ..one.clone() }.draws(), one.draws());
}

#[test]
fn undrained_strength_against_the_lognormal_closed_form() {
    // phi = 0: the factor of safety is the strength times a number, so it
    // is lognormal with the coefficient of variation of the strength.
    let cov = 0.25;
    let g = Geometry::new(
        vec![Soil::new("clay", 17.0, 17.0, Strength::su(26.0))],
        vec![Polygon::new(0, &[(20.0, 20.0), (70.0, 20.0), (70.0, 35.0), (50.0, 35.0), (30.0, 25.0), (20.0, 25.0)])],
    )
    .unwrap();
    let circle = Circle { xc: 33.0, yc: 46.0, r: 22.0 };
    let settings = Settings { max_slice_width: 1.0, ..Settings::default() };
    let det = bishop(&Stage::new(&g), circle, &settings).unwrap().fs;
    assert!(det > 1.05 && det < 1.5, "{det}");

    let mc = MonteCarlo { realisations: 20_000, seed: 11, variations: vec![(0, Variation { su: cov, ..Variation::default() })] };
    let draws = mc.draws();
    let polygons = g.polygons().to_vec();
    let values = in_parallel(mc.realisations, |r| {
        let realised = mc.realise(g.soils(), &draws[r]);
        let g = Geometry::new(realised.soils, polygons.clone())?;
        Ok::<_, Error>(Some(bishop(&Stage::new(&g), circle, &settings)?.fs))
    })
    .unwrap();
    // every realisation is the deterministic value times its factor
    for (r, value) in values.iter().enumerate().step_by(997) {
        assert!((value.unwrap() - det * lognormal_factor(cov, draws[r][0].su)).abs() < 1e-9);
    }
    let s = statistics(&values);
    let sigma = (1.0 + cov * cov).ln().sqrt();
    let median = det / (1.0 + cov * cov).sqrt();
    // sampling error of a quantile: about 1.25 sigma / sqrt(n) at the
    // median and twice that at 5 %: 0.5 % and 1 % of the value here
    assert!((s.p50 / median - 1.0).abs() < 0.01, "P50 {} against {median}", s.p50);
    assert!((s.p5 / (median * (-1.645 * sigma).exp()) - 1.0).abs() < 0.02, "P5 {}", s.p5);
    assert!((s.p95 / (median * (1.645 * sigma).exp()) - 1.0).abs() < 0.02, "P95 {}", s.p95);
    assert!((s.mean / det - 1.0).abs() < 0.01, "mean {} against {det}", s.mean);
    let below = phi(-median.ln() / sigma);
    assert!(below > 0.05 && (s.below_one - below).abs() < 0.012, "{} below 1, {below} expected", s.below_one);
    assert_eq!((s.computed, s.without_result), (20_000, 0));
}

#[test]
fn statistics_and_jobs() {
    let values: Vec<Option<f64>> = (1..=99).map(|i| Some(i as f64 / 50.0)).chain([None, None]).collect();
    let s = statistics(&values);
    assert_eq!((s.computed, s.without_result), (99, 2));
    assert!((s.p50 - 1.0).abs() < 1e-12 && (s.p5 - 0.118).abs() < 1e-12 && (s.p95 - 1.882).abs() < 1e-12);
    assert!((s.below_one - 49.0 / 99.0).abs() < 1e-12 && (s.mean - 1.0).abs() < 1e-12);
    let none = statistics(&[None]);
    assert!(none.p50.is_nan() && none.below_one.is_nan() && none.computed == 0);
    assert_eq!(quantile(&[3.0], 0.2), 3.0);
    // the jobs come back in their order, and an error stops the run
    assert_eq!(in_parallel(1000, |i| Ok::<_, Error>(i * i)).unwrap(), (0..1000).map(|i| i * i).collect::<Vec<_>>());
    assert!(in_parallel(10, |i| if i == 7 { Err(Error::InvalidInput("seven".into())) } else { Ok(i) }).is_err());
    assert_eq!(in_parallel(0, Ok::<usize, Error>).unwrap(), Vec::<usize>::new());
}

#[test]
fn input_is_checked() {
    let soils = soils();
    let bad = |mc: MonteCarlo, part: &str| match mc.validate(&soils) {
        Err(Error::InvalidInput(msg)) => assert!(msg.contains(part), "'{msg}' does not mention '{part}'"),
        other => panic!("expected invalid input, got {other:?}"),
    };
    let v = Variation { su: 0.2, ..Variation::default() };
    assert!(MonteCarlo { realisations: 10, seed: 0, variations: vec![(2, v)] }.validate(&soils).is_ok());
    bad(MonteCarlo { realisations: 0, seed: 0, variations: vec![(2, v)] }, "at least one realisation");
    bad(MonteCarlo { realisations: 10, seed: 0, variations: vec![(9, v)] }, "names soil 9");
    bad(MonteCarlo { realisations: 10, seed: 0, variations: vec![(2, v), (2, v)] }, "'clay' is listed twice");
    bad(MonteCarlo { realisations: 10, seed: 0, variations: vec![(2, Variation { c: -0.1, ..v })] }, "must be zero or more");
    bad(MonteCarlo { realisations: 10, seed: 0, variations: vec![(2, Variation { pop: f64::NAN, ..v })] }, "must be zero or more");
}
