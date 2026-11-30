//! `slipplane coupled` end to end: the example, its files, the rules of
//! the coupling file, and `--check` against a run.

use slipplane_cli::{coupled, CliError, CoupledCase};
use slipplane_couple::{Moment, SuStress};
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path)
}

fn text(path: &str) -> String {
    std::fs::read_to_string(repo(path)).unwrap()
}

fn settlement() -> String {
    text("examples/coupled/settlement.toml")
}

fn coupling() -> String {
    text("examples/coupled/coupling.toml")
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("slipplane-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn slipplane(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_slipplane")).args(args).output().unwrap()
}

/// The example: three lifts. The factor of safety is lowest when a lift
/// is complete and rises until the next one. The numbers are those of
/// `docs/guide/coupled.md`.
#[test]
fn example_reproduces_its_regression_values() {
    let case = CoupledCase::from_toml(&settlement(), &coupling()).unwrap();
    assert_eq!(case.xs.len(), 45);
    assert_eq!(case.times, [60.0, 119.0, 200.0, 299.0, 400.0, 1000.0, 10000.0]);
    assert_eq!(case.coupling.su_stress, SuStress::Settlement);
    let res = case.run().unwrap();

    let ramp = Moment::Before;
    let moments: Vec<Moment> = res.stages.iter().map(|s| s.moment).collect();
    use Moment::Time;
    assert_eq!(moments, [ramp(20.0), Time, Time, ramp(140.0), Time, Time, ramp(320.0), Time, Time, Time]);
    let fs: Vec<f64> = res.stages.iter().map(|s| s.fs().unwrap()).collect();
    let want = [1.303, 1.879, 2.150, 1.165, 1.484, 1.673, 1.356, 1.516, 1.725, 1.938];
    for (i, (got, want)) in fs.iter().zip(want).enumerate() {
        assert!((got - want).abs() < 2e-3, "stage {i}: F = {got}, was {want}");
    }
    // the other effective stress in SHANSEP gives nearly the same here
    for s in &res.stages {
        let (a, b) = (s.fs().unwrap(), s.fs_other.unwrap());
        assert!((a - b).abs() < 0.02 * a, "t = {}: {a} and {b}", s.t);
    }
    assert!(res.stages.iter().all(|s| !s.search().unwrap().on_edge()));

    let summary = coupled::summary(&case, &res);
    assert!(summary.contains("lowest factor of safety 1.165 at t = 140.000 days"), "{summary}");
    assert!(summary.contains("ramp_end"));

    // files
    let dir = scratch("coupled");
    let written = coupled::write_all(&dir, &case, &res).unwrap();
    // stages.csv, and per stage the six files of a search and the strength routes
    assert_eq!(written.len(), 1 + 10 * 7);
    let stages = std::fs::read_to_string(dir.join("stages.csv")).unwrap();
    let rows: Vec<Vec<&str>> = stages.lines().map(|l| l.split(',').collect()).collect();
    assert_eq!(rows.len(), 11);
    assert_eq!(&rows[0][..5], ["stage", "t_day", "state", "load_step_day", "factor_of_safety"]);
    assert_eq!(&rows[4][..4], ["3", "140", "ramp_end", "140"]);
    assert_eq!(&rows[5][..4], ["4", "200", "time", ""]);
    assert!((rows[4][4].parse::<f64>().unwrap() - fs[3]).abs() < 1e-12);
    for name in ["result.csv", "slices.csv", "overview.csv", "polygons.csv", "surface.csv", "lines.csv", "strength_routes.csv"] {
        assert!(dir.join("stage_3").join(name).exists(), "{name}");
    }
    let routes = std::fs::read_to_string(dir.join("stage_3/strength_routes.csv")).unwrap();
    assert_eq!(routes.lines().count(), 1 + res.stages[3].search().unwrap().best.slices.len());
    assert!(routes.contains("su_field") && routes.contains("shansep"));
}

fn message(settlement: &str, coupling: &str) -> String {
    match CoupledCase::from_toml(settlement, coupling) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("accepted:\n{coupling}"),
    }
}

