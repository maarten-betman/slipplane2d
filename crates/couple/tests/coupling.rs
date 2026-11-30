//! The coupling with isotache1d: settled geometry, unit weights, pore
//! pressure and undrained shear strength of a stage against the state of
//! the settlement run they come from, and the run over time.

use isotache1d::examples::{example_section, EXAMPLE_DT0, EXAMPLE_DT_MAX, EXAMPLE_GROWTH};
use isotache1d::{
    Bottom, Consolidation, Material, Precon, Section, SectionLayer, SectionState, StrainType, StripLoad, YieldStress,
};
use slipplane2d::{
    base_strength, bishop, bishop_search, forbidden_line, slices, spencer, uplift_van, BaseStrength, BishopGrid, Direction,
    DualCircle, Interval, Loads, Model, Optimiser, Range, SearchPoint, Settings, Slice, SlipPlane, SoilConsolidation, SpencerArea,
    Stage, StageData, State, StateKind, StatePoint, Strength, UniformLoad, UpliftVanArea, Water, GAMMA_W,
};
use slipplane_couple::*;

const S: f64 = 0.3;
const M: f64 = 0.8;
const Q: f64 = 36.0;
const H: f64 = 6.0;

fn mc(c: f64, phi: f64) -> Strength {
    Strength::MohrCoulomb { c, phi, psi: None }
}

fn fill() -> FillSoil {
    FillSoil { name: "fill".into(), gamma_unsat: 18.0, gamma_sat: 20.0, strength: mc(0.0, 32.5), strength_above: None }
}

/// 6 m of clay with the water table at the surface, under 2 m of fill
/// that is much wider than the model: every vertical is the same.
fn wide_section(precon: Precon, c: f64) -> Section {
    let clay = isotache1d::Soil {
        name: "clay".into(),
        gamma_unsat: 15.0,
        gamma_sat: 15.0,
        model: Material::abc(0.01, 0.1, c),
        kv: Some(1e-4),
        kh: Some(1e-4),
        cv: None,
        ch: None,
        ck: None,
        precon,
        shansep: None,
    };
    Section {
        surface: vec![(-60.0, 0.0), (60.0, 0.0)],
        layers: vec![SectionLayer { soil: clay, base: vec![(-60.0, -H), (60.0, -H)], head_base: None }],
        phreatic_level: 0.0,
        strain: StrainType::Natural,
        consolidation: Consolidation::Darcy,
        bottom: Bottom::Drained,
        drains: None,
        loads: vec![StripLoad::uniform(0.0, -3000.0, 3000.0, Q).with_fill(18.0, 20.0)],
        submergence: true,
        ck_natural_strain: false,
        yield_stress: YieldStress::MaxStress,
        dz: 0.25,
        tau0: 1.0,
    }
}

fn wide_coupling() -> Coupling {
    Coupling {
        fill: fill(),
        soils: vec![SoilStrength { name: "clay".into(), strength: Strength::Shansep { s: S, m: M }, strength_above: None }],
        su_stress: SuStress::Settlement,
        tau_ref: None,
        max_spacing: 5.0,
        x_min: Some(-20.0),
        x_max: Some(20.0),
        merge: DEFAULT_MERGE,
        max_band: DEFAULT_MAX_BAND,
    }
}

/// The states of the wide section at `times`.
fn states(section: &Section, coupling: &Coupling, times: &[f64]) -> Vec<SectionState> {
    let xs = coupling.verticals(section).unwrap();
    let res = section.run(&xs, times, 1e-3, 1.1, 100.0).unwrap();
    (0..times.len()).map(|it| res.state(section, it).unwrap()).collect()
}

/// Slices of a circle that passes through the clay, with their strength
/// by both routes.
fn clay_slices(model: &StageModel) -> Vec<(Slice, BaseStrength, BaseStrength)> {
    let plane = SlipPlane::circle(0.0, 8.0, 12.5).unwrap();
    let all = slices(&model.geometry, &plane, Some(&model.water), 0.5, &[]).unwrap();
    let out: Vec<_> = all
        .into_iter()
        .filter(|s| model.geometry.soils()[s.soil].name.starts_with("clay"))
        .map(|s| {
            let a = base_strength(&model.geometry, Some(&model.water), Some(&model.state), &s).unwrap();
            let b = base_strength(&model.geometry, Some(&model.water), Some(&model.other_state), &s).unwrap();
            (s, a, b)
        })
        .collect();
    assert!(out.len() > 20);
    out
}

fn area(points: &[slipplane2d::Point]) -> f64 {
    let n = points.len();
    (0..n).map(|i| points[i].x * points[(i + 1) % n].y - points[(i + 1) % n].x * points[i].y).sum::<f64>().abs() / 2.0
}

/// Weight of the saturated soil of every polygon whose soil name starts
/// with `name` [kN/m], and its area.
fn saturated_weight(model: &StageModel, name: &str) -> (f64, f64) {
    let (mut weight, mut total) = (0.0, 0.0);
    for p in model.geometry.polygons() {
        let soil = &model.geometry.soils()[p.soil];
        if soil.name.starts_with(name) {
            weight += area(&p.points) * soil.gamma_sat;
            total += area(&p.points);
        }
    }
    (weight, total)
}

/// Under a wide load with submergence the two models carry the same
/// total stress (C8): the stability model weighs the settled soil and the
/// water above a point, isotache1d adds the load and takes off the relief
/// by submergence. The difference left is the unit weight, which is one
/// value per band of a layer here and one per cell there: at most
/// `gamma_w * band * (largest - smallest strain) / 4`, and nothing at the
/// base of the layer.
#[test]
fn wide_load_gives_the_total_stress_of_the_settlement_run() {
    let (section, coupling) = (wide_section(Precon::Ocr(1.0), 0.004), wide_coupling());
    for state in states(&section, &coupling, &[20.0, 1e4]) {
        let model = build_stage(&section, &state, &coupling).unwrap();
        let cells = &state.verticals[0].cells;
        let lin: Vec<f64> = cells.iter().map(|c| 1.0 - (-c.eps).exp()).collect();
        let spread = lin.iter().cloned().fold(f64::MIN, f64::max) - lin.iter().cloned().fold(f64::MAX, f64::min);
        let bound = GAMMA_W * DEFAULT_MAX_BAND * spread / 4.0 + 0.01;
        let check = model.stress_check;
        assert!(check.max_difference.abs() < bound, "t={}: {check:?}, bound {bound}", state.verticals[0].t);
        assert!(check.settlement > 30.0);

        // the lowest cell, by hand: initial stress, load, relief by
        // submergence, and the water it now has more above it
        let settlement = model.max_settlement.0;
        let last = &cells[cells.len() - 1];
        let relief = (18.0 - 20.0 + GAMMA_W) * settlement;
        let hand = 15.0 * last.z0 + Q - relief + GAMMA_W * (last.depth - last.z0);
        let y = -last.depth;
        let phreatic = model.water.phreatic().clone();
        let stability = model.geometry.total_vertical_stress(0.0, y, Some(&phreatic)).unwrap();
        assert!((stability - hand).abs() < 0.1, "base: stability {stability}, by hand {hand}");

        // geometry: the fill stands on the settled surface
        assert!(settlement > 0.05 && settlement < 2.0);
        assert!((model.geometry.surface_y(0.0).unwrap() - (Q / 18.0 - settlement)).abs() < 1e-9);
        assert!((model.geometry.base_y(0.0).unwrap() + H).abs() < 1e-9);

        // mass: the clay lost the weight of the water that left it
        let (weight, now) = saturated_weight(&model, "clay");
        let before = 40.0 * H;
        assert!((now - (before - 40.0 * settlement)).abs() < 1e-5);
        assert!((weight - (15.0 * before - GAMMA_W * (before - now))).abs() < 1e-9 * weight);
    }
}

