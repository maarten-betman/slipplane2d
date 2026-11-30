//! The summary on the screen and the CSV files of a run.
//!
//! Files, all with a header line:
//! - `result.csv`    one line: factor of safety, circle, moments, search
//! - `slices.csv`    the slice table of the circle
//! - `overview.csv`  every circle of a search with its factor of safety or
//!   the reason it has none (only for a search)
//! - `polygons.csv`, `surface.csv`, `lines.csv`  the cross-section and the
//!   water lines, for the plot script
//!
//! A Spencer run has no circle: `result.csv` and `slices.csv` have their
//! own columns, `plane.csv` holds the points of the slip plane,
//! `thrust.csv` the thrust line, and `overview.csv` every slip plane of a
//! search with its points.
//!
//! A case with loads or forbidden lines also writes `loads.csv`. A case
//! with more than one stage writes `stages.csv` and the files of every
//! stage in a directory of its own, `<number>_<name>`.
//!
//! An Uplift-Van run: `result.csv` with the two centres, the tangent line
//! and the forces on the two bars, `slices.csv` as for Bishop with the
//! part of the slip plane a slice lies on, `plane.csv`, and `overview.csv`
//! with every slip plane of a search (centres, tangent line).

use crate::{Answer, Case, CliError, Outcome, SpencerOutcome, UpliftVanOutcome};
use slipplane2d::{Direction, Model, SliceResult, SlipPlane};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn direction(d: Direction) -> &'static str {
    match d {
        Direction::Left => "left",
        Direction::Right => "right",
        Direction::Both => "both",
    }
}

pub(crate) fn model(m: Model) -> &'static str {
    match m {
        Model::MohrCoulomb => "mohr_coulomb",
        Model::Shansep => "shansep",
        Model::SuTable => "su_table",
        Model::Su => "su",
        Model::SuField => "su_field",
    }
}

/// What `run` prints.
pub fn summary(outcome: &Outcome) -> String {
    let best = &outcome.best;
    let mut s = String::new();
    if let Some(search) = &outcome.search {
        let rejected = search.trials.iter().filter(|t| t.outcome.is_err()).count();
        let _ = writeln!(
            s,
            "Bishop, grid search: {} circles, {} without a result, grid extended {} times",
            search.trials.len(),
            rejected,
            search.moves
        );
    } else {
        let _ = writeln!(s, "Bishop, one circle");
    }
    let _ = writeln!(s, "factor of safety  {:.3}   (slides to the {})", best.fs, direction(best.direction));
    let c = best.circle;
    let _ = writeln!(s, "circle            centre ({:.2}, {:.2}), radius {:.2}, lowest point {:.2}", c.xc, c.yc, c.r, c.yc - c.r);
    let (first, last) = (&best.slices[0].slice, &best.slices[best.slices.len() - 1].slice);
    let _ = writeln!(s, "body              x = {:.2} to {:.2}, {} slices", first.x_left, last.x_right, best.slices.len());
    let limited = best.slices.iter().filter(|r| r.alpha_limited).count();
    let tension = best.slices.iter().filter(|r| r.no_tension).count();
    if limited > 0 {
        let _ = writeln!(s, "note: the base angle was limited in {limited} slices");
    }
    if tension > 0 {
        let _ = writeln!(s, "note: tension was cut off in {tension} slices (shear strength is the cohesion alone there)");
    }
    if let Some(search) = &outcome.search {
        let edges: Vec<&str> = [
            (search.on_edge_xc, "centres in x"),
            (search.on_edge_yc, "centres in y"),
            (search.on_edge_tangent, "tangent lines"),
        ]
        .iter()
        .filter(|e| e.0)
        .map(|e| e.1)
        .collect();
        if !edges.is_empty() {
            let _ = writeln!(
                s,
                "warning: the lowest factor of safety lies on the edge of the grid ({}); a lower one may exist outside it",
                edges.join(", ")
            );
        }
    }
    s
}

