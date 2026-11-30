//! Shear strength at the base of a slice, and the state it depends on.
//!
//! Models: Mohr-Coulomb (drained), SHANSEP, an Su table and an undrained
//! strength given directly (all undrained). The formulas of the first
//! three are those of the D-Stability manual 2024.01, sections 6.1 to 6.3.
//! The state is the yield stress: from a state point per polygon, from
//! state lines, or from a field; without any of these the soil is normally
//! consolidated.

use crate::error::{require, Error};
use crate::geometry::{check_stacked, Geometry, Polyline};
use crate::slice::Slice;
use crate::water::{Field, Water};

#[derive(Clone, Debug, PartialEq)]
pub enum Strength {
    /// Drained: `tau = c + sigma_n' * tan(phi)`. With a dilatancy angle
    /// `psi` (Davis, 1968):
    /// `tau = (c*cos(phi) + sigma_n'*sin(phi)) * cos(psi) / (1 - sin(psi)*sin(phi))`,
    /// which is the first form for `psi = phi`. Angles in degrees; `None`
    /// means `psi = phi`.
    MohrCoulomb { c: f64, phi: f64, psi: Option<f64> },
    /// Undrained: `su = s * sigma_v' * (sigma_y' / sigma_v')^m`, zero when
    /// `sigma_v'` is zero or less.
    Shansep { s: f64, m: f64 },
    /// Undrained: `su = table(sigma_y') * (sigma_v' / sigma_y')^(1 - m)`.
    /// The table holds (effective vertical stress, su), linear in between,
    /// constant beyond the last point, and through the origin when it has
    /// no point at zero stress. With `m = 1` and no state this is the
    /// table at the effective vertical stress.
    SuTable { table: Vec<(f64, f64)>, m: f64 },
    /// Undrained, given directly: `su` at the elevation `y_ref`, growing
    /// by `increase` per metre below it [kPa/m]; never below zero.
    Su { su: f64, y_ref: f64, increase: f64 },
}

impl Strength {
    /// Mohr-Coulomb with `psi = phi`.
    pub fn mohr_coulomb(c: f64, phi: f64) -> Self {
        Strength::MohrCoulomb { c, phi, psi: None }
    }

    /// A constant undrained shear strength.
    pub fn su(su: f64) -> Self {
        Strength::Su { su, y_ref: 0.0, increase: 0.0 }
    }

    pub fn is_undrained(&self) -> bool {
        !matches!(self, Strength::MohrCoulomb { .. })
    }

    pub fn validate(&self, soil: &str) -> Result<(), Error> {
        let finite_non_negative = |v: f64| v.is_finite() && v >= 0.0;
        match self {
            Strength::MohrCoulomb { c, phi, psi } => {
                require(finite_non_negative(*c), || format!("soil '{soil}': c must be zero or more, got {c}"))?;
                require(phi.is_finite() && *phi >= 0.0 && *phi < 90.0, || {
                    format!("soil '{soil}': phi must be from 0 to below 90 degrees, got {phi}")
                })?;
                if let Some(psi) = psi {
                    require(psi.is_finite() && *psi >= 0.0 && psi <= phi, || {
                        format!("soil '{soil}': psi must be from 0 to phi ({phi} degrees), got {psi}")
                    })?;
                }
            }
            Strength::Shansep { s, m } => {
                require(s.is_finite() && *s > 0.0, || format!("soil '{soil}': S must be positive, got {s}"))?;
                require(m.is_finite() && (0.0..=1.0).contains(m), || format!("soil '{soil}': m must be from 0 to 1, got {m}"))?;
            }
            Strength::SuTable { table, m } => {
                require(!table.is_empty(), || format!("soil '{soil}': the Su table is empty"))?;
                require(table.iter().all(|p| finite_non_negative(p.0) && finite_non_negative(p.1)), || {
                    format!("soil '{soil}': the Su table must hold stresses and strengths of zero or more")
                })?;
                require(table.windows(2).all(|w| w[1].0 > w[0].0), || {
                    format!("soil '{soil}': the stresses of the Su table must increase")
                })?;
                require(m.is_finite() && (0.0..=1.0).contains(m), || format!("soil '{soil}': m must be from 0 to 1, got {m}"))?;
            }
            Strength::Su { su, y_ref, increase } => {
                require(finite_non_negative(*su), || format!("soil '{soil}': su must be zero or more, got {su}"))?;
                require(y_ref.is_finite() && increase.is_finite(), || {
                    format!("soil '{soil}': the reference elevation and the increase of su must be finite")
                })?;
            }
        }
        Ok(())
    }
}

