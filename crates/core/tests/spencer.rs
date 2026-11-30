//! Spencer on a given slip plane and the search with the optimiser.
//!
//! - the infinite slope in four variants (tier 1 of `docs/requirements.md`)
//! - identities: a circle in undrained soil, a mirrored slope, the two
//!   equilibrium conditions
//! - published values: Fredlund and Krahn (1977) and ACADS 3(a) and 3(b),
//!   as restated in the Slide2 verification manual of Rocscience (tier 2)
//! - the optimiser against brute force, for ten seeds

use slipplane2d::{
    bishop, spencer, spencer_search, Circle, Direction, Error, Geometry, Optimiser, Polygon, Polyline, ReferenceLine, Reject,
    SearchPoint, Settings, SlipPlane, Soil, SpencerArea, Stage, Strength, Water, EQUILIBRIUM_TOLERANCE, GAMMA_W,
};

fn width(w: f64) -> Settings {
    Settings { max_slice_width: w, ..Settings::default() }
}

fn mc(c: f64, phi: f64) -> Strength {
    Strength::MohrCoulomb { c, phi, psi: None }
}

fn one_soil(soil: Soil, points: &[(f64, f64)]) -> Geometry {
    Geometry::new(vec![soil], vec![Polygon::new(0, points)]).unwrap()
}

// A slope of 1:2 that is 400 m long, with a slip plane 2 m below it
// (measured vertically) over 360 m. The ends of the body, where the slip
// plane comes up to the surface, are 8 m of 360.
const TAN_BETA: f64 = 0.5;
const Z: f64 = 2.0;

fn long_slope(soil: Soil) -> Geometry {
    one_soil(soil, &[(-20.0, -30.0), (440.0, -30.0), (440.0, 200.0), (400.0, 200.0), (0.0, 0.0), (-20.0, 0.0)])
}

fn parallel_plane() -> SlipPlane {
    let y = |x: f64| TAN_BETA * x;
    SlipPlane::polyline(&[(20.0, y(20.0)), (24.0, y(24.0) - Z), (376.0, y(376.0) - Z), (380.0, y(380.0))]).unwrap()
}

/// `F = (c + (gamma z cos^2(beta) - u) tan(phi)) / (gamma z sin(beta) cos(beta))`
fn infinite_slope(c: f64, phi: f64, gamma: f64, u: f64) -> f64 {
    let beta = TAN_BETA.atan();
    (c + (gamma * Z * beta.cos().powi(2) - u) * phi.to_radians().tan()) / (gamma * Z * beta.sin() * beta.cos())
}

/// The ends are 2 % of the body; they are allowed 3 %.
fn close_to_infinite(got: f64, want: f64) {
    assert!((got / want - 1.0).abs() < 0.03, "F = {got}, infinite slope {want}");
}

#[test]
fn infinite_slope_dry() {
    let g = long_slope(Soil::new("sand", 18.0, 20.0, mc(0.0, 30.0)));
    let r = spencer(&Stage::new(&g), &parallel_plane(), &width(1.0)).unwrap();
    close_to_infinite(r.fs, 30f64.to_radians().tan() / TAN_BETA);
    assert_eq!(r.direction, Direction::Left);
    // the interslice forces are parallel to the slope
    assert!((r.theta - TAN_BETA.atan()).abs() < 0.02, "theta = {}", r.theta.to_degrees());
    assert!(r.force_residual.abs() < EQUILIBRIUM_TOLERANCE && r.moment_residual.abs() < EQUILIBRIUM_TOLERANCE);
}

#[test]
fn infinite_slope_with_cohesion() {
    let g = long_slope(Soil::new("clay", 18.0, 20.0, mc(8.0, 25.0)));
    let r = spencer(&Stage::new(&g), &parallel_plane(), &width(1.0)).unwrap();
    close_to_infinite(r.fs, infinite_slope(8.0, 25.0, 18.0, 0.0));
}