/// Fill placed in water (the surface under water): the settlement case
/// has it as a load of its submerged weight, and fill above the water
/// level as fill. The stage draws both at their real height, and the two
/// models carry the same total stress, the free water included. By hand
/// at the lowest cell: water, soil, 4 m of submerged fill, 1.5 m of fill
/// above water less what settled below it.
#[test]
fn fill_placed_in_water_has_its_submerged_weight() {
    let f = fill();
    // the height of a load, by hand
    assert_eq!(fill_height(36.0, 0.0, &f), 2.0);
    assert_eq!(fill_height(36.0, -1.0, &f), 2.0);
    assert!((fill_height(2.0 * (20.0 - GAMMA_W), 4.0, &f) - 2.0).abs() < 1e-12);
    assert!((fill_height(4.0 * (20.0 - GAMMA_W) + 27.0, 4.0, &f) - 5.5).abs() < 1e-12);
    assert_eq!(fill_height(1e-9, 4.0, &f), 0.0);

    let depth = 4.0;
    let mut section = wide_section(Precon::Ocr(1.0), 0.004);
    section.surface = vec![(-60.0, -depth), (60.0, -depth)];
    section.layers[0].base = vec![(-60.0, -depth - H), (60.0, -depth - H)];
    let wet = depth * (20.0 - GAMMA_W);
    section.loads = vec![
        StripLoad::uniform(0.0, -3000.0, 3000.0, wet),
        StripLoad::uniform(0.0, -3000.0, 3000.0, 27.0).with_fill(18.0, 20.0),
    ];
    let coupling = wide_coupling();
    for state in states(&section, &coupling, &[20.0, 1e4]) {
        let model = build_stage(&section, &state, &coupling).unwrap();
        let cells = &state.verticals[0].cells;
        let lin: Vec<f64> = cells.iter().map(|c| 1.0 - (-c.eps).exp()).collect();
        let spread = lin.iter().cloned().fold(f64::MIN, f64::max) - lin.iter().cloned().fold(f64::MAX, f64::min);
        let bound = GAMMA_W * DEFAULT_MAX_BAND * spread / 4.0 + 0.01;
        let check = model.stress_check;
        assert!(check.max_difference.abs() < bound, "t={}: {check:?}, bound {bound}", state.verticals[0].t);

        let settlement = model.max_settlement.0;
        assert!(settlement > 0.05 && settlement < 1.5);
        assert!((model.geometry.surface_y(0.0).unwrap() - (1.5 - settlement)).abs() < 1e-9);

        let last = &cells[cells.len() - 1];
        let y = -depth - last.depth;
        let hand = GAMMA_W * depth + 15.0 * last.z0 + GAMMA_W * (last.depth - last.z0)   // water and soil before, and the water it now has more above it
            + wet + 27.0 - (18.0 - 20.0 + GAMMA_W) * settlement;                             // the fill, less the relief
        let phreatic = model.water.phreatic().clone();
        let stability = model.geometry.total_vertical_stress(0.0, y, Some(&phreatic)).unwrap();
        assert!((stability - hand).abs() < 0.1, "base: stability {stability}, by hand {hand}");
        assert!((last.sig_eff + last.u + GAMMA_W * (depth + last.depth) - hand).abs() < 0.1, "the settlement run");
    }
}

/// Pore pressure at the base of a slice: the static pressure at that
/// elevation plus the excess pore pressure of the cells around it,
/// interpolated by hand here.
#[test]
fn pore_pressure_is_static_plus_excess_at_the_settled_elevation() {
    let (section, coupling) = (wide_section(Precon::Ocr(1.0), 0.004), wide_coupling());
    let state = &states(&section, &coupling, &[20.0])[0];
    let model = build_stage(&section, state, &coupling).unwrap();
    let cells = &state.verticals[0].cells;
    let mut largest: f64 = 0.0;
    for (s, _, _) in clay_slices(&model) {
        let y = s.base_mid;
        let i = cells.partition_point(|c| -c.depth >= y);
        if i == 0 || i >= cells.len() {
            continue;
        }
        let (a, b) = (&cells[i - 1], &cells[i]);
        let w = (-a.depth - y) / (b.depth - a.depth);
        let excess = a.u + (b.u - a.u) * w;
        largest = largest.max(excess);
        assert!((s.u - (GAMMA_W * -y + excess)).abs() < 1e-9, "y={y}: u = {}", s.u);
    }
    // early in consolidation most of the load is still on the water (and
    // the creep of this normally consolidated clay adds to it)
    assert!(largest > 0.5 * Q && largest < 1.2 * Q, "largest excess {largest}");
}

/// The field is SHANSEP on the effective stress and the yield stress of
/// the cells of the settlement run, worked out by hand here. The other
/// route takes the effective stress from the slices; under a wide load the
/// two agree as far as the total stress does (`su` goes with `s'^(1-m)` at
/// a given yield stress).
#[test]
fn su_field_is_shansep_on_the_stress_of_the_settlement_run() {
    let (section, coupling) = (wide_section(Precon::Ocr(1.0), 0.004), wide_coupling());
    for state in states(&section, &coupling, &[20.0, 1e4]) {
        let model = build_stage(&section, &state, &coupling).unwrap();
        let bound = model.stress_check.max_difference.abs() + 0.05;
        let cells = &state.verticals[0].cells;
        let su = |i: usize| S * cells[i].sig_eff.powf(1.0 - M) * cells[i].sig_yield.max(cells[i].sig_eff).powf(M);
        for (s, field, slice) in clay_slices(&model) {
            assert_eq!((field.model, slice.model), (Model::SuField, Model::Shansep));
            let i = cells.partition_point(|c| -c.depth >= s.base_mid);
            if i > 0 && i < cells.len() {
                let w = (-cells[i - 1].depth - s.base_mid) / (cells[i].depth - cells[i - 1].depth);
                let hand = su(i - 1) + (su(i) - su(i - 1)) * w;
                assert!((field.c - hand).abs() < 1e-6 * hand, "y={}: {} against {hand}", s.base_mid, field.c);
            }
            let stress = s.sigma_v - s.u;
            let tolerance = (1.0 - M) * field.c * bound / stress + 0.01 * field.c;
            assert!((field.c - slice.c).abs() < tolerance, "y={}: {} against {}", s.base_mid, field.c, slice.c);
        }
    }
    // with su_stress = "slices" the two states change places
    let state = &states(&section, &coupling, &[1e4])[0];
    let swapped = build_stage(&section, state, &Coupling { su_stress: SuStress::Slices, ..coupling }).unwrap();
    assert!(clay_slices(&swapped).iter().all(|(_, a, b)| a.model == Model::Shansep && b.model == Model::SuField));
}