pub fn result_csv(outcome: &Outcome) -> String {
    let b = &outcome.best;
    let limited = b.slices.iter().filter(|r| r.alpha_limited).count();
    let tension = b.slices.iter().filter(|r| r.no_tension).count();
    let mut s = String::from(
        "method,factor_of_safety,direction,xc,yc,r,driving_moment,resisting_moment,slices,slices_alpha_limited,slices_no_tension,\
         circles,circles_without_result,grid_moves,on_edge_xc,on_edge_yc,on_edge_tangent\n",
    );
    let _ = write!(
        s,
        "bishop,{},{},{},{},{},{},{},{},{},{}",
        b.fs,
        direction(b.direction),
        b.circle.xc,
        b.circle.yc,
        b.circle.r,
        b.driving_moment,
        b.resisting_moment,
        b.slices.len(),
        limited,
        tension
    );
    match &outcome.search {
        Some(search) => {
            let rejected = search.trials.iter().filter(|t| t.outcome.is_err()).count();
            let _ = writeln!(
                s,
                ",{},{},{},{},{},{}",
                search.trials.len(),
                rejected,
                search.moves,
                search.on_edge_xc,
                search.on_edge_yc,
                search.on_edge_tangent
            );
        }
        None => s.push_str(",1,0,0,false,false,false\n"),
    }
    s
}

pub fn slices_csv(case: &Case, outcome: &Outcome) -> String {
    slice_table(case, &outcome.best.slices, None)
}

/// The slice table of Bishop; with `parts` (the number of slices on the
/// left circle and on the horizontal part) a column `part` is added.
fn slice_table(case: &Case, slices: &[SliceResult], parts: Option<(usize, usize)>) -> String {
    let mut s = String::from(
        "slice,x_left,x_right,base_left,base_right,top_mid,width,alpha_deg,weight,sigma_v,u,sigma_v_eff,sigma_n_eff,tau,\
         soil,model,c,tan_phi,sigma_y,alpha_limited,no_tension",
    );
    s.push_str(if parts.is_some() { ",part\n" } else { "\n" });
    for (i, r) in slices.iter().enumerate() {
        let (sl, st) = (&r.slice, &r.strength);
        let _ = write!(
            s,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            i,
            sl.x_left,
            sl.x_right,
            sl.base_left,
            sl.base_right,
            sl.top_mid,
            sl.width,
            sl.alpha.to_degrees(),
            sl.weight,
            sl.sigma_v,
            sl.u,
            st.sigma_v_eff,
            r.sigma_n_eff,
            r.tau,
            case.geometry.soils()[sl.soil].name,
            model(st.model),
            st.c,
            st.tan_phi,
            st.sigma_y.map_or(String::new(), |v| v.to_string()),
            r.alpha_limited,
            r.no_tension
        );
        s.push_str(match parts {
            None => "\n",
            Some((left, _)) if i < left => ",left\n",
            Some((left, middle)) if i < left + middle => ",middle\n",
            Some(_) => ",right\n",
        });
    }
    s
}

pub fn overview_csv(outcome: &Outcome) -> Option<String> {
    let search = outcome.search.as_ref()?;
    let mut s = String::from("xc,yc,r,factor_of_safety,reason\n");
    for t in &search.trials {
        let c = t.circle;
        let _ = match t.outcome {
            Ok(fs) => writeln!(s, "{},{},{},{},", c.xc, c.yc, c.r, fs),
            Err(why) => writeln!(s, "{},{},{},,{}", c.xc, c.yc, c.r, why),
        };
    }
    Some(s)
}

pub fn polygons_csv(case: &Case) -> String {
    let mut s = String::from("polygon,soil,x,y\n");
    for (i, p) in case.geometry.polygons().iter().enumerate() {
        for q in &p.points {
            let _ = writeln!(s, "{},{},{},{}", i, case.geometry.soils()[p.soil].name, q.x, q.y);
        }
    }
    s
}

pub fn surface_csv(case: &Case) -> String {
    let mut s = String::from("x,y\n");
    for q in case.geometry.surface() {
        let _ = writeln!(s, "{},{}", q.x, q.y);
    }
    s
}

pub fn lines_csv(case: &Case) -> String {
    let mut s = String::from("line,x,y\n");
    if let Some(w) = &case.water {
        for q in w.phreatic().points() {
            let _ = writeln!(s, "phreatic,{},{}", q.x, q.y);
        }
        for (i, r) in w.reference_lines().iter().enumerate() {
            for q in r.line.points() {
                let _ = writeln!(s, "reference {i},{},{}", q.x, q.y);
            }
        }
    }
    s
}

