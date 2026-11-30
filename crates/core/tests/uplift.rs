//! Uplift-Van on one slip plane and its search.
//!
//! - the reduction to Bishop (tier 1 of `docs/requirements.md`)
//! - a hand calculation: closed forms for the moments and the arcs
//! - a slope under water against the same slope with its submerged weight
//! - uplift below a clay layer: the three equilibrium equations
//! - the optimiser against brute force

use slipplane2d::{
    bishop, uplift_van, uplift_van_search, Circle, Direction, DualCircle, Error, Geometry, Interval, Optimiser, Polygon,
    Polyline, ReferenceLine, Reject, Settings, Soil, Stage, Strength, UpliftVanArea, UpliftVanResult, Water, GAMMA_W,
};

fn width(w: f64) -> Settings {
    Settings { max_slice_width: w, ..Settings::default() }
}

fn one_soil(soil: Soil, points: &[(f64, f64)]) -> Geometry {
    Geometry::new(vec![soil], vec![Polygon::new(0, points)]).unwrap()
}

/// Outline of ACADS problem 1: a 1:2 slope, 10 m high.
const ACADS: [(f64, f64); 6] = [(20.0, 20.0), (70.0, 20.0), (70.0, 35.0), (50.0, 35.0), (30.0, 25.0), (20.0, 25.0)];

fn mirrored(points: &[(f64, f64)]) -> Vec<(f64, f64)> {
    points.iter().rev().map(|&(x, y)| (-x, y)).collect()
}

/// Two equal circles on one centre: no horizontal part.
fn twice(c: Circle) -> DualCircle {
    DualCircle { xl: c.xc, yl: c.yc, xr: c.xc, yr: c.yc, tangent: c.yc - c.r }
}

#[test]
fn equal_circles_without_a_horizontal_part_give_bishop() {
    // The centre lies above the toe, a vertex of the geometry, so that
    // both methods cut the same slices. The two bars are one, their
    // forces cancel, and what is left is Bishop's moment equation.
    let circle = Circle { xc: 30.0, yc: 46.0, r: 23.0 };
    let w = Water::new(Polyline::new("phreatic", &[(20.0, 24.0), (30.0, 24.0), (50.0, 30.0), (70.0, 32.0)]).unwrap());
    for strength in [Strength::mohr_coulomb(5.0, 25.0), Strength::su(30.0), Strength::mohr_coulomb(0.0, 32.0)] {
        let g = one_soil(Soil::new("soil", 18.0, 20.0, strength), &ACADS);
        for stage in [Stage::new(&g), Stage::new(&g).with_water(&w)] {
            let b = bishop(&stage, circle, &width(0.5)).unwrap();
            let u = uplift_van(&stage, twice(circle), &width(0.5)).unwrap();
            assert!((u.fs - b.fs).abs() < 1e-7, "{} against Bishop {}", u.fs, b.fs);
            assert_eq!(u.direction, b.direction);
            assert_eq!((u.n_middle, u.slices.len()), (0, b.slices.len()));
            assert!((u.force_left - u.force_right).abs() < 1e-6 * u.force_left.abs().max(1.0));
            assert!((u.arm_left - u.arm_right).abs() < 1e-7 && u.water_left == u.water_right);
            for (a, b) in u.slices.iter().zip(&b.slices) {
                assert!((a.tau - b.tau).abs() < 1e-6 && a.slice == b.slice);
            }
        }
    }
}

/// A fill 4 m high with a vertical face at x = 0, on level ground.
fn step(soil: Soil) -> Geometry {
    one_soil(soil, &[(-30.0, -10.0), (30.0, -10.0), (30.0, 4.0), (0.0, 4.0), (0.0, 0.0), (-30.0, 0.0)])
}

const STEP_PLANE: DualCircle = DualCircle { xl: -6.0, yl: 3.0, xr: 3.0, yr: 8.0, tangent: -5.0 };

