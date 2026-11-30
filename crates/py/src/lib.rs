//! Python bindings: module `slipplane_stability`.
//!
//! A case is a path to a TOML file or a dict with the same layout (see
//! `examples/embankment.toml`). The calculation runs without the GIL.

use numpy::{IntoPyArray, PyArray1, PyArray2};
use pyo3::exceptions::{PyIndexError, PyOSError, PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;
use slipplane2d::{BaseStrength, Direction, Error, Model, Slice, SlipPlane};
use slipplane_cli::{Answer, Case, CliError, CoupledCase, Method, Outcome, Task};
use slipplane_couple::{CoupledResult as CoupledRun, Moment};
use std::path::PathBuf;

/// Bad input is a ValueError, a file problem an OSError, and a valid case
/// without a slip plane a RuntimeError.
fn py_err(e: CliError) -> PyErr {
    match e {
        CliError::Io { .. } => PyOSError::new_err(e.to_string()),
        CliError::Parse(_) | CliError::Model(Error::InvalidInput(_)) | CliError::Coupled(_) => PyValueError::new_err(e.to_string()),
        CliError::Model(Error::Rejected(_) | Error::NoSlipPlane(_)) => PyRuntimeError::new_err(e.to_string()),
    }
}

fn path_of(arg: &Bound<'_, PyAny>, what: &str) -> PyResult<PathBuf> {
    arg.extract().map_err(|_| PyValueError::new_err(format!("{what} must be a dict or the path of a TOML file")))
}

/// A dict with the layout of the TOML file, or a path to such a file.
fn load_stages(case: &Bound<'_, PyAny>) -> PyResult<Vec<Case>> {
    if case.is_instance_of::<PyDict>() {
        Case::stages_from_deserializer(&mut pythonize::Depythonizer::from_object(case)).map_err(py_err)
    } else {
        Case::load_stages(&path_of(case, "case")?).map_err(py_err)
    }
}

fn load_coupled(settlement: &Bound<'_, PyAny>, coupling: &Bound<'_, PyAny>) -> PyResult<CoupledCase> {
    let refused = |e: isotache_cli::CliError| PyValueError::new_err(format!("settlement case: {e}"));
    let case = if settlement.is_instance_of::<PyDict>() {
        isotache_cli::Case::from_deserializer(&mut pythonize::Depythonizer::from_object(settlement)).map_err(refused)?
    } else {
        isotache_cli::Case::load(&path_of(settlement, "settlement")?).map_err(refused)?
    };
    if coupling.is_instance_of::<PyDict>() {
        CoupledCase::from_case(case, &mut pythonize::Depythonizer::from_object(coupling)).map_err(py_err)
    } else {
        let path = path_of(coupling, "coupling")?;
        let text = std::fs::read_to_string(&path).map_err(|e| PyOSError::new_err(format!("{}: {e}", path.display())))?;
        let de = toml::Deserializer::parse(&text).map_err(|e| PyValueError::new_err(format!("cannot read case file: {e}")))?;
        CoupledCase::from_case(case, de).map_err(py_err)
    }
}

fn vector<'py>(py: Python<'py>, values: impl Iterator<Item = f64>) -> Bound<'py, PyArray1<f64>> {
    values.collect::<Vec<f64>>().into_pyarray(py)
}

/// An array of shape (n, width); `(0, width)` when there are no rows.
fn matrix<'py>(py: Python<'py>, rows: Vec<Vec<f64>>, width: usize) -> PyResult<Bound<'py, PyArray2<f64>>> {
    if rows.is_empty() {
        return Ok(PyArray2::zeros(py, [0, width], false));
    }
    PyArray2::from_vec2(py, &rows).map_err(|e| PyValueError::new_err(e.to_string()))
}

fn direction(d: Direction) -> &'static str {
    match d {
        Direction::Left => "left",
        Direction::Right => "right",
        Direction::Both => "both",
    }
}

fn model(m: Model) -> &'static str {
    match m {
        Model::MohrCoulomb => "mohr_coulomb",
        Model::Shansep => "shansep",
        Model::SuTable => "su_table",
        Model::Su => "su",
        Model::SuField => "su_field",
    }
}

/// One slice as the tables need it, whatever the method.
struct Row<'a> {
    slice: &'a Slice,
    strength: &'a BaseStrength,
    tau: f64,
    sigma_n_eff: f64,
}

