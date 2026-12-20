//! Handlers for the worker's answers, for Cancel, and for the rebuild of an SVG's previews
//! (RFC 046, job S2).
//!
//! One worker reads a file, and for an SVG analyses, previews and converts it as well. Its answer is
//! not applied here by a second copy of what the handlers already do: each part goes to the handler
//! it always had (`IngestCompleted`'s state change, `SvgAnalyzed`, `PreviewBuilt`, `ConvertCompleted`),
//! in a fixed order. A raster file is only read by the worker; its preview and conversion are tasks
//! of this process, as before.

use std::path::PathBuf;

use iced::Task;

use logolig_core::{MessageKey, PreviewCache, ResizeAlgorithm, SourceKind};

use super::super::toast::Complaint;
use super::super::{AppState, Message, Screen};
use super::convert::screen_after_failure;
use super::{input, update};
use crate::worker::{Failure, Finished, Outcome, Request, Source, Stop, Work, launch};

/// The sentence of a request that ended without an answer from the work itself, or the error the
/// work reported. `None`: say nothing (Cancel).
///
/// Two sentences, decided by the architect so that the interface does not mislead: "too complex" is
/// right for a time limit, a memory limit and a crash while drawing; it is wrong when the worker
/// could not be started or said something unreadable, which is a fault of the program or the machine.
/// How the worker died, or why it did not start, is not shown: the program has no log for it. No
/// wildcard: a new kind of failure does not compile until it is given a sentence.
fn complaint_of(failure: Failure) -> Option<Complaint> {
    match failure {
        Failure::Cancelled => None,
        Failure::TooLong | Failure::TooMuchMemory | Failure::Died(_) => {
            Some(Complaint::Sentence(MessageKey::ToastSvgTooComplexBody))
        }
        Failure::CouldNotStart(_)
        | Failure::NoAnswer
        | Failure::BadAnswer(_)
        | Failure::BadRequest(_) => Some(Complaint::Sentence(MessageKey::ToastSvgNotRunBody)),
        Failure::Work(error) => Some(Complaint::Error(error)),
    }
}

/// The sentence of an answer that does not hold what was asked: not one this program can use.
fn not_run() -> Complaint {
    Complaint::Sentence(MessageKey::ToastSvgNotRunBody)
}

/// Stops a request that runs. Stopping one that has finished does nothing.
pub(super) fn stop(slot: &mut Option<Stop>) {
    if let Some(running) = slot.take() {
        running.stop();
    }
}

/// Starts the worker that reads the newest file (RFC 046). It is started when the task is run, and the
/// request is answered once, with the number of the job it was started for. A newer file stops the
/// older load, and a running rebuild of the previews: **two workers at most** exist at a time.
pub(super) fn start_load(state: &mut AppState, path: PathBuf) -> Task<Message> {
    stop(&mut state.load_stop);
    stop(&mut state.rebuild_stop);
    let algorithm = state.export_plan.algorithm;
    let request = Request {
        source: Source::Path(path),
        work: Work {
            analyse: true,
            preview: Some(algorithm),
            convert: Some(state.export_plan.clone()),
        },
    };
    let (stop, run) = launch(
        state.worker.program.clone(),
        request,
        state.job_id,
        state.worker.limits,
    );
    state.load_stop = Some(stop);
    Task::perform(run, move |finished| {
        Message::LoadFinished(algorithm, finished)
    })
}

/// Handler for `Message::LoadFinished`.
pub(super) fn load_finished(
    state: &mut AppState,
    algorithm: ResizeAlgorithm,
    finished: Finished,
) -> Task<Message> {
    let Finished { job, result } = finished;
    // A request that was stopped says nothing; and by the rule of RFC 011 only the newest job may
    // change anything (a newer file or a Cancel made every earlier job stale).
    if matches!(result, Err(Failure::Cancelled)) || job != state.job_id {
        return Task::none();
    }
    state.load_stop = None;
    match result {
        Err(failure) => match complaint_of(failure) {
            Some(complaint) => input::ingest_failed(state, job, complaint),
            None => Task::none(),
        },
        Ok(outcome) => answered(state, job, algorithm, outcome),
    }
}

/// The worker answered: for a raster file the file read, for an SVG all the parts as well.
fn answered(
    state: &mut AppState,
    job: u64,
    algorithm: ResizeAlgorithm,
    outcome: Outcome,
) -> Task<Message> {
    let Outcome {
        kind,
        ingested,
        analysis,
        preview,
        conversion,
    } = outcome;
    // The request named a path, so the file must be in the answer, and be what the answer says it is.
    let Some(ingested) = ingested.filter(|read| read.asset.kind == kind) else {
        return input::ingest_failed(state, job, not_run());
    };
    // A raster file: exactly what it was, the program's own preview and conversion.
    if kind != SourceKind::Svg {
        return update(state, Message::IngestCompleted(job, Ok(ingested)));
    }
    // An SVG asked for everything: an answer that lacks a part is not one this program can use.
    let (Some(analysis), Some(preview), Some(conversion)) = (analysis, preview, conversion) else {
        return input::ingest_failed(state, job, not_run());
    };

    let path = ingested.asset.path.clone();
    let _ = input::apply_ingested(state, ingested);
    // The parts, in this order. Today the order of the analysis and the previews was a race between
    // three parallel tasks; the file's own notices (format, non-square) always came first.
    let _ = update(state, Message::SvgAnalyzed(job, path.clone(), analysis));
    let cache = preview.map(|previews| PreviewCache {
        source_path: path,
        algorithm,
        tab_16: previews.tab_16,
        icon_120: previews.icon_120,
    });
    let _ = update(state, Message::PreviewBuilt(job, cache));
    match conversion {
        // The cards are made off the thread that draws the window, and arrive as `ConvertCompleted`.
        Ok(artifacts) => {
            let cards = crate::task_queue::collect_task(artifacts, job);
            // The algorithm was changed while the file was being read: the previews are for the old
            // one and were not kept; they are built again for the chosen one.
            if algorithm == state.export_plan.algorithm {
                cards
            } else {
                Task::batch([cards, rebuild_preview(state)])
            }
        }
        Err(error) => update(state, Message::ConvertCompleted(job, Err(error))),
    }
}

