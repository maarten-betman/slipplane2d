//! The TOML case file.
//!
//! The serde types below mirror the file. `Case::from_toml` converts them
//! to the core types, which validate the numbers. Everything a run can
//! reject as input is rejected here already, so `check` and `run` refuse
//! the same files.

use crate::CliError;
use serde::Deserialize;
use slipplane2d::{
    bishop, bishop_search, forbidden_line, spencer, spencer_search, uplift_van, uplift_van_search, BishopGrid, BishopResult, Circle,
    Direction, DualCircle, Error, Geometry, Interval, Layer, LineLoad, Loads, MonteCarlo, Optimiser, Polygon, Polyline, Range, ReferenceLine,
    SearchPoint, SearchResult, Settings, SlipPlane, Soil, SoilConsolidation, SpencerArea, SpencerResult, SpencerSearch, Stage,
    StageData, State, StateKind, StateLine, StatePoint, Strength, UniformLoad, UpliftVanArea, UpliftVanResult, UpliftVanSearch, Variation,
    Water,
};
use std::collections::BTreeMap;
use std::path::Path;

type Point = (f64, f64);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CaseFile {
    soil: Vec<SoilIn>,
    surface: Option<Vec<Point>>,
    #[serde(default)]
    layer: Vec<LayerIn>,
    #[serde(default)]
    polygon: Vec<PolygonIn>,
    water: Option<WaterIn>,
    state: Option<StateIn>,
    #[serde(default)]
    settings: SettingsIn,
    circle: Option<CircleIn>,
    plane: Option<PlaneIn>,
    search: Option<SearchIn>,
    spencer_search: Option<SpencerSearchIn>,
    uplift_van: Option<UpliftVanIn>,
    uplift_van_search: Option<UpliftVanSearchIn>,
    load: Option<Vec<UniformLoadIn>>,
    line_load: Option<Vec<LineLoadIn>>,
    consolidation: Option<Vec<ConsolidationIn>>,
    forbidden_line: Option<Vec<ForbiddenLineIn>>,
    #[serde(default)]
    stage: Vec<StageIn>,
    monte_carlo: Option<MonteCarloIn>,
}

fn default_realisations() -> usize {
    1000
}

/// Settings of `slipplane mc`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MonteCarloIn {
    #[serde(default = "default_realisations")]
    pub(crate) realisations: usize,
    #[serde(default)]
    pub(crate) seed: u64,
    /// Search the critical slip plane in every realisation, instead of
    /// taking the one of the case with the mean values.
    #[serde(default)]
    pub(crate) search: bool,
}

/// Coefficients of variation of a soil, for Monte Carlo.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(crate) struct VariationIn {
    c: f64,
    phi: f64,
    s: f64,
    m: f64,
    su: f64,
    pop: f64,
}

impl From<VariationIn> for Variation {
    fn from(v: VariationIn) -> Self {
        Variation { c: v.c, phi: v.phi, s: v.s, m: v.m, su: v.su, pop: v.pop }
    }
}

/// A stage: what it gives replaces that part of the stage before it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StageIn {
    name: Option<String>,
    surface: Option<Vec<Point>>,
    layer: Option<Vec<LayerIn>>,
    polygon: Option<Vec<PolygonIn>>,
    water: Option<WaterIn>,
    state: Option<StateIn>,
    load: Option<Vec<UniformLoadIn>>,
    line_load: Option<Vec<LineLoadIn>>,
    consolidation: Option<Vec<ConsolidationIn>>,
    forbidden_line: Option<Vec<ForbiddenLineIn>>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct UniformLoadIn {
    pub(crate) x_start: f64,
    pub(crate) x_end: f64,
    pub(crate) q: f64,
    #[serde(default)]
    pub(crate) spread: f64,
    /// soil name -> degree of consolidation in per cent
    #[serde(default)]
    pub(crate) consolidation: BTreeMap<String, f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LineLoadIn {
    x: f64,
    y: f64,
    force: f64,
    #[serde(default)]
    angle: f64,
    #[serde(default)]
    spread: f64,
    #[serde(default)]
    consolidation: BTreeMap<String, f64>,
}

/// The weight of soil `load` is consolidated to `degree` per cent in `soil`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConsolidationIn {
    load: String,
    soil: String,
    degree: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ForbiddenLineIn {
    pub(crate) points: Vec<Point>,
}

/// One slip plane of two circles: the two centres and the tangent line.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct UpliftVanIn {
    left: Point,
    right: Point,
    tangent: f64,
}

/// One number (fixed), or `[min, max]`.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(untagged)]
enum IntervalIn {
    One(f64),
    Two(f64, f64),
}

