//! The case file end to end: the example, the validation cases, the
//! output files, and `check` against `run`.

use slipplane2d::Error;
use slipplane_cli::{output, Case, CliError, Task};
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path)
}

/// A fresh, empty directory under the system temp directory.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("slipplane-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn slipplane(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_slipplane")).args(args).output().unwrap()
}

#[test]
fn example_reproduces_its_regression_value() {
    let case = Case::load(&repo("examples/embankment.toml")).unwrap();
    let outcome = case.run().unwrap();
    assert!((outcome.best.fs - 1.287).abs() < 1e-3, "F = {}", outcome.best.fs);
    let c = outcome.best.circle;
    assert_eq!((c.xc, c.yc, c.r), (9.0, 5.5, 10.5));
    let search = outcome.search.unwrap();
    assert!(!search.on_edge());
    assert_eq!(search.trials.len(), 33 * 25 * 15);
}

#[test]
fn the_example_needs_its_minimum_depth() {
    // without it the search ends on a sliver of the sand slope, with the
    // factor of safety of an infinite slope: tan(phi) / tan(beta)
    let text = std::fs::read_to_string(repo("examples/embankment.toml")).unwrap();
    let case = Case::from_toml(&text.replace("min_depth = 2.0", "min_depth = 0.0")).unwrap();
    let outcome = case.run().unwrap();
    let infinite_slope = 32.5f64.to_radians().tan() / 0.5;
    assert!((outcome.best.fs / infinite_slope - 1.0).abs() < 2e-3, "{} against {infinite_slope}", outcome.best.fs);
    let highest = outcome.best.slices.iter().map(|s| s.slice.top_mid - s.slice.base_mid).fold(0.0, f64::max);
    assert!(highest < 0.3, "depth {highest}");
}

#[test]
fn acads_cases_against_their_reference_file() {
    let reference = std::fs::read_to_string(repo("validation/acads/reference.csv")).unwrap();
    let mut checked = 0;
    for line in reference.lines().filter(|l| !l.starts_with('#')).skip(1) {
        let cols: Vec<&str> = line.split(',').collect();
        let (lo, hi): (f64, f64) = (cols[4].parse().unwrap(), cols[5].parse().unwrap());
        let outcome = Case::load(&repo(&format!("validation/acads/{}.toml", cols[0]))).unwrap().run().unwrap();
        assert!(outcome.best.fs > lo && outcome.best.fs < hi, "{}: F = {}, accepted {lo} to {hi}", cols[0], outcome.best.fs);
        checked += 1;
    }
    assert_eq!(checked, 2);
}

#[test]
fn run_writes_its_files() {
    let dir = scratch("files");
    let example = repo("examples/embankment.toml");
    let out = slipplane(&["run", example.to_str().unwrap(), "-o", dir.to_str().unwrap()]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("factor of safety  1.287") && text.contains("slides to the right"), "{text}");
    assert!(text.contains("6 files written"));

    let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
    let result: Vec<String> = read("result.csv").lines().map(String::from).collect();
    assert_eq!(result.len(), 2);
    let header: Vec<&str> = result[0].split(',').collect();
    let values: Vec<&str> = result[1].split(',').collect();
    assert_eq!(header.len(), values.len());
    let get = |name: &str| values[header.iter().position(|h| *h == name).unwrap()];
    assert!((get("factor_of_safety").parse::<f64>().unwrap() - 1.287).abs() < 1e-3);
    assert_eq!((get("method"), get("direction"), get("circles")), ("bishop", "right", "12375"));

    // one line per slice, one per circle, all with as many fields as the header
    for (name, lines) in [("slices.csv", get("slices").parse::<usize>().unwrap()), ("overview.csv", 12375)] {
        let text = read(name);
        let fields = text.lines().next().unwrap().split(',').count();
        assert_eq!(text.lines().count(), lines + 1, "{name}");
        assert!(text.lines().all(|l| l.split(',').count() == fields), "{name}");
    }
    // the weight of the slices is in the file as the model has it
    let case = Case::load(&example).unwrap();
    let outcome = case.run().unwrap();
    assert_eq!(output::slices_csv(&case, &outcome), read("slices.csv"));
    assert!(read("polygons.csv").lines().count() > 12 && read("surface.csv").lines().count() == 7);
    assert!(read("lines.csv").starts_with("line,x,y\nphreatic,-40,-0.5\n"));

    // --no-files writes nothing
    let none = scratch("none");
    let out = slipplane(&["run", example.to_str().unwrap(), "-o", none.join("out").to_str().unwrap(), "--no-files"]);
    assert!(out.status.success() && !none.join("out").exists());
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(none);
}

/// A small valid case: an undrained slope with water and one circle.
const BASE: &str = r#"
[[soil]]
name = "clay"
gamma_unsat = 15.0
gamma_sat = 17.0
strength = { model = "su", su = 20.0 }

