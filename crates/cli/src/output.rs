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

use crate::{Answer, Case, CliError, Outcome, SpencerOutcome};
use slipplane2d::{Direction, Model, SlipPlane};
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
    let mut s = String::from(
        "slice,x_left,x_right,base_left,base_right,top_mid,width,alpha_deg,weight,sigma_v,u,sigma_v_eff,sigma_n_eff,tau,\
         soil,model,c,tan_phi,sigma_y,alpha_limited,no_tension\n",
    );
    for (i, r) in outcome.best.slices.iter().enumerate() {
        let (sl, st) = (&r.slice, &r.strength);
        let _ = writeln!(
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

fn write_files(dir: &Path, files: Vec<(&str, String)>) -> Result<Vec<PathBuf>, CliError> {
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
        SlipPlane::Circle(_) => {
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
        "method,factor_of_safety,direction,theta_deg,slices,slices_no_tension,force_residual,moment_residual,slip_planes,         slip_planes_without_result,on_bound
",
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
        None => s.push_str(",1,0,false
"),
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
    write_files(dir, files)
}

/// The summary of a result, by its method.
pub fn answer_summary(case: &Case, answer: &Answer) -> String {
    match answer {
        Answer::Bishop(outcome) => summary(outcome),
        Answer::Spencer(outcome) => spencer_summary(case, outcome),
    }
}

/// Write the files of a result, by its method.
pub fn write_answer(dir: &Path, case: &Case, answer: &Answer) -> Result<Vec<PathBuf>, CliError> {
    match answer {
        Answer::Bishop(outcome) => write_all(dir, case, outcome),
        Answer::Spencer(outcome) => write_spencer(dir, case, outcome),
    }
}

/// Write the files of the cross-section only, for a case without a result.
pub fn write_section(dir: &Path, case: &Case) -> Result<Vec<PathBuf>, CliError> {
    write_files(
        dir,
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
    write_files(dir, files)
}
