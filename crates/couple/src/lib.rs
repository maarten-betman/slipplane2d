//! Slope stability on the result of an isotache1d settlement run.
//!
//! A settlement run gives, per vertical and time, where every cell is,
//! what its pore pressure is and what its effective stress and yield
//! stress are. This crate turns that state into a stage of the stability
//! model (`build_stage`) and runs a search for the critical slip circle on
//! the state at every output time and around every load step
//! (`coupled_run`).
//!
//! What a stage is made of:
//!
//! - **Geometry.** Every layer boundary moves down with its material
//!   point; between the verticals the boundaries are straight lines. The
//!   fill is drawn on the settled surface with the height `q / gamma_unsat`
//!   (fill placed in water: with its submerged weight, see `fill_height`).
//! - **Unit weights.** The solids stay and the expelled water leaves: a
//!   piece of a layer whose area went from `A0` to `A` gets
//!   `gamma_unsat * r` and `gamma_sat * r - GAMMA_W * (r - 1)` with
//!   `r = A0 / A`.
//! - **Pore pressure.** A field on the settled verticals: the static
//!   pressure at the elevation the cell has now, plus the excess pore
//!   pressure. The fill takes its pore pressure from the water table.
//! - **Undrained shear strength.** For soils with SHANSEP a field of
//!   `su = S * s'^(1-m) * s'y^m` with the effective stress `s'` and the
//!   yield stress `s'y` of the settlement run, or as an option the yield
//!   stress only, with the effective stress from the slices.
//!
//! The geometry moves only vertically, the coupling goes one way, and the
//! verticals are independent: see `docs/theory/coupling.md`.

/// The settlement model, for the types of its case and result.
pub use isotache1d;

use isotache1d::{CellState, Section, SectionResult, SectionState, Side, StrainType, VerticalState};
use slipplane2d::{
    bishop, bishop_search, spencer, spencer_search, uplift_van, uplift_van_search, BishopGrid, Field, Geometry, LineLoad, Loads,
    Optimiser, Polygon, Polyline, SearchResult, Settings, SlipPlane, Soil, SpencerArea, SpencerSearch, Stage, State,
    Strength, UniformLoad, UpliftVanArea, UpliftVanSearch, Water, GAMMA_W, TOL_GAP,
};
use std::fmt;

/// Offset next to a vertical face of a load [m]: a vertical is placed at
/// the face and one this far outside it.
pub const FACE_OFFSET: f64 = 1e-3;

