//! The tests of `worker` (RFC 039): `tests/<topic>.rs`.
//!
//! * `framing`: what the format refuses (bounds, magic, truncation, requests).
//! * `plan`, `errors`, `answers`: what crosses and comes back the same.
//! * `serve`: the worker's work, in this process.
//! * `parent`: the program's side against stand-in workers (`sh -c`, Unix).
//! * `real`: the program's side against the real worker, the built `logolig`.
//! * `close`: a runtime dropped, or a parent killed, while a worker runs.

mod answers;
mod close;
mod errors;
mod framing;
mod parent;
mod plan;
mod real;
mod serve;
pub(crate) mod support;
