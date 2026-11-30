//! Loads, degrees of consolidation, stages and constraints.
//!
//! - the stress below a load against its formula
//! - a load against the same weight as a block of soil, in all methods
//! - excess pore pressure by hand, and the table of the D-Stability manual
//! - the yield stress an earlier stage leaves
//! - forbidden lines, entry and exit zones, the constraints of Spencer

use slipplane2d::{
    bishop, forbidden_line, spencer, uplift_van, Circle, Direction, DualCircle, Error, Geometry, LineLoad, Loads, Polygon, Polyline, Reject,
    Settings, SlipPlane, Soil, SoilConsolidation, Stage, StageData, State, StateKind, StatePoint, Strength, UniformLoad, Water, GAMMA_W,
};

fn width(w: f64) -> Settings {
    Settings { max_slice_width: w, ..Settings::default() }
}

/// Outline of ACADS problem 1: a 1:2 slope, 10 m high, crest at 35.
const ACADS: [(f64, f64); 6] = [(20.0, 20.0), (70.0, 20.0), (70.0, 35.0), (50.0, 35.0), (30.0, 25.0), (20.0, 25.0)];
const CIRCLE: Circle = Circle { xc: 36.0, yc: 48.0, r: 25.0 };
const DUAL: DualCircle = DualCircle { xl: 34.0, yl: 40.0, xr: 40.0, yr: 48.0, tangent: 23.0 };

fn slope(strength: Strength) -> Geometry {
    Geometry::new(vec![Soil::new("soil", 18.0, 20.0, strength)], vec![Polygon::new(0, &ACADS)]).unwrap()
}

fn uniform(x_start: f64, x_end: f64, q: f64, spread: f64) -> UniformLoad {
    UniformLoad { x_start, x_end, q, spread, consolidation: Vec::new() }
}

fn line(x: f64, y: f64, force: f64, angle: f64, spread: f64) -> LineLoad {
    LineLoad { x, y, force, angle, spread, consolidation: Vec::new() }
}

fn level(y: f64) -> Water {
    Water::new(Polyline::new("phreatic", &[(20.0, y), (70.0, y)]).unwrap())
}

#[test]
fn stress_below_a_uniform_load() {
    let g = slope(Strength::su(20.0));
    // on the crest, 6 m wide; 4 m down it acts on 6 + 2 * 4 * tan(30)
    let l = uniform(54.0, 60.0, 10.0, 30.0);
    let wide = 6.0 + 8.0 * 30f64.to_radians().tan();
    assert!((l.stress(&g, 57.0, 31.0) - 10.0 * 6.0 / wide).abs() < 1e-12);
    assert!((l.stress(&g, 54.0 - 2.3, 31.0) - 10.0 * 6.0 / wide).abs() < 1e-12, "inside the spread");
    assert_eq!(l.stress(&g, 54.0 - 2.32, 31.0), 0.0);
    assert_eq!(l.stress(&g, 57.0, 35.0), 10.0);
    // the whole load arrives at every depth
    for y in [34.0, 30.0, 24.0] {
        let n = 20_000;
        let total: f64 = (0..n).map(|i| l.stress(&g, 40.0 + 28.0 * (i as f64 + 0.5) / n as f64, y) * 28.0 / n as f64).sum();
        assert!((total - 60.0).abs() < 0.02, "y = {y}: {total}");
    }
    // without spread: the load itself, straight down
    let straight = uniform(54.0, 60.0, 10.0, 0.0);
    assert_eq!((straight.stress(&g, 59.9, 22.0), straight.stress(&g, 60.1, 22.0)), (10.0, 0.0));
    // on the slope the two ends start at their own level: at y = 26 the
    // left end (surface 27.5) has spread over 1.5 m, the right end
    // (surface 30) over 4 m, times tan(45)
    let on_slope = uniform(35.0, 40.0, 8.0, 45.0);
    assert!((on_slope.stress(&g, 37.0, 26.0) - 8.0 * 5.0 / (5.0 + 1.5 + 4.0)).abs() < 1e-12);
    assert_eq!(on_slope.stress(&g, 33.4, 26.0), 0.0);
}

