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
    assert!(res.stages.iter().all(|s| !s.search.as_ref().unwrap().on_edge()));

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
    assert_eq!(routes.lines().count(), 1 + res.stages[3].search.as_ref().unwrap().best.slices.len());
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
    let missing = coupling().replace("[[soil]]\nname = \"clay\"\nstrength = { model = \"shansep\", s = 0.25, m = 0.80 }\n", "");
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

    for (i, (bad, needle)) in bad_couplings().into_iter().enumerate().take(4) {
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