/// After the fill is taken away the effective stress drops and the yield
/// stress stays: the clay is overconsolidated without extra input (C17).
#[test]
fn unloading_leaves_the_clay_overconsolidated() {
    let mut section = wide_section(Precon::Ocr(1.0), 0.004);
    section.loads.push(StripLoad::uniform(2000.0, -3000.0, 3000.0, -Q).with_fill(18.0, 20.0));
    let coupling = wide_coupling();
    let state = &states(&section, &coupling, &[6000.0])[0];
    let model = build_stage(&section, state, &coupling).unwrap();
    // no fill left
    assert!(model.geometry.soils().iter().zip(0..).all(|(s, i)| s.name != "fill" || model.geometry.polygons().iter().all(|p| p.soil != i)));
    assert!(model.geometry.surface_y(0.0).unwrap() < -0.05);
    let bound = model.stress_check.max_difference.abs() + 0.05;
    for (s, field, slice) in clay_slices(&model) {
        let stress = s.sigma_v - s.u;
        let sigma_y = slice.sigma_y.unwrap();
        if s.base_mid < -1.0 {
            assert!(sigma_y > 1.3 * stress, "y={}: yield stress {sigma_y} at s' {stress}", s.base_mid);
        }
        assert!(field.c > S * stress);
        let tolerance = (1.0 - M) * field.c * bound / stress + 0.01 * field.c;
        assert!((field.c - slice.c).abs() < tolerance, "y={}: {} against {}", s.base_mid, field.c, slice.c);
    }
}

/// `S` and `m` for a reference time of 100 days while the settlement case
/// has 1 day: the yield stress moves to the isotache of 100 days, times
/// `(1/100)^(c/(b-a))` (C15). At t = 0 the yield stress is `s'0 + POP`.
#[test]
fn reference_time_of_the_strength_shifts_the_yield_stress() {
    let (pop, c) = (200.0, 0.005);
    let section = wide_section(Precon::Pop(pop), c);
    let shift = 0.01_f64.powf(c / (0.1 - 0.01));
    for (tau_ref, factor) in [(None, 1.0), (Some(1.0), 1.0), (Some(100.0), shift)] {
        let coupling = Coupling { tau_ref, su_stress: SuStress::Slices, ..wide_coupling() };
        let state = &states(&section, &coupling, &[0.0, 1.0])[0];
        let model = build_stage(&section, state, &coupling).unwrap();
        let mut checked = 0;
        for (s, slice, _) in clay_slices(&model) {
            let depth = -s.base_mid;
            // constant within half a cell from the top and the base
            if depth > 0.2 && depth < H - 0.2 {
                let want = factor * ((15.0 - GAMMA_W) * depth + pop);
                assert!((slice.sigma_y.unwrap() - want).abs() < 1e-9 * want, "depth {depth}: {:?}", slice.sigma_y);
                checked += 1;
            }
        }
        assert!(checked > 20);
    }
}

fn example_coupling() -> Coupling {
    Coupling {
        fill: fill(),
        soils: vec![
            SoilStrength { name: "peat".into(), strength: Strength::Shansep { s: 0.40, m: 0.85 }, strength_above: Some(mc(2.0, 20.0)) },
            SoilStrength { name: "clay".into(), strength: Strength::Shansep { s: 0.25, m: 0.80 }, strength_above: None },
        ],
        su_stress: SuStress::Settlement,
        tau_ref: None,
        max_spacing: 2.0,
        x_min: None,
        x_max: None,
        merge: DEFAULT_MERGE,
        max_band: DEFAULT_MAX_BAND,
    }
}

/// Verticals at the ends, the kinks and the toes and crests of the loads,
/// next to a vertical face, and nowhere further apart than asked.
#[test]
fn verticals_stand_at_the_kinks() {
    let mut section = example_section();
    section.surface = vec![(-40.0, 0.0), (-21.3, 0.0), (40.0, 0.0)];
    section.loads.push(StripLoad::uniform(200.0, -3.0, 3.0, 9.0));
    section.loads.push(StripLoad { time: 300.0, t_end: None, points: vec![(20.0, 0.0), (22.0, 0.0), (22.0, 5.0), (25.0, 0.0)], fill: None });
    let xs = example_coupling().verticals(&section).unwrap();
    for x in [-40.0, -21.3, -14.0, -5.0, 5.0, 14.0, -3.0 - FACE_OFFSET, -3.0, 3.0, 3.0 + FACE_OFFSET, 22.0, 22.0 + FACE_OFFSET, 40.0] {
        assert!(xs.iter().any(|v| (v - x).abs() < 1e-12), "no vertical at {x}");
    }
    assert!(!xs.iter().any(|v| (v - (22.0 - FACE_OFFSET)).abs() < 1e-9));
    assert!(xs.windows(2).all(|w| w[1] > w[0] && w[1] - w[0] <= 2.0 + 1e-9));
    let narrow = Coupling { x_min: Some(-10.0), x_max: Some(30.5), ..example_coupling() }.verticals(&section).unwrap();
    assert_eq!((narrow[0], narrow[narrow.len() - 1]), (-10.0, 30.5));
}