/// Handler for `Message::LoadCancelRequested`: stop the worker, then put back what a rejected file
/// would put back, with no toast and no message. When there is nothing to put back (the first file of
/// the session, or what was kept is itself a Converting screen, or the file had been read and only
/// this program's own conversion was running) the user lands where `fail` would leave them, with no
/// error text. A conversion of the previous file that was superseded is not resumed.
pub(super) fn load_cancel_requested(state: &mut AppState) -> Task<Message> {
    // Cancel is a control of the Converting screen; anywhere else a stray message does nothing.
    if state.screen != Screen::Converting {
        return Task::none();
    }
    stop(&mut state.load_stop);
    stop(&mut state.rebuild_stop);
    // Whatever is still on its way (an answer that crossed Cancel, the program's own tasks of a
    // raster file) is stale from here on.
    state.job_id += 1;
    state.file_drag_hovering = false;
    state.screen = match state.ingest_return.take() {
        Some(kept) => {
            state.source_path = kept.source_path;
            state.result_preview_open = kept.result_preview_open;
            if kept.screen == Screen::Converting {
                screen_after_failure(state)
            } else {
                kept.screen
            }
        }
        None => {
            // The file had been read: it is the source now, and its preview was not wanted by the
            // user who cancelled. The same reset as Back (`edit_cancelled`), then the start screen
            // or the result held.
            state.preview = None;
            state.preview_cache = None;
            state.transparency = None;
            state.result_preview_open = false;
            screen_after_failure(state)
        }
    };
    Task::none()
}

/// Rebuilds the previews of the loaded source with the algorithm now chosen (a change of the
/// algorithm, a reset of the plan). An SVG is rebuilt by a worker, from the bytes the program holds
/// (they are what was loaded; the worker still runs the library's own checks on them); a raster file
/// by a task of this process, as before. A newer rebuild stops the older one.
pub(super) fn rebuild_preview(state: &mut AppState) -> Task<Message> {
    let Some(asset) = state.source_asset.as_ref() else {
        return Task::none();
    };
    let algorithm = state.export_plan.algorithm;
    if asset.kind != SourceKind::Svg {
        let arc = std::sync::Arc::new(asset.clone());
        return crate::task_queue::build_preview_task(arc, algorithm, state.job_id);
    }
    let request = Request {
        source: Source::Asset {
            path: asset.path.clone(),
            raw: asset.raw.clone(),
        },
        work: Work {
            preview: Some(algorithm),
            ..Work::default()
        },
    };
    // The file this request is made for travels with it: its answer is that file's, whatever is
    // the source when it arrives.
    let path = asset.path.clone();
    stop(&mut state.rebuild_stop);
    let (stop, run) = launch(
        state.worker.program.clone(),
        request,
        state.job_id,
        state.worker.limits,
    );
    state.rebuild_stop = Some(stop);
    Task::perform(run, move |finished| {
        Message::PreviewRebuilt(path, algorithm, finished)
    })
}

/// Handler for `Message::PreviewRebuilt`: the previews, or a toast and nothing else (a failed preview
/// never touches the screen), by the handlers that exist.
///
/// The stop of a rebuild that has ended is kept: stopping a finished request does nothing, and clearing
/// it here could clear the stop of a newer rebuild started in between.
///
/// The previews are stamped with the path the request was made for, never with the current source's:
/// `preview_built` compares that stamp with the source, so an answer made for an older file is
/// dropped there (job S3). Nothing is said of a failure about a file that is no longer the source.
pub(super) fn preview_rebuilt(
    state: &mut AppState,
    path: PathBuf,
    algorithm: ResizeAlgorithm,
    finished: Finished,
) -> Task<Message> {
    let Finished { job, result } = finished;
    if matches!(result, Err(Failure::Cancelled)) || job != state.job_id {
        return Task::none();
    }
    let for_the_source = state.source_asset.as_ref().map(|asset| &asset.path) == Some(&path);
    match result {
        Ok(Outcome {
            preview: Some(previews),
            ..
        }) => {
            let cache = previews.map(|previews| PreviewCache {
                source_path: path,
                algorithm,
                tab_16: previews.tab_16,
                icon_120: previews.icon_120,
            });
            update(state, Message::PreviewBuilt(job, cache))
        }
        _ if !for_the_source => Task::none(),
        Ok(_) => input::preview_build_failed(state, job, not_run()),
        Err(failure) => match complaint_of(failure) {
            Some(complaint) => input::preview_build_failed(state, job, complaint),
            None => Task::none(),
        },
    }
}
