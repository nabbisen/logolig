//! Where the ingest work runs (RFC 030, RFC 045 S4). The observation is which thread does the
//! analysis, never how long it takes.

use super::*;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"></svg>"#;

/// A current-thread runtime: its one thread is the thread of `block_on`, and it starts a thread
/// only for the blocking pool. The counter is the number of threads the runtime started.
fn runtime() -> (tokio::runtime::Runtime, Arc<AtomicUsize>) {
    let started = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&started);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .on_thread_start(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        })
        .build()
        .expect("a current-thread runtime should build");
    (runtime, started)
}

fn svg_file(dir: &tempfile_dir::Dir) -> PathBuf {
    let path = dir.path().join("logo.svg");
    std::fs::write(&path, SVG).expect("the fixture should be written");
    path
}

/// The directory of a test, removed at the end (`tempfile` is not a dependency of this crate).
mod tempfile_dir {
    use std::path::{Path, PathBuf};

    pub struct Dir(PathBuf);

    impl Dir {
        pub fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("logolig-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("the directory should be created");
            Self(path)
        }

        pub fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

/// The thread that analyses an SVG file is a thread of the blocking pool, not the thread that
/// runs the executor. Red before S4: the analysis ran on the executor's thread, after the read.
#[test]
fn the_analysis_runs_on_the_blocking_pool() {
    let dir = tempfile_dir::Dir::new("ingest-pool");
    let path = svg_file(&dir);
    let (runtime, started) = runtime();
    let executor_thread = std::thread::current().id();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&seen);

    let ingested = runtime
        .block_on(ingest_with(path, move |path, raw| {
            record.lock().unwrap().push(std::thread::current().id());
            analyse(path, raw)
        }))
        .expect("the fixture is an SVG");

    assert_eq!(ingested.asset.intrinsic_size, Some((8, 8)));
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 1, "the analysis runs once");
    assert_ne!(
        seen[0], executor_thread,
        "the analysis ran on the executor's thread, not on the blocking pool"
    );
    assert_eq!(
        started.load(Ordering::SeqCst),
        1,
        "the read and the analysis are one job on the blocking pool"
    );
}

/// The real entry point still reads and analyses a file: the same answer as before.
#[test]
fn ingest_noted_reads_and_analyses_a_file() {
    let dir = tempfile_dir::Dir::new("ingest-real");
    let path = svg_file(&dir);
    let (runtime, started) = runtime();

    let ingested = runtime
        .block_on(ingest_noted(path.clone()))
        .expect("the fixture is an SVG");

    assert_eq!(ingested.asset.kind, SourceKind::Svg);
    assert_eq!(ingested.asset.intrinsic_size, Some((8, 8)));
    assert_eq!(ingested.asset.path, path);
    assert_eq!(started.load(Ordering::SeqCst), 1, "one blocking job");
}

/// An analysis that panics is the same error as a read that did not finish; the path is the file
/// name, never the directory.
#[test]
fn a_panic_in_the_job_is_the_read_did_not_finish_error() {
    let dir = tempfile_dir::Dir::new("ingest-panic");
    let path = svg_file(&dir);
    let (runtime, _) = runtime();

    let err = runtime
        .block_on(ingest_with(path, |_, _| panic!("boom in the analysis")))
        .expect_err("a panic is an error");

    let message = err.to_string();
    assert!(
        message.contains("the read did not finish"),
        "unexpected error: {message}"
    );
    assert!(message.contains("logo.svg"), "unexpected error: {message}");
    assert!(
        !message.contains("logolig-ingest-panic"),
        "the directory leaked: {message}"
    );
}

/// A read error is unchanged: the file is not there.
#[test]
fn a_missing_file_is_the_same_read_error() {
    let dir = tempfile_dir::Dir::new("ingest-missing");
    let path = dir.path().join("absent.svg");
    let (runtime, _) = runtime();

    let err = runtime
        .block_on(ingest_noted(path))
        .expect_err("there is no such file");

    assert!(matches!(err, AppError::Io { .. }), "unexpected: {err:?}");
}
