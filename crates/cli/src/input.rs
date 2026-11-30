//! The TOML case file.
//!
//! The serde types below mirror the file. `Case::from_toml` converts them
//! to the core types, which validate the numbers. Everything a run can
//! reject as input is rejected here already, so `check` and `run` refuse
//! the same files.

use crate::CliError;
use serde::Deserialize;
use slipplane2d::{
    bishop, bishop_search, spencer, spencer_search, uplift_van, uplift_van_search, BishopGrid, BishopResult, Circle, Direction,
    DualCircle, Error, Geometry, Interval, Layer, Optimiser, Polygon, Polyline, Range, ReferenceLine, SearchPoint, SearchResult,
    Settings, SlipPlane, Soil, SpencerArea, SpencerResult, SpencerSearch, Stage, State, StateKind, StateLine, StatePoint, Strength,
    UpliftVanArea, UpliftVanResult, UpliftVanSearch, Water,
};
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
struct UpliftVanSearchIn {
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
struct SpencerSearchIn {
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

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LayerIn {
    soil: String,
    base: Vec<Point>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PolygonIn {
    soil: String,
    points: Vec<Point>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WaterIn {
    phreatic: Option<Vec<Point>>,
    phreatic_level: Option<f64>,
    #[serde(default)]
    suction: bool,
    #[serde(default)]
    reference_line: Vec<ReferenceLineIn>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReferenceLineIn {
    line: Vec<Point>,
    head: Option<Vec<Point>>,
    head_above: Option<Vec<Point>>,
    head_below: Option<Vec<Point>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StateKindIn {
    Pop,
    Ocr,
    YieldStress,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StateIn {
    kind: StateKindIn,
    #[serde(default)]
    point: Vec<StatePointIn>,
    #[serde(default)]
    line: Vec<StateLineIn>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StatePointIn {
    x: f64,
    y: f64,
    value: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StateLineIn {
    line: Vec<Point>,
    value: Vec<Point>,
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
}

impl Default for SettingsIn {
    fn default() -> Self {
        SettingsIn {
            method: MethodIn::Bishop,
            max_slice_width: default_slice_width(),
            direction: DirectionIn::Both,
            min_depth: 0.0,
            min_length: 0.0,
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
        };
        settings.validate()?;
        Ok((settings, method))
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

/// A case, ready to run.
#[derive(Clone, Debug)]
pub struct Case {
    pub geometry: Geometry,
    pub water: Option<Water>,
    pub state: Option<State>,
    pub settings: Settings,
    pub method: Method,
    pub task: Task,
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

impl Case {
    pub fn load(path: &Path) -> Result<Self, CliError> {
        let text = std::fs::read_to_string(path).map_err(|source| CliError::Io { path: path.to_path_buf(), source })?;
        Self::from_toml(&text)
    }

    pub fn from_toml(text: &str) -> Result<Self, CliError> {
        let file: CaseFile = toml::from_str(text).map_err(|e| CliError::Parse(e.to_string()))?;

        let names: Vec<String> = file.soil.iter().map(|s| s.name.clone()).collect();
        let index = |name: &str, what: &str| {
            names.iter().position(|n| n == name).ok_or_else(|| invalid(format!("{what}: there is no soil '{name}'")))
        };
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

        // geometry: layers under a surface, polygons, or both
        let mut polygons = Vec::new();
        match (&file.surface, file.layer.is_empty()) {
            (Some(surface), false) => {
                let surface = Polyline::new("surface", surface)?;
                let mut layers = Vec::new();
                for (i, l) in file.layer.iter().enumerate() {
                    let name = format!("layer {i}");
                    layers.push(Layer { soil: index(&l.soil, &name)?, base: Polyline::new(&format!("{name}: base"), &l.base)? });
                }
                polygons.extend(Geometry::from_layers(soils.clone(), &surface, &layers)?.polygons().iter().cloned());
            }
            (None, true) => {}
            (Some(_), true) => return Err(invalid("a surface is given but no layers; give [[layer]] or leave the surface out".into())),
            (None, false) => return Err(invalid("layers are given but no surface".into())),
        }
        for (i, p) in file.polygon.iter().enumerate() {
            polygons.push(Polygon::new(index(&p.soil, &format!("polygon {i}"))?, &p.points));
        }
        if polygons.is_empty() {
            return Err(invalid("the case has no geometry: give a surface with [[layer]], or [[polygon]]".into()));
        }
        let geometry = Geometry::new(soils, polygons)?;

        let water = match file.water {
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

        let state = match file.state {
            None => None,
            Some(s) => {
                let kind = match s.kind {
                    StateKindIn::Pop => StateKind::Pop,
                    StateKindIn::Ocr => StateKind::Ocr,
                    StateKindIn::YieldStress => StateKind::YieldStress,
                };
                let points: Vec<StatePoint> = s.point.iter().map(|p| StatePoint { x: p.x, y: p.y, value: p.value }).collect();
                let mut lines = Vec::new();
                for (i, l) in s.line.iter().enumerate() {
                    lines.push(StateLine {
                        line: Polyline::new(&format!("state line {i}"), &l.line)?,
                        value: Polyline::new(&format!("state line {i}: value"), &l.value)?,
                    });
                }
                Some(State::new(&geometry, kind, &points, lines)?)
            }
        };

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
            let area = SpencerArea { points: s.point.iter().map(|p| SearchPoint { from: p.from, to: p.to }).collect() };
            area.validate()?;
            let optimiser = Optimiser { seed: s.seed, population: s.population, generations: s.generations };
            optimiser.validate()?;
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
            let area = UpliftVanArea {
                xl: s.left.x.into(),
                yl: s.left.y.into(),
                xr: s.right.x.into(),
                yr: s.right.y.into(),
                tangent: s.tangent.into(),
            };
            area.validate()?;
            let optimiser = Optimiser { seed: s.seed, population: s.population, generations: s.generations };
            optimiser.validate()?;
            Task::UpliftVanSearch(area, optimiser)
        } else {
            return Err(invalid("the case does not say what to compute".into()));
        };
        Ok(Case { geometry, water, state, settings, method, task })
    }

    pub fn stage(&self) -> Stage<'_> {
        Stage { geometry: &self.geometry, water: self.water.as_ref(), state: self.state.as_ref() }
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
