//! Command line program of slipplane2d. The commands (`run`, `check`, `mc`,
//! `coupled`) come with the case file in work package 5.

fn main() {
    eprintln!(
        "slipplane {}: no commands yet; the case file and `run`/`check` are work package 5 of PLAN.md",
        env!("CARGO_PKG_VERSION")
    );
    std::process::exit(2);
}