#[test]
fn stress_below_a_line_load() {
    // straight down: at depth d over 2 d tan(spread), 0.01 m without spread
    let l = line(55.0, 35.0, 100.0, 0.0, 45.0);
    assert!((l.stress(55.0, 32.0) - 100.0 / 6.0).abs() < 1e-12);
    assert!((l.stress(57.9, 32.0) - 100.0 / 6.0).abs() < 1e-12);
    assert_eq!((l.stress(58.1, 32.0), l.stress(55.0, 36.0)), (0.0, 0.0));
    let thin = line(55.0, 35.0, 100.0, 0.0, 0.0);
    assert_eq!((thin.stress(55.004, 30.0), thin.stress(55.006, 30.0)), (100.0 / 0.01, 0.0));
    // leaning 20 degrees towards +x: t along its axis the width is
    // 2 t tan(spread) and the vertical part of the load is F cos(20)
    let lean = line(55.0, 35.0, 100.0, 20.0, 30.0);
    let (sin, cos) = 20f64.to_radians().sin_cos();
    let t = 5.0;
    let on_axis = lean.stress(55.0 + t * sin, 35.0 - t * cos);
    assert!((on_axis - 100.0 * cos / (2.0 * t * 30f64.to_radians().tan())).abs() < 1e-12);
    // the influence leans with it: 2 m right of the load at 4 m depth is
    // inside, 2 m left of it is not (half width there about 2.2 and 1.8)
    assert!(lean.stress(57.0 + 1.3, 31.0) > 0.0 && lean.stress(53.0 - 0.9, 31.0) == 0.0);
}

/// The crest carries a block of soil 5 m wide and 1 m high.
fn slope_with_block(strength: Strength) -> Geometry {
    Geometry::new(
        vec![Soil::new("soil", 18.0, 20.0, strength), Soil::new("block", 21.0, 21.0, Strength::su(1.0))],
        vec![Polygon::new(0, &ACADS), Polygon::new(1, &[(51.0, 35.0), (56.0, 35.0), (56.0, 36.0), (51.0, 36.0)])],
    )
    .unwrap()
}

#[test]
fn a_load_is_a_block_of_soil_with_the_same_weight() {
    // The slip planes pass below the block and come out on both sides of
    // it. The block then gives the same forces on the slices and the same
    // stress at their bases as a load of 21 kPa without spread.
    let w = level(26.0);
    let loads = Loads { uniform: vec![uniform(51.0, 56.0, 21.0, 0.0)], ..Loads::default() };
    let polyline = SlipPlane::polyline(&[(27.0, 25.0), (34.0, 22.5), (46.0, 23.0), (58.0, 35.0)]).unwrap();
    for strength in [Strength::mohr_coulomb(4.0, 26.0), Strength::Shansep { s: 0.3, m: 0.8 }] {
        let (plain, block) = (slope(strength.clone()), slope_with_block(strength));
        let a = Stage::new(&block).with_water(&w);
        let b = Stage::new(&plain).with_water(&w).with_loads(&loads);
        let none = Stage::new(&plain).with_water(&w);
        let s = width(0.5);

        let (fa, fb, f0) = (bishop(&a, CIRCLE, &s).unwrap(), bishop(&b, CIRCLE, &s).unwrap(), bishop(&none, CIRCLE, &s).unwrap());
        assert!((fa.fs - fb.fs).abs() < 1e-9, "Bishop: {} with the block, {} with the load", fa.fs, fb.fs);
        assert!((fa.driving_moment - fb.driving_moment).abs() < 1e-7 && (fb.fs - f0.fs).abs() > 0.01);
        let total: f64 = fb.slices.iter().map(|r| r.slice.load_v).sum();
        assert!((total - 105.0).abs() < 1e-9, "the slices carry {total} of 105 kN/m");

        let (fa, fb) = (spencer(&a, &polyline, &s).unwrap(), spencer(&b, &polyline, &s).unwrap());
        assert!((fa.fs - fb.fs).abs() < 1e-8 && (fa.theta - fb.theta).abs() < 1e-8, "Spencer: {} and {}", fa.fs, fb.fs);

        let (fa, fb) = (uplift_van(&a, DUAL, &s).unwrap(), uplift_van(&b, DUAL, &s).unwrap());
        assert!((fa.fs - fb.fs).abs() < 1e-7 && (fa.force_right - fb.force_right).abs() < 1e-5, "Uplift-Van: {} and {}", fa.fs, fb.fs);
    }
}

