//! Geometry against hand calculations: the soil column, the total vertical
//! stress, the surface, and the conversion from layers with base polylines.

use slipplane2d::{Geometry, Layer, Polygon, Polyline, Soil, Strength};

fn soil(name: &str, gamma_unsat: f64, gamma_sat: f64) -> Soil {
    Soil::new(name, gamma_unsat, gamma_sat, Strength::su(10.0))
}

/// 4 m of clay on 6 m of sand, 40 m wide, surface at +10.
fn two_layers() -> Geometry {
    Geometry::new(
        vec![soil("clay", 14.0, 16.0), soil("sand", 17.0, 20.0)],
        vec![
            Polygon::new(0, &[(0.0, 6.0), (40.0, 6.0), (40.0, 10.0), (0.0, 10.0)]),
            Polygon::new(1, &[(0.0, 0.0), (40.0, 0.0), (40.0, 6.0), (0.0, 6.0)]),
        ],
    )
    .unwrap()
}

#[test]
fn column_lists_the_soils_from_the_top_down() {
    let g = two_layers();
    let c = g.column(12.5);
    assert_eq!(c.len(), 2);
    assert_eq!((c[0].y_top, c[0].y_bot, c[0].polygon), (10.0, 6.0, 0));
    assert_eq!((c[1].y_top, c[1].y_bot, c[1].polygon), (6.0, 0.0, 1));
    // both ends of the model have a column, outside there is none
    assert_eq!(g.column(0.0).len(), 2);
    assert_eq!(g.column(40.0).len(), 2);
    assert!(g.column(40.1).is_empty());
    assert!(g.column(f64::NAN).is_empty());
}

#[test]
fn total_vertical_stress_by_hand() {
    let g = two_layers();
    let water = Polyline::new("phreatic", &[(0.0, 8.0), (40.0, 8.0)]).unwrap();
    // 2 m clay above water, 2 m below, 3 m of sand
    let hand = 2.0 * 14.0 + 2.0 * 16.0 + 3.0 * 20.0;
    assert!((g.total_vertical_stress(10.0, 3.0, Some(&water)).unwrap() - hand).abs() < 1e-12);
    // without water all soil has its unsaturated weight
    assert!((g.total_vertical_stress(10.0, 3.0, None).unwrap() - (4.0 * 14.0 + 3.0 * 17.0)).abs() < 1e-12);
    // water above the surface: all saturated; free water is not soil weight
    let high = Polyline::new("phreatic", &[(0.0, 11.0), (40.0, 11.0)]).unwrap();
    assert!((g.total_vertical_stress(10.0, 6.0, Some(&high)).unwrap() - 4.0 * 16.0).abs() < 1e-12);
    // zero at and above the surface
    assert_eq!(g.total_vertical_stress(10.0, 10.0, Some(&water)).unwrap(), 0.0);
    assert_eq!(g.total_vertical_stress(10.0, 12.0, Some(&water)).unwrap(), 0.0);
}

#[test]
fn a_point_on_a_boundary_belongs_to_the_upper_polygon() {
    let g = two_layers();
    assert_eq!(g.polygon_at(5.0, 8.0), Some(0));
    assert_eq!(g.polygon_at(5.0, 6.0), Some(0));
    assert_eq!(g.polygon_at(5.0, 5.999), Some(1));
    assert_eq!(g.polygon_at(5.0, 10.5), None);
    assert_eq!(g.polygon_at(5.0, -0.5), None);
    assert_eq!(g.polygon_at(-1.0, 5.0), None);
}

/// An embankment with 1:2 slopes on two layers. The embankment has
/// vertices on the top edge of the clay, where the clay has none.
fn embankment() -> Geometry {
    Geometry::new(
        vec![soil("fill", 18.0, 20.0), soil("clay", 14.0, 16.0), soil("sand", 17.0, 20.0)],
        vec![
            // clockwise and closed on purpose
            Polygon::new(0, &[(10.0, 0.0), (16.0, 3.0), (24.0, 3.0), (30.0, 0.0), (10.0, 0.0)]),
            Polygon::new(1, &[(0.0, -5.0), (40.0, -5.0), (40.0, 0.0), (0.0, 0.0)]),
            Polygon::new(2, &[(0.0, -8.0), (40.0, -8.0), (40.0, -5.0), (0.0, -5.0)]),
        ],
    )
    .unwrap()
}

#[test]
fn surface_and_base_follow_the_polygons() {
    let g = embankment();
    let xy = |p: &[slipplane2d::Point]| p.iter().map(|p| (p.x, p.y)).collect::<Vec<_>>();
    assert_eq!(xy(g.surface()), [(0.0, 0.0), (10.0, 0.0), (16.0, 3.0), (24.0, 3.0), (30.0, 0.0), (40.0, 0.0)]);
    assert_eq!(xy(g.base()), [(0.0, -8.0), (40.0, -8.0)]);
    assert_eq!(g.vertex_xs(), [0.0, 10.0, 16.0, 24.0, 30.0, 40.0]);
    assert_eq!((g.x_min(), g.x_max()), (0.0, 40.0));
    assert!((g.surface_y(13.0).unwrap() - 1.5).abs() < 1e-12);
    assert_eq!(g.surface_y(41.0), None);
    assert_eq!(g.base_y(20.0), Some(-8.0));
    // stress under the crest: 3 m fill, 5 m clay, 1 m sand
    let hand = 3.0 * 18.0 + 5.0 * 14.0 + 1.0 * 17.0;
    assert!((g.total_vertical_stress(20.0, -6.0, None).unwrap() - hand).abs() < 1e-12);
}

