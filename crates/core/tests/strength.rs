//! Tier 1 strength checks of `docs/requirements.md`: every model against
//! its formula written out by hand, at the bases of the slices of a
//! V-shaped slip plane in level ground.

use slipplane2d::{
    base_strength, slices, BaseStrength, Error, Field, Geometry, Model, Polygon, Polyline, ReferenceLine, Slice, SlipPlane,
    Soil, State, StateKind, StateLine, StatePoint, Strength, Water, GAMMA_W,
};

const GAMMA_UNSAT: f64 = 14.0;
const GAMMA_SAT: f64 = 16.0;
const LEVEL: f64 = 8.5;

/// One soil, 40 m wide, from 0 to +10.
fn ground(strength: Strength, above: Option<Strength>) -> Geometry {
    let mut soil = Soil::new("clay", GAMMA_UNSAT, GAMMA_SAT, strength);
    soil.strength_above = above;
    Geometry::new(vec![soil], vec![Polygon::new(0, &[(0.0, 0.0), (40.0, 0.0), (40.0, 10.0), (0.0, 10.0)])]).unwrap()
}

fn water() -> Water {
    Water::new(Polyline::new("phreatic", &[(0.0, LEVEL), (40.0, LEVEL)]).unwrap())
}

/// Strength at the base of every slice of a V down to +2.
fn along_v(g: &Geometry, w: Option<&Water>, state: Option<&State>) -> Vec<(Slice, BaseStrength)> {
    let plane = SlipPlane::polyline(&[(5.0, 10.0), (20.0, 2.0), (35.0, 10.0)]).unwrap();
    let s = slices(g, &plane, w, 1.0, &[]).unwrap();
    assert!(s.len() >= 30);
    s.into_iter().map(|s| (s.clone(), base_strength(g, w, state, &s).unwrap())).collect()
}

