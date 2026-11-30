//! The case file end to end: the example, the validation cases, the
//! output files, and `check` against `run`.

use slipplane2d::Error;
use slipplane_cli::{output, Answer, Case, CliError, Method, Task};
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
        let (lo, hi): (f64, f64) = (cols[5].parse().unwrap(), cols[6].parse().unwrap());
        let case = Case::load(&repo(&format!("validation/acads/{}.toml", cols[0]))).unwrap();
        assert_eq!(format!("{:?}", case.method).to_lowercase(), cols[1]);
        let fs = case.solve().unwrap().fs();
        assert!(fs > lo && fs < hi, "{}: F = {fs}, accepted {lo} to {hi}", cols[0]);
        checked += 1;
    }
    assert_eq!(checked, 4);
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
        (swap("max_slice_width = 0.5", "method = \"janbu\""), "parse: "),
        (swap("gamma_unsat = 15.0\n", ""), "parse: "),
        // names and the pieces that belong together
        (swap("[[polygon]]\nsoil = \"clay\"", "[[polygon]]\nsoil = \"peat\""), "polygon 0: there is no soil 'peat'"),
        (format!("surface = [[0.0, 5.0], [40.0, 5.0]]\n{BASE}"), "a surface is given but no layers"),
        (format!("{BASE}\n[[layer]]\nsoil = \"clay\"\nbase = [[0.0, -5.0], [40.0, -5.0]]\n"), "layers are given but no surface"),
        (format!("surface = [[0.0, 0.0], [40.0, 0.0]]\n{BASE}\n[[layer]]\nsoil = \"sand\"\nbase = [[0.0, -5.0], [40.0, -5.0]]\n"), "layer 0: there is no soil 'sand'"),
        (BASE[..BASE.find("[[polygon]]").unwrap()].to_string() + &BASE[BASE.find("[water]").unwrap()..], "the case has no geometry"),
        (swap("phreatic_level = 4.0", "phreatic_level = 4.0\nphreatic = [[0.0, 4.0], [40.0, 4.0]]"), "give either phreatic (a line) or phreatic_level"),
        (swap("phreatic_level = 4.0", "suction = true"), "give either phreatic (a line) or phreatic_level"),
        (swap(circle, ""), "give one of [circle]"),
        (format!("{BASE}\n{search}"), "give one of [circle]"),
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
        // a state line with a jump, and a state point with a kind of its own
        (
            format!("{BASE}\n[state]\nkind = \"pop\"\n[[state.line]]\nline = [[0.0, 2.0], [40.0, 2.0]]\nvalue = [[0.0, 5.0], [40.0, 5.0]]\nvalue_below = [[0.0, -1.0], [40.0, -1.0]]\n"),
            "state line 0: POP must be zero or more",
        ),
        (
            format!("{BASE}\n[state]\nkind = \"pop\"\n[[state.line]]\nline = [[0.0, 2.0], [40.0, 2.0]]\nvalue = [[0.0, 5.0], [40.0, 5.0]]\nvalue_below = [[0.0, 1.0]]\n"),
            "state line 0: value_below: a polyline needs at least 2 points",
        ),
        (format!("{BASE}\n[state]\nkind = \"pop\"\n[[state.point]]\nx = 5.0\ny = 2.0\nvalue = 2.0\nkind = \"age\"\n"), "parse: "),
        (
            format!("{BASE}\n[state]\nkind = \"pop\"\n[[state.point]]\nx = 5.0\ny = 2.0\nvalue = 0.5\nkind = \"ocr\"\n"),
            "state point 0: OCR must be 1 or more",
        ),
        (
            format!("{BASE}\n[state]\nkind = \"pop\"\n[[state.point]]\nx = 5.0\ny = 2.0\nvalue = 10.0\nat_point = true\n"),
            "state point 0: at_point is for a point of kind \"yield_stress\"",
        ),
        (
            format!("{BASE}\n[state]\nkind = \"yield_stress\"\n[[state.point]]\nx = 5.0\ny = 2.0\nvalue = -4.0\nat_point = true\n"),
            "state point 0: the yield stress must be positive",
        ),
        (
            format!("{BASE}\n[state]\nkind = \"yield_stress\"\n[[state.point]]\nx = 5.0\ny = 20.0\nvalue = 40.0\nat_point = true\n"),
            "state point 0 (5, 20) is not in the soil",
        ),
        (format!("{BASE}\n[state]\nkind = \"pop\"\nextend = 1\n"), "parse: "),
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
    cases.extend(bad_spencer_cases());
    cases.extend(bad_uplift_van_cases());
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

