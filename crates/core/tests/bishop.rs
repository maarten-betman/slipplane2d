//! Bishop on one circle and the grid search.
//!
//! - closed forms and identities (tier 1 of `docs/requirements.md`)
//! - reference values from `validation/bishop-reference/reference.py`, an
//!   independent calculation in Python (see `reference.csv`)
//! - the circular ACADS problems 1(a) and 1(c) (tier 2)

use slipplane2d::{
    bishop, bishop_search, BishopGrid, Circle, Direction, Error, Geometry, Model, Polygon, Polyline, Range, ReferenceLine,
    Reject, Settings, Soil, Stage, Strength, Water, GAMMA_W,
};
use std::f64::consts::PI;

fn width(w: f64) -> Settings {
    Settings { max_slice_width: w, ..Settings::default() }
}

fn one_soil(soil: Soil, points: &[(f64, f64)]) -> Geometry {
    Geometry::new(vec![soil], vec![Polygon::new(0, points)]).unwrap()
}

/// A slope with the toe at (20, 0) and the crest 10 m higher to the right,
/// on a base at `base`: the cases of `reference.py`.
fn slope(beta: f64, base: f64, soil: Soil) -> Geometry {
    let run = if beta < 90.0 { 10.0 / beta.to_radians().tan() } else { 0.0 };
    one_soil(soil, &[(-40.0, base), (80.0 + run, base), (80.0 + run, 10.0), (20.0 + run, 10.0), (20.0, 0.0), (-40.0, 0.0)])
}

/// Outline of ACADS problem 1: a 1:2 slope, 10 m high.
const ACADS: [(f64, f64); 6] = [(20.0, 20.0), (70.0, 20.0), (70.0, 35.0), (50.0, 35.0), (30.0, 25.0), (20.0, 25.0)];

fn range(min: f64, max: f64, n: usize) -> Range {
    Range { min, max, n }
}

#[test]
fn quarter_circle_behind_a_vertical_cut() {
    // Centre on the top of the cut, radius its height H: the body is a
    // quarter disc. M = gamma H^3 / 3, resisting su * (pi H / 2) * H, so
    // F = 3 pi su / (2 gamma H).
    let (h, gamma, su) = (4.0, 15.0, 20.0);
    let g = one_soil(
        Soil::new("clay", gamma, gamma, Strength::su(su)),
        &[(0.0, -6.0), (30.0, -6.0), (30.0, 0.0), (10.0, 0.0), (10.0, h), (0.0, h)],
    );
    let exact = 3.0 * PI * su / (2.0 * gamma * h);
    let circle = Circle { xc: 10.0, yc: h, r: h };
    let fine = bishop(&Stage::new(&g), circle, &width(0.005)).unwrap();
    assert!((fine.fs / exact - 1.0).abs() < 2e-4, "{} against {exact}", fine.fs);
    assert_eq!(fine.direction, Direction::Right);
    // the chords come closer with thinner slices
    let coarse = bishop(&Stage::new(&g), circle, &width(0.5)).unwrap();
    let medium = bishop(&Stage::new(&g), circle, &width(0.05)).unwrap();
    assert!((coarse.fs - exact).abs() > (medium.fs - exact).abs() && (medium.fs - exact).abs() > (fine.fs - exact).abs());
}

#[test]
fn undrained_soil_is_one_moment_equation() {
    // F = su R L / M, with the chords of the slices as L, in one step
    let g = one_soil(Soil::new("clay", 17.0, 17.0, Strength::su(30.0)), &ACADS);
    let circle = Circle { xc: 33.0, yc: 46.0, r: 22.0 };
    let r = bishop(&Stage::new(&g), circle, &width(0.5)).unwrap();
    let length: f64 = r.slices.iter().map(|s| s.slice.base_length).sum();
    let moment: f64 = r.slices.iter().map(|s| s.slice.weight * (s.slice.x_weight - circle.xc)).sum();
    assert!((r.fs - 30.0 * circle.r * length / moment).abs() < 1e-12);
    assert!((r.driving_moment - moment).abs() < 1e-9 && (r.resisting_moment - r.fs * moment).abs() < 1e-9);
    assert_eq!(r.direction, Direction::Left);
    assert!(r.iterations <= 2);
    assert!(r.slices.iter().all(|s| s.tau == 30.0 && s.strength.model == Model::Su && !s.alpha_limited && !s.no_tension));
}

