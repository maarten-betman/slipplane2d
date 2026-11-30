//! Tier 1 water checks of `docs/requirements.md`: heads between reference
//! lines by hand, a field on verticals by hand, and free water against
//! Archimedes: the water pressure all around a body adds up to the weight
//! of the water it displaces.

use slipplane2d::{slices, Error, Field, Geometry, Polygon, Polyline, ReferenceLine, SlipPlane, Soil, Water, GAMMA_W, Strength};

fn soil(name: &str, gamma_unsat: f64, gamma_sat: f64) -> Soil {
    Soil::new(name, gamma_unsat, gamma_sat, Strength::su(10.0))
}

fn line(points: &[(f64, f64)]) -> Polyline {
    Polyline::new("line", points).unwrap()
}

fn flat(y: f64) -> Polyline {
    line(&[(0.0, y), (50.0, y)])
}

/// 4 m of clay on 6 m of sand, 50 m wide, surface at +10.
fn two_layers() -> Geometry {
    Geometry::new(
        vec![soil("clay", 14.0, 16.0), soil("sand", 17.0, 20.0)],
        vec![
            Polygon::new(0, &[(0.0, 6.0), (50.0, 6.0), (50.0, 10.0), (0.0, 10.0)]),
            Polygon::new(1, &[(0.0, 0.0), (50.0, 0.0), (50.0, 6.0), (0.0, 6.0)]),
        ],
    )
    .unwrap()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-10 * b.abs().max(1.0)
}

#[test]
fn hydrostatic_below_the_phreatic_line_and_zero_above() {
    let w = Water::new(line(&[(0.0, 8.0), (50.0, 6.0)]));
    // level 7 at x = 25
    assert!(close(w.pressure_from_heads(25.0, 3.0).unwrap(), GAMMA_W * 4.0));
    assert_eq!(w.pressure_from_heads(25.0, 7.0).unwrap(), 0.0);
    assert_eq!(w.pressure_from_heads(25.0, 9.0).unwrap(), 0.0);
    // with suction the line goes on above the phreatic level
    let w = w.with_suction(true);
    assert!(close(w.pressure_from_heads(25.0, 9.0).unwrap(), -GAMMA_W * 2.0));
}

#[test]
fn head_between_two_reference_lines() {
    // hydrostatic down to +5, a head of +11 from +2 down
    let w = Water::new(flat(8.0))
        .with_reference_lines(vec![ReferenceLine::new(flat(5.0), flat(8.0)), ReferenceLine::new(flat(2.0), flat(11.0))])
        .unwrap();
    let u = |y: f64| w.pressure_from_heads(20.0, y).unwrap();
    assert!(close(u(6.5), GAMMA_W * 1.5), "hydrostatic above the first line");
    assert!(close(u(5.0), GAMMA_W * 3.0));
    assert!(close(u(3.5), GAMMA_W * (9.5 - 3.5)), "half way: head 9.5");
    assert!(close(u(2.75), GAMMA_W * (10.25 - 2.75)));
    assert!(close(u(2.0), GAMMA_W * 9.0));
    assert!(close(u(1.0), GAMMA_W * 10.0), "constant head below the last line");
}

#[test]
fn head_between_the_phreatic_line_and_the_first_reference_line() {
    // a head of +7 in the sand under the clay: less than hydrostatic in between
    let g = two_layers();
    let w = Water::new(flat(9.0)).with_reference_lines(vec![ReferenceLine::new(flat(6.0), flat(7.0))]).unwrap();
    // one third down: head 9 - 2/3
    assert!(close(w.pore_pressure(&g, 10.0, 8.0).unwrap(), GAMMA_W * (9.0 - 2.0 / 3.0 - 8.0)));
    assert!(close(w.pore_pressure(&g, 10.0, 6.0).unwrap(), GAMMA_W * 1.0));
    assert!(close(w.pore_pressure(&g, 10.0, 3.0).unwrap(), GAMMA_W * 4.0));
}