/// Effective vertical stress at elevation y by hand, with the water at LEVEL.
fn sigma_v_eff(y: f64) -> f64 {
    if y >= LEVEL {
        GAMMA_UNSAT * (10.0 - y)
    } else {
        GAMMA_UNSAT * (10.0 - LEVEL) + (GAMMA_SAT - GAMMA_W) * (LEVEL - y)
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-10 * b.abs().max(1.0)
}

fn undrained(b: &BaseStrength, model: Model) {
    assert!(b.undrained && b.tan_phi == 0.0);
    assert_eq!(b.model, model);
}

#[test]
fn shansep_normally_consolidated() {
    let g = ground(Strength::Shansep { s: 0.25, m: 0.8 }, None);
    let w = water();
    for (s, b) in along_v(&g, Some(&w), None) {
        let sv = sigma_v_eff(s.base_mid);
        undrained(&b, Model::Shansep);
        assert!(close(b.sigma_v_eff, sv));
        assert!(close(b.sigma_y.unwrap(), sv));
        assert!(close(b.c, 0.25 * sv), "su at y = {}", s.base_mid);
    }
}

#[test]
fn shansep_with_a_pop() {
    let g = ground(Strength::Shansep { s: 0.25, m: 0.8 }, None);
    let w = water();
    let state = State::new(&g, StateKind::Pop, &[StatePoint { x: 3.0, y: 1.0, value: 20.0 }], vec![]).unwrap();
    for (s, b) in along_v(&g, Some(&w), Some(&state)) {
        let sv = sigma_v_eff(s.base_mid);
        let hand = 0.25 * sv * ((sv + 20.0) / sv).powf(0.8);
        assert!(close(b.sigma_y.unwrap(), sv + 20.0));
        assert!(close(b.c, hand), "su at y = {}: {} against {hand}", s.base_mid, b.c);
    }
}

#[test]
fn shansep_with_an_ocr() {
    let g = ground(Strength::Shansep { s: 0.3, m: 0.9 }, None);
    let w = water();
    let state = State::new(&g, StateKind::Ocr, &[StatePoint { x: 3.0, y: 1.0, value: 1.6 }], vec![]).unwrap();
    for (s, b) in along_v(&g, Some(&w), Some(&state)) {
        assert!(close(b.c, 0.3 * sigma_v_eff(s.base_mid) * 1.6f64.powf(0.9)));
    }
}

#[test]
fn shansep_with_a_yield_stress() {
    let g = ground(Strength::Shansep { s: 0.25, m: 0.8 }, None);
    let w = water();
    // 40 kPa is below the effective stress at the deepest bases: raised there
    let state = State::new(&g, StateKind::YieldStress, &[StatePoint { x: 3.0, y: 1.0, value: 40.0 }], vec![]).unwrap();
    let all = along_v(&g, Some(&w), Some(&state));
    assert!(all.iter().any(|(s, _)| sigma_v_eff(s.base_mid) > 40.0));
    for (s, b) in all {
        let sv = sigma_v_eff(s.base_mid);
        let sy = sv.max(40.0);
        assert!(close(b.sigma_y.unwrap(), sy));
        assert!(close(b.c, 0.25 * sv * (sy / sv).powf(0.8)));
    }
}

#[test]
fn state_lines_are_interpolated_along_the_vertical() {
    let g = ground(Strength::Shansep { s: 0.25, m: 0.8 }, None);
    let w = water();
    let line = |p: &[(f64, f64)]| Polyline::new("line", p).unwrap();
    // POP 30 to 10 along a line at +8, POP 5 along a line at +4; both end at x = 30
    let lines = vec![
        StateLine::new(line(&[(0.0, 8.0), (30.0, 8.0)]), line(&[(0.0, 30.0), (30.0, 10.0)])),
        StateLine::new(line(&[(0.0, 4.0), (30.0, 4.0)]), line(&[(0.0, 5.0), (30.0, 5.0)])),
    ];
    let state = State::new(&g, StateKind::Pop, &[], lines).unwrap();
    let (mut between, mut outside) = (0, 0);
    for (s, b) in along_v(&g, Some(&w), Some(&state)) {
        let (x, y) = (s.x_mid, s.base_mid);
        let sv = sigma_v_eff(y);
        let pop = if x <= 30.0 && (4.0..=8.0).contains(&y) {
            between += 1;
            let top = 30.0 - 20.0 * x / 30.0;
            top + (5.0 - top) * (8.0 - y) / 4.0
        } else {
            // above the upper line, below the lower one, or past their ends: no value
            outside += 1;
            0.0
        };
        assert!(close(b.sigma_y.unwrap(), sv + pop), "x = {x}, y = {y}");
    }
    assert!(between > 5 && outside > 5);
}

#[test]
fn a_state_line_can_jump_and_an_extended_state_holds_its_outer_values() {
    let g = ground(Strength::Shansep { s: 0.25, m: 0.8 }, None);
    let w = water();
    let line = |p: &[(f64, f64)]| Polyline::new("line", p).unwrap();
    let flat = |v: f64| line(&[(0.0, v), (30.0, v)]);
    // at +8: POP 10 on and above the line, 20 below it; at +4: 20 on the line, 2 below it
    let lines = || {
        vec![
            StateLine { line: flat(8.0), value: flat(10.0), value_below: Some(flat(20.0)) },
            StateLine { line: flat(4.0), value: flat(14.0), value_below: Some(flat(2.0)) },
        ]
    };
    for extend in [false, true] {
        let state = State::new(&g, StateKind::Pop, &[], lines()).unwrap().extended(extend);
        let (mut above, mut between, mut below) = (0, 0, 0);
        for (s, b) in along_v(&g, Some(&w), Some(&state)) {
            let (x, y) = (s.x_mid, s.base_mid);
            let pop = if x > 30.0 {
                0.0
            } else if y > 8.0 {
                above += 1;
                if extend { 10.0 } else { 0.0 }
            } else if y >= 4.0 {
                between += 1;
                // from 20 just below the upper line to 14 on the lower one
                if y == 8.0 { 10.0 } else { 20.0 + (14.0 - 20.0) * (8.0 - y) / 4.0 }
            } else {
                below += 1;
                if extend { 2.0 } else { 0.0 }
            };
            assert!(close(b.sigma_y.unwrap(), sigma_v_eff(y) + pop), "extend = {extend}, x = {x}, y = {y}");
        }
        assert!(above > 2 && between > 5 && below > 5, "{above} {between} {below}");
    }
}

#[test]
fn a_state_point_can_have_a_kind_of_its_own() {
    // two polygons side by side: POP in the left one, a yield stress in the right one
    let clay = Soil::new("clay", GAMMA_UNSAT, GAMMA_SAT, Strength::Shansep { s: 0.25, m: 0.8 });
    let g = Geometry::new(
        vec![clay],
        vec![Polygon::new(0, &[(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (0.0, 10.0)]), Polygon::new(0, &[(20.0, 0.0), (40.0, 0.0), (40.0, 10.0), (20.0, 10.0)])],
    )
    .unwrap();
    let w = water();
    let state = State::new(&g, StateKind::Pop, &[StatePoint { x: 5.0, y: 5.0, value: 12.0 }], vec![])
        .unwrap()
        .with_point(&g, 1, StatePoint { x: 30.0, y: 5.0, value: 60.0 }, StateKind::YieldStress)
        .unwrap();
    let (mut left, mut right) = (0, 0);
    for (s, b) in along_v(&g, Some(&w), Some(&state)) {
        let sv = sigma_v_eff(s.base_mid);
        let expected = if s.x_mid < 20.0 {
            left += 1;
            sv + 12.0
        } else {
            right += 1;
            sv.max(60.0)
        };
        assert!(close(b.sigma_y.unwrap(), expected), "x = {}, y = {}", s.x_mid, s.base_mid);
    }
    assert!(left > 5 && right > 5);
    // the rules of a state point hold for it too
    let twice = state.clone().with_point(&g, 1, StatePoint { x: 35.0, y: 2.0, value: 80.0 }, StateKind::YieldStress);
    assert!(matches!(twice, Err(Error::InvalidInput(m)) if m.contains("has a state point already")));
    let ocr = state.with_point(&g, 1, StatePoint { x: 35.0, y: 20.0, value: 2.0 }, StateKind::Ocr);
    assert!(matches!(ocr, Err(Error::InvalidInput(m)) if m.contains("is not in the soil")));
}

#[test]
fn mohr_coulomb_classic_and_with_dilatancy() {
    let (c, phi) = (5.0, 30.0f64);
    let cases = [
        // psi = phi is the classic criterion
        (None, c, phi.to_radians().tan()),
        (Some(30.0), c, phi.to_radians().tan()),
        // psi = 0: c cos(phi) and sin(phi)
        (Some(0.0), c * 0.75f64.sqrt(), 0.5),
        // psi = 15 degrees, equation 6.1 of the D-Stability manual
        (
            Some(15.0),
            c * 15f64.to_radians().cos() * 0.75f64.sqrt() / (1.0 - 15f64.to_radians().sin() * 0.5),
            15f64.to_radians().cos() * 0.5 / (1.0 - 15f64.to_radians().sin() * 0.5),
        ),
    ];
    for (psi, c_hand, tan_hand) in cases {
        let g = ground(Strength::MohrCoulomb { c, phi, psi }, None);
        for (_, b) in along_v(&g, Some(&water()), None) {
            assert!(!b.undrained && b.model == Model::MohrCoulomb && b.sigma_y.is_none());
            assert!(close(b.c, c_hand) && close(b.tan_phi, tan_hand), "psi = {psi:?}: {} and {}", b.c, b.tan_phi);
        }
    }
}

#[test]
fn su_table() {
    let table = vec![(10.0, 8.0), (50.0, 20.0), (100.0, 25.0)];
    let hand = |sigma: f64| {
        if sigma <= 10.0 {
            0.8 * sigma // through the origin
        } else if sigma <= 50.0 {
            8.0 + 0.3 * (sigma - 10.0)
        } else if sigma <= 100.0 {
            20.0 + 0.1 * (sigma - 50.0)
        } else {
            25.0 // constant beyond the last point
        }
    };
    // without a state: the table at the effective vertical stress, for any m
    for m in [1.0, 0.7] {
        let g = ground(Strength::SuTable { table: table.clone(), m }, None);
        // heavier than water by 100 kN/m3 would be needed to pass 100 kPa; use no water and a deep V
        let all = along_v(&g, None, None);
        assert!(all.iter().any(|(_, b)| b.sigma_v_eff < 10.0) && all.iter().any(|(_, b)| b.sigma_v_eff > 100.0));
        for (s, b) in all {
            let sv = GAMMA_UNSAT * (10.0 - s.base_mid);
            undrained(&b, Model::SuTable);
            assert!(close(b.c, hand(sv)), "sigma = {sv}");
        }
    }
    // with a POP: the table at the yield stress, scaled over m (equation 6.18)
    let g = ground(Strength::SuTable { table: table.clone(), m: 0.7 }, None);
    let state = State::new(&g, StateKind::Pop, &[StatePoint { x: 3.0, y: 1.0, value: 15.0 }], vec![]).unwrap();
    for (s, b) in along_v(&g, None, Some(&state)) {
        let sv = GAMMA_UNSAT * (10.0 - s.base_mid);
        assert!(close(b.c, hand(sv + 15.0) * (sv / (sv + 15.0)).powf(0.3)));
    }
    // a table that starts at zero stress keeps its first value
    let g = ground(Strength::SuTable { table: vec![(0.0, 5.0), (200.0, 45.0)], m: 1.0 }, None);
    for (s, b) in along_v(&g, None, None) {
        assert!(close(b.c, 5.0 + 0.2 * GAMMA_UNSAT * (10.0 - s.base_mid)));
    }
}

#[test]
fn su_given_directly() {
    let g = ground(Strength::su(12.0), None);
    for (_, b) in along_v(&g, Some(&water()), None) {
        undrained(&b, Model::Su);
        assert_eq!(b.c, 12.0);
    }
    // 4 kPa at +9, 1.5 kPa/m more below it, and never negative above it
    let g = ground(Strength::Su { su: 4.0, y_ref: 9.0, increase: 1.5 }, None);
    for (s, b) in along_v(&g, Some(&water()), None) {
        assert!(close(b.c, 4.0 + 1.5 * (9.0 - s.base_mid)));
    }
    let g = ground(Strength::Su { su: 1.0, y_ref: 5.0, increase: 1.0 }, None);
    for (s, b) in along_v(&g, Some(&water()), None) {
        assert!(close(b.c, (1.0 + 5.0 - s.base_mid).max(0.0)));
    }
}

#[test]
fn another_model_above_the_phreatic_line() {
    let g = ground(Strength::Shansep { s: 0.25, m: 0.8 }, Some(Strength::mohr_coulomb(2.0, 25.0)));
    let w = water();
    let all = along_v(&g, Some(&w), None);
    assert!(all.iter().any(|(s, _)| s.base_mid > LEVEL));
    for (s, b) in all {
        assert_eq!(b.model, if s.base_mid >= LEVEL { Model::MohrCoulomb } else { Model::Shansep }, "y = {}", s.base_mid);
    }
    // without water everything is above
    assert!(along_v(&g, None, None).iter().all(|(_, b)| b.model == Model::MohrCoulomb));
}

#[test]
fn no_undrained_strength_without_effective_stress() {
    // a head of +30 from +6 down lifts the soil: negative effective stress
    let line = |y: f64| Polyline::new("line", &[(0.0, y), (40.0, y)]).unwrap();
    let w = water().with_reference_lines(vec![ReferenceLine::new(line(6.0), line(30.0))]).unwrap();
    let g = ground(Strength::Shansep { s: 0.25, m: 0.8 }, None);
    let state = State::new(&g, StateKind::Pop, &[StatePoint { x: 3.0, y: 1.0, value: 20.0 }], vec![]).unwrap();
    let all = along_v(&g, Some(&w), Some(&state));
    let lifted: Vec<_> = all.iter().filter(|(_, b)| b.sigma_v_eff < 0.0).collect();
    assert!(lifted.len() > 5);
    assert!(lifted.iter().all(|(_, b)| b.c == 0.0));
    // the Su table goes to its value at zero stress
    let g = ground(Strength::SuTable { table: vec![(0.0, 3.0), (100.0, 25.0)], m: 0.8 }, None);
    for (_, b) in along_v(&g, Some(&w), None).iter().filter(|(_, b)| b.sigma_v_eff < 0.0) {
        assert_eq!(b.c, 3.0);
    }
}

#[test]
fn strength_and_yield_stress_from_fields() {
    let w = water();
    let field = |top: f64, bottom: f64| Field::new("field", vec![0.0, 40.0], vec![vec![(10.0, top), (0.0, bottom)]; 2]).unwrap();
    // su from a field replaces the undrained model
    let g = ground(Strength::Shansep { s: 0.25, m: 0.8 }, Some(Strength::mohr_coulomb(2.0, 25.0)));
    let state = State::none(&g).with_su_field(field(5.0, 25.0), vec![0]);
    for (s, b) in along_v(&g, Some(&w), Some(&state)) {
        if s.base_mid >= LEVEL {
            // drained above the water: the field is not used
            assert_eq!(b.model, Model::MohrCoulomb);
        } else {
            undrained(&b, Model::SuField);
            assert!(close(b.c, 5.0 + 2.0 * (10.0 - s.base_mid)));
        }
    }
    // a field for another soil changes nothing
    let other = State::none(&g).with_su_field(field(5.0, 25.0), vec![7]);
    assert!(along_v(&g, Some(&w), Some(&other)).iter().all(|(_, b)| b.model != Model::SuField));
    // yield stress from a field, never below the effective stress
    let g = ground(Strength::Shansep { s: 0.25, m: 0.8 }, None);
    let state = State::none(&g).with_yield_field(field(40.0, 40.0), vec![0]);
    for (s, b) in along_v(&g, Some(&w), Some(&state)) {
        let sv = sigma_v_eff(s.base_mid);
        assert!(close(b.sigma_y.unwrap(), sv.max(40.0)));
        assert!(close(b.c, 0.25 * sv * (sv.max(40.0) / sv).powf(0.8)));
    }
    // a field that does not reach a point it should cover is an error
    let short = Field::new("field", vec![0.0, 40.0], vec![vec![(10.0, 5.0), (6.0, 25.0)]; 2]).unwrap();
    for state in [State::none(&g).with_su_field(short.clone(), vec![0]), State::none(&g).with_yield_field(short, vec![0])] {
        let plane = SlipPlane::polyline(&[(5.0, 10.0), (20.0, 2.0), (35.0, 10.0)]).unwrap();
        let s = slices(&g, &plane, Some(&w), 1.0, &[]).unwrap();
        let deep = s.iter().find(|s| s.base_mid < 5.0).unwrap();
        match base_strength(&g, Some(&w), Some(&state), deep) {
            Err(Error::InvalidInput(msg)) => assert!(msg.contains("field does not reach"), "{msg}"),
            other => panic!("{other:?}"),
        }
    }
}
