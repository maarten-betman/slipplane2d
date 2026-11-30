//! Monte Carlo on a case: `slipplane mc`.
//!
//! The case with the values of the file is run first. Every realisation
//! then has its own strength parameters, the same in all stages, and gives
//! a factor of safety per stage: of the critical slip plane of the first
//! run, or of a new search when `monte_carlo.search` is on.

use crate::input::StateSpec;
use crate::{output, Answer, Case, CliError};
use slipplane2d::{
    bishop, in_parallel, spencer, statistics, uplift_van, Error, Geometry, Realised, SlipPlane, StageData, State, StatePoint,
    Statistics,
};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// The result of a Monte Carlo run.
#[derive(Clone, Debug)]
pub struct McOutcome {
    /// every stage with the values of the file
    pub deterministic: Vec<Result<Answer, String>>,
    /// factor of safety per stage and per realisation; `None` where a
    /// realisation has no slip plane
    pub values: Vec<Vec<Option<f64>>>,
    /// per stage
    pub statistics: Vec<Statistics>,
    /// realisations in which a parameter was held at its limit
    pub clamped: usize,
    /// every realisation was searched
    pub search: bool,
}

fn model_error(e: CliError) -> Error {
    match e {
        CliError::Model(e) => e,
        other => Error::InvalidInput(other.to_string()),
    }
}

/// The stages of one realisation: its soils, and its POP in the state
/// points of every stage and of the stages before it.
pub fn realise(stages: &[Case], realised: &Realised) -> Result<Vec<Case>, Error> {
    let mut history: Vec<StageData> = Vec::new();
    let mut out = Vec::with_capacity(stages.len());
    for stage in stages {
        let geometry = Geometry::new(realised.soils.clone(), stage.geometry.polygons().to_vec())?;
        let state = match &stage.state_spec {
            None => stage.state.clone(),
            Some(StateSpec { kind, points, lines }) => {
                let scaled: Vec<StatePoint> = points
                    .iter()
                    .map(|p| {
                        let factor = geometry.polygon_at(p.x, p.y).map_or(1.0, |ip| realised.pop[geometry.polygons()[ip].soil]);
                        StatePoint { value: p.value * factor, ..*p }
                    })
                    .collect();
                Some(State::new(&geometry, *kind, &scaled, lines.clone())?)
            }
        };
        let data = StageData { geometry: geometry.clone(), water: stage.water.clone(), loads: stage.loads.clone(), state: state.clone() };
        out.push(Case { geometry, state, history: history.clone(), ..stage.clone() });
        history.push(data);
    }
    Ok(out)
}

