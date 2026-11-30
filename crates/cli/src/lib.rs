//! Command line front end of slipplane2d.
//!
//! - `input`:  the TOML case file and its conversion to core types
//! - `output`: the summary on the screen and the CSV files
//!
//! serde, toml and clap live here; the core has no dependencies.

pub mod input;
pub mod output;

pub use input::{Case, Outcome, Task};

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
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CliError::Io { path, source } => write!(f, "{}: {source}", path.display()),
            CliError::Parse(msg) => write!(f, "cannot read case file: {msg}"),
            CliError::Model(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for CliError {}

impl From<slipplane2d::Error> for CliError {
    fn from(e: slipplane2d::Error) -> Self {
        CliError::Model(e)
    }
}