/// Coupling files that must be refused, each with a part of its message.
fn bad_couplings() -> Vec<(String, &'static str)> {
    let ok = coupling();
    let swap = |from: &str, to: &str| {
        assert!(ok.contains(from), "the example has no '{from}'");
        ok.replace(from, to)
    };
    vec![
        (swap("su_stress = \"settlement\"", "su_stress = \"total\""), "su_stress"),
        (swap("max_spacing = 2.0", "max_spacing = 0.0"), "max_spacing must be positive"),
        (swap("max_spacing = 2.0", "max_spacing = 2.0\nmax_band = 0.0"), "max_band must be positive"),
        (swap("max_spacing = 2.0", "max_spacing = 2.0\nmerge = -0.1"), "merge must be zero or more"),
        (swap("max_spacing = 2.0", "max_spacing = 2.0\ntau_ref = 0.0"), "tau_ref must be positive"),
        (swap("max_spacing = 2.0", "max_spacing = 2.0\nx_min = 50.0"), "x_min"),
        (swap("max_spacing = 2.0", "max_spacing = 2.0\ntimes = []"), "times is empty"),
        (swap("max_spacing = 2.0", "max_spacing = 2.0\ntimes = [-1.0]"), "times must be zero or more"),
        (swap("max_spacing = 2.0", "max_spacing = 2.0\nspacing = 1.0"), "unknown field"),
        (swap("gamma_unsat = 18.0", "gamma_unsat = 17.0"), "is fill of 18 and 20 kN/m3"),
        (swap("gamma_unsat = 18.0", "gamma_unsat = -18.0"), "unit weights must be positive"),
        (swap("name = \"fill\"", "name = \"clay\""), "name of the soil"),
        (swap("name = \"clay\"", "name = \"klei\""), "'klei' is not a soil of the settlement case"),
        (swap("name = \"clay\"", "name = \"peat\""), "given twice"),
        (swap("s = 0.25", "s = -0.25"), "clay"),
        (swap("c = 0.0, phi = 32.5", "c = 0.0, phi = 95.0"), "fill"),
        (swap("max_slice_width = 0.5", "max_slice_width = 0.0"), "slice width"),
        (swap("n = 17", "n = 0"), "at least one"),
        (swap("[search]", "[zoeken]"), "zoeken"),
        (swap("direction = \"right\"", "direction = \"right\"\nmethod = \"spencer\""), "give the search of the method and no other"),
        (format!("{ok}\n[spencer_search]\npoint = [{{ from = [0.0, 0.0], to = [1.0, 0.0] }}, {{ from = [5.0, 0.0], to = [9.0, 0.0] }}]\n"), "give the search of the method and no other"),
        (swap("direction = \"right\"", "direction = \"right\"\nmin_base_angle = 120.0"), "constraints of Spencer"),
        (swap("direction = \"right\"", "direction = \"right\"\nentry_zone = [3.0, 1.0]"), "entry zone"),
        (format!("{ok}\n[[load]]\nx_start = -2.0\nx_end = 2.0\nq = 13.0\nconsolidation = {{ loam = 0.0 }}\n"), "names soil 'loam'"),
        (format!("{ok}\n[[load]]\nx_start = -2.0\nx_end = 2.0\nq = -13.0\n"), "magnitude must be positive"),
        (format!("{ok}\n[[load]]\nx_start = -2.0\nx_end = 200.0\nq = 13.0\n"), "outside the model"),
        (format!("{ok}\n[[load]]\nx_start = -2.0\nx_end = 2.0\nq = 13.0\nconsolidation = {{ clay = 101.0 }}\n"), "between 0 and 100"),
        (format!("{ok}\n[[line_load]]\nx = 0.0\ny = 3.0\nforce = 50.0\n"), "unknown field"),
        (format!("{ok}\n[[line_load]]\nx = 0.0\nforce = 50.0\nangle = 95.0\n"), "angle with the vertical"),
        (format!("{ok}\n[[line_load]]\nx = 300.0\nforce = 50.0\n"), "outside the stability model"),
        (format!("{ok}\n[[forbidden_line]]\npoints = [[9.0, 0.5]]\n"), "at least 2 points"),
    ]
}

