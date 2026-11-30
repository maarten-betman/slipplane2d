//! Stages, loads and constraints in the case file: the staged example,
//! its files, one entry per rule, and `check` against `run`.

use slipplane2d::Error;
use slipplane_cli::{output, Answer, Case, CliError};
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path)
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("slipplane-stages-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn slipplane(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_slipplane")).args(args).output().unwrap()
}

fn example() -> String {
    std::fs::read_to_string(repo("examples/stages.toml")).unwrap()
}

#[test]
fn staged_example_reproduces_its_regression_values() {
    let stages = Case::stages_from_toml(&example()).unwrap();
    let names: Vec<&str> = stages.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["before", "lift 1 placed", "lift 1 consolidated", "lift 2 placed", "lift 2 consolidated", "traffic"]);
    let answers = output::solve_stages(&stages).unwrap();
    let fs: Vec<f64> = answers.iter().map(|a| a.as_ref().unwrap().fs()).collect();
    assert!(fs[0] > 10.0, "nearly level ground: {}", fs[0]);
    for (got, want) in fs[1..].iter().zip([1.064, 1.559, 1.000, 1.165, 1.004]) {
        assert!((got - want).abs() < 2e-3, "{fs:?}");
    }
    // placing a lift lowers the factor of safety, consolidation raises it,
    // and a load that the soft soil does not consolidate under lowers it
    assert!(fs[2] > fs[1] && fs[3] < fs[2] && fs[4] > fs[3] && fs[5] < fs[4]);
}

