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

/// The cards of a worker's answer are made from the artifacts it delivered, and the thumbnails are
/// decoded there: that is work for the blocking pool, never for the thread that draws the window. The
/// observation is which pool runs it: a current-thread runtime starts a thread only for the blocking
/// pool.
#[test]
fn the_result_cards_of_a_worker_answer_are_made_on_the_blocking_pool() {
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
    let artifacts = vec![InMemoryArtifact {
        relative_path: PathBuf::from("favicon-snippet.html"),
        bytes: b"<link rel=\"icon\" href=\"/favicon.ico\">".to_vec(),
    }];

    let mut stream = iced_test::runtime::task::into_stream(collect_task(artifacts, 7))
        .expect("the task has work");
    let action = runtime.block_on(stream.next()).expect("one message");

    let iced_test::runtime::Action::Output(Message::ConvertCompleted(job, Ok(assets))) = action
    else {
        panic!("the task should deliver the cards");
    };
    assert_eq!(job, 7);
    assert_eq!(assets.items.len(), 1);
    assert_eq!(assets.items[0].file_name, "favicon-snippet.html");
    assert_eq!(
        pool_threads.load(Ordering::SeqCst),
        1,
        "the cards were made on the executor thread, not on the blocking pool"
    );
}

/// An artifact whose path is not a plain relative one ends the request with the error, as for the
/// program's own conversion: nothing unsafe reaches a ZIP entry name.
#[test]
fn an_artifact_with_an_unsafe_path_ends_in_an_error() {
    let artifacts = vec![InMemoryArtifact {
        relative_path: PathBuf::from("../escape.png"),
        bytes: Vec::new(),
    }];
    use iced_test::futures::futures::StreamExt as _;
    let mut stream = iced_test::runtime::task::into_stream(collect_task(artifacts, 1))
        .expect("the task has work");
    let action = runtime().block_on(stream.next()).expect("one message");
    assert!(
        matches!(
            action,
            iced_test::runtime::Action::Output(Message::ConvertCompleted(1, Err(_)))
        ),
        "the path is refused"
    );
}
