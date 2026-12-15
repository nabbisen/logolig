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
//! This job builds the machinery only. No screen uses it yet: the load path, Cancel and the new
//! sentence are job S2, and until then the program behaves as it did.

// Until job S2 wires the parent's side into the load path nothing calls it outside the tests, and
// the compiler says so. `expect` (not `allow`) so that the first use makes it fail: S2 deletes
// this line.
#![cfg_attr(not(test), expect(dead_code))]

mod answer;
mod error_codec;
mod limits;
mod plan_codec;
mod request;
mod run;
mod serve;
mod wire;

#[cfg(test)]
mod tests;

pub use serve::run_process;

/// The hidden argument that makes the program a worker.
pub const ARGUMENT: &str = "--svg-worker";
