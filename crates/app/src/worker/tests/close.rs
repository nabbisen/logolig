//! What happens to a worker when the program's end comes first (RFC 046, job S1): a runtime dropped
//! while a worker runs (the window closes during a conversion), and a parent killed with `kill -9`.
//!
//! Each case needs a process that ends, so the test starts **the test binary itself** as that
//! process, running one `#[ignore]`d test (`inner_*`), and watches it from outside. The `inner_*`
//! tests do nothing useful when run on their own: they print a line for the outer test to read.

#![cfg(unix)]

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::worker::run::start;

use super::support::{TempFile, gone_within, heavy_svg, limits_ms, plain_request, real_worker, sh};

/// The name libtest knows a test of this module by.
fn test_name(name: &str) -> String {
    let module = module_path!();
    let inside = module.split_once("::").map_or(module, |(_, rest)| rest);
    format!("{inside}::{name}")
}

/// Starts the test binary as the parent and returns it with the lines it prints.
fn start_inner(name: &str) -> (Child, mpsc::Receiver<String>) {
    let mut inner = Command::new(std::env::current_exe().expect("the test binary"))
        .args([
            &test_name(name),
            "--ignored",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("the inner test process");
    let output = inner.stdout.take().expect("its output");
    let (sender, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    (inner, lines)
}

/// The first line that has `key`, waiting up to `within`.
fn wait_for_line(lines: &mpsc::Receiver<String>, key: &str, within: Duration) -> Option<String> {
    let until = Instant::now() + within;
    while let Some(left) = until.checked_duration_since(Instant::now()) {
        match lines.recv_timeout(left) {
            Ok(line) if line.contains(key) => return Some(line),
            Ok(_) => {}
            Err(_) => return None,
        }
    }
    None
}

/// The word after `key` in a line.
fn value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let at = line.find(key)?;
    line[at + key.len()..].split_whitespace().next()
}

#[test]
#[ignore = "run by `a_runtime_dropped_while_a_worker_runs_returns_at_once`"]
fn inner_drop_a_runtime_while_a_worker_runs() {
    // A worker that ends when its standard input closes, as the real one does.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .expect("runtime");
    let pid = runtime.block_on(async {
        let running = start(
            sh("cat >/dev/null", &[]),
            plain_request(),
            1,
            limits_ms(600_000),
        );
        let stop = running.stop_handle();
        // The application awaits the answer on the runtime, as `Task::perform` will.
        tokio::spawn(async move {
            let _ = running.finished().await;
        });
        tokio::time::sleep(Duration::from_millis(300)).await;
        stop.pid().expect("the worker started")
    });
    let dropping = Instant::now();
    drop(runtime);
    println!(
        "inner dropped_ms={} pid={pid}",
        dropping.elapsed().as_millis()
    );
}

#[test]
fn a_runtime_dropped_while_a_worker_runs_returns_at_once_and_the_worker_goes() {
    let (mut inner, lines) = start_inner("inner_drop_a_runtime_while_a_worker_runs");
    let Some(line) = wait_for_line(&lines, "dropped_ms=", Duration::from_secs(10)) else {
        let _ = inner.kill();
        let _ = inner.wait();
        panic!("the runtime did not return: it waits for the worker");
    };
    let dropped = value(&line, "dropped_ms=").expect("a number");
    let pid: u32 = value(&line, "pid=")
        .expect("a process id")
        .parse()
        .expect("a number");
    let _ = inner.wait();
    let millis: u128 = dropped.parse().expect("a number");
    assert!(millis < 250, "the runtime took {millis} ms to drop");
    // The parent has exited: its end of the pipe is closed and the worker ends itself.
    assert!(
        gone_within(pid, Duration::from_secs(3)),
        "the worker {pid} outlived the program"
    );
}

#[test]
#[ignore = "run by `a_parent_killed_with_kill_9_leaves_no_worker`"]
fn inner_a_parent_with_workers_running() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("runtime");
    // Two stand-ins that end at end of file, and the real worker busy with a heavy file.
    let heavy = super::support::heavy_svg(100, 20);
    let heavy_request = crate::worker::request::Request {
        source: crate::worker::request::Source::Asset {
            path: "heavy.svg".into(),
            raw: std::sync::Arc::from(heavy),
        },
        work: crate::worker::request::Work {
            convert: Some(logolig::ExportPlan::default()),
            ..Default::default()
        },
    };
    let runs = [
        start(
            sh("cat >/dev/null", &[]),
            plain_request(),
            1,
            limits_ms(600_000),
        ),
        start(
            sh("cat >/dev/null", &[]),
            plain_request(),
            2,
            limits_ms(600_000),
        ),
        start(real_worker(), heavy_request, 3, limits_ms(600_000)),
    ];
    std::thread::sleep(Duration::from_millis(500));
    let pids: Vec<String> = runs
        .iter()
        .map(|run| run.stop_handle().pid().expect("started").to_string())
        .collect();
    println!("inner workers={}", pids.join(","));
    // Wait to be killed.
    runtime.block_on(async {
        for run in runs {
            let _ = run.finished().await;
        }
    });
}

#[test]
fn a_parent_killed_with_kill_9_leaves_no_worker() {
    let (mut inner, lines) = start_inner("inner_a_parent_with_workers_running");
    let line = wait_for_line(&lines, "workers=", Duration::from_secs(10));
    let pids: Vec<u32> = line
        .as_deref()
        .and_then(|line| value(line, "workers="))
        .unwrap_or_default()
        .split(',')
        .filter_map(|pid| pid.parse().ok())
        .collect();
    assert_eq!(
        pids.len(),
        3,
        "the parent did not start its workers: {line:?}"
    );
    // `Child::kill` is SIGKILL on Unix: nothing in the parent runs after it.
    inner.kill().expect("kill -9 of the parent");
    let _ = inner.wait();
    for pid in pids {
        assert!(
            gone_within(pid, Duration::from_secs(3)),
            "the worker {pid} is still running after the parent was killed"
        );
    }
}

#[test]
fn the_test_helpers_are_used() {
    // Keeps the shared helpers of this module honest on a platform where the cases above are
    // compiled out; here it only checks that a temporary file and a heavy file can be made.
    let file = TempFile::with("close-helper", b"x");
    assert!(file.0.exists());
    assert!(heavy_svg(1, 1).len() > 1000);
}
