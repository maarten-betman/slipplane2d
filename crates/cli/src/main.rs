//! `slipplane`: compute a stability case from a TOML file.

use clap::{Parser, Subcommand};
use slipplane_cli::{output, Case, CliError, Task};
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
}

fn execute(cli: Cli) -> Result<(), CliError> {
    match cli.command {
        Command::Run { case, out, no_files } => {
            let c = Case::load(&case)?;
            let outcome = c.run()?;
            print!("{}", output::summary(&outcome));
            if !no_files {
                let written = output::write_all(&out, &c, &outcome)?;
                println!("{} files written to {}", written.len(), out.display());
            }
        }
        Command::Check { case } => {
            let c = Case::load(&case)?;
            let task = match c.task {
                Task::Circle(_) => "one circle".to_string(),
                Task::Search(g) => format!("a search of {} circles", g.xc.n * g.yc.n * g.tangent.n),
            };
            println!(
                "{}: ok ({} soils, {} polygons, {}, {task})",
                case.display(),
                c.geometry.soils().len(),
                c.geometry.polygons().len(),
                if c.water.is_some() { "with water" } else { "no water" }
            );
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