/// The loads and the forbidden lines of a case, for the plot script:
/// one line per load, and one per segment of a forbidden line.
pub fn loads_csv(case: &Case) -> Option<String> {
    if case.loads.uniform.is_empty() && case.loads.line.is_empty() && case.forbidden.is_empty() {
        return None;
    }
    let mut s = String::from("kind,x1,y1,x2,y2,magnitude,angle_deg,spread_deg\n");
    let top = |x: f64| case.geometry.surface_y(x).unwrap_or(f64::NAN);
    for l in &case.loads.uniform {
        let _ = writeln!(s, "uniform,{},{},{},{},{},0,{}", l.x_start, top(l.x_start), l.x_end, top(l.x_end), l.q, l.spread);
    }
    for l in &case.loads.line {
        let _ = writeln!(s, "line,{},{},{},{},{},{},{}", l.x, l.y, l.x, l.y, l.force, l.angle, l.spread);
    }
    for line in &case.forbidden {
        for w in line.windows(2) {
            let _ = writeln!(s, "forbidden,{},{},{},{},,,", w[0].x, w[0].y, w[1].x, w[1].y);
        }
    }
    Some(s)
}

fn write_files(dir: &Path, case: &Case, mut files: Vec<(&str, String)>) -> Result<Vec<PathBuf>, CliError> {
    if let Some(loads) = loads_csv(case) {
        files.push(("loads.csv", loads));
    }
    std::fs::create_dir_all(dir).map_err(|source| CliError::Io { path: dir.to_path_buf(), source })?;
    let mut written = Vec::new();
    for (name, text) in files {
        let path = dir.join(name);
        std::fs::write(&path, text).map_err(|source| CliError::Io { path: path.clone(), source })?;
        written.push(path);
    }
    Ok(written)
}

/// The points of the slip plane of a Spencer result: those of a
/// polyline, or the base of the slices of a circle.
fn plane_points(outcome: &SpencerOutcome) -> Vec<(f64, f64)> {
    match &outcome.best.plane {
        SlipPlane::Polyline(line) => line.points().iter().map(|p| (p.x, p.y)).collect(),
        SlipPlane::Circle(_) | SlipPlane::Dual(_) => {
            let slices = &outcome.best.slices;
            let mut points: Vec<(f64, f64)> = slices.iter().map(|r| (r.slice.x_left, r.slice.base_left)).collect();
            points.extend(slices.last().map(|r| (r.slice.x_right, r.slice.base_right)));
            points
        }
    }
}

/// What `run` prints for a Spencer case.
pub fn spencer_summary(case: &Case, outcome: &SpencerOutcome) -> String {
    let best = &outcome.best;
    let mut s = String::new();
    match &outcome.search {
        Some(search) => {
            let rejected = search.trials.iter().filter(|t| t.outcome.is_err()).count();
            let _ = writeln!(s, "Spencer, search: {} slip planes, {} without a result", search.trials.len(), rejected);
        }
        None => {
            let _ = writeln!(s, "Spencer, one slip plane");
        }
    }
    let _ = writeln!(s, "factor of safety  {:.3}   (slides to the {})", best.fs, direction(best.direction));
    let _ = writeln!(s, "interslice forces inclined at {:.1} degrees", best.theta.to_degrees());
    if !matches!(best.plane, SlipPlane::Circle(_)) || outcome.search.is_some() {
        let points: Vec<String> = plane_points(outcome).iter().map(|p| format!("({:.2}, {:.2})", p.0, p.1)).collect();
        let _ = writeln!(s, "slip plane        {}", points.join(" "));
    } else if let SlipPlane::Circle(c) = &best.plane {
        let _ = writeln!(s, "circle            centre ({:.2}, {:.2}), radius {:.2}", c.xc, c.yc, c.r);
    }
    let (first, last) = (&best.slices[0].slice, &best.slices[best.slices.len() - 1].slice);
    let _ = writeln!(s, "body              x = {:.2} to {:.2}, {} slices", first.x_left, last.x_right, best.slices.len());
    let tension = best.slices.iter().filter(|r| r.no_tension).count();
    if tension > 0 {
        let _ = writeln!(s, "note: tension was cut off in {tension} slices (shear strength is the cohesion alone there)");
    }
    let outside = thrust_outside(case, outcome);
    if outside > 0 {
        let _ = writeln!(s, "note: the thrust line lies outside the body at {outside} of {} slice boundaries", best.thrust.len());
    }
    if let Some(search) = &outcome.search {
        let ends: Vec<String> = search.on_bound.iter().enumerate().filter(|b| *b.1).map(|b| (b.0 + 1).to_string()).collect();
        if !ends.is_empty() {
            let _ = writeln!(
                s,
                "warning: point {} of the slip plane lies at an end of its search line; a lower factor of safety may exist outside it",
                ends.join(", ")
            );
        }
    }
    s
}