#[test]
fn drained_slope_with_water_against_the_reference() {
    // reference.py, case bishop_water: Bishop written out on 40 000 strips
    let reference = 1.29428;
    let g = one_soil(Soil::new("soil", 18.0, 20.0, Strength::mohr_coulomb(5.0, 25.0)), &ACADS);
    let w = Water::new(Polyline::new("phreatic", &[(20.0, 24.0), (30.0, 24.0), (50.0, 30.0), (70.0, 32.0)]).unwrap());
    let stage = Stage::new(&g).with_water(&w);
    let circle = Circle { xc: 33.0, yc: 46.0, r: 22.0 };
    let r = bishop(&stage, circle, &width(0.05)).unwrap();
    assert!((r.fs / reference - 1.0).abs() < 2e-4, "{} against {reference}", r.fs);
    // the default slice width is close to that
    let default = bishop(&stage, circle, &Settings::default()).unwrap();
    assert!((default.fs / r.fs - 1.0).abs() < 1e-3, "default width: {} against {}", default.fs, r.fs);
    // per slice: tau = c + sigma_n' tan(phi), and sigma_n' from vertical equilibrium
    let tan_phi = 25f64.to_radians().tan();
    for s in &r.slices {
        assert!((s.tau - (5.0 + s.sigma_n_eff * tan_phi)).abs() < 1e-9);
        let sigma_v_eff = s.slice.sigma_v - s.slice.u;
        // (not where the angle was limited or tension was cut off, near the crest)
        if !s.alpha_limited && !s.no_tension {
            assert!((s.sigma_n_eff - (sigma_v_eff - s.tau / r.fs * s.alpha_d.tan())).abs() < 1e-9);
        }
        assert_eq!(s.alpha_d, s.slice.alpha, "sliding to the left: the driving angle is the base angle");
    }
}

#[test]
fn a_mirrored_slope_slides_the_other_way_with_the_same_factor() {
    let soil = || Soil::new("soil", 18.0, 20.0, Strength::mohr_coulomb(5.0, 25.0));
    let mirrored: Vec<(f64, f64)> = ACADS.iter().rev().map(|&(x, y)| (90.0 - x, y)).collect();
    let (g, m) = (one_soil(soil(), &ACADS), one_soil(soil(), &mirrored));
    let left = bishop(&Stage::new(&g), Circle { xc: 33.0, yc: 46.0, r: 22.0 }, &width(0.5)).unwrap();
    let right = bishop(&Stage::new(&m), Circle { xc: 57.0, yc: 46.0, r: 22.0 }, &width(0.5)).unwrap();
    assert_eq!((left.direction, right.direction), (Direction::Left, Direction::Right));
    assert!((left.fs - right.fs).abs() < 1e-9, "{} and {}", left.fs, right.fs);
    assert!((left.driving_moment + right.driving_moment).abs() < 1e-6);
    for (a, b) in left.slices.iter().zip(right.slices.iter().rev()) {
        assert!((a.alpha_d - b.alpha_d).abs() < 1e-9 && (a.slice.alpha + b.slice.alpha).abs() < 1e-9);
    }
    // asking for one direction rejects the other
    let only = |direction| Settings { direction, ..width(0.5) };
    let circle = Circle { xc: 33.0, yc: 46.0, r: 22.0 };
    assert!(bishop(&Stage::new(&g), circle, &only(Direction::Left)).is_ok());
    assert_eq!(bishop(&Stage::new(&g), circle, &only(Direction::Right)), Err(Error::Rejected(Reject::WrongDirection)));
}

#[test]
fn level_ground_has_no_driving_moment() {
    let g = one_soil(Soil::new("clay", 17.0, 17.0, Strength::su(30.0)), &[(0.0, 0.0), (40.0, 0.0), (40.0, 10.0), (0.0, 10.0)]);
    let r = bishop(&Stage::new(&g), Circle { xc: 20.0, yc: 13.0, r: 8.0 }, &width(0.5));
    assert_eq!(r, Err(Error::Rejected(Reject::NoDrivingMoment)));
}