/// The hand calculation for `STEP_PLANE` in `step` with unit weight
/// `gamma` and undrained strength `su`: F, the forces on the left and the
/// right bar, and the height of the force on the right (active) bar.
fn by_hand(gamma: f64, su: f64) -> (f64, f64, f64, f64) {
    let p = STEP_PLANE;
    let (rl, rr) = (p.yl - p.tangent, p.yr - p.tangent);
    // half-widths of the two circular parts at the surface (0 and 4)
    let (al, ar) = ((rl * rl - p.yl * p.yl).sqrt(), (rr * rr - (p.yr - 4.0f64).powi(2)).sqrt());
    // moment of the weight about the centre: gamma * integral of
    // t * (surface - yc + sqrt(R^2 - t^2)) dt from 0 to a
    let moment = |a: f64, r: f64, drop: f64| gamma * (-drop * a * a / 2.0 + (r.powi(3) - (r * r - a * a).powf(1.5)) / 3.0);
    let m_r = moment(ar, rr, p.yr - 4.0);
    let m_l = -moment(al, rl, p.yl);
    // strength along the two arcs and the horizontal part
    let (s_l, s_r, s_m) = (su * rl * (al / rl).asin(), su * rr * (ar / rr).asin(), su * (p.xr - p.xl));
    let arm_l = (0.0 - p.tangent) / 3.0;
    let d_l = rl - arm_l;
    let solve = |arm_r: f64| {
        let d_r = rr - arm_r;
        let fs = (rl * s_l / d_l + s_m + rr * s_r / d_r) / (m_r / d_r + m_l / d_l);
        (fs, (rl * s_l / fs - m_l) / d_l, (m_r - rr * s_r / fs) / d_r)
    };
    // moments on the middle part about the tangent line: I_r arm_r = I_l arm_l
    let rest = |arm_r: f64| {
        let (_, i_l, i_r) = solve(arm_r);
        i_r * arm_r - i_l * arm_l
    };
    let (mut lo, mut hi) = (0.0, 9.0);
    assert!(rest(lo) < 0.0 && rest(hi) > 0.0);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if rest(mid) < 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let (fs, i_l, i_r) = solve(lo);
    (fs, i_l, i_r, lo)
}

#[test]
fn undrained_soil_by_hand() {
    let (gamma, su) = (16.0, 12.0);
    let (fs, i_l, i_r, arm_r) = by_hand(gamma, su);
    assert!(fs > 0.5 && fs < 2.0 && i_l > 0.0 && i_r > 0.0, "by hand: F {fs}, forces {i_l} and {i_r}");
    let g = step(Soil::new("clay", gamma, gamma, Strength::su(su)));
    let r = uplift_van(&Stage::new(&g), STEP_PLANE, &width(0.01)).unwrap();
    assert!((r.fs / fs - 1.0).abs() < 1e-5, "{} against {fs} by hand", r.fs);
    assert_eq!(r.direction, Direction::Left);
    assert!((r.force_left / i_l - 1.0).abs() < 1e-4 && (r.force_right / i_r - 1.0).abs() < 1e-4);
    assert!((r.arm_left - 5.0 / 3.0).abs() < 1e-12 && (r.arm_right - arm_r).abs() < 1e-4, "arm {} against {arm_r}", r.arm_right);
    assert!(!r.arm_limited && !r.tension);
    // the horizontal part: 9 m of su, and the three parts in order
    let middle = &r.slices[r.n_left..r.n_left + r.n_middle];
    assert!((middle.iter().map(|s| s.slice.base_length).sum::<f64>() - 9.0).abs() < 1e-9);
    assert!(middle.iter().all(|s| s.slice.alpha == 0.0 && s.slice.base_mid == -5.0));
    assert!(r.slices[..r.n_left].iter().all(|s| s.slice.x_right <= -6.0 + 1e-9));
    assert!(r.slices[r.n_left + r.n_middle..].iter().all(|s| s.slice.x_left >= 3.0 - 1e-9));
    // horizontal equilibrium of the middle part
    assert!((r.force_left + 9.0 * su / r.fs - r.force_right).abs() < 1e-6 * r.force_right);
    // coarse slices come close: only the chords differ
    let coarse = uplift_van(&Stage::new(&g), STEP_PLANE, &width(0.5)).unwrap();
    assert!((coarse.fs / fs - 1.0).abs() < 2e-3 && (coarse.fs - fs).abs() > (r.fs - fs).abs());
}