#[test]
fn every_rule_of_the_coupling_file() {
    for (bad, needle) in bad_couplings() {
        let msg = message(&settlement(), &bad);
        assert!(msg.contains(needle), "'{msg}' does not mention '{needle}'");
    }
    // the settlement case itself
    let msg = message(&settlement().replace("dz = 0.1", "dz = 0.0"), &coupling());
    assert!(msg.starts_with("settlement case:"), "{msg}");
    // a load that takes away more than there is
    let dug = settlement().replace("[[-5.0, 0.0], [-2.0, 18.0], [2.0, 18.0], [5.0, 0.0]]", "[[-5.0, 0.0], [-2.0, -80.0], [2.0, -80.0], [5.0, 0.0]]");
    assert!(message(&dug, &coupling()).contains("dug away"));
    // a soil without strength
    let missing = coupling().replace("[[soil]]\nname = \"clay\"\nstrength = { model = \"shansep\", s = 0.25, m = 0.80 }\nvariation = { s = 0.15 }\n", "");
    assert!(message(&settlement(), &missing).contains("soil 'clay' of the settlement case has no strength"));
}

/// The times of the coupling file go before those of the settlement case,
/// and the run reaches the last of them.
#[test]
fn times_and_options_reach_the_run() {
    let with = coupling()
        .replace("# times = [60.0, 400.0]", "times = [60.0, 20000.0]")
        .replace("su_stress = \"settlement\"", "su_stress = \"slices\"")
        .replace("# tau_ref = 1.0", "tau_ref = 10.0")
        .replace("# x_min = -40.0", "x_min = -30.0")
        .replace("# x_max = 40.0", "x_max = 35.0");
    let case = CoupledCase::from_toml(&settlement(), &with).unwrap();
    assert_eq!(case.times, [60.0, 20000.0]);
    assert_eq!(case.grid.t_end, Some(20000.0));
    assert_eq!(case.coupling.su_stress, SuStress::Slices);
    assert_eq!(case.coupling.tau_ref, Some(10.0));
    assert_eq!((case.xs[0], case.xs[case.xs.len() - 1]), (-30.0, 35.0));
    // without times the run ends where the settlement case ends
    let plain = CoupledCase::from_toml(&settlement(), &coupling()).unwrap();
    assert_eq!(plain.grid.t_end, Some(10000.0));
}

/// `--check` reads the files as a run does: what one refuses the other
/// refuses with the same message.
#[test]
fn check_and_run_refuse_the_same_files() {
    let dir = scratch("coupled-check");
    let good_s = repo("examples/coupled/settlement.toml");
    let good_c = repo("examples/coupled/coupling.toml");
    let ok = slipplane(&["coupled", good_s.to_str().unwrap(), good_c.to_str().unwrap(), "--check"]);
    assert!(ok.status.success());
    let out = String::from_utf8_lossy(&ok.stdout);
    assert!(out.contains("ok (2 layers, 3 loads, 45 verticals, 7 times, a search of 2210 circles per stage)"), "{out}");

    for (i, (bad, needle)) in bad_couplings().into_iter().enumerate().filter(|(i, _)| *i < 4 || *i >= 19) {
        let path = dir.join(format!("bad{i}.toml"));
        std::fs::write(&path, bad).unwrap();
        let check = slipplane(&["coupled", good_s.to_str().unwrap(), path.to_str().unwrap(), "--check"]);
        let run = slipplane(&["coupled", good_s.to_str().unwrap(), path.to_str().unwrap(), "--no-files"]);
        assert!(!check.status.success() && !run.status.success());
        assert_eq!(check.stderr, run.stderr);
        let err = String::from_utf8_lossy(&check.stderr);
        assert!(err.starts_with("error: ") && err.contains(needle), "{err}");
    }
    let missing = slipplane(&["coupled", "no-such-file.toml", good_c.to_str().unwrap(), "--check"]);
    assert!(!missing.status.success() && String::from_utf8_lossy(&missing.stderr).contains("no-such-file.toml"));
    assert!(matches!(CoupledCase::load(Path::new("no-such-file.toml"), &good_c), Err(CliError::Io { .. })));
}

