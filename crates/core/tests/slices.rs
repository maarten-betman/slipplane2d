//! Tier 1 geometry checks of `docs/requirements.md`: weight and centroid of
//! the slices of a triangle, a trapezium and a circular segment, against
//! plane geometry. Tolerances are those of the arithmetic.

use slipplane2d::{slices, sliding_range, Geometry, Polygon, Polyline, Slice, SlipPlane, Soil, Water, Strength};

fn soil(name: &str, gamma_unsat: f64, gamma_sat: f64) -> Soil {
    Soil::new(name, gamma_unsat, gamma_sat, Strength::su(10.0))
}

/// One soil, 40 m wide, surface at +10.
fn block() -> Geometry {
    Geometry::new(
        vec![soil("clay", 15.0, 17.0)],
        vec![Polygon::new(0, &[(0.0, 0.0), (40.0, 0.0), (40.0, 10.0), (0.0, 10.0)])],
    )
    .unwrap()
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

fn total(s: &[Slice]) -> (f64, f64) {
    let w: f64 = s.iter().map(|s| s.weight).sum();
    let m: f64 = s.iter().map(|s| s.weight * s.x_weight).sum();
    (w, m / w)
}

/// Area of the part of a disc with radius `r` below a horizontal line at a
/// distance `d` under its centre.
fn segment(r: f64, d: f64) -> f64 {
    r * r * (d / r).acos() - d * (r * r - d * d).sqrt()
}

/// Area between the arc and the chord of a slice of a circle with radius `r`.
fn sliver(s: &Slice, r: f64) -> f64 {
    let theta = 2.0 * (0.5 * s.base_length / r).asin();
    0.5 * r * r * (theta - theta.sin())
}

#[test]
fn triangle() {
    let g = block();
    let plane = SlipPlane::polyline(&[(5.0, 10.0), (10.0, 5.0), (15.0, 10.0)]).unwrap();
    for width in [10.0, 1.0, 0.13] {
        let s = slices(&g, &plane, None, width, &[]).unwrap();
        let (w, x) = total(&s);
        assert!((w - 15.0 * 25.0).abs() < 1e-10, "weight {w}");
        assert!((x - 10.0).abs() < 1e-10, "centroid {x}");
    }
    // the left half alone: a right triangle with its centroid at 2/3 of the base
    let s = slices(&g, &plane, None, 10.0, &[]).unwrap();
    assert_eq!(s.len(), 2);
    assert!((s[0].weight - 15.0 * 12.5).abs() < 1e-10);
    assert!((s[0].x_weight - (5.0 + 10.0 / 3.0)).abs() < 1e-10);
    assert!((s[0].alpha + std::f64::consts::FRAC_PI_4).abs() < 1e-12, "base falls to the right: negative angle");
    assert!((s[1].alpha - std::f64::consts::FRAC_PI_4).abs() < 1e-12, "base rises to the right: positive angle");
    assert!((s[0].base_length - 50f64.sqrt()).abs() < 1e-12);
    assert_eq!((s[0].x_mid, s[0].base_mid, s[0].top_mid, s[0].width), (7.5, 7.5, 10.0, 5.0));
    assert!((s[0].sigma_v - 15.0 * 2.5).abs() < 1e-12);
}

#[test]
fn trapezium() {
    let g = block();
    let plane = SlipPlane::polyline(&[(4.0, 10.0), (8.0, 6.0), (14.0, 6.0), (16.0, 10.0)]).unwrap();
    // parallel sides 12 and 6, height 4; centroid from rectangle and two triangles
    let area = 0.5 * (12.0 + 6.0) * 4.0;
    let moment = 8.0 * (4.0 + 8.0 / 3.0) + 24.0 * 11.0 + 4.0 * (14.0 + 2.0 / 3.0);
    let s = slices(&g, &plane, None, 0.7, &[]).unwrap();
    let (w, x) = total(&s);
    assert!((w - 15.0 * area).abs() < 1e-10, "weight {w}");
    assert!((x - moment / area).abs() < 1e-10, "centroid {x}");
}

#[test]
fn circular_segment() {
    let g = block();
    let (r, d) = (5.0, 3.0);
    let plane = SlipPlane::circle(10.0, 13.0, r).unwrap();
    let (a, b) = sliding_range(&g, &plane).unwrap();
    assert!((a - 6.0).abs() < 1e-12 && (b - 14.0).abs() < 1e-12, "body from {a} to {b}");
    let exact = 15.0 * segment(r, d);
    let mut last = f64::MAX;
    for width in [2.0, 1.0, 0.5, 0.25, 0.05] {
        let s = slices(&g, &plane, None, width, &[]).unwrap();
        let (w, x) = total(&s);
        // the base of a slice is the chord: the slices miss exactly the
        // slivers between the chords and the arc
        let slivers: f64 = s.iter().map(|s| 15.0 * sliver(s, r)).sum();
        assert!((w + slivers - exact).abs() < 1e-10, "width {width}: weight {w} + slivers {slivers} against {exact}");
        assert!((x - 10.0).abs() < 1e-10, "centroid {x}");
        assert!(exact - w < last, "the weight comes closer with thinner slices");
        last = exact - w;
    }
    assert!(last / exact < 1e-4, "0.05 m slices: {last} of {exact} missing");
}

#[test]
fn slice_boundaries() {
    let g = two_layers();
    let water = Polyline::new("phreatic", &[(0.0, 8.0), (21.0, 8.0), (40.0, 8.0)]).unwrap();
    let plane = SlipPlane::circle(20.0, 13.0, 8.0).unwrap();
    let s = slices(&g, &plane, Some(&Water::new(water.clone())), 100.0, &[17.3, 99.0, -5.0]).unwrap();
    let got: Vec<f64> = s.iter().map(|s| s.x_left).chain([s[s.len() - 1].x_right]).collect();
    // ends on the surface (dy 3), phreatic line (dy 5), layer boundary (dy 7),
    // the extra x inside the body, the vertex of the phreatic line
    let dx = |dy: f64| (64.0 - dy * dy).sqrt();
    let want = [
        20.0 - dx(3.0),
        20.0 - dx(5.0),
        20.0 - dx(7.0),
        17.3,
        21.0,
        20.0 + dx(7.0),
        20.0 + dx(5.0),
        20.0 + dx(3.0),
    ];
    assert_eq!(got.len(), want.len(), "{got:?}");
    for (g, w) in got.iter().zip(&want) {
        assert!((g - w).abs() < 1e-9, "{got:?} against {want:?}");
    }
    // a maximum width divides the rest into equal parts, none wider
    let s = slices(&g, &plane, Some(&Water::new(water.clone())), 0.5, &[17.3]).unwrap();
    assert!(s.iter().all(|s| s.width <= 0.5 + 1e-12));
    for w in &want {
        assert!(s.iter().any(|s| (s.x_left - w).abs() < 1e-9 || (s.x_right - w).abs() < 1e-9), "boundary {w} kept");
    }
    // slices join
    assert!(s.windows(2).all(|p| p[0].x_right == p[1].x_left && p[0].base_right == p[1].base_left));
}

#[test]
fn two_layers_with_water() {
    let g = two_layers();
    let water = Polyline::new("phreatic", &[(0.0, 8.0), (40.0, 8.0)]).unwrap();
    let r = 8.0;
    let plane = SlipPlane::circle(20.0, 13.0, r).unwrap();
    // clay above water, clay below water, sand, each a difference of segments
    let exact = 14.0 * (segment(r, 3.0) - segment(r, 5.0)) + 16.0 * (segment(r, 5.0) - segment(r, 7.0)) + 20.0 * segment(r, 7.0);
    for width in [50.0, 1.0, 0.1] {
        let s = slices(&g, &plane, Some(&Water::new(water.clone())), width, &[]).unwrap();
        let (w, x) = total(&s);
        // The arc of a slice does not cross a boundary, so its sliver lies
        // in one soil, on one side of the water: those at the arc.
        let slivers: f64 = s
            .iter()
            .map(|s| {
                let y = plane.y_at(s.x_mid).unwrap();
                let gamma = if y < 6.0 {
                    20.0
                } else if y < 8.0 {
                    16.0
                } else {
                    14.0
                };
                gamma * sliver(s, r)
            })
            .sum();
        assert!((w + slivers - exact).abs() < 1e-9, "width {width}: {w} + {slivers} against {exact}");
        assert!((x - 20.0).abs() < 1e-9);
        for s in &s {
            // soil at the middle of the base; a base that lies on the layer
            // boundary (the one wide slice under it) has the upper soil
            assert_eq!(s.soil, if s.base_mid < 6.0 - 1e-9 { 1 } else { 0 }, "soil at base y = {}", s.base_mid);
            // all boundaries are straight inside a slice, so the stress at
            // the middle of the base times the width is the weight
            assert!((s.sigma_v * s.width - s.weight).abs() < 1e-9 * s.weight.max(1.0), "slice at {}", s.x_mid);
        }
    }
}

#[test]
fn sloping_water_and_sloping_layers() {
    // an embankment slope on a dipping clay base, phreatic line with a kink
    let g = Geometry::new(
        vec![soil("fill", 18.0, 20.0), soil("clay", 14.0, 16.0), soil("sand", 17.0, 20.0)],
        vec![
            Polygon::new(0, &[(16.0, 0.0), (40.0, 0.0), (40.0, 4.0), (24.0, 4.0)]),
            Polygon::new(1, &[(0.0, -4.0), (40.0, -7.0), (40.0, 0.0), (0.0, 0.0)]),
            Polygon::new(2, &[(0.0, -10.0), (40.0, -10.0), (40.0, -7.0), (0.0, -4.0)]),
        ],
    )
    .unwrap();
    let water = Polyline::new("phreatic", &[(0.0, -0.5), (18.0, -0.5), (40.0, 2.0)]).unwrap();
    let plane = SlipPlane::polyline(&[(8.0, 0.0), (14.0, -5.0), (24.0, -6.5), (32.0, 4.0)]).unwrap();
    // independent: the stress at the slip plane integrated over x with the
    // midpoint rule; it is piecewise linear, so the error goes with 1/n^2
    let n = 200_000;
    let reference: f64 = (0..n)
        .map(|i| {
            let x = 8.0 + 24.0 * (i as f64 + 0.5) / n as f64;
            g.total_vertical_stress(x, plane.y_at(x).unwrap(), Some(&water)).unwrap() * 24.0 / n as f64
        })
        .sum();
    for width in [50.0, 0.3] {
        let s = slices(&g, &plane, Some(&Water::new(water.clone())), width, &[]).unwrap();
        let (w, _) = total(&s);
        assert!((w - reference).abs() < 1e-6 * reference, "width {width}: {w} against {reference}");
    }
}

#[test]
fn a_circle_through_a_slope_enters_and_leaves_on_the_surface() {
    let g = Geometry::new(
        vec![soil("clay", 15.0, 17.0)],
        vec![Polygon::new(0, &[(0.0, -10.0), (50.0, -10.0), (50.0, 5.0), (30.0, 5.0), (20.0, 0.0), (0.0, 0.0)])],
    )
    .unwrap();
    let c = (22.0, 9.0, 13.0);
    let plane = SlipPlane::circle(c.0, c.1, c.2).unwrap();
    let (a, b) = sliding_range(&g, &plane).unwrap();
    // toe side: on y = 0; crest side: on y = 5
    assert!((a - (c.0 - (c.2 * c.2 - 81.0f64).sqrt())).abs() < 1e-9);
    assert!((b - (c.0 + (c.2 * c.2 - 16.0f64).sqrt())).abs() < 1e-9);
    let s = slices(&g, &plane, None, 1.0, &[]).unwrap();
    assert!((s[0].base_left - 0.0).abs() < 1e-9 && (s[s.len() - 1].base_right - 5.0).abs() < 1e-9);
    for s in &s {
        let on_circle = |x: f64, y: f64| ((x - c.0).hypot(y - c.1) - c.2).abs() < 1e-9;
        assert!(on_circle(s.x_left, s.base_left) && on_circle(s.x_right, s.base_right));
        assert!(s.top_mid >= s.base_mid && s.weight > 0.0);
    }
}
