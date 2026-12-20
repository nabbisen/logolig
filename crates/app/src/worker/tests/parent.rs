//! The program's side against stand-in workers (`sh -c`, so Unix only; on other platforms these
//! cases are covered by the real worker in `real.rs`, which is also compiled out there: see the
//! report of job S1).
//!
//! Each case ends the request with **one** error and never hangs.

#![cfg(unix)]

use std::time::{Duration, Instant};

use logolig_core::AppError;

use crate::worker::answer::{Outcome, Reply};
use crate::worker::request::{Request, Source, Work};
use crate::worker::run::Failure;
use crate::worker::wire::Bad;

use super::support::{
    TempFile, exists, gone_within, limits_ms, plain_request, run_to_the_end, sh, start,
};

/// Runs the stand-in and returns how it ended and how long that took.
fn ends(script: &str, request: Request, time_ms: u64) -> (Result<Outcome, Failure>, Duration) {
    let began = Instant::now();
    let finished = run_to_the_end(sh(script, &[]), request, 1, limits_ms(time_ms));
    (finished.result, began.elapsed())
}

fn quick(script: &str) -> Failure {
    let (result, took) = ends(script, plain_request(), 3000);
    assert!(took < Duration::from_secs(2), "took {took:?}");
    result.expect_err("no answer")
}

#[test]
fn a_worker_that_never_answers_is_stopped_at_the_time_limit() {
    let (result, took) = ends("cat >/dev/null", plain_request(), 300);
    assert!(matches!(result, Err(Failure::TooLong)), "{result:?}");
    assert!(took >= Duration::from_millis(300), "{took:?}");
    assert!(took < Duration::from_secs(2), "{took:?}");
}

#[test]
fn a_worker_that_never_reads_cannot_hold_the_limits_hostage() {
    // A request bigger than a pipe holds, to a worker that does not read.
    let big = Request {
        source: Source::Asset {
            path: "big.svg".into(),
            raw: std::sync::Arc::from(vec![b' '; 4 * 1024 * 1024]),
        },
        work: Work::default(),
    };
    let (result, took) = ends("exec sleep 30", big, 300);
    assert!(matches!(result, Err(Failure::TooLong)), "{result:?}");
    assert!(took < Duration::from_secs(2), "{took:?}");
}

#[test]
fn a_worker_that_aborts_is_a_worker_that_died() {
    // `ulimit -c 0`: no core file is left on the machine by this test.
    let failure = quick("ulimit -c 0; kill -ABRT $$");
    assert!(
        matches!(&failure, Failure::Died(how) if how.contains("signal")),
        "{failure:?}"
    );
}

#[test]
fn a_worker_killed_by_a_signal_is_a_worker_that_died() {
    let failure = quick("kill -KILL $$");
    assert!(
        matches!(&failure, Failure::Died(how) if how.contains("signal")),
        "{failure:?}"
    );
}

#[test]
fn a_worker_that_panics_or_exits_with_an_error_is_a_worker_that_died() {
    // 101 is the exit code of a Rust panic.
    for code in [101, 1] {
        let failure = quick(&format!("exit {code}"));
        assert!(
            matches!(&failure, Failure::Died(how) if how.contains(&code.to_string())),
            "{failure:?}"
        );
    }
}

#[test]
fn a_worker_that_says_nothing_and_exits_cleanly_gave_no_answer() {
    assert!(matches!(quick("exit 0"), Failure::NoAnswer));
}

#[test]
fn an_answer_that_is_not_an_answer_is_a_bad_answer() {
    let failure = quick("printf 'this is not an answer'");
    assert!(
        matches!(failure, Failure::BadAnswer(Bad::Magic)),
        "{failure:?}"
    );
}

#[test]
fn an_answer_cut_short_is_a_bad_answer() {
    // The header promises 100 bytes and 3 follow; and a header cut in two.
    let failure = quick(r"printf 'LGWA\144\000\000\000abc'");
    assert!(
        matches!(failure, Failure::BadAnswer(Bad::Truncated)),
        "{failure:?}"
    );
    let failure = quick(r"printf 'LGW'");
    assert!(
        matches!(failure, Failure::BadAnswer(Bad::Truncated)),
        "{failure:?}"
    );
}

#[test]
fn an_answer_that_promises_four_gigabytes_is_refused_and_the_worker_stopped() {
    // The worker then waits for ever; it is killed as soon as the header has been read.
    let began = Instant::now();
    let finished = run_to_the_end(
        sh(r"printf 'LGWA\377\377\377\377'; exec sleep 30", &[]),
        plain_request(),
        1,
        limits_ms(5000),
    );
    assert!(
        matches!(finished.result, Err(Failure::BadAnswer(Bad::TooLong))),
        "{:?}",
        finished.result
    );
    assert!(
        began.elapsed() < Duration::from_secs(2),
        "{:?}",
        began.elapsed()
    );
}

#[test]
fn an_answer_with_a_body_that_does_not_fit_is_a_bad_answer() {
    // A well-framed body whose first byte (the tag) names nothing.
    let failure = quick(r"printf 'LGWA\001\000\000\000\007'");
    assert!(
        matches!(failure, Failure::BadAnswer(Bad::Tag)),
        "{failure:?}"
    );
}

