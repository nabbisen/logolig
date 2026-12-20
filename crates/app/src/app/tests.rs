//! The tests of `app/` (RFC 039): the `update` tests by theme, in `tests/<topic>.rs`, and the helpers
//! they share, in `tests/support.rs`.
//!
//! Smoke tests for the `update` state machine. They exercise the synchronous state transitions only;
//! the returned `Task` is dropped, since each handler tested here either returns `Task::none()` or
//! applies its state change synchronously before returning.
//!
//! No GUI test harness (e.g. iced_test) is used. `update` takes `&mut AppState` and `AppState:
//! Default`, so plain construction plus assertion is sufficient. `persist_settings` is a no-op when
//! `state.store` is `None` (the default), so these tests never touch disk.

use super::*;

// Names the topic files reach through `use super::*` (the items they test live in the modules above).
use logolig_core::{AppError, SourceAsset, ThemeMode};
use persist::snapshot_persisted;
use snora::Toast;
use state::min_window_size;
use std::path::PathBuf;
use toast::{
    is_non_square, push_error_toast, push_jpeg_input_warning, push_long_success_toast,
    push_warning_toast,
};

/// `update`, for the headless session tests of the keyboard (they rebuild the view after each
/// message, as iced does).
pub(crate) fn update_for_test(state: &mut AppState, message: Message) -> Task<Message> {
    update(state, message)
}

mod cancel;
mod error_toast_title;
mod format_note;
mod input;
mod interface_size;
mod job;
mod load;
mod load_failures;
mod manifest_input;
mod rebuild;
mod rejected_file;
mod result;
mod saved_path;
mod settings;
mod shortcuts;
pub(crate) mod support;
mod system_theme;
mod toast_lifetime;
mod worker_real;
#[cfg(unix)]
mod workers;
