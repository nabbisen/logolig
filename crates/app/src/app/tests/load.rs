//! `update` tests: the answer of the worker that reads a file (RFC 046, job S2).
//!
//! One worker reads, analyses, previews and converts an SVG; a raster file is only read by it and
//! converted in the program, as before. Messages are built by hand: no worker runs here.

use super::support::{apply, finished, loading, previews, raster_outcome, run_task, svg_outcome};
use super::*;
use crate::worker::Failure;

/// An SVG answer ends in the state the three tasks used to leave: the file loaded, the previews
/// kept, the screen on the result, and one task of its own (the result cards are made off the UI
/// thread).
#[test]
fn an_svg_answer_ends_where_the_three_tasks_did() {
    let mut state = loading("logo.svg");
    let task = update(&mut state, finished(1, Ok(svg_outcome("logo.svg"))));

    assert_eq!(
        state.source_asset.as_ref().map(|a| a.path.clone()),
        Some(PathBuf::from("logo.svg"))
    );
    assert!(state.preview.is_some(), "the preview profile is set");
    assert!(state.preview_cache.is_some(), "the previews are kept");
    assert!(state.transparency.is_some(), "and audited");
    assert_eq!(state.screen, Screen::Converting, "until the cards are made");
    assert!(state.load_stop.is_none(), "the load is over");
    assert!(state.ingest_return.is_none(), "nothing left to restore");

    assert_eq!(
        task.units(),
        1,
        "the cards, off the UI thread, and nothing else"
    );
    apply(&mut state, run_task(task));
    assert_eq!(state.screen, Screen::Result);
    let names: Vec<_> = state
        .result_assets
        .as_ref()
        .expect("the result")
        .items
        .iter()
        .map(|item| item.file_name.as_str())
        .collect();
    assert_eq!(names, ["favicon.svg", "favicon-snippet.html"]);
}

/// The parts are handed to the handlers that exist, in this order: the file (its notices), the
/// analysis, the previews. Today the order of the last two was a race between parallel tasks.
#[test]
fn the_toasts_of_an_svg_answer_come_in_a_fixed_order() {
    let mut state = loading("logo.svg");
    let mut outcome = svg_outcome("logo.svg");
    // Not square, named .png but an SVG: the file's two notices; the analysis's one (text and an
    // external image); the previews' one (fully opaque).
    outcome.ingested = Some(super::support::noted(
        logolig_core::SourceAsset {
            intrinsic_size: Some((64, 32)),
            ..super::support::svg_asset("logo.svg")
        },
        logolig_core::SourceKind::Png,
        logolig_core::SourceKind::Svg,
    ));
    outcome.preview = Some(Ok(previews(0xFF)));
    let _ = update(&mut state, finished(1, Ok(outcome)));

    let titles: Vec<_> = state.toasts.iter().map(|t| t.title.clone()).collect();
    let t = &state.translator;
    assert_eq!(
        titles,
        [
            t.t(MessageKey::ToastFormatMismatchTitle),
            t.t(MessageKey::ToastNonSquareInputTitle),
            t.t(MessageKey::ToastSvgPartsTitle),
            t.t(MessageKey::ToastFullyOpaqueTitle),
        ],
        "the file's notices, then the analysis, then the previews"
    );
}

/// A part that failed keeps today's meaning: a preview that failed is a toast and nothing else.
#[test]
fn a_failed_preview_is_a_toast_and_the_conversion_goes_on() {
    let mut state = loading("logo.svg");
    let mut outcome = svg_outcome("logo.svg");
    outcome.preview = Some(Err(AppError::export("preview broke")));
    let task = update(&mut state, finished(1, Ok(outcome)));
    assert_eq!(state.toasts.len(), 2, "the analysis's, and the preview's");
    assert!(state.preview_cache.is_none());
    apply(&mut state, run_task(task));
    assert_eq!(
        state.screen,
        Screen::Result,
        "the conversion was not stopped"
    );
}

/// A conversion that failed is the `fail` of today: back to the start screen, one error toast.
#[test]
fn a_failed_conversion_is_fail() {
    let mut state = loading("logo.svg");
    let mut outcome = svg_outcome("logo.svg");
    outcome.conversion = Some(Err(AppError::export("conversion broke")));
    let task = update(&mut state, finished(1, Ok(outcome)));
    assert_eq!(task.units(), 0, "there are no cards to make");
    assert_eq!(state.screen, Screen::Empty);
    assert!(
        state
            .toasts
            .iter()
            .any(|t| t.message.contains("conversion broke")),
        "{:?}",
        state.toasts
    );
}