/// A column of the slice table: its name and its value for a slice.
type Column = (&'static str, fn(&Row) -> f64);

fn rows(answer: &Answer) -> Vec<Row<'_>> {
    match answer {
        Answer::Bishop(o) => o.best.slices.iter().map(|r| Row { slice: &r.slice, strength: &r.strength, tau: r.tau, sigma_n_eff: r.sigma_n_eff }).collect(),
        Answer::UpliftVan(o) => o.best.slices.iter().map(|r| Row { slice: &r.slice, strength: &r.strength, tau: r.tau, sigma_n_eff: r.sigma_n_eff }).collect(),
        Answer::Spencer(o) => o.best.slices.iter().map(|r| Row { slice: &r.slice, strength: &r.strength, tau: r.tau, sigma_n_eff: r.sigma_n_eff }).collect(),
    }
}

fn nan_or(v: Result<f64, slipplane2d::Reject>) -> f64 {
    v.unwrap_or(f64::NAN)
}

/// Result of one stage: the slip plane with the lowest factor of safety
/// and its slices, or the reason the stage has none.
#[pyclass(frozen, module = "slipplane_stability")]
struct StageResult {
    case: Case,
    answer: Result<Answer, String>,
}

impl StageResult {
    fn answer(&self) -> PyResult<&Answer> {
        self.answer.as_ref().map_err(|why| PyRuntimeError::new_err(format!("stage '{}' has no result: {why}", self.case.name)))
    }
}

#[pymethods]
impl StageResult {
    /// name of the stage
    #[getter]
    fn name(&self) -> &str {
        &self.case.name
    }

