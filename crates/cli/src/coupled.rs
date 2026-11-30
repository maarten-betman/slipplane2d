//! A coupled run: slope stability on the states of an isotache1d
//! settlement case.
//!
//! Two files: the settlement case as isotache1d reads it, and a coupling
//! file with what the stability calculation needs on top of it: the
//! strength of every soil, the fill, the search and a few settings. The
//! geometry is not given twice; soil names link the two files.

use crate::input::{
    invalid, ForbiddenLineIn, MonteCarloIn, SearchIn, SettingsIn, SpencerSearchIn, StrengthIn, UniformLoadIn, UpliftVanSearchIn,
    VariationIn,
};
use crate::{output, Answer, Case, CliError, Method, Outcome, SpencerOutcome, Task, UpliftVanOutcome};
use serde::Deserialize;
use slipplane2d::{base_strength, forbidden_line, BaseStrength, Settings, Slice};
use slipplane_couple::{
    coupled_monte_carlo, coupled_run_with, CoupledMc, CoupledMonteCarlo, CoupledResult, Coupling, ExtraLine, ExtraUniform, Extras,
    FillSoil, Found, Moment, Search, SoilStrength, StageResult, SuStress, TimeGrid, DEFAULT_MAX_BAND, DEFAULT_MERGE,
};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CouplingFile {
    fill: FillIn,
    soil: Vec<SoilIn>,
    #[serde(default)]
    coupling: CouplingIn,
    #[serde(default)]
    settings: SettingsIn,
    search: Option<SearchIn>,
    uplift_van_search: Option<UpliftVanSearchIn>,
    spencer_search: Option<SpencerSearchIn>,
    #[serde(default)]
    load: Vec<UniformLoadIn>,
    #[serde(default)]
    line_load: Vec<LineLoadIn>,
    #[serde(default)]
    forbidden_line: Vec<ForbiddenLineIn>,
    monte_carlo: Option<MonteCarloIn>,
}

