//! `update` tests: the rebuild of the previews of an SVG in a worker (RFC 046, job S2).
//!
//! A change of the resize algorithm, or a reset of the plan, rebuilds the previews. For an SVG that is
//! one request on the bytes the program holds; for a raster file it stays a task of this process.

use super::support::{finished, previews, state_with_svg_source, svg_asset};
use super::*;
use crate::worker::{Failure, Outcome};
use logolig_core::ResizeAlgorithm;

fn rebuilt(algorithm: ResizeAlgorithm, job: u64, result: Result<Outcome, Failure>) -> Message {
    rebuilt_for("logo.svg", algorithm, job, result)
}

/// The answer of a rebuild that was made for the file `path`.
fn rebuilt_for(
    path: &str,
    algorithm: ResizeAlgorithm,
    job: u64,
    result: Result<Outcome, Failure>,
) -> Message {
    let Message::LoadFinished(_, done) = finished(job, result) else {
        unreachable!("`finished` builds a LoadFinished")
    };
    Message::PreviewRebuilt(PathBuf::from(path), algorithm, done)
}

fn outcome_with_previews() -> Outcome {
    Outcome {
        kind: logolig_core::SourceKind::Svg,
        ingested: None,
        analysis: None,
        preview: Some(Ok(previews(0x80))),
        conversion: None,
    }
}

#[test]
fn a_change_of_algorithm_rebuilds_an_svg_in_a_worker() {
    let mut state = state_with_svg_source();
    let task = update(
        &mut state,
        Message::AlgorithmChanged(ResizeAlgorithm::Nearest),
    );
    assert_eq!(task.units(), 1);
    assert!(state.rebuild_stop.is_some(), "a worker runs");
    assert!(
        state.preview_cache.is_none(),
        "the old previews are dropped"
    );
    assert!(state.load_stop.is_none(), "it is not a load");
}

#[test]
fn a_reset_of_the_plan_rebuilds_an_svg_in_a_worker() {
    let mut state = state_with_svg_source();
    let task = update(&mut state, Message::ExportPlanResetRequested);
    assert_eq!(task.units(), 1);
    assert!(state.rebuild_stop.is_some());
}

#[test]
fn a_raster_file_is_rebuilt_in_this_process() {
    let mut state = AppState {
        source_asset: Some(super::support::dummy_source_asset()),
        ..AppState::default()
    };
    let task = update(
        &mut state,
        Message::AlgorithmChanged(ResizeAlgorithm::Nearest),
    );
    assert_eq!(task.units(), 1, "the program's own task");
    assert!(state.rebuild_stop.is_none(), "no worker");
    let task = update(&mut state, Message::ExportPlanResetRequested);
    assert_eq!(task.units(), 1);
    assert!(state.rebuild_stop.is_none(), "no worker");
}

#[test]
fn without_a_source_nothing_is_rebuilt() {
    let mut state = AppState::default();
    assert_eq!(
        update(
            &mut state,
            Message::AlgorithmChanged(ResizeAlgorithm::Nearest)
        )
        .units(),
        0
    );
    assert!(state.rebuild_stop.is_none());
}

/// The answer is handed to the handler of the previews that exists: kept when it is for this source
/// and the algorithm still chosen.
#[test]
fn the_rebuilt_previews_are_kept_for_the_chosen_algorithm() {
    let mut state = state_with_svg_source();
    let _ = update(
        &mut state,
        Message::AlgorithmChanged(ResizeAlgorithm::Nearest),
    );
    let job = state.job_id;
    let _ = update(
        &mut state,
        rebuilt(ResizeAlgorithm::Nearest, job, Ok(outcome_with_previews())),
    );
    let cache = state.preview_cache.as_ref().expect("the previews");
    assert_eq!(cache.algorithm, ResizeAlgorithm::Nearest);
    assert_eq!(cache.source_path, svg_asset("logo.svg").path);
    assert!(state.toasts.is_empty());
}

/// Previews built for an algorithm that is no longer the chosen one are not kept.
#[test]
fn previews_for_another_algorithm_are_not_kept() {
    let mut state = state_with_svg_source();
    let _ = update(
        &mut state,
        Message::AlgorithmChanged(ResizeAlgorithm::Bilinear),
    );
    let job = state.job_id;
    let _ = update(
        &mut state,
        rebuilt(ResizeAlgorithm::Nearest, job, Ok(outcome_with_previews())),
    );
    assert!(state.preview_cache.is_none());
}