/// Flow parallel to the slope with the water table at the surface: the
/// pore pressure at depth z is `gamma_w z cos^2(beta)`. A reference line
/// along the slip plane carries that head.
#[test]
fn infinite_slope_with_seepage_parallel_to_it() {
    let g = long_slope(Soil::new("clay", 18.0, 20.0, mc(8.0, 25.0)));
    let cos2 = TAN_BETA.atan().cos().powi(2);
    let y = |x: f64| TAN_BETA * x;
    let line = |dy: f64| Polyline::new("line", &[(-20.0, dy), (0.0, dy), (400.0, y(400.0) + dy), (440.0, y(400.0) + dy)]).unwrap();
    let water = Water::new(line(0.0)).with_reference_lines(vec![ReferenceLine::new(line(-Z), line(-Z + Z * cos2))]).unwrap();
    let r = spencer(&Stage::new(&g).with_water(&water), &parallel_plane(), &width(1.0)).unwrap();
    let u = GAMMA_W * Z * cos2;
    assert!((r.slices[r.slices.len() / 2].slice.u - u).abs() < 1e-9);
    close_to_infinite(r.fs, infinite_slope(8.0, 25.0, 20.0, u));
}

/// Under water the slope has its submerged weight: `gamma - gamma_w` in
/// the formula of the dry slope.
#[test]
fn infinite_slope_under_water() {
    let g = long_slope(Soil::new("clay", 18.0, 20.0, mc(8.0, 25.0)));
    let water = Water::new(Polyline::new("level", &[(-20.0, 220.0), (440.0, 220.0)]).unwrap());
    let r = spencer(&Stage::new(&g).with_water(&water), &parallel_plane(), &width(1.0)).unwrap();
    close_to_infinite(r.fs, infinite_slope(8.0, 25.0, 20.0 - GAMMA_W, 0.0));
}

// Fredlund and Krahn (1977), as Slide2 verification problem 21: a slope of
// 1:2, 40 ft high, c = 600 psf, phi = 20 degrees, 120 pcf, and the circle
// with centre (120, 90) and radius 80 ft. Feet and pounds: no water, so
// the units only have to fit each other.
const FK: [(f64, f64); 6] = [(0.0, 0.0), (180.0, 0.0), (180.0, 20.0), (140.0, 20.0), (60.0, 60.0), (0.0, 60.0)];
const FK_CIRCLE: Circle = Circle { xc: 120.0, yc: 90.0, r: 80.0 };

/// Case 1 (dry). Spencer: 2.073 in the paper, 2.075 by Slide. Bishop: 2.080
/// and 2.079. Accepted: within 0.2 % of that range.
#[test]
fn fredlund_and_krahn_homogeneous_slope() {
    let g = one_soil(Soil::new("soil", 120.0, 120.0, mc(600.0, 20.0)), &FK);
    let plane = SlipPlane::Circle(FK_CIRCLE);
    let r = spencer(&Stage::new(&g), &plane, &width(1.0)).unwrap();
    assert!(r.fs > 2.073 * 0.998 && r.fs < 2.075 * 1.002, "Spencer F = {}", r.fs);
    let b = bishop(&Stage::new(&g), FK_CIRCLE, &width(1.0)).unwrap();
    assert!(b.fs > 2.079 * 0.998 && b.fs < 2.080 * 1.002, "Bishop F = {}", b.fs);
    assert_eq!(r.direction, Direction::Right);
    assert!(r.theta > 0.0 && r.theta < 0.5);

    // both conditions are met, and the last interslice force is zero
    assert!(r.force_residual.abs() < EQUILIBRIUM_TOLERANCE && r.moment_residual.abs() < EQUILIBRIUM_TOLERANCE);
    let weight: f64 = r.slices.iter().map(|s| s.slice.weight).sum();
    assert_eq!(r.slices[0].e_left, 0.0);
    assert!(r.slices[r.slices.len() - 1].e_right.abs() < 1e-8 * weight);
    assert!(r.slices.windows(2).all(|w| w[0].e_right == w[1].e_left));
    // vertical equilibrium of the whole body: weight against the base forces
    let up: f64 = r
        .slices
        .iter()
        .map(|s| {
            let l = s.slice.base_length;
            let (n, t) = (s.sigma_n_eff * l, s.tau * l / r.fs);
            n * s.slice.alpha.cos() - t * s.slice.alpha.sin()
        })
        .sum();
    assert!((up - weight).abs() < 1e-8 * weight, "{up} against {weight}");
    // the thrust line lies inside the body nearly everywhere
    let inside = r
        .thrust
        .iter()
        .filter(|(x, y)| *y >= plane.y_at(*x).unwrap() && *y <= g.surface_y(*x).unwrap())
        .count();
    assert!(r.thrust.len() >= r.slices.len() - 3 && inside * 10 >= r.thrust.len() * 9, "{inside} of {}", r.thrust.len());
}