#[test]
fn a_mirrored_case_slides_the_other_way_with_the_same_factor() {
    let soil = || Soil::new("soil", 17.0, 19.0, Strength::mohr_coulomb(3.0, 22.0));
    let outline = [(-30.0, -10.0), (30.0, -10.0), (30.0, 4.0), (8.0, 4.0), (0.0, 0.0), (-30.0, 0.0)];
    let level = |pts: &[(f64, f64)]| Water::new(Polyline::new("phreatic", pts).unwrap());
    let (g, w) = (one_soil(soil(), &outline), level(&[(-30.0, -1.0), (0.0, -1.0), (10.0, 2.0), (30.0, 3.0)]));
    let (gm, wm) = (one_soil(soil(), &mirrored(&outline)), level(&[(-30.0, 3.0), (-10.0, 2.0), (0.0, -1.0), (30.0, -1.0)]));
    let p = DualCircle { xl: -4.0, yl: 4.0, xr: 5.0, yr: 9.0, tangent: -4.0 };
    let pm = DualCircle { xl: -5.0, yl: 9.0, xr: 4.0, yr: 4.0, tangent: -4.0 };
    let a = uplift_van(&Stage::new(&g).with_water(&w), p, &width(0.25)).unwrap();
    let b = uplift_van(&Stage::new(&gm).with_water(&wm), pm, &width(0.25)).unwrap();
    assert!((a.fs - b.fs).abs() < 1e-7, "{} and {}", a.fs, b.fs);
    assert_eq!((a.direction, b.direction), (Direction::Left, Direction::Right));
    assert!((a.arm_right - b.arm_left).abs() < 1e-6 && (a.force_left - b.force_right).abs() < 1e-6 * a.force_left.abs());
    assert_eq!((a.n_left, a.n_middle), (b.slices.len() - b.n_left - b.n_middle, b.n_middle));
    // asking for the other direction rejects the slip plane
    let left = Settings { direction: Direction::Left, ..width(0.25) };
    assert_eq!(uplift_van(&Stage::new(&gm).with_water(&wm), pm, &left), Err(Error::Rejected(Reject::WrongDirection)));
}

#[test]
fn under_water_the_soil_has_its_submerged_weight() {
    // Standing water above the whole slope: the water on the surface, on
    // the bars and at the base together is the buoyancy of the body. What
    // differs is the water pressure on the chords, which the moment about
    // a centre leaves out: second order in the slice width.
    let outline = [(-30.0, -10.0), (30.0, -10.0), (30.0, 4.0), (8.0, 4.0), (0.0, 0.0), (-30.0, 0.0)];
    let p = DualCircle { xl: -4.0, yl: 4.0, xr: 5.0, yr: 9.0, tangent: -4.0 };
    let w = Water::new(Polyline::new("phreatic", &[(-30.0, 6.0), (30.0, 6.0)]).unwrap());
    for strength in [Strength::mohr_coulomb(2.0, 24.0), Strength::su(9.0)] {
        let wet = one_soil(Soil::new("soil", 16.0, 18.0, strength.clone()), &outline);
        let dry = one_soil(Soil::new("soil", 18.0 - GAMMA_W, 18.0, strength), &outline);
        let a = uplift_van(&Stage::new(&wet).with_water(&w), p, &width(0.02)).unwrap();
        let b = uplift_van(&Stage::new(&dry), p, &width(0.02)).unwrap();
        assert!((a.fs / b.fs - 1.0).abs() < 2e-4, "{} under water, {} with the submerged weight", a.fs, b.fs);
        assert!(a.water_left > 0.0 && a.water_right > a.water_left && b.water_left == 0.0);
        // the bars carry the same effective force
        assert!((a.force_right / b.force_right - 1.0).abs() < 2e-3 && (a.arm_right - b.arm_right).abs() < 2e-3);
    }
}

/// A dike of clay on a clay layer 4 m thick over sand, with the polder
/// to the left. The head in the sand is `head`; the phreatic line is at
/// the ground level of the polder.
fn dike_on_clay(head: f64) -> (Geometry, Water) {
    let clay = Soil::new("clay", 14.0, 14.0, Strength::mohr_coulomb(0.0, 25.0));
    let sand = Soil::new("sand", 18.0, 20.0, Strength::mohr_coulomb(0.0, 32.0));
    let g = Geometry::new(
        vec![clay, sand],
        vec![
            Polygon::new(0, &[(-40.0, -4.0), (40.0, -4.0), (40.0, 5.0), (15.0, 5.0), (0.0, 0.0), (-40.0, 0.0)]),
            Polygon::new(1, &[(-40.0, -12.0), (40.0, -12.0), (40.0, -4.0), (-40.0, -4.0)]),
        ],
    )
    .unwrap();
    let line = |pts: &[(f64, f64)]| Polyline::new("line", pts).unwrap();
    let w = Water::new(line(&[(-40.0, 0.0), (40.0, 0.0)]))
        .with_reference_lines(vec![ReferenceLine::new(line(&[(-40.0, -4.0), (40.0, -4.0)]), line(&[(-40.0, head), (40.0, head)]))])
        .unwrap();
    (g, w)
}