/// Number of slice boundaries where the thrust line is below the slip
/// plane or above the surface.
fn thrust_outside(case: &Case, outcome: &SpencerOutcome) -> usize {
    let plane = &outcome.best.plane;
    outcome
        .best
        .thrust
        .iter()
        .filter(|(x, y)| match (plane.y_at(*x), case.geometry.surface_y(*x)) {
            (Some(base), Some(top)) => *y < base - 1e-9 || *y > top + 1e-9,
            _ => false,
        })
        .count()
}

pub fn spencer_result_csv(outcome: &SpencerOutcome) -> String {
    let b = &outcome.best;
    let tension = b.slices.iter().filter(|r| r.no_tension).count();
    let mut s = String::from(
        "method,factor_of_safety,direction,theta_deg,slices,slices_no_tension,force_residual,moment_residual,slip_planes,\
         slip_planes_without_result,on_bound\n",
    );
    let _ = write!(
        s,
        "spencer,{},{},{},{},{},{},{}",
        b.fs,
        direction(b.direction),
        b.theta.to_degrees(),
        b.slices.len(),
        tension,
        b.force_residual,
        b.moment_residual
    );
    match &outcome.search {
        Some(search) => {
            let rejected = search.trials.iter().filter(|t| t.outcome.is_err()).count();
            let _ = writeln!(s, ",{},{},{}", search.trials.len(), rejected, search.on_edge());
        }
        None => s.push_str(",1,0,false\n"),
    }
    s
}

pub fn spencer_slices_csv(case: &Case, outcome: &SpencerOutcome) -> String {
    let mut s = String::from(
        "slice,x_left,x_right,base_left,base_right,top_mid,width,alpha_deg,weight,sigma_v,u,sigma_v_eff,sigma_n_eff,tau,\
         soil,model,c,tan_phi,sigma_y,no_tension,e_left,e_right,water_left,water_right\n",
    );
    for (i, r) in outcome.best.slices.iter().enumerate() {
        let (sl, st) = (&r.slice, &r.strength);
        let _ = writeln!(
            s,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            i,
            sl.x_left,
            sl.x_right,
            sl.base_left,
            sl.base_right,
            sl.top_mid,
            sl.width,
            sl.alpha.to_degrees(),
            sl.weight,
            sl.sigma_v,
            sl.u,
            st.sigma_v_eff,
            r.sigma_n_eff,
            r.tau,
            case.geometry.soils()[sl.soil].name,
            model(st.model),
            st.c,
            st.tan_phi,
            st.sigma_y.map_or(String::new(), |v| v.to_string()),
            r.no_tension,
            r.e_left,
            r.e_right,
            r.water_left,
            r.water_right
        );
    }
    s
}

fn points_csv(points: &[(f64, f64)]) -> String {
    let mut s = String::from("x,y\n");
    for (x, y) in points {
        let _ = writeln!(s, "{x},{y}");
    }
    s
}

/// Every slip plane of a search: one line per point, with the factor of
/// safety of the plane or the reason it has none.
pub fn spencer_overview_csv(outcome: &SpencerOutcome) -> Option<String> {
    let search = outcome.search.as_ref()?;
    let mut s = String::from("plane,point,x,y,factor_of_safety,reason\n");
    for (i, t) in search.trials.iter().enumerate() {
        for (j, (x, y)) in t.points.iter().enumerate() {
            let _ = match t.outcome {
                Ok(fs) => writeln!(s, "{i},{j},{x},{y},{fs},"),
                Err(why) => writeln!(s, "{i},{j},{x},{y},,{why}"),
            };
        }
    }
    Some(s)
}