#[test]
fn water_above_the_whole_slope_is_buoyancy() {
    // Tier 1: free water of any depth over the whole slope leaves F as it
    // is, and equal to that of the same slope without water and with the
    // submerged unit weight. Undrained and drained.
    //
    // Not to machine precision: the pore pressure on the chord of a slice
    // is taken at its middle, while a pressure that varies along the chord
    // acts a little beside it. That leaves a moment of the order of
    // (slice width / radius)^2, so the tolerance is 4 times that.
    for strength in [Strength::su(30.0), Strength::mohr_coulomb(4.0, 28.0)] {
        let g = one_soil(Soil::new("soil", 16.0, 19.0, strength.clone()), &ACADS);
        let dry = one_soil(Soil::new("soil", 19.0 - GAMMA_W, 19.0 - GAMMA_W, strength), &ACADS);
        let circle = Circle { xc: 33.0, yc: 46.0, r: 22.0 };
        for w in [0.5, 0.05] {
            let tolerance = 4.0 * (w / circle.r).powi(2);
            let reference = bishop(&Stage::new(&dry), circle, &width(w)).unwrap().fs;
            for level in [35.0, 37.0, 50.0] {
                let water = Water::new(Polyline::new("phreatic", &[(20.0, level), (70.0, level)]).unwrap());
                let r = bishop(&Stage::new(&g).with_water(&water), circle, &width(w)).unwrap();
                assert!((r.fs / reference - 1.0).abs() < tolerance, "width {w}, level {level}: {} against {reference}", r.fs);
            }
        }
    }
}

#[test]
fn water_in_front_of_the_slope_helps() {
    // water against the toe side only: a higher F than without
    let g = one_soil(Soil::new("clay", 17.0, 17.0, Strength::su(30.0)), &ACADS);
    let circle = Circle { xc: 33.0, yc: 46.0, r: 22.0 };
    let none = bishop(&Stage::new(&g), circle, &width(0.5)).unwrap().fs;
    // level +29: the water stands 4 m above the toe; soil keeps one unit weight
    let w = Water::new(Polyline::new("phreatic", &[(20.0, 29.0), (70.0, 29.0)]).unwrap());
    let r = bishop(&Stage::new(&g).with_water(&w), circle, &width(0.5)).unwrap();
    assert!(r.fs > 1.05 * none, "{} against {none}", r.fs);
    // the moment of the free water by hand: on the level part 4 m of water,
    // on the slope a triangle from 4 m at the toe (30, 25) to 0 at (38, 29)
    let (xa, xc, yc) = (r.slices[0].slice.x_left, circle.xc, circle.yc);
    let level_part = GAMMA_W * 4.0 * (30.0 - xa) * (0.5 * (xa + 30.0) - xc);
    let slope_v = GAMMA_W * 0.5 * 4.0 * 8.0 * (30.0 + 8.0 / 3.0 - xc);
    let slope_h = -GAMMA_W * 0.5 * 4.0 * 4.0 * (yc - (25.0 + 4.0 / 3.0));
    let weight: f64 = r.slices.iter().map(|s| s.slice.weight * (s.slice.x_weight - xc)).sum();
    let hand = weight + level_part + slope_v + slope_h;
    assert!((r.driving_moment - hand).abs() < 1e-8 * hand.abs(), "{} against {hand}", r.driving_moment);
}

#[test]
fn steep_negative_base_angles_are_limited() {
    // A deep circle in sand comes out steeply at the toe side. There
    // alpha is below atan(tan(phi)/F)/2 - 45 degrees and is limited to it.
    let g = one_soil(Soil::new("sand", 18.0, 20.0, Strength::mohr_coulomb(0.0, 35.0)), &ACADS);
    let r = bishop(&Stage::new(&g), Circle { xc: 36.0, yc: 36.0, r: 15.5 }, &width(0.25)).unwrap();
    let limit = 0.5 * (35f64.to_radians().tan() / r.fs).atan() - PI / 4.0;
    let limited: Vec<_> = r.slices.iter().filter(|s| s.alpha_limited).collect();
    assert!(!limited.is_empty() && limited.len() < r.slices.len());
    for s in &r.slices {
        assert_eq!(s.alpha_limited, s.alpha_d < limit);
        let tan_a = s.alpha_d.max(limit).tan();
        let tau = s.strength.sigma_v_eff * s.strength.tan_phi / (1.0 + tan_a * s.strength.tan_phi / r.fs);
        assert!((s.tau - tau).abs() < 1e-9);
    }
}