#[derive(Debug)]
pub enum Error {
    /// the settlement model refused the case or did not converge
    Settlement(isotache1d::Error),
    /// the stability model refused the stage
    Stability(slipplane2d::Error),
    /// the two cases do not fit together
    Coupling(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Settlement(e) => write!(f, "settlement: {e}"),
            Error::Stability(e) => write!(f, "stability: {e}"),
            Error::Coupling(msg) => write!(f, "coupling: {msg}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<isotache1d::Error> for Error {
    fn from(e: isotache1d::Error) -> Self {
        Error::Settlement(e)
    }
}

impl From<slipplane2d::Error> for Error {
    fn from(e: slipplane2d::Error) -> Self {
        Error::Stability(e)
    }
}

fn require(ok: bool, msg: impl FnOnce() -> String) -> Result<(), Error> {
    if ok {
        Ok(())
    } else {
        Err(Error::Coupling(msg()))
    }
}

/// Strength of a soil of the settlement case, linked by its name.
#[derive(Clone, Debug, PartialEq)]
pub struct SoilStrength {
    pub name: String,
    pub strength: Strength,
    /// strength at and above the water table, see `Soil::strength_above`
    pub strength_above: Option<Strength>,
}

/// The fill. Its unit weights must be those of the loads of the
/// settlement case that are fill; a load without `fill` is drawn as fill
/// of this weight.
#[derive(Clone, Debug, PartialEq)]
pub struct FillSoil {
    pub name: String,
    pub gamma_unsat: f64,
    pub gamma_sat: f64,
    pub strength: Strength,
    pub strength_above: Option<Strength>,
}

/// Which effective vertical stress SHANSEP uses in a coupled stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SuStress {
    /// that of the settlement run, with its yield stress: `su` is a field
    #[default]
    Settlement,
    /// that of the slices (weight above the slip plane minus the pore
    /// pressure), with the yield stress of the settlement run
    Slices,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Coupling {
    pub fill: FillSoil,
    /// one entry per soil name of the settlement case
    pub soils: Vec<SoilStrength>,
    pub su_stress: SuStress,
    /// Reference time of `S` and `m` [day]. `None`: the reference time
    /// `tau0` of the settlement case. Otherwise the yield stress is moved
    /// to the isotache of this time: times `(tau0 / tau_ref)^(c/(b-a))`.
    pub tau_ref: Option<f64>,
    /// largest distance between two verticals [m]
    pub max_spacing: f64,
    /// Ends of the stability model. `None`: the ends of the surface line
    /// of the settlement case.
    pub x_min: Option<f64>,
    pub x_max: Option<f64>,
    /// Neighbouring pieces of a layer are drawn as one polygon while
    /// their compression ratios `A0 / A` differ less than this.
    pub merge: f64,
    /// A layer is cut into bands of at most this original thickness [m],
    /// each with its own unit weight: the top of a soft layer is
    /// compressed more than its base.
    pub max_band: f64,
}

/// Default of `Coupling::merge`.
pub const DEFAULT_MERGE: f64 = 0.005;
/// Default of `Coupling::max_band` [m].
pub const DEFAULT_MAX_BAND: f64 = 1.0;

impl Coupling {
    fn strength_of(&self, name: &str) -> Option<&SoilStrength> {
        self.soils.iter().find(|s| s.name == name)
    }

    fn x_range(&self, section: &Section) -> Result<(f64, f64), Error> {
        let first = section.surface.first().map(|p| p.0);
        let last = section.surface.last().map(|p| p.0);
        let (Some(x0), Some(x1)) = (self.x_min.or(first), self.x_max.or(last)) else {
            return Err(Error::Coupling("the settlement case has no surface".into()));
        };
        require(x0.is_finite() && x1.is_finite() && x1 > x0, || {
            format!("the model must run from x_min to a larger x_max, got {x0} to {x1}")
        })?;
        Ok((x0, x1))
    }

    /// Check the coupling against the settlement case.
    pub fn validate(&self, section: &Section) -> Result<(), Error> {
        section.validate()?;
        let pos = |v: f64| v.is_finite() && v > 0.0;
        require(pos(self.max_spacing), || format!("max_spacing must be positive, got {}", self.max_spacing))?;
        require(self.merge.is_finite() && self.merge >= 0.0, || format!("merge must be zero or more, got {}", self.merge))?;
        require(pos(self.max_band), || format!("max_band must be positive, got {}", self.max_band))?;
        if let Some(t) = self.tau_ref {
            require(pos(t), || format!("tau_ref must be positive, got {t}"))?;
        }
        self.x_range(section)?;

        let f = &self.fill;
        require(!f.name.trim().is_empty(), || "the fill has no name".into())?;
        require(pos(f.gamma_unsat) && pos(f.gamma_sat), || {
            format!("fill '{}': unit weights must be positive, got {} and {}", f.name, f.gamma_unsat, f.gamma_sat)
        })?;
        f.strength.validate(&f.name)?;
        if let Some(s) = &f.strength_above {
            s.validate(&f.name)?;
        }
        for (i, s) in self.soils.iter().enumerate() {
            require(self.soils[..i].iter().all(|o| o.name != s.name), || format!("soil '{}' is given twice", s.name))?;
            require(section.layers.iter().any(|l| l.soil.name == s.name), || {
                format!("soil '{}' is not a soil of the settlement case", s.name)
            })?;
            s.strength.validate(&s.name)?;
            if let Some(above) = &s.strength_above {
                above.validate(&s.name)?;
            }
        }
        for l in &section.layers {
            require(self.strength_of(&l.soil.name).is_some(), || {
                format!("soil '{}' of the settlement case has no strength", l.soil.name)
            })?;
            require(l.soil.name != f.name, || format!("the fill has the name of the soil '{}'", f.name))?;
        }
        for (i, load) in section.loads.iter().enumerate() {
            if let Some(lf) = load.fill {
                let same = |a: f64, b: f64| (a - b).abs() <= 1e-9 * b.abs();
                require(same(lf.gamma_unsat, f.gamma_unsat) && same(lf.gamma_sat, f.gamma_sat), || {
                    format!(
                        "load {i} of the settlement case is fill of {} and {} kN/m3, the fill of the coupling has {} and {}",
                        lf.gamma_unsat, lf.gamma_sat, f.gamma_unsat, f.gamma_sat
                    )
                })?;
            }
        }
        // Loads change linearly between their start and end times, so the
        // lowest load at an x is found just after one of those times, and
        // at an x that is a point of a load.
        let times: Vec<f64> = section.loads.iter().flat_map(|l| [l.time, l.t_end.unwrap_or(l.time)]).collect();
        for &t in &times {
            for x in section.loads.iter().flat_map(|l| l.points.iter().map(|p| p.0)) {
                let after = t + 1e-9 * t.abs().max(1.0);
                for x in [x - FACE_OFFSET, x, x + FACE_OFFSET] {
                    let load = section.surface_load(x, after).0;
                    require(load >= -LOAD_TOLERANCE, || {
                        format!("the load at x = {x} is {load} kPa after t = {t}: fill that is dug away is not supported")
                    })?;
                }
            }
        }
        Ok(())
    }

    /// Where the verticals of a coupled run stand: at the ends of the
    /// model, at every kink of the surface, of the layer boundaries and of
    /// the loads, next to every vertical face of a load, and in between
    /// so that no two are further apart than `max_spacing`.
    pub fn verticals(&self, section: &Section) -> Result<Vec<f64>, Error> {
        self.validate(section)?;
        let (x0, x1) = self.x_range(section)?;
        let mut xs = vec![x0, x1];
        xs.extend(section.surface.iter().map(|p| p.0));
        xs.extend(section.layers.iter().flat_map(|l| l.base.iter().map(|p| p.0)));
        for load in &section.loads {
            let p = &load.points;
            for (i, &(x, q)) in p.iter().enumerate() {
                xs.push(x);
                // a vertical face: the load starts or ends with a value,
                // or has two points at one x
                if i == 0 && q != 0.0 {
                    xs.push(x - FACE_OFFSET);
                }
                if (i + 1 == p.len() && q != 0.0) || p.get(i + 1).is_some_and(|n| n.0 == x && n.1 != q) {
                    xs.push(x + FACE_OFFSET);
                }
            }
        }
        xs.retain(|&x| x >= x0 && x <= x1);
        xs.sort_by(f64::total_cmp);
        xs.dedup_by(|b, a| *b - *a < 1e-9);
        let mut out = Vec::with_capacity(xs.len());
        for w in xs.windows(2) {
            let n = ((w[1] - w[0]) / self.max_spacing - 1e-9).ceil().max(1.0) as usize;
            out.extend((0..n).map(|i| w[0] + (w[1] - w[0]) * i as f64 / n as f64));
        }
        out.push(x1);
        Ok(out)
    }
}

/// Largest difference in total vertical stress between the two models at
/// the cells of the settlement run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StressCheck {
    /// largest difference, stability minus settlement [kPa]
    pub max_difference: f64,
    /// where it is
    pub x: f64,
    pub y: f64,
    /// total vertical stress of the settlement run there [kPa]
    pub settlement: f64,
    /// that of the stability model: weight of the soil and water above [kPa]
    pub stability: f64,
}

/// One stage of the stability model, built from a state of the settlement run.
#[derive(Clone, Debug)]
pub struct StageModel {
    pub geometry: Geometry,
    pub water: Water,
    /// strength of the undrained soils as asked for (`Coupling::su_stress`)
    pub state: State,
    /// the same with the other choice of `SuStress`
    pub other_state: State,
    pub stress_check: StressCheck,
    /// largest settlement of the surface in this stage [m] and its x
    pub max_settlement: (f64, f64),
    /// Loads that are not in the settlement case (`Extras`), on the
    /// settled surface of this stage. Empty from `build_stage`.
    pub loads: Loads,
    /// lines no slip plane may cross (`Extras`)
    pub forbidden: Vec<Vec<slipplane2d::Point>>,
}

impl StageModel {
    pub fn stage(&self) -> Stage<'_> {
        self.with(&self.state)
    }