/// The example of isotache1d, an embankment in two lifts on peat and clay
/// with drains: the factor of safety is lowest right after a lift and
/// rises while the soil consolidates (the pattern of staged construction,
/// Ladd 1991).
#[test]
fn factor_of_safety_drops_at_a_lift_and_recovers() {
    let section = example_section();
    let coupling = example_coupling();
    let grid = TimeGrid { dt0: EXAMPLE_DT0, growth: EXAMPLE_GROWTH, dt_max: EXAMPLE_DT_MAX, t_end: None };
    let search = BishopGrid {
        xc: Range { min: 4.0, max: 20.0, n: 17 },
        yc: Range { min: 3.5, max: 15.5, n: 13 },
        tangent: Range { min: -9.0, max: -1.0, n: 9 },
        move_grid: true,
    };
    let settings = Settings { max_slice_width: 0.5, direction: Direction::Right, min_depth: 2.0, ..Settings::default() };
    let res = coupled_run(&section, &[45.0, 89.0, 365.0, 10_000.0], &grid, &coupling, &search, &settings).unwrap();

    let moments: Vec<Moment> = res.stages.iter().map(|s| s.moment).collect();
    assert_eq!(moments, [Moment::After(0.0), Moment::Time, Moment::Time, Moment::After(90.0), Moment::Time, Moment::Time]);
    let t: Vec<f64> = res.stages.iter().map(|s| s.t).collect();
    assert_eq!(t, [EXAMPLE_DT0, 45.0, 89.0, 90.0 + EXAMPLE_DT0, 365.0, 10_000.0]);
    let fs: Vec<f64> = res.stages.iter().map(|s| s.fs().unwrap()).collect();
    // first lift, consolidation, second lift, consolidation
    assert!(fs[0] < fs[1] && fs[1] < fs[2], "{fs:?}");
    assert!(fs[3] < fs[2] && fs[3] < fs[4] && fs[4] < fs[5], "{fs:?}");
    assert!(res.stages.iter().all(|s| s.fs_other.is_some()));

    // the last stage: the crest settled, the fill is 5 m high on top of it
    let last = &res.stages[5].model;
    let (settlement, x) = last.max_settlement;
    assert!(settlement > 2.0 && settlement < 3.5 && x.abs() <= 5.0);
    let centre = res.xs.iter().position(|&x| x == 1.0).unwrap();
    let s_centre = res.settlement.settlement[centre][3];
    assert!((last.geometry.surface_y(1.0).unwrap() - (90.0 / 18.0 - s_centre)).abs() < 1e-6);
    assert!((last.geometry.surface_y(-30.0).unwrap() + res.settlement.settlement[5][3]).abs() < 1e-6);

    // mass of each layer: 240 and 560 m2 of soil before, less the water
    for (name, gamma, before) in [("peat", 10.5, 240.0), ("clay", 15.0, 560.0)] {
        let (weight, now) = saturated_weight(last, name);
        assert!(now < before - 5.0);
        assert!((weight - (gamma * before - GAMMA_W * (before - now))).abs() < 1e-6 * weight, "{name}");
    }
    // under the slope the load is spread in isotache1d and not here
    assert!(last.stress_check.max_difference.abs() > 5.0);
}

fn refused(section: &Section, coupling: &Coupling, needle: &str) {
    match coupling.validate(section) {
        Err(e) => assert!(e.to_string().contains(needle), "'{e}' does not mention '{needle}'"),
        Ok(()) => panic!("accepted, expected '{needle}'"),
    }
}

#[test]
fn coupling_is_checked_against_the_settlement_case() {
    let section = example_section();
    let ok = example_coupling();
    ok.validate(&section).unwrap();
    refused(&section, &Coupling { max_spacing: 0.0, ..ok.clone() }, "max_spacing");
    refused(&section, &Coupling { merge: -1.0, ..ok.clone() }, "merge");
    refused(&section, &Coupling { max_band: 0.0, ..ok.clone() }, "max_band");
    refused(&section, &Coupling { tau_ref: Some(0.0), ..ok.clone() }, "tau_ref");
    refused(&section, &Coupling { x_min: Some(10.0), x_max: Some(-10.0), ..ok.clone() }, "x_min");
    refused(&section, &Coupling { fill: FillSoil { gamma_unsat: 0.0, ..fill() }, ..ok.clone() }, "unit weights");
    refused(&section, &Coupling { fill: FillSoil { name: " ".into(), ..fill() }, ..ok.clone() }, "no name");
    refused(&section, &Coupling { fill: FillSoil { name: "peat".into(), ..fill() }, ..ok.clone() }, "name of the soil");
    refused(&section, &Coupling { fill: FillSoil { strength: mc(-1.0, 30.0), ..fill() }, ..ok.clone() }, "fill");
    refused(&section, &Coupling { soils: ok.soils[..1].to_vec(), ..ok.clone() }, "'clay' of the settlement case has no strength");
    let mut twice = ok.clone();
    twice.soils.push(ok.soils[0].clone());
    refused(&section, &twice, "given twice");
    let mut unknown = ok.clone();
    unknown.soils.push(SoilStrength { name: "sand".into(), strength: mc(0.0, 30.0), strength_above: None });
    refused(&section, &unknown, "not a soil of the settlement case");
    let mut bad = ok.clone();
    bad.soils[1].strength = Strength::Shansep { s: -0.2, m: 0.8 };
    refused(&section, &bad, "clay");

    let mut other_fill = example_section();
    other_fill.loads[0] = other_fill.loads[0].clone().with_fill(17.0, 19.0);
    refused(&other_fill, &ok, "load 0 of the settlement case is fill of 17 and 19");
    let mut invalid = example_section();
    invalid.dz = 0.0;
    refused(&invalid, &ok, "settlement:");
}

/// Fill that is dug away below the original surface is not supported:
/// refused when the coupling is checked, and again when a stage is built.
#[test]
fn excavation_is_refused() {
    let mut section = wide_section(Precon::Pop(50.0), 0.0);
    section.loads = vec![StripLoad::uniform(0.0, -3000.0, 3000.0, -5.0)];
    let coupling = wide_coupling();
    refused(&section, &coupling, "dug away");
    let res = section.run(&[-20.0, 0.0, 20.0], &[10.0], 1e-3, 1.1, 100.0).unwrap();
    let e = build_stage(&section, &res.state(&section, 0).unwrap(), &coupling).unwrap_err();
    assert!(e.to_string().contains("dug away"), "{e}");
    // taking away what was placed is fine
    let mut section = wide_section(Precon::Pop(50.0), 0.0);
    section.loads.push(StripLoad::uniform(50.0, -3000.0, 3000.0, -Q).ramp_until(60.0));
    coupling.validate(&section).unwrap();
}