#[test]
fn loads_in_the_moment_of_bishop_by_hand() {
    // phi = 0: F = su R L / M. The uniform load lies partly on the body
    // (which ends at x = 57.354); the line load leans 30 degrees.
    let g = slope(Strength::su(25.0));
    let end = 36.0 + (625.0f64 - 169.0).sqrt();
    let loads = Loads { uniform: vec![uniform(54.0, 62.0, 15.0, 30.0)], line: vec![line(52.0, 35.0, 40.0, 30.0, 20.0)], ..Loads::default() };
    let r = bishop(&Stage::new(&g).with_loads(&loads), CIRCLE, &width(0.25)).unwrap();
    let weight: f64 = r.slices.iter().map(|s| s.slice.weight * (s.slice.x_weight - 36.0)).sum();
    let (sin, cos) = 30f64.to_radians().sin_cos();
    let by_hand = weight + 15.0 * (end - 54.0) * (0.5 * (54.0 + end) - 36.0) + 40.0 * cos * (52.0 - 36.0) - 40.0 * sin * (48.0 - 35.0);
    assert!((r.driving_moment - by_hand).abs() < 1e-7 * by_hand, "{} against {by_hand}", r.driving_moment);
    let length: f64 = r.slices.iter().map(|s| s.slice.base_length).sum();
    assert!((r.fs - 25.0 * 25.0 * length / by_hand).abs() < 1e-9);
    // a line load below the slip plane is not on the body
    let deep = Loads { line: vec![line(40.0, 21.0, 40.0, 0.0, 20.0)], ..Loads::default() };
    let d = bishop(&Stage::new(&g).with_loads(&deep), CIRCLE, &width(0.25)).unwrap();
    assert!(d.slices.iter().all(|s| s.slice.load_v == 0.0));
    // empty loads change nothing, bit for bit
    let empty = Loads::default();
    assert_eq!(bishop(&Stage::new(&g).with_loads(&empty), CIRCLE, &width(0.5)), bishop(&Stage::new(&g), CIRCLE, &width(0.5)));
}

/// Fill on clay on sand, level, 60 m wide: fill 2 m (from 0 to 2), clay
/// 5 m, sand 5 m.
fn three_layers() -> Geometry {
    let layer = |soil: usize, top: f64, bottom: f64| Polygon::new(soil, &[(0.0, bottom), (60.0, bottom), (60.0, top), (0.0, top)]);
    Geometry::new(
        vec![
            Soil::new("fill", 18.0, 20.0, Strength::mohr_coulomb(0.0, 30.0)),
            Soil::new("clay", 15.0, 16.0, Strength::mohr_coulomb(2.0, 22.0)),
            Soil::new("sand", 18.0, 20.0, Strength::mohr_coulomb(0.0, 32.0)),
        ],
        vec![layer(0, 2.0, 0.0), layer(1, 0.0, -5.0), layer(2, -5.0, -10.0)],
    )
    .unwrap()
}