    /// The stage with the other choice of `SuStress`.
    pub fn other_stage(&self) -> Stage<'_> {
        self.with(&self.other_state)
    }

    fn with<'a>(&'a self, state: &'a State) -> Stage<'a> {
        let stage = Stage::new(&self.geometry).with_water(&self.water).with_state(state).with_forbidden(&self.forbidden);
        if self.loads.is_empty() {
            stage
        } else {
            stage.with_loads(&self.loads)
        }
    }

    /// Put the loads and the forbidden lines of `extras` on this stage.
    /// A line load stands on the settled surface. A degree of
    /// consolidation given for a soil of the settlement case holds for
    /// every piece of that soil.
    pub fn add_extras(&mut self, extras: &Extras) -> Result<(), Error> {
        let soils = self.geometry.soils();
        let degrees = |list: &[(String, f64)]| -> Vec<(usize, f64)> {
            let mut out = Vec::new();
            for (name, degree) in list {
                let piece = format!("{name} [");
                out.extend((0..soils.len()).filter(|&i| soils[i].name == *name || soils[i].name.starts_with(&piece)).map(|i| (i, *degree)));
            }
            out
        };
        let mut loads = Loads::default();
        for l in &extras.uniform {
            loads.uniform.push(UniformLoad { x_start: l.x_start, x_end: l.x_end, q: l.q, spread: l.spread, consolidation: degrees(&l.consolidation) });
        }
        for l in &extras.line {
            let y = self.geometry.surface_y(l.x).ok_or_else(|| Error::Coupling(format!("line load: x = {} is outside the stability model", l.x)))?;
            loads.line.push(LineLoad { x: l.x, y, force: l.force, angle: l.angle, spread: l.spread, consolidation: degrees(&l.consolidation) });
        }
        loads.validate(&self.geometry)?;
        self.loads = loads;
        self.forbidden = extras.forbidden.clone();
        Ok(())
    }
}

/// A uniform load of a coupled run that is not in the settlement case:
/// traffic, a crane. It does not settle the soil; it acts on every stage.
#[derive(Clone, Debug, PartialEq)]
pub struct ExtraUniform {
    pub x_start: f64,
    pub x_end: f64,
    /// [kPa]
    pub q: f64,
    /// spread angle with the vertical [degrees]
    pub spread: f64,
    /// Degree of consolidation under this load per soil of the settlement
    /// case (or the fill), by name, in per cent. Not named: 100.
    pub consolidation: Vec<(String, f64)>,
}

/// A line load of a coupled run, on the settled surface at `x`.
#[derive(Clone, Debug, PartialEq)]
pub struct ExtraLine {
    pub x: f64,
    /// [kN/m]
    pub force: f64,
    /// angle with the vertical [degrees], positive leans towards +x
    pub angle: f64,
    pub spread: f64,
    pub consolidation: Vec<(String, f64)>,
}

/// What a coupled run has on top of the settlement case.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extras {
    pub uniform: Vec<ExtraUniform>,
    pub line: Vec<ExtraLine>,
    /// Lines no slip plane may cross, in coordinates that do not settle.
    pub forbidden: Vec<Vec<slipplane2d::Point>>,
}

impl Extras {
    pub fn is_empty(&self) -> bool {
        self.uniform.is_empty() && self.line.is_empty() && self.forbidden.is_empty()
    }

    /// The soil names of the degrees of consolidation must be soils of
    /// the settlement case or the fill. The numbers are checked on the
    /// first stage, as in a plain case.
    pub fn validate(&self, section: &Section, coupling: &Coupling) -> Result<(), Error> {
        let lists = self.uniform.iter().map(|l| &l.consolidation).chain(self.line.iter().map(|l| &l.consolidation));
        for list in lists {
            for (name, _) in list {
                require(*name == coupling.fill.name || section.layers.iter().any(|l| l.soil.name == *name), || {
                    format!("a load names soil '{name}' for its consolidation, which is not a soil of the settlement case or the fill")
                })?;
            }
        }
        Ok(())
    }
}

/// The search of a coupled run, by method.
#[derive(Clone, Debug, PartialEq)]
pub enum Search {
    Bishop(BishopGrid),
    UpliftVan(UpliftVanArea, Optimiser),
    Spencer(SpencerArea, Optimiser),
}

impl Search {
    pub fn validate(&self) -> Result<(), Error> {
        match self {
            Search::Bishop(grid) => grid.validate()?,
            Search::UpliftVan(area, optimiser) => {
                area.validate()?;
                optimiser.validate()?;
            }
            Search::Spencer(area, optimiser) => {
                area.validate()?;
                optimiser.validate()?;
            }
        }
        Ok(())
    }
}

/// What the search of a stage found, by method.
#[derive(Clone, Debug)]
pub enum Found {
    Bishop(SearchResult),
    UpliftVan(UpliftVanSearch),
    Spencer(SpencerSearch),
}

impl Found {
    /// the lowest factor of safety
    pub fn fs(&self) -> f64 {
        match self {
            Found::Bishop(s) => s.best.fs,
            Found::UpliftVan(s) => s.best.fs,
            Found::Spencer(s) => s.best.fs,
        }
    }

    /// The critical slip plane lies on a bound of the search area.
    pub fn on_edge(&self) -> bool {
        match self {
            Found::Bishop(s) => s.on_edge(),
            Found::UpliftVan(s) => s.on_edge(),
            Found::Spencer(s) => s.on_edge(),
        }
    }

    /// The critical slip plane.
    pub fn plane(&self) -> SlipPlane {
        match self {
            Found::Bishop(s) => SlipPlane::Circle(s.best.circle),
            Found::UpliftVan(s) => SlipPlane::Dual(s.best.plane),
            Found::Spencer(s) => s.best.plane.clone(),
        }
    }
}

/// One vertical in settled coordinates.
struct Column {
    x: f64,
    /// settled original surface
    top: f64,
    /// height of the fill on it
    fill: f64,
    /// per band (the layers of the section, each cut into its bands):
    /// elevation of its base, original and settled thickness (zero where
    /// the layer is not there)
    base: Vec<f64>,
    h0: Vec<f64>,
    h: Vec<f64>,
    /// per layer of the section: elevation of its base
    layer_base: Vec<f64>,
    /// per cell: elevation, pore pressure, total stress, yield stress, su
    cells: Vec<Point>,
    /// pore pressure at the top and at the base of the column
    u_top: f64,
    u_base: f64,
}

