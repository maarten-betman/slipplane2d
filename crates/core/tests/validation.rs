//! One test per validation rule, and per reason to reject a slip plane.

use slipplane2d::{slices, sliding_range, Error, Geometry, Layer, Polygon, Polyline, Reject, SlipPlane, Soil, Water, Strength};

fn soil(name: &str) -> Soil {
    Soil::new(name, 15.0, 17.0, Strength::su(10.0))
}

const SQUARE: [(f64, f64); 4] = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];

/// The message of the `InvalidInput` that `Geometry::new` must return.
fn refused(soils: Vec<Soil>, polygons: Vec<Polygon>) -> String {
    invalid(Geometry::new(soils, polygons))
}

fn invalid<T: std::fmt::Debug>(r: Result<T, Error>) -> String {
    match r {
        Err(Error::InvalidInput(msg)) => msg,
        other => panic!("expected InvalidInput, got {other:?}"),
    }
}

fn one(points: &[(f64, f64)]) -> String {
    refused(vec![soil("clay")], vec![Polygon::new(0, points)])
}

fn block() -> Geometry {
    Geometry::new(vec![soil("clay")], vec![Polygon::new(0, &[(0.0, 0.0), (40.0, 0.0), (40.0, 10.0), (0.0, 10.0)])]).unwrap()
}

#[test]
fn no_soils() {
    assert!(refused(vec![], vec![Polygon::new(0, &SQUARE)]).contains("no soils"));
}

#[test]
fn soil_without_a_name() {
    assert!(refused(vec![soil(" ")], vec![Polygon::new(0, &SQUARE)]).contains("no name"));
}

#[test]
fn soil_given_twice() {
    assert!(refused(vec![soil("clay"), soil("clay")], vec![Polygon::new(0, &SQUARE)]).contains("given twice"));
}

#[test]
fn unit_weights_must_be_positive() {
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let s = Soil { gamma_unsat: bad, ..soil("clay") };
        assert!(refused(vec![s], vec![Polygon::new(0, &SQUARE)]).contains("gamma_unsat"));
        let s = Soil { gamma_sat: bad, ..soil("clay") };
        assert!(refused(vec![s], vec![Polygon::new(0, &SQUARE)]).contains("gamma_sat"));
    }
}

#[test]
fn no_polygons() {
    assert!(refused(vec![soil("clay")], vec![]).contains("no polygons"));
}

#[test]
fn polygon_with_a_soil_that_does_not_exist() {
    assert!(refused(vec![soil("clay")], vec![Polygon::new(1, &SQUARE)]).contains("soil index 1"));
}

#[test]
fn polygon_with_fewer_than_three_points() {
    assert!(one(&[(0.0, 0.0), (10.0, 0.0)]).contains("at least 3 points"));
    // the closing point does not count
    assert!(one(&[(0.0, 0.0), (10.0, 0.0), (0.0, 0.0)]).contains("at least 3 points"));
}

#[test]
fn polygon_with_a_point_that_is_not_finite() {
    assert!(one(&[(0.0, 0.0), (10.0, f64::NAN), (10.0, 10.0)]).contains("not finite"));
    assert!(one(&[(0.0, 0.0), (f64::INFINITY, 0.0), (10.0, 10.0)]).contains("not finite"));
}

#[test]
fn polygon_with_a_repeated_point() {
    assert!(one(&[(0.0, 0.0), (10.0, 0.0), (10.0, 0.0), (10.0, 10.0)]).contains("same point"));
}

#[test]
fn polygon_without_area() {
    // smaller than the tolerances can tell apart
    assert!(one(&[(0.0, 0.0), (1e-4, 0.0), (0.0, 1e-8)]).contains("no area"));
    // three points on a line are caught earlier, as an edge that runs back
    assert!(one(&[(0.0, 0.0), (5.0, 0.0), (10.0, 0.0)]).contains("run back"));
}