/// A wide fill placed between day 10 and day 30: a stage at the end of
/// the ramp, none one time step after its start or its end. The fill is
/// level, so no circle has a driving moment to speak of.
#[test]
fn a_ramp_gives_a_stage_at_its_end() {
    let mut section = wide_section(Precon::Ocr(1.0), 0.004);
    section.loads = vec![StripLoad::uniform(10.0, -3000.0, 3000.0, Q).ramp_until(30.0).with_fill(18.0, 20.0)];
    let grid = TimeGrid { dt0: 1e-3, growth: 1.1, dt_max: 100.0, t_end: Some(60.0) };
    let search = BishopGrid {
        xc: Range { min: -2.0, max: 2.0, n: 3 },
        yc: Range { min: 6.0, max: 8.0, n: 2 },
        tangent: Range { min: -4.0, max: -2.0, n: 2 },
        move_grid: false,
    };
    let settings = Settings { max_slice_width: 0.5, ..Settings::default() };
    let res = coupled_run(&section, &[50.0], &grid, &wide_coupling(), &search, &settings).unwrap();
    let moments: Vec<Moment> = res.stages.iter().map(|s| s.moment).collect();
    assert_eq!(moments, [Moment::Before(30.0), Moment::Time]);
    assert_eq!(res.stages[0].t, 30.0);
    // (rounding can leave a driving moment of nearly nothing)
    let fs: Vec<Option<f64>> = res.stages.iter().map(|s| s.fs()).collect();
    assert!(fs.iter().all(|f| f.is_none_or(|f| f > 1e3)), "{fs:?}");
    // all of the fill is there, on a surface that has settled a little
    let top = res.stages[0].model.geometry.surface_y(0.0).unwrap();
    assert!(top > 1.5 && top < 2.0);
}

/// The stage of a coupled run once more as a plain stability stage, on
/// the same settled geometry: the pore pressure from the phreatic line
/// and a degree of consolidation per piece of soil under the weight of
/// the fill, the yield stress from one state point per piece. Both are
/// set to the values of the settlement run at the middle of the piece.
fn plain_route(model: &StageModel) -> (Water, Loads, State) {
    let g = &model.geometry;
    let water = Water::new(model.water.phreatic().clone());
    let fills: Vec<usize> = (0..g.soils().len()).filter(|&i| g.soils()[i].name.starts_with("fill")).collect();
    let (mut loads, mut points) = (Loads::default(), Vec::new());
    for (ip, polygon) in g.polygons().iter().enumerate() {
        if fills.contains(&polygon.soil) {
            continue;
        }
        let n = polygon.points.len() as f64;
        let (x, y) = polygon.points.iter().fold((0.0, 0.0), |c, p| (c.0 + p.x / n, c.1 + p.y / n));
        assert_eq!(g.polygon_at(x, y), Some(ip), "the middle of a piece lies in it");
        // excess pore pressure of the settlement run, and the effective
        // weight of the fill above the point
        let level = water.level(x).unwrap();
        let excess = model.water.pore_pressure(g, x, y).unwrap() - GAMMA_W * (level - y).max(0.0);
        let mut fill = 0.0;
        for part in g.column(x) {
            let soil = &g.soils()[g.polygons()[part.polygon].soil];
            if fills.contains(&g.polygons()[part.polygon].soil) {
                let dry = (part.y_top - part.y_bot.max(level)).max(0.0);
                let wet = (part.y_top.min(level) - part.y_bot).max(0.0);
                fill += soil.gamma_unsat * dry + (soil.gamma_sat - GAMMA_W) * wet;
            }
        }
        let degree = if fill > 1.0 { (100.0 * (1.0 - excess / fill)).clamp(0.0, 100.0) } else { 100.0 };
        for &load in &fills {
            if degree < 100.0 && !loads.consolidation.iter().any(|c: &SoilConsolidation| (c.load, c.soil) == (load, polygon.soil)) {
                loads.consolidation.push(SoilConsolidation { load, soil: polygon.soil, degree });
            }
        }
        if g.soils()[polygon.soil].strength.is_undrained() {
            let value = model.other_state.yield_stress(ip, polygon.soil, x, y, 0.0).unwrap().max(model.state.yield_stress(ip, polygon.soil, x, y, 0.0).unwrap());
            points.push(StatePoint { x, y, value });
        }
    }
    loads.validate(g).unwrap();
    let state = State::new(g, StateKind::YieldStress, &points, Vec::new()).unwrap();
    (water, loads, state)
}

/// Tier 5 of the requirements: the same case by two routes. Route one is
/// the coupled stage, with the strength from the stress of the slices
/// (`SuStress::Slices`) so that both routes use the same formula. Route
/// two is `plain_route`. Accepted: 3 % on the critical circle of route
/// one and on the lowest factor of safety of a search, set from what a
/// value per piece of at most 1 m can give against a field.
#[test]
fn a_plain_case_with_the_values_of_the_settlement_run_gives_the_same() {
    let section = example_section();
    let coupling = Coupling { su_stress: SuStress::Slices, ..example_coupling() };
    let grid = BishopGrid {
        xc: Range { min: 4.0, max: 20.0, n: 17 },
        yc: Range { min: 3.5, max: 15.5, n: 13 },
        tangent: Range { min: -9.0, max: -1.0, n: 9 },
        move_grid: true,
    };
    let settings = Settings { max_slice_width: 0.5, direction: Direction::Right, min_depth: 2.0, ..Settings::default() };
    let xs = coupling.verticals(&section).unwrap();
    // half-way the consolidation after the second lift, and at the end
    let times = [200.0, 10_000.0];
    let res = section.run(&xs, &times, EXAMPLE_DT0, EXAMPLE_GROWTH, EXAMPLE_DT_MAX).unwrap();
    for (it, t) in times.iter().enumerate() {
        let model = build_stage(&section, &res.state(&section, it).unwrap(), &coupling).unwrap();
        let (water, loads, state) = plain_route(&model);
        let coupled = model.stage();
        let plain = Stage::new(&model.geometry).with_water(&water).with_loads(&loads).with_state(&state);
        if it == 0 {
            let mean = loads.consolidation.iter().map(|c| c.degree).sum::<f64>() / loads.consolidation.len() as f64;
            assert!(loads.consolidation.len() > 50 && mean > 10.0 && mean < 90.0, "t = {t}: {} degrees, mean {mean}", loads.consolidation.len());
        }
        let a = bishop_search(&coupled, &grid, &settings).unwrap();
        let b = bishop_search(&plain, &grid, &settings).unwrap();
        assert!((b.best.fs / a.best.fs - 1.0).abs() < 0.03, "t = {t}: search {} coupled, {} plain", a.best.fs, b.best.fs);
        let same = bishop(&plain, a.best.circle, &settings).unwrap();
        assert!((same.fs / a.best.fs - 1.0).abs() < 0.03, "t = {t}: circle {} coupled, {} plain", a.best.fs, same.fs);
        println!("t = {t}: coupled {:.4}, plain search {:.4}, plain on the same circle {:.4}", a.best.fs, b.best.fs, same.fs);
    }
}

fn example_grid() -> BishopGrid {
    BishopGrid {
        xc: Range { min: 4.0, max: 20.0, n: 17 },
        yc: Range { min: 3.5, max: 15.5, n: 13 },
        tangent: Range { min: -9.0, max: -1.0, n: 9 },
        move_grid: true,
    }
}

fn to_the_right() -> Settings {
    Settings { max_slice_width: 0.5, direction: Direction::Right, min_depth: 2.0, ..Settings::default() }
}