#[test]
fn polygons_are_stored_counter_clockwise_without_the_closing_point() {
    let g = embankment();
    let fill = &g.polygons()[0].points;
    assert_eq!(fill.len(), 4);
    let area2: f64 = (0..4).map(|i| fill[i].x * fill[(i + 1) % 4].y - fill[(i + 1) % 4].x * fill[i].y).sum();
    assert!((area2 - 2.0 * 42.0).abs() < 1e-12, "twice the area of the fill, counter-clockwise: {area2}");
}

#[test]
fn a_vertical_step_in_the_surface_is_accepted() {
    // a quay wall: the surface drops from +4 to 0 at x = 10
    let g = Geometry::new(
        vec![soil("clay", 14.0, 16.0)],
        vec![Polygon::new(0, &[(0.0, -6.0), (20.0, -6.0), (20.0, 0.0), (10.0, 0.0), (10.0, 4.0), (0.0, 4.0)])],
    )
    .unwrap();
    assert_eq!(g.surface().len(), 4);
    assert_eq!(g.surface_y(9.999), Some(4.0));
    // at the step: the value just right of it
    assert_eq!(g.surface_y(10.0), Some(0.0));
    assert_eq!(g.column(10.0)[0].y_top, 0.0);
}

/// The rule of isotache1d (`Section::profile`): from the surface down, each
/// base is lowered to the base above it, and a base is constant beyond the
/// ends of its polyline.
fn isotache_rule(surface: &Polyline, bases: &[&Polyline], x: f64) -> Vec<(usize, f64, f64)> {
    let clamped = |p: &Polyline, x: f64| p.y_at(x.clamp(p.x_min(), p.x_max())).unwrap();
    let mut top = clamped(surface, x);
    let mut out = Vec::new();
    for (i, b) in bases.iter().enumerate() {
        let base = clamped(b, x).min(top);
        if top - base > 1e-6 {
            out.push((i, top, base));
        }
        top = base;
    }
    out
}

#[test]
fn layers_with_base_polylines_become_polygons() {
    let surface = Polyline::new("surface", &[(-40.0, 0.0), (40.0, 0.0)]).unwrap();
    let peat = Polyline::new("peat", &[(-40.0, -2.0), (40.0, -4.0)]).unwrap();
    let clay = Polyline::new("clay", &[(-40.0, -8.0), (40.0, -8.0)]).unwrap();
    // a lens under the middle: outside x = -20/3 to 20/3 its base is above the clay base
    let lens = Polyline::new("lens", &[(-10.0, -7.0), (0.0, -10.0), (10.0, -7.0)]).unwrap();
    // shorter than the model: constant beyond its ends
    let sand = Polyline::new("sand", &[(-5.0, -12.0), (5.0, -12.0)]).unwrap();
    let soils = vec![soil("peat", 10.5, 10.5), soil("clay", 15.0, 15.0), soil("lens", 16.0, 18.0), soil("sand", 17.0, 20.0)];
    let layers: Vec<Layer> =
        [&peat, &clay, &lens, &sand].iter().enumerate().map(|(i, b)| Layer { soil: i, base: (*b).clone() }).collect();
    let g = Geometry::from_layers(soils, &surface, &layers).unwrap();

    assert_eq!(g.polygons().len(), 4);
    let lens_poly = &g.polygons()[2];
    let (lo, hi) = lens_poly.points.iter().fold((f64::MAX, f64::MIN), |r, p| (r.0.min(p.x), r.1.max(p.x)));
    assert!((lo + 20.0 / 3.0).abs() < 1e-12 && (hi - 20.0 / 3.0).abs() < 1e-12, "lens from {lo} to {hi}");

    // the column at any x is the profile isotache1d would build there
    for k in 0..=1600 {
        let x = -40.0 + 0.05 * k as f64;
        let want = isotache_rule(&surface, &[&peat, &clay, &lens, &sand], x);
        let got = g.column(x);
        assert_eq!(got.len(), want.len(), "number of layers at x = {x}");
        for (part, (i, top, base)) in got.iter().zip(&want) {
            assert_eq!(g.polygons()[part.polygon].soil, *i, "soil at x = {x}");
            assert!((part.y_top - top).abs() < 1e-9 && (part.y_bot - base).abs() < 1e-9, "layer {i} at x = {x}");
        }
    }
}

#[test]
fn a_layer_that_is_pinched_out_in_the_middle_gives_two_polygons() {
    let surface = Polyline::new("surface", &[(0.0, 0.0), (30.0, 0.0)]).unwrap();
    // the top layer has no thickness between x = 10 and x = 20
    let top = Polyline::new("top", &[(0.0, -2.0), (10.0, 0.0), (20.0, 0.0), (30.0, -2.0)]).unwrap();
    let bottom = Polyline::new("bottom", &[(0.0, -5.0), (30.0, -5.0)]).unwrap();
    let g = Geometry::from_layers(
        vec![soil("top", 14.0, 16.0), soil("bottom", 17.0, 20.0)],
        &surface,
        &[Layer { soil: 0, base: top }, Layer { soil: 1, base: bottom }],
    )
    .unwrap();
    assert_eq!(g.polygons().len(), 3);
    assert_eq!(g.polygons().iter().filter(|p| p.soil == 0).count(), 2);
    assert_eq!(g.column(15.0).len(), 1);
    assert_eq!(g.column(5.0).len(), 2);
    assert!((g.total_vertical_stress(5.0, -5.0, None).unwrap() - (1.0 * 14.0 + 4.0 * 17.0)).abs() < 1e-12);
}