/// What is left of the three equilibrium equations of the module, as a
/// fraction of the largest force in them.
fn rest_of_equilibrium(stage: &Stage, r: &UpliftVanResult) -> f64 {
    let (p, s) = (r.plane, if r.direction == Direction::Left { 1.0 } else { -1.0 });
    let (left, right) = (p.left(), p.right());
    let part = |from: usize, to: usize, c: Circle| {
        let slices = &r.slices[from..to];
        let moment: f64 = slices
            .iter()
            .map(|a| {
                let sl = &a.slice;
                sl.weight * (sl.x_weight - c.xc) + sl.water_vx - sl.water_v * c.xc + sl.water_hy - sl.water_h * c.yc
            })
            .sum();
        (moment, slices.iter().map(|a| a.tau * a.slice.base_length).sum::<f64>())
    };
    let n = r.slices.len();
    let (m_l, s_l) = part(0, r.n_left, left);
    let (_, s_m) = part(r.n_left, r.n_left + r.n_middle, left);
    let (m_r, s_r) = part(r.n_left + r.n_middle, n, right);
    let h_m: f64 = r.slices[r.n_left..r.n_left + r.n_middle].iter().map(|a| a.slice.water_h).sum();
    // the pore water on a bar: the pressure of the stage, by the trapezium rule
    let bar = |x: f64, yc: f64| -> (f64, f64) {
        let Some(water) = stage.water else { return (0.0, 0.0) };
        let top = stage.geometry.surface_y(x).unwrap();
        let steps = 20_000;
        let dy = (top - p.tangent) / steps as f64;
        let (mut force, mut moment) = (0.0, 0.0);
        for i in 0..steps {
            let y = p.tangent + (i as f64 + 0.5) * dy;
            let u = water.pore_pressure(stage.geometry, x, y).unwrap();
            force += u * dy;
            moment += u * dy * (yc - y);
        }
        (force, moment)
    };
    let ((pw_l, a_l), (pw_r, a_r)) = (bar(p.xl, left.yc), bar(p.xr, right.yc));
    assert!((pw_l - r.water_left).abs() < 1e-4 * pw_l.max(1.0) && (pw_r - r.water_right).abs() < 1e-4 * pw_r.max(1.0));
    let rest = [
        m_r - s * right.r * s_r / r.fs - r.force_right * (right.r - r.arm_right) - a_r,
        m_l - s * left.r * s_l / r.fs + r.force_left * (left.r - r.arm_left) + a_l,
        r.force_left + pw_l + s * s_m / r.fs + h_m - r.force_right - pw_r,
    ];
    let scale = [m_r.abs() / right.r, m_l.abs() / left.r, r.force_right.abs() + pw_r];
    rest.iter().zip(scale).map(|(a, b)| a.abs() / b).fold(0.0, f64::max)
}

#[test]
fn uplift_takes_the_strength_of_the_horizontal_part() {
    // In the polder the clay weighs 14 * 4 = 56 kPa on the sand. A head
    // of -4 + 56 / 9.81 lifts it: no effective stress at the base of the
    // clay, so no strength there.
    let lift = -4.0 + 56.0 / GAMMA_W;
    let p = DualCircle { xl: -8.0, yl: 3.0, xr: 12.0, yr: 9.0, tangent: -4.0 };
    let mut factors = Vec::new();
    for head in [0.0, 0.5 * lift, lift] {
        let (g, w) = dike_on_clay(head);
        let stage = Stage::new(&g).with_water(&w);
        let r = uplift_van(&stage, p, &width(0.25)).unwrap();
        assert!(rest_of_equilibrium(&stage, &r) < 1e-4, "head {head}: {}", rest_of_equilibrium(&stage, &r));
        assert_eq!(r.direction, Direction::Left);
        let middle = &r.slices[r.n_left..r.n_left + r.n_middle];
        assert!(middle.iter().all(|s| s.slice.soil == 0), "the tangent line is the base of the clay");
        if head == lift {
            for s in middle.iter().filter(|s| s.slice.x_right <= 0.0) {
                assert!(s.strength.sigma_v_eff.abs() < 1e-9 && s.tau.abs() < 1e-9, "x = {}: tau {}", s.slice.x_mid, s.tau);
            }
            assert!(middle.iter().filter(|s| s.slice.x_left >= 0.0).all(|s| s.tau > 0.0), "below the dike the clay is not lifted");
        }
        factors.push(r.fs);
    }
    assert!(factors[0] > factors[1] && factors[1] > factors[2], "{factors:?}");
    assert!(factors[2] < 0.75 * factors[0], "uplift costs a quarter of the factor of safety and more: {factors:?}");
}

