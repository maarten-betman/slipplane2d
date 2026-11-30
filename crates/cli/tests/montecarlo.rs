//! Monte Carlo from the case file: the example, what a seed fixes, the
//! search per realisation, the files, the rules, and the coupled run.

use slipplane2d::Error;
use slipplane_cli::{montecarlo, Case, CliError, CoupledCase};
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path)
}

fn text(path: &str) -> String {
    std::fs::read_to_string(repo(path)).unwrap()
}

fn example() -> String {
    text("examples/embankment.toml")
}

fn stages(text: &str) -> Vec<Case> {
    Case::stages_from_toml(text).unwrap()
}

#[test]
fn example_reproduces_its_regression_values() {
    let cases = stages(&example());
    let res = montecarlo::monte_carlo(&cases).unwrap();
    let s = res.statistics[0];
    for (got, want) in [(s.p5, 1.082), (s.p50, 1.281), (s.p95, 1.522), (s.mean, 1.290)] {
        assert!((got - want).abs() < 2e-3, "{s:?}");
    }
    assert!((s.below_one - 0.004).abs() < 1e-9 && s.computed == 2000 && s.without_result == 0);
    assert!((res.deterministic[0].as_ref().unwrap().fs() - 1.287).abs() < 1e-3 && !res.search);
    let printed = montecarlo::summary(&cases, &res);
    assert!(printed.contains("2000 realisations, seed 1") && printed.contains("1.082    1.281    1.522"), "{printed}");
    // the same seed gives the same run, another seed another
    assert_eq!(montecarlo::monte_carlo(&cases).unwrap().values, res.values);
    let other = montecarlo::monte_carlo(&stages(&example().replace("seed = 1 ", "seed = 2 "))).unwrap();
    assert_ne!(other.values, res.values);
    assert!((other.statistics[0].p50 / s.p50 - 1.0).abs() < 0.02, "two seeds agree on the median");
}

#[test]
fn a_variation_that_touches_nothing_reproduces_the_case() {
    // the sand is drained: a spread on su and s changes none of its values
    let only_sand = example()
        .replace("variation = { s = 0.15, pop = 0.3 }\n", "")
        .replace("name = \"sand\"", "name = \"sand\"\nvariation = { su = 0.4, s = 0.3, m = 0.2 }")
        .replace("realisations = 2000", "realisations = 20");
    let cases = stages(&only_sand);
    let res = montecarlo::monte_carlo(&cases).unwrap();
    let det = res.deterministic[0].as_ref().unwrap().fs();
    assert!(res.values[0].iter().all(|v| *v == Some(det)), "{:?}", &res.values[0][..3]);
    assert_eq!((res.statistics[0].p5, res.statistics[0].p95, res.clamped), (det, det, 0));
    // a small spread stays near the case
    let small = example().replace("variation = { s = 0.15, pop = 0.3 }", "variation = { s = 0.01, pop = 0.01 }").replace("realisations = 2000", "realisations = 200");
    let res = montecarlo::monte_carlo(&stages(&small)).unwrap();
    assert!((res.statistics[0].p50 / det - 1.0).abs() < 0.005 && res.statistics[0].p95 / res.statistics[0].p5 < 1.05);
}

#[test]
fn a_search_per_realisation_is_never_above_the_fixed_slip_plane() {
    let few = example().replace("realisations = 2000", "realisations = 12");
    let fixed = montecarlo::monte_carlo(&stages(&few)).unwrap();
    let searched = montecarlo::monte_carlo(&stages(&few.replace("# search = false", "search = true"))).unwrap();
    assert!(searched.search && !fixed.search);
    let mut lower = 0;
    for (a, b) in searched.values[0].iter().zip(&fixed.values[0]) {
        let (a, b) = (a.unwrap(), b.unwrap());
        assert!(a <= b + 1e-9, "search {a}, fixed slip plane {b}");
        lower += (a < b - 1e-6) as usize;
    }
    assert!(lower > 0, "some realisation has another critical circle");
    assert!(montecarlo::summary(&stages(&few), &searched).contains("a search in every realisation"));
}