    /// "bishop", "uplift_van" or "spencer"
    #[getter]
    fn method(&self) -> &'static str {
        match self.case.method {
            Method::Bishop => "bishop",
            Method::UpliftVan => "uplift_van",
            Method::Spencer => "spencer",
        }
    }

    /// Factor of safety; None when the stage has no slip plane.
    #[getter]
    fn fs(&self) -> Option<f64> {
        self.answer.as_ref().ok().map(Answer::fs)
    }

    /// Why the stage has no result; None when it has one.
    #[getter]
    fn reason(&self) -> Option<&str> {
        self.answer.as_ref().err().map(String::as_str)
    }

    /// "left" or "right": the way the body slides.
    #[getter]
    fn direction(&self) -> PyResult<&'static str> {
        Ok(direction(match self.answer()? {
            Answer::Bishop(o) => o.best.direction,
            Answer::UpliftVan(o) => o.best.direction,
            Answer::Spencer(o) => o.best.direction,
        }))
    }

    /// The slip plane as a dict. Bishop: `xc`, `yc`, `r`. Uplift-Van:
    /// `xl`, `yl`, `xr`, `yr`, `tangent`, `r_left`, `r_right`, and the
    /// forces on the two bars (`force_left`, `force_right`, `water_left`,
    /// `water_right`, `arm_left`, `arm_right`). Spencer: `theta_deg`, and
    /// `points` for a slip plane through points.
    #[getter]
    fn slip_plane<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let d = PyDict::new(py);
        let circle = |c: &slipplane2d::Circle| -> PyResult<()> {
            d.set_item("xc", c.xc)?;
            d.set_item("yc", c.yc)?;
            d.set_item("r", c.r)
        };
        match self.answer()? {
            Answer::Bishop(o) => circle(&o.best.circle)?,
            Answer::UpliftVan(o) => {
                let (b, p) = (&o.best, o.best.plane);
                for (key, value) in [
                    ("xl", p.xl),
                    ("yl", p.yl),
                    ("xr", p.xr),
                    ("yr", p.yr),
                    ("tangent", p.tangent),
                    ("r_left", p.left().r),
                    ("r_right", p.right().r),
                    ("force_left", b.force_left),
                    ("force_right", b.force_right),
                    ("water_left", b.water_left),
                    ("water_right", b.water_right),
                    ("arm_left", b.arm_left),
                    ("arm_right", b.arm_right),
                ] {
                    d.set_item(key, value)?;
                }
            }
            Answer::Spencer(o) => {
                d.set_item("theta_deg", o.best.theta.to_degrees())?;
                match &o.best.plane {
                    SlipPlane::Circle(c) => circle(c)?,
                    SlipPlane::Polyline(line) => {
                        d.set_item("points", matrix(py, line.points().iter().map(|p| vec![p.x, p.y]).collect(), 2)?)?
                    }
                    SlipPlane::Dual(_) => {}
                }
            }
        }
        Ok(d)
    }

    /// The slip plane as points, shape (n + 1, 2): the ends of the bases
    /// of the n slices, from left to right.
    #[getter]
    fn plane<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyArray2<f64>>> {
        let rows = rows(self.answer()?);
        let mut points: Vec<Vec<f64>> = rows.iter().map(|r| vec![r.slice.x_left, r.slice.base_left]).collect();
        points.extend(rows.last().map(|r| vec![r.slice.x_right, r.slice.base_right]));
        matrix(py, points, 2)
    }

    /// The slices from left to right as a dict of arrays, one value per
    /// slice; `soil` and `model` are lists of names. `sigma_y` is NaN
    /// where the strength model has no yield stress. Spencer adds the
    /// interslice forces `e_left` and `e_right`; Uplift-Van adds `part`
    /// ("left", "middle" or "right").
    #[getter]
    fn slices<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let answer = self.answer()?;
        let rows = rows(answer);
        let d = PyDict::new(py);
        let columns: [Column; 16] = [
            ("x_left", |r| r.slice.x_left),
            ("x_right", |r| r.slice.x_right),
            ("base_left", |r| r.slice.base_left),
            ("base_right", |r| r.slice.base_right),
            ("top_mid", |r| r.slice.top_mid),
            ("width", |r| r.slice.width),
            ("alpha_deg", |r| r.slice.alpha.to_degrees()),
            ("weight", |r| r.slice.weight),
            ("sigma_v", |r| r.slice.sigma_v),
            ("u", |r| r.slice.u),
            ("sigma_v_eff", |r| r.strength.sigma_v_eff),
            ("sigma_n_eff", |r| r.sigma_n_eff),
            ("tau", |r| r.tau),
            ("c", |r| r.strength.c),
            ("tan_phi", |r| r.strength.tan_phi),
            ("sigma_y", |r| r.strength.sigma_y.unwrap_or(f64::NAN)),
        ];
        for (name, value) in columns {
            d.set_item(name, vector(py, rows.iter().map(value)))?;
        }
        let soils = self.case.geometry.soils();
        d.set_item("soil", rows.iter().map(|r| soils[r.slice.soil].name.clone()).collect::<Vec<_>>())?;
        d.set_item("model", rows.iter().map(|r| model(r.strength.model)).collect::<Vec<_>>())?;
        match answer {
            Answer::Spencer(o) => {
                d.set_item("e_left", vector(py, o.best.slices.iter().map(|s| s.e_left)))?;
                d.set_item("e_right", vector(py, o.best.slices.iter().map(|s| s.e_right)))?;
            }
            Answer::UpliftVan(o) => {
                let (left, middle) = (o.best.n_left, o.best.n_middle);
                let part = |i: usize| if i < left { "left" } else if i < left + middle { "middle" } else { "right" };
                d.set_item("part", (0..rows.len()).map(part).collect::<Vec<_>>())?;
            }
            Answer::Bishop(_) => {}
        }
        Ok(d)
    }

    /// Spencer: the thrust line, shape (n, 2). None for the other methods.
    #[getter]
    fn thrust<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyArray2<f64>>>> {
        match self.answer()? {
            Answer::Spencer(o) => Ok(Some(matrix(py, o.best.thrust.iter().map(|p| vec![p.0, p.1]).collect(), 2)?)),
            _ => Ok(None),
        }
    }

    /// The safety overview of a search as a dict of arrays, one value
    /// per slip plane that was tried; `fs` is NaN where it has no result.
    /// Bishop: `xc`, `yc`, `r`. Uplift-Van: `xl`, `yl`, `xr`, `yr`,
    /// `tangent`. Spencer: `fs` only. None without a search.
    #[getter]
    fn overview<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyDict>>> {
        let d = PyDict::new(py);
        match self.answer()? {
            Answer::Bishop(o) => {
                let Some(search) = &o.search else { return Ok(None) };
                d.set_item("xc", vector(py, search.trials.iter().map(|t| t.circle.xc)))?;
                d.set_item("yc", vector(py, search.trials.iter().map(|t| t.circle.yc)))?;
                d.set_item("r", vector(py, search.trials.iter().map(|t| t.circle.r)))?;
                d.set_item("fs", vector(py, search.trials.iter().map(|t| nan_or(t.outcome))))?;
            }
            Answer::UpliftVan(o) => {
                let Some(search) = &o.search else { return Ok(None) };
                d.set_item("xl", vector(py, search.trials.iter().map(|t| t.plane.xl)))?;
                d.set_item("yl", vector(py, search.trials.iter().map(|t| t.plane.yl)))?;
                d.set_item("xr", vector(py, search.trials.iter().map(|t| t.plane.xr)))?;
                d.set_item("yr", vector(py, search.trials.iter().map(|t| t.plane.yr)))?;
                d.set_item("tangent", vector(py, search.trials.iter().map(|t| t.plane.tangent)))?;
                d.set_item("fs", vector(py, search.trials.iter().map(|t| nan_or(t.outcome))))?;
            }
            Answer::Spencer(o) => {
                let Some(search) = &o.search else { return Ok(None) };
                d.set_item("fs", vector(py, search.trials.iter().map(|t| nan_or(t.outcome))))?;
            }
        }
        Ok(Some(d))
    }

    /// True when the lowest factor of safety of a search lies on a bound
    /// of the search area: a lower one may exist outside it.
    #[getter]
    fn on_bound(&self) -> PyResult<bool> {
        Ok(match self.answer()? {
            Answer::Bishop(o) => o.search.as_ref().is_some_and(|s| s.on_edge()),
            Answer::UpliftVan(o) => o.search.as_ref().is_some_and(|s| s.on_edge()),
            Answer::Spencer(o) => o.search.as_ref().is_some_and(|s| s.on_edge()),
        })
    }

    /// The cross-section: a list of (soil name, points of shape (n, 2)).
    #[getter]
    fn polygons<'py>(&self, py: Python<'py>) -> PyResult<Vec<(String, Bound<'py, PyArray2<f64>>)>> {
        let g = &self.case.geometry;
        g.polygons()
            .iter()
            .map(|p| Ok((g.soils()[p.soil].name.clone(), matrix(py, p.points.iter().map(|q| vec![q.x, q.y]).collect(), 2)?)))
            .collect()
    }

    /// The surface line, shape (n, 2).
    #[getter]
    fn surface<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyArray2<f64>>> {
        matrix(py, self.case.geometry.surface().iter().map(|q| vec![q.x, q.y]).collect(), 2)
    }

    /// What `slipplane run` prints for this stage.
    fn summary(&self) -> PyResult<String> {
        Ok(slipplane_cli::output::answer_summary(&self.case, self.answer()?))
    }

    fn __repr__(&self) -> String {
        match &self.answer {
            Ok(answer) => format!("StageResult('{}', {}, fs={:.3})", self.case.name, self.method(), answer.fs()),
            Err(why) => format!("StageResult('{}', {}, no result: {why})", self.case.name, self.method()),
        }
    }
}