struct Point {
    y: f64,
    layer: usize,
    u: f64,
    sig_tot: f64,
    sig_yield: f64,
    su: f64,
}

/// Size and number of the cells of every layer of the section in a
/// vertical (0 cells where the layer is not there).
fn layer_cells(n_layers: usize, v: &VerticalState) -> Result<Vec<(f64, usize)>, Error> {
    let bad = |what: &str| Error::Coupling(format!("the state of the vertical at x = {}: {what}", v.x));
    let mut out = vec![(0.0, 0); n_layers];
    let mut z_top = 0.0;
    let mut i = 0;
    while i < v.cells.len() {
        let k = v.cells[i].layer;
        if k >= n_layers || out[k].1 != 0 {
            return Err(bad("the cells do not fit the layers of the section"));
        }
        let n = v.cells[i..].iter().take_while(|c| c.layer == k).count();
        let cell0 = 2.0 * (v.cells[i].z0 - z_top);
        if cell0.is_nan() || cell0 <= 0.0 {
            return Err(bad("the cells are not in order of depth"));
        }
        out[k] = (cell0, n);
        z_top += cell0 * n as f64;
        i += n;
    }
    if v.cells.is_empty() {
        return Err(bad("no cells"));
    }
    Ok(out)
}

/// A total load this far below zero [kPa] is rounding: fill that was
/// placed in several loads and taken away again, as a load fitted to a
/// level is (`level` in the settlement case), does not add up to zero
/// exactly. It is the weight of less than a micrometre of fill.
const LOAD_TOLERANCE: f64 = 1e-6;

/// Height of the fill that a load stands for [m], on a surface that lay
/// `water` below the water table before it settled (negative or zero: at
/// or above it). Fill placed in water is in the settlement case as a load
/// of its submerged weight, so up to the original water depth a metre of
/// fill is `gamma_sat - GAMMA_W` of load, and above it `gamma_unsat`.
/// The original depth, not the settled one: fill placed above water that
/// settles below it keeps its `gamma_unsat` in the load (the settlement
/// run takes the relief off separately). Below `TOL_GAP` there is no fill.
pub fn fill_height(load: f64, water: f64, fill: &FillSoil) -> f64 {
    let submerged = fill.gamma_sat - GAMMA_W;
    let height = if water > 0.0 && submerged > 0.0 {
        let wet = (load / submerged).min(water);
        wet + (load - wet * submerged) / fill.gamma_unsat
    } else {
        load / fill.gamma_unsat
    };
    if height < TOL_GAP { 0.0 } else { height }
}

/// `bands[k]` is the number of bands of layer `k`.
fn column(section: &Section, coupling: &Coupling, shift: &[f64], bands: &[usize], v: &VerticalState) -> Result<Column, Error> {
    let n_layers = section.layers.len();
    let level = section.phreatic_level;
    let phreatic = (v.surface - level).max(0.0);
    let thickness = |h0: f64, eps: f64| match section.strain {
        StrainType::Natural => h0 * (-eps).exp(),
        StrainType::Linear => h0 * (1.0 - eps),
    };
    require(v.load >= -LOAD_TOLERANCE, || format!("the load at x = {} is {} kPa: fill that is dug away is not supported", v.x, v.load))?;
    let layers = layer_cells(n_layers, v)?;
    let first = &v.cells[0];

    // original and settled thickness per band: a band is a fixed part of
    // the original thickness of its layer, so it holds the same soil at
    // every vertical
    let (mut h0, mut h) = (Vec::new(), Vec::new());
    let mut i = 0;
    for (&(cell0, n), &n_bands) in layers.iter().zip(bands) {
        let start = h.len();
        h0.extend(std::iter::repeat_n(cell0 * n as f64 / n_bands as f64, n_bands));
        h.extend(std::iter::repeat_n(0.0, n_bands));
        for (ic, c) in v.cells[i..i + n].iter().enumerate() {
            let hc = thickness(cell0, c.eps);
            if !hc.is_finite() || hc <= 0.0 {
                return Err(Error::Coupling(format!("the state of the vertical at x = {}: a cell has no thickness left", v.x)));
            }
            // the part of the cell in each band, in cells
            let (a, b) = (ic as f64, ic as f64 + 1.0);
            let per_band = n as f64 / n_bands as f64;
            for ib in 0..n_bands {
                let overlap = (b.min((ib as f64 + 1.0) * per_band) - a.max(ib as f64 * per_band)).max(0.0);
                h[start + ib] += overlap * hc;
            }
        }
        i += n;
    }
    // The base of the column does not move. (At an output time the
    // depths and strains of a state are interpolated between two time
    // steps and do not fit each other exactly; the strains are used.)
    let top = v.surface - (h0.iter().sum::<f64>() - h.iter().sum::<f64>());
    let mut base = Vec::with_capacity(h.len());
    let mut y = top;
    for hk in &h {
        y -= hk;
        base.push(y);
    }
    let mut layer_base = Vec::with_capacity(n_layers);
    let mut ib = 0;
    for &n_bands in bands {
        ib += n_bands;
        layer_base.push(base[ib - 1]);
    }

    // static pressure at an elevation, for a material point that had the
    // initial pore pressure `u_hydro` at depth `z0`
    let pressure = |y: f64, c: &CellState| GAMMA_W * (level - y).max(0.0) + c.u_hydro - GAMMA_W * (c.z0 - phreatic).max(0.0);
    let cells = v
        .cells
        .iter()
        .map(|c| {
            let y = v.surface - c.depth;
            let u = pressure(y, c) + c.u;
            let soil = &section.layers[c.layer].soil;
            let sig_yield = (c.sig_yield * shift[c.layer]).max(c.sig_eff);
            let su = match coupling.strength_of(&soil.name).map(|s| &s.strength) {
                Some(Strength::Shansep { s, m }) => s * c.sig_eff.powf(1.0 - m) * sig_yield.powf(*m),
                _ => 0.0,
            };
            Point { y, layer: c.layer, u, sig_tot: c.sig_eff + u, sig_yield, su }
        })
        .collect();
    let last = &v.cells[v.cells.len() - 1];
    let y_base = layer_base[n_layers - 1];
    let excess_base = if section.bottom == isotache1d::Bottom::Drained { 0.0 } else { last.u };
    Ok(Column {
        x: v.x,
        top,
        fill: fill_height(v.load, level - v.surface, &coupling.fill),
        base,
        h0,
        h,
        layer_base,
        cells,
        u_top: pressure(top, first),
        u_base: pressure(y_base, last) + excess_base,
    })
}

