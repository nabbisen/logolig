//! `update` tests with stand-in workers (RFC 046, job S2): the requests that the state starts and
//! stops, and what the screen shows when a worker ends in each way.
//!
//! The state holds the program and the limits it starts workers with, so a test names a stand-in
//! (`sh -c ...`) and small limits. A worker is started when the task the handler returns is run, so
//! these tests run it, on a thread of its own where the test must act while it works.

use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::support::{apply, loading, only_toast_body, run_task, state_with_svg_source};
use super::*;
use crate::worker::Stop;
use crate::worker::tests::support::{Program, TempFile, exists, gone_within, limits_ms, sh};
use logolig_core::ResizeAlgorithm;

const NEVER_ENDS: &str = "exec sleep 600";

fn with_stand_in(mut state: AppState, script: &str, time_ms: u64) -> AppState {
    state.worker.program = sh(script, &[]);
    state.worker.limits = limits_ms(time_ms);
    state
}

/// Runs `task` on a thread; the messages come back when it ends.
fn in_the_background(task: Task<Message>) -> JoinHandle<Vec<Message>> {
    std::thread::spawn(move || run_task(task))
}

/// The process id of the worker of `stop`, once it has started.
fn started(stop: &Stop) -> u32 {
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until {
        if let Some(pid) = stop.pid() {
            return pid;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("the worker did not start within 10 s");
}

/// The messages of a task that was stopped: the one ending, `Cancelled`, which changes nothing.
fn only_a_stopped_ending(messages: &[Message]) {
    assert_eq!(messages.len(), 1, "{messages:?}");
    let Message::LoadFinished(_, done) = &messages[0] else {
        panic!("{messages:?}");
    };
    assert!(matches!(
        done.result,
        Err(crate::worker::Failure::Cancelled)
    ));
}

#[test]
fn a_newer_file_stops_the_older_worker() {
    let mut state = with_stand_in(AppState::default(), NEVER_ENDS, 60_000);
    let first = update(&mut state, Message::FileDropped(PathBuf::from("a.svg")));
    let stop = state.load_stop.clone().expect("a load runs");
    let running = in_the_background(first);
    let pid = started(&stop);
    assert!(exists(pid), "the worker is running");

    let _second = update(&mut state, Message::FileDropped(PathBuf::from("b.svg")));
    assert!(
        gone_within(pid, Duration::from_secs(3)),
        "the older worker is gone"
    );
    only_a_stopped_ending(&running.join().expect("the task ended"));
}

#[test]
fn cancel_stops_the_worker() {
    let mut state = with_stand_in(AppState::default(), NEVER_ENDS, 60_000);
    let task = update(&mut state, Message::FileDropped(PathBuf::from("a.svg")));
    let stop = state.load_stop.clone().expect("a load runs");
    let running = in_the_background(task);
    let pid = started(&stop);

    let _ = update(&mut state, Message::LoadCancelRequested);
    assert!(
        gone_within(pid, Duration::from_secs(3)),
        "the worker is gone"
    );
    let messages = running.join().expect("the task ended");
    only_a_stopped_ending(&messages);
    apply(&mut state, messages);
    assert_eq!(state.screen, Screen::Empty);
    assert!(state.toasts.is_empty(), "no word about it");
}

#[test]
fn a_newer_rebuild_stops_the_older_one() {
    let mut state = with_stand_in(state_with_svg_source(), NEVER_ENDS, 60_000);
    let first = update(
        &mut state,
        Message::AlgorithmChanged(ResizeAlgorithm::Nearest),
    );
    let stop = state.rebuild_stop.clone().expect("a rebuild runs");
    let running = in_the_background(first);
    let pid = started(&stop);

    let _second = update(
        &mut state,
        Message::AlgorithmChanged(ResizeAlgorithm::Bilinear),
    );
    assert!(
        gone_within(pid, Duration::from_secs(3)),
        "the older rebuild is gone"
    );
    let messages = running.join().expect("the task ended");
    assert!(
        matches!(&messages[..], [Message::PreviewRebuilt(_, ResizeAlgorithm::Nearest, done)]
            if matches!(done.result, Err(crate::worker::Failure::Cancelled))),
        "{messages:?}"
    );
}

#[test]
fn loading_a_file_stops_a_running_rebuild() {
    let mut state = with_stand_in(state_with_svg_source(), NEVER_ENDS, 60_000);
    let rebuild = update(
        &mut state,
        Message::AlgorithmChanged(ResizeAlgorithm::Nearest),
    );
    let stop = state.rebuild_stop.clone().expect("a rebuild runs");
    let running = in_the_background(rebuild);
    let pid = started(&stop);

    let _load = update(&mut state, Message::FileDropped(PathBuf::from("b.svg")));
    assert!(
        gone_within(pid, Duration::from_secs(3)),
        "the rebuild is gone"
    );
    assert!(state.rebuild_stop.is_none());
    let _ = running.join();
}

/// The race of RFC 046 job S3: file B loads while the source is still A; the user picks another
/// algorithm and then the first again, so a rebuild for A (algorithm Y) is running when B's answer,
/// made with Y, comes. The answer starts no rebuild, so it must stop the running one, and a late
/// answer of that rebuild must not become B's previews.
fn a_rebuild_runs_during_the_load_of(
    b: &str,
) -> (AppState, std::thread::JoinHandle<Vec<Message>>, u32) {
    let mut state = with_stand_in(state_with_svg_source(), NEVER_ENDS, 60_000);
    let _load = update(&mut state, Message::FileDropped(PathBuf::from(b)));
    let _x = update(
        &mut state,
        Message::AlgorithmChanged(ResizeAlgorithm::Nearest),
    );
    let y = update(
        &mut state,
        Message::AlgorithmChanged(logolig_core::ExportPlan::default().algorithm),
    );
    let stop = state.rebuild_stop.clone().expect("a rebuild runs");
    let running = in_the_background(y);
    let pid = started(&stop);
    (state, running, pid)
}

fn the_late_answer_for_a(state: &mut AppState) {
    let job = state.job_id;
    let late = Message::PreviewRebuilt(
        PathBuf::from("logo.svg"),
        logolig_core::ExportPlan::default().algorithm,
        crate::worker::Finished {
            job,
            result: Ok(crate::worker::Outcome {
                kind: logolig_core::SourceKind::Svg,
                ingested: None,
                analysis: None,
                preview: Some(Ok(super::support::previews(0xff))),
                conversion: None,
            }),
        },
    );
    let _ = update(state, late);
}

#[test]
fn the_answer_for_an_svg_stops_a_running_rebuild_of_the_older_file() {
    let (mut state, running, pid) = a_rebuild_runs_during_the_load_of("b.svg");
    let job = state.job_id;
    let _cards = update(
        &mut state,
        super::support::finished(job, Ok(super::support::svg_outcome("b.svg"))),
    );
    assert!(
        gone_within(pid, Duration::from_secs(3)),
        "the rebuild for A is gone"
    );
    assert!(state.rebuild_stop.is_none(), "and its slot is empty");
    let _ = running.join();
    the_late_answer_for_a(&mut state);
    let cache = state.preview_cache.as_ref().expect("B's own previews");
    assert_eq!(cache.source_path, std::path::Path::new("b.svg"));
    assert_eq!(cache.icon_120.pixels[3], 0x80, "B's picture, not A's");
}

#[test]
fn the_answer_for_a_raster_file_stops_a_running_rebuild_of_the_older_file() {
    let (mut state, running, pid) = a_rebuild_runs_during_the_load_of("b.png");
    let job = state.job_id;
    let _tasks = update(
        &mut state,
        super::support::finished(job, Ok(super::support::raster_outcome())),
    );
    assert!(
        gone_within(pid, Duration::from_secs(3)),
        "the rebuild for A is gone"
    );
    assert!(state.rebuild_stop.is_none(), "and its slot is empty");
    let _ = running.join();
    the_late_answer_for_a(&mut state);
    assert!(state.preview_cache.is_none(), "A's picture is not B's");
}

/// A worker is never left behind by a request that was stopped before it started: nothing starts.
#[test]
fn a_task_that_is_never_run_starts_no_worker() {
    let log = TempFile::with("starts.log", b"");
    let mut state = AppState::default();
    state.worker.program = sh("echo started >> \"$1\"", &[&log.0]);
    let _ = update(&mut state, Message::FileDropped(PathBuf::from("a.svg")));
    let _ = update(&mut state, Message::FileDropped(PathBuf::from("b.svg")));
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(std::fs::read_to_string(&log.0).expect("the log"), "");
}

/// A request that was stopped before its task was run ends as stopped, and no worker is started for
/// it: the stop is seen first thing (no process id is ever made).
#[test]
fn a_request_stopped_before_it_starts_starts_no_worker() {
    let mut state = with_stand_in(AppState::default(), NEVER_ENDS, 60_000);
    let first = update(&mut state, Message::FileDropped(PathBuf::from("a.svg")));
    let stop = state.load_stop.clone().expect("a load runs");
    let _second = update(&mut state, Message::FileDropped(PathBuf::from("b.svg")));
    only_a_stopped_ending(&run_task(first));
    assert_eq!(stop.pid(), None, "no worker was started");
}

// ---- what the screen shows when a worker ends in each way ------------------------------------

fn ends_with(script: &str, time_ms: u64) -> AppState {
    let mut state = with_stand_in(loading("a.svg"), script, time_ms);
    // `loading` started the request with the default program: start it again with the stand-in.
    let task = update(&mut state, Message::FileDropped(PathBuf::from("a.svg")));
    apply(&mut state, run_task(task));
    state
}

#[test]
fn a_worker_that_runs_too_long_gives_the_complexity_sentence() {
    let state = ends_with(NEVER_ENDS, 300);
    assert_eq!(state.screen, Screen::Empty);
    assert_eq!(
        only_toast_body(&state),
        state.translator.t(MessageKey::ToastSvgTooComplexBody)
    );
}

#[test]
fn a_worker_that_dies_gives_the_complexity_sentence() {
    let state = ends_with("exit 3", 10_000);
    assert_eq!(
        only_toast_body(&state),
        state.translator.t(MessageKey::ToastSvgTooComplexBody)
    );
}

#[test]
fn a_worker_that_says_nothing_or_nonsense_gives_the_could_not_run_sentence() {
    for script in ["exit 0", "echo this is not an answer"] {
        let state = ends_with(script, 10_000);
        assert_eq!(state.screen, Screen::Empty, "{script}");
        assert_eq!(
            only_toast_body(&state),
            state.translator.t(MessageKey::ToastSvgNotRunBody),
            "{script}"
        );
    }
}

#[test]
fn a_worker_that_cannot_be_started_gives_the_could_not_run_sentence() {
    let mut state = AppState::default();
    state.worker.program = Program::new(PathBuf::from("/nonexistent/logolig"), []);
    let task = update(&mut state, Message::FileDropped(PathBuf::from("a.svg")));
    apply(&mut state, run_task(task));
    assert_eq!(
        only_toast_body(&state),
        state.translator.t(MessageKey::ToastSvgNotRunBody)
    );
}