fn example_time_grid() -> TimeGrid {
    TimeGrid { dt0: EXAMPLE_DT0, growth: EXAMPLE_GROWTH, dt_max: EXAMPLE_DT_MAX, t_end: None }
}

/// Uplift-Van and Spencer on the stages of a coupled run. Each is held
/// against something else on the same settled stage: two equal circles
/// against Bishop, Spencer on Bishop's circle against Bishop, and both
/// searches against the plain route of the two-route test.
#[test]
fn the_other_methods_run_on_a_coupled_stage() {
    let section = example_section();
    let coupling = Coupling { su_stress: SuStress::Slices, ..example_coupling() };
    let (grid, settings, none) = (example_time_grid(), to_the_right(), Extras::default());
    let times = [200.0];
    let last = |res: &CoupledResult| res.stages.last().unwrap().clone();
    let b = last(&coupled_run(&section, &times, &grid, &coupling, &example_grid(), &settings).unwrap());
    let circle = b.search().unwrap().best.circle;
    let stage = b.model.stage();

    // identities on the coupled stage, with its pore pressure field
    let twice = DualCircle { xl: circle.xc, yl: circle.yc, xr: circle.xc, yr: circle.yc, tangent: circle.yc - circle.r };
    let u = uplift_van(&stage, twice, &settings).unwrap();
    assert!((u.fs / b.fs().unwrap() - 1.0).abs() < 1e-3, "two equal circles {} against Bishop {}", u.fs, b.fs().unwrap());
    let s = spencer(&stage, &SlipPlane::Circle(circle), &settings).unwrap();
    assert!((s.fs / b.fs().unwrap() - 1.0).abs() < 0.05, "Spencer {} on the circle of Bishop {}", s.fs, b.fs().unwrap());

    // the searches
    let optimiser = Optimiser { seed: 1, population: 24, generations: 40 };
    let area = UpliftVanArea {
        xl: Interval { min: 6.0, max: 16.0 },
        yl: Interval { min: 4.0, max: 14.0 },
        xr: Interval { min: 2.0, max: 12.0 },
        yr: Interval { min: 4.0, max: 14.0 },
        tangent: Interval { min: -9.0, max: -2.0 },
    };
    // the body slides to the right: the active circle is the left one
    let area = UpliftVanArea { xl: area.xr, yl: area.yr, xr: area.xl, yr: area.yl, ..area };
    let van = last(&coupled_run_with(&section, &times, &grid, &coupling, &Search::UpliftVan(area, optimiser), &settings, &none).unwrap());
    let Some(Found::UpliftVan(found)) = &van.found else { panic!("no Uplift-Van result") };
    // the two-circle slip plane can do what one circle does, and more
    assert!(found.best.fs < b.fs().unwrap() * 1.02 && found.best.fs > b.fs().unwrap() * 0.8, "{} against {}", found.best.fs, b.fs().unwrap());
    assert!(van.fs_other.is_some() && van.search().is_none());
    let (water, loads, state) = plain_route(&van.model);
    let plain = Stage::new(&van.model.geometry).with_water(&water).with_loads(&loads).with_state(&state);
    let same = uplift_van(&plain, found.best.plane, &settings).unwrap();
    assert!((same.fs / found.best.fs - 1.0).abs() < 0.03, "Uplift-Van: {} coupled, {} plain", found.best.fs, same.fs);

    let line = |x1: f64, y1: f64, x2: f64, y2: f64| SearchPoint { from: (x1, y1), to: (x2, y2) };
    let area = SpencerArea { points: vec![line(-4.0, 0.0, 4.0, 0.0), line(3.0, -1.0, 3.0, -8.0), line(10.0, -1.0, 10.0, -8.0), line(11.0, 0.0, 25.0, 0.0)] };
    let sp = last(&coupled_run_with(&section, &times, &grid, &coupling, &Search::Spencer(area, optimiser), &settings, &none).unwrap());
    let Some(Found::Spencer(found)) = &sp.found else { panic!("no Spencer result") };
    assert!((found.best.fs / b.fs().unwrap() - 1.0).abs() < 0.10, "Spencer {} against Bishop {}", found.best.fs, b.fs().unwrap());
    let same = spencer(&plain, &found.best.plane, &settings).unwrap();
    assert!((same.fs / found.best.fs - 1.0).abs() < 0.03, "Spencer: {} coupled, {} plain", found.best.fs, same.fs);
}