[[polygon]]
soil = "clay"
points = [[0.0, 0.0], [40.0, 0.0], [40.0, 10.0], [25.0, 10.0], [15.0, 5.0], [0.0, 5.0]]

[water]
phreatic_level = 4.0

[settings]
max_slice_width = 0.5

[circle]
xc = 17.0
yc = 16.0
r = 12.0
"#;

fn message(text: &str) -> String {
    match Case::from_toml(text) {
        Err(CliError::Model(Error::InvalidInput(msg))) => msg,
        Err(CliError::Parse(msg)) => format!("parse: {msg}"),
        other => panic!("expected a rejected case, got {other:?}"),
    }
}

/// Every way a case file is refused, as (what is changed, part of the message).
fn bad_cases() -> Vec<(String, &'static str)> {
    let swap = |from: &str, to: &str| {
        assert!(BASE.contains(from), "{from}");
        BASE.replace(from, to)
    };
    let search = "[search]\nxc = { min = 10.0, max = 20.0, n = 3 }\nyc = 16.0\ntangent = { min = 2.0, max = 4.0, n = 3 }\n";
    let circle = "[circle]\nxc = 17.0\nyc = 16.0\nr = 12.0\n";
    vec![
        // the schema
        (swap("gamma_sat = 17.0", "gamma_sat = 17.0\ncolour = \"brown\""), "parse: "),
        (swap("su = 20.0 }", "su = 20.0, phi = 3.0 }"), "parse: "),
        (swap("model = \"su\"", "model = \"cam_clay\""), "parse: "),
        (swap("max_slice_width = 0.5", "method = \"spencer\""), "parse: "),
        (swap("gamma_unsat = 15.0\n", ""), "parse: "),
        // names and the pieces that belong together
        (swap("[[polygon]]\nsoil = \"clay\"", "[[polygon]]\nsoil = \"peat\""), "polygon 0: there is no soil 'peat'"),
        (format!("surface = [[0.0, 5.0], [40.0, 5.0]]\n{BASE}"), "a surface is given but no layers"),
        (format!("{BASE}\n[[layer]]\nsoil = \"clay\"\nbase = [[0.0, -5.0], [40.0, -5.0]]\n"), "layers are given but no surface"),
        (format!("surface = [[0.0, 0.0], [40.0, 0.0]]\n{BASE}\n[[layer]]\nsoil = \"sand\"\nbase = [[0.0, -5.0], [40.0, -5.0]]\n"), "layer 0: there is no soil 'sand'"),
        (BASE[..BASE.find("[[polygon]]").unwrap()].to_string() + &BASE[BASE.find("[water]").unwrap()..], "the case has no geometry"),
        (swap("phreatic_level = 4.0", "phreatic_level = 4.0\nphreatic = [[0.0, 4.0], [40.0, 4.0]]"), "give either phreatic (a line) or phreatic_level"),
        (swap("phreatic_level = 4.0", "suction = true"), "give either phreatic (a line) or phreatic_level"),
        (swap(circle, ""), "give either [circle], one slip circle, or [search]"),
        (format!("{BASE}\n{search}"), "give either [circle], one slip circle, or [search]"),
        // water lines must span the model: a run could ask for them anywhere
        (swap("phreatic_level = 4.0", "phreatic = [[0.0, 4.0], [30.0, 4.0]]"), "water: phreatic runs from x = 0 to 30, but must span the model"),
        (
            swap("phreatic_level = 4.0", "phreatic_level = 4.0\n[[water.reference_line]]\nline = [[5.0, 2.0], [40.0, 2.0]]\nhead = [[0.0, 6.0], [40.0, 6.0]]"),
            "water: reference line 0 runs from x = 5 to 40, but must span the model",
        ),
        (
            swap("phreatic_level = 4.0", "phreatic_level = 4.0\n[[water.reference_line]]\nline = [[0.0, 2.0], [40.0, 2.0]]\nhead = [[0.0, 6.0], [20.0, 6.0]]"),
            "water: reference line 0: head runs from x = 0 to 20",
        ),
        (
            swap("phreatic_level = 4.0", "phreatic_level = 4.0\n[[water.reference_line]]\nline = [[0.0, 2.0], [40.0, 2.0]]\nhead_above = [[0.0, 6.0], [40.0, 6.0]]"),
            "give either head, or head_above and head_below",
        ),
        // what the core checks
        (swap("gamma_sat = 17.0", "gamma_sat = -1.0"), "gamma_sat must be positive"),
        (swap("su = 20.0", "su = -20.0"), "su must be zero or more"),
        (swap("[15.0, 5.0], ", "[15.0, 5.0], [15.0, 5.0], "), "are the same point"),
        (swap("phreatic_level = 4.0", "phreatic = [[0.0, 4.0], [0.0, 5.0], [40.0, 4.0]]"), "water: phreatic: x must increase"),
        (swap("max_slice_width = 0.5", "max_slice_width = 0.0"), "maximum slice width must be positive"),
        (swap("max_slice_width = 0.5", "min_depth = -1.0"), "minimum depth must be zero or more"),
        (swap("max_slice_width = 0.5", "min_length = -1.0"), "minimum length must be zero or more"),
        (swap("r = 12.0", "r = 0.0"), "radius must be positive"),
        (swap(circle, &search.replace("n = 3 }\nyc", "n = 0 }\nyc")), "centres in x: the range needs at least one value"),
        (swap(circle, &search.replace("max = 4.0", "max = 1.0")), "tangent lines: the maximum 1 is below the minimum 2"),
        (
            format!("{BASE}\n[state]\nkind = \"ocr\"\n[[state.point]]\nx = 5.0\ny = 2.0\nvalue = 0.5\n"),
            "state point 0: OCR must be 1 or more",
        ),
        (
            format!("{BASE}\n[state]\nkind = \"pop\"\n[[state.point]]\nx = 5.0\ny = 20.0\nvalue = 10.0\n"),
            "state point 0 (5, 20) is not in the soil",
        ),
        (
            format!("{BASE}\n[state]\nkind = \"pop\"\n[[state.line]]\nline = [[0.0, 2.0]]\nvalue = [[0.0, 5.0], [40.0, 5.0]]\n"),
            "state line 0: a polyline needs at least 2 points",
        ),
    ]
}