/// An answer that says it is an SVG but carries no file (or no conversion) is not one this program
/// can use: it is "could not be run", never a half-loaded screen.
#[test]
fn an_answer_without_the_file_is_the_could_not_run_sentence() {
    let mut state = loading("logo.svg");
    let mut outcome = svg_outcome("logo.svg");
    outcome.ingested = None;
    let _ = update(&mut state, finished(1, Ok(outcome)));
    assert_eq!(state.screen, Screen::Empty);
    assert_eq!(
        super::support::only_toast_body(&state),
        state.translator.t(MessageKey::ToastSvgNotRunBody)
    );
    assert!(state.source_asset.is_none(), "nothing half-applied");
}

/// A raster answer is the file only: the program's own preview and conversion start, as before, and
/// no SVG part is looked for.
#[test]
fn a_raster_answer_starts_the_programs_own_two_tasks() {
    let mut state = loading("logo.png");
    let task = update(&mut state, finished(1, Ok(raster_outcome())));
    assert_eq!(
        task.units(),
        2,
        "the preview and the conversion, in this process"
    );
    assert_eq!(state.screen, Screen::Converting);
    assert!(state.load_stop.is_none(), "the load is over");
    assert!(state.source_asset.is_some());
}

/// A stale answer (a newer file was started) changes nothing, whatever it says; the newer load
/// keeps its stop.
#[test]
fn a_stale_answer_changes_nothing() {
    let mut state = loading("a.svg");
    let _ = update(&mut state, Message::FileDropped(PathBuf::from("b.svg")));
    assert_eq!(state.job_id, 2);
    assert!(state.load_stop.is_some(), "the newer load runs");
    for result in [
        Ok(svg_outcome("a.svg")),
        Ok(raster_outcome()),
        Err(Failure::TooLong),
        Err(Failure::Work(AppError::export("old"))),
        Err(Failure::CouldNotStart("old".into())),
    ] {
        let task = update(&mut state, finished(1, result));
        assert_eq!(task.units(), 0);
        assert!(state.toasts.is_empty(), "no toast for a stale answer");
        assert_eq!(state.screen, Screen::Converting);
        assert!(state.source_asset.is_none());
        assert!(state.load_stop.is_some(), "the newer load keeps its stop");
    }
}

/// A cancelled answer says nothing and changes nothing, even if it is the newest job's.
#[test]
fn a_cancelled_answer_changes_nothing() {
    let mut state = loading("a.svg");
    let before = (state.screen, state.job_id, state.source_path.clone());
    let task = update(&mut state, finished(1, Err(Failure::Cancelled)));
    assert_eq!(task.units(), 0);
    assert!(state.toasts.is_empty());
    assert_eq!(
        (state.screen, state.job_id, state.source_path.clone()),
        before
    );
}

/// A raster file never starts a worker for its conversion: the answer to its load, and the two
/// tasks it starts, leave no stop behind, and the program given as the worker is never run.
#[cfg(unix)]
#[test]
fn a_raster_file_never_starts_a_worker_for_its_conversion() {
    use crate::worker::tests::support::{TempFile, sh};
    let log = TempFile::with("starts.log", b"");
    let mut state = loading("logo.png");
    // From here on any worker that is started leaves a line in the log.
    state.worker.program = sh("echo started >> \"$1\"; cat > /dev/null", &[&log.0]);
    let task = update(&mut state, finished(1, Ok(raster_outcome())));
    assert_eq!(task.units(), 2);
    apply(&mut state, run_task(task));
    assert!(state.load_stop.is_none() && state.rebuild_stop.is_none());
    assert_eq!(
        std::fs::read_to_string(&log.0).expect("the log"),
        "",
        "no worker was started"
    );
}

/// The algorithm was changed while the file was being read: the previews of the answer are for the
/// old one and are not kept, so they are built again for the chosen one (the worker of the rebuild
/// is a second one, and the cards go on).
#[test]
fn an_algorithm_changed_during_the_load_is_rebuilt_when_the_answer_comes() {
    let mut state = loading("logo.svg");
    // The request was made with the default algorithm; the user chooses another while it runs.
    let _ = update(
        &mut state,
        Message::AlgorithmChanged(logolig_core::ResizeAlgorithm::Nearest),
    );
    assert!(
        state.rebuild_stop.is_none(),
        "no source yet: nothing to rebuild"
    );
    let task = update(&mut state, finished(1, Ok(svg_outcome("logo.svg"))));
    assert!(
        state.preview_cache.is_none(),
        "the old algorithm's previews are not kept"
    );
    assert_eq!(
        task.units(),
        2,
        "the cards, and the rebuild for the chosen algorithm"
    );
    assert!(state.rebuild_stop.is_some(), "a worker rebuilds");
}