#[test]
fn polygon_that_crosses_itself() {
    // a bow tie
    assert!(one(&[(0.0, 0.0), (10.0, 10.0), (10.0, 0.0), (0.0, 10.0)]).contains("crosses or touches itself"));
    // a vertex on another edge
    assert!(one(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (5.0, 0.0), (0.0, 10.0)]).contains("crosses or touches itself"));
}

#[test]
fn polygon_with_an_edge_that_runs_back() {
    assert!(one(&[(0.0, 0.0), (10.0, 0.0), (4.0, 0.0), (4.0, 10.0)]).contains("run back"));
}

#[test]
fn polygons_that_overlap() {
    let msg = refused(
        vec![soil("clay")],
        vec![Polygon::new(0, &SQUARE), Polygon::new(0, &[(5.0, 5.0), (15.0, 5.0), (15.0, 15.0), (5.0, 15.0)])],
    );
    assert!(msg.contains("overlap"), "{msg}");
    // one inside the other
    let msg = refused(
        vec![soil("clay")],
        vec![Polygon::new(0, &SQUARE), Polygon::new(0, &[(2.0, 2.0), (4.0, 2.0), (4.0, 4.0), (2.0, 4.0)])],
    );
    assert!(msg.contains("overlap"), "{msg}");
    // a wedge of 1 mm at one end
    let msg = refused(
        vec![soil("clay")],
        vec![
            Polygon::new(0, &[(0.0, 0.0), (10.0, 0.0), (10.0, 5.0), (0.0, 5.0)]),
            Polygon::new(0, &[(0.0, 5.0), (10.0, 4.999), (10.0, 10.0), (0.0, 10.0)]),
        ],
    );
    assert!(msg.contains("overlap"), "{msg}");
}

#[test]
fn gap_between_polygons() {
    // a layer is missing between y = 4 and y = 5
    let msg = refused(
        vec![soil("clay")],
        vec![
            Polygon::new(0, &[(0.0, 0.0), (10.0, 0.0), (10.0, 4.0), (0.0, 4.0)]),
            Polygon::new(0, &[(0.0, 5.0), (10.0, 5.0), (10.0, 10.0), (0.0, 10.0)]),
        ],
    );
    assert!(msg.contains("gap between polygons 0 and 1"), "{msg}");
    // nothing between x = 10 and x = 12
    let msg = refused(
        vec![soil("clay")],
        vec![Polygon::new(0, &SQUARE), Polygon::new(0, &[(12.0, 0.0), (20.0, 0.0), (20.0, 10.0), (12.0, 10.0)])],
    );
    assert!(msg.contains("no soil at x = 11"), "{msg}");
}

#[test]
fn surface_that_folds_back() {
    // an overhang: the surface is met three times by a vertical at x = 11
    let msg = one(&[(0.0, 0.0), (20.0, 0.0), (20.0, 4.0), (10.0, 4.0), (12.0, 8.0), (0.0, 8.0)]);
    assert!(msg.contains("folds back"), "{msg}");
}

#[test]
fn polyline_rules() {
    assert!(invalid(Polyline::new("phreatic", &[(0.0, 1.0)])).contains("at least 2 points"));
    assert!(invalid(Polyline::new("phreatic", &[(0.0, 1.0), (f64::NAN, 1.0)])).contains("not finite"));
    assert!(invalid(Polyline::new("phreatic", &[(0.0, 1.0), (0.0, 2.0)])).contains("x must increase"));
    assert!(invalid(Polyline::new("phreatic", &[(0.0, 1.0), (5.0, 2.0), (4.0, 2.0)])).contains("x must increase"));
    // the name is in the message
    assert!(invalid(Polyline::new("phreatic", &[])).starts_with("phreatic"));
    // no extrapolation
    let p = Polyline::new("phreatic", &[(0.0, 1.0), (10.0, 2.0)]).unwrap();
    assert_eq!((p.y_at(-0.1), p.y_at(10.1), p.y_at(5.0)), (None, None, Some(1.5)));
}