/// Result of `coupled`: the factor of safety at every stage of a
/// settlement run.
#[pyclass(frozen, module = "slipplane_stability")]
struct CoupledResult {
    case: CoupledCase,
    inner: CoupledRun,
}

#[pymethods]
impl CoupledResult {
    /// time of every stage in days, shape (n,)
    #[getter]
    fn times<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        vector(py, self.inner.stages.iter().map(|s| s.t))
    }

    /// Factor of safety of every stage, NaN where no circle could be
    /// computed (level ground before the first load).
    #[getter]
    fn fs<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        vector(py, self.inner.stages.iter().map(|s| s.fs().unwrap_or(f64::NAN)))
    }

    /// The same circle with the other choice of `su_stress`.
    #[getter]
    fn fs_other<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        vector(py, self.inner.stages.iter().map(|s| s.fs_other.unwrap_or(f64::NAN)))
    }

    /// What every stage is: "time" (a time that was asked for),
    /// "ramp_end" or "after_load".
    #[getter]
    fn moments(&self) -> Vec<&'static str> {
        self.inner
            .stages
            .iter()
            .map(|s| match s.moment {
                Moment::Time => "time",
                Moment::Before(_) => "ramp_end",
                Moment::After(_) => "after_load",
            })
            .collect()
    }

    /// The critical circle of every stage as (xc, yc, r), shape (n, 3);
    /// NaN where the stage has none.
    #[getter]
    fn circles<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyArray2<f64>>> {
        let rows = self
            .inner
            .stages
            .iter()
            .map(|s| s.search.as_ref().map_or(vec![f64::NAN; 3], |r| vec![r.best.circle.xc, r.best.circle.yc, r.best.circle.r]))
            .collect();
        matrix(py, rows, 3)
    }

    /// largest settlement of the surface in every stage [m]
    #[getter]
    fn max_settlement<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        vector(py, self.inner.stages.iter().map(|s| s.model.max_settlement.0))
    }

    /// x of the verticals of the settlement run
    #[getter]
    fn xs<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        vector(py, self.inner.xs.iter().copied())
    }

    /// Stage `i` as a StageResult: its settled cross-section, its
    /// critical circle and the slices.
    fn stage(&self, i: usize) -> PyResult<StageResult> {
        let st = self.inner.stages.get(i).ok_or_else(|| PyIndexError::new_err(format!("stage {i} of {}", self.inner.stages.len())))?;
        let case = Case {
            name: format!("t = {} days", st.t),
            geometry: st.model.geometry.clone(),
            water: Some(st.model.water.clone()),
            state: Some(st.model.state.clone()),
            loads: Default::default(),
            forbidden: Vec::new(),
            history: Vec::new(),
            settings: self.case.settings,
            method: Method::Bishop,
            task: Task::Search(self.case.search),
        };
        let answer = match &st.search {
            Some(search) => Ok(Answer::Bishop(Outcome { best: search.best.clone(), search: Some(search.clone()) })),
            None => Err("no slip circle of the search could be computed".to_string()),
        };
        Ok(StageResult { case, answer })
    }

    fn __len__(&self) -> usize {
        self.inner.stages.len()
    }

    fn __repr__(&self) -> String {
        let lowest = self.inner.stages.iter().filter_map(|s| s.fs().map(|f| (f, s.t))).min_by(|a, b| a.0.total_cmp(&b.0));
        match lowest {
            Some((fs, t)) => format!("CoupledResult({} stages, lowest fs={fs:.3} at t={t} days)", self.inner.stages.len()),
            None => format!("CoupledResult({} stages, no slip circle)", self.inner.stages.len()),
        }
    }
}

