//! `slipplane`: compute a stability case from a TOML file.

use clap::{Parser, Subcommand};
use slipplane_cli::{coupled, montecarlo, output, Case, CliError, CoupledCase, Task};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "slipplane", version, about = "2D limit-equilibrium slope stability for soft soil")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Compute a case, print the factor of safety and write the CSV files
    Run {
        /// Case file (TOML), see examples/embankment.toml
        case: PathBuf,
        /// Directory for the CSV files
        #[arg(short, long, default_value = "out")]
        out: PathBuf,
        /// Print the result only, write no files
        #[arg(long)]
        no_files: bool,
    },
    /// Read and validate a case file without computing it
    Check {
        /// Case file (TOML)
        case: PathBuf,
    },
    /// Monte Carlo over the strength parameters of a case
    Mc {
        /// Case file (TOML) with a `variation` in one or more soils
        case: PathBuf,
        /// Directory for the CSV files
        #[arg(short, long, default_value = "out")]
        out: PathBuf,
        /// Print the result only, write no files
        #[arg(long)]
        no_files: bool,
    },
    /// Monte Carlo on a coupled run: one realisation drives both models
    CoupledMc {
        /// Settlement case file of isotache1d (TOML), with its variations
        settlement: PathBuf,
        /// Coupling file (TOML), with its variations and [monte_carlo]
        coupling: PathBuf,
        /// Directory for the CSV files
        #[arg(short, long, default_value = "out")]
        out: PathBuf,
        /// Print the result only, write no files
        #[arg(long)]
        no_files: bool,
    },
    /// Slope stability on the states of an isotache1d settlement run
    Coupled {
        /// Settlement case file of isotache1d (TOML)
        settlement: PathBuf,
        /// Coupling file (TOML), see examples/coupled/coupling.toml
        coupling: PathBuf,
        /// Directory for the CSV files
        #[arg(short, long, default_value = "out")]
        out: PathBuf,
        /// Print the result only, write no files
        #[arg(long)]
        no_files: bool,
        /// Read and validate the two files without computing
        #[arg(long)]
        check: bool,
    },
}

fn execute(cli: Cli) -> Result<(), CliError> {
    match cli.command {
        Command::Run { case, out, no_files } => {
            let stages = Case::load_stages(&case)?;
            if let [c] = stages.as_slice() {
                let answer = c.solve()?;
                print!("{}", output::answer_summary(c, &answer));
                if !no_files {
                    let written = output::write_answer(&out, c, &answer)?;
                    println!("{} files written to {}", written.len(), out.display());
                }
            } else {
                // every stage is run; one without a slip plane is reported, not an error
                let answers = output::solve_stages(&stages)?;
                print!("{}", output::stages_summary(&stages, &answers));
                if !no_files {
                    let written = output::write_stages(&out, &stages, &answers)?;
                    println!("{} files written to {}", written.len(), out.display());
                }
            }
        }
        Command::Check { case } => {
            let stages = Case::load_stages(&case)?;
            let c = &stages[0];
            let task = match &c.task {
                Task::Circle(_) => "one circle".to_string(),
                Task::Plane(points) => format!("one slip plane of {} points", points.len()),
                Task::Search(g) => format!("a search of {} circles", g.xc.n * g.yc.n * g.tangent.n),
                Task::UpliftVan(_) => "one slip plane of two circles".to_string(),
                Task::UpliftVanSearch(_, optimiser) => format!(
                    "a search for a slip plane of two circles, {} slip planes",
                    optimiser.population * (optimiser.generations + 1)
                ),
                Task::SpencerSearch(area, optimiser) => format!(
                    "a search for a slip plane of {} points, {} slip planes",
                    area.points.len(),
                    optimiser.population * (optimiser.generations + 1)
                ),
            };
            let count = if stages.len() > 1 { format!("{} stages, the first with ", stages.len()) } else { String::new() };
            println!(
                "{}: ok ({count}{} soils, {} polygons, {}, {task})",
                case.display(),
                c.geometry.soils().len(),
                c.geometry.polygons().len(),
                if c.water.is_some() { "with water" } else { "no water" }
            );
        }
        Command::Mc { case, out, no_files } => {
            let stages = Case::load_stages(&case)?;
            let res = montecarlo::monte_carlo(&stages)?;
            print!("{}", montecarlo::summary(&stages, &res));
            if !no_files {
                let written = montecarlo::write_all(&out, &stages, &res)?;
                println!("{} files written to {}", written.len(), out.display());
            }
        }
        Command::CoupledMc { settlement, coupling, out, no_files } => {
            let c = CoupledCase::load(&settlement, &coupling)?;
            let res = c.run_monte_carlo()?;
            print!("{}", coupled::mc_summary(&c, &res));
            if !no_files {
                let written = coupled::write_mc(&out, &c, &res)?;
                println!("{} files written to {}", written.len(), out.display());
            }
        }
        Command::Coupled { settlement, coupling, out, no_files, check } => {
            let c = CoupledCase::load(&settlement, &coupling)?;
            if check {
                println!(
                    "{} with {}: ok ({} layers, {} loads, {} verticals, {} times, a search of {} per stage)",
                    settlement.display(),
                    coupling.display(),
                    c.section.layers.len(),
                    c.section.loads.len(),
                    c.xs.len(),
                    c.times.len(),
                    match &c.search {
                        slipplane_couple::Search::Bishop(g) => format!("{} circles", g.xc.n * g.yc.n * g.tangent.n),
                        slipplane_couple::Search::UpliftVan(_, o) | slipplane_couple::Search::Spencer(_, o) =>
                            format!("{} slip planes", o.population * (o.generations + 1)),
                    }
                );
                return Ok(());
            }
            let res = c.run()?;
            print!("{}", coupled::summary(&c, &res));
            if !no_files {
                let written = coupled::write_all(&out, &c, &res)?;
                println!("{} files written to {}", written.len(), out.display());
            }
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match execute(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