impl From<IntervalIn> for Interval {
    fn from(i: IntervalIn) -> Self {
        match i {
            IntervalIn::One(v) => Interval { min: v, max: v },
            IntervalIn::Two(min, max) => Interval { min, max },
        }
    }
}

/// The rectangle a centre is searched in.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CentreIn {
    x: IntervalIn,
    y: IntervalIn,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct UpliftVanSearchIn {
    left: CentreIn,
    right: CentreIn,
    tangent: IntervalIn,
    #[serde(default)]
    seed: u64,
    #[serde(default = "default_population")]
    population: usize,
    #[serde(default = "default_generations")]
    generations: usize,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaneIn {
    points: Vec<Point>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SearchPointIn {
    from: Point,
    to: Point,
}

fn default_population() -> usize {
    Optimiser::default().population
}

fn default_generations() -> usize {
    Optimiser::default().generations
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SpencerSearchIn {
    point: Vec<SearchPointIn>,
    #[serde(default)]
    seed: u64,
    #[serde(default = "default_population")]
    population: usize,
    #[serde(default = "default_generations")]
    generations: usize,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SoilIn {
    name: String,
    gamma_unsat: f64,
    gamma_sat: f64,
    strength: StrengthIn,
    strength_above: Option<StrengthIn>,
    variation: Option<VariationIn>,
}

fn one() -> f64 {
    1.0
}

#[derive(Debug, Deserialize)]
#[serde(tag = "model", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum StrengthIn {
    MohrCoulomb {
        c: f64,
        phi: f64,
        psi: Option<f64>,
    },
    Shansep {
        s: f64,
        m: f64,
    },
    SuTable {
        table: Vec<Point>,
        #[serde(default = "one")]
        m: f64,
    },
    Su {
        su: f64,
        #[serde(default)]
        y_ref: f64,
        #[serde(default)]
        increase: f64,
    },
}

impl From<StrengthIn> for Strength {
    fn from(s: StrengthIn) -> Self {
        match s {
            StrengthIn::MohrCoulomb { c, phi, psi } => Strength::MohrCoulomb { c, phi, psi },
            StrengthIn::Shansep { s, m } => Strength::Shansep { s, m },
            StrengthIn::SuTable { table, m } => Strength::SuTable { table, m },
            StrengthIn::Su { su, y_ref, increase } => Strength::Su { su, y_ref, increase },
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LayerIn {
    soil: String,
    base: Vec<Point>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PolygonIn {
    soil: String,
    points: Vec<Point>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WaterIn {
    phreatic: Option<Vec<Point>>,
    phreatic_level: Option<f64>,
    #[serde(default)]
    suction: bool,
    #[serde(default)]
    reference_line: Vec<ReferenceLineIn>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReferenceLineIn {
    line: Vec<Point>,
    head: Option<Vec<Point>>,
    head_above: Option<Vec<Point>>,
    head_below: Option<Vec<Point>>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StateKindIn {
    Pop,
    Ocr,
    YieldStress,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StateIn {
    kind: StateKindIn,
    /// hold the value of the outer state lines above and below them
    #[serde(default)]
    extend: bool,
    #[serde(default)]
    point: Vec<StatePointIn>,
    #[serde(default)]
    line: Vec<StateLineIn>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StatePointIn {
    x: f64,
    y: f64,
    value: f64,
    /// the kind of this point, when it is not that of the state
    kind: Option<StateKindIn>,
    /// a yield stress that holds at the point itself: its polygon gets
    /// the POP that gives it there
    #[serde(default)]
    at_point: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StateLineIn {
    line: Vec<Point>,
    value: Vec<Point>,
    /// the value below the line, when it jumps there
    value_below: Option<Vec<Point>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum MethodIn {
    #[default]
    Bishop,
    Spencer,
    #[serde(rename = "uplift_van")]
    UpliftVan,
}

/// The method of a case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Bishop,
    Spencer,
    UpliftVan,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum DirectionIn {
    Left,
    Right,
    #[default]
    Both,
}

fn default_slice_width() -> f64 {
    Settings::default().max_slice_width
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SettingsIn {
    #[serde(default)]
    method: MethodIn,
    #[serde(default = "default_slice_width")]
    max_slice_width: f64,
    #[serde(default)]
    direction: DirectionIn,
    #[serde(default)]
    min_depth: f64,
    #[serde(default)]
    min_length: f64,
    entry_zone: Option<Point>,
    exit_zone: Option<Point>,
    #[serde(default)]
    min_base_angle: f64,
    #[serde(default)]
    min_thrust_inside: f64,
}

impl Default for SettingsIn {
    fn default() -> Self {
        SettingsIn {
            method: MethodIn::Bishop,
            max_slice_width: default_slice_width(),
            direction: DirectionIn::Both,
            min_depth: 0.0,
            min_length: 0.0,
            entry_zone: None,
            exit_zone: None,
            min_base_angle: 0.0,
            min_thrust_inside: 0.0,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CircleIn {
    xc: f64,
    yc: f64,
    r: f64,
}

/// One number, or `{ min, max, n }`.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RangeIn {
    One(f64),
    Span {
        min: f64,
        max: f64,
        n: usize,
    },
}

impl From<RangeIn> for Range {
    fn from(r: RangeIn) -> Self {
        match r {
            RangeIn::One(v) => Range { min: v, max: v, n: 1 },
            RangeIn::Span { min, max, n } => Range { min, max, n },
        }
    }
}

fn yes() -> bool {
    true
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SearchIn {
    xc: RangeIn,
    yc: RangeIn,
    tangent: RangeIn,
    #[serde(default = "yes")]
    move_grid: bool,
}

impl SettingsIn {
    pub(crate) fn checked(self) -> Result<(Settings, Method), CliError> {
        let method = match self.method {
            MethodIn::Bishop => Method::Bishop,
            MethodIn::Spencer => Method::Spencer,
            MethodIn::UpliftVan => Method::UpliftVan,
        };
        let settings = Settings {
            max_slice_width: self.max_slice_width,
            direction: match self.direction {
                DirectionIn::Left => Direction::Left,
                DirectionIn::Right => Direction::Right,
                DirectionIn::Both => Direction::Both,
            },
            min_depth: self.min_depth,
            min_length: self.min_length,
            entry_zone: self.entry_zone,
            exit_zone: self.exit_zone,
            min_base_angle: self.min_base_angle,
            min_thrust_inside: self.min_thrust_inside,
        };
        settings.validate()?;
        if method != Method::Spencer && (settings.min_base_angle > 0.0 || settings.min_thrust_inside > 0.0) {
            return Err(invalid("min_base_angle and min_thrust_inside are constraints of Spencer; the method is another".into()));
        }
        Ok((settings, method))
    }
}

impl SpencerSearchIn {
    pub(crate) fn checked(&self) -> Result<(SpencerArea, Optimiser), CliError> {
        let area = SpencerArea { points: self.point.iter().map(|p| SearchPoint { from: p.from, to: p.to }).collect() };
        area.validate()?;
        let optimiser = Optimiser { seed: self.seed, population: self.population, generations: self.generations };
        optimiser.validate()?;
        Ok((area, optimiser))
    }
}

impl UpliftVanSearchIn {
    pub(crate) fn checked(&self) -> Result<(UpliftVanArea, Optimiser), CliError> {
        let area = UpliftVanArea {
            xl: self.left.x.into(),
            yl: self.left.y.into(),
            xr: self.right.x.into(),
            yr: self.right.y.into(),
            tangent: self.tangent.into(),
        };
        area.validate()?;
        let optimiser = Optimiser { seed: self.seed, population: self.population, generations: self.generations };
        optimiser.validate()?;
        Ok((area, optimiser))
    }
}

impl SearchIn {
    pub(crate) fn checked(self) -> Result<BishopGrid, CliError> {
        let grid = BishopGrid { xc: self.xc.into(), yc: self.yc.into(), tangent: self.tangent.into(), move_grid: self.move_grid };
        grid.validate()?;
        Ok(grid)
    }
}

/// What a case asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Task {
    /// one slip circle (Bishop or Spencer)
    Circle(Circle),
    /// one slip plane through the given points (Spencer)
    Plane(Vec<Point>),
    /// a grid search (Bishop)
    Search(BishopGrid),
    /// a search with the optimiser (Spencer)
    SpencerSearch(SpencerArea, Optimiser),
    /// one slip plane of two circles (Uplift-Van)
    UpliftVan(DualCircle),
    /// a search with the optimiser (Uplift-Van)
    UpliftVanSearch(UpliftVanArea, Optimiser),
}

/// One stage of a case, ready to run.
#[derive(Clone, Debug)]
pub struct Case {
    /// name of the stage
    pub name: String,
    pub geometry: Geometry,
    pub water: Option<Water>,
    pub state: Option<State>,
    /// loads and degrees of consolidation
    pub loads: Loads,
    /// lines no slip plane may cross
    pub forbidden: Vec<Vec<slipplane2d::Point>>,
    /// the stages before this one, for the yield stress
    pub history: Vec<StageData>,
    /// What the state was made of: Monte Carlo makes it anew with
    /// another POP.
    pub state_spec: Option<StateSpec>,
    /// Monte Carlo: the soils with a `variation` and the `[monte_carlo]`
    /// table (its defaults when the file has none).
    pub monte_carlo: MonteCarlo,
    /// Monte Carlo searches the slip plane in every realisation.
    pub mc_search: bool,
    pub settings: Settings,
    pub method: Method,
    pub task: Task,
}

/// The input of a `State`.
#[derive(Clone, Debug)]
pub struct StateSpec {
    pub kind: StateKind,
    /// the state points, each with its own kind
    pub points: Vec<(StatePoint, StateKind)>,
    pub lines: Vec<StateLine>,
    pub extend: bool,
}

impl StateSpec {
    /// The state on `geometry`, with the POP of every state point of
    /// kind POP times `pop_factor` of that point.
    pub fn build(&self, geometry: &Geometry, pop_factor: impl Fn(&StatePoint) -> f64) -> Result<State, Error> {
        let mut state = State::new(geometry, self.kind, &[], self.lines.clone())?.extended(self.extend);
        for (i, (p, kind)) in self.points.iter().enumerate() {
            let value = if *kind == StateKind::Pop { p.value * pop_factor(p) } else { p.value };
            state = state.with_point(geometry, i, StatePoint { value, ..*p }, *kind)?;
        }
        Ok(state)
    }
}

/// The result of a Spencer run.
#[derive(Clone, Debug)]
pub struct SpencerOutcome {
    /// the slip plane of the case, or the critical one of the search
    pub best: SpencerResult,
    /// the search, when there was one
    pub search: Option<SpencerSearch>,
}

/// The result of an Uplift-Van run.
#[derive(Clone, Debug)]
pub struct UpliftVanOutcome {
    /// the slip plane of the case, or the critical one of the search
    pub best: UpliftVanResult,
    /// the search, when there was one
    pub search: Option<UpliftVanSearch>,
}

/// The result of a case, by its method.
#[derive(Clone, Debug)]
pub enum Answer {
    Bishop(Outcome),
    Spencer(SpencerOutcome),
    UpliftVan(UpliftVanOutcome),
}

impl Answer {
    /// the lowest factor of safety
    pub fn fs(&self) -> f64 {
        match self {
            Answer::Bishop(o) => o.best.fs,
            Answer::Spencer(o) => o.best.fs,
            Answer::UpliftVan(o) => o.best.fs,
        }
    }
}

/// The result of a Bishop run.
#[derive(Clone, Debug)]
pub struct Outcome {
    /// the circle of the case, or the critical circle of the search
    pub best: BishopResult,
    /// the search, when there was one
    pub search: Option<SearchResult>,
}

pub(crate) fn invalid(msg: String) -> CliError {
    CliError::Model(Error::InvalidInput(msg))
}

/// A water line must reach from one end of the model to the other, so
/// that no slip plane can ask for it where it is not.
fn spanning(name: &str, points: &[Point], geometry: &Geometry) -> Result<Polyline, CliError> {
    let line = Polyline::new(name, points)?;
    if line.x_min() > geometry.x_min() || line.x_max() < geometry.x_max() {
        return Err(invalid(format!(
            "{name} runs from x = {} to {}, but must span the model, {} to {}",
            line.x_min(),
            line.x_max(),
            geometry.x_min(),
            geometry.x_max()
        )));
    }
    Ok(line)
}

/// The parts of a stage as the file gives them.
struct Parts {
    surface: Option<Vec<Point>>,
    layer: Vec<LayerIn>,
    polygon: Vec<PolygonIn>,
    water: Option<WaterIn>,
    state: Option<StateIn>,
    load: Vec<UniformLoadIn>,
    line_load: Vec<LineLoadIn>,
    consolidation: Vec<ConsolidationIn>,
    forbidden_line: Vec<ForbiddenLineIn>,
}

/// A stage in core types.
struct Built {
    geometry: Geometry,
    water: Option<Water>,
    state: Option<State>,
    state_spec: Option<StateSpec>,
    loads: Loads,
    forbidden: Vec<Vec<slipplane2d::Point>>,
}

impl Parts {
    /// Convert and check. `at` is put before every message ("stage 'x': ").
    fn build(&self, soils: &[Soil], names: &[String], at: &str) -> Result<Built, CliError> {
        self.build_plain(soils, names).map_err(|e| match e {
            CliError::Model(Error::InvalidInput(msg)) if !at.is_empty() => invalid(format!("{at}{msg}")),
            other => other,
        })
    }

    fn build_plain(&self, soils: &[Soil], names: &[String]) -> Result<Built, CliError> {
        let index = |name: &str, what: &str| {
            names.iter().position(|n| n == name).ok_or_else(|| invalid(format!("{what}: there is no soil '{name}'")))
        };
        // geometry: layers under a surface, polygons, or both
        let mut polygons = Vec::new();
        match (&self.surface, self.layer.is_empty()) {
            (Some(surface), false) => {
                let surface = Polyline::new("surface", surface)?;
                let mut layers = Vec::new();
                for (i, l) in self.layer.iter().enumerate() {
                    let name = format!("layer {i}");
                    layers.push(Layer { soil: index(&l.soil, &name)?, base: Polyline::new(&format!("{name}: base"), &l.base)? });
                }
                polygons.extend(Geometry::from_layers(soils.to_vec(), &surface, &layers)?.polygons().iter().cloned());
            }
            (None, true) => {}
            (Some(_), true) => return Err(invalid("a surface is given but no layers; give [[layer]] or leave the surface out".into())),
            (None, false) => return Err(invalid("layers are given but no surface".into())),
        }
        for (i, p) in self.polygon.iter().enumerate() {
            polygons.push(Polygon::new(index(&p.soil, &format!("polygon {i}"))?, &p.points));
        }
        if polygons.is_empty() {
            return Err(invalid("the case has no geometry: give a surface with [[layer]], or [[polygon]]".into()));
        }
        let geometry = Geometry::new(soils.to_vec(), polygons)?;

        let water = match &self.water {
            None => None,
            Some(w) => {
                let phreatic = match (&w.phreatic, w.phreatic_level) {
                    (Some(points), None) => spanning("water: phreatic", points, &geometry)?,
                    (None, Some(level)) => Polyline::new("water: phreatic_level", &[(geometry.x_min(), level), (geometry.x_max(), level)])?,
                    _ => return Err(invalid("water: give either phreatic (a line) or phreatic_level (one elevation)".into())),
                };
                let mut lines = Vec::new();
                for (i, r) in w.reference_line.iter().enumerate() {
                    let name = format!("water: reference line {i}");
                    let line = spanning(&name, &r.line, &geometry)?;
                    let head = |points: &Vec<Point>, which: &str| spanning(&format!("{name}: {which}"), points, &geometry);
                    lines.push(match (&r.head, &r.head_above, &r.head_below) {
                        (Some(h), None, None) => ReferenceLine::new(line, head(h, "head")?),
                        (None, Some(a), Some(b)) => {
                            ReferenceLine { line, head_above: head(a, "head_above")?, head_below: head(b, "head_below")? }
                        }
                        _ => return Err(invalid(format!("{name}: give either head, or head_above and head_below"))),
                    });
                }
                Some(Water::new(phreatic).with_reference_lines(lines)?.with_suction(w.suction))
            }
        };

        let degrees = |map: &BTreeMap<String, f64>, what: &str| -> Result<Vec<(usize, f64)>, CliError> {
            map.iter().map(|(soil, degree)| Ok((index(soil, what)?, *degree))).collect()
        };
        let mut loads = Loads::default();
        for (i, l) in self.load.iter().enumerate() {
            loads.uniform.push(UniformLoad {
                x_start: l.x_start,
                x_end: l.x_end,
                q: l.q,
                spread: l.spread,
                consolidation: degrees(&l.consolidation, &format!("uniform load {i}: consolidation"))?,
            });
        }
        for (i, l) in self.line_load.iter().enumerate() {
            loads.line.push(LineLoad {
                x: l.x,
                y: l.y,
                force: l.force,
                angle: l.angle,
                spread: l.spread,
                consolidation: degrees(&l.consolidation, &format!("line load {i}: consolidation"))?,
            });
        }
        for (i, c) in self.consolidation.iter().enumerate() {
            let what = format!("consolidation {i}");
            loads.consolidation.push(SoilConsolidation { load: index(&c.load, &what)?, soil: index(&c.soil, &what)?, degree: c.degree });
        }
        loads.validate(&geometry)?;

        let mut state_spec = None;
        let state = match &self.state {
            None => None,
            Some(s) => {
                let core = |k: StateKindIn| match k {
                    StateKindIn::Pop => StateKind::Pop,
                    StateKindIn::Ocr => StateKind::Ocr,
                    StateKindIn::YieldStress => StateKind::YieldStress,
                };
                let kind = core(s.kind);
                // the stage without its state, for the stress at a point
                let bare = StageData { geometry: geometry.clone(), water: water.clone(), loads: loads.clone(), state: None };
                let mut points: Vec<(StatePoint, StateKind)> = Vec::new();
                for (i, p) in s.point.iter().enumerate() {
                    let own = p.kind.map_or(kind, core);
                    let mut point = StatePoint { x: p.x, y: p.y, value: p.value };
                    if !p.at_point {
                        points.push((point, own));
                        continue;
                    }
                    if own != StateKind::YieldStress {
                        return Err(invalid(format!("state point {i}: at_point is for a point of kind \"yield_stress\"")));
                    }
                    if !(p.value.is_finite() && p.value > 0.0) {
                        return Err(invalid(format!("state point {i}: the yield stress must be positive, got {}", p.value)));
                    }
                    let stress = bare
                        .effective_stress(p.x, p.y)?
                        .ok_or_else(|| invalid(format!("state point {i} ({}, {}) is not in the soil", p.x, p.y)))?;
                    point.value = (p.value - stress.max(0.0)).max(0.0);
                    points.push((point, StateKind::Pop));
                }
                let mut lines = Vec::new();
                for (i, l) in s.line.iter().enumerate() {
                    lines.push(StateLine {
                        line: Polyline::new(&format!("state line {i}"), &l.line)?,
                        value: Polyline::new(&format!("state line {i}: value"), &l.value)?,
                        value_below: match &l.value_below {
                            Some(v) => Some(Polyline::new(&format!("state line {i}: value_below"), v)?),
                            None => None,
                        },
                    });
                }
                let spec = StateSpec { kind, points, lines, extend: s.extend };
                let built = spec.build(&geometry, |_| 1.0)?;
                state_spec = Some(spec);
                Some(built)
            }
        };

        if !loads.is_empty() && water.is_none() && loads_have_degrees(&loads) {
            return Err(invalid("degrees of consolidation are given but no water: excess pore pressure needs a phreatic line".into()));
        }
        let mut forbidden = Vec::new();
        for line in &self.forbidden_line {
            forbidden.push(forbidden_line(&line.points)?);
        }
        Ok(Built { geometry, water, state, state_spec, loads, forbidden })
    }
}

fn loads_have_degrees(loads: &Loads) -> bool {
    !loads.consolidation.is_empty()
        || loads.uniform.iter().any(|l| !l.consolidation.is_empty())
        || loads.line.iter().any(|l| !l.consolidation.is_empty())
}

impl Case {
    pub fn load(path: &Path) -> Result<Self, CliError> {
        let text = std::fs::read_to_string(path).map_err(|source| CliError::Io { path: path.to_path_buf(), source })?;
        Self::from_toml(&text)
    }

    /// A case with one stage. A file with more stages is refused: use
    /// `stages_from_toml`.
    pub fn from_toml(text: &str) -> Result<Self, CliError> {
        let mut stages = Self::stages_from_toml(text)?;
        if stages.len() != 1 {
            return Err(invalid(format!("the case has {} stages where one is expected", stages.len())));
        }
        Ok(stages.remove(0))
    }

    /// All stages of the file `path`.
    pub fn load_stages(path: &Path) -> Result<Vec<Self>, CliError> {
        let text = std::fs::read_to_string(path).map_err(|source| CliError::Io { path: path.to_path_buf(), source })?;
        Self::stages_from_toml(&text)
    }

    /// The stages of a case file, in order. Without `[[stage]]` there is
    /// one, made of the top level of the file.
    pub fn stages_from_toml(text: &str) -> Result<Vec<Self>, CliError> {
        Self::stages_from_deserializer(toml::Deserializer::parse(text).map_err(|e| CliError::Parse(e.to_string()))?)
    }

    /// The stages of a case in any serde format with the layout of the
    /// TOML file (the Python bindings pass a dict).
    pub fn stages_from_deserializer<'de, D>(de: D) -> Result<Vec<Self>, CliError>
    where
        D: serde::Deserializer<'de>,
        D::Error: std::fmt::Display,
    {
        let file = CaseFile::deserialize(de).map_err(|e| CliError::Parse(e.to_string()))?;

        let names: Vec<String> = file.soil.iter().map(|s| s.name.clone()).collect();
        let variations: Vec<(usize, Variation)> =
            file.soil.iter().enumerate().filter_map(|(i, s)| s.variation.map(|v| (i, v.into()))).collect();
        let soils: Vec<Soil> = file
            .soil
            .into_iter()
            .map(|s| Soil {
                name: s.name,
                gamma_unsat: s.gamma_unsat,
                gamma_sat: s.gamma_sat,
                strength: s.strength.into(),
                strength_above: s.strength_above.map(Into::into),
            })
            .collect();

        // The parts of a stage as they stand in the file. A stage starts
        // with those of the stage before it; the first with the top level.
        let mut parts = Parts {
            surface: file.surface,
            layer: file.layer,
            polygon: file.polygon,
            water: file.water,
            state: file.state,
            load: file.load.unwrap_or_default(),
            line_load: file.line_load.unwrap_or_default(),
            consolidation: file.consolidation.unwrap_or_default(),
            forbidden_line: file.forbidden_line.unwrap_or_default(),
        };
        let mut built: Vec<(String, Built)> = Vec::new();
        if file.stage.is_empty() {
            built.push(("stage 1".to_string(), parts.build(&soils, &names, "")?));
        }
        for (i, stage) in file.stage.into_iter().enumerate() {
            let name = stage.name.unwrap_or_else(|| format!("stage {}", i + 1));
            if name.trim().is_empty() || name.contains(['/', '\\', ',', '\n']) {
                return Err(invalid(format!("stage {}: the name '{name}' is empty or has a slash, a comma or a line break", i + 1)));
            }
            if built.iter().any(|(other, _)| *other == name) {
                return Err(invalid(format!("two stages are named '{name}'")));
            }
            if stage.surface.is_some() || stage.layer.is_some() {
                parts.surface = stage.surface;
                parts.layer = stage.layer.unwrap_or_default();
            }
            parts.polygon = stage.polygon.unwrap_or(parts.polygon);
            parts.water = stage.water.or(parts.water);
            // The state belongs to the stage that gives it; later stages
            // get its yield stress through the history. Only the first
            // stage takes the state of the top level.
            if i > 0 || stage.state.is_some() {
                parts.state = stage.state;
            }
            parts.load = stage.load.unwrap_or(parts.load);
            parts.line_load = stage.line_load.unwrap_or(parts.line_load);
            parts.consolidation = stage.consolidation.unwrap_or(parts.consolidation);
            parts.forbidden_line = stage.forbidden_line.unwrap_or(parts.forbidden_line);
            let stage_built = parts.build(&soils, &names, &format!("stage '{name}': "))?;
            built.push((name, stage_built));
        }

        let (settings, method) = file.settings.checked()?;

        let given = [
            file.circle.is_some(),
            file.plane.is_some(),
            file.search.is_some(),
            file.spencer_search.is_some(),
            file.uplift_van.is_some(),
            file.uplift_van_search.is_some(),
        ];
        if given.iter().filter(|g| **g).count() != 1 {
            return Err(invalid(
                "give one of [circle] (one slip circle), [plane] (one slip plane), [uplift_van] (one slip plane of two \
                 circles), [search] (a grid of circles), [spencer_search] and [uplift_van_search] (a search for a slip plane)"
                    .into(),
            ));
        }
        let task = if let Some(c) = file.circle {
            if method == Method::UpliftVan {
                return Err(invalid("[circle] is for Bishop and Spencer; with Uplift-Van give [uplift_van]".into()));
            }
            SlipPlane::circle(c.xc, c.yc, c.r)?;
            Task::Circle(Circle { xc: c.xc, yc: c.yc, r: c.r })
        } else if let Some(p) = file.plane {
            if method != Method::Spencer {
                return Err(invalid("[plane] needs method = \"spencer\": Bishop is for circles".into()));
            }
            SlipPlane::polyline(&p.points)?;
            Task::Plane(p.points)
        } else if let Some(s) = file.search {
            if method != Method::Bishop {
                return Err(invalid("[search] is the grid search of Bishop; with Spencer give [spencer_search]".into()));
            }
            Task::Search(s.checked()?)
        } else if let Some(s) = file.spencer_search {
            if method != Method::Spencer {
                return Err(invalid("[spencer_search] needs method = \"spencer\"".into()));
            }
            let (area, optimiser) = s.checked()?;
            Task::SpencerSearch(area, optimiser)
        } else if let Some(u) = file.uplift_van {
            if method != Method::UpliftVan {
                return Err(invalid("[uplift_van] needs method = \"uplift_van\"".into()));
            }
            let dual = DualCircle { xl: u.left.0, yl: u.left.1, xr: u.right.0, yr: u.right.1, tangent: u.tangent };
            dual.validate()?;
            Task::UpliftVan(dual)
        } else if let Some(s) = file.uplift_van_search {
            if method != Method::UpliftVan {
                return Err(invalid("[uplift_van_search] needs method = \"uplift_van\"".into()));
            }
            let (area, optimiser) = s.checked()?;
            Task::UpliftVanSearch(area, optimiser)
        } else {
            return Err(invalid("the case does not say what to compute".into()));
        };
        let mc = file.monte_carlo;
        let monte_carlo = MonteCarlo {
            realisations: mc.as_ref().map_or_else(default_realisations, |m| m.realisations),
            seed: mc.as_ref().map_or(0, |m| m.seed),
            variations,
        };
        monte_carlo.validate(&soils)?;
        // POP can vary only where it is given, as a point in a polygon
        for (soil, v) in &monte_carlo.variations {
            if v.pop == 0.0 {
                continue;
            }
            let name = &soils[*soil].name;
            let mut found = false;
            for (_, b) in &built {
                let Some(spec) = &b.state_spec else { continue };
                let in_soil = |p: &StatePoint| b.geometry.polygon_at(p.x, p.y).is_some_and(|ip| b.geometry.polygons()[ip].soil == *soil);
                if !spec.lines.is_empty() || spec.points.iter().any(|(p, kind)| *kind != StateKind::Pop && in_soil(p)) {
                    return Err(invalid(format!(
                        "monte carlo: the POP of soil '{name}' can vary only with state points of kind \"pop\", without state lines"
                    )));
                }
                found |= spec.points.iter().any(|(p, _)| in_soil(p));
            }
            if !found {
                return Err(invalid(format!("monte carlo: soil '{name}' has a variation of POP but no state point gives it one")));
            }
        }
        let mc_search = mc.is_some_and(|m| m.search);
        let mut history: Vec<StageData> = Vec::new();
        let mut cases = Vec::new();
        for (name, b) in built {
            let data = StageData { geometry: b.geometry.clone(), water: b.water.clone(), loads: b.loads.clone(), state: b.state.clone() };
            cases.push(Case {
                name,
                geometry: b.geometry,
                water: b.water,
                state: b.state,
                loads: b.loads,
                forbidden: b.forbidden,
                history: history.clone(),
                state_spec: b.state_spec,
                monte_carlo: monte_carlo.clone(),
                mc_search,
                settings,
                method,
                task: task.clone(),
            });
            history.push(data);
        }
        Ok(cases)
    }

    pub fn stage(&self) -> Stage<'_> {
        Stage {
            geometry: &self.geometry,
            water: self.water.as_ref(),
            state: self.state.as_ref(),
            loads: (!self.loads.is_empty()).then_some(&self.loads),
            history: &self.history,
            forbidden: &self.forbidden,
        }
    }

    /// Run a Bishop case. A case with another method is refused: use `solve`.
    pub fn run(&self) -> Result<Outcome, CliError> {
        match self.solve()? {
            Answer::Bishop(outcome) => Ok(outcome),
            Answer::Spencer(_) => Err(invalid("the case asks for Spencer, not Bishop".into())),
            Answer::UpliftVan(_) => Err(invalid("the case asks for Uplift-Van, not Bishop".into())),
        }
    }

    /// Run the case with its method.
    pub fn solve(&self) -> Result<Answer, CliError> {
        let stage = self.stage();
        Ok(match (self.method, &self.task) {
            (Method::Bishop, Task::Circle(circle)) => {
                Answer::Bishop(Outcome { best: bishop(&stage, *circle, &self.settings)?, search: None })
            }
            (Method::Bishop, Task::Search(grid)) => {
                let search = bishop_search(&stage, grid, &self.settings)?;
                Answer::Bishop(Outcome { best: search.best.clone(), search: Some(search) })
            }
            (Method::Spencer, Task::Circle(circle)) => {
                Answer::Spencer(SpencerOutcome { best: spencer(&stage, &SlipPlane::Circle(*circle), &self.settings)?, search: None })
            }
            (Method::Spencer, Task::Plane(points)) => {
                let plane = SlipPlane::polyline(points)?;
                Answer::Spencer(SpencerOutcome { best: spencer(&stage, &plane, &self.settings)?, search: None })
            }
            (Method::Spencer, Task::SpencerSearch(area, optimiser)) => {
                let search = spencer_search(&stage, area, optimiser, &self.settings)?;
                Answer::Spencer(SpencerOutcome { best: search.best.clone(), search: Some(search) })
            }
            (Method::UpliftVan, Task::UpliftVan(dual)) => {
                Answer::UpliftVan(UpliftVanOutcome { best: uplift_van(&stage, *dual, &self.settings)?, search: None })
            }
            (Method::UpliftVan, Task::UpliftVanSearch(area, optimiser)) => {
                let search = uplift_van_search(&stage, area, optimiser, &self.settings)?;
                Answer::UpliftVan(UpliftVanOutcome { best: search.best.clone(), search: Some(search) })
            }
            // `from_toml` refuses the other combinations
            _ => return Err(invalid("the method of the case does not fit what it asks for".into())),
        })
    }
}