#[test]
fn slip_planes_that_cannot_be_computed_are_rejected() {
    let g = step(Soil::new("clay", 16.0, 16.0, Strength::su(12.0)));
    let stage = Stage::new(&g);
    let rejected = |p: DualCircle| match uplift_van(&stage, p, &width(0.5)) {
        Err(Error::Rejected(why)) => why,
        other => panic!("expected a rejection, got {other:?}"),
    };
    // the horizontal part comes out of the face of the fill: the body
    // starts there and has no part on the left circle
    assert_eq!(rejected(DualCircle { xl: -3.0, yl: 6.0, xr: 5.0, yr: 8.0, tangent: 2.0 }), Reject::NotBothCircles);
    // wholly above the ground
    assert_eq!(rejected(DualCircle { xl: -20.0, yl: 9.0, xr: -15.0, yr: 9.0, tangent: 1.0 }), Reject::NoSoil);
    // through the base and through a side of the model
    assert_eq!(rejected(DualCircle { xl: -6.0, yl: 3.0, xr: 3.0, yr: 8.0, tangent: -11.0 }), Reject::LeavesModel);
    assert_eq!(rejected(DualCircle { xl: -6.0, yl: 3.0, xr: 20.0, yr: 12.0, tangent: -5.0 }), Reject::LeavesModel);
    // level ground on both sides of a symmetric slip plane: nothing drives it
    let flat = one_soil(Soil::new("clay", 16.0, 16.0, Strength::su(12.0)), &[(-30.0, -10.0), (30.0, -10.0), (30.0, 0.0), (-30.0, 0.0)]);
    let level = DualCircle { xl: -3.0, yl: 4.0, xr: 3.0, yr: 4.0, tangent: -4.0 };
    assert_eq!(uplift_van(&Stage::new(&flat), level, &width(0.5)), Err(Error::Rejected(Reject::NoDrivingMoment)));
    // the constraints of the settings
    let deep = Settings { min_depth: 20.0, ..width(0.5) };
    let long = Settings { min_length: 100.0, ..width(0.5) };
    assert_eq!(uplift_van(&stage, STEP_PLANE, &deep), Err(Error::Rejected(Reject::TooShallow)));
    assert_eq!(uplift_van(&stage, STEP_PLANE, &long), Err(Error::Rejected(Reject::TooShort)));
}

#[test]
fn input_is_checked() {
    let g = step(Soil::new("clay", 16.0, 16.0, Strength::su(12.0)));
    let stage = Stage::new(&g);
    let invalid = |p: DualCircle, part: &str| match uplift_van(&stage, p, &width(0.5)) {
        Err(Error::InvalidInput(msg)) => assert!(msg.contains(part), "'{msg}' does not mention '{part}'"),
        other => panic!("expected invalid input, got {other:?}"),
    };
    invalid(DualCircle { xl: f64::NAN, ..STEP_PLANE }, "not finite");
    invalid(DualCircle { yl: -5.0, ..STEP_PLANE }, "above the tangent line");
    invalid(DualCircle { yr: -6.0, ..STEP_PLANE }, "above the tangent line");
    invalid(DualCircle { xr: -7.0, ..STEP_PLANE }, "left of the left centre");
    assert!(matches!(uplift_van(&stage, STEP_PLANE, &width(0.0)), Err(Error::InvalidInput(_))));

    let fixed = |v: f64| Interval { min: v, max: v };
    let good = UpliftVanArea {
        xl: Interval { min: -10.0, max: -2.0 },
        yl: fixed(3.0),
        xr: Interval { min: 0.0, max: 8.0 },
        yr: fixed(8.0),
        tangent: Interval { min: -8.0, max: -2.0 },
    };
    let search = |area: UpliftVanArea, optimiser: Optimiser, part: &str| match uplift_van_search(&stage, &area, &optimiser, &width(0.5)) {
        Err(Error::InvalidInput(msg)) => assert!(msg.contains(part), "'{msg}' does not mention '{part}'"),
        other => panic!("expected invalid input, got {:?}", other.map(|s| s.best.fs)),
    };
    let default = Optimiser::default();
    search(UpliftVanArea { xl: Interval { min: 1.0, max: 0.0 }, ..good }, default, "left centre, x: the maximum");
    search(UpliftVanArea { tangent: Interval { min: f64::NEG_INFINITY, max: 0.0 }, ..good }, default, "tangent line: the bounds");
    search(UpliftVanArea { yr: fixed(-9.0), ..good }, default, "above the tangent line");
    search(UpliftVanArea { xr: Interval { min: -30.0, max: -20.0 }, ..good }, default, "lies left of");
    search(good, Optimiser { population: 3, ..default }, "population");
    search(good, Optimiser { generations: 0, ..default }, "generations");
    // an area without a slip plane that can be computed is not bad input
    let above = UpliftVanArea { yl: fixed(30.0), yr: fixed(30.0), tangent: Interval { min: 10.0, max: 20.0 }, ..good };
    let small = Optimiser { seed: 1, population: 8, generations: 3 };
    assert!(matches!(uplift_van_search(&stage, &above, &small, &width(0.5)), Err(Error::NoSlipPlane(_))));
}