/// With `phi = 0` the moments about the centre of a circle decide alone,
/// so Spencer gives what Bishop gives. Bishop takes the radius as lever of
/// the shear force, Spencer the distance to the chord: a difference of the
/// order of (slice width / radius) squared.
#[test]
fn a_circle_in_undrained_soil_gives_bishop() {
    let g = one_soil(Soil::new("clay", 120.0, 120.0, Strength::su(900.0)), &FK);
    let s = spencer(&Stage::new(&g), &SlipPlane::Circle(FK_CIRCLE), &width(1.0)).unwrap();
    let b = bishop(&Stage::new(&g), FK_CIRCLE, &width(1.0)).unwrap();
    assert!((s.fs / b.fs - 1.0).abs() < (1.0f64 / 80.0).powi(2), "{} against {}", s.fs, b.fs);
}

#[test]
fn a_mirrored_slope_slides_the_other_way_with_the_same_factor() {
    let soil = || Soil::new("soil", 120.0, 120.0, mc(600.0, 20.0));
    let mirrored: Vec<(f64, f64)> = FK.iter().map(|&(x, y)| (180.0 - x, y)).collect();
    let (g, gm) = (one_soil(soil(), &FK), one_soil(soil(), &mirrored));
    let points = [(48.0, 60.0), (70.0, 30.0), (110.0, 12.0), (150.0, 20.0)];
    let back: Vec<(f64, f64)> = points.iter().rev().map(|&(x, y)| (180.0 - x, y)).collect();
    let a = spencer(&Stage::new(&g), &SlipPlane::polyline(&points).unwrap(), &width(1.0)).unwrap();
    let b = spencer(&Stage::new(&gm), &SlipPlane::polyline(&back).unwrap(), &width(1.0)).unwrap();
    assert_eq!((a.direction, b.direction), (Direction::Right, Direction::Left));
    assert!((a.fs - b.fs).abs() < 1e-9 * a.fs && (a.theta - b.theta).abs() < 1e-9, "{} {} / {} {}", a.fs, a.theta, b.fs, b.theta);
}

// ACADS problem 3 (Giam and Donald, 1989): a slope with a thin weak layer,
// the water table at the base of that layer. Coordinates as printed in
// the GeoStudio verification manual, figure 19.
fn weak_layer() -> (Geometry, Water) {
    let soils = vec![Soil::new("soil 1", 18.84, 18.84, mc(28.5, 20.0)), Soil::new("soil 2", 18.84, 18.84, mc(0.0, 10.0))];
    let polygons = vec![
        Polygon::new(0, &[(20.0, 27.0), (84.0, 27.0), (84.0, 40.0), (67.5, 40.0), (43.0, 27.75), (20.0, 27.75)]),
        Polygon::new(1, &[(20.0, 26.5), (84.0, 26.5), (84.0, 27.0), (20.0, 27.0)]),
        Polygon::new(0, &[(20.0, 20.0), (84.0, 20.0), (84.0, 26.5), (20.0, 26.5)]),
    ];
    let water = Water::new(Polyline::new("water table", &[(20.0, 26.5), (84.0, 26.5)]).unwrap());
    (Geometry::new(soils, polygons).unwrap(), water)
}