#[test]
fn every_rule_of_the_case_file() {
    assert!(Case::from_toml(BASE).is_ok());
    for (text, part) in bad_cases() {
        let msg = message(&text);
        assert!(msg.contains(part), "expected '{part}' in: {msg}");
    }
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
        // and with the same message
        assert_eq!(String::from_utf8_lossy(&check.stderr), String::from_utf8_lossy(&run.stderr), "case {i}");
        assert_eq!(check.status.success(), i == cases.len() - 1, "case {i}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_valid_case_without_a_slip_plane_is_not_a_bad_file() {
    // The circle lies above the ground. The file is fine, so `check`
    // accepts it; `run` reports that there is nothing to compute.
    let above = BASE.replace("yc = 16.0", "yc = 40.0");
    let case = Case::from_toml(&above).unwrap();
    assert!(matches!(case.run(), Err(CliError::Model(Error::Rejected(_)))));
    let search = above.replace("[circle]\nxc = 17.0\nyc = 40.0\nr = 12.0", "[search]\nxc = 17.0\nyc = 40.0\ntangent = { min = 20.0, max = 25.0, n = 2 }");
    let case = Case::from_toml(&search).unwrap();
    assert!(matches!(case.task, Task::Search(_)));
    match case.run() {
        Err(CliError::Model(Error::NoSlipPlane(msg))) => assert!(msg.contains("does not pass below the surface"), "{msg}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_parts_of_a_case_reach_the_model() {
    // water, state, both strength models and the layers of the example
    let case = Case::load(&repo("examples/embankment.toml")).unwrap();
    let names: Vec<&str> = case.geometry.soils().iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["fill", "peat", "clay", "sand"]);
    assert_eq!(case.geometry.polygons().len(), 4);
    assert!(case.geometry.soils()[1].strength_above.is_some());
    let water = case.water.as_ref().unwrap();
    assert_eq!((water.level(-40.0).unwrap(), water.level(40.0).unwrap()), (-0.5, -0.5));
    // the clay has a POP of 10 kPa: yield stress = effective stress + 10
    let outcome = case.run().unwrap();
    let in_clay: Vec<_> = outcome.best.slices.iter().filter(|s| case.geometry.soils()[s.slice.soil].name == "clay").collect();
    assert!(in_clay.len() > 5);
    for s in in_clay {
        assert!((s.strength.sigma_y.unwrap() - s.strength.sigma_v_eff - 10.0).abs() < 1e-9);
    }
    // a line for the phreatic level and heads on a reference line
    let text = BASE.replace(
        "phreatic_level = 4.0",
        "phreatic = [[0.0, 4.0], [40.0, 6.0]]\nsuction = true\n[[water.reference_line]]\nline = [[0.0, 2.0], [40.0, 2.0]]\nhead_above = [[0.0, 4.0], [40.0, 6.0]]\nhead_below = [[0.0, 8.0], [40.0, 8.0]]",
    );
    let case = Case::from_toml(&text).unwrap();
    let water = case.water.as_ref().unwrap();
    assert!(water.suction() && water.reference_lines().len() == 1);
    assert_eq!(water.level(20.0).unwrap(), 5.0);
    assert!((water.pressure_from_heads(20.0, 1.0).unwrap() - slipplane2d::GAMMA_W * 7.0).abs() < 1e-12);
}