#[test]
fn no_tension_at_the_base() {
    // a head of +34 from +25 down, under ground at +25 and higher:
    // negative effective stress under the toe
    let g = one_soil(Soil::new("soil", 18.0, 20.0, Strength::mohr_coulomb(6.0, 25.0)), &ACADS);
    let line = |y: f64| Polyline::new("line", &[(20.0, y), (70.0, y)]).unwrap();
    let w = Water::new(line(27.0)).with_reference_lines(vec![ReferenceLine::new(line(25.0), line(34.0))]).unwrap();
    let r = bishop(&Stage::new(&g).with_water(&w), Circle { xc: 33.0, yc: 46.0, r: 22.0 }, &width(0.5)).unwrap();
    let lifted: Vec<_> = r.slices.iter().filter(|s| s.no_tension).collect();
    assert!(lifted.len() > 3 && lifted.len() < r.slices.len());
    for s in &r.slices {
        if s.no_tension {
            // only the cohesion is left
            assert_eq!((s.tau, s.sigma_n_eff), (6.0, 0.0));
        } else {
            assert!(s.sigma_n_eff >= 0.0);
        }
    }
    assert!(r.slices.iter().any(|s| s.strength.sigma_v_eff < 0.0 && s.no_tension));
}

#[test]
fn of_two_bodies_the_lowest_factor_counts() {
    // A circle through the toe of a vertical cut, with its centre in front
    // of the cut, goes on below the low ground. That second body is
    // symmetric about the centre and has no driving moment; the body
    // behind the cut is the one that slides. This is the critical circle
    // of reference.py for the cut (toe at (20, 0), centre at (5.927, 22.054)).
    let g = slope(90.0, -40.0, Soil::new("clay", 18.0, 18.0, Strength::su(50.0)));
    let (xc, yc) = (5.927, 22.0537);
    let r = (xc - 20.0f64).hypot(yc);
    let result = bishop(&Stage::new(&g), Circle { xc, yc, r: r - 1e-6 }, &width(0.02)).unwrap();
    assert!(result.slices[0].slice.x_left > 19.99, "the body behind the cut");
    assert!((18.0 * 10.0 * result.fs / 50.0 - 3.8313).abs() < 0.002, "N = {}", 18.0 * 10.0 * result.fs / 50.0);
}

/// Stability number `gamma H F / su` from a grid search on a phi = 0 slope.
fn stability_number(beta: f64, base: f64) -> f64 {
    let g = slope(beta, base, Soil::new("clay", 18.0, 18.0, Strength::su(50.0)));
    let grid = BishopGrid {
        xc: range(0.0, 30.0, 31),
        yc: range(10.5, 30.5, 21),
        tangent: range(-8.0, 2.0, 21),
        move_grid: true,
    };
    let r = bishop_search(&Stage::new(&g), &grid, &width(0.25)).unwrap();
    assert!(!r.on_edge());
    18.0 * 10.0 * r.best.fs / 50.0
}

#[test]
fn taylor_stability_numbers() {
    // The lowest factor of safety over all circles for phi = 0, from
    // reference.py (exact arcs, its own minimiser). Its numbers are those
    // of Taylor (1937) as they are usually quoted, c / (gamma H F) = 0.261,
    // 0.219 and 0.191 for 90, 75 and 60 degrees; Taylor's own table was
    // not opened. A grid with 1 m and 0.5 m steps cannot be below the true
    // minimum by more than the error of the chords, and should be within
    // 0.5 % above it.
    for (beta, base, reference, taylor) in [
        (90.0, -40.0, 3.8313, Some(0.261)),
        (75.0, -40.0, 4.5645, Some(0.219)),
        (60.0, -40.0, 5.2474, Some(0.191)),
        // 30 degrees on a firm base 5 m below the toe (depth factor 1.5)
        (30.0, -5.0, 6.1065, None),
    ] {
        let n = stability_number(beta, base);
        assert!(n > reference * 0.999 && n < reference * 1.005, "beta {beta}: {n} against {reference}");
        if let Some(taylor) = taylor {
            assert!((1.0 / reference - taylor).abs() < 0.0005, "reference against Taylor at {beta} degrees");
        }
    }
}