#[test]
fn layers_rules() {
    let surface = Polyline::new("surface", &[(0.0, 0.0), (10.0, 0.0)]).unwrap();
    let base = |y: f64| Polyline::new("base", &[(0.0, y), (10.0, y)]).unwrap();
    assert!(invalid(Geometry::from_layers(vec![soil("clay")], &surface, &[])).contains("no layers"));
    let msg = invalid(Geometry::from_layers(vec![soil("clay")], &surface, &[Layer { soil: 3, base: base(-1.0) }]));
    assert!(msg.contains("soil index 3"), "{msg}");
    // a base at or above the surface leaves no soil
    let msg = invalid(Geometry::from_layers(vec![soil("clay")], &surface, &[Layer { soil: 0, base: base(1.0) }]));
    assert!(msg.contains("pinched out"), "{msg}");
}

#[test]
fn slip_plane_rules() {
    assert!(invalid(SlipPlane::circle(0.0, 0.0, 0.0)).contains("radius"));
    assert!(invalid(SlipPlane::circle(0.0, 0.0, f64::NAN)).contains("radius"));
    assert!(invalid(SlipPlane::circle(f64::NAN, 0.0, 1.0)).contains("centre"));
    assert!(invalid(SlipPlane::polyline(&[(0.0, 0.0)])).contains("slip plane"));
}

#[test]
fn slice_width_must_be_positive() {
    let plane = SlipPlane::circle(20.0, 13.0, 5.0).unwrap();
    for bad in [0.0, -1.0, f64::NAN] {
        assert!(invalid(slices(&block(), &plane, None, bad, &[])).contains("slice width"));
    }
}

#[test]
fn phreatic_line_must_reach_over_the_slip_plane() {
    let plane = SlipPlane::circle(20.0, 13.0, 5.0).unwrap();
    let short = Polyline::new("phreatic", &[(0.0, 8.0), (20.0, 8.0)]).unwrap();
    assert!(invalid(slices(&block(), &plane, Some(&Water::new(short.clone())), 1.0, &[])).contains("phreatic line"));
    assert!(invalid(block().total_vertical_stress(30.0, 5.0, Some(&short))).contains("phreatic line"));
}

#[test]
fn stress_outside_the_model() {
    assert!(invalid(block().total_vertical_stress(-1.0, 5.0, None)).contains("outside the model"));
    assert!(invalid(block().total_vertical_stress(5.0, -1.0, None)).contains("below the base"));
    assert!(invalid(block().total_vertical_stress(f64::NAN, 5.0, None)).contains("outside the model"));
}

fn rejected(plane: &SlipPlane) -> Reject {
    let g = block();
    let by_slices = slices(&g, plane, None, 1.0, &[]);
    match sliding_range(&g, plane) {
        Err(Error::Rejected(why)) => {
            assert_eq!(by_slices, Err(Error::Rejected(why)));
            why
        }
        other => panic!("expected a rejection, got {other:?}"),
    }
}

#[test]
fn slip_plane_above_the_surface() {
    assert_eq!(rejected(&SlipPlane::circle(20.0, 20.0, 5.0).unwrap()), Reject::NoSoil);
    assert_eq!(rejected(&SlipPlane::circle(100.0, 13.0, 5.0).unwrap()), Reject::NoSoil);
    assert_eq!(rejected(&SlipPlane::polyline(&[(5.0, 11.0), (10.0, 12.0)]).unwrap()), Reject::NoSoil);
}

#[test]
fn slip_plane_through_a_side_of_the_model() {
    assert_eq!(rejected(&SlipPlane::circle(2.0, 13.0, 5.0).unwrap()), Reject::LeavesModel);
    assert_eq!(rejected(&SlipPlane::circle(38.0, 13.0, 5.0).unwrap()), Reject::LeavesModel);
}