/// A load that is not in the settlement case: traffic on the crest, not
/// consolidated in peat and clay.
#[test]
fn an_extra_load_acts_on_every_stage() {
    let section = example_section();
    let coupling = Coupling { su_stress: SuStress::Slices, ..example_coupling() };
    let (grid, settings) = (example_time_grid(), to_the_right());
    let traffic = |degrees: Vec<(String, f64)>| Extras {
        uniform: vec![ExtraUniform { x_start: -2.0, x_end: 2.0, q: 15.0, spread: 0.0, consolidation: degrees }],
        ..Extras::default()
    };
    let undrained = traffic(vec![("peat".into(), 0.0), ("clay".into(), 0.0)]);
    let search = Search::Bishop(example_grid());
    let times = [200.0, 10_000.0];
    let free = coupled_run_with(&section, &times, &grid, &coupling, &search, &settings, &Extras::default()).unwrap();
    let loaded = coupled_run_with(&section, &times, &grid, &coupling, &search, &settings, &undrained).unwrap();
    assert_eq!(free.stages.len(), loaded.stages.len());
    for (a, b) in free.stages.iter().zip(&loaded.stages) {
        // level ground before the first lift: no result without the load
        let (Some(fa), Some(fb)) = (a.fs(), b.fs()) else { continue };
        assert!(fb < fa, "t = {}: {fb} with the load, {fa} without", a.t);
    }
    let st = loaded.stages.last().unwrap();
    assert_eq!(st.model.loads.uniform.len(), 1);
    // the degrees hold for every piece of peat and clay
    let pieces = st.model.geometry.soils().iter().filter(|s| s.name.starts_with("peat [") || s.name.starts_with("clay [")).count();
    assert_eq!(st.model.loads.uniform[0].consolidation.len(), pieces);

    // On one circle below the load: the load is all pore pressure in the
    // undrained soil, so its effective stress and its strength are those
    // of the stage without the load. With the load consolidated they rise.
    let circle = slipplane2d::Circle { xc: 6.0, yc: 6.0, r: 11.0 };
    let bare = bishop(&free.stages.last().unwrap().model.stage(), circle, &settings).unwrap();
    let with = bishop(&st.model.stage(), circle, &settings).unwrap();
    let drained = coupled_run_with(&section, &[10_000.0], &grid, &coupling, &search, &settings, &traffic(Vec::new())).unwrap();
    let firm = bishop(&drained.stages.last().unwrap().model.stage(), circle, &settings).unwrap();
    // (the load edges are slice boundaries, so the slices of the three
    // runs differ: the stress without the load is asked at the same point)
    let model = &free.stages.last().unwrap().model;
    let unloaded = StageData { geometry: model.geometry.clone(), water: Some(model.water.clone()), loads: Loads::default(), state: None };
    let mut checked = 0;
    for (r, extra) in [(&with, 0.0), (&firm, 15.0)] {
        for s in r.slices.iter().filter(|s| s.strength.undrained && s.slice.x_mid.abs() < 2.0) {
            let before = unloaded.effective_stress(s.slice.x_mid, s.slice.base_mid).unwrap().unwrap();
            assert!((s.strength.sigma_v_eff - before - extra).abs() < 1e-9, "x = {}: {} against {before} + {extra}", s.slice.x_mid, s.strength.sigma_v_eff);
            checked += 1;
        }
    }
    assert!(checked > 6);
    assert!(firm.fs > with.fs, "consolidated under the load {} against not {}", firm.fs, with.fs);
    assert!(with.driving_moment.abs() > bare.driving_moment.abs());

    // against the plain route with the same load
    let (water, mut loads, state) = plain_route(&st.model);
    let g = &st.model.geometry;
    let soft: Vec<(usize, f64)> = (0..g.soils().len()).filter(|&i| !g.soils()[i].name.starts_with("fill")).map(|i| (i, 0.0)).collect();
    loads.uniform.push(UniformLoad { x_start: -2.0, x_end: 2.0, q: 15.0, spread: 0.0, consolidation: soft });
    let plain = Stage::new(g).with_water(&water).with_loads(&loads).with_state(&state);
    let best = st.search().unwrap().best.circle;
    let same = bishop(&plain, best, &settings).unwrap();
    assert!((same.fs / st.fs().unwrap() - 1.0).abs() < 0.03, "{} coupled, {} plain", st.fs().unwrap(), same.fs);

    // what is refused
    let refused = |extras: Extras, part: &str| match coupled_run_with(&section, &[200.0], &grid, &coupling, &search, &settings, &extras) {
        Err(e) => assert!(e.to_string().contains(part), "'{e}' does not mention '{part}'"),
        Ok(_) => panic!("expected an error with '{part}'"),
    };
    refused(traffic(vec![("loam".into(), 0.0)]), "names soil 'loam'");
    refused(traffic(vec![("clay".into(), 130.0)]), "between 0 and 100");
    let mut far = traffic(Vec::new());
    far.uniform[0].x_end = 90.0;
    refused(far, "outside the model");
    let line = Extras { line: vec![ExtraLine { x: 95.0, force: 10.0, angle: 0.0, spread: 0.0, consolidation: Vec::new() }], ..Extras::default() };
    refused(line, "outside the stability model");
}

/// A sheet pile wall and an entry zone in a coupled run.
#[test]
fn forbidden_lines_and_zones_hold_in_a_coupled_run() {
    let section = example_section();
    let coupling = example_coupling();
    let (grid, settings) = (example_time_grid(), to_the_right());
    let search = Search::Bishop(example_grid());
    let free = coupled_run_with(&section, &[10_000.0], &grid, &coupling, &search, &settings, &Extras::default()).unwrap();
    let free = free.stages.last().unwrap();
    let c = free.search().unwrap().best.circle;
    // a wall from the surface to 0.5 m below the critical circle at its lowest point
    let wall = Extras { forbidden: vec![forbidden_line(&[(c.xc, 3.0), (c.xc, c.yc - c.r - 0.5)]).unwrap()], ..Extras::default() };
    let held = coupled_run_with(&section, &[10_000.0], &grid, &coupling, &search, &settings, &wall).unwrap();
    let held = held.stages.last().unwrap();
    let h = held.search().unwrap().best.circle;
    assert!(held.fs().unwrap() > free.fs().unwrap(), "{} with the wall, {} without", held.fs().unwrap(), free.fs().unwrap());
    // the new circle passes below the wall or beside it
    let depth_at_wall = h.yc - (h.r * h.r - (c.xc - h.xc).powi(2)).max(0.0).sqrt();
    let body = (held.search().unwrap().best.slices[0].slice.x_left, held.search().unwrap().best.slices.last().unwrap().slice.x_right);
    assert!(depth_at_wall < c.yc - c.r - 0.5 || c.xc < body.0 || c.xc > body.1, "circle {h:?}, wall at x = {}", c.xc);
    assert_eq!(held.model.forbidden.len(), 1);

    // the entry point (the left end, for a slide to the right) held to the far slope
    let entry = free.search().unwrap().best.slices[0].slice.x_left;
    let zoned = Settings { entry_zone: Some((entry - 6.0, entry - 2.0)), ..settings };
    let z = coupled_run_with(&section, &[10_000.0], &grid, &coupling, &search, &zoned, &Extras::default()).unwrap();
    let z = z.stages.last().unwrap();
    let start = z.search().unwrap().best.slices[0].slice.x_left;
    assert!(start >= entry - 6.0 && start <= entry - 2.0 && z.fs().unwrap() > free.fs().unwrap());
}

fn settlement_variations() -> isotache1d::MonteCarlo {
    let v = isotache1d::Variation { kv: 0.5, kh: 0.5, b: 0.15, c: 0.2, pop: 0.3 };
    isotache1d::MonteCarlo { realisations: 1, seed: 0, residual: None, variations: vec![("peat".into(), v), ("clay".into(), v)] }
}

fn joint(realisations: usize, seed: u64, strength: f64) -> CoupledMonteCarlo {
    let s = slipplane2d::Variation { s: strength, c: strength, phi: strength, ..Default::default() };
    CoupledMonteCarlo {
        realisations,
        seed,
        settlement: settlement_variations(),
        strength: vec![("fill".into(), s), ("peat".into(), s), ("clay".into(), s)],
        search: false,
    }
}