#[test]
fn every_stage_has_its_statistics_and_the_pop_of_the_first_stage_varies() {
    let staged = text("examples/stages.toml")
        .replace("strength = { model = \"shansep\", s = 0.25, m = 0.80 }", "strength = { model = \"shansep\", s = 0.25, m = 0.80 }\nvariation = { pop = 0.5 }")
        + "\n[monte_carlo]\nrealisations = 30\nseed = 3\n";
    let cases = stages(&staged);
    let res = montecarlo::monte_carlo(&cases).unwrap();
    assert_eq!((res.values.len(), res.statistics.len(), res.values[5].len()), (6, 6, 30));
    // Away from the embankment the clay keeps the POP of the first stage,
    // so the last stage feels its spread. One realisation by hand:
    let mc = &cases[0].monte_carlo;
    let realised = mc.realise(cases[0].geometry.soils(), &mc.draws()[4]);
    let own = montecarlo::realise(&cases, &realised).unwrap();
    assert!(realised.pop[3] != 1.0 && own[5].history.len() == 5 && own[0].state.is_some());
    let slip = montecarlo::plane_of(res.deterministic[5].as_ref().unwrap());
    let slipplane2d::SlipPlane::Circle(circle) = slip else { panic!("not a circle") };
    let by_hand = slipplane2d::bishop(&own[5].stage(), circle, &own[5].settings).unwrap().fs;
    assert_eq!(res.values[5][4], Some(by_hand));
    assert!(res.statistics[5].p95 > res.statistics[5].p5);
}