#[test]
fn a_head_below_the_point_gives_no_pressure_unless_suction_is_on() {
    let w = Water::new(flat(9.0)).with_reference_lines(vec![ReferenceLine::new(flat(6.0), flat(4.0))]).unwrap();
    // one third down the head is 9 - 5/3, below the point at +8
    assert_eq!(w.pressure_from_heads(10.0, 8.0).unwrap(), 0.0);
    assert_eq!(w.pressure_from_heads(10.0, 5.0).unwrap(), 0.0);
    assert!(close(w.pressure_from_heads(10.0, 3.0).unwrap(), GAMMA_W * 1.0));
    let w = w.with_suction(true);
    assert!(close(w.pressure_from_heads(10.0, 8.0).unwrap(), GAMMA_W * (9.0 - 5.0 / 3.0 - 8.0)));
    assert!(close(w.pressure_from_heads(10.0, 5.0).unwrap(), -GAMMA_W * 1.0));
}

#[test]
fn a_reference_line_may_have_a_different_head_on_each_side() {
    let r = ReferenceLine { line: flat(5.0), head_above: flat(8.0), head_below: flat(6.0) };
    let w = Water::new(flat(8.0)).with_reference_lines(vec![r]).unwrap();
    assert!(close(w.pressure_from_heads(20.0, 5.0).unwrap(), GAMMA_W * 3.0));
    assert!(close(w.pressure_from_heads(20.0, 5.0 - 1e-12).unwrap(), GAMMA_W * 1.0));
    assert!(close(w.pressure_from_heads(20.0, 1.0).unwrap(), GAMMA_W * 5.0));
}

#[test]
fn sloping_lines_and_heads_are_taken_at_the_x_of_the_point() {
    // at x = 30: phreatic 7.4, reference line at 3.5 with head 9.0
    let w = Water::new(line(&[(0.0, 8.0), (50.0, 7.0)]))
        .with_reference_lines(vec![ReferenceLine::new(line(&[(0.0, 5.0), (40.0, 3.0), (50.0, 3.0)]), line(&[(0.0, 6.0), (50.0, 11.0)]))])
        .unwrap();
    let head = 7.4 + (9.0 - 7.4) * (7.4 - 5.0) / (7.4 - 3.5);
    assert!(close(w.pressure_from_heads(30.0, 5.0).unwrap(), GAMMA_W * (head - 5.0)));
}

#[test]
fn a_reference_line_above_the_phreatic_level_is_not_used() {
    let w = Water::new(flat(4.0)).with_reference_lines(vec![ReferenceLine::new(flat(5.0), flat(20.0))]).unwrap();
    assert_eq!(w.pressure_from_heads(20.0, 4.5).unwrap(), 0.0);
    assert!(close(w.pressure_from_heads(20.0, 1.0).unwrap(), GAMMA_W * 3.0));
}

#[test]
fn field_on_verticals() {
    let f = Field::new("field", vec![0.0, 10.0], vec![vec![(10.0, 0.0), (0.0, 100.0)], vec![(10.0, 50.0), (6.0, 90.0), (0.0, 150.0)]])
        .unwrap();
    // first along the verticals (80 and 130), then in x
    assert!(close(f.value(2.5, 2.0).unwrap(), 80.0 + 0.25 * 50.0));
    assert!(close(f.value(5.0, 8.0).unwrap(), 0.5 * (20.0 + 70.0)));
    // on a vertical and at its ends
    assert_eq!(f.value(0.0, 10.0), Some(0.0));
    assert_eq!(f.value(10.0, 0.0), Some(150.0));
    assert!(close(f.value(10.0, 3.0).unwrap(), 120.0));
    // nothing outside
    assert_eq!(f.value(-0.1, 5.0), None);
    assert_eq!(f.value(10.1, 5.0), None);
    assert_eq!(f.value(5.0, 10.1), None);
    assert_eq!(f.value(5.0, -0.1), None);
    assert_eq!(f.value(f64::NAN, 5.0), None);
    // a single vertical gives values at its own x only
    let one = Field::new("field", vec![3.0], vec![vec![(1.0, 5.0), (0.0, 7.0)]]).unwrap();
    assert_eq!((one.value(3.0, 0.5), one.value(3.1, 0.5)), (Some(6.0), None));
}