#[test]
fn slip_plane_through_the_base_of_the_model() {
    assert_eq!(rejected(&SlipPlane::circle(20.0, 13.0, 14.0).unwrap()), Reject::LeavesModel);
    assert_eq!(rejected(&SlipPlane::polyline(&[(5.0, 10.0), (10.0, -1.0), (15.0, 10.0)]).unwrap()), Reject::LeavesModel);
    // touching the base is allowed
    assert!(sliding_range(&block(), &SlipPlane::circle(20.0, 13.0, 13.0).unwrap()).is_ok());
}

#[test]
fn a_circle_that_cuts_off_two_bodies() {
    // a ditch between x = 18 and x = 22, left of the middle of the circle
    let g = Geometry::new(
        vec![soil("clay")],
        vec![Polygon::new(
            0,
            &[(0.0, 0.0), (40.0, 0.0), (40.0, 10.0), (22.0, 10.0), (21.0, 6.0), (19.0, 6.0), (18.0, 10.0), (0.0, 10.0)],
        )],
    )
    .unwrap();
    // comes out in the ditch: two bodies, the one right of the ditch is the larger
    let plane = SlipPlane::circle(21.0, 16.0, 9.0).unwrap();
    let bodies = slipplane2d::sliding_bodies(&g, &plane).unwrap();
    assert_eq!(bodies.len(), 2);
    assert!(bodies[0].1 < 19.0 && bodies[1].0 > 19.0);
    let (a, b) = sliding_range(&g, &plane).unwrap();
    assert_eq!((a, b), bodies[1]);
    assert!((b - (21.0 + 45f64.sqrt())).abs() < 1e-9, "{a} to {b}");
    // a deeper circle passes under the ditch and is one body
    let (a, b) = sliding_range(&g, &SlipPlane::circle(21.0, 16.0, 12.0).unwrap()).unwrap();
    assert!(a < 18.0 && b > 22.0);
}

#[test]
fn a_polyline_that_comes_above_the_surface_on_its_way() {
    let plane = SlipPlane::polyline(&[(5.0, 10.0), (10.0, 5.0), (20.0, 11.0), (30.0, 5.0), (35.0, 10.0)]).unwrap();
    assert_eq!(rejected(&plane), Reject::CutsSurface);
}

#[test]
fn slip_plane_that_does_not_end_on_the_surface() {
    // polyline ends below and above the surface
    assert_eq!(rejected(&SlipPlane::polyline(&[(5.0, 9.0), (10.0, 5.0), (15.0, 10.0)]).unwrap()), Reject::EndsNotOnSurface);
    assert_eq!(rejected(&SlipPlane::polyline(&[(5.0, 10.0), (10.0, 5.0), (15.0, 11.0)]).unwrap()), Reject::EndsNotOnSurface);
    // a circle with its centre below the surface: the lower half ends in the soil
    assert_eq!(rejected(&SlipPlane::circle(20.0, 8.0, 5.0).unwrap()), Reject::EndsNotOnSurface);
}

#[test]
fn field_rules() {
    use slipplane2d::Field;
    let v = || vec![(1.0, 0.0), (0.0, 1.0)];
    assert!(invalid(Field::new("u", vec![], vec![])).contains("at least one vertical"));
    assert!(invalid(Field::new("u", vec![0.0, 1.0], vec![v()])).contains("2 x-positions for 1 verticals"));
    assert!(invalid(Field::new("u", vec![f64::NAN], vec![v()])).contains("not finite"));
    assert!(invalid(Field::new("u", vec![1.0, 1.0], vec![v(), v()])).contains("x must increase"));
    assert!(invalid(Field::new("u", vec![0.0], vec![vec![]])).contains("no values"));
    assert!(invalid(Field::new("u", vec![0.0], vec![vec![(1.0, f64::INFINITY)]])).contains("not finite"));
    assert!(invalid(Field::new("u", vec![0.0], vec![vec![(0.0, 1.0), (1.0, 2.0)]])).contains("elevation must decrease"));
    assert!(invalid(Field::new("u", vec![0.0], vec![vec![(0.0, 1.0), (0.0, 2.0)]])).contains("elevation must decrease"));
}