/// `su` from a table at an effective stress.
fn table_su(table: &[(f64, f64)], sigma: f64) -> f64 {
    let first = table[0];
    if sigma <= first.0 {
        // through the origin when the table does not start at zero stress
        return if first.0 > 0.0 { first.1 * sigma.max(0.0) / first.0 } else { first.1 };
    }
    for w in table.windows(2) {
        if sigma <= w[1].0 {
            return w[0].1 + (w[1].1 - w[0].1) * (sigma - w[0].0) / (w[1].0 - w[0].0);
        }
    }
    table[table.len() - 1].1
}

/// What a state value means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateKind {
    /// yield stress = effective vertical stress + POP [kPa]
    Pop,
    /// yield stress = effective vertical stress * OCR
    Ocr,
    /// the yield stress itself [kPa]
    YieldStress,
}

/// A value for the whole polygon the point lies in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StatePoint {
    pub x: f64,
    pub y: f64,
    pub value: f64,
}

/// Values along a line in the cross-section: `value` gives the value
/// against x. Between two state lines the value is linear along the
/// vertical. With `value_below` the value jumps at the line: `value`
/// holds on and above it, `value_below` below it.
#[derive(Clone, Debug, PartialEq)]
pub struct StateLine {
    pub line: Polyline,
    pub value: Polyline,
    pub value_below: Option<Polyline>,
}

impl StateLine {
    /// A line with one value, above and below.
    pub fn new(line: Polyline, value: Polyline) -> Self {
        StateLine { line, value, value_below: None }
    }

    /// (value on and above the line, value below it) at `x`.
    fn values_at(&self, x: f64) -> Option<(f64, f64)> {
        let above = self.value.y_at(x)?;
        let below = match &self.value_below {
            Some(b) => b.y_at(x)?,
            None => above,
        };
        Some((above, below))
    }
}

/// The yield stress of one stage.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    kind: StateKind,
    /// value per polygon of the geometry, from the state points, with
    /// what it means
    per_polygon: Vec<Option<(f64, StateKind)>>,
    lines: Vec<StateLine>,
    /// hold the value of the highest line above it and of the lowest
    /// line below it
    extend: bool,
    yield_field: Option<(Field, Vec<usize>)>,
    su_field: Option<(Field, Vec<usize>)>,
}

fn check_value(kind: StateKind, v: f64, what: impl Fn() -> String) -> Result<(), Error> {
    match kind {
        StateKind::Pop => require(v.is_finite() && v >= 0.0, || format!("{}: POP must be zero or more, got {v}", what())),
        StateKind::Ocr => require(v.is_finite() && v >= 1.0, || format!("{}: OCR must be 1 or more, got {v}", what())),
        StateKind::YieldStress => {
            require(v.is_finite() && v > 0.0, || format!("{}: the yield stress must be positive, got {v}", what()))
        }
    }
}

impl State {
    /// State points and state lines, all of one kind. A point must lie in
    /// the soil, and a polygon takes at most one point. Lines are given
    /// from the top down and must not cross.
    pub fn new(geometry: &Geometry, kind: StateKind, points: &[StatePoint], lines: Vec<StateLine>) -> Result<Self, Error> {
        let mut per_polygon = vec![None; geometry.polygons().len()];
        for (i, p) in points.iter().enumerate() {
            check_value(kind, p.value, || format!("state point {i}"))?;
            let ip = geometry
                .polygon_at(p.x, p.y)
                .ok_or_else(|| Error::InvalidInput(format!("state point {i} ({}, {}) is not in the soil", p.x, p.y)))?;
            require(per_polygon[ip].is_none(), || format!("state point {i} lies in polygon {ip}, which has a state point already"))?;
            per_polygon[ip] = Some((p.value, kind));
        }
        for (i, l) in lines.iter().enumerate() {
            for p in l.value.points().iter().chain(l.value_below.iter().flat_map(|b| b.points())) {
                check_value(kind, p.y, || format!("state line {i}"))?;
            }
        }
        let geometric: Vec<&Polyline> = lines.iter().map(|l| &l.line).collect();
        check_stacked(&geometric, "state line")?;
        Ok(State { kind, per_polygon, lines, extend: false, yield_field: None, su_field: None })
    }