/// Polygon between a top and a base line given at the same x, without
/// the points that fall together where the two lines meet.
fn band(soil: usize, top: &[(f64, f64)], base: &[(f64, f64)]) -> Polygon {
    let mut points: Vec<(f64, f64)> = top.to_vec();
    points.extend(base.iter().rev());
    let same = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9;
    points.dedup_by(|b, a| same(*a, *b));
    while points.len() > 1 && same(points[0], points[points.len() - 1]) {
        points.pop();
    }
    Polygon::new(soil, &points)
}

/// Field of one value per cell, constant up to the layer boundaries so
/// that the values of two soils are not mixed, and beyond the ends of a
/// vertical.
fn cell_field(name: &str, columns: &[Column], value: impl Fn(&Point) -> f64) -> Result<Field, Error> {
    let mut verticals = Vec::with_capacity(columns.len());
    for col in columns {
        let mut points: Vec<(f64, f64)> = Vec::with_capacity(col.cells.len() + 8);
        for (i, c) in col.cells.iter().enumerate() {
            if let Some(prev) = i.checked_sub(1).map(|j| &col.cells[j]) {
                if prev.layer != c.layer {
                    let yb = col.layer_base[prev.layer];
                    let e = 1e-7_f64.min(0.25 * (prev.y - yb)).min(0.25 * (yb - c.y));
                    points.push((yb + e, value(prev)));
                    points.push((yb - e, value(c)));
                }
            }
            points.push((c.y, value(c)));
        }
        verticals.push(points);
    }
    Ok(Field::new(name, columns.iter().map(|c| c.x).collect(), verticals)?.clamped())
}

/// Build the stage that belongs to a state of the settlement run. The
/// verticals of the state are the verticals of `Coupling::verticals`, or
/// any other set that has the kinks of the section.
pub fn build_stage(section: &Section, state: &SectionState, coupling: &Coupling) -> Result<StageModel, Error> {
    coupling.validate(section)?;
    require(state.verticals.len() >= 2, || "a coupled stage needs at least two verticals".into())?;
    require(state.verticals.windows(2).all(|w| w[1].x > w[0].x), || "the verticals must be in order of x".into())?;
    let tau_ref = coupling.tau_ref.unwrap_or(section.tau0);
    let shift: Vec<f64> =
        section.layers.iter().map(|l| (section.tau0 / tau_ref).powf(l.soil.model.creep_ratio())).collect();
    // bands per layer: enough for the thickest place of the layer
    let n_layers = section.layers.len();
    let mut bands = vec![1_usize; n_layers];
    for v in &state.verticals {
        for (b, (cell0, cells)) in bands.iter_mut().zip(layer_cells(n_layers, v)?) {
            let wanted = (cell0 * cells as f64 / coupling.max_band - 1e-9).ceil().max(1.0) as usize;
            *b = (*b).max(wanted);
        }
    }
    let columns: Vec<Column> =
        state.verticals.iter().map(|v| column(section, coupling, &shift, &bands, v)).collect::<Result<_, _>>()?;
    let n = columns.len();

    // soils and polygons; soil 0 is the fill
    let f = &coupling.fill;
    let mut soils = vec![Soil {
        name: f.name.clone(),
        gamma_unsat: f.gamma_unsat,
        gamma_sat: f.gamma_sat,
        strength: f.strength.clone(),
        strength_above: f.strength_above.clone(),
    }];
    let mut polygons = Vec::new();
    let mut su_soils = Vec::new();

    // fill: runs of panels with fill, split where the fill ends
    let mut j = 0;
    while j + 1 < n {
        if columns[j].fill.max(columns[j + 1].fill) <= 0.0 {
            j += 1;
            continue;
        }
        let mut end = j + 1;
        while end + 1 < n && columns[end].fill > 0.0 && columns[end + 1].fill.max(columns[end].fill) > 0.0 {
            end += 1;
        }
        let top: Vec<_> = columns[j..=end].iter().map(|c| (c.x, c.top + c.fill)).collect();
        let base: Vec<_> = columns[j..=end].iter().map(|c| (c.x, c.top)).collect();
        polygons.push(band(0, &top, &base));
        j = end;
    }

    let band_layers = bands.iter().enumerate().flat_map(|(layer, &n)| (0..n).map(move |band| (layer, band)));
    for (k, (i_layer, i_band)) in band_layers.enumerate() {
        let layer = &section.layers[i_layer];
        let given = coupling.strength_of(&layer.soil.name).ok_or_else(|| {
            Error::Coupling(format!("soil '{}' of the settlement case has no strength", layer.soil.name))
        })?;
        let ratio = |a: usize| (columns[a].h0[k] + columns[a + 1].h0[k]) / (columns[a].h[k] + columns[a + 1].h[k]);
        let present = |a: usize| columns[a].h[k].max(columns[a + 1].h[k]) > TOL_GAP;
        let mut group = 0;
        let mut j = 0;
        while j + 1 < n {
            if !present(j) {
                j += 1;
                continue;
            }
            let r0 = ratio(j);
            let mut end = j + 1;
            while end + 1 < n && columns[end].h[k] > TOL_GAP && present(end) && (ratio(end) - r0).abs() <= coupling.merge {
                end += 1;
            }
            // compression of the whole piece: area before over area now
            let (mut a0, mut a) = (0.0, 0.0);
            for p in j..end {
                let w = columns[p + 1].x - columns[p].x;
                a0 += w * (columns[p].h0[k] + columns[p + 1].h0[k]);
                a += w * (columns[p].h[k] + columns[p + 1].h[k]);
            }
            let r = a0 / a;
            let soil = soils.len();
            soils.push(Soil {
                name: format!("{} [{i_layer}.{i_band}.{group}]", layer.soil.name),
                gamma_unsat: layer.soil.gamma_unsat * r,
                gamma_sat: layer.soil.gamma_sat * r - GAMMA_W * (r - 1.0),
                strength: given.strength.clone(),
                strength_above: given.strength_above.clone(),
            });
            if matches!(given.strength, Strength::Shansep { .. }) {
                su_soils.push(soil);
            }
            let top: Vec<_> = columns[j..=end].iter().map(|c| (c.x, c.base[k] + c.h[k])).collect();
            let base: Vec<_> = columns[j..=end].iter().map(|c| (c.x, c.base[k])).collect();
            polygons.push(band(soil, &top, &base));
            group += 1;
            j = end;
        }
    }
    let n_soils = soils.len();
    let geometry = Geometry::new(soils, polygons)?;

    // water: the water table of the settlement case, and the pore
    // pressure of the cells inside the soils of the settlement case
    let (x0, x1) = (columns[0].x, columns[n - 1].x);
    let level = section.phreatic_level;
    let phreatic = Polyline::new("water table", &[(x0, level), (x1, level)])?;
    let xs: Vec<f64> = columns.iter().map(|c| c.x).collect();
    let pore = columns
        .iter()
        .map(|c| {
            let mut points = vec![(c.top, c.u_top)];
            points.extend(c.cells.iter().map(|p| (p.y, p.u)));
            points.push((c.layer_base[c.layer_base.len() - 1], c.u_base));
            points
        })
        .collect();
    let pore = Field::new("pore pressure of the settlement run", xs, pore)?.clamped();
    let water = Water::new(phreatic.clone()).with_field(pore, (1..n_soils).collect());

    let su = cell_field("su of the settlement run", &columns, |p| p.su)?;
    let sig_yield = cell_field("yield stress of the settlement run", &columns, |p| p.sig_yield)?;
    let with_su = State::none(&geometry).with_su_field(su, su_soils.clone());
    let with_yield = State::none(&geometry).with_yield_field(sig_yield, su_soils);
    let (strength_state, other_state) = match coupling.su_stress {
        SuStress::Settlement => (with_su, with_yield),
        SuStress::Slices => (with_yield, with_su),
    };

    // total vertical stress of the two models at the cells
    let mut check = StressCheck { max_difference: 0.0, x: x0, y: columns[0].top, settlement: 0.0, stability: 0.0 };
    let mut max_settlement = (f64::NEG_INFINITY, x0);
    for c in &columns {
        let free_water = GAMMA_W * (level - (c.top + c.fill)).max(0.0);
        for p in &c.cells {
            let stability = geometry.total_vertical_stress(c.x, p.y, Some(&phreatic))? + free_water;
            if (stability - p.sig_tot).abs() > check.max_difference.abs() {
                check = StressCheck { max_difference: stability - p.sig_tot, x: c.x, y: p.y, settlement: p.sig_tot, stability };
            }
        }
    }
    for (c, v) in columns.iter().zip(&state.verticals) {
        if v.surface - c.top > max_settlement.0 {
            max_settlement = (v.surface - c.top, c.x);
        }
    }
    Ok(StageModel {
        geometry,
        water,
        state: strength_state,
        other_state,
        stress_check: check,
        max_settlement,
        loads: Loads::default(),
        forbidden: Vec::new(),
    })
}