#[test]
fn excess_pore_pressure_by_hand() {
    let g = three_layers();
    let w = Water::new(Polyline::new("phreatic", &[(0.0, 1.0), (60.0, 1.0)]).unwrap());
    // The clay has taken 30 % of the weight of the fill, the sand all of it.
    let mut loads = Loads { consolidation: vec![SoilConsolidation { load: 0, soil: 1, degree: 30.0 }], ..Loads::default() };
    // effective weight of the fill: 1 m above the water, 1 m below it
    let fill = 18.0 + (20.0 - GAMMA_W);
    let u = loads.excess(&g, Some(&w), 1, 30.0, -3.0).unwrap();
    assert!((u - 0.7 * fill).abs() < 1e-12, "{u}");
    assert_eq!(loads.excess(&g, Some(&w), 2, 30.0, -7.0).unwrap(), 0.0);
    assert_eq!(loads.excess(&g, None, 1, 30.0, -3.0).unwrap(), 0.0);
    // the clay under its own weight: half consolidated, 3 m of it above the point
    loads.consolidation.push(SoilConsolidation { load: 1, soil: 1, degree: 50.0 });
    let u = loads.excess(&g, Some(&w), 1, 30.0, -3.0).unwrap();
    assert!((u - 0.7 * fill - 0.5 * 3.0 * (16.0 - GAMMA_W)).abs() < 1e-12);
    // a load: 40 % consolidated in the clay, spread over 10 + 2 * 5 * tan(30) at y = -3
    let mut q = uniform(20.0, 30.0, 12.0, 30.0);
    q.consolidation = vec![(1, 40.0)];
    let only = Loads { uniform: vec![q], ..Loads::default() };
    let spread = 12.0 * 10.0 / (10.0 + 10.0 * 30f64.to_radians().tan());
    assert!((only.excess(&g, Some(&w), 1, 25.0, -3.0).unwrap() - 0.6 * spread).abs() < 1e-12);
    assert_eq!(only.excess(&g, Some(&w), 0, 25.0, 1.5).unwrap(), 0.0, "above the phreatic line");
    assert_eq!(only.excess(&g, Some(&w), 2, 25.0, -6.0).unwrap(), 0.0, "the sand is not listed: consolidated");

    // the same through a stage: stress, pore pressure and effective stress
    let data = StageData { geometry: g.clone(), water: Some(w.clone()), loads: only.clone(), state: None };
    let total = 18.0 + 20.0 + 3.0 * 16.0 + spread;
    let pore = GAMMA_W * 4.0 + 0.6 * spread;
    assert!((data.effective_stress(25.0, -3.0).unwrap().unwrap() - (total - pore)).abs() < 1e-9);
    assert_eq!(data.effective_stress(25.0, 3.0).unwrap(), None);
    // and at the base of the slices of a circle
    let circle = Circle { xc: 22.0, yc: 6.0, r: 9.0 };
    let r = bishop(&Stage::new(&g).with_water(&w).with_loads(&only), circle, &width(0.5)).unwrap();
    for edge in [20.0, 30.0] {
        assert!(r.slices.iter().any(|s| s.slice.x_left == edge), "the load edge at {edge} is a slice boundary");
    }
    for s in &r.slices {
        let (x, y) = (s.slice.x_mid, s.slice.base_mid);
        let hydro = GAMMA_W * (1.0 - y).max(0.0);
        let stress = only.uniform[0].stress(&g, x, y);
        let expected = hydro + if s.slice.soil == 1 { 0.6 * stress } else { 0.0 };
        assert!((s.slice.u - expected).abs() < 1e-9, "x = {x}: u {} against {expected}", s.slice.u);
        assert!((s.strength.sigma_v_eff - (data.effective_stress(x, y).unwrap().unwrap())).abs() < 1e-9);
    }
}

