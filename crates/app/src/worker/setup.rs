//! What the application starts its workers with (RFC 046, job S2).
//!
//! The state holds it, so that a test of the state replaces it (a stand-in worker, small limits):
//! no environment variable, no global.

use std::path::PathBuf;

use super::limits::Limits;
use super::run::Program;

/// The program a worker is, and the limits it runs under.
#[derive(Debug, Clone)]
pub struct Setup {
    pub program: Program,
    pub limits: Limits,
}

impl Default for Setup {
    /// This program as a worker, under the standard limits. If the program cannot even name
    /// itself, the program is an empty name: every request then ends with "could not start",
    /// which is the truth, and the user is told the conversion could not be run.
    fn default() -> Self {
        Self {
            program: Program::this_program()
                .unwrap_or_else(|_| Program::new(PathBuf::new(), [super::ARGUMENT.into()])),
            limits: Limits::standard(),
        }
    }
}