#[test]
fn a_stage_starts_as_a_copy_of_the_one_before() {
    let stages = Case::stages_from_toml(&example()).unwrap();
    let polygons: Vec<usize> = stages.iter().map(|s| s.geometry.polygons().len()).collect();
    assert_eq!(polygons, [3, 4, 4, 5, 5, 5]);
    let degrees: Vec<usize> = stages.iter().map(|s| s.loads.consolidation.len()).collect();
    assert_eq!(degrees, [0, 2, 0, 2, 0, 0]);
    assert!(stages.iter().all(|s| s.water.is_some()));
    // the state belongs to the first stage; the others have its history
    let state: Vec<bool> = stages.iter().map(|s| s.state.is_some()).collect();
    assert_eq!(state, [true, false, false, false, false, false]);
    let history: Vec<usize> = stages.iter().map(|s| s.history.len()).collect();
    assert_eq!(history, [0, 1, 2, 3, 4, 5]);
    // the load of the last stage, with its degrees by soil index (peat 2, clay 3)
    let load = &stages[5].loads.uniform[0];
    assert_eq!((load.x_start, load.x_end, load.q, load.spread), (-2.5, 2.5, 13.0, 30.0));
    assert_eq!(load.consolidation, [(3, 0.0), (2, 0.0)]);
    assert!(stages[4].loads.uniform.is_empty());

    // In the last stage the clay below the crest remembers the stress of
    // "lift 2 consolidated": its yield stress is that stress, and the
    // traffic load is all pore pressure, so the effective stress is the same.
    let Answer::Bishop(outcome) = stages[5].solve().unwrap() else { panic!("not Bishop") };
    let mut checked = 0;
    for s in outcome.best.slices.iter().filter(|s| s.strength.sigma_y.is_some() && s.slice.x_mid.abs() < 2.0) {
        let before = stages[5].history[4].effective_stress(s.slice.x_mid, s.slice.base_mid).unwrap().unwrap();
        assert!((s.strength.sigma_y.unwrap() - before).abs() < 1e-9 && (s.strength.sigma_v_eff - before).abs() < 1e-9);
        checked += 1;
    }
    assert!(checked > 0);
    // Away from the embankment nothing was ever added: the POP of the
    // first stage is still there.
    let far = outcome.best.slices.iter().rfind(|s| s.strength.sigma_y.is_some() && s.slice.x_mid > 12.0).unwrap();
    assert!((far.strength.sigma_y.unwrap() - far.strength.sigma_v_eff - 10.0).abs() < 1e-9);

    // a file with stages is not one case
    match Case::from_toml(&example()) {
        Err(CliError::Model(Error::InvalidInput(msg))) => assert!(msg.contains("6 stages"), "{msg}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_run_with_stages_writes_a_directory_per_stage() {
    let dir = scratch("files");
    let run = slipplane(&["run", repo("examples/stages.toml").to_str().unwrap(), "-o", dir.to_str().unwrap()]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let text = String::from_utf8_lossy(&run.stdout).into_owned();
    assert!(text.contains("stage 2: lift 1 placed") && text.contains("    6  traffic                     1.004"), "{text}");
    let stages = std::fs::read_to_string(dir.join("stages.csv")).unwrap();
    let rows: Vec<&str> = stages.lines().collect();
    assert_eq!(rows[0], "stage,name,directory,factor_of_safety,direction,reason");
    assert_eq!(rows.len(), 7);
    assert!(rows[4].starts_with("4,lift 2 placed,4_lift_2_placed,") && rows[4].ends_with(",right,"));
    for (i, name) in ["1_before", "2_lift_1_placed", "3_lift_1_consolidated", "4_lift_2_placed", "5_lift_2_consolidated", "6_traffic"].iter().enumerate() {
        let sub = dir.join(name);
        for file in ["result.csv", "slices.csv", "overview.csv", "polygons.csv", "surface.csv", "lines.csv"] {
            assert!(sub.join(file).exists(), "{name}/{file}");
        }
        assert_eq!(sub.join("loads.csv").exists(), i == 5, "{name}");
    }
    let loads = std::fs::read_to_string(dir.join("6_traffic/loads.csv")).unwrap();
    assert_eq!(loads, "kind,x1,y1,x2,y2,magnitude,angle_deg,spread_deg\nuniform,-2.5,3,2.5,3,13,0,30\n");
    let check = slipplane(&["check", repo("examples/stages.toml").to_str().unwrap()]);
    assert!(String::from_utf8_lossy(&check.stdout).contains("6 stages"));
    let _ = std::fs::remove_dir_all(dir);
}

/// Level clay with a block of fill on it and one circle.
const BASE: &str = r#"
[[soil]]
name = "clay"
gamma_unsat = 16.0
gamma_sat = 16.0
strength = { model = "su", su = 15.0 }

[[soil]]
name = "fill"
gamma_unsat = 18.0
gamma_sat = 18.0
strength = { model = "mohr_coulomb", c = 0.0, phi = 30.0 }

[[polygon]]
soil = "clay"
points = [[0.0, -10.0], [40.0, -10.0], [40.0, 0.0], [0.0, 0.0]]

[[polygon]]
soil = "fill"
points = [[20.0, 0.0], [40.0, 0.0], [40.0, 3.0], [26.0, 3.0]]

[water]
phreatic_level = -1.0

[circle]
xc = 18.0
yc = 8.0
r = 13.0
"#;

#[test]
fn a_stage_without_a_slip_plane_is_reported_not_refused() {
    // In the first stage there is no fill: nothing drives the circle.
    let text = format!(
        "{BASE}\n[[stage]]\nname = \"ground\"\npolygon = [{{ soil = \"clay\", points = [[0.0, -10.0], [40.0, -10.0], [40.0, 0.0], [0.0, 0.0]] }}]\n\
         [[stage]]\nname = \"fill\"\npolygon = [{{ soil = \"clay\", points = [[0.0, -10.0], [40.0, -10.0], [40.0, 0.0], [0.0, 0.0]] }}, \
         {{ soil = \"fill\", points = [[20.0, 0.0], [40.0, 0.0], [40.0, 3.0], [26.0, 3.0]] }}]\n"
    );
    let dir = scratch("no-result");
    let path = dir.join("case.toml");
    std::fs::write(&path, &text).unwrap();
    let out = dir.join("out");
    let run = slipplane(&["run", path.to_str().unwrap(), "-o", out.to_str().unwrap()]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let printed = String::from_utf8_lossy(&run.stdout).into_owned();
    assert!(printed.contains("no result: slip plane rejected: there is no driving moment"), "{printed}");
    let stages = std::fs::read_to_string(out.join("stages.csv")).unwrap();
    assert!(stages.contains("1,ground,1_ground,,,slip plane rejected: there is no driving moment"), "{stages}");
    assert!(out.join("1_ground/polygons.csv").exists() && !out.join("1_ground/result.csv").exists());
    assert!(out.join("2_fill/result.csv").exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn loads_and_constraints_reach_the_model() {
    let fs = |extra: &str| Case::from_toml(&format!("{BASE}{extra}")).unwrap().solve().map(|a| a.fs());
    let free = fs("").unwrap();
    // A load on the fill lowers the factor of safety. The moment does not
    // depend on the spread; the stress in the drained fill at the entry
    // does, a little. The clay has no friction, so its degree of
    // consolidation changes nothing.
    let loaded = fs("\n[[load]]\nx_start = 26.0\nx_end = 30.0\nq = 20.0\n").unwrap();
    let spread = fs("\n[[load]]\nx_start = 26.0\nx_end = 30.0\nq = 20.0\nspread = 30.0\nconsolidation = { clay = 0.0 }\n").unwrap();
    assert!(loaded < 0.97 * free && spread != loaded && (spread - loaded).abs() < 0.03 * loaded, "{free} {loaded} {spread}");
    let drained = fs("\n[[load]]\nx_start = 26.0\nx_end = 30.0\nq = 20.0\nspread = 30.0\n").unwrap();
    assert_eq!(drained, spread);
    // A line load of the same size in the middle of that load is the same
    // moment. Without spread it adds no stress at a slice base, so the
    // fill gains no strength from it: a little lower.
    let line = fs("\n[[line_load]]\nx = 28.0\ny = 3.0\nforce = 80.0\n").unwrap();
    assert!(line < loaded && line > 0.92 * loaded, "{line} against {loaded}");
    let rejected = |extra: &str| match fs(extra) {
        Err(CliError::Model(Error::Rejected(why))) => why.to_string(),
        other => panic!("expected a rejected slip plane, got {other:?}"),
    };
    assert!(rejected("\n[[forbidden_line]]\npoints = [[15.0, 0.0], [15.0, -8.0]]\n").contains("forbidden line"));
    assert_eq!(fs("\n[[forbidden_line]]\npoints = [[15.0, 0.0], [15.0, -2.0]]\n").unwrap(), free);
    // the body slides to the left: the entry point is its right end, near x = 30
    assert!(rejected("\n[settings]\nentry_zone = [20.0, 25.0]\n").contains("outside the zone"));
    assert_eq!(fs("\n[settings]\nentry_zone = [28.0, 32.0]\nexit_zone = [5.0, 10.0]\n").unwrap(), free);
}

fn message(text: &str) -> String {
    match Case::stages_from_toml(text) {
        Err(CliError::Model(Error::InvalidInput(msg))) => msg,
        Err(CliError::Parse(msg)) => format!("parse: {msg}"),
        other => panic!("expected a rejected case, got {:?}", other.map(|s| s.len())),
    }
}

/// Every way the new parts of a case file are refused, as (what is added
/// or changed, part of the message).
fn bad_cases() -> Vec<(String, &'static str)> {
    let add = |extra: &str| format!("{BASE}{extra}");
    let stages = example();
    let swap = |from: &str, to: &str| {
        assert!(stages.contains(from), "{from}");
        stages.replace(from, to)
    };
    vec![
        (add("\n[[load]]\nx_start = 30.0\nx_end = 26.0\nq = 20.0\n"), "uniform load 0: it must end right of where it starts"),
        (add("\n[[load]]\nx_start = 30.0\nx_end = 46.0\nq = 20.0\n"), "outside the model"),
        (add("\n[[load]]\nx_start = 26.0\nx_end = 30.0\nq = -2.0\n"), "magnitude must be positive"),
        (add("\n[[load]]\nx_start = 26.0\nx_end = 30.0\nq = 20.0\nspread = 95.0\n"), "spread angle"),
        (add("\n[[load]]\nx_start = 26.0\nx_end = 30.0\n"), "parse: "),
        (add("\n[[load]]\nx_start = 26.0\nx_end = 30.0\nq = 20.0\nwidth = 4.0\n"), "parse: "),
        (add("\n[[load]]\nx_start = 26.0\nx_end = 30.0\nq = 20.0\nconsolidation = { peat = 50.0 }\n"), "uniform load 0: consolidation: there is no soil 'peat'"),
        (add("\n[[load]]\nx_start = 26.0\nx_end = 30.0\nq = 20.0\nconsolidation = { clay = 150.0 }\n"), "between 0 and 100"),
        (add("\n[[line_load]]\nx = 28.0\ny = 5.0\nforce = 80.0\n"), "not on the surface or in the soil"),
        (add("\n[[line_load]]\nx = 28.0\ny = 3.0\nforce = 0.0\n"), "magnitude must be positive"),
        (add("\n[[line_load]]\nx = 28.0\ny = 3.0\nforce = 80.0\nangle = 90.0\n"), "angle with the vertical"),
        (add("\n[[line_load]]\nx = 28.0\ny = 3.0\nforce = 80.0\nconsolidation = { silt = 1.0 }\n"), "line load 0: consolidation: there is no soil 'silt'"),
        (add("\n[[consolidation]]\nload = \"fill\"\nsoil = \"loam\"\ndegree = 50.0\n"), "consolidation 0: there is no soil 'loam'"),
        (add("\n[[consolidation]]\nload = \"fill\"\nsoil = \"clay\"\ndegree = -5.0\n"), "between 0 and 100"),
        (add("\n[[consolidation]]\nload = \"fill\"\nsoil = \"clay\"\ndegree = 5.0\n[[consolidation]]\nload = \"fill\"\nsoil = \"clay\"\ndegree = 6.0\n"), "given twice"),
        (
            format!("{}\n[[consolidation]]\nload = \"fill\"\nsoil = \"clay\"\ndegree = 50.0\n", BASE.replace("[water]\nphreatic_level = -1.0\n", "")),
            "degrees of consolidation are given but no water",
        ),
        (add("\n[[forbidden_line]]\npoints = [[15.0, 0.0]]\n"), "forbidden line: a line needs at least 2 points"),
        (add("\n[[forbidden_line]]\npoints = [[15.0, 0.0], [15.0, 0.0]]\n"), "same place"),
        (add("\n[settings]\nentry_zone = [25.0, 20.0]\n"), "the entry zone must run from a lower to a higher x"),
        (add("\n[settings]\nexit_zone = [25.0]\n"), "parse: "),
        (add("\n[settings]\nmin_base_angle = 120.0\n"), "constraints of Spencer"),
        (add("\n[settings]\nmin_thrust_inside = 0.8\n"), "constraints of Spencer"),
        (add("\n[settings]\nmethod = \"spencer\"\nmin_base_angle = 200.0\n"), "from 0 to 180 degrees"),
        (add("\n[settings]\nmethod = \"spencer\"\nmin_thrust_inside = 80.0\n"), "from 0 to 1"),
        (swap("name = \"lift 1 consolidated\"", "name = \"lift 1 placed\""), "two stages are named 'lift 1 placed'"),
        (swap("name = \"traffic\"", "name = \"traffic/day\""), "has a slash"),
        (swap("name = \"traffic\"", "name = \"traffic\"\ngrid = 1"), "parse: "),
        (swap("q = 13.0", "q = 0.0"), "stage 'traffic': uniform load 0: the magnitude must be positive"),
        (swap("{ load = \"lift 2\", soil = \"peat\", degree = 50.0 }", "{ load = \"lift 3\", soil = \"peat\", degree = 50.0 }"), "stage 'lift 2 placed': consolidation 0: there is no soil 'lift 3'"),
        (swap("[[-7.0, 1.5], [7.0, 1.5], [4.0, 3.0], [-4.0, 3.0]]", "[[-7.0, 1.0], [7.0, 1.0], [4.0, 3.0], [-4.0, 3.0]]"), "stage 'lift 2 placed': "),
    ]
}

#[test]
fn every_rule_of_loads_stages_and_constraints() {
    assert!(Case::from_toml(BASE).is_ok());
    for (text, part) in bad_cases() {
        let msg = message(&text);
        assert!(msg.contains(part), "expected '{part}' in: {msg}");
    }
    // the Spencer constraints are fine with Spencer
    let spencer = format!("{BASE}\n[settings]\nmethod = \"spencer\"\nmin_base_angle = 120.0\nmin_thrust_inside = 0.5\n");
    let case = Case::from_toml(&spencer).unwrap();
    assert_eq!((case.settings.min_base_angle, case.settings.min_thrust_inside), (120.0, 0.5));
}

#[test]
fn check_and_run_reject_the_same_files() {
    let dir = scratch("check");
    let mut cases = bad_cases();
    cases.push((BASE.to_string(), ""));
    for (i, (text, _)) in cases.iter().enumerate() {
        let path = dir.join(format!("case{i}.toml"));
        std::fs::write(&path, text).unwrap();
        let check = slipplane(&["check", path.to_str().unwrap()]);
        let run = slipplane(&["run", path.to_str().unwrap(), "--no-files"]);
        assert_eq!(check.status.success(), run.status.success(), "case {i}:\n{text}");
        assert_eq!(String::from_utf8_lossy(&check.stderr), String::from_utf8_lossy(&run.stderr), "case {i}");
        assert_eq!(check.status.success(), i == cases.len() - 1, "case {i}");
    }
    let _ = std::fs::remove_dir_all(dir);
}