/// A yield stress that holds at its state point: the polygon gets the POP
/// that gives it there, by hand. The point lies 8 m below the surface and
/// 2 m below the water: 15 * 6 + (17 - 9.81) * 2 = 104.38 kPa.
#[test]
fn a_yield_stress_at_a_point_is_a_pop_for_its_polygon() {
    let shansep = BASE.replace("{ model = \"su\", su = 20.0 }", "{ model = \"shansep\", s = 0.25, m = 0.8 }");
    let state = |value: f64, at_point: bool| {
        format!("{shansep}\n[state]\nkind = \"yield_stress\"\n[[state.point]]\nx = 30.0\ny = 2.0\nvalue = {value:?}\nat_point = {at_point}\n")
    };
    let stress = 15.0 * 6.0 + (17.0 - slipplane2d::GAMMA_W) * 2.0;
    let differences = |text: &str| -> Vec<(f64, f64)> {
        let outcome = Case::from_toml(text).unwrap().run().unwrap();
        assert!(outcome.best.slices.len() > 20);
        outcome.best.slices.iter().map(|s| (s.strength.sigma_y.unwrap(), s.strength.sigma_v_eff.max(0.0))).collect()
    };
    for (y, sv) in differences(&state(130.0, true)) {
        assert!((y - sv - (130.0 - stress)).abs() < 1e-9, "{y} {sv}");
    }
    // a yield stress below the stress at the point: normally consolidated
    for (y, sv) in differences(&state(80.0, true)) {
        assert!((y - sv).abs() < 1e-9, "{y} {sv}");
    }
    // without `at_point` the value is the yield stress in the whole polygon
    for (y, sv) in differences(&state(130.0, false)) {
        assert!((y - sv.max(130.0)).abs() < 1e-9, "{y} {sv}");
    }
}

/// Fredlund and Krahn (1977), case 1, by Spencer and by Bishop on the
/// circle of the paper. Published: 2.073 and 2.080 (paper), 2.075 and
/// 2.079 (Slide2). Accepted: within 0.2 % of those.
#[test]
fn fredlund_and_krahn_case_file() {
    let text = std::fs::read_to_string(repo("validation/fredlund-krahn/case1.toml")).unwrap();
    let spencer = Case::from_toml(&text).unwrap();
    assert_eq!(spencer.method, Method::Spencer);
    let fs = spencer.solve().unwrap().fs();
    assert!(fs > 2.073 * 0.998 && fs < 2.075 * 1.002, "Spencer F = {fs}");
    // a Spencer case is not run as Bishop
    assert!(spencer.run().is_err());
    let bishop = Case::from_toml(&text.replace("method = \"spencer\"", "method = \"bishop\"")).unwrap();
    let fs = bishop.run().unwrap().best.fs;
    assert!(fs > 2.079 * 0.998 && fs < 2.080 * 1.002, "Bishop F = {fs}");
}

/// The planned James Bay dyke (Duncan and Wright 2005, as restated in
/// the Slide2 verification manual, problem 75): undrained strength, a
/// search for the circle and for a slip plane of any shape. Published
/// and accepted values are in `validation/james-bay/reference.csv`.
#[test]
fn james_bay_dyke_against_its_reference_file() {
    let reference = std::fs::read_to_string(repo("validation/james-bay/reference.csv")).unwrap();
    let mut n = 0;
    for line in reference.lines().filter(|l| !l.starts_with('#') && !l.starts_with("case,")) {
        let f: Vec<&str> = line.split(',').collect();
        let (lo, hi): (f64, f64) = (f[4].parse().unwrap(), f[5].parse().unwrap());
        let case = Case::load(&repo(&format!("validation/james-bay/{}.toml", f[0]))).unwrap();
        let fs = case.solve().unwrap().fs();
        assert!(fs >= lo && fs <= hi, "{}: {fs} not in {lo} to {hi}", f[0]);
        n += 1;
    }
    assert_eq!(n, 2);
    // on the circle the manual reports: 1.468 by Bishop and 1.464 by Spencer there
    let text = std::fs::read_to_string(repo("validation/james-bay/circular.toml")).unwrap();
    let circle = text[..text.find("[search]").unwrap()].to_string() + "[circle]\nxc = 89.281\nyc = 139.375\nr = 139.374\n";
    let bishop = Case::from_toml(&circle).unwrap().solve().unwrap().fs();
    assert!((bishop - 1.468).abs() < 0.005, "Bishop {bishop}");
    let spencer = Case::from_toml(&circle.replace("method = \"bishop\"", "method = \"spencer\"")).unwrap().solve().unwrap().fs();
    assert!((spencer - 1.464).abs() < 0.005, "Spencer {spencer}");
}