fn acads_grid() -> BishopGrid {
    BishopGrid { xc: range(20.0, 50.0, 61), yc: range(36.0, 66.0, 61), tangent: range(20.0, 26.0, 25), move_grid: true }
}

#[test]
fn acads_1a_homogeneous_slope() {
    // Giam and Donald (1989), problem 1(a): c' = 3 kPa, phi' = 19.6
    // degrees, gamma = 20 kN/m3; referee answer 1.00. Geometry, parameters
    // and the referee answer as quoted in the verification manuals of
    // GeoStudio (SLOPE/W, Bishop 0.993) and Rocscience (Slide, Bishop
    // 0.987); the report itself was not opened. Accepted: not above the
    // referee answer plus its precision, and not more than 0.005 below
    // the lower of the two Bishop results.
    let g = one_soil(Soil::new("soil", 20.0, 20.0, Strength::mohr_coulomb(3.0, 19.6)), &ACADS);
    let r = bishop_search(&Stage::new(&g), &acads_grid(), &Settings::default()).unwrap();
    assert!(r.best.fs > 0.982 && r.best.fs < 1.005, "F = {}", r.best.fs);
    assert!(!r.on_edge());
}

#[test]
fn acads_1c_three_layers() {
    // Problem 1(c): three soils, referee answer 1.39; Bishop 1.405 (Slide)
    // and 1.413 (SLOPE/W). Sources as for 1(a). Accepted: from 0.01 below
    // the referee answer to 0.005 above the lower Bishop result.
    let g = Geometry::new(
        vec![
            Soil::new("soil 1", 19.5, 19.5, Strength::mohr_coulomb(0.0, 38.0)),
            Soil::new("soil 2", 19.5, 19.5, Strength::mohr_coulomb(5.3, 23.0)),
            Soil::new("soil 3", 19.5, 19.5, Strength::mohr_coulomb(7.2, 20.0)),
        ],
        vec![
            Polygon::new(0, &[(30.0, 25.0), (40.0, 27.0), (50.0, 29.0), (54.0, 31.0), (70.0, 31.0), (70.0, 35.0), (50.0, 35.0)]),
            Polygon::new(1, &[(40.0, 27.0), (52.0, 24.0), (70.0, 24.0), (70.0, 31.0), (54.0, 31.0), (50.0, 29.0)]),
            Polygon::new(2, &[(20.0, 20.0), (70.0, 20.0), (70.0, 24.0), (52.0, 24.0), (40.0, 27.0), (30.0, 25.0), (20.0, 25.0)]),
        ],
    )
    .unwrap();
    let r = bishop_search(&Stage::new(&g), &acads_grid(), &Settings::default()).unwrap();
    assert!(r.best.fs > 1.38 && r.best.fs < 1.41, "F = {}", r.best.fs);
    assert!(!r.on_edge());
}

