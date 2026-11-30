//! A coupled run: slope stability on the states of an isotache1d
//! settlement case.
//!
//! Two files: the settlement case as isotache1d reads it, and a coupling
//! file with what the stability calculation needs on top of it: the
//! strength of every soil, the fill, the search and a few settings. The
//! geometry is not given twice; soil names link the two files.

use crate::input::{invalid, SearchIn, SettingsIn, StrengthIn};
use crate::{output, Case, CliError, Method, Outcome, Task};
use serde::Deserialize;
use slipplane2d::{base_strength, BishopGrid, Settings};
use slipplane_couple::{
    coupled_run, CoupledResult, Coupling, FillSoil, Moment, SoilStrength, StageResult, SuStress, TimeGrid, DEFAULT_MAX_BAND,
    DEFAULT_MERGE,
};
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
    search: SearchIn,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FillIn {
    name: String,
    gamma_unsat: f64,
    gamma_sat: f64,
    strength: StrengthIn,
    strength_above: Option<StrengthIn>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SoilIn {
    name: String,
    strength: StrengthIn,
    strength_above: Option<StrengthIn>,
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
    pub search: BishopGrid,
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
        if method != Method::Bishop {
            return Err(invalid("a coupled run uses Bishop; leave settings.method out or give \"bishop\"".into()));
        }
        Ok(CoupledCase {
            section: case.section,
            times,
            grid,
            coupling,
            search: file.search.checked()?,
            settings,
            xs,
        })
    }

    pub fn run(&self) -> Result<CoupledResult, CliError> {
        Ok(coupled_run(&self.section, &self.times, &self.grid, &self.coupling, &self.search, &self.settings)?)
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
    let _ = writeln!(s, "coupled run: {} verticals, {} stages, Bishop, grid search", res.xs.len(), res.stages.len());
    let other = match case.coupling.su_stress {
        SuStress::Settlement => "slices",
        SuStress::Slices => "settlement",
    };
    let _ = writeln!(s, "{:>5} {:>12}  {:<16} {:>8} {:>10} {:>12}  circle (xc, yc, r)", "stage", "t [day]", "state", "F", format!("F {other}"), "settled [m]");
    for (i, st) in res.stages.iter().enumerate() {
        let fs = |v: Option<f64>| v.map_or("-".to_string(), |f| format!("{f:.3}"));
        let circle = st.search.as_ref().map_or("no slip circle".to_string(), |r| {
            let c = r.best.circle;
            format!("({:.2}, {:.2}, {:.2}){}", c.xc, c.yc, c.r, if r.on_edge() { "  on the edge of the grid" } else { "" })
        });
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
        let c = st.search.as_ref().map(|r| r.best.circle);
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
            st.search.as_ref().map_or(String::new(), |r| r.on_edge().to_string()),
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
    let Some(search) = &st.search else { return Ok(None) };
    let m = &st.model;
    let mut s = String::from("slice,x_mid,base_mid,soil,model,c,tan_phi,model_other,c_other,tan_phi_other\n");
    for (i, r) in search.best.slices.iter().enumerate() {
        let other = base_strength(&m.geometry, Some(&m.water), Some(&m.other_state), &r.slice)?;
        let _ = writeln!(
            s,
            "{},{},{},{},{},{},{},{},{},{}",
            i,
            r.slice.x_mid,
            r.slice.base_mid,
            m.geometry.soils()[r.slice.soil].name,
            output::model(r.strength.model),
            r.strength.c,
            r.strength.tan_phi,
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
        let plain = Case {
            name: format!("stage {i}"),
            loads: Default::default(),
            forbidden: Vec::new(),
            history: Vec::new(),
            geometry: st.model.geometry.clone(),
            water: Some(st.model.water.clone()),
            state: Some(st.model.state.clone()),
            settings: case.settings,
            method: Method::Bishop,
            task: Task::Search(case.search),
        };
        match &st.search {
            Some(search) => {
                let outcome = Outcome { best: search.best.clone(), search: Some(search.clone()) };
                written.extend(output::write_all(&sub, &plain, &outcome)?);
            }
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