#[test]
fn degrees_of_consolidation_of_the_manual() {
    // D-Stability manual 2024.01, table 5.2: in layer 3 the weight of
    // layer 1 is consolidated for 60 %, that of layer 2 for 90 % and its
    // own for 100 %. The excess pore pressure is 40 % of the effective
    // weight of layer 1 plus 10 % of that of layer 2.
    let g = three_layers();
    let w = Water::new(Polyline::new("phreatic", &[(0.0, 2.0), (60.0, 2.0)]).unwrap());
    let loads = Loads {
        consolidation: vec![
            SoilConsolidation { load: 0, soil: 1, degree: 70.0 },
            SoilConsolidation { load: 0, soil: 2, degree: 60.0 },
            SoilConsolidation { load: 1, soil: 2, degree: 90.0 },
            SoilConsolidation { load: 2, soil: 2, degree: 100.0 },
        ],
        ..Loads::default()
    };
    let (w1, w2) = (2.0 * (20.0 - GAMMA_W), 5.0 * (16.0 - GAMMA_W));
    assert!((loads.excess(&g, Some(&w), 2, 10.0, -8.0).unwrap() - (0.4 * w1 + 0.1 * w2)).abs() < 1e-12);
    assert!((loads.excess(&g, Some(&w), 1, 10.0, -2.0).unwrap() - 0.3 * w1).abs() < 1e-12);
    assert_eq!(loads.excess(&g, Some(&w), 0, 10.0, 1.0).unwrap(), 0.0);
}

#[test]
fn an_earlier_stage_leaves_its_yield_stress() {
    // Stage 1: 30 kPa on the crest, fully consolidated. Stage 2: the load
    // is gone. Below the crest the soil remembers the 30 kPa:
    // su = S sigma'^(1-m) (sigma' + 30)^m.
    let (s, m) = (0.3, 0.8);
    let g = slope(Strength::Shansep { s, m });
    let w = level(24.0);
    let loaded = Loads { uniform: vec![uniform(50.0, 70.0, 30.0, 0.0)], ..Loads::default() };
    let history = vec![StageData { geometry: g.clone(), water: Some(w.clone()), loads: loaded.clone(), state: None }];
    let now = Stage::new(&g).with_water(&w);
    let fresh = bishop(&now, CIRCLE, &width(0.5)).unwrap();
    let aged = bishop(&now.with_history(&history), CIRCLE, &width(0.5)).unwrap();
    assert!(aged.fs > fresh.fs);
    let mut below_crest = 0;
    for (a, f) in aged.slices.iter().zip(&fresh.slices) {
        let sv = a.strength.sigma_v_eff;
        assert_eq!(sv, f.strength.sigma_v_eff);
        if a.slice.x_mid > 50.0 {
            below_crest += 1;
            assert!((a.strength.sigma_y.unwrap() - (sv + 30.0)).abs() < 1e-9);
            assert!((a.tau - s * sv.powf(1.0 - m) * (sv + 30.0).powf(m)).abs() < 1e-9);
        } else {
            assert_eq!(a.tau, f.tau);
        }
    }
    assert!(below_crest > 5);
    // The earlier stage had a POP of 20 kPa (a state point holds for its
    // whole polygon) and no load: the yield stress stays 20 kPa above the
    // stress, although this stage has no state of its own.
    let pop = State::new(&g, StateKind::Pop, &[StatePoint { x: 40.0, y: 22.0, value: 20.0 }], Vec::new()).unwrap();
    let with_pop = vec![StageData { geometry: g.clone(), water: Some(w.clone()), loads: Loads::default(), state: Some(pop) }];
    let r = bishop(&now.with_history(&with_pop), CIRCLE, &width(0.5)).unwrap();
    assert!(r.slices.iter().all(|a| (a.strength.sigma_y.unwrap() - (a.strength.sigma_v_eff + 20.0)).abs() < 1e-9));
    // an earlier stage with less stress changes nothing, bit for bit
    let lighter = vec![StageData { geometry: g.clone(), water: Some(level(30.0)), loads: Loads::default(), state: None }];
    assert_eq!(bishop(&now.with_history(&lighter), CIRCLE, &width(0.5)).unwrap(), fresh);
    // a load that had not consolidated leaves less: 40 % of 30 kPa
    let mut soft = loaded.clone();
    soft.uniform[0].consolidation = vec![(0, 40.0)];
    let partly = vec![StageData { geometry: g.clone(), water: Some(w.clone()), loads: soft, state: None }];
    let p = bishop(&now.with_history(&partly), CIRCLE, &width(0.5)).unwrap();
    // above the water the load was carried by the soil at once; with the
    // water at 34 the first slice below the crest lies under it
    assert!((p.slices.last().unwrap().strength.sigma_y.unwrap() - aged.slices.last().unwrap().strength.sigma_y.unwrap()).abs() < 1e-9);
    let high = level(34.0);
    let mut partly = partly;
    partly[0].water = Some(high.clone());
    let p = bishop(&Stage::new(&g).with_water(&high).with_history(&partly), CIRCLE, &width(0.5)).unwrap();
    let first = p.slices.iter().find(|s| s.slice.x_mid > 50.0).unwrap();
    assert!(first.slice.base_mid < 34.0);
    assert!((first.strength.sigma_y.unwrap() - (first.strength.sigma_v_eff + 12.0)).abs() < 1e-9);
    // soil that was not there in the earlier stage is normally consolidated
    let block = Geometry::new(
        vec![Soil::new("soil", 18.0, 20.0, Strength::Shansep { s, m }), Soil::new("block", 21.0, 21.0, Strength::Shansep { s, m })],
        vec![Polygon::new(0, &ACADS), Polygon::new(1, &[(51.0, 35.0), (56.0, 35.0), (56.0, 36.0), (51.0, 36.0)])],
    )
    .unwrap();
    assert_eq!(history[0].effective_stress(53.0, 35.5).unwrap(), None);
    let through = Circle { xc: 50.0, yc: 39.0, r: 4.5 };
    let r = bishop(&Stage::new(&block).with_water(&w).with_history(&history), through, &width(0.1)).unwrap();
    assert!(r.slices.iter().any(|s| s.slice.soil == 0 && s.strength.sigma_y.unwrap() > s.strength.sigma_v_eff + 1.0));
    let in_block: Vec<_> = r.slices.iter().filter(|s| s.slice.soil == 1).collect();
    assert!(in_block.len() > 5 && in_block.iter().all(|s| s.strength.sigma_y == Some(s.strength.sigma_v_eff)));
}