/// The search area of the two search tests: the height of both centres
/// is fixed, so that brute force has three values to go through.
fn three_values() -> UpliftVanArea {
    let fixed = |v: f64| Interval { min: v, max: v };
    UpliftVanArea {
        xl: Interval { min: -14.0, max: -2.0 },
        yl: fixed(3.0),
        xr: Interval { min: 0.0, max: 12.0 },
        yr: fixed(9.0),
        tangent: Interval { min: -9.0, max: -1.0 },
    }
}

#[test]
fn the_optimiser_finds_the_brute_force_minimum() {
    let (g, w) = dike_on_clay(-4.0 + 56.0 / GAMMA_W);
    let stage = Stage::new(&g).with_water(&w);
    let (area, settings) = (three_values(), width(0.5));
    let n = 25;
    let (mut lowest, mut computed) = (f64::INFINITY, 0);
    for i in 0..n {
        for j in 0..n {
            for k in 0..n {
                let v = [i, j, k].map(|v| v as f64 / (n - 1) as f64);
                if let Ok(r) = uplift_van(&stage, area.plane(&[v[0], 0.0, v[1], 0.0, v[2]]), &settings) {
                    lowest = lowest.min(r.fs);
                    computed += 1;
                }
            }
        }
    }
    assert!(computed > n * n * n / 2, "{computed} of {} slip planes computed", n * n * n);
    assert!(lowest > 0.3 && lowest < 1.5, "brute force {lowest}");
    let mut found = Vec::new();
    for seed in 0..10 {
        let optimiser = Optimiser { seed, population: 30, generations: 60 };
        let search = uplift_van_search(&stage, &area, &optimiser, &settings).unwrap();
        assert!(search.best.fs <= lowest * 1.0005, "seed {seed}: {} against {lowest}", search.best.fs);
        assert!(search.best.fs >= lowest * 0.98, "seed {seed}: {} against {lowest}", search.best.fs);
        assert!(!search.on_bound[1] && !search.on_bound[3], "a fixed value is not on a bound");
        assert_eq!(search.trials.len(), 30 * 61);
        found.push(search.best.fs);
    }
    let (lo, hi) = found.iter().fold((f64::MAX, f64::MIN), |r, &f| (r.0.min(f), r.1.max(f)));
    assert!(hi - lo < 2e-3 * lo, "seeds give {found:?}");
}

#[test]
fn a_seed_fixes_the_search() {
    let (g, w) = dike_on_clay(-4.0 + 56.0 / GAMMA_W);
    let stage = Stage::new(&g).with_water(&w);
    let area = UpliftVanArea { yl: Interval { min: 1.0, max: 8.0 }, yr: Interval { min: 6.0, max: 14.0 }, ..three_values() };
    let run = |seed: u64| uplift_van_search(&stage, &area, &Optimiser { seed, population: 20, generations: 25 }, &width(0.5)).unwrap();
    let (a, b, c) = (run(3), run(3), run(4));
    assert_eq!(a, b);
    assert_ne!(a.values, c.values);
    // five free values find a slip plane at least as low as three
    let three = uplift_van_search(&stage, &three_values(), &Optimiser { seed: 3, population: 20, generations: 25 }, &width(0.5)).unwrap();
    assert!(a.best.fs < three.best.fs * 1.02, "{} with five values, {} with three", a.best.fs, three.best.fs);
    assert_eq!(a.best.plane, area.plane(&a.values));
}