/// Factor of safety of the slip plane of `answer` on `case`; `None` when
/// it is rejected there.
fn on_the_same_plane(case: &Case, answer: &Answer) -> Result<Option<f64>, Error> {
    let stage = case.stage();
    let fs = match answer {
        Answer::Bishop(o) => bishop(&stage, o.best.circle, &case.settings).map(|r| r.fs),
        Answer::UpliftVan(o) => uplift_van(&stage, o.best.plane, &case.settings).map(|r| r.fs),
        Answer::Spencer(o) => spencer(&stage, &o.best.plane, &case.settings).map(|r| r.fs),
    };
    match fs {
        Ok(fs) => Ok(Some(fs)),
        Err(Error::Rejected(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Run the Monte Carlo of a case: all its stages, all realisations.
pub fn monte_carlo(stages: &[Case]) -> Result<McOutcome, CliError> {
    let first = stages.first().ok_or_else(|| CliError::Parse("the case has no stage".into()))?;
    let mc = &first.monte_carlo;
    if mc.variations.iter().all(|(_, v)| v.is_zero()) {
        return Err(crate::input::invalid("monte carlo: no soil has a variation".into()));
    }
    let search = first.mc_search;
    let deterministic = output::solve_stages(stages)?;
    let draws = mc.draws();
    let soils = first.geometry.soils();
    let rows = in_parallel(mc.realisations, |r| {
        let realised = mc.realise(soils, &draws[r]);
        let cases = realise(stages, &realised)?;
        let mut row = Vec::with_capacity(cases.len());
        for (case, answer) in cases.iter().zip(&deterministic) {
            row.push(if search {
                match case.solve() {
                    Ok(answer) => Some(answer.fs()),
                    Err(CliError::Model(Error::Rejected(_) | Error::NoSlipPlane(_))) => None,
                    Err(e) => return Err(model_error(e)),
                }
            } else {
                match answer {
                    Ok(answer) => on_the_same_plane(case, answer)?,
                    Err(_) => None,
                }
            });
        }
        Ok((row, realised.clamped))
    })?;
    let values: Vec<Vec<Option<f64>>> = (0..stages.len()).map(|i| rows.iter().map(|(row, _)| row[i]).collect()).collect();
    let statistics = values.iter().map(|v| statistics(v)).collect();
    Ok(McOutcome { deterministic, values, statistics, clamped: rows.iter().filter(|r| r.1).count(), search })
}

fn number(v: f64) -> String {
    if v.is_nan() {
        "-".to_string()
    } else {
        format!("{v:.3}")
    }
}

/// What `mc` prints: one line per stage.
pub fn summary(stages: &[Case], res: &McOutcome) -> String {
    let mut s = String::new();
    let n = res.values.first().map_or(0, Vec::len);
    let _ = writeln!(
        s,
        "Monte Carlo: {n} realisations, seed {}, {}",
        stages[0].monte_carlo.seed,
        if res.search { "a search in every realisation" } else { "on the critical slip plane of the case" }
    );
    let _ = writeln!(s, "{:>5}  {:<24} {:>8} {:>8} {:>8} {:>8} {:>8} {:>9}", "stage", "name", "F", "P5", "P50", "P95", "mean", "F < 1");
    for (i, (stage, st)) in stages.iter().zip(&res.statistics).enumerate() {
        let det = res.deterministic[i].as_ref().map_or(f64::NAN, Answer::fs);
        let below = if st.below_one.is_nan() { "-".to_string() } else { format!("{:.1} %", 100.0 * st.below_one) };
        let _ = writeln!(
            s,
            "{:>5}  {:<24} {:>8} {:>8} {:>8} {:>8} {:>8} {:>9}",
            i + 1,
            stage.name,
            number(det),
            number(st.p5),
            number(st.p50),
            number(st.p95),
            number(st.mean),
            below
        );
    }
    let missing: usize = res.statistics.iter().map(|st| st.without_result).sum();
    if missing > 0 {
        let _ = writeln!(s, "note: {missing} factors of safety are missing (no slip plane in that realisation); they are left out of the statistics");
    }
    if res.clamped > 0 {
        let _ = writeln!(s, "note: in {} realisations a parameter was held at its limit (phi at 89 degrees, m at 1 or POP at 0)", res.clamped);
    }
    s
}

/// `montecarlo.csv`: one line per stage.
pub fn montecarlo_csv(stages: &[Case], res: &McOutcome) -> String {
    let mut s = String::from("stage,name,factor_of_safety,p5,p50,p95,mean,share_below_1,realisations,without_result,clamped,search\n");
    let opt = |v: f64| if v.is_nan() { String::new() } else { v.to_string() };
    for (i, (stage, st)) in stages.iter().zip(&res.statistics).enumerate() {
        let det = res.deterministic[i].as_ref().map_or(f64::NAN, Answer::fs);
        let _ = writeln!(
            s,
            "{},{},{},{},{},{},{},{},{},{},{},{}",
            i + 1,
            stage.name,
            opt(det),
            opt(st.p5),
            opt(st.p50),
            opt(st.p95),
            opt(st.mean),
            opt(st.below_one),
            st.computed + st.without_result,
            st.without_result,
            res.clamped,
            res.search
        );
    }
    s
}

/// `realisations.csv`: the factor of safety of every realisation, one
/// column per stage; empty where there is none.
pub fn realisations_csv(res: &McOutcome) -> String {
    let mut s = String::from("realisation");
    for i in 0..res.values.len() {
        let _ = write!(s, ",stage_{}", i + 1);
    }
    s.push('\n');
    for r in 0..res.values.first().map_or(0, Vec::len) {
        let _ = write!(s, "{r}");
        for stage in &res.values {
            let _ = match stage[r] {
                Some(fs) => write!(s, ",{fs}"),
                None => write!(s, ","),
            };
        }
        s.push('\n');
    }
    s
}

/// Write `montecarlo.csv` and `realisations.csv`; returns their paths.
pub fn write_all(dir: &Path, stages: &[Case], res: &McOutcome) -> Result<Vec<PathBuf>, CliError> {
    std::fs::create_dir_all(dir).map_err(|source| CliError::Io { path: dir.to_path_buf(), source })?;
    let mut written = Vec::new();
    for (name, text) in [("montecarlo.csv", montecarlo_csv(stages, res)), ("realisations.csv", realisations_csv(res))] {
        let path = dir.join(name);
        std::fs::write(&path, text).map_err(|source| CliError::Io { path: path.clone(), source })?;
        written.push(path);
    }
    Ok(written)
}

/// The slip plane a Monte Carlo without search runs on, per stage.
pub fn plane_of(answer: &Answer) -> SlipPlane {
    match answer {
        Answer::Bishop(o) => SlipPlane::Circle(o.best.circle),
        Answer::UpliftVan(o) => SlipPlane::Dual(o.best.plane),
        Answer::Spencer(o) => o.best.plane.clone(),
    }
}
