//! `update` tests: Cancel on the Converting screen, and Escape there (RFC 046, job S2).
//!
//! Cancel stops the worker, then restores what a rejected file would restore (`ingest_return`), with
//! no toast and no message. When nothing can be restored (the first file of the session, or the kept
//! screen was Converting itself) the user lands where `fail` would leave them, with no error text.

use super::support::{dummy_result_assets, finished, loading, raster_outcome, svg_outcome};
use super::*;
use crate::shortcuts::Shortcut;
use crate::worker::Failure;

fn press(state: &mut AppState, shortcut: Shortcut) -> usize {
    update(state, Message::ShortcutPressed(shortcut)).units()
}

/// A session showing the Result screen of `first.svg`, then `second.svg` dropped on it.
fn second_file_on_a_result() -> AppState {
    let mut state = AppState {
        screen: Screen::Result,
        result_assets: Some(dummy_result_assets()),
        result_preview_open: true,
        source_path: Some(PathBuf::from("first.svg")),
        ..AppState::default()
    };
    let _ = update(
        &mut state,
        Message::FileDropped(PathBuf::from("second.svg")),
    );
    assert_eq!(state.screen, Screen::Converting);
    assert!(state.load_stop.is_some(), "a load runs");
    state
}

fn assert_nothing_said(state: &AppState) {
    assert!(
        state.toasts.is_empty(),
        "Cancel says nothing: {:?}",
        state.toasts
    );
}

#[test]
fn cancel_restores_what_a_rejected_file_would_restore() {
    let mut state = second_file_on_a_result();
    let job = state.job_id;
    let task = update(&mut state, Message::LoadCancelRequested);
    assert_eq!(task.units(), 0);
    assert_eq!(state.screen, Screen::Result);
    assert!(state.result_assets.is_some(), "the old result is intact");
    assert_eq!(state.source_path, Some(PathBuf::from("first.svg")));
    assert!(state.result_preview_open, "the preview panel as it was");
    assert!(state.load_stop.is_none());
    assert!(state.ingest_return.is_none());
    assert_ne!(state.job_id, job, "whatever is still on its way is stale");
    assert_nothing_said(&state);
}

#[test]
fn cancel_of_the_first_file_goes_to_the_start_screen_without_an_error_text() {
    let mut state = loading("first.svg");
    let _ = update(&mut state, Message::LoadCancelRequested);
    assert_eq!(state.screen, Screen::Empty);
    assert!(state.load_stop.is_none());
    assert_nothing_said(&state);
}

/// A second file started while the first was still loading: what was kept is "Converting", and there
/// is nothing to go back to. The user lands where `fail` leaves them: the result of an older file if
/// one is held, else the start screen.
#[test]
fn cancel_when_the_kept_screen_was_converting_lands_where_fail_would() {
    let mut state = loading("first.svg");
    let _ = update(
        &mut state,
        Message::FileDropped(PathBuf::from("second.svg")),
    );
    let _ = update(&mut state, Message::LoadCancelRequested);
    assert_eq!(state.screen, Screen::Empty);
    assert_nothing_said(&state);

    let mut state = AppState {
        result_assets: Some(dummy_result_assets()),
        screen: Screen::Converting,
        ..AppState::default()
    };
    let _ = update(
        &mut state,
        Message::FileDropped(PathBuf::from("second.svg")),
    );
    let _ = update(&mut state, Message::LoadCancelRequested);
    assert_eq!(
        state.screen,
        Screen::Result,
        "an older result is still held"
    );
    assert_nothing_said(&state);
}

/// What was on its way when Cancel was pressed changes nothing when it arrives: the answer of the
/// cancelled job (it may have crossed Cancel) and the `Cancelled` ending of its worker.
#[test]
fn what_arrives_after_cancel_changes_nothing() {
    for late in [
        finished(1, Ok(svg_outcome("second.svg"))),
        finished(1, Ok(raster_outcome())),
        finished(1, Err(Failure::Cancelled)),
        finished(1, Err(Failure::TooLong)),
    ] {
        let mut state = loading("second.svg");
        let _ = update(&mut state, Message::LoadCancelRequested);
        let before = (
            state.screen,
            state.source_path.clone(),
            state.result_assets.is_some(),
        );
        let task = update(&mut state, late);
        assert_eq!(task.units(), 0);
        assert_eq!(
            (
                state.screen,
                state.source_path.clone(),
                state.result_assets.is_some()
            ),
            before
        );
        assert_nothing_said(&state);
        assert!(state.source_asset.is_none());
    }
}

/// Cancel is a control of the Converting screen: anywhere else a stray message does nothing.
#[test]
fn cancel_does_nothing_outside_the_converting_screen() {
    for screen in [Screen::Empty, Screen::Result] {
        let mut state = AppState {
            screen,
            result_assets: Some(dummy_result_assets()),
            ..AppState::default()
        };
        let job = state.job_id;
        let _ = update(&mut state, Message::LoadCancelRequested);
        assert_eq!(state.screen, screen);
        assert_eq!(state.job_id, job);
        assert!(state.result_assets.is_some());
    }
}

