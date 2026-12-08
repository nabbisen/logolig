//! `run_blocking` (RFC 030): CPU-bound work runs off the async executor, and a failed or
//! panicking job becomes an `AppError`, never a silent loss or a panic on the UI side.

use super::*;

use std::sync::mpsc;
use std::time::Duration;

fn runtime() -> tokio::runtime::Runtime {
    // One executor thread on purpose: if the job blocked it, the other task could not run.
    tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("a current-thread runtime should build")
}

#[test]
fn the_value_of_the_job_is_returned() {
    let out = runtime().block_on(run_blocking("test", || Ok(41 + 1)));
    assert_eq!(out.expect("job succeeds"), 42);
}

#[test]
fn an_error_of_the_job_is_passed_on_unchanged() {
    let out: Result<(), AppError> = runtime().block_on(run_blocking("test", || {
        Err(AppError::export("the job said no"))
    }));
    let err = out.expect_err("job fails");
    assert!(err.to_string().contains("the job said no"), "{err}");
}

#[test]
fn a_panic_in_the_job_becomes_an_error() {
    let out: Result<(), AppError> =
        runtime().block_on(run_blocking("conversion", || panic!("boom in the job")));
    let err = out.expect_err("a panic must not be swallowed or propagated");
    let text = err.to_string();
    assert!(text.contains("conversion task failed"), "{text}");
}

#[test]
fn the_job_runs_on_another_thread_than_the_caller() {
    let caller = std::thread::current().id();
    let job_thread = runtime()
        .block_on(run_blocking("test", || Ok(std::thread::current().id())))
        .expect("job succeeds");
    assert_ne!(job_thread, caller);
}

#[test]
fn a_blocked_job_does_not_stop_the_executor() {
    // The job waits for a message that only another *task on the same single-threaded
    // executor* sends. If the job blocked the executor, that task could never run and the
    // job would time out (the 10 s limit only keeps a failing run from hanging).
    let (tx, rx) = mpsc::channel::<()>();
    let out = runtime().block_on(async move {
        let job = tokio::spawn(run_blocking("test", move || {
            Ok(rx.recv_timeout(Duration::from_secs(10)).is_ok())
        }));
        tokio::task::yield_now().await;
        tx.send(()).expect("the job is still waiting");
        job.await.expect("the job task joins")
    });
    assert!(
        out.expect("job succeeds"),
        "the executor was blocked by the job"
    );
}

/// The SVG analysis parses the whole file, which for a complex drawing takes seconds: its task
/// must do that on the blocking pool. The observation is which pool runs it, not how long it takes:
/// a current-thread runtime starts a thread only for the blocking pool.
#[test]
fn the_svg_analysis_task_runs_on_the_blocking_pool() {
    use iced_test::futures::futures::StreamExt as _;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let pool_threads = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&pool_threads);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .on_thread_start(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        })
        .build()
        .expect("a current-thread runtime should build");
    let svg =
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><text>a</text></svg>"#;
    let asset = logolig::services::ingest::ingest_bytes("logo.svg", svg.as_bytes().to_vec())
        .expect("the fixture is an SVG");

    let mut stream = iced_test::runtime::task::into_stream(analyze_svg_task(Arc::new(asset), 7))
        .expect("the task has work");
    let action = runtime.block_on(stream.next()).expect("one message");

    let iced_test::runtime::Action::Output(Message::SvgAnalyzed(job, path, report)) = action else {
        panic!("the task should deliver the analysis");
    };
    assert_eq!(job, 7);
    assert_eq!(path, PathBuf::from("logo.svg"));
    assert!(report.has_text, "the analysis really ran on the file");
    assert_eq!(
        pool_threads.load(Ordering::SeqCst),
        1,
        "the analysis ran on the executor thread, not on the blocking pool"
    );
}

#[test]
fn an_analysis_that_panics_gives_the_empty_report() {
    let report = runtime().block_on(analysis_report(|| panic!("boom in the analysis")));
    assert_eq!(report, SvgReport::default());
}