#[test]
fn reference_lines_must_not_cross() {
    use slipplane2d::ReferenceLine;
    let flat = |y: f64| Polyline::new("line", &[(0.0, y), (40.0, y)]).unwrap();
    let dipping = Polyline::new("line", &[(0.0, 6.0), (40.0, 2.0)]).unwrap();
    let w = Water::new(flat(8.0));
    // given bottom up
    let lines = vec![ReferenceLine::new(flat(2.0), flat(8.0)), ReferenceLine::new(flat(5.0), flat(8.0))];
    assert!(invalid(w.clone().with_reference_lines(lines)).contains("must not cross"));
    // crossing at x = 20
    let lines = vec![ReferenceLine::new(flat(4.0), flat(8.0)), ReferenceLine::new(dipping.clone(), flat(8.0))];
    assert!(invalid(w.clone().with_reference_lines(lines)).contains("must not cross"));
    // touching is accepted
    let lines = vec![ReferenceLine::new(flat(6.0), flat(8.0)), ReferenceLine::new(dipping, flat(8.0))];
    assert!(w.with_reference_lines(lines).is_ok());
}

#[test]
fn water_lines_must_reach_the_point() {
    use slipplane2d::ReferenceLine;
    let line = |x0: f64, x1: f64, y: f64| Polyline::new("line", &[(x0, y), (x1, y)]).unwrap();
    let w = Water::new(line(0.0, 40.0, 8.0));
    assert!(invalid(w.pressure_from_heads(41.0, 5.0)).contains("the phreatic line"));
    assert!(invalid(w.free_water_pressure(&block(), 41.0)).contains("outside the model"));
    let short = w.clone().with_reference_lines(vec![ReferenceLine::new(line(0.0, 20.0, 5.0), line(0.0, 40.0, 8.0))]).unwrap();
    assert!(invalid(short.pressure_from_heads(30.0, 3.0)).contains("reference line 0"));
    assert!(short.pressure_from_heads(10.0, 3.0).is_ok());
    let r = ReferenceLine { line: line(0.0, 40.0, 5.0), head_above: line(0.0, 20.0, 8.0), head_below: line(0.0, 40.0, 8.0) };
    let w1 = w.clone().with_reference_lines(vec![r]).unwrap();
    assert!(invalid(w1.pressure_from_heads(30.0, 6.0)).contains("the head above reference line 0"));
    let r = ReferenceLine { line: line(0.0, 40.0, 5.0), head_above: line(0.0, 40.0, 8.0), head_below: line(0.0, 20.0, 8.0) };
    let w2 = w.with_reference_lines(vec![r]).unwrap();
    assert!(invalid(w2.pressure_from_heads(30.0, 3.0)).contains("the head below reference line 0"));
    // the slices pass the error on
    let plane = SlipPlane::circle(25.0, 13.0, 9.0).unwrap();
    assert!(invalid(slices(&block(), &plane, Some(&w2), 1.0, &[])).contains("the head below reference line 0"));
}

fn bad_strength(strength: Strength) -> String {
    refused(vec![Soil::new("clay", 15.0, 17.0, strength)], vec![Polygon::new(0, &SQUARE)])
}

#[test]
fn mohr_coulomb_rules() {
    let mc = |c: f64, phi: f64, psi: Option<f64>| bad_strength(Strength::MohrCoulomb { c, phi, psi });
    assert!(mc(-1.0, 30.0, None).contains("c must be zero or more"));
    assert!(mc(f64::NAN, 30.0, None).contains("c must be zero or more"));
    assert!(mc(0.0, 90.0, None).contains("phi must be"));
    assert!(mc(0.0, -1.0, None).contains("phi must be"));
    assert!(mc(0.0, 30.0, Some(31.0)).contains("psi must be"));
    assert!(mc(0.0, 30.0, Some(-1.0)).contains("psi must be"));
}