#[test]
fn forbidden_lines_and_zones() {
    let g = slope(Strength::mohr_coulomb(5.0, 25.0));
    let wall = |pts: &[(f64, f64)]| vec![forbidden_line(pts).unwrap()];
    let rejected = |stage: &Stage, settings: &Settings| match bishop(stage, CIRCLE, settings) {
        Err(Error::Rejected(why)) => Some(why),
        Ok(_) => None,
        Err(other) => panic!("{other}"),
    };
    // the circle passes x = 45 at 48 - sqrt(625 - 81) = 24.68
    let crossed = wall(&[(45.0, 30.0), (45.0, 22.0)]);
    let short = wall(&[(45.0, 30.0), (45.0, 25.0)]);
    let outside = wall(&[(60.0, 35.0), (60.0, 21.0)]);
    let s = width(0.5);
    assert_eq!(rejected(&Stage::new(&g).with_forbidden(&crossed), &s), Some(Reject::CrossesForbiddenLine));
    assert_eq!(rejected(&Stage::new(&g).with_forbidden(&short), &s), None);
    assert_eq!(rejected(&Stage::new(&g).with_forbidden(&outside), &s), None);
    let free = bishop(&Stage::new(&g), CIRCLE, &s).unwrap();
    assert_eq!(bishop(&Stage::new(&g).with_forbidden(&short), CIRCLE, &s).unwrap(), free);
    let polyline = SlipPlane::polyline(&[(27.0, 25.0), (34.0, 22.5), (46.0, 23.0), (58.0, 35.0)]).unwrap();
    assert_eq!(spencer(&Stage::new(&g).with_forbidden(&crossed), &polyline, &s), Err(Error::Rejected(Reject::CrossesForbiddenLine)));
    assert_eq!(uplift_van(&Stage::new(&g).with_forbidden(&crossed), DUAL, &s), Err(Error::Rejected(Reject::CrossesForbiddenLine)));

    // The body runs from 26.20 to 57.35 and slides to the left: the
    // entry point is the right end, the exit point the left end.
    assert_eq!(free.direction, Direction::Left);
    let stage = Stage::new(&g);
    let zone = |entry: Option<(f64, f64)>, exit: Option<(f64, f64)>| Settings { entry_zone: entry, exit_zone: exit, ..width(0.5) };
    assert_eq!(rejected(&stage, &zone(Some((55.0, 60.0)), Some((25.0, 27.0)))), None);
    assert_eq!(rejected(&stage, &zone(Some((50.0, 57.0)), None)), Some(Reject::OutsideZone));
    assert_eq!(rejected(&stage, &zone(None, Some((27.0, 30.0)))), Some(Reject::OutsideZone));
    assert_eq!(rejected(&stage, &zone(Some((25.0, 27.0)), None)), Some(Reject::OutsideZone), "the entry is not the left end");
    assert_eq!(bishop(&stage, CIRCLE, &zone(Some((55.0, 60.0)), None)).unwrap(), free);
    assert_eq!(spencer(&stage, &polyline, &zone(None, Some((28.0, 30.0)))), Err(Error::Rejected(Reject::OutsideZone)));
    assert_eq!(uplift_van(&stage, DUAL, &zone(Some((20.0, 30.0)), None)), Err(Error::Rejected(Reject::OutsideZone)));
    assert!(uplift_van(&stage, DUAL, &zone(Some((60.0, 62.0)), Some((25.0, 27.0)))).is_ok());
}