#[test]
fn mc_writes_its_files() {
    let dir = std::env::temp_dir().join(format!("slipplane-mc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let run = Command::new(env!("CARGO_BIN_EXE_slipplane"))
        .args(["mc", repo("examples/embankment.toml").to_str().unwrap(), "-o", dir.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert!(String::from_utf8_lossy(&run.stdout).contains("2 files written"));
    let table = std::fs::read_to_string(dir.join("montecarlo.csv")).unwrap();
    let rows: Vec<Vec<&str>> = table.lines().map(|l| l.split(',').collect()).collect();
    assert_eq!(rows[0], ["stage", "name", "factor_of_safety", "p5", "p50", "p95", "mean", "share_below_1", "realisations", "without_result", "clamped", "search"]);
    assert_eq!((rows.len(), rows[1][0], rows[1][1], rows[1][8], rows[1][11]), (2, "1", "stage 1", "2000", "false"));
    let all = std::fs::read_to_string(dir.join("realisations.csv")).unwrap();
    assert_eq!(all.lines().count(), 2001);
    assert_eq!(all.lines().next().unwrap(), "realisation,stage_1");
    // a case without a variation is fine for `check` and `run`, and refused by `mc`
    let plain = dir.join("plain.toml");
    std::fs::write(&plain, example().replace("variation = { s = 0.15, pop = 0.3 }\n", "")).unwrap();
    let mc = Command::new(env!("CARGO_BIN_EXE_slipplane")).args(["mc", plain.to_str().unwrap(), "--no-files"]).output().unwrap();
    assert!(!mc.status.success() && String::from_utf8_lossy(&mc.stderr).contains("no soil has a variation"));
    let check = Command::new(env!("CARGO_BIN_EXE_slipplane")).args(["check", plain.to_str().unwrap()]).output().unwrap();
    assert!(check.status.success());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn every_rule_of_the_monte_carlo_keys() {
    let ok = example();
    let message = |text: &str| match Case::stages_from_toml(text) {
        Err(CliError::Model(Error::InvalidInput(msg))) => msg,
        Err(CliError::Parse(msg)) => format!("parse: {msg}"),
        other => panic!("expected a rejected case, got {:?}", other.map(|s| s.len())),
    };
    let swap = |from: &str, to: &str| {
        assert!(ok.contains(from), "{from}");
        ok.replacen(from, to, 1)
    };
    for (bad, part) in [
        (swap("variation = { s = 0.15, pop = 0.3 }", "variation = { s = -0.15 }"), "coefficients of variation of soil 'peat' must be zero or more"),
        (swap("variation = { s = 0.15, pop = 0.3 }", "variation = { cohesion = 0.15 }"), "parse: "),
        (swap("realisations = 2000", "realisations = 0"), "at least one realisation"),
        (swap("seed = 1 ", "seed = -1 "), "parse: "),
        (swap("realisations = 2000", "realisations = 2000\nsamples = 5"), "parse: "),
        (swap("name = \"sand\"", "name = \"sand\"\nvariation = { pop = 0.2 }"), "soil 'sand' has a variation of POP but no state point gives it one"),
        (swap("\nkind = \"pop\"", "\nkind = \"ocr\""), "can vary only with state points of kind \"pop\""),
    ] {
        let msg = message(&bad);
        assert!(msg.contains(part), "expected '{part}' in: {msg}");
    }
}

#[test]
fn coupled_monte_carlo_from_the_files() {
    let settlement = text("examples/coupled/settlement.toml");
    let coupling = text("examples/coupled/coupling.toml").replace("# times = [60.0, 400.0]", "times = [400.0]").replace("realisations = 200", "realisations = 6");
    let case = CoupledCase::from_toml(&settlement, &coupling).unwrap();
    let mc = &case.monte_carlo;
    assert_eq!((mc.realisations, mc.seed, mc.search), (6, 1, false));
    assert_eq!(mc.settlement.variations.len(), 2);
    assert_eq!(mc.strength.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["fill", "peat", "clay"]);
    let res = case.run_monte_carlo().unwrap();
    let n = res.deterministic.stages.len();
    assert!(n >= 4 && res.values.len() == n && res.values.iter().all(|v| v.len() == 6));
    let last = res.statistics[n - 1];
    let det = res.deterministic.stages[n - 1].fs().unwrap();
    assert!(last.p5 < last.p95 && last.p5 > 0.5 * det && last.p95 < 2.0 * det, "{last:?} around {det}");
    let printed = slipplane_cli::coupled::mc_summary(&case, &res);
    assert!(printed.contains("coupled Monte Carlo: 6 realisations, seed 1"), "{printed}");
    let table = slipplane_cli::coupled::mc_csv(&case, &res);
    assert_eq!(table.lines().count(), n + 1);
    assert!(table.starts_with("stage,t_day,state,factor_of_safety,p5,p50,p95,mean,share_below_1,"));

    let refused = |coupling: &str, part: &str| match CoupledCase::from_toml(&settlement, coupling) {
        Err(e) => assert!(e.to_string().contains(part), "'{e}' does not mention '{part}'"),
        Ok(_) => panic!("expected an error with '{part}'"),
    };
    refused(&coupling.replacen("variation = { s = 0.15 }", "variation = { s = 0.15, pop = 0.2 }", 1), "varies in the settlement case");
    refused(&coupling.replacen("variation = { s = 0.15 }", "variation = { s = -1.0 }", 1), "must be zero or more");
    refused(&coupling.replace("realisations = 6", "realisations = 0"), "at least one realisation");
    // a table without any variation, in either file
    let bare = coupling.replace("variation = { s = 0.15 }\n", "").replace("variation = { phi = 0.05 }      # for `slipplane coupled-mc`, see [monte_carlo] below\n", "");
    let no_spread = settlement.replace("variation = { kv = 0.5, kh = 0.5, b = 0.10, c = 0.15, pop = 0.3 }\n", "");
    match CoupledCase::from_toml(&no_spread, &bare) {
        Err(e) => assert!(e.to_string().contains("no soil has a variation"), "{e}"),
        Ok(_) => panic!("expected an error"),
    }
}