/// The Muar trial embankment with the input of El-Ramly, Morgenstern and
/// Cruden (2004): at the height it failed and at the lower height the
/// paper gives a factor of safety for. Published and accepted values are
/// in `validation/muar/reference.csv`.
#[test]
fn muar_embankment_against_its_reference_file() {
    let text = std::fs::read_to_string(repo("validation/muar/at-failure.toml")).unwrap();
    let crest = "[45.6, 7.2], [9.4, 7.2]";
    assert!(text.contains(crest));
    let reference = std::fs::read_to_string(repo("validation/muar/reference.csv")).unwrap();
    let mut found = Vec::new();
    for line in reference.lines().filter(|l| !l.starts_with('#') && !l.starts_with("height,")) {
        let f: Vec<&str> = line.split(',').collect();
        let height: f64 = f[0].parse().unwrap();
        let (lo, hi): (f64, f64) = (f[3].parse().unwrap(), f[4].parse().unwrap());
        // slopes of 2 to 1 on a base of 55 m, the ground at +2.5 m
        let lower = format!("[{:?}, {:?}], [{:?}, {:?}]", 55.0 - 2.0 * height, 2.5 + height, 2.0 * height, 2.5 + height);
        let fs = Case::from_toml(&text.replace(crest, &lower)).unwrap().solve().unwrap().fs();
        assert!(fs >= lo && fs <= hi, "height {height}: {fs} not in {lo} to {hi}");
        found.push(fs);
    }
    assert_eq!(found.len(), 2);
    // at failure the factor of safety is near 1, and well above it a metre and a half lower
    assert!(found[0] < 1.10 && found[1] > 1.3, "{found:?}");
}

/// The files of a Spencer run, for one slip plane and for a search.
#[test]
fn spencer_writes_its_files() {
    let case = Case::load(&repo("validation/acads/3b.toml")).unwrap();
    let answer = case.solve().unwrap();
    let Answer::Spencer(outcome) = &answer else { panic!("not a Spencer result") };
    let dir = scratch("spencer");
    let written = output::write_answer(&dir, &case, &answer).unwrap();
    let names: Vec<String> = written.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["result.csv", "slices.csv", "plane.csv", "thrust.csv", "polygons.csv", "surface.csv", "lines.csv"]);
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();

    let result = read("result.csv");
    let rows: Vec<Vec<&str>> = result.lines().map(|l| l.split(',').collect()).collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(&rows[0][..4], ["method", "factor_of_safety", "direction", "theta_deg"]);
    assert_eq!((rows[1][0], rows[1][2]), ("spencer", "left"));
    assert_eq!(rows[1][1].parse::<f64>().unwrap(), outcome.best.fs);
    assert_eq!(read("plane.csv"), "x,y\n41.85,27.75\n44,26.5\n63.5,27\n73.31,40\n");
    assert_eq!(read("thrust.csv").lines().count(), 1 + outcome.best.thrust.len());
    let slices = read("slices.csv");
    assert_eq!(slices.lines().count(), 1 + outcome.best.slices.len());
    assert!(slices.lines().next().unwrap().ends_with("e_left,e_right,water_left,water_right"));
    assert!(slices.contains("soil 2,mohr_coulomb"));

    let summary = output::answer_summary(&case, &answer);
    assert!(summary.contains("Spencer, one slip plane") && summary.contains("factor of safety  1.278"), "{summary}");
    assert!(summary.contains("(41.85, 27.75) (44.00, 26.50)"));

    // a search adds the overview: every slip plane with its points
    let mut search = Case::load(&repo("validation/acads/3a.toml")).unwrap();
    let Task::SpencerSearch(_, optimiser) = &mut search.task else { panic!("not a search") };
    (optimiser.population, optimiser.generations) = (8, 2);
    let answer = search.solve().unwrap();
    let dir = scratch("spencer-search");
    let written = output::write_answer(&dir, &search, &answer).unwrap();
    assert_eq!(written.len(), 8);
    let overview = std::fs::read_to_string(dir.join("overview.csv")).unwrap();
    assert_eq!(overview.lines().next().unwrap(), "plane,point,x,y,factor_of_safety,reason");
    assert!(overview.lines().count() > 1 + 4 * 8 && overview.lines().count() <= 1 + 4 * 24);
    assert!(output::answer_summary(&search, &answer).contains("Spencer, search: 24 slip planes"));
}