/// A clamped field holds its end values above and below a vertical. The
/// verticals of a settled section end at different elevations: between
/// them the soil reaches higher than the lower of the two.
#[test]
fn a_clamped_field_holds_its_end_values() {
    let verticals = vec![vec![(10.0, 0.0), (0.0, 100.0)], vec![(8.0, 20.0), (2.0, 80.0)]];
    let plain = Field::new("field", vec![0.0, 10.0], verticals.clone()).unwrap();
    let f = Field::new("field", vec![0.0, 10.0], verticals).unwrap().clamped();
    // where both verticals have a value nothing changes
    for (x, y) in [(0.0, 10.0), (2.5, 5.0), (10.0, 2.0), (7.0, 8.0)] {
        assert_eq!(f.value(x, y), plain.value(x, y));
    }
    // y = 9: 10 on the first vertical, the top value 20 on the second
    assert_eq!(plain.value(5.0, 9.0), None);
    assert!(close(f.value(5.0, 9.0).unwrap(), 15.0));
    // y = 1: 90 and the lowest value 80
    assert!(close(f.value(2.5, 1.0).unwrap(), 87.5));
    assert_eq!(f.value(10.0, 30.0), Some(20.0));
    assert_eq!(f.value(0.0, -5.0), Some(100.0));
    // in x nothing is extrapolated
    assert_eq!(f.value(-0.1, 5.0), None);
    assert_eq!(f.value(10.1, 5.0), None);
    assert_eq!(f.value(5.0, f64::NAN), None);
}

#[test]
fn a_field_replaces_the_heads_inside_its_soils_only() {
    let g = two_layers();
    // the field covers the clay (soil 0) between x = 10 and x = 30
    let f = Field::new("field", vec![10.0, 30.0], vec![vec![(10.0, 5.0), (6.0, 45.0)], vec![(10.0, 5.0), (6.0, 85.0)]]).unwrap();
    let w = Water::new(flat(9.0)).with_field(f, vec![0]);
    assert!(close(w.pore_pressure(&g, 20.0, 8.0).unwrap(), 0.5 * (25.0 + 45.0)));
    // the sand keeps the pressure of the phreatic line
    assert!(close(w.pore_pressure(&g, 20.0, 3.0).unwrap(), GAMMA_W * 6.0));
    // clay outside the field: an error, not an extrapolation
    match w.pore_pressure(&g, 35.0, 8.0) {
        Err(Error::InvalidInput(msg)) => assert!(msg.contains("pore pressure field does not reach"), "{msg}"),
        other => panic!("{other:?}"),
    }
    // the slices take it at the middle of the base
    let plane = SlipPlane::circle(20.0, 13.0, 6.0).unwrap();
    for s in slices(&g, &plane, Some(&w), 0.5, &[]).unwrap() {
        assert_eq!(s.soil, 0);
        assert!(close(s.u, w.pore_pressure(&g, s.x_mid, s.base_mid).unwrap()));
    }
}

#[test]
fn free_water_on_level_ground() {
    let g = two_layers();
    let w = Water::new(flat(12.5));
    assert!(close(w.free_water_pressure(&g, 20.0).unwrap(), GAMMA_W * 2.5));
    assert_eq!(Water::new(flat(9.0)).free_water_pressure(&g, 20.0).unwrap(), 0.0);
    let plane = SlipPlane::circle(20.0, 13.0, 8.0).unwrap();
    for s in slices(&g, &plane, Some(&w), 1.0, &[]).unwrap() {
        // water column plus saturated soil column
        let soil_column = if s.base_mid >= 6.0 { 16.0 * (10.0 - s.base_mid) } else { 64.0 + 20.0 * (6.0 - s.base_mid) };
        assert!(close(s.sigma_v, GAMMA_W * 2.5 + soil_column));
        assert!(close(s.u, GAMMA_W * (12.5 - s.base_mid)));
        assert!(close(s.water_v, GAMMA_W * 2.5 * s.width));
        assert!(close(s.water_vx, s.water_v * s.x_mid));
        assert_eq!((s.water_h, s.water_hy), (0.0, 0.0));
    }
}

/// A 1:2 slope from (20, 0) up to (30, 5).
fn slope(gamma_unsat: f64, gamma_sat: f64) -> Geometry {
    Geometry::new(
        vec![soil("clay", gamma_unsat, gamma_sat)],
        vec![Polygon::new(0, &[(0.0, -10.0), (50.0, -10.0), (50.0, 5.0), (30.0, 5.0), (20.0, 0.0), (0.0, 0.0)])],
    )
    .unwrap()
}

/// A quay: the surface drops from +4 to 0 at x = 10.
fn quay(gamma_unsat: f64, gamma_sat: f64) -> Geometry {
    Geometry::new(
        vec![soil("clay", gamma_unsat, gamma_sat)],
        vec![Polygon::new(0, &[(0.0, -6.0), (20.0, -6.0), (20.0, 0.0), (10.0, 0.0), (10.0, 4.0), (0.0, 4.0)])],
    )
    .unwrap()
}