/// Uplift-Van with a load and a sheet pile wall in a coupled run, from
/// the coupling file to the files of a stage.
#[test]
fn the_other_methods_loads_and_forbidden_lines_from_the_file() {
    let text = coupling();
    let start = text.find("[search]").unwrap();
    let end = text.find("# The search above").unwrap();
    let with = format!(
        "{}[uplift_van_search]\nleft = {{ x = [2.0, 12.0], y = [4.0, 14.0] }}\nright = {{ x = [6.0, 16.0], y = [4.0, 14.0] }}\n\
         tangent = [-9.0, -2.0]\nseed = 1\npopulation = 16\ngenerations = 12\n\n\
         [[load]]\nx_start = -2.0\nx_end = 2.0\nq = 13.0\nspread = 30.0\nconsolidation = {{ peat = 0.0, clay = 0.0 }}\n\n\
         [[line_load]]\nx = 0.0\nforce = 20.0\n\n[[forbidden_line]]\npoints = [[20.0, 0.5], [20.0, -3.0]]\n{}",
        &text[..start],
        &text[end..]
    )
    .replace("max_slice_width = 0.5", "max_slice_width = 0.5\nmethod = \"uplift_van\"")
    .replace("# times = [60.0, 400.0]", "times = [400.0]");
    let case = CoupledCase::from_toml(&settlement(), &with).unwrap();
    assert_eq!(case.method, slipplane_cli::Method::UpliftVan);
    assert_eq!((case.extras.uniform.len(), case.extras.line.len(), case.extras.forbidden.len()), (1, 1, 1));
    let res = case.run().unwrap();
    let last = res.stages.last().unwrap();
    assert!(last.fs().unwrap() > 0.8 && last.fs().unwrap() < 1.6, "{:?}", last.fs());
    // the line load stands on the settled crest
    let line = &last.model.loads.line[0];
    assert!((line.y - last.model.geometry.surface_y(0.0).unwrap()).abs() < 1e-12 && line.y < 5.6);

    let summary = slipplane_cli::coupled::summary(&case, &res);
    assert!(summary.contains("Uplift-Van, search") && summary.contains("slip plane, from x to x"), "{summary}");
    let dir = scratch("coupled-uplift");
    slipplane_cli::coupled::write_all(&dir, &case, &res).unwrap();
    let stage = dir.join(format!("stage_{}", res.stages.len() - 1));
    let result = std::fs::read_to_string(stage.join("result.csv")).unwrap();
    assert!(result.lines().nth(1).unwrap().starts_with("uplift_van,"));
    let loads = std::fs::read_to_string(stage.join("loads.csv")).unwrap();
    assert_eq!(loads.lines().count(), 4, "{loads}");
    assert!(loads.contains("uniform,-2,") && loads.contains("line,0,") && loads.contains("forbidden,20,0.5,20,-3"));
    assert!(stage.join("strength_routes.csv").exists() && stage.join("plane.csv").exists());
    let stages = std::fs::read_to_string(dir.join("stages.csv")).unwrap();
    // no circle in the table of another method than Bishop
    assert!(stages.lines().last().unwrap().contains(",,,,"), "{stages}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Ballina trial embankment (`validation/ballina`): it did not fail, so
/// the factor of safety stays above 1 through construction, also with
/// the strength of triaxial extension for all of the clay. The lowest
/// value is at the end of filling, day 59, and it rises afterwards.
#[test]
fn ballina_stays_stable_through_construction() {
    let settlement = text("validation/ballina/settlement.toml");
    let coupling = text("validation/ballina/coupling.toml");
    let res = CoupledCase::from_toml(&settlement, &coupling).unwrap().run().unwrap();
    let fs: Vec<(f64, f64)> = res.stages.iter().map(|s| (s.t, s.fs().unwrap())).collect();
    let lowest = fs.iter().cloned().fold((0.0, f64::INFINITY), |a, b| if b.1 < a.1 { b } else { a });
    assert_eq!(lowest.0, 59.0);
    assert!((lowest.1 - 1.763).abs() < 2e-3, "{lowest:?}");
    let after: Vec<f64> = fs.iter().filter(|(t, _)| *t >= 59.0).map(|(_, f)| *f).collect();
    assert!(after.windows(2).all(|w| w[1] > w[0]), "{after:?}");
    // the extension strength, 0.235 of the yield stress, at the end of filling only
    assert!(coupling.contains("s = 0.28"));
    let low = coupling.replace("s = 0.28", "s = 0.235");
    let short = settlement[..settlement.find("times = [").unwrap()].to_string() + "times = [59.5]\n";
    let res = CoupledCase::from_toml(&short, &low).unwrap().run().unwrap();
    let end = res.stages.iter().find(|s| s.t == 59.0).unwrap().fs().unwrap();
    assert!((end - 1.542).abs() < 2e-3 && end > 1.0, "{end}");
}

/// The staged construction example (`examples/staged-construction`,
/// `docs/examples/staged-construction.md`): a working platform, drains
/// installed from it at day 30, and three lifts. With its waiting periods
/// the factor of safety is lowest when a lift is complete and stays above
/// 1.1; the same three lifts without waiting come below 1.
#[test]
fn staged_construction_example_holds_its_numbers() {
    let settlement = text("examples/staged-construction/settlement.toml");
    let coupling = text("examples/staged-construction/coupling.toml");
    assert!(settlement.contains("t_install = 30.0"));
    let res = CoupledCase::from_toml(&settlement, &coupling).unwrap().run().unwrap();
    let at = |t: f64| res.stages.iter().find(|s| s.t == t).unwrap().fs().unwrap();
    for (t, fs) in
        [(10.0, 1.537), (70.0, 1.105), (189.0, 1.494), (220.0, 1.182), (339.0, 1.361), (370.0, 1.209), (10000.0, 1.349)]
    {
        assert!((at(t) - fs).abs() < 2e-3, "t = {t}: {} against {fs}", at(t));
    }
    let lowest = res.stages.iter().map(|s| s.fs().unwrap()).fold(f64::INFINITY, f64::min);
    assert!((lowest - 1.105).abs() < 2e-3, "{lowest}");
    // without waiting: the lifts follow each other, as run.py does
    let mut fast = settlement.clone();
    for (old, new) in [
        ("time = 190.0\nt_end = 220.0", "time = 70.0\nt_end = 100.0"),
        ("time = 340.0\nt_end = 370.0", "time = 100.0\nt_end = 130.0"),
    ] {
        assert!(fast.contains(old));
        fast = fast.replace(old, new);
    }
    let fast = fast[..fast.find("times = [").unwrap()].to_string() + "times = [400.0]\n";
    let res = CoupledCase::from_toml(&fast, &coupling).unwrap().run().unwrap();
    let end = res.stages.iter().find(|s| s.t == 130.0).unwrap().fs().unwrap();
    assert!((end - 0.985).abs() < 2e-3 && end < 1.0, "{end}");
}

/// The marine reclamation example (`examples/marine-reclamation`,
/// `docs/examples/marine-reclamation.md`): fill sprayed in water on a
/// seabed at -7 m CD, a platform at +1 m CD, drains up to the toe of
/// the final slope, a surcharge and a slope trimmed to 1:3. The fill in
/// water is a load of its submerged weight; the stage draws it at its
/// real height, so the fill reaches the levels the case was made for,
/// and the platform settles less than 0.30 m in the 50 years after
/// trimming.
#[test]
fn marine_reclamation_example_holds_its_numbers() {
    let settlement = text("examples/marine-reclamation/settlement.toml");
    let coupling = text("examples/marine-reclamation/coupling.toml");
    assert!(settlement.contains("x_max = 30.0") && settlement.contains("t_install = 75.0"));
    // the fill is given as levels, which isotache1d fits to the settlement
    assert_eq!(settlement.matches("\nlevel = ").count(), 4);
    let res = CoupledCase::from_toml(&settlement, &coupling).unwrap().run().unwrap();
    let stage = |t: f64| res.stages.iter().rfind(|s| s.t == t).unwrap();
    for (t, fs) in [(34.0, 1.213), (75.0, 1.221), (186.0, 1.186), (485.0, 1.264), (506.0, 1.544), (18756.0, 1.562)] {
        let got = stage(t).fs().unwrap();
        assert!((got - fs).abs() < 2e-3, "t = {t}: {got} against {fs}");
    }
    let lowest = res.stages.iter().map(|s| s.fs().unwrap()).fold(f64::INFINITY, f64::min);
    assert!((lowest - 1.186).abs() < 2e-3, "{lowest}");
    // the levels behind the crest: -1.5 m CD when spraying stops, +1 at
    // the end of the platform, +4.5 before trimming, +3 after 50 years
    let top = |t: f64| stage(t).model.geometry.surface_y(-30.0).unwrap();
    for (t, level) in [(34.0, -1.5), (68.0, 1.0), (485.0, 4.5), (18756.0, 3.0)] {
        assert!((top(t) - level).abs() < 0.02, "t = {t}: {} against {level}", top(t));
    }
    let residual = top(506.0) - top(18756.0);
    assert!(residual > 0.15 && residual < 0.30, "{residual}");
}