/// The rules of a Spencer case, each with a part of its message.
fn bad_spencer_cases() -> Vec<(String, &'static str)> {
    let search = std::fs::read_to_string(repo("validation/acads/3a.toml")).unwrap();
    let plane = std::fs::read_to_string(repo("validation/acads/3b.toml")).unwrap();
    let swap = |text: &str, from: &str, to: &str| {
        assert!(text.contains(from), "{from}");
        text.replace(from, to)
    };
    vec![
        (swap(&search, "method = \"spencer\"", "method = \"janbu\""), "parse: "),
        (swap(&search, "method = \"spencer\"", "method = \"bishop\""), "[spencer_search] needs method = \"spencer\""),
        (swap(&plane, "method = \"spencer\"", "method = \"bishop\""), "[plane] needs method = \"spencer\""),
        (swap(&search, "population = 40", "population = 2"), "population must be at least 4"),
        (swap(&search, "generations = 60", "generations = 0"), "generations must be at least 1"),
        (swap(&search, "seed = 1", "seed = -1"), "parse: "),
        (swap(&search, "from = [30.0, 27.75]", "from = [30.0]"), "parse: "),
        (swap(&search, "seed = 1", "seed = 1\nmutation = 0.5"), "parse: "),
        (swap(&plane, "[[41.85, 27.75], [44.0, 26.5], [63.5, 27.0], [73.31, 40.0]]", "[[41.85, 27.75]]"), "at least 2 points"),
        (swap(&plane, "[[41.85, 27.75], [44.0, 26.5]", "[[44.0, 26.5], [41.85, 27.75]"), "x"),
        (format!("{plane}\n[circle]\nxc = 50.0\nyc = 50.0\nr = 25.0\n"), "give one of [circle]"),
        (
            format!("{}\n[search]\nxc = 50.0\nyc = 50.0\ntangent = 26.0\n", swap(&plane, "[plane]\npoints = [[41.85, 27.75], [44.0, 26.5], [63.5, 27.0], [73.31, 40.0]]", "")),
            "[search] is the grid search of Bishop",
        ),
        (swap(&plane, "[plane]\npoints = [[41.85, 27.75], [44.0, 26.5], [63.5, 27.0], [73.31, 40.0]]", ""), "give one of [circle]"),
    ]
}

#[test]
fn every_rule_of_a_spencer_case() {
    for (text, part) in bad_spencer_cases() {
        let msg = message(&text);
        assert!(msg.contains(part), "expected '{part}' in: {msg}");
    }
    // Spencer on a circle is fine
    let circle = std::fs::read_to_string(repo("validation/fredlund-krahn/case1.toml")).unwrap();
    assert!(matches!(Case::from_toml(&circle).unwrap().task, Task::Circle(_)));
}