/// Write the files of a Spencer run into `dir`; returns their paths.
pub fn write_spencer(dir: &Path, case: &Case, outcome: &SpencerOutcome) -> Result<Vec<PathBuf>, CliError> {
    let mut files = vec![
        ("result.csv", spencer_result_csv(outcome)),
        ("slices.csv", spencer_slices_csv(case, outcome)),
        ("plane.csv", points_csv(&plane_points(outcome))),
        ("thrust.csv", points_csv(&outcome.best.thrust)),
        ("polygons.csv", polygons_csv(case)),
        ("surface.csv", surface_csv(case)),
        ("lines.csv", lines_csv(case)),
    ];
    if let Some(overview) = spencer_overview_csv(outcome) {
        files.push(("overview.csv", overview));
    }
    write_files(dir, case, files)
}

/// What `run` prints for an Uplift-Van case.
pub fn uplift_van_summary(outcome: &UpliftVanOutcome) -> String {
    let best = &outcome.best;
    let mut s = String::new();
    match &outcome.search {
        Some(search) => {
            let rejected = search.trials.iter().filter(|t| t.outcome.is_err()).count();
            let _ = writeln!(s, "Uplift-Van, search: {} slip planes, {} without a result", search.trials.len(), rejected);
        }
        None => {
            let _ = writeln!(s, "Uplift-Van, one slip plane");
        }
    }
    let _ = writeln!(s, "factor of safety  {:.3}   (slides to the {})", best.fs, direction(best.direction));
    let (p, left, right) = (best.plane, best.plane.left(), best.plane.right());
    let _ = writeln!(s, "left circle       centre ({:.2}, {:.2}), radius {:.2}", left.xc, left.yc, left.r);
    let _ = writeln!(s, "right circle      centre ({:.2}, {:.2}), radius {:.2}", right.xc, right.yc, right.r);
    let _ = writeln!(s, "horizontal part   at {:.2}, {:.2} m long", p.tangent, p.xr - p.xl);
    let (first, last) = (&best.slices[0].slice, &best.slices[best.slices.len() - 1].slice);
    let _ = writeln!(s, "body              x = {:.2} to {:.2}, {} slices", first.x_left, last.x_right, best.slices.len());
    let _ = writeln!(
        s,
        "forces on the bars  left {:.1} kN/m at {:.2} m above the tangent line, right {:.1} kN/m at {:.2} m",
        best.force_left, best.arm_left, best.force_right, best.arm_right
    );
    let limited = best.slices.iter().filter(|r| r.alpha_limited).count();
    let tension = best.slices.iter().filter(|r| r.no_tension).count();
    if limited > 0 {
        let _ = writeln!(s, "note: the base angle was limited in {limited} slices");
    }
    if tension > 0 {
        let _ = writeln!(s, "note: tension was cut off in {tension} slices (shear strength is the cohesion alone there)");
    }
    if best.tension {
        let _ = writeln!(s, "note: a force on a bar is a pull; the active force was left at a third of the height of its bar");
    }
    if best.arm_limited {
        let _ = writeln!(s, "note: the moments on the middle part put the active force outside its bar; it was put at the end of the bar");
    }
    if let Some(search) = &outcome.search {
        let names = ["left centre x", "left centre y", "right centre x", "right centre y", "tangent line"];
        let ends: Vec<&str> = search.on_bound.iter().zip(names).filter(|b| *b.0).map(|b| b.1).collect();
        if !ends.is_empty() {
            let _ = writeln!(
                s,
                "warning: the slip plane lies on the bound of the search area ({}); a lower factor of safety may exist outside it",
                ends.join(", ")
            );
        }
    }
    s
}