#[test]
fn the_constraints_of_spencer() {
    let g = slope(Strength::mohr_coulomb(5.0, 25.0));
    let stage = Stage::new(&g);
    // the bend at (46, 23): from 2.4 degrees to 45 degrees, so the angle
    // between the bases is 180 - 42.6 = 137.4; the bend at (34, 22.5) is flatter
    let polyline = SlipPlane::polyline(&[(27.0, 25.0), (34.0, 22.5), (46.0, 23.0), (58.0, 35.0)]).unwrap();
    let bend = 180.0 - (45.0 - (0.5f64 / 12.0).atan().to_degrees());
    let angle = |a: f64| Settings { min_base_angle: a, ..width(0.5) };
    let free = spencer(&stage, &polyline, &width(0.5)).unwrap();
    assert_eq!(spencer(&stage, &polyline, &angle(bend - 0.01)).unwrap(), free);
    assert_eq!(spencer(&stage, &polyline, &angle(bend + 0.01)), Err(Error::Rejected(Reject::TooSharp)));

    // the thrust line: the share of its points inside the body
    let inside = free.thrust.iter().filter(|(x, y)| *y >= polyline.y_at(*x).unwrap() && *y <= g.surface_y(*x).unwrap()).count();
    let share = inside as f64 / free.thrust.len() as f64;
    assert!(share > 0.5 && share < 1.0, "{inside} of {} points inside", free.thrust.len());
    let thrust = |v: f64| Settings { min_thrust_inside: v, ..width(0.5) };
    assert_eq!(spencer(&stage, &polyline, &thrust(share - 0.01)).unwrap(), free);
    assert_eq!(spencer(&stage, &polyline, &thrust(share + 0.01)), Err(Error::Rejected(Reject::ThrustOutside)));
}

