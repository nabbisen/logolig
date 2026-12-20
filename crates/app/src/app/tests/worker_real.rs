//! `update` tests with the real worker (RFC 046, job S2): the built program, started by `update`'s
//! own tasks, end to end. The state is given the real program as its worker; everything else is the
//! application's: the load, the answers handed to the handlers, the result cards.
//!
//! `real_worker` finds the built `logolig` (it exists whenever the package's tests run as a whole,
//! its integration tests build it) and fails loudly if it does not.

use super::support::{apply, run_task, state_with_svg_source};
use super::*;
use crate::worker::tests::support::{TempFile, real_worker, tiny_svg};
use logolig_core::ResizeAlgorithm;

fn real_state() -> AppState {
    let mut state = AppState::default();
    state.worker.program = real_worker();
    state
}

/// Runs a task and every task its answers start, until nothing is left.
fn drive(state: &mut AppState, task: Task<Message>) {
    let mut pending = vec![task];
    let mut rounds = 0;
    while let Some(task) = pending.pop() {
        rounds += 1;
        assert!(rounds < 20, "the tasks keep starting tasks");
        for message in run_task(task) {
            pending.push(update(state, message));
        }
    }
}

fn load(state: &mut AppState, file: &TempFile) {
    let task = update(state, Message::FileDropped(file.0.clone()));
    drive(state, task);
}

fn card_names(state: &AppState) -> Vec<String> {
    state
        .result_assets
        .as_ref()
        .map(|assets| assets.items.iter().map(|i| i.file_name.clone()).collect())
        .unwrap_or_default()
}

#[test]
fn an_svg_is_read_and_converted_by_the_real_worker() {
    let file = TempFile::with("logo.svg", &tiny_svg());
    let mut state = real_state();
    load(&mut state, &file);
    assert_eq!(state.screen, Screen::Result, "toasts: {:?}", state.toasts);
    assert_eq!(state.source_path.as_ref(), Some(&file.0));
    assert!(state.preview_cache.is_some(), "the previews are kept");
    assert!(state.load_stop.is_none());
    let names = card_names(&state);
    assert!(names.iter().any(|n| n == "favicon.svg"), "{names:?}");
    assert!(names.iter().any(|n| n == "favicon.ico"), "{names:?}");
    assert!(names.len() >= 7, "the default plan: {names:?}");
}

#[test]
fn a_raster_file_is_read_by_the_worker_and_converted_in_this_process() {
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(32, 32, image::Rgba([10, 20, 30, 255]))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("a PNG");
    let file = TempFile::with("logo.png", &png);
    let mut state = real_state();
    load(&mut state, &file);
    assert_eq!(state.screen, Screen::Result, "toasts: {:?}", state.toasts);
    assert!(card_names(&state).len() >= 7);
}

/// A file the library refuses is the library's own error, in its own words, as before.
#[test]
fn a_file_the_library_refuses_is_its_own_error() {
    let file = TempFile::with("notes.svg", b"this is not an SVG");
    let mut state = real_state();
    load(&mut state, &file);
    assert_eq!(state.screen, Screen::Empty);
    let body = super::support::only_toast_body(&state);
    for key in [
        MessageKey::ToastSvgTooComplexBody,
        MessageKey::ToastSvgNotRunBody,
    ] {
        assert_ne!(
            body,
            state.translator.t(key),
            "an error of the work, not a sentence"
        );
    }
}

/// The pattern tile, loaded after a result: the worker is stopped by the memory limit, the user is
/// told the drawing is too complex, and the result that was on screen is still there. Linux only: the
/// other systems have the time limit and Cancel, not the memory limit.
#[cfg(target_os = "linux")]
#[test]
fn a_drawing_that_asks_for_too_much_memory_ends_on_the_previous_screen_with_the_sentence() {
    use crate::worker::tests::support::pattern_tile;
    let first = TempFile::with("first.svg", &tiny_svg());
    let heavy = TempFile::with("heavy.svg", &pattern_tile());
    let mut state = real_state();
    load(&mut state, &first);
    assert_eq!(state.screen, Screen::Result);
    let before = card_names(&state);
    // The first file's own advisory (its picture is fully opaque) is not what is looked at.
    state.toasts.clear();

    let started = std::time::Instant::now();
    load(&mut state, &heavy);
    let took = started.elapsed();

    assert_eq!(state.screen, Screen::Result, "back on the result");
    assert_eq!(card_names(&state), before, "the old result is intact");
    assert_eq!(state.source_path.as_ref(), Some(&first.0), "and its file");
    assert_eq!(
        super::support::only_toast_body(&state),
        state.translator.t(MessageKey::ToastSvgTooComplexBody)
    );
    assert!(took < std::time::Duration::from_secs(10), "{took:?}");
}

#[test]
fn the_previews_of_an_svg_are_rebuilt_by_the_real_worker() {
    let file = TempFile::with("logo.svg", &tiny_svg());
    let mut state = real_state();
    load(&mut state, &file);
    assert_eq!(state.screen, Screen::Result);
    let before = state.preview_cache.clone().expect("the first previews");
    let toasts = state.toasts.len();

    let task = update(
        &mut state,
        Message::AlgorithmChanged(ResizeAlgorithm::Nearest),
    );
    assert!(state.preview_cache.is_none(), "dropped until rebuilt");
    drive(&mut state, task);

    let after = state.preview_cache.as_ref().expect("the rebuilt previews");
    assert_eq!(after.algorithm, ResizeAlgorithm::Nearest);
    assert_eq!(after.source_path, before.source_path);
    assert_eq!(state.screen, Screen::Result);
    assert_eq!(
        state.toasts.len(),
        toasts,
        "no toast of its own: {:?}",
        state.toasts
    );
}

/// A state that holds an SVG source answers a rebuild through the worker too (the bytes the program
/// holds, not a file): the fixture's `<svg/>` is refused by the library, and that is a toast.
#[test]
fn a_rebuild_of_bytes_the_library_refuses_is_a_toast_and_nothing_else() {
    let mut state = state_with_svg_source();
    state.worker.program = real_worker();
    state.screen = Screen::Result;
    let task = update(
        &mut state,
        Message::AlgorithmChanged(ResizeAlgorithm::Nearest),
    );
    apply(&mut state, run_task(task));
    assert_eq!(state.screen, Screen::Result);
    assert_eq!(state.toasts.len(), 1, "{:?}", state.toasts);
}