#[test]
fn the_grid_moves_to_the_minimum() {
    let g = one_soil(Soil::new("soil", 20.0, 20.0, Strength::mohr_coulomb(3.0, 19.6)), &ACADS);
    let stage = Stage::new(&g);
    let big = BishopGrid { xc: range(20.0, 44.0, 13), yc: range(40.0, 64.0, 13), tangent: range(21.0, 26.0, 6), move_grid: false };
    let all = bishop_search(&stage, &big, &width(1.0)).unwrap();
    assert!(!all.on_edge() && all.moves == 0);
    assert_eq!(all.trials.len(), 13 * 13 * 6);
    // A small grid in a corner, same steps. It is extended until its
    // lowest value is no longer on an edge. That is a minimum of the
    // circles it tried, not always the lowest of the area: here it stops
    // one valley short of the circle the large grid finds.
    let small = BishopGrid { xc: range(40.0, 44.0, 3), yc: range(40.0, 44.0, 3), tangent: range(21.0, 23.0, 3), move_grid: true };
    let moved = bishop_search(&stage, &small, &width(1.0)).unwrap();
    assert!(moved.moves > 3 && !moved.on_edge());
    assert!(moved.trials.len() > 27 && moved.trials.len() < all.trials.len());
    let lowest = moved.trials.iter().filter_map(|t| t.outcome.ok()).fold(f64::INFINITY, f64::min);
    assert_eq!(moved.best.fs, lowest);
    assert!(moved.best.fs >= all.best.fs && moved.best.fs < 1.02 * all.best.fs, "{} against {}", moved.best.fs, all.best.fs);
    // every circle it tried is one of the lattice, with the same value
    for t in &moved.trials {
        if let Some(same) = all.trials.iter().find(|a| a.circle == t.circle) {
            assert_eq!(same.outcome, t.outcome);
        }
    }
    // without moving it stops on the edge and says so
    let fixed = bishop_search(&stage, &BishopGrid { move_grid: false, ..small }, &width(1.0)).unwrap();
    assert!(fixed.on_edge() && fixed.moves == 0 && fixed.best.fs > moved.best.fs);
    assert!(fixed.on_edge_xc);
    // a range of fewer than three values does not move
    let two = BishopGrid { tangent: range(21.0, 22.0, 2), ..small };
    let r = bishop_search(&stage, &two, &width(1.0)).unwrap();
    assert!(r.trials.iter().all(|t| (t.circle.yc - t.circle.r - 21.0).abs() < 1e-9 || (t.circle.yc - t.circle.r - 22.0).abs() < 1e-9));
}

#[test]
fn the_safety_overview_holds_every_circle() {
    let g = one_soil(Soil::new("soil", 20.0, 20.0, Strength::mohr_coulomb(3.0, 19.6)), &ACADS);
    let stage = Stage::new(&g);
    // some of these circles lie above the ground or reach the sides
    let grid = BishopGrid { xc: range(15.0, 45.0, 7), yc: range(30.0, 60.0, 7), tangent: range(15.0, 35.0, 5), move_grid: false };
    let r = bishop_search(&stage, &grid, &width(1.0)).unwrap();
    assert_eq!(r.trials.len(), 7 * 7 * 5);
    let computed: Vec<f64> = r.trials.iter().filter_map(|t| t.outcome.ok()).collect();
    let rejected = r.trials.len() - computed.len();
    assert!(computed.len() > 20 && rejected > 20, "{} computed, {rejected} rejected", computed.len());
    // the best is the lowest of the overview
    assert_eq!(computed.iter().cloned().fold(f64::INFINITY, f64::min), r.best.fs);
    // every trial is the result of its own circle
    for t in r.trials.iter().step_by(11) {
        match (t.outcome, bishop(&stage, t.circle, &width(1.0))) {
            (Ok(fs), Ok(one)) => assert_eq!(fs, one.fs),
            (Err(why), Err(Error::Rejected(one))) => assert_eq!(why, one),
            // a tangent line above the centre has no circle
            (Err(Reject::NoSoil), Err(Error::InvalidInput(_))) => assert!(t.circle.r <= 0.0),
            other => panic!("{other:?}"),
        }
    }
    // in a fixed order, and the same on a second run
    assert!(r.trials.windows(2).all(|w| (w[0].circle.xc, w[0].circle.yc) <= (w[1].circle.xc, w[1].circle.yc)));
    assert_eq!(bishop_search(&stage, &grid, &width(1.0)).unwrap(), r);
    // every circle here slides to the left: asking for the right leaves none
    let right = bishop_search(&stage, &grid, &Settings { direction: Direction::Right, ..width(1.0) });
    assert!(matches!(right, Err(Error::InvalidInput(ref msg)) if msg.contains("slides the other way")), "{right:?}");
}

#[test]
fn a_search_without_a_circle_says_why() {
    let g = one_soil(Soil::new("soil", 20.0, 20.0, Strength::mohr_coulomb(3.0, 19.6)), &ACADS);
    let grid = BishopGrid { xc: range(30.0, 40.0, 3), yc: range(80.0, 90.0, 3), tangent: range(40.0, 45.0, 2), move_grid: true };
    match bishop_search(&Stage::new(&g), &grid, &Settings::default()) {
        Err(Error::InvalidInput(msg)) => {
            assert!(msg.contains("no slip circle that can be computed") && msg.contains("does not pass below the surface"), "{msg}")
        }
        other => panic!("{other:?}"),
    }
}