/// A line load of a coupled run: it stands on the settled surface, so it
/// has no y.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LineLoadIn {
    x: f64,
    force: f64,
    #[serde(default)]
    angle: f64,
    #[serde(default)]
    spread: f64,
    #[serde(default)]
    consolidation: BTreeMap<String, f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FillIn {
    name: String,
    gamma_unsat: f64,
    gamma_sat: f64,
    strength: StrengthIn,
    strength_above: Option<StrengthIn>,
    variation: Option<VariationIn>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SoilIn {
    name: String,
    strength: StrengthIn,
    strength_above: Option<StrengthIn>,
    variation: Option<VariationIn>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum SuStressIn {
    #[default]
    Settlement,
    Slices,
}

fn default_spacing() -> f64 {
    2.0
}

fn default_merge() -> f64 {
    DEFAULT_MERGE
}

fn default_band() -> f64 {
    DEFAULT_MAX_BAND
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CouplingIn {
    times: Option<Vec<f64>>,
    #[serde(default)]
    su_stress: SuStressIn,
    tau_ref: Option<f64>,
    #[serde(default = "default_spacing")]
    max_spacing: f64,
    x_min: Option<f64>,
    x_max: Option<f64>,
    #[serde(default = "default_merge")]
    merge: f64,
    #[serde(default = "default_band")]
    max_band: f64,
}

impl Default for CouplingIn {
    fn default() -> Self {
        CouplingIn {
            times: None,
            su_stress: SuStressIn::Settlement,
            tau_ref: None,
            max_spacing: default_spacing(),
            x_min: None,
            x_max: None,
            merge: default_merge(),
            max_band: default_band(),
        }
    }
}

/// A coupled case, ready to run.
#[derive(Clone, Debug)]
pub struct CoupledCase {
    pub section: slipplane_couple::isotache1d::Section,
    /// times of the stages that are asked for [day]
    pub times: Vec<f64>,
    pub grid: TimeGrid,
    pub coupling: Coupling,
    pub method: Method,
    pub search: Search,
    /// loads and forbidden lines that are not in the settlement case
    pub extras: Extras,
    /// Monte Carlo: the variations of the settlement case and of the
    /// coupling, and the `[monte_carlo]` table of the coupling file
    pub monte_carlo: CoupledMonteCarlo,
    pub settings: Settings,
    /// the verticals of the run
    pub xs: Vec<f64>,
}

fn read(path: &Path) -> Result<String, CliError> {
    std::fs::read_to_string(path).map_err(|source| CliError::Io { path: path.to_path_buf(), source })
}

impl CoupledCase {
    pub fn load(settlement: &Path, coupling: &Path) -> Result<Self, CliError> {
        Self::from_toml(&read(settlement)?, &read(coupling)?)
    }

    /// `settlement` is the text of an isotache1d case file, `coupling`
    /// that of the coupling file.
    pub fn from_toml(settlement: &str, coupling: &str) -> Result<Self, CliError> {
        let case = isotache_cli::Case::from_toml(settlement).map_err(|e| CliError::Coupled(format!("settlement case: {e}")))?;
        Self::from_case(case, toml::Deserializer::parse(coupling).map_err(|e| CliError::Parse(e.to_string()))?)
    }

    /// From a settlement case that was read already and the coupling in
    /// any serde format with the layout of the coupling file (the Python
    /// bindings pass a dict).
    pub fn from_case<'de, D>(case: isotache_cli::Case, coupling: D) -> Result<Self, CliError>
    where
        D: serde::Deserializer<'de>,
        D::Error: std::fmt::Display,
    {
        let file = CouplingFile::deserialize(coupling).map_err(|e| CliError::Parse(e.to_string()))?;

        let mut strength: Vec<(String, slipplane2d::Variation)> = Vec::new();
        strength.extend(file.fill.variation.map(|v| (file.fill.name.clone(), v.into())));
        strength.extend(file.soil.iter().filter_map(|s| s.variation.map(|v| (s.name.clone(), v.into()))));
        let mc = &file.monte_carlo;
        let monte_carlo = CoupledMonteCarlo {
            realisations: mc.as_ref().map_or(1000, |m| m.realisations),
            seed: mc.as_ref().map_or(0, |m| m.seed),
            settlement: case.monte_carlo.clone(),
            strength,
            search: mc.as_ref().is_some_and(|m| m.search),
        };
        let c = file.coupling;
        let coupling = Coupling {
            fill: FillSoil {
                name: file.fill.name,
                gamma_unsat: file.fill.gamma_unsat,
                gamma_sat: file.fill.gamma_sat,
                strength: file.fill.strength.into(),
                strength_above: file.fill.strength_above.map(Into::into),
            },
            soils: file
                .soil
                .into_iter()
                .map(|s| SoilStrength { name: s.name, strength: s.strength.into(), strength_above: s.strength_above.map(Into::into) })
                .collect(),
            su_stress: match c.su_stress {
                SuStressIn::Settlement => SuStress::Settlement,
                SuStressIn::Slices => SuStress::Slices,
            },
            tau_ref: c.tau_ref,
            max_spacing: c.max_spacing,
            x_min: c.x_min,
            x_max: c.x_max,
            merge: c.merge,
            max_band: c.max_band,
        };
        let xs = coupling.verticals(&case.section)?;
        // soil at every vertical: the settlement run would refuse it later
        for &x in &xs {
            if case.section.profile(x).is_empty() {
                return Err(CliError::Coupled(format!("settlement case: no soil at x = {x}")));
            }
        }

        let times = c.times.unwrap_or_else(|| case.times.clone());
        if times.is_empty() {
            return Err(invalid("coupling: times is empty".into()));
        }
        if !times.iter().all(|t| t.is_finite() && *t >= 0.0) {
            return Err(invalid("coupling: times must be zero or more".into()));
        }
        let t_end = times.iter().cloned().fold(case.t_end, f64::max);
        if t_end.is_nan() || t_end <= 0.0 {
            return Err(invalid(format!("coupling: the end time must be positive, got {t_end}")));
        }
        let grid = TimeGrid { dt0: case.dt0, growth: case.growth, dt_max: case.dt_max, t_end: Some(t_end) };
        let (settings, method) = file.settings.checked()?;
        let search = match (method, file.search, file.uplift_van_search, file.spencer_search) {
            (Method::Bishop, Some(s), None, None) => Search::Bishop(s.checked()?),
            (Method::UpliftVan, None, Some(s), None) => {
                let (area, optimiser) = s.checked()?;
                Search::UpliftVan(area, optimiser)
            }
            (Method::Spencer, None, None, Some(s)) => {
                let (area, optimiser) = s.checked()?;
                Search::Spencer(area, optimiser)
            }
            _ => {
                return Err(invalid(
                    "coupling: give the search of the method and no other: [search] with Bishop, [uplift_van_search] with \
                     method = \"uplift_van\", [spencer_search] with method = \"spencer\""
                        .into(),
                ))
            }
        };

        // Loads and forbidden lines. The numbers are checked on the
        // ground after the first time step, so that `--check` refuses
        // what a run would refuse.
        let named = |map: &BTreeMap<String, f64>| map.iter().map(|(name, degree)| (name.clone(), *degree)).collect::<Vec<_>>();
        let mut extras = Extras::default();
        for l in &file.load {
            extras.uniform.push(ExtraUniform { x_start: l.x_start, x_end: l.x_end, q: l.q, spread: l.spread, consolidation: named(&l.consolidation) });
        }
        for l in &file.line_load {
            extras.line.push(ExtraLine { x: l.x, force: l.force, angle: l.angle, spread: l.spread, consolidation: named(&l.consolidation) });
        }
        for line in &file.forbidden_line {
            extras.forbidden.push(forbidden_line(&line.points)?);
        }
        extras.validate(&case.section, &coupling)?;
        if !extras.is_empty() {
            let res = case.section.run(&xs, &[case.dt0], case.dt0, case.growth, case.dt_max).map_err(slipplane_couple::Error::Settlement)?;
            let state = res.state(&case.section, 0).ok_or_else(|| CliError::Coupled("the settlement case has no state after its first time step".into()))?;
            slipplane_couple::build_stage(&case.section, &state, &coupling)?.add_extras(&extras)?;
        }
        // The Monte Carlo is checked when the file has its table or a
        // variation; a file without them is not a bad file.
        let has_variation = monte_carlo.strength.iter().any(|(_, v)| !v.is_zero()) || !monte_carlo.settlement.variations.is_empty();
        if mc.is_some() || !monte_carlo.strength.is_empty() {
            if has_variation {
                monte_carlo.validate(&case.section, &coupling)?;
            } else {
                return Err(invalid("monte carlo: no soil has a variation, in the settlement case or in the coupling".into()));
            }
        }
        Ok(CoupledCase { section: case.section, times, grid, coupling, method, search, extras, monte_carlo, settings, xs })
    }

    /// The Monte Carlo of the coupled run.
    pub fn run_monte_carlo(&self) -> Result<CoupledMc, CliError> {
        Ok(coupled_monte_carlo(
            &self.section,
            &self.times,
            &self.grid,
            &self.coupling,
            &self.search,
            &self.settings,
            &self.extras,
            &self.monte_carlo,
        )?)
    }

    pub fn run(&self) -> Result<CoupledResult, CliError> {
        Ok(coupled_run_with(&self.section, &self.times, &self.grid, &self.coupling, &self.search, &self.settings, &self.extras)?)
    }

    /// Stage `i` of a run as a plain case with its result, as `run`
    /// gives it: for the output files and for Python.
    pub fn plain_stage(&self, i: usize, st: &StageResult) -> (Case, Option<Answer>) {
        let task = match &self.search {
            Search::Bishop(grid) => Task::Search(*grid),
            Search::UpliftVan(area, optimiser) => Task::UpliftVanSearch(*area, *optimiser),
            Search::Spencer(area, optimiser) => Task::SpencerSearch(area.clone(), *optimiser),
        };
        let case = Case {
            name: format!("stage {i}"),
            geometry: st.model.geometry.clone(),
            water: Some(st.model.water.clone()),
            state: Some(st.model.state.clone()),
            loads: st.model.loads.clone(),
            forbidden: st.model.forbidden.clone(),
            history: Vec::new(),
            state_spec: None,
            monte_carlo: slipplane2d::MonteCarlo { realisations: 1, seed: 0, variations: Vec::new() },
            mc_search: false,
            settings: self.settings,
            method: self.method,
            task,
        };
        let answer = st.found.as_ref().map(|found| match found {
            Found::Bishop(s) => Answer::Bishop(Outcome { best: s.best.clone(), search: Some(s.clone()) }),
            Found::UpliftVan(s) => Answer::UpliftVan(UpliftVanOutcome { best: s.best.clone(), search: Some(s.clone()) }),
            Found::Spencer(s) => Answer::Spencer(SpencerOutcome { best: s.best.clone(), search: Some(s.clone()) }),
        });
        (case, answer)
    }
}

/// How a stage is named in the table and the files.
fn moment(m: Moment) -> (&'static str, Option<f64>) {
    match m {
        Moment::Time => ("time", None),
        Moment::Before(t) => ("ramp_end", Some(t)),
        Moment::After(t) => ("after_load", Some(t)),
    }
}

/// What `coupled` prints: one line per stage.
pub fn summary(case: &CoupledCase, res: &CoupledResult) -> String {
    let mut s = String::new();
    let method = match case.method {
        Method::Bishop => "Bishop, grid search",
        Method::UpliftVan => "Uplift-Van, search",
        Method::Spencer => "Spencer, search",
    };
    let _ = writeln!(s, "coupled run: {} verticals, {} stages, {method}", res.xs.len(), res.stages.len());
    let other = match case.coupling.su_stress {
        SuStress::Settlement => "slices",
        SuStress::Slices => "settlement",
    };
    let _ = writeln!(s, "{:>5} {:>12}  {:<16} {:>8} {:>10} {:>12}  {}", "stage", "t [day]", "state", "F", format!("F {other}"), "settled [m]", if case.method == Method::Bishop { "circle (xc, yc, r)" } else { "slip plane, from x to x" });
    for (i, st) in res.stages.iter().enumerate() {
        let fs = |v: Option<f64>| v.map_or("-".to_string(), |f| format!("{f:.3}"));
        let circle = match &st.found {
            None => "no slip plane".to_string(),
            Some(Found::Bishop(r)) => {
                let c = r.best.circle;
                format!("({:.2}, {:.2}, {:.2}){}", c.xc, c.yc, c.r, if r.on_edge() { "  on the edge of the grid" } else { "" })
            }
            Some(found) => {
                let (a, b) = match found {
                    Found::UpliftVan(r) => (r.best.slices[0].slice.x_left, r.best.slices[r.best.slices.len() - 1].slice.x_right),
                    Found::Spencer(r) => (r.best.slices[0].slice.x_left, r.best.slices[r.best.slices.len() - 1].slice.x_right),
                    Found::Bishop(_) => (0.0, 0.0),
                };
                format!("{a:.2} to {b:.2}{}", if found.on_edge() { "  on a bound of the search area" } else { "" })
            }
        };
        let _ = writeln!(
            s,
            "{:>5} {:>12.3}  {:<16} {:>8} {:>10} {:>12.3}  {}",
            i,
            st.t,
            moment(st.moment).0,
            fs(st.fs()),
            fs(st.fs_other),
            st.model.max_settlement.0,
            circle
        );
    }
    if let Some(low) = res.stages.iter().filter_map(|st| st.fs().map(|f| (f, st.t))).min_by(|a, b| a.0.total_cmp(&b.0)) {
        let _ = writeln!(s, "lowest factor of safety {:.3} at t = {:.3} days", low.0, low.1);
    }
    let worst = res.stages.iter().map(|st| st.model.stress_check).max_by(|a, b| a.max_difference.abs().total_cmp(&b.max_difference.abs()));
    if let Some(w) = worst {
        let _ = writeln!(
            s,
            "total vertical stress, stability minus settlement: at most {:.1} kPa (at x = {:.2}, y = {:.2}: {:.1} against {:.1})",
            w.max_difference, w.x, w.y, w.stability, w.settlement
        );
    }
    s
}

/// `stages.csv`: one line per stage.
pub fn stages_csv(res: &CoupledResult) -> String {
    let mut s = String::from(
        "stage,t_day,state,load_step_day,factor_of_safety,xc,yc,r,factor_of_safety_other,on_edge,max_settlement_m,\
         x_max_settlement,stress_difference_kPa,x_stress,y_stress\n",
    );
    let opt = |v: Option<f64>| v.map_or(String::new(), |f| f.to_string());
    for (i, st) in res.stages.iter().enumerate() {
        let (name, step) = moment(st.moment);
        let c = st.search().map(|r| r.best.circle);
        let check = st.model.stress_check;
        let _ = writeln!(
            s,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            i,
            st.t,
            name,
            opt(step),
            opt(st.fs()),
            opt(c.map(|c| c.xc)),
            opt(c.map(|c| c.yc)),
            opt(c.map(|c| c.r)),
            opt(st.fs_other),
            st.found.as_ref().map_or(String::new(), |r| r.on_edge().to_string()),
            st.model.max_settlement.0,
            st.model.max_settlement.1,
            check.max_difference,
            check.x,
            check.y
        );
    }
    s
}

/// `strength_routes.csv` of a stage: the strength at the base of every
/// slice of the critical circle by both choices of `su_stress`.
fn routes_csv(st: &StageResult) -> Result<Option<String>, CliError> {
    let rows: Vec<(&Slice, &BaseStrength)> = match &st.found {
        None => return Ok(None),
        Some(Found::Bishop(s)) => s.best.slices.iter().map(|r| (&r.slice, &r.strength)).collect(),
        Some(Found::UpliftVan(s)) => s.best.slices.iter().map(|r| (&r.slice, &r.strength)).collect(),
        Some(Found::Spencer(s)) => s.best.slices.iter().map(|r| (&r.slice, &r.strength)).collect(),
    };
    let m = &st.model;
    let mut s = String::from("slice,x_mid,base_mid,soil,model,c,tan_phi,model_other,c_other,tan_phi_other\n");
    for (i, (slice, strength)) in rows.into_iter().enumerate() {
        let other = base_strength(&m.geometry, Some(&m.water), Some(&m.other_state), slice)?;
        let _ = writeln!(
            s,
            "{},{},{},{},{},{},{},{},{},{}",
            i,
            slice.x_mid,
            slice.base_mid,
            m.geometry.soils()[slice.soil].name,
            output::model(strength.model),
            strength.c,
            strength.tan_phi,
            output::model(other.model),
            other.c,
            other.tan_phi
        );
    }
    Ok(Some(s))
}

/// Write `stages.csv` and, per stage, a directory `stage_<n>` with the
/// files of a plain run (so that the plot script draws it) and
/// `strength_routes.csv`. A stage without a slip circle gets the files of
/// its cross-section only.
pub fn write_all(dir: &Path, case: &CoupledCase, res: &CoupledResult) -> Result<Vec<PathBuf>, CliError> {
    let io = |path: &Path, source| CliError::Io { path: path.to_path_buf(), source };
    std::fs::create_dir_all(dir).map_err(|e| io(dir, e))?;
    let mut written = Vec::new();
    let path = dir.join("stages.csv");
    std::fs::write(&path, stages_csv(res)).map_err(|e| io(&path, e))?;
    written.push(path);
    for (i, st) in res.stages.iter().enumerate() {
        let sub = dir.join(format!("stage_{i}"));
        let (plain, answer) = case.plain_stage(i, st);
        match &answer {
            Some(answer) => written.extend(output::write_answer(&sub, &plain, answer)?),
            None => written.extend(output::write_section(&sub, &plain)?),
        }
        if let Some(text) = routes_csv(st)? {
            let path = sub.join("strength_routes.csv");
            std::fs::write(&path, text).map_err(|e| io(&path, e))?;
            written.push(path);
        }
    }
    Ok(written)
}

/// What `coupled-mc` prints: one line per stage.
pub fn mc_summary(case: &CoupledCase, res: &CoupledMc) -> String {
    let mut s = String::new();
    let mc = &case.monte_carlo;
    let _ = writeln!(
        s,
        "coupled Monte Carlo: {} realisations, seed {}, {}",
        mc.realisations,
        mc.seed,
        if mc.search { "a search in every realisation" } else { "on the critical slip plane of the mean run" }
    );
    let _ = writeln!(s, "{:>5} {:>12}  {:<16} {:>8} {:>8} {:>8} {:>8} {:>8} {:>9}", "stage", "t [day]", "state", "F", "P5", "P50", "P95", "mean", "F < 1");
    let number = |v: f64| if v.is_nan() { "-".to_string() } else { format!("{v:.3}") };
    for (i, (st, stats)) in res.deterministic.stages.iter().zip(&res.statistics).enumerate() {
        let below = if stats.below_one.is_nan() { "-".to_string() } else { format!("{:.1} %", 100.0 * stats.below_one) };
        let _ = writeln!(
            s,
            "{:>5} {:>12.3}  {:<16} {:>8} {:>8} {:>8} {:>8} {:>8} {:>9}",
            i,
            st.t,
            moment(st.moment).0,
            number(st.fs().unwrap_or(f64::NAN)),
            number(stats.p5),
            number(stats.p50),
            number(stats.p95),
            number(stats.mean),
            below
        );
    }
    let missing: usize = res.deterministic.stages.iter().zip(&res.statistics).filter(|(st, _)| st.fs().is_some()).map(|(_, stats)| stats.without_result).sum();
    if missing > 0 {
        let _ = writeln!(s, "note: {missing} factors of safety are missing (no slip plane in that realisation); they are left out of the statistics");
    }
    if res.clamped > 0 {
        let _ = writeln!(s, "note: in {} realisations a parameter was held at its limit", res.clamped);
    }
    s
}

/// `montecarlo.csv` of a coupled run: one line per stage.
pub fn mc_csv(case: &CoupledCase, res: &CoupledMc) -> String {
    let mut s = String::from("stage,t_day,state,factor_of_safety,p5,p50,p95,mean,share_below_1,realisations,without_result,clamped,search\n");
    let opt = |v: f64| if v.is_nan() { String::new() } else { v.to_string() };
    for (i, (st, stats)) in res.deterministic.stages.iter().zip(&res.statistics).enumerate() {
        let _ = writeln!(
            s,
            "{},{},{},{},{},{},{},{},{},{},{},{},{}",
            i,
            st.t,
            moment(st.moment).0,
            opt(st.fs().unwrap_or(f64::NAN)),
            opt(stats.p5),
            opt(stats.p50),
            opt(stats.p95),
            opt(stats.mean),
            opt(stats.below_one),
            stats.computed + stats.without_result,
            stats.without_result,
            res.clamped,
            case.monte_carlo.search
        );
    }
    s
}

/// Write `montecarlo.csv` and `realisations.csv` (one column per stage,
/// numbered from 0 as in `stages.csv`); returns their paths.
pub fn write_mc(dir: &Path, case: &CoupledCase, res: &CoupledMc) -> Result<Vec<PathBuf>, CliError> {
    let io = |path: &Path, source| CliError::Io { path: path.to_path_buf(), source };
    std::fs::create_dir_all(dir).map_err(|e| io(dir, e))?;
    let mut rows = String::from("realisation");
    for i in 0..res.values.len() {
        let _ = write!(rows, ",stage_{i}");
    }
    rows.push('\n');
    for r in 0..res.values.first().map_or(0, Vec::len) {
        let _ = write!(rows, "{r}");
        for stage in &res.values {
            let _ = match stage[r] {
                Some(fs) => write!(rows, ",{fs}"),
                None => write!(rows, ","),
            };
        }
        rows.push('\n');
    }
    let mut written = Vec::new();
    for (name, text) in [("montecarlo.csv", mc_csv(case, res)), ("realisations.csv", rows)] {
        let path = dir.join(name);
        std::fs::write(&path, text).map_err(|e| io(&path, e))?;
        written.push(path);
    }
    Ok(written)
}