/// ACADS 3(b): the slip surface is given. Spencer by Slide: 1.277;
/// Morgenstern-Price by SLOPE/W: 1.261; referee 1.34. Accepted: within 1 %
/// of the Spencer value of Slide.
#[test]
fn acads_3b_weak_layer_given_slip_surface() {
    let (g, water) = weak_layer();
    let plane = SlipPlane::polyline(&[(41.85, 27.75), (44.0, 26.5), (63.5, 27.0), (73.31, 40.0)]).unwrap();
    let r = spencer(&Stage::new(&g).with_water(&water), &plane, &width(0.25)).unwrap();
    assert!((r.fs / 1.277 - 1.0).abs() < 0.01, "F = {}", r.fs);
    assert_eq!(r.direction, Direction::Left);
}

/// ACADS 3(a): the critical slip surface is searched. Referee 1.24 to
/// 1.27; Spencer by Slide 1.246. Accepted: the range of the referee. The
/// two points in the weak layer move along its base, 1 cm inside it: a
/// search point has one line to move on, and deeper in the layer is
/// weaker (1.28 along the middle of the layer).
#[test]
fn acads_3a_weak_layer_search() {
    let (g, water) = weak_layer();
    let area = SpencerArea {
        points: vec![
            SearchPoint { from: (30.0, 27.75), to: (43.0, 27.75) },
            SearchPoint { from: (36.0, 26.51), to: (50.0, 26.51) },
            SearchPoint { from: (56.0, 26.51), to: (72.0, 26.51) },
            SearchPoint { from: (62.0, 40.0), to: (83.0, 40.0) },
        ],
    };
    let optimiser = Optimiser { seed: 1, population: 40, generations: 60 };
    let search = spencer_search(&Stage::new(&g).with_water(&water), &area, &optimiser, &width(0.5)).unwrap();
    assert!(search.best.fs >= 1.24 && search.best.fs <= 1.27, "F = {}, plane {:?}", search.best.fs, search.best.plane);
    assert!(!search.on_edge(), "{:?}", search.values);
    assert_eq!(search.trials.len(), 40 * 61);
}

fn acads_1a() -> Geometry {
    one_soil(
        Soil::new("soil", 20.0, 20.0, mc(3.0, 19.6)),
        &[(20.0, 20.0), (70.0, 20.0), (70.0, 35.0), (50.0, 35.0), (30.0, 25.0), (20.0, 25.0)],
    )
}

fn three_points() -> SpencerArea {
    SpencerArea {
        points: vec![
            SearchPoint { from: (22.0, 25.0), to: (29.5, 25.0) },
            SearchPoint { from: (37.0, 20.5), to: (37.0, 24.8) },
            SearchPoint { from: (51.0, 35.0), to: (62.0, 35.0) },
        ],
    }
}

/// A slip plane of three points on ACADS 1(a): every combination of 31
/// values per point by brute force, and the optimiser for ten seeds. The
/// optimiser may end below the best point of the grid, by what the factor
/// of safety changes over one grid step, and not above it. The lowest
/// value lies at the end of the lines of the first two points (the entry
/// wants to be at the toe), and the search says so.
#[test]
fn the_optimiser_finds_the_brute_force_minimum() {
    let g = acads_1a();
    let stage = Stage::new(&g);
    let (area, settings) = (three_points(), width(0.5));
    let n = 31;
    let mut lowest = f64::INFINITY;
    let mut neighbours = Vec::new();
    for i in 0..n {
        for j in 0..n {
            for k in 0..n {
                let values = [i, j, k].map(|v| v as f64 / (n - 1) as f64);
                let Some(points) = area.plane(&stage, &values) else { continue };
                if let Ok(r) = spencer(&stage, &SlipPlane::polyline(&points).unwrap(), &settings) {
                    if r.fs < lowest {
                        lowest = r.fs;
                    }
                    neighbours.push(r.fs);
                }
            }
        }
    }
    assert_eq!(neighbours.len(), n * n * n);
    assert!(lowest > 0.9 && lowest < 1.2, "brute force {lowest}");
    let mut found = Vec::new();
    for seed in 0..10 {
        let optimiser = Optimiser { seed, population: 30, generations: 60 };
        let search = spencer_search(&stage, &area, &optimiser, &settings).unwrap();
        assert!(search.best.fs <= lowest * 1.0005, "seed {seed}: {} against {lowest}", search.best.fs);
        assert!(search.best.fs >= lowest * 0.99, "seed {seed}: {} against {lowest}", search.best.fs);
        assert_eq!(search.on_bound, [true, true, false], "seed {seed}: {:?}", search.values);
        found.push(search.best.fs);
    }
    let (lo, hi) = found.iter().fold((f64::MAX, f64::MIN), |r, &f| (r.0.min(f), r.1.max(f)));
    assert!(hi - lo < 1e-3 * lo, "seeds give {found:?}");
}