#[pymodule]
mod slipplane_stability {
    use super::*;

    #[pymodule_export]
    use super::{CoupledResult, StageResult};

    /// Run a case with one stage.
    ///
    /// `case` is the path of a TOML case file or a dict with the same
    /// layout. Returns a StageResult. Raises ValueError for bad input and
    /// RuntimeError when the case is valid but has no slip plane. A case
    /// with `[[stage]]` is refused: use `run_stages`.
    #[pyfunction]
    fn run(py: Python<'_>, case: &Bound<'_, PyAny>) -> PyResult<StageResult> {
        let mut stages = load_stages(case)?;
        if stages.len() != 1 {
            return Err(PyValueError::new_err(format!("the case has {} stages; use run_stages", stages.len())));
        }
        let case = stages.remove(0);
        let answer = py.detach(|| case.solve()).map_err(py_err)?;
        Ok(StageResult { case, answer: Ok(answer) })
    }

    /// Run every stage of a case. Returns a list of StageResult, one per
    /// stage. A stage without a slip plane has `fs` None and a `reason`.
    #[pyfunction]
    fn run_stages(py: Python<'_>, case: &Bound<'_, PyAny>) -> PyResult<Vec<StageResult>> {
        let stages = load_stages(case)?;
        let answers = py.detach(|| slipplane_cli::output::solve_stages(&stages)).map_err(py_err)?;
        Ok(stages.into_iter().zip(answers).map(|(case, answer)| StageResult { case, answer }).collect())
    }

    /// Read and validate a case without computing. Returns the names of
    /// its stages; raises ValueError as `run` would.
    #[pyfunction]
    fn check(case: &Bound<'_, PyAny>) -> PyResult<Vec<String>> {
        Ok(load_stages(case)?.into_iter().map(|c| c.name).collect())
    }

    /// A coupled run: the settlement case of isotache1d and the coupling,
    /// each a path or a dict with the layout of its TOML file. Returns a
    /// CoupledResult with the factor of safety at every stage.
    #[pyfunction]
    fn coupled(py: Python<'_>, settlement: &Bound<'_, PyAny>, coupling: &Bound<'_, PyAny>) -> PyResult<CoupledResult> {
        let case = load_coupled(settlement, coupling)?;
        let inner = py.detach(|| case.run()).map_err(py_err)?;
        Ok(CoupledResult { case, inner })
    }
}