pub fn uplift_van_result_csv(outcome: &UpliftVanOutcome) -> String {
    let b = &outcome.best;
    let limited = b.slices.iter().filter(|r| r.alpha_limited).count();
    let tension = b.slices.iter().filter(|r| r.no_tension).count();
    let mut s = String::from(
        "method,factor_of_safety,direction,xl,yl,xr,yr,tangent,r_left,r_right,force_left,force_right,water_left,water_right,\
         arm_left,arm_right,arm_limited,bar_in_tension,slices,slices_left,slices_middle,slices_alpha_limited,slices_no_tension,\
         slip_planes,slip_planes_without_result,on_bound\n",
    );
    let p = b.plane;
    let _ = write!(
        s,
        "uplift_van,{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
        b.fs,
        direction(b.direction),
        p.xl,
        p.yl,
        p.xr,
        p.yr,
        p.tangent,
        p.left().r,
        p.right().r,
        b.force_left,
        b.force_right,
        b.water_left,
        b.water_right,
        b.arm_left,
        b.arm_right,
        b.arm_limited,
        b.tension,
        b.slices.len(),
        b.n_left,
        b.n_middle,
        limited,
        tension
    );
    match &outcome.search {
        Some(search) => {
            let rejected = search.trials.iter().filter(|t| t.outcome.is_err()).count();
            let _ = writeln!(s, ",{},{},{}", search.trials.len(), rejected, search.on_edge());
        }
        None => s.push_str(",1,0,false\n"),
    }
    s
}

/// Every slip plane of an Uplift-Van search, with its factor of safety
/// or the reason it has none.
pub fn uplift_van_overview_csv(outcome: &UpliftVanOutcome) -> Option<String> {
    let search = outcome.search.as_ref()?;
    let mut s = String::from("xl,yl,xr,yr,tangent,factor_of_safety,reason\n");
    for t in &search.trials {
        let p = t.plane;
        let _ = match t.outcome {
            Ok(fs) => writeln!(s, "{},{},{},{},{},{},", p.xl, p.yl, p.xr, p.yr, p.tangent, fs),
            Err(why) => writeln!(s, "{},{},{},{},{},,{}", p.xl, p.yl, p.xr, p.yr, p.tangent, why),
        };
    }
    Some(s)
}

/// Write the files of an Uplift-Van run into `dir`; returns their paths.
pub fn write_uplift_van(dir: &Path, case: &Case, outcome: &UpliftVanOutcome) -> Result<Vec<PathBuf>, CliError> {
    let best = &outcome.best;
    let mut plane: Vec<(f64, f64)> = best.slices.iter().map(|r| (r.slice.x_left, r.slice.base_left)).collect();
    plane.extend(best.slices.last().map(|r| (r.slice.x_right, r.slice.base_right)));
    let mut files = vec![
        ("result.csv", uplift_van_result_csv(outcome)),
        ("slices.csv", slice_table(case, &best.slices, Some((best.n_left, best.n_middle)))),
        ("plane.csv", points_csv(&plane)),
        ("polygons.csv", polygons_csv(case)),
        ("surface.csv", surface_csv(case)),
        ("lines.csv", lines_csv(case)),
    ];
    if let Some(overview) = uplift_van_overview_csv(outcome) {
        files.push(("overview.csv", overview));
    }
    write_files(dir, case, files)
}

/// The summary of a result, by its method.
pub fn answer_summary(case: &Case, answer: &Answer) -> String {
    match answer {
        Answer::Bishop(outcome) => summary(outcome),
        Answer::Spencer(outcome) => spencer_summary(case, outcome),
        Answer::UpliftVan(outcome) => uplift_van_summary(outcome),
    }
}

/// Write the files of a result, by its method.
pub fn write_answer(dir: &Path, case: &Case, answer: &Answer) -> Result<Vec<PathBuf>, CliError> {
    match answer {
        Answer::Bishop(outcome) => write_all(dir, case, outcome),
        Answer::Spencer(outcome) => write_spencer(dir, case, outcome),
        Answer::UpliftVan(outcome) => write_uplift_van(dir, case, outcome),
    }
}

/// Write the files of the cross-section only, for a case without a result.
pub fn write_section(dir: &Path, case: &Case) -> Result<Vec<PathBuf>, CliError> {
    write_files(
        dir,
        case,
        vec![("polygons.csv", polygons_csv(case)), ("surface.csv", surface_csv(case)), ("lines.csv", lines_csv(case))],
    )
}

