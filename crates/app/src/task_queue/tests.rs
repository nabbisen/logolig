//! The tests of `task_queue` (RFC 039): `tests/<topic>.rs`.
//!
//! The module named `zip` below hides the `zip` crate for the names it shares with its children
//! (`use super::*`): each child that uses the crate says `use ::zip;`.

use super::*;

mod blocking;
mod write_zip;
mod zip;
mod zip_time;