#[test]
fn shansep_rules() {
    assert!(bad_strength(Strength::Shansep { s: 0.0, m: 0.8 }).contains("S must be positive"));
    assert!(bad_strength(Strength::Shansep { s: 0.25, m: 1.1 }).contains("m must be from 0 to 1"));
    assert!(bad_strength(Strength::Shansep { s: 0.25, m: f64::NAN }).contains("m must be from 0 to 1"));
}

#[test]
fn su_table_rules() {
    let t = |table: Vec<(f64, f64)>, m: f64| bad_strength(Strength::SuTable { table, m });
    assert!(t(vec![], 1.0).contains("table is empty"));
    assert!(t(vec![(-1.0, 5.0)], 1.0).contains("zero or more"));
    assert!(t(vec![(1.0, f64::NAN)], 1.0).contains("zero or more"));
    assert!(t(vec![(10.0, 5.0), (10.0, 6.0)], 1.0).contains("must increase"));
    assert!(t(vec![(10.0, 5.0)], -0.1).contains("m must be from 0 to 1"));
}

#[test]
fn su_rules() {
    assert!(bad_strength(Strength::su(-1.0)).contains("su must be zero or more"));
    assert!(bad_strength(Strength::Su { su: 1.0, y_ref: f64::NAN, increase: 0.0 }).contains("must be finite"));
    assert!(bad_strength(Strength::Su { su: 1.0, y_ref: 0.0, increase: f64::INFINITY }).contains("must be finite"));
}

#[test]
fn the_model_above_the_phreatic_line_is_checked_too() {
    let mut s = soil("clay");
    s.strength_above = Some(Strength::mohr_coulomb(-1.0, 30.0));
    assert!(refused(vec![s], vec![Polygon::new(0, &SQUARE)]).contains("c must be zero or more"));
}

#[test]
fn state_rules() {
    use slipplane2d::{State, StateKind, StateLine, StatePoint};
    let g = block();
    let point = |x: f64, y: f64, value: f64| StatePoint { x, y, value };
    let state = |kind, points: &[StatePoint]| invalid(State::new(&g, kind, points, vec![]));
    assert!(state(StateKind::Pop, &[point(5.0, 5.0, -1.0)]).contains("POP must be zero or more"));
    assert!(state(StateKind::Ocr, &[point(5.0, 5.0, 0.9)]).contains("OCR must be 1 or more"));
    assert!(state(StateKind::YieldStress, &[point(5.0, 5.0, 0.0)]).contains("yield stress must be positive"));
    assert!(state(StateKind::Pop, &[point(5.0, 5.0, f64::NAN)]).contains("POP"));
    assert!(state(StateKind::Pop, &[point(5.0, 11.0, 10.0)]).contains("not in the soil"));
    assert!(state(StateKind::Pop, &[point(5.0, 5.0, 10.0), point(6.0, 6.0, 20.0)]).contains("has a state point already"));
    let line = |y: f64, v: f64| StateLine {
        line: Polyline::new("line", &[(0.0, y), (40.0, y)]).unwrap(),
        value: Polyline::new("value", &[(0.0, v), (40.0, v)]).unwrap(),
        value_below: None,
    };
    assert!(invalid(State::new(&g, StateKind::Ocr, &[], vec![line(8.0, 0.5)])).contains("state line 0: OCR"));
    assert!(invalid(State::new(&g, StateKind::Pop, &[], vec![line(4.0, 5.0), line(8.0, 5.0)])).contains("state line 1 lies above"));
    // the value below a line follows the rule of its kind too
    let mut jump = line(8.0, 5.0);
    jump.value_below = Some(Polyline::new("value", &[(0.0, -5.0), (40.0, -5.0)]).unwrap());
    assert!(invalid(State::new(&g, StateKind::Pop, &[], vec![jump])).contains("state line 0: POP must be zero or more"));
    // a point with a kind of its own
    let empty = || State::new(&g, StateKind::Pop, &[], vec![]).unwrap();
    assert!(invalid(empty().with_point(&g, 0, point(5.0, 5.0, 0.5), StateKind::Ocr)).contains("OCR must be 1 or more"));
    assert!(invalid(empty().with_point(&g, 0, point(5.0, 11.0, 2.0), StateKind::Ocr)).contains("not in the soil"));
}