    /// One more state point, of a kind of its own: POP in one polygon
    /// and a yield stress in another. The same rules as in `new`;
    /// `index` names the point in a message.
    pub fn with_point(mut self, geometry: &Geometry, index: usize, point: StatePoint, kind: StateKind) -> Result<Self, Error> {
        check_value(kind, point.value, || format!("state point {index}"))?;
        let ip = geometry
            .polygon_at(point.x, point.y)
            .ok_or_else(|| Error::InvalidInput(format!("state point {index} ({}, {}) is not in the soil", point.x, point.y)))?;
        require(self.per_polygon[ip].is_none(), || format!("state point {index} lies in polygon {ip}, which has a state point already"))?;
        self.per_polygon[ip] = Some((point.value, kind));
        Ok(self)
    }

    /// Hold the value of the highest state line above it and that of the
    /// lowest line below it, as D-Stability does. Off by default: then
    /// there is no value outside the lines.
    pub fn extended(mut self, extend: bool) -> Self {
        self.extend = extend;
        self
    }

    /// A state without points and lines: normally consolidated, unless a
    /// field is added.
    pub fn none(geometry: &Geometry) -> Self {
        State {
            kind: StateKind::YieldStress,
            per_polygon: vec![None; geometry.polygons().len()],
            lines: Vec::new(),
            extend: false,
            yield_field: None,
            su_field: None,
        }
    }

    /// Yield stress [kPa] from a field. Inside the soils listed it
    /// replaces the state points and lines.
    pub fn with_yield_field(mut self, field: Field, soils: Vec<usize>) -> Self {
        self.yield_field = Some((field, soils));
        self
    }

    /// Undrained shear strength [kPa] from a field. Inside the soils
    /// listed it replaces the undrained model of the soil; where the soil
    /// is drained (Mohr-Coulomb) the field is not used.
    pub fn with_su_field(mut self, field: Field, soils: Vec<usize>) -> Self {
        self.su_field = Some((field, soils));
        self
    }

    /// The state value at a point and what it means, if a state point
    /// or the state lines give one. Above the highest and below the
    /// lowest line there is a value only when the state is extended, and
    /// never beyond the ends of a line. A point on a line has the value
    /// on the line, not the one below it.
    fn value(&self, polygon: usize, x: f64, y: f64) -> Option<(f64, StateKind)> {
        if let Some(v) = self.per_polygon.get(polygon).copied().flatten() {
            return Some(v);
        }
        // (elevation, value on the line, value below it) of the line above the point
        let mut above: Option<(f64, f64, f64)> = None;
        for l in &self.lines {
            let (Some(yl), Some((v, v_below))) = (l.line.y_at(x), l.values_at(x)) else { continue };
            if yl >= y {
                above = Some((yl, v, v_below));
            } else {
                return match above {
                    Some((ya, va, _)) if ya == y => Some(va),
                    Some((ya, _, vb)) => Some(vb + (v - vb) * (ya - y) / (ya - yl)),
                    // above the highest line
                    None => self.extend.then_some(v),
                }
                .map(|v| (v, self.kind));
            }
        }
        // on the lowest line itself, or below it
        match above {
            Some((ya, va, _)) if ya == y => Some(va),
            Some((_, _, vb)) if self.extend => Some(vb),
            _ => None,
        }
        .map(|v| (v, self.kind))
    }

    /// Yield stress at a point with effective vertical stress
    /// `sigma_v_eff`; never below that stress.
    pub fn yield_stress(&self, polygon: usize, soil: usize, x: f64, y: f64, sigma_v_eff: f64) -> Result<f64, Error> {
        let sv = sigma_v_eff.max(0.0);
        if let Some((field, soils)) = &self.yield_field {
            if soils.contains(&soil) {
                let v = field.value(x, y).ok_or_else(|| {
                    Error::InvalidInput(format!(
                        "the yield stress field does not reach the point x = {x}, y = {y} in soil {soil}, which it should cover"
                    ))
                })?;
                return Ok(v.max(sv));
            }
        }
        Ok(match self.value(polygon, x, y) {
            None => sv,
            Some((v, StateKind::Pop)) => sv + v,
            Some((v, StateKind::Ocr)) => sv * v,
            Some((v, StateKind::YieldStress)) => v.max(sv),
        })
    }
}

