//! The comparison with D-Stability (`validation/dstability`): our own
//! comparison cases stay valid, and the cases made from computed
//! D-Stability files keep their factors of safety and their differences
//! from D-Stability.

use slipplane_cli::{output, Case};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../validation/dstability")
}

/// The factor of safety of the last stage.
fn last(text: &str) -> f64 {
    let stages = Case::stages_from_toml(text).unwrap();
    let answers = output::solve_stages(&stages).unwrap();
    answers.last().unwrap().as_ref().unwrap().fs()
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The lines of `public/comparison.csv` by column name. No field of the
/// file holds a comma.
fn comparison() -> Vec<BTreeMap<String, String>> {
    let text = read(&dir().join("public/comparison.csv"));
    let mut lines = text.lines();
    let header: Vec<&str> = lines.next().unwrap().split(',').collect();
    lines
        .map(|line| {
            let fields: Vec<&str> = line.split(',').collect();
            assert_eq!(fields.len(), header.len(), "{line}");
            header.iter().zip(fields).map(|(h, f)| (h.to_string(), f.to_string())).collect()
        })
        .collect()
}

#[test]
fn our_comparison_cases_are_valid_and_have_a_result() {
    let mut n = 0;
    for entry in std::fs::read_dir(dir().join("cases")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "toml") {
            let fs = last(&read(&path));
            assert!(fs > 0.5 && fs < 3.0, "{}: {fs}", path.display());
            n += 1;
        }
    }
    assert_eq!(n, 17);
}

/// What `compare.py` wrote is what the program gives now: the table in
/// the documentation is not out of date.
#[test]
fn the_comparison_table_is_up_to_date() {
    let rows = comparison();
    assert_eq!(rows.len(), 7);
    for row in &rows {
        let on_plane = if row["case_on_plane"].is_empty() { &row["case"] } else { &row["case_on_plane"] };
        let plane = last(&read(&dir().join("public").join(on_plane)));
        let recorded: f64 = row["fos_plane"].parse().unwrap();
        assert!((plane - recorded).abs() < 1e-4, "{on_plane}: {plane} against {recorded}");
        if !row["case_on_plane"].is_empty() {
            let search = last(&read(&dir().join("public").join(&row["case"])));
            let recorded: f64 = row["fos_search"].parse().unwrap();
            assert!((search - recorded).abs() < 1e-4, "{}: {search} against {recorded}", row["case"]);
        }
    }
}

/// Tier 3: on the slip plane of D-Stability the factor of safety within
/// 0.005, after a search not more than 0.01 above it, or the difference
/// explained. The explanations are in `validation/dstability/README.md`.
#[test]
fn the_tutorial_of_d_stability() {
    let rows = comparison();
    let tutorial: Vec<_> = rows.iter().filter(|r| r["file"] == "Tutorial_v2024_1.stix").collect();
    assert_eq!(tutorial.len(), 4);
    for row in tutorial {
        let theirs: f64 = row["fos_dstability"].parse().unwrap();
        let plane: f64 = row["fos_plane"].parse().unwrap();
        let search: Option<f64> = row["fos_search"].parse().ok();
        match row["kind"].as_str() {
            "Bishop" | "BishopBruteForce" => {
                assert!((plane - theirs).abs() < 0.005, "{}: {plane} against {theirs}", row["calculation"]);
                if let Some(search) = search {
                    assert!((search - theirs).abs() < 0.01, "{}: {search} against {theirs}", row["calculation"]);
                }
            }
            // Spencer: D-Stability inclines the whole force between slices,
            // water included; here the water acts horizontally (convention
            // 15). Ours is lower, by 0.006 to 0.03 on these two slip planes.
            "Spencer" | "SpencerGeneticAlgorithm" => {
                assert!(plane < theirs && theirs - plane < 0.035, "{}: {plane} against {theirs}", row["calculation"]);
                if let Some(search) = search {
                    assert!(search < plane + 1e-9, "the search must not end above the slip plane of D-Stability");
                }
            }
            other => panic!("{other}"),
        }
        // per slice: the largest difference along the slip plane below 0.5 %
        // of the largest value, but for one slice of the Spencer slip plane
        for quantity in ["sigma_v", "u", "sigma_v_eff", "yield_stress", "su"] {
            let largest: f64 = row[&format!("{quantity}_max")].parse().unwrap();
            let median: f64 = row[&format!("{quantity}_median")].parse().unwrap();
            let limit = if row["kind"] == "Spencer" && quantity == "yield_stress" { 0.006 } else { 0.005 };
            assert!(largest < limit && median < 0.0005, "{} {quantity}: {largest}, {median}", row["calculation"]);
        }
    }
}

/// `example_1.stix` was computed with slices of 1 m, 17 on its circle.
/// With narrow slices we are 0.006 below it; with slices as wide as its
/// own the difference is gone.
#[test]
fn the_difference_on_example_1_is_its_slice_width() {
    let rows = comparison();
    let row = rows.iter().find(|r| r["file"] == "example_1.stix" && r["kind"] == "Bishop").unwrap();
    let theirs: f64 = row["fos_dstability"].parse().unwrap();
    let text = read(&dir().join("public").join(&row["case"]));
    assert!(text.contains("max_slice_width = 0.05"));
    let narrow = last(&text);
    let wide = last(&text.replace("max_slice_width = 0.05", "max_slice_width = 1.0"));
    assert!((narrow - theirs).abs() > 0.005, "{narrow}");
    assert!((wide - theirs).abs() < 0.001, "{wide} against {theirs}");
    // and its two searches end within 0.005 of D-Stability
    for row in rows.iter().filter(|r| r["file"] == "example_1.stix" && r["kind"] == "BishopBruteForce") {
        let theirs: f64 = row["fos_dstability"].parse().unwrap();
        let search: f64 = row["fos_search"].parse().unwrap();
        assert!((search - theirs).abs() < 0.005, "{search} against {theirs}");
    }
}