#[test]
fn a_good_answer_is_heard_and_a_failure_keeps_its_variant() {
    let done = Reply::Done(Outcome {
        kind: logolig_core::SourceKind::Svg,
        ingested: None,
        analysis: Some(logolig_core::services::svg::analyze(b"<svg/>")),
        preview: None,
        conversion: None,
    });
    let file = TempFile::with("done.bin", &done.encode().expect("fits"));
    let finished = run_to_the_end(
        sh("cat \"$1\"", &[&file.0]),
        plain_request(),
        41,
        limits_ms(5000),
    );
    assert_eq!(
        finished.job, 41,
        "the job number comes back with the answer"
    );
    let outcome = finished.result.expect("an outcome");
    assert!(outcome.analysis.is_some());

    let failed = Reply::Failed(AppError::io("logo.svg", "denied"));
    let file = TempFile::with("failed.bin", &failed.encode().expect("fits"));
    let finished = run_to_the_end(
        sh("cat \"$1\"", &[&file.0]),
        plain_request(),
        1,
        limits_ms(5000),
    );
    assert!(
        matches!(&finished.result, Err(Failure::Work(AppError::Io { path, cause })) if path == "logo.svg" && cause == "denied"),
        "{:?}",
        finished.result
    );
}

#[test]
fn a_worker_that_answers_and_then_hangs_is_not_waited_for() {
    let done = Reply::Failed(AppError::export("done"));
    let file = TempFile::with("then-hangs.bin", &done.encode().expect("fits"));
    let began = Instant::now();
    let running = start(
        sh("cat \"$1\"; exec sleep 30", &[&file.0]),
        plain_request(),
        1,
        limits_ms(10_000),
    );
    let stop = running.stop_handle();
    let finished = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("runtime")
        .block_on(running.finished());
    assert!(matches!(
        finished.result,
        Err(Failure::Work(AppError::Export { .. }))
    ));
    assert!(
        began.elapsed() < Duration::from_secs(2),
        "{:?}",
        began.elapsed()
    );
    let pid = stop.pid().expect("the worker started");
    assert!(
        gone_within(pid, Duration::from_secs(2)),
        "the worker was left running"
    );
}

#[test]
fn cancel_is_a_kill_with_no_message_and_leaves_nothing() {
    let running = start(
        sh("cat >/dev/null", &[]),
        plain_request(),
        5,
        limits_ms(60_000),
    );
    let stop = running.stop_handle();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("runtime");
    std::thread::sleep(Duration::from_millis(150));
    let pid = stop.pid().expect("the worker started");
    assert!(exists(pid));
    let asked = Instant::now();
    stop.stop();
    let finished = runtime.block_on(running.finished());
    assert!(
        matches!(finished.result, Err(Failure::Cancelled)),
        "{:?}",
        finished.result
    );
    assert_eq!(finished.job, 5);
    assert!(
        asked.elapsed() < Duration::from_millis(500),
        "{:?}",
        asked.elapsed()
    );
    assert!(
        !exists(pid),
        "the worker is gone when the request has ended"
    );
}

#[test]
fn each_request_has_its_own_stop() {
    let a = start(
        sh("sleep 0.3; exit 0", &[]),
        plain_request(),
        1,
        limits_ms(10_000),
    );
    let b = start(
        sh("cat >/dev/null", &[]),
        plain_request(),
        2,
        limits_ms(10_000),
    );
    let (stop_a, stop_b) = (a.stop_handle(), b.stop_handle());
    std::thread::sleep(Duration::from_millis(100));
    stop_b.stop();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("runtime");
    let (a, b) = runtime.block_on(async { (a.finished().await, b.finished().await) });
    assert!(matches!(b.result, Err(Failure::Cancelled)));
    // `a` ran to its own end: no answer from `sleep`, not a cancel.
    assert!(matches!(a.result, Err(Failure::NoAnswer)), "{:?}", a.result);
    drop(stop_a);
}

#[cfg(target_os = "linux")]
#[test]
fn a_worker_over_the_memory_limit_is_stopped_and_one_within_it_is_not() {
    let mut tight = limits_ms(10_000);
    // A limit below what any process holds: the check, the kill and the report are exercised.
    tight.memory_kib = 1;
    let began = Instant::now();
    let finished = run_to_the_end(sh("exec sleep 30", &[]), plain_request(), 1, tight);
    assert!(
        matches!(finished.result, Err(Failure::TooMuchMemory)),
        "{:?}",
        finished.result
    );
    assert!(
        began.elapsed() < Duration::from_secs(2),
        "{:?}",
        began.elapsed()
    );

    // The standard limit (1 GiB) does not stop a small worker that answers.
    let done = Reply::Failed(AppError::export("fine"));
    let file = TempFile::with("within.bin", &done.encode().expect("fits"));
    let finished = run_to_the_end(
        sh("cat \"$1\"", &[&file.0]),
        plain_request(),
        1,
        limits_ms(5000),
    );
    assert!(
        matches!(finished.result, Err(Failure::Work(_))),
        "{:?}",
        finished.result
    );
}
