//! SVG work in a process that can be stopped (RFC 046, job S1).
//!
//! Parsing and drawing an SVG can take unbounded time and memory (RFC 046, "Background"; RFC 048).
//! A thread cannot be stopped from outside; a process can. So the program starts **itself** as a
//! worker (`logolig --svg-worker`), sends it one request on standard input, and reads one answer
//! on standard output, holding it to a time limit and, on Linux, a memory limit, and killing it
//! past either or when asked ([`Stop`]).
//!
//! * [`wire`]: the framed format, hand-written, every length bounded.
//! * [`request`], [`answer`], [`plan_codec`], [`error_codec`]: what crosses and how.
//! * [`serve`]: the worker's side. [`run`]: the program's side. [`limits`]: the numbers.
//!
//! The load path of a file and the rebuild of the previews of an SVG use it (job S2); a raster
//! file is only read by the worker, and is converted in the program as before.

mod answer;
mod error_codec;
mod limits;
mod plan_codec;
mod request;
mod run;
mod serve;
mod setup;
mod wire;

#[cfg(test)]
pub(crate) mod tests;

pub use answer::Outcome;
pub use request::{Request, Source, Work};
pub use run::{Failure, Finished, Stop, launch};
pub use serve::run_process;
pub use setup::Setup;

/// The hidden argument that makes the program a worker.
pub const ARGUMENT: &str = "--svg-worker";
