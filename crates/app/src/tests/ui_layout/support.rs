//! The probe, the states and the matrix of the headless layout tests (RFC 035).
//!
//! `Probe` lays an interface out on the CPU renderer (no GPU, no display) and answers two
//! questions about it: where is every piece of text, container, scrollable and text input
//! (`iced_selector` walks the widget tree), and where does the pointer find something to
//! press (the mouse interaction `iced` reports for a hover, which is also how buttons,
//! checkboxes, pick lists and the slider, none of which the selector reports, are found).

mod events;
mod matrix;
mod probe;
mod radio;
mod scans;

pub(super) use events::*;
pub(super) use matrix::*;
pub(super) use probe::*;
pub(super) use radio::*;
pub(super) use scans::*;