/// The uplift example: its factor of safety, and what it shows. Bishop's
/// critical circle on the same case is some 5 % higher.
#[test]
fn uplift_example_reproduces_its_regression_value() {
    let text = std::fs::read_to_string(repo("examples/uplift.toml")).unwrap();
    let case = Case::from_toml(&text).unwrap();
    assert_eq!(case.method, Method::UpliftVan);
    let answer = case.solve().unwrap();
    let Answer::UpliftVan(outcome) = &answer else { panic!("not an Uplift-Van result") };
    let best = &outcome.best;
    assert!((best.fs - 1.064).abs() < 2e-3, "F = {}", best.fs);
    // the horizontal part follows the base of the clay, below the toe
    assert!((best.plane.tangent + 5.0).abs() < 0.05, "tangent line at {}", best.plane.tangent);
    assert!(best.plane.xr - best.plane.xl > 2.0 && best.plane.xl < 6.0 && best.plane.xr > 6.0, "{:?}", best.plane);
    let search = outcome.search.as_ref().unwrap();
    assert_eq!(search.trials.len(), 40 * 81);
    // the passive centre goes as low as the search area lets it
    assert_eq!(search.on_bound, [false, true, false, false, false]);
    // an Uplift-Van case is not run as Bishop
    assert!(case.run().is_err());

    let start = text.find("[uplift_van_search]").unwrap();
    let bishop = format!(
        "{}[search]\nxc = {{ min = -10.0, max = 20.0, n = 31 }}\nyc = {{ min = 2.0, max = 30.0, n = 29 }}\n\
         tangent = {{ min = -7.0, max = -1.0, n = 25 }}\n",
        text[..start].replace("method = \"uplift_van\"", "method = \"bishop\"")
    );
    let circle = Case::from_toml(&bishop).unwrap().run().unwrap();
    assert!(!circle.search.unwrap().on_edge());
    assert!(circle.best.fs > 1.04 * best.fs && circle.best.fs < 1.07 * best.fs, "Bishop {} against {}", circle.best.fs, best.fs);
}

/// The uplift example with one slip plane instead of the search.
fn one_uplift_plane() -> String {
    let text = std::fs::read_to_string(repo("examples/uplift.toml")).unwrap();
    let start = text.find("[uplift_van_search]").unwrap();
    format!("{}[uplift_van]\nleft = [-8.0, 4.0]\nright = [14.0, 12.0]\ntangent = -5.0\n", &text[..start])
}

/// The files of an Uplift-Van run, for one slip plane and for a search.
#[test]
fn uplift_van_writes_its_files() {
    let case = Case::from_toml(&one_uplift_plane()).unwrap();
    let answer = case.solve().unwrap();
    let Answer::UpliftVan(outcome) = &answer else { panic!("not an Uplift-Van result") };
    let dir = scratch("uplift");
    let written = output::write_answer(&dir, &case, &answer).unwrap();
    let names: Vec<String> = written.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["result.csv", "slices.csv", "plane.csv", "polygons.csv", "surface.csv", "lines.csv"]);
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();

    let result = read("result.csv");
    let rows: Vec<Vec<&str>> = result.lines().map(|l| l.split(',').collect()).collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].len(), rows[1].len());
    assert_eq!(&rows[0][..8], ["method", "factor_of_safety", "direction", "xl", "yl", "xr", "yr", "tangent"]);
    assert_eq!(&rows[1][2..10], ["left", "-8", "4", "14", "12", "-5", "9", "17"]);
    assert_eq!((rows[1][0], rows[1][1].parse::<f64>().unwrap()), ("uplift_van", outcome.best.fs));
    let column = |name: &str| rows[1][rows[0].iter().position(|h| *h == name).unwrap()];
    assert_eq!(column("force_left").parse::<f64>().unwrap(), outcome.best.force_left);
    assert_eq!((column("slip_planes"), column("on_bound")), ("1", "false"));

    let slices = read("slices.csv");
    assert_eq!(slices.lines().count(), 1 + outcome.best.slices.len());
    assert!(slices.lines().next().unwrap().ends_with("alpha_limited,no_tension,part"));
    let count = |part: &str| slices.lines().filter(|l| l.ends_with(part)).count();
    assert_eq!(count(",left"), outcome.best.n_left);
    assert_eq!(count(",middle"), outcome.best.n_middle);
    assert_eq!(count(",left") + count(",middle") + count(",right"), outcome.best.slices.len());
    // 22 m of horizontal part at -5
    let plane = read("plane.csv");
    assert!(plane.contains("\n-8,-5\n") && plane.contains("\n14,-5\n"));
    assert_eq!(plane.lines().count(), 2 + outcome.best.slices.len());

    let summary = output::answer_summary(&case, &answer);
    assert!(summary.contains("Uplift-Van, one slip plane"), "{summary}");
    assert!(summary.contains("left circle       centre (-8.00, 4.00), radius 9.00"), "{summary}");
    assert!(summary.contains("horizontal part   at -5.00, 22.00 m long"), "{summary}");

    // a search adds the overview: every slip plane with its centres
    let mut search = Case::load(&repo("examples/uplift.toml")).unwrap();
    let Task::UpliftVanSearch(_, optimiser) = &mut search.task else { panic!("not a search") };
    (optimiser.population, optimiser.generations) = (8, 2);
    let answer = search.solve().unwrap();
    let dir = scratch("uplift-search");
    let written = output::write_answer(&dir, &search, &answer).unwrap();
    assert_eq!(written.len(), 7);
    let overview = std::fs::read_to_string(dir.join("overview.csv")).unwrap();
    assert_eq!(overview.lines().next().unwrap(), "xl,yl,xr,yr,tangent,factor_of_safety,reason");
    assert_eq!(overview.lines().count(), 1 + 24);
    assert!(output::answer_summary(&search, &answer).contains("Uplift-Van, search: 24 slip planes"));
}