#[test]
fn a_stale_or_cancelled_rebuild_changes_nothing() {
    let mut state = state_with_svg_source();
    let _ = update(
        &mut state,
        Message::AlgorithmChanged(ResizeAlgorithm::Nearest),
    );
    let job = state.job_id;
    for late in [
        rebuilt(
            ResizeAlgorithm::Nearest,
            job + 1,
            Ok(outcome_with_previews()),
        ),
        rebuilt(ResizeAlgorithm::Nearest, job + 1, Err(Failure::TooLong)),
        rebuilt(ResizeAlgorithm::Nearest, job, Err(Failure::Cancelled)),
    ] {
        let _ = update(&mut state, late);
        assert!(state.preview_cache.is_none());
        assert!(state.toasts.is_empty());
        assert!(
            state.rebuild_stop.is_some(),
            "the running rebuild keeps its stop"
        );
    }
}

/// A rebuild that failed is a toast and nothing else (the screen stays), with the sentence of the
/// failure; an error of the work is shown in its own words.
#[test]
fn a_failed_rebuild_is_a_toast_with_the_right_sentence() {
    for (failure, key) in [
        (Failure::TooLong, Some(MessageKey::ToastSvgTooComplexBody)),
        (
            Failure::TooMuchMemory,
            Some(MessageKey::ToastSvgTooComplexBody),
        ),
        (Failure::NoAnswer, Some(MessageKey::ToastSvgNotRunBody)),
        (Failure::Work(AppError::export("own words")), None),
    ] {
        let mut state = state_with_svg_source();
        state.screen = Screen::Result;
        let _ = update(
            &mut state,
            Message::AlgorithmChanged(ResizeAlgorithm::Nearest),
        );
        let job = state.job_id;
        let _ = update(
            &mut state,
            rebuilt(ResizeAlgorithm::Nearest, job, Err(failure)),
        );
        assert_eq!(
            state.screen,
            Screen::Result,
            "a failed preview is not fatal"
        );
        let body = super::support::only_toast_body(&state);
        match key {
            Some(key) => assert_eq!(body, state.translator.t(key)),
            None => assert!(body.contains("own words"), "{body}"),
        }
    }
}

/// An answer that holds no previews although they were asked for is not usable.
#[test]
fn an_answer_without_previews_is_the_could_not_run_sentence() {
    let mut state = state_with_svg_source();
    let _ = update(
        &mut state,
        Message::AlgorithmChanged(ResizeAlgorithm::Nearest),
    );
    let job = state.job_id;
    let mut outcome = outcome_with_previews();
    outcome.preview = None;
    let _ = update(
        &mut state,
        rebuilt(ResizeAlgorithm::Nearest, job, Ok(outcome)),
    );
    assert_eq!(
        super::support::only_toast_body(&state),
        state.translator.t(MessageKey::ToastSvgNotRunBody)
    );
}

/// An answer of a rebuild made for `logo.svg` that arrives when `newer.svg` is the source is not
/// kept for `newer.svg` (RFC 046, job S3: the answer is stamped with the path of its request).
#[test]
fn a_rebuild_made_for_an_older_file_is_not_kept_for_the_newer_one() {
    let mut state = state_with_svg_source();
    let job = state.job_id;
    let algorithm = state.export_plan.algorithm;
    // The request was made while `logo.svg` was the source; now `newer.svg` is.
    state.source_asset = Some(svg_asset("newer.svg"));
    let _ = update(
        &mut state,
        rebuilt_for("logo.svg", algorithm, job, Ok(outcome_with_previews())),
    );
    assert!(
        state.preview_cache.is_none(),
        "the picture of logo.svg is not the picture of newer.svg"
    );
}

/// The failure of such a rebuild is not told either: it was about a file that is no longer shown.
#[test]
fn the_failure_of_a_rebuild_made_for_an_older_file_is_not_told() {
    let mut state = state_with_svg_source();
    let job = state.job_id;
    let algorithm = state.export_plan.algorithm;
    state.source_asset = Some(svg_asset("newer.svg"));
    let _ = update(
        &mut state,
        rebuilt_for("logo.svg", algorithm, job, Err(Failure::TooLong)),
    );
    assert!(state.toasts.is_empty(), "{:?}", state.toasts);
}