/// The time grid of the settlement run, as in `isotache1d::Section::run_until`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeGrid {
    pub dt0: f64,
    pub growth: f64,
    pub dt_max: f64,
    /// end of the run [day]; `None`: the last of the times asked for
    pub t_end: Option<f64>,
}

/// Which state of the settlement run a stage was built from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Moment {
    /// a time that was asked for; the state is interpolated between two
    /// time steps
    Time,
    /// the state at the load step of this time, where a ramp ends: the
    /// whole load is in place and nothing has drained since
    Before(f64),
    /// the state one time step after this time, at which a load was
    /// placed at once
    After(f64),
}

#[derive(Clone, Debug)]
pub struct StageResult {
    /// time of the state [day]
    pub t: f64,
    pub moment: Moment,
    pub model: StageModel,
    /// The search; `None` when no slip plane of the search could be
    /// computed on this stage (flat ground before the first load).
    pub found: Option<Found>,
    /// factor of safety of the critical slip plane with the other choice
    /// of `SuStress`; `None` without a search result or when the slip
    /// plane is rejected there
    pub fs_other: Option<f64>,
}

impl StageResult {
    /// The lowest factor of safety of the stage.
    pub fn fs(&self) -> Option<f64> {
        self.found.as_ref().map(Found::fs)
    }