/// The model a strength came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    MohrCoulomb,
    Shansep,
    SuTable,
    Su,
    /// `su` from a field
    SuField,
}

/// Shear strength at the base of a slice: `tau = c + sigma_n' * tan_phi`.
/// For an undrained model `c` is `su` and `tan_phi` is zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BaseStrength {
    pub c: f64,
    pub tan_phi: f64,
    pub undrained: bool,
    pub model: Model,
    /// Effective vertical stress at the middle of the base [kPa]: total
    /// vertical stress minus pore pressure. It may be negative; the
    /// undrained models use zero then.
    pub sigma_v_eff: f64,
    /// yield stress, for the models that use it
    pub sigma_y: Option<f64>,
}

/// Shear strength at the middle of the base of `slice`.
///
/// A soil with `strength_above` uses that model when the middle of the
/// base lies at or above the phreatic line, or when there is no water.
pub fn base_strength(
    geometry: &Geometry,
    water: Option<&Water>,
    state: Option<&State>,
    slice: &Slice,
) -> Result<BaseStrength, Error> {
    base_strength_from(geometry, water, state, slice, 0.0)
}

/// `base_strength` with a yield stress that is at least `floor`: the
/// effective vertical stress an earlier stage had at this point.
pub(crate) fn base_strength_from(
    geometry: &Geometry,
    water: Option<&Water>,
    state: Option<&State>,
    slice: &Slice,
    floor: f64,
) -> Result<BaseStrength, Error> {
    let soil = &geometry.soils()[slice.soil];
    let (x, y) = (slice.x_mid, slice.base_mid);
    let above = match water {
        Some(w) => y >= w.level(x)?,
        None => true,
    };
    let strength = match (&soil.strength_above, above) {
        (Some(s), true) => s,
        _ => &soil.strength,
    };
    let sigma_v_eff = slice.sigma_v - slice.u;
    let sv = sigma_v_eff.max(0.0);
    let drained = |c: f64, tan_phi: f64| BaseStrength {
        c,
        tan_phi,
        undrained: false,
        model: Model::MohrCoulomb,
        sigma_v_eff,
        sigma_y: None,
    };
    let undrained = |su: f64, model: Model, sigma_y: Option<f64>| BaseStrength {
        c: su.max(0.0),
        tan_phi: 0.0,
        undrained: true,
        model,
        sigma_v_eff,
        sigma_y,
    };
    let yield_stress = || -> Result<f64, Error> {
        Ok(match state {
            Some(state) => state.yield_stress(slice.polygon, slice.soil, x, y, sigma_v_eff)?,
            None => sv,
        }
        .max(floor))
    };
    if let (true, Some((field, soils))) = (strength.is_undrained(), state.and_then(|s| s.su_field.as_ref())) {
        if soils.contains(&slice.soil) {
            let su = field.value(x, y).ok_or_else(|| {
                Error::InvalidInput(format!(
                    "the su field does not reach the point x = {x}, y = {y} in soil '{}', which it should cover",
                    soil.name
                ))
            })?;
            return Ok(undrained(su, Model::SuField, None));
        }
    }
    Ok(match strength {
        Strength::MohrCoulomb { c, phi, psi } => {
            let phi = phi.to_radians();
            match psi {
                None => drained(*c, phi.tan()),
                Some(psi) => {
                    let psi = psi.to_radians();
                    let f = psi.cos() / (1.0 - psi.sin() * phi.sin());
                    drained(c * phi.cos() * f, phi.sin() * f)
                }
            }
        }
        Strength::Shansep { s, m } => {
            let sy = yield_stress()?;
            let su = if sv > 0.0 { s * sv * (sy / sv).powf(*m) } else { 0.0 };
            undrained(su, Model::Shansep, Some(sy))
        }
        Strength::SuTable { table, m } => {
            let sy = yield_stress()?;
            let su = if sy > 0.0 { table_su(table, sy) * (sv / sy).powf(1.0 - m) } else { table_su(table, 0.0) };
            undrained(su, Model::SuTable, Some(sy))
        }
        Strength::Su { su, y_ref, increase } => undrained(su + increase * (y_ref - y), Model::Su, None),
    })
}