#[test]
fn search_grid_rules() {
    use slipplane2d::{bishop_search, BishopGrid, Range, Settings, Stage};
    let g = block();
    let ok = Range { min: 10.0, max: 20.0, n: 3 };
    let grid = |xc: Range, yc: Range, tangent: Range| {
        invalid(bishop_search(&Stage::new(&g), &BishopGrid { xc, yc, tangent, move_grid: false }, &Settings::default()))
    };
    assert!(grid(Range { min: f64::NAN, ..ok }, ok, ok).contains("centres in x: the range must be finite"));
    assert!(grid(ok, Range { n: 0, ..ok }, ok).contains("centres in y: the range needs at least one value"));
    assert!(grid(ok, ok, Range { min: 30.0, ..ok }).contains("tangent lines: the maximum 20 is below the minimum 30"));
    assert!(grid(Range { max: 10.0, ..ok }, ok, ok).contains("3 values need a maximum above the minimum"));
    assert!(grid(Range { n: 1, ..ok }, ok, ok).contains("one value cannot span"));
    let bad_width = Settings { max_slice_width: 0.0, ..Settings::default() };
    let r = bishop_search(&Stage::new(&g), &BishopGrid { xc: ok, yc: ok, tangent: ok, move_grid: false }, &bad_width);
    assert!(invalid(r).contains("slice width"));
    // one value is a range of its own: the grid is accepted (its circles
    // lie above this ground, which is a result and not a bad grid)
    let one = Range { min: 15.0, max: 15.0, n: 1 };
    let r = bishop_search(&Stage::new(&g), &BishopGrid { xc: one, yc: ok, tangent: ok, move_grid: false }, &Settings::default());
    assert!(matches!(r, Err(Error::NoSlipPlane(_))), "{r:?}");
}

#[test]
fn bishop_circle_rules() {
    use slipplane2d::{bishop, Circle, Settings, Stage};
    let g = block();
    assert!(invalid(bishop(&Stage::new(&g), Circle { xc: 20.0, yc: 13.0, r: -1.0 }, &Settings::default())).contains("radius"));
    let bad = Settings { max_slice_width: f64::NAN, ..Settings::default() };
    assert!(invalid(bishop(&Stage::new(&g), Circle { xc: 20.0, yc: 13.0, r: 5.0 }, &bad)).contains("slice width"));
}

#[test]
fn minimum_depth_and_length() {
    use slipplane2d::{bishop, Circle, Settings, Stage};
    // a slope, so that the circle has a driving moment
    let g = Geometry::new(
        vec![soil("clay")],
        vec![Polygon::new(0, &[(0.0, 0.0), (40.0, 0.0), (40.0, 10.0), (25.0, 10.0), (15.0, 5.0), (0.0, 5.0)])],
    )
    .unwrap();
    let circle = Circle { xc: 17.0, yc: 16.0, r: 12.0 };
    let with = |min_depth: f64, min_length: f64| bishop(&Stage::new(&g), circle, &Settings { min_depth, min_length, ..Settings::default() });
    let free = with(0.0, 0.0).unwrap();
    let depth = free.slices.iter().map(|s| s.slice.top_mid - s.slice.base_mid).fold(0.0, f64::max);
    let length: f64 = free.slices.iter().map(|s| s.slice.base_length).sum();
    // just inside the limits: the same result, bit for bit
    assert_eq!(with(depth - 1e-9, length - 1e-9).unwrap(), free);
    assert_eq!(with(depth + 1e-9, 0.0), Err(Error::Rejected(Reject::TooShallow)));
    assert_eq!(with(0.0, length + 1e-9), Err(Error::Rejected(Reject::TooShort)));
    assert!(invalid(with(-1.0, 0.0)).contains("minimum depth"));
    assert!(invalid(with(0.0, f64::NAN)).contains("minimum length"));
}