#[test]
fn input_is_checked() {
    let g = three_layers();
    let bad = |loads: Loads, part: &str| match loads.validate(&g) {
        Err(Error::InvalidInput(msg)) => assert!(msg.contains(part), "'{msg}' does not mention '{part}'"),
        other => panic!("expected invalid input with '{part}', got {other:?}"),
    };
    let one = |l: UniformLoad| Loads { uniform: vec![l], ..Loads::default() };
    let point = |l: LineLoad| Loads { line: vec![l], ..Loads::default() };
    assert!(one(uniform(10.0, 20.0, 5.0, 30.0)).validate(&g).is_ok());
    bad(one(uniform(20.0, 10.0, 5.0, 30.0)), "must end right of where it starts");
    bad(one(uniform(-5.0, 10.0, 5.0, 30.0)), "outside the model");
    bad(one(uniform(10.0, 20.0, 0.0, 30.0)), "magnitude must be positive");
    bad(one(uniform(10.0, 20.0, 5.0, 90.0)), "spread angle");
    bad(one(UniformLoad { consolidation: vec![(7, 50.0)], ..uniform(10.0, 20.0, 5.0, 30.0) }), "names soil 7");
    bad(one(UniformLoad { consolidation: vec![(1, 120.0)], ..uniform(10.0, 20.0, 5.0, 30.0) }), "between 0 and 100");
    bad(one(UniformLoad { consolidation: vec![(1, 20.0), (1, 30.0)], ..uniform(10.0, 20.0, 5.0, 30.0) }), "two degrees");
    assert!(point(line(10.0, 2.0, 50.0, 10.0, 20.0)).validate(&g).is_ok());
    assert!(point(line(10.0, -1.0, 50.0, 0.0, 0.0)).validate(&g).is_ok(), "inside the soil");
    bad(point(line(80.0, 2.0, 50.0, 0.0, 20.0)), "outside the model");
    bad(point(line(10.0, 3.0, 50.0, 0.0, 20.0)), "not on the surface or in the soil");
    bad(point(line(10.0, 2.0, -1.0, 0.0, 20.0)), "magnitude must be positive");
    bad(point(line(10.0, 2.0, 50.0, 90.0, 20.0)), "angle with the vertical");
    bad(point(line(10.0, 2.0, 50.0, 0.0, -1.0)), "spread angle");
    let pair = |c: Vec<SoilConsolidation>| Loads { consolidation: c, ..Loads::default() };
    bad(pair(vec![SoilConsolidation { load: 0, soil: 9, degree: 50.0 }]), "there are 3 soils");
    bad(pair(vec![SoilConsolidation { load: 0, soil: 1, degree: -1.0 }]), "between 0 and 100");
    bad(pair(vec![SoilConsolidation { load: 0, soil: 1, degree: 10.0 }, SoilConsolidation { load: 0, soil: 1, degree: 20.0 }]), "given twice");

    let setting = |s: Settings, part: &str| match s.validate() {
        Err(Error::InvalidInput(msg)) => assert!(msg.contains(part), "'{msg}' does not mention '{part}'"),
        other => panic!("expected invalid input with '{part}', got {other:?}"),
    };
    assert!(forbidden_line(&[(45.0, 30.0), (45.0, 22.0)]).is_ok(), "a vertical line is fine");
    for (points, part) in [(vec![(1.0, 2.0)], "at least 2 points"), (vec![(1.0, 2.0), (f64::NAN, 0.0)], "not finite"), (vec![(1.0, 2.0), (1.0, 2.0)], "same place")] {
        match forbidden_line(&points) {
            Err(Error::InvalidInput(msg)) => assert!(msg.contains(part), "'{msg}' does not mention '{part}'"),
            other => panic!("expected invalid input, got {other:?}"),
        }
    }
    setting(Settings { entry_zone: Some((5.0, 4.0)), ..Settings::default() }, "entry zone");
    setting(Settings { exit_zone: Some((f64::NAN, 4.0)), ..Settings::default() }, "exit zone");
    setting(Settings { min_base_angle: 181.0, ..Settings::default() }, "angle between slice bases");
    setting(Settings { min_thrust_inside: 1.5, ..Settings::default() }, "share of the thrust line");
}