/// Write all files into `dir` (created when needed); returns their paths.
pub fn write_all(dir: &Path, case: &Case, outcome: &Outcome) -> Result<Vec<PathBuf>, CliError> {
    let mut files = vec![
        ("result.csv", result_csv(outcome)),
        ("slices.csv", slices_csv(case, outcome)),
        ("polygons.csv", polygons_csv(case)),
        ("surface.csv", surface_csv(case)),
        ("lines.csv", lines_csv(case)),
    ];
    if let Some(overview) = overview_csv(outcome) {
        files.push(("overview.csv", overview));
    }
    write_files(dir, case, files)
}

/// Run every stage. A stage without a slip plane (`Rejected`,
/// `NoSlipPlane`) has its reason instead of a result; other errors stop
/// the run.
pub fn solve_stages(stages: &[Case]) -> Result<Vec<Result<Answer, String>>, CliError> {
    let mut out = Vec::with_capacity(stages.len());
    for stage in stages {
        out.push(match stage.solve() {
            Ok(answer) => Ok(answer),
            Err(CliError::Model(e @ (slipplane2d::Error::Rejected(_) | slipplane2d::Error::NoSlipPlane(_)))) => Err(e.to_string()),
            Err(other) => return Err(other),
        });
    }
    Ok(out)
}

/// What `run` prints for a case with more than one stage: the summary of
/// every stage, then the table.
pub fn stages_summary(stages: &[Case], answers: &[Result<Answer, String>]) -> String {
    let mut s = String::new();
    for (i, (stage, answer)) in stages.iter().zip(answers).enumerate() {
        let _ = writeln!(s, "stage {}: {}", i + 1, stage.name);
        match answer {
            Ok(answer) => {
                for line in answer_summary(stage, answer).lines() {
                    let _ = writeln!(s, "  {line}");
                }
            }
            Err(why) => {
                let _ = writeln!(s, "  no result: {why}");
            }
        }
    }
    let _ = writeln!(s, "{:>5}  {:<24} {:>8}", "stage", "name", "F");
    for (i, (stage, answer)) in stages.iter().zip(answers).enumerate() {
        let fs = answer.as_ref().map_or("-".to_string(), |a| format!("{:.3}", a.fs()));
        let _ = writeln!(s, "{:>5}  {:<24} {:>8}", i + 1, stage.name, fs);
    }
    s
}

/// `stages.csv`: one line per stage.
pub fn stages_csv(stages: &[Case], answers: &[Result<Answer, String>]) -> String {
    let mut s = String::from("stage,name,directory,factor_of_safety,direction,reason\n");
    for (i, (stage, answer)) in stages.iter().zip(answers).enumerate() {
        let dir = stage_directory(i, stage);
        let _ = match answer {
            Ok(answer) => {
                let d = match answer {
                    Answer::Bishop(o) => o.best.direction,
                    Answer::Spencer(o) => o.best.direction,
                    Answer::UpliftVan(o) => o.best.direction,
                };
                writeln!(s, "{},{},{},{},{},", i + 1, stage.name, dir, answer.fs(), direction(d))
            }
            Err(why) => writeln!(s, "{},{},{},,,{}", i + 1, stage.name, dir, why.replace(',', ";")),
        };
    }
    s
}

/// Directory of a stage inside the output directory: its number and its
/// name, with what is not a letter, a digit, `-` or `_` replaced by `_`.
pub fn stage_directory(index: usize, stage: &Case) -> String {
    let name: String = stage.name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    format!("{}_{}", index + 1, name)
}

/// Write `stages.csv` and a directory per stage; returns the paths.
pub fn write_stages(dir: &Path, stages: &[Case], answers: &[Result<Answer, String>]) -> Result<Vec<PathBuf>, CliError> {
    std::fs::create_dir_all(dir).map_err(|source| CliError::Io { path: dir.to_path_buf(), source })?;
    let path = dir.join("stages.csv");
    std::fs::write(&path, stages_csv(stages, answers)).map_err(|source| CliError::Io { path: path.clone(), source })?;
    let mut written = vec![path];
    for (i, (stage, answer)) in stages.iter().zip(answers).enumerate() {
        let sub = dir.join(stage_directory(i, stage));
        written.extend(match answer {
            Ok(answer) => write_answer(&sub, stage, answer)?,
            Err(_) => write_section(&sub, stage)?,
        });
    }
    Ok(written)
}