    /// The grid search of a Bishop run; `None` for the other methods and
    /// for a stage without a result.
    pub fn search(&self) -> Option<&SearchResult> {
        match &self.found {
            Some(Found::Bishop(search)) => Some(search),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CoupledResult {
    /// the verticals of the run
    pub xs: Vec<f64>,
    pub settlement: SectionResult,
    /// One stage per time asked for, one just after every load that is
    /// placed at once, and one at the end of every ramp, in order of time.
    pub stages: Vec<StageResult>,
}

/// Run the settlement case on the verticals of `Coupling::verticals` and
/// search the critical slip circle on the state at each of `times`, one
/// time step after every load that is placed at once, and at the end of
/// every ramp.
pub fn coupled_run(
    section: &Section,
    times: &[f64],
    grid: &TimeGrid,
    coupling: &Coupling,
    search: &BishopGrid,
    settings: &Settings,
) -> Result<CoupledResult, Error> {
    coupled_run_with(section, times, grid, coupling, &Search::Bishop(*search), settings, &Extras::default())
}

/// `coupled_run` with any of the three methods, and with loads and
/// forbidden lines that are not in the settlement case.
pub fn coupled_run_with(
    section: &Section,
    times: &[f64],
    grid: &TimeGrid,
    coupling: &Coupling,
    search: &Search,
    settings: &Settings,
    extras: &Extras,
) -> Result<CoupledResult, Error> {
    search.validate()?;
    settings.validate()?;
    let (xs, settlement, models) = stage_models(section, times, grid, coupling, extras)?;
    let mut stages = Vec::with_capacity(models.len());
    for (moment, t, model) in models {
        let stage = model.stage();
        let result = match search {
            Search::Bishop(grid) => bishop_search(&stage, grid, settings).map(Found::Bishop),
            Search::UpliftVan(area, optimiser) => uplift_van_search(&stage, area, optimiser, settings).map(Found::UpliftVan),
            Search::Spencer(area, optimiser) => spencer_search(&stage, area, optimiser, settings).map(Found::Spencer),
        };
        let found = match result {
            Ok(found) => Some(found),
            Err(slipplane2d::Error::NoSlipPlane(_)) => None,
            Err(e) => return Err(e.into()),
        };
        // the same slip plane with the other choice of `SuStress`
        let fs_other = match &found {
            None => None,
            Some(found) => on_plane(&model.other_stage(), &found.plane(), settings)?,
        };
        stages.push(StageResult { t, moment, model, found, fs_other });
    }
    Ok(CoupledResult { xs, settlement, stages })
}

/// Factor of safety of one slip plane on a stage, by the method of its
/// shape; `None` when it is rejected there.
fn on_plane(stage: &Stage, plane: &SlipPlane, settings: &Settings) -> Result<Option<f64>, Error> {
    let fs = match plane {
        SlipPlane::Circle(circle) => bishop(stage, *circle, settings).map(|r| r.fs),
        SlipPlane::Dual(dual) => uplift_van(stage, *dual, settings).map(|r| r.fs),
        SlipPlane::Polyline(_) => spencer(stage, plane, settings).map(|r| r.fs),
    };
    match fs {
        Ok(fs) => Ok(Some(fs)),
        Err(slipplane2d::Error::Rejected(_)) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// The settlement run and the stage of every state of it, in order of
/// time, with the loads and forbidden lines of `extras` on them.
#[allow(clippy::type_complexity)]
fn stage_models(
    section: &Section,
    times: &[f64],
    grid: &TimeGrid,
    coupling: &Coupling,
    extras: &Extras,
) -> Result<(Vec<f64>, SectionResult, Vec<(Moment, f64, StageModel)>), Error> {
    let xs = coupling.verticals(section)?;
    extras.validate(section, coupling)?;
    require(!times.is_empty(), || "no times given".into())?;
    let t_end = grid.t_end.unwrap_or_else(|| times.iter().cloned().fold(0.0, f64::max));
    let settlement = section.run_until(&xs, times, t_end, grid.dt0, grid.growth, grid.dt_max)?;

    let mut states: Vec<(Moment, SectionState)> = Vec::new();
    for it in 0..times.len() {
        states.extend(settlement.state(section, it).map(|s| (Moment::Time, s)));
    }
    for (i, t) in settlement.load_step_times().into_iter().enumerate() {
        // The end of a ramp: all of the load is there at the load step
        // itself. A load placed at once: it is there one time step later.
        // (One time step into a ramp there is hardly any load yet.)
        let ramp_ends = section.loads.iter().any(|l| l.t_end.is_some_and(|end| end == t && end > l.time));
        let placed_at_once = section.loads.iter().any(|l| l.time == t && l.t_end.is_none_or(|end| end == t));
        if ramp_ends {
            states.extend(settlement.load_step_state(section, i, Side::Before).map(|s| (Moment::Before(t), s)));
        }
        if placed_at_once {
            states.extend(settlement.load_step_state(section, i, Side::After).map(|s| (Moment::After(t), s)));
        }
    }
    let time_of = |s: &SectionState| s.verticals.first().map_or(0.0, |v| v.t);
    states.sort_by(|a, b| time_of(&a.1).total_cmp(&time_of(&b.1)));

    let mut models = Vec::with_capacity(states.len());
    for (moment, state) in &states {
        let mut model = build_stage(section, state, coupling)?;
        if !extras.is_empty() {
            model.add_extras(extras)?;
        }
        models.push((*moment, time_of(state), model));
    }
    Ok((xs, settlement, models))
}

/// Monte Carlo on a coupled run. One realisation drives both models: its
/// settlement parameters (those of `isotache1d::MonteCarlo`) give the
/// geometry, the pore pressure and the yield stress, and its strength
/// parameters the strength on them.
#[derive(Clone, Debug, PartialEq)]
pub struct CoupledMonteCarlo {
    pub realisations: usize,
    pub seed: u64,
    /// Coefficients of variation of the settlement parameters, per soil
    /// of the settlement case. Its `realisations` and `seed` are not
    /// used: those above hold for both models.
    pub settlement: isotache1d::MonteCarlo,
    /// Coefficients of variation of the strength, per soil name of the
    /// coupling (the fill included). POP varies in the settlement case.
    pub strength: Vec<(String, slipplane2d::Variation)>,
    /// Search the slip plane in every realisation, instead of taking the
    /// critical one of the run with the mean values.
    pub search: bool,
}

#[derive(Clone, Debug)]
pub struct CoupledMc {
    /// the run with the mean values
    pub deterministic: CoupledResult,
    /// factor of safety per stage and per realisation
    pub values: Vec<Vec<Option<f64>>>,
    /// per stage
    pub statistics: Vec<slipplane2d::Statistics>,
    /// realisations in which a parameter was held at its limit
    pub clamped: usize,
}

/// The strength draws use another stream than the settlement draws of the
/// same seed: the two generators are the same, and the same numbers would
/// tie the permeability to the cohesion.
const STRENGTH_STREAM: u64 = 0x5EED_0F57_4E46_7481_u64;

impl CoupledMonteCarlo {
    fn strength_mc(&self, coupling: &Coupling) -> Result<slipplane2d::MonteCarlo, Error> {
        let mut variations = Vec::new();
        for (i, (name, v)) in self.strength.iter().enumerate() {
            let index = if *name == coupling.fill.name { Some(0) } else { coupling.soils.iter().position(|s| s.name == *name).map(|p| p + 1) };
            let index = index.ok_or_else(|| Error::Coupling(format!("monte carlo: '{name}' is not the fill or a soil of the coupling")))?;
            require(self.strength[..i].iter().all(|(other, _)| other != name), || format!("monte carlo: soil '{name}' is listed twice"))?;
            require(v.pop == 0.0, || format!("monte carlo: the POP of soil '{name}' varies in the settlement case, not in the coupling"))?;
            variations.push((index, *v));
        }
        Ok(slipplane2d::MonteCarlo { realisations: self.realisations, seed: self.seed ^ STRENGTH_STREAM, variations })
    }

    /// The fill and the soils of the coupling as soils of the core, the
    /// fill first.
    fn soils(coupling: &Coupling) -> Vec<Soil> {
        let soil = |name: &str, strength: &Strength, above: &Option<Strength>| Soil {
            strength_above: above.clone(),
            ..Soil::new(name, 1.0, 1.0, strength.clone())
        };
        let mut out = vec![soil(&coupling.fill.name, &coupling.fill.strength, &coupling.fill.strength_above)];
        out.extend(coupling.soils.iter().map(|s| soil(&s.name, &s.strength, &s.strength_above)));
        out
    }

    pub fn validate(&self, section: &Section, coupling: &Coupling) -> Result<(), Error> {
        require(self.realisations >= 1, || "monte carlo: needs at least one realisation".into())?;
        self.settlement_mc().validate(section)?;
        self.strength_mc(coupling)?.validate(&Self::soils(coupling))?;
        let varies = self.strength.iter().any(|(_, v)| !v.is_zero())
            || self.settlement.variations.iter().any(|(_, v)| [v.kv, v.kh, v.b, v.c, v.pop].iter().any(|c| *c != 0.0));
        require(varies, || "monte carlo: no soil has a variation, in the settlement case or in the coupling".into())
    }

    fn settlement_mc(&self) -> isotache1d::MonteCarlo {
        isotache1d::MonteCarlo { realisations: self.realisations, seed: self.seed, residual: None, variations: self.settlement.variations.clone() }
    }

    /// The settlement case of every realisation, and whether b or POP was
    /// held at its limit. The draws and the rules are those of
    /// `isotache1d::monte_carlo` (its convention 10): four numbers per
    /// soil and realisation, in the order permeability, b, c, POP. A test
    /// holds the two together.
    pub fn sections(&self, section: &Section) -> Vec<(Section, bool)> {
        use isotache1d::montecarlo::{lognormal_factor, Rng};
        use isotache1d::{Material, Precon};
        let mut rng = Rng::new(self.seed);
        (0..self.realisations)
            .map(|_| {
                let mut out = section.clone();
                let mut clamped = false;
                for (name, v) in &self.settlement.variations {
                    let (zk, zb, zc, zpop) = (rng.normal(), rng.normal(), rng.normal(), rng.normal());
                    for soil in out.layers.iter_mut().map(|l| &mut l.soil).filter(|s| &s.name == name) {
                        let (fv, fh) = (lognormal_factor(v.kv, zk), lognormal_factor(v.kh, zk));
                        if soil.ch.is_none() {
                            soil.ch = soil.cv;
                        }
                        for k in soil.kv.iter_mut().chain(&mut soil.cv) {
                            *k *= fv;
                        }
                        for k in soil.kh.iter_mut().chain(&mut soil.ch) {
                            *k *= fh;
                        }
                        let (a, b, c) = match &mut soil.model {
                            Material::Abc(m) => (m.a, &mut m.b, &mut m.c),
                            Material::NenBjerrum(m) => (m.rr, &mut m.cr, &mut m.c_alpha),
                        };
                        *b *= lognormal_factor(v.b, zb);
                        if *b < 1.001 * a {
                            *b = 1.001 * a;
                            clamped = true;
                        }
                        *c *= lognormal_factor(v.c, zc);
                        if let Precon::Pop(pop) = &mut soil.precon {
                            *pop += v.pop * *pop * zpop;
                            if *pop < 0.0 {
                                *pop = 0.0;
                                clamped = true;
                            }
                        }
                    }
                }
                (out, clamped)
            })
            .collect()
    }

    /// The coupling of every realisation, and whether a strength
    /// parameter was held at its limit.
    pub fn couplings(&self, coupling: &Coupling) -> Result<Vec<(Coupling, bool)>, Error> {
        let mc = self.strength_mc(coupling)?;
        let soils = Self::soils(coupling);
        Ok(mc
            .draws()
            .iter()
            .map(|draws| {
                let realised = mc.realise(&soils, draws);
                let mut out = coupling.clone();
                out.fill.strength = realised.soils[0].strength.clone();
                out.fill.strength_above = realised.soils[0].strength_above.clone();
                for (soil, r) in out.soils.iter_mut().zip(&realised.soils[1..]) {
                    soil.strength = r.strength.clone();
                    soil.strength_above = r.strength_above.clone();
                }
                (out, realised.clamped)
            })
            .collect())
    }
}

/// Run a coupled case with its mean values, and then once per
/// realisation of `mc`. The stages are those of `coupled_run_with`.
#[allow(clippy::too_many_arguments)]
pub fn coupled_monte_carlo(
    section: &Section,
    times: &[f64],
    grid: &TimeGrid,
    coupling: &Coupling,
    search: &Search,
    settings: &Settings,
    extras: &Extras,
    mc: &CoupledMonteCarlo,
) -> Result<CoupledMc, Error> {
    mc.validate(section, coupling)?;
    let deterministic = coupled_run_with(section, times, grid, coupling, search, settings, extras)?;
    let planes: Vec<Option<SlipPlane>> = deterministic.stages.iter().map(|s| s.found.as_ref().map(Found::plane)).collect();
    let sections = mc.sections(section);
    let couplings = mc.couplings(coupling)?;
    // the time grid of the mean run, so that every realisation has the same stages
    let grid = TimeGrid { t_end: Some(grid.t_end.unwrap_or_else(|| times.iter().cloned().fold(0.0, f64::max))), ..*grid };
    let rows = slipplane2d::in_parallel(mc.realisations, |r| -> Result<(Vec<Option<f64>>, bool), Error> {
        let ((section, a), (coupling, b)) = (&sections[r], &couplings[r]);
        let row: Vec<Option<f64>> = if mc.search {
            coupled_run_with(section, times, &grid, coupling, search, settings, extras)?.stages.iter().map(StageResult::fs).collect()
        } else {
            let (_, _, models) = stage_models(section, times, &grid, coupling, extras)?;
            let mut row = Vec::with_capacity(models.len());
            for ((_, _, model), plane) in models.iter().zip(&planes) {
                row.push(match plane {
                    Some(plane) => on_plane(&model.stage(), plane, settings)?,
                    None => None,
                });
            }
            row
        };
        require(row.len() == planes.len(), || format!("monte carlo: realisation {r} has {} stages, the mean run {}", row.len(), planes.len()))?;
        Ok((row, *a || *b))
    })?;
    let values: Vec<Vec<Option<f64>>> = (0..planes.len()).map(|i| rows.iter().map(|(row, _)| row[i]).collect()).collect();
    let statistics = values.iter().map(|v| slipplane2d::statistics(v)).collect();
    Ok(CoupledMc { deterministic, values, statistics, clamped: rows.iter().filter(|r| r.1).count() })
}