/// The settlement cases of a joint Monte Carlo are those isotache1d makes
/// for the same seed: its percentiles of settlement come out of them bit
/// for bit.
#[test]
fn the_settlement_realisations_are_those_of_isotache1d() {
    let section = example_section();
    let mc = joint(12, 5, 0.1);
    let (xs, times) = ([0.0, 8.0], [100.0, 2000.0]);
    let theirs = isotache1d::monte_carlo(
        &section,
        &xs,
        &times,
        EXAMPLE_DT0,
        EXAMPLE_GROWTH,
        EXAMPLE_DT_MAX,
        &isotache1d::MonteCarlo { realisations: 12, seed: 5, ..settlement_variations() },
    )
    .unwrap();
    let sections = mc.sections(&section);
    assert_eq!(sections.len(), 12);
    let runs: Vec<Vec<Vec<f64>>> =
        sections.iter().map(|(s, _)| s.run(&xs, &times, EXAMPLE_DT0, EXAMPLE_GROWTH, EXAMPLE_DT_MAX).unwrap().settlement).collect();
    for ix in 0..xs.len() {
        for it in 0..times.len() {
            let mut values: Vec<f64> = runs.iter().map(|r| r[ix][it]).collect();
            values.sort_by(f64::total_cmp);
            let q = |p: f64| slipplane2d::montecarlo::quantile(&values, p);
            let t = theirs.settlement[ix][it];
            assert_eq!((q(0.05), q(0.5), q(0.95)), (t.p5, t.p50, t.p95), "x = {}, t = {}", xs[ix], times[it]);
        }
    }
    assert_eq!(sections.iter().filter(|s| s.1).count(), theirs.clamped);
    // without variation the case is the case, and the strengths are the strengths
    let none = CoupledMonteCarlo { settlement: isotache1d::MonteCarlo { variations: Vec::new(), ..settlement_variations() }, strength: Vec::new(), ..mc.clone() };
    assert!(none.sections(&section).iter().all(|(s, clamped)| format!("{s:?}") == format!("{section:?}") && !clamped));
    let fixed = joint(4, 5, 0.0);
    assert!(fixed.couplings(&example_coupling()).unwrap().iter().all(|(c, clamped)| *c == example_coupling() && !clamped));
}

/// One realisation drives both models: its factor of safety is that of
/// its own settlement run with its own strengths, on the critical circle
/// of the mean run.
#[test]
fn a_joint_realisation_is_its_own_coupled_run() {
    let section = example_section();
    let coupling = example_coupling();
    let (grid, settings, none) = (example_time_grid(), to_the_right(), Extras::default());
    let search = Search::Bishop(example_grid());
    let times = [400.0];
    let mc = joint(8, 3, 0.1);
    let res = coupled_monte_carlo(&section, &times, &grid, &coupling, &search, &settings, &none, &mc).unwrap();
    let n = res.deterministic.stages.len();
    assert!(n >= 3 && res.values.len() == n && res.values.iter().all(|v| v.len() == 8) && res.statistics.len() == n);

    // realisation 5 by hand
    let (sections, couplings) = (mc.sections(&section), mc.couplings(&coupling).unwrap());
    let own = coupled_run_with(&sections[5].0, &times, &TimeGrid { t_end: Some(400.0), ..grid }, &couplings[5].0, &search, &settings, &none).unwrap();
    assert_eq!(own.stages.len(), n);
    let mut differs = 0;
    for (i, (stage, mean)) in own.stages.iter().zip(&res.deterministic.stages).enumerate() {
        let Some(found) = &mean.found else {
            assert_eq!(res.values[i][5], None);
            continue;
        };
        let SlipPlane::Circle(circle) = found.plane() else { panic!("not a circle") };
        let by_hand = bishop(&stage.model.stage(), circle, &settings).unwrap().fs;
        assert_eq!(res.values[i][5], Some(by_hand), "stage {i}");
        differs += ((by_hand / found.fs() - 1.0).abs() > 1e-3) as usize;
        // both models moved: another settlement, another strength
        assert!(stage.model.max_settlement.0 != mean.model.max_settlement.0);
    }
    assert!(differs >= 2);
    assert!(couplings[5].0 != coupling);

    // the same seed gives the same run; another seed another
    let again = coupled_monte_carlo(&section, &times, &grid, &coupling, &search, &settings, &none, &mc).unwrap();
    assert_eq!(again.values, res.values);
    let other = coupled_monte_carlo(&section, &times, &grid, &coupling, &search, &settings, &none, &joint(8, 4, 0.1)).unwrap();
    assert_ne!(other.values, res.values);
    // the strength draws are not the settlement draws of the same seed
    let strength_only = CoupledMonteCarlo { settlement: isotache1d::MonteCarlo { variations: Vec::new(), ..settlement_variations() }, ..mc.clone() };
    assert_eq!(strength_only.couplings(&coupling).unwrap(), couplings);

    // what is refused
    let refused = |mc: CoupledMonteCarlo, part: &str| match coupled_monte_carlo(&section, &times, &grid, &coupling, &search, &settings, &none, &mc) {
        Err(e) => assert!(e.to_string().contains(part), "'{e}' does not mention '{part}'"),
        Ok(_) => panic!("expected an error with '{part}'"),
    };
    refused(CoupledMonteCarlo { realisations: 0, ..mc.clone() }, "at least one realisation");
    refused(joint(4, 1, 0.0).without_settlement(), "no soil has a variation");
    let mut bad = mc.clone();
    bad.strength[1].0 = "loam".into();
    refused(bad, "'loam' is not the fill or a soil of the coupling");
    let mut bad = mc.clone();
    bad.strength[1].1.pop = 0.2;
    refused(bad, "varies in the settlement case");
    let mut bad = mc.clone();
    bad.strength.push(bad.strength[0].clone());
    refused(bad, "listed twice");
    let mut bad = mc.clone();
    bad.settlement.variations[0].0 = "veen".into();
    refused(bad, "veen");
}

trait WithoutSettlement {
    fn without_settlement(self) -> Self;
}

impl WithoutSettlement for CoupledMonteCarlo {
    fn without_settlement(mut self) -> Self {
        self.settlement.variations.clear();
        self
    }
}

/// With a small spread the median is the value of the mean run.
#[test]
fn a_small_spread_stays_near_the_mean_run() {
    let section = example_section();
    let (grid, settings, none) = (example_time_grid(), to_the_right(), Extras::default());
    let search = Search::Bishop(example_grid());
    let small = isotache1d::Variation { kv: 0.02, kh: 0.02, b: 0.01, c: 0.01, pop: 0.02 };
    let s = slipplane2d::Variation { s: 0.02, phi: 0.02, ..Default::default() };
    let mc = CoupledMonteCarlo {
        realisations: 24,
        seed: 7,
        settlement: isotache1d::MonteCarlo { realisations: 1, seed: 0, residual: None, variations: vec![("peat".into(), small), ("clay".into(), small)] },
        strength: vec![("fill".into(), s), ("peat".into(), s), ("clay".into(), s)],
        search: false,
    };
    let res = coupled_monte_carlo(&section, &[400.0], &grid, &example_coupling(), &search, &settings, &none, &mc).unwrap();
    for (stage, st) in res.deterministic.stages.iter().zip(&res.statistics) {
        let Some(fs) = stage.fs() else { continue };
        assert!((st.p50 / fs - 1.0).abs() < 0.02, "t = {}: P50 {} against {fs}", stage.t, st.p50);
        assert!(st.p5 < st.p50 && st.p50 < st.p95 && st.p95 / st.p5 < 1.15 && st.without_result == 0);
    }
}