/// A newer file after a Cancel is an ordinary new file.
#[test]
fn a_file_after_cancel_starts_a_new_load() {
    let mut state = loading("a.svg");
    let _ = update(&mut state, Message::LoadCancelRequested);
    let job = state.job_id;
    let _ = update(&mut state, Message::FileDropped(PathBuf::from("b.svg")));
    assert_eq!(state.job_id, job + 1);
    assert_eq!(state.screen, Screen::Converting);
    assert!(state.load_stop.is_some());
}

// ---- Escape --------------------------------------------------------------------------------

#[test]
fn escape_cancels_a_load_on_the_converting_screen() {
    let mut state = second_file_on_a_result();
    let _ = press(&mut state, Shortcut::EscapeOrBack);
    assert_eq!(state.screen, Screen::Result, "restored, as the button does");
    assert!(state.load_stop.is_none());
    assert_nothing_said(&state);
}

/// A toast is dismissed first, as `EscapeOrBack` does everywhere; the load goes on. The next Escape
/// cancels.
#[test]
fn escape_dismisses_a_toast_before_it_cancels() {
    let mut state = second_file_on_a_result();
    toast::push_warning_toast(&mut state, "title", "body");
    let _ = press(&mut state, Shortcut::EscapeOrBack);
    assert!(state.toasts.is_empty(), "the toast went first");
    assert_eq!(state.screen, Screen::Converting, "the load goes on");
    assert!(state.load_stop.is_some());
    let _ = press(&mut state, Shortcut::EscapeOrBack);
    assert_eq!(state.screen, Screen::Result);
    assert!(state.load_stop.is_none());
}

/// Escape cancels only what is in front of the user: on the Customize or the Settings page the
/// Converting screen is not showing, and Escape does nothing there (as for Back on the result).
#[test]
fn escape_does_not_cancel_a_load_that_is_not_on_screen() {
    for page in [NavPage::Customize, NavPage::Settings] {
        let mut state = second_file_on_a_result();
        state.nav_page = page;
        let _ = press(&mut state, Shortcut::EscapeOrBack);
        assert_eq!(state.screen, Screen::Converting, "{page:?}");
        assert!(state.load_stop.is_some(), "{page:?}");
    }
}

/// The two ways of cancelling are one code path: the same message.
#[test]
fn the_button_and_escape_send_the_same_message() {
    let mut by_button = second_file_on_a_result();
    let mut by_escape = second_file_on_a_result();
    let _ = update(&mut by_button, Message::LoadCancelRequested);
    let _ = press(&mut by_escape, Shortcut::EscapeOrBack);
    assert_eq!(by_button.screen, by_escape.screen);
    assert_eq!(by_button.source_path, by_escape.source_path);
    assert_eq!(by_button.job_id, by_escape.job_id);
}

// ---- Escape is the keyboard's Cancel (job S3) ------------------------------------------------

/// A raster file whose worker has answered: only this program's own preview and conversion run, and
/// no worker is left (`load_stop` is empty). The button cancels in this phase, so Escape does too.
fn raster_file_in_its_own_phase() -> AppState {
    let mut state = loading("logo.png");
    let _ = update(&mut state, finished(1, Ok(raster_outcome())));
    assert_eq!(state.screen, Screen::Converting);
    assert!(state.load_stop.is_none(), "no worker runs in this phase");
    state
}

#[test]
fn escape_cancels_in_the_phase_where_only_this_programs_own_conversion_runs() {
    let mut by_button = raster_file_in_its_own_phase();
    let mut by_escape = raster_file_in_its_own_phase();
    let job = by_escape.job_id;
    let _ = update(&mut by_button, Message::LoadCancelRequested);
    let _ = press(&mut by_escape, Shortcut::EscapeOrBack);
    assert_ne!(by_escape.screen, Screen::Converting, "Escape cancelled");
    assert_eq!(by_button.screen, by_escape.screen);
    assert_eq!(by_button.source_path, by_escape.source_path);
    assert_eq!(by_escape.job_id, job + 1, "what is on its way is stale");
    assert_nothing_said(&by_escape);
}

/// A toast is still dismissed first in that phase.
#[test]
fn escape_dismisses_a_toast_first_in_that_phase_too() {
    let mut state = raster_file_in_its_own_phase();
    toast::push_warning_toast(&mut state, "title", "body");
    let _ = press(&mut state, Shortcut::EscapeOrBack);
    assert!(state.toasts.is_empty());
    assert_eq!(state.screen, Screen::Converting, "the toast went first");
    let _ = press(&mut state, Shortcut::EscapeOrBack);
    assert_ne!(state.screen, Screen::Converting);
}

#[test]
fn a_second_file_is_named_from_the_first_frame_not_the_one_that_was_there() {
    // The Converting screen names the file being loaded (RFC 049). A result of `first.svg` is on
    // screen with its source asset; `second.svg` is dropped on it: the name shown is the second's.
    let mut state = second_file_on_a_result();
    state.source_asset = Some(
        logolig_core::services::ingest::ingest_bytes(
            "first.svg",
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8"/></svg>"#.to_vec(),
        )
        .expect("a tiny svg is an svg"),
    );
    assert_eq!(
        crate::ui::converting::file_name_shown(&state).as_deref(),
        Some("second.svg")
    );
    // Cancel brings the first file back, and the screen with the name is gone.
    let _ = update(&mut state, Message::LoadCancelRequested);
    assert_eq!(state.screen, Screen::Result);
}