#[test]
fn free_water_on_a_slope_by_hand() {
    // water at +2: the slope is under water up to x = 24
    let g = slope(15.0, 17.0);
    let w = Water::new(flat(2.0));
    let plane = SlipPlane::circle(22.0, 9.0, 13.0).unwrap();
    let s = slices(&g, &plane, Some(&w), 100.0, &[]).unwrap();
    assert!(s.iter().any(|s| (s.x_right - 24.0).abs() < 1e-9), "boundary where the water meets the slope");
    // the slice from the toe (20, 0) to the water line (24, 2): a triangle of pressure
    let on_slope = s.iter().find(|s| (s.x_left - 20.0).abs() < 1e-9).unwrap();
    assert!(close(on_slope.water_v, GAMMA_W * 0.5 * 2.0 * 4.0));
    assert!(close(on_slope.water_h, GAMMA_W * 0.5 * 2.0 * 2.0), "towards +x, into the slope");
    // the resultant acts at one third from the toe
    assert!(close(on_slope.water_vx / on_slope.water_v, 20.0 + 4.0 / 3.0));
    assert!(close(on_slope.water_hy / on_slope.water_h, 2.0 / 3.0));
    // dry above the water line
    assert!(s.iter().filter(|s| s.x_left >= 24.0 - 1e-9).all(|s| s.water_v == 0.0 && s.water_h == 0.0));
}

/// Vertical and horizontal sum of the water pressure all around the body:
/// free water on top, pore pressure on the base.
fn water_resultant(g: &Geometry, plane: &SlipPlane, w: &Water, width: f64) -> (f64, f64) {
    let s = slices(g, plane, Some(w), width, &[]).unwrap();
    let up: f64 = s.iter().map(|s| s.u * s.base_length * s.alpha.cos() - s.water_v).sum();
    let right: f64 = s.iter().map(|s| s.water_h - s.u * s.base_length * s.alpha.sin()).sum();
    (up, right)
}

/// Area of the body below a level phreatic line: the difference between
/// the weights with unit weights (1, 2) and (1, 1).
fn wet_area(make: fn(f64, f64) -> Geometry, plane: &SlipPlane, w: &Water, width: f64) -> f64 {
    let weight = |g: Geometry| slices(&g, plane, Some(w), width, &[]).unwrap().iter().map(|s| s.weight).sum::<f64>();
    weight(make(1.0, 2.0)) - weight(make(1.0, 1.0))
}

#[test]
fn archimedes_on_a_slope() {
    let plane = SlipPlane::circle(22.0, 9.0, 13.0).unwrap();
    // water above the crest, half way up the slope, and below the toe
    for level in [7.0, 2.0, -1.0] {
        let w = Water::new(flat(level));
        for width in [100.0, 0.7] {
            let (up, right) = water_resultant(&slope(15.0, 17.0), &plane, &w, width);
            let buoyancy = GAMMA_W * wet_area(slope, &plane, &w, width);
            assert!(buoyancy > 100.0);
            assert!((up - buoyancy).abs() < 1e-9 * buoyancy, "level {level}: {up} against {buoyancy}");
            assert!(right.abs() < 1e-9 * buoyancy, "level {level}: horizontal {right}");
        }
    }
}

#[test]
fn archimedes_with_a_vertical_step_under_water() {
    // one circle passes under the quay wall, one comes out through its face
    for (plane, levels) in [
        (SlipPlane::circle(11.0, 6.0, 8.0).unwrap(), [3.0, 5.0, 0.5]),
        (SlipPlane::circle(6.5, 7.0, 5.0).unwrap(), [3.8, 5.0, 3.5]),
    ] {
        for level in levels {
            let w = Water::new(line(&[(0.0, level), (20.0, level)]));
            let (up, right) = water_resultant(&quay(15.0, 17.0), &plane, &w, 0.4);
            let buoyancy = GAMMA_W * wet_area(quay, &plane, &w, 0.4);
            assert!(buoyancy > 0.1, "level {level}: {buoyancy}");
            assert!((up - buoyancy).abs() < 1e-9 * buoyancy.max(1.0), "level {level}: {up} against {buoyancy}");
            assert!(right.abs() < 1e-9 * buoyancy.max(1.0), "level {level}: horizontal {right}");
        }
    }
}