/// The rules of an Uplift-Van case, each with a part of its message.
fn bad_uplift_van_cases() -> Vec<(String, &'static str)> {
    let search = std::fs::read_to_string(repo("examples/uplift.toml")).unwrap();
    let plane = one_uplift_plane();
    let swap = |text: &str, from: &str, to: &str| {
        assert!(text.contains(from), "{from}");
        text.replace(from, to)
    };
    let uplift = "method = \"uplift_van\"";
    vec![
        (swap(&search, uplift, "method = \"upliftvan\""), "parse: "),
        (swap(&search, uplift, "method = \"bishop\""), "[uplift_van_search] needs method = \"uplift_van\""),
        (swap(&plane, uplift, "method = \"spencer\""), "[uplift_van] needs method = \"uplift_van\""),
        (swap(&plane, "left = [-8.0, 4.0]", "left = [-8.0]"), "parse: "),
        (swap(&plane, "left = [-8.0, 4.0]", "left = [-8.0, -6.0]"), "must lie above the tangent line"),
        (swap(&plane, "right = [14.0, 12.0]", "right = [-9.0, 12.0]"), "lies left of the left centre"),
        (swap(&plane, "tangent = -5.0", "tangent = nan"), "not finite"),
        (swap(&plane, "tangent = -5.0", "tangent = -5.0\nradius = 3.0"), "parse: "),
        (format!("{plane}\n[circle]\nxc = 5.0\nyc = 10.0\nr = 12.0\n"), "give one of [circle]"),
        (
            format!("{}[circle]\nxc = 5.0\nyc = 10.0\nr = 12.0\n", &plane[..plane.find("[uplift_van]").unwrap()]),
            "[circle] is for Bishop and Spencer",
        ),
        (swap(&search, "left = { x = [-30.0, 15.0], y = [3.0, 20.0] }", "left = { x = [15.0, -30.0], y = [3.0, 20.0] }"), "left centre, x: the maximum"),
        (swap(&search, "left = { x = [-30.0, 15.0], y = [3.0, 20.0] }", "left = { x = [-30.0, 15.0] }"), "parse: "),
        (swap(&search, "tangent = [-7.0, -2.0]", "tangent = [-7.0, inf]"), "tangent line: the bounds must be finite"),
        (swap(&search, "tangent = [-7.0, -2.0]", "tangent = [-7.0, -2.0, 5]"), "parse: "),
        (swap(&search, "tangent = [-7.0, -2.0]", "tangent = [30.0, 40.0]"), "above the tangent line"),
        (swap(&search, "right = { x = [-5.0, 26.0]", "right = { x = [-45.0, -35.0]"), "lies left of that of the left centre"),
        (swap(&search, "population = 40", "population = 3"), "population must be at least 4"),
        (swap(&search, "generations = 80", "generations = 0"), "generations must be at least 1"),
        (swap(&search, "seed = 1", "seed = 1.5"), "parse: "),
    ]
}

#[test]
fn every_rule_of_an_uplift_van_case() {
    for (text, part) in bad_uplift_van_cases() {
        let msg = message(&text);
        assert!(msg.contains(part), "expected '{part}' in: {msg}");
    }
    // a fixed value is one number
    let text = std::fs::read_to_string(repo("examples/uplift.toml")).unwrap();
    let fixed = Case::from_toml(&text.replace("tangent = [-7.0, -2.0]", "tangent = -5.0")).unwrap();
    let Task::UpliftVanSearch(area, _) = fixed.task else { panic!("not a search") };
    assert_eq!((area.tangent.min, area.tangent.max), (-5.0, -5.0));
}
