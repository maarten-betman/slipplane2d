//! Command line front end of slipplane2d.
//!
//! - `input`:  the TOML case file and its conversion to core types
//! - `output`: the summary on the screen and the CSV files
//! - `montecarlo`: Monte Carlo on a case, its table and its files
//! - `coupled`: a coupled run on an isotache1d settlement case: its second
//!   case file, the run and its files
//!
//! serde, toml and clap live here; the core has no dependencies.

pub mod coupled;
pub mod input;
pub mod montecarlo;
pub mod output;

pub use coupled::CoupledCase;
pub use input::{Answer, Case, Method, Outcome, SpencerOutcome, Task, UpliftVanOutcome};

use std::fmt;
use std::path::PathBuf;

#[derive(Debug)]
pub enum CliError {
    /// A file could not be read or written.
    Io { path: PathBuf, source: std::io::Error },
    /// The case file is not valid TOML or does not follow the schema.
    Parse(String),
    /// The model rejected the input, or found no slip plane.
    Model(slipplane2d::Error),
    /// The settlement case of a coupled run was refused, the settlement
    /// run failed, or the two cases do not fit together.
    Coupled(String),
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CliError::Io { path, source } => write!(f, "{}: {source}", path.display()),
            CliError::Parse(msg) => write!(f, "cannot read case file: {msg}"),
            CliError::Model(e) => write!(f, "{e}"),
            CliError::Coupled(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for CliError {}

impl From<slipplane2d::Error> for CliError {
    fn from(e: slipplane2d::Error) -> Self {
        CliError::Model(e)
    }
}

impl From<slipplane_couple::Error> for CliError {
    fn from(e: slipplane_couple::Error) -> Self {
        match e {
            slipplane_couple::Error::Stability(e) => CliError::Model(e),
            other => CliError::Coupled(other.to_string()),
        }
    }
}