/// The same seed gives the same search, slip plane by slip plane; another
/// seed gives another.
#[test]
fn a_seed_fixes_the_search() {
    let g = acads_1a();
    let stage = Stage::new(&g);
    let run = |seed: u64| spencer_search(&stage, &three_points(), &Optimiser { seed, population: 12, generations: 15 }, &width(0.5)).unwrap();
    let (a, b, c) = (run(7), run(7), run(8));
    assert_eq!(a, b);
    assert_ne!(a.trials, c.trials);
    assert_eq!(a.trials.len(), 12 * 16);
    // the overview holds the best slip plane
    let lowest = a.trials.iter().filter_map(|t| t.outcome.ok()).fold(f64::INFINITY, f64::min);
    assert_eq!(lowest, a.best.fs);
    assert_eq!(a.values.len(), 3);
}

#[test]
fn search_input_is_checked() {
    let g = acads_1a();
    let stage = Stage::new(&g);
    let refused = |area: &SpencerArea, optimiser: &Optimiser, needle: &str| match spencer_search(&stage, area, optimiser, &width(0.5)) {
        Err(Error::InvalidInput(msg)) => assert!(msg.contains(needle), "'{msg}' does not mention '{needle}'"),
        other => panic!("expected an input error with '{needle}', got {other:?}"),
    };
    let ok = Optimiser::default();
    refused(&SpencerArea { points: three_points().points[..1].to_vec() }, &ok, "at least 2 points");
    let mut nan = three_points();
    nan.points[1].to.1 = f64::NAN;
    refused(&nan, &ok, "search point 1");
    refused(&three_points(), &Optimiser { population: 3, ..ok }, "population");
    refused(&three_points(), &Optimiser { generations: 0, ..ok }, "generations");
    refused(&three_points(), &Optimiser { population: 100_000, generations: 100, ..ok }, "5 million");

    // an area in which x cannot increase: no slip plane, and that is said
    let backwards = SpencerArea {
        points: vec![SearchPoint { from: (60.0, 35.0), to: (65.0, 35.0) }, SearchPoint { from: (24.0, 25.0), to: (28.0, 25.0) }],
    };
    match spencer_search(&stage, &backwards, &Optimiser { population: 8, generations: 3, ..ok }, &width(0.5)) {
        Err(Error::NoSlipPlane(msg)) => assert!(msg.contains("none of the 32 slip planes"), "{msg}"),
        other => panic!("expected no slip plane, got {other:?}"),
    }
}

#[test]
fn constraints_and_direction_reject_a_slip_plane() {
    let g = acads_1a();
    let stage = Stage::new(&g);
    let plane = SlipPlane::polyline(&[(27.0, 25.0), (38.0, 23.0), (56.0, 35.0)]).unwrap();
    let with = |s: Settings| spencer(&stage, &plane, &s).map(|r| r.fs);
    assert!(with(width(0.5)).is_ok());
    assert_eq!(with(Settings { direction: Direction::Right, ..width(0.5) }), Err(Error::Rejected(Reject::WrongDirection)));
    assert_eq!(with(Settings { min_depth: 20.0, ..width(0.5) }), Err(Error::Rejected(Reject::TooShallow)));
    assert_eq!(with(Settings { min_length: 100.0, ..width(0.5) }), Err(Error::Rejected(Reject::TooShort)));
    // level ground: nothing drives
    let flat = SlipPlane::polyline(&[(52.0, 35.0), (58.0, 31.0), (64.0, 35.0)]).unwrap();
    assert_eq!(spencer(&stage, &flat, &width(0.5)).map(|r| r.fs), Err(Error::Rejected(Reject::NoDrivingMoment)));
}
