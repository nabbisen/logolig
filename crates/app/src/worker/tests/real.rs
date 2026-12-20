//! The program's side against the real worker: the built `logolig`, started as the application will
//! start it (RFC 046, job S1). What a stand-in cannot show: the same answers as the library gives,
//! the limits on real work, and the worker's own behaviour.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use logolig_core::{AppError, ExportPlan, SourceAsset, SourceKind};

#[cfg(target_os = "linux")]
use crate::worker::limits::Limits;
use crate::worker::request::{Request, Source, Work};
use crate::worker::run::{Failure, Program};
use crate::worker::wire::Bad;

use super::support::{
    TempFile, heavy_svg, limits_ms, real_worker, run_to_the_end, start, svg_request, tiny_svg,
};

#[cfg(target_os = "linux")]
use super::support::{pattern_tile, skewed_filter_svg};

#[cfg(unix)]
use super::support::gone_within;

fn asset_request(svg: Vec<u8>, work: Work) -> Request {
    Request {
        source: Source::Asset {
            path: PathBuf::from("logo.svg"),
            raw: Arc::from(svg),
        },
        work,
    }
}

#[test]
fn the_real_worker_answers_what_the_library_answers() {
    let finished = run_to_the_end(real_worker(), svg_request(), 3, limits_ms(20_000));
    assert_eq!(finished.job, 3);
    let outcome = finished.result.expect("an outcome");
    let asset = SourceAsset {
        path: PathBuf::from("logo.svg"),
        kind: SourceKind::Svg,
        raw: Arc::from(tiny_svg()),
        intrinsic_size: None,
    };
    let direct = logolig_core::services::exporter::run_in_memory(&asset, &ExportPlan::default())
        .expect("a conversion");
    let artifacts = outcome.conversion.expect("conversion").expect("done");
    assert_eq!(artifacts.len(), direct.len());
    for (got, want) in artifacts.iter().zip(&direct) {
        assert_eq!(
            (&got.relative_path, &got.bytes),
            (&want.relative_path, &want.bytes)
        );
    }
    let direct = logolig_core::services::preview::build_preview(&asset, Default::default())
        .expect("previews");
    let previews = outcome.preview.expect("previews").expect("built");
    assert_eq!(previews.icon_120.pixels, direct.icon_120.pixels);
    assert_eq!(
        outcome.analysis,
        Some(logolig_core::services::svg::analyze(&asset.raw))
    );
}

#[test]
fn the_real_worker_reads_a_file_itself_and_rebuilds_a_missing_one_as_the_same_error() {
    let file = TempFile::with("real.svg", &tiny_svg());
    let request = Request {
        source: Source::Path(file.0.clone()),
        work: Work::default(),
    };
    let outcome = run_to_the_end(real_worker(), request, 1, limits_ms(20_000))
        .result
        .expect("an outcome");
    assert_eq!(outcome.ingested.expect("ingested").asset.path, file.0);

    let missing = Request {
        source: Source::Path(std::env::temp_dir().join("logolig-worker-test-missing.svg")),
        work: Work::default(),
    };
    let result = run_to_the_end(real_worker(), missing, 1, limits_ms(20_000)).result;
    assert!(
        matches!(&result, Err(Failure::Work(AppError::Io { path, .. })) if path == "logolig-worker-test-missing.svg"),
        "{result:?}"
    );
}

#[test]
fn a_heavy_file_is_stopped_at_the_time_limit_and_the_worker_goes() {
    let request = asset_request(
        heavy_svg(100, 20),
        Work {
            convert: Some(ExportPlan::default()),
            ..Work::default()
        },
    );
    let running = start(real_worker(), request, 1, limits_ms(500));
    let stop = running.stop_handle();
    let began = Instant::now();
    let finished = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("runtime")
        .block_on(running.finished());
    assert!(
        matches!(finished.result, Err(Failure::TooLong)),
        "{:?}",
        finished.result
    );
    assert!(
        began.elapsed() < Duration::from_secs(5),
        "{:?}",
        began.elapsed()
    );
    #[cfg(unix)]
    assert!(gone_within(
        stop.pid().expect("started"),
        Duration::from_secs(2)
    ));
    let _ = stop;
}

#[test]
fn cancel_stops_a_worker_that_is_busy() {
    let request = asset_request(
        heavy_svg(100, 20),
        Work {
            convert: Some(ExportPlan::default()),
            ..Work::default()
        },
    );
    let running = start(real_worker(), request, 9, limits_ms(120_000));
    let stop = running.stop_handle();
    std::thread::sleep(Duration::from_millis(500));
    let asked = Instant::now();
    stop.stop();
    let finished = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("runtime")
        .block_on(running.finished());
    assert!(
        matches!(finished.result, Err(Failure::Cancelled)),
        "{:?}",
        finished.result
    );
    assert!(
        asked.elapsed() < Duration::from_secs(1),
        "{:?}",
        asked.elapsed()
    );
    #[cfg(unix)]
    assert!(gone_within(
        stop.pid().expect("started"),
        Duration::from_secs(1)
    ));
}

/// The pattern tile (the architect's probe: 246 bytes, 1.57 GB on resvg 0.50 and 0.51) under the
/// program's own limits: it is stopped at the memory limit in about half a second. It stays heavy
/// when resvg changes, so this is the test that holds the claim.
#[cfg(target_os = "linux")]
#[test]
fn a_pattern_tile_is_stopped_at_the_standard_memory_limit_in_about_half_a_second() {
    let request = asset_request(
        pattern_tile(),
        Work {
            convert: Some(ExportPlan::default()),
            ..Work::default()
        },
    );
    let running = start(real_worker(), request, 1, Limits::standard());
    let stop = running.stop_handle();
    let began = Instant::now();
    let finished = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("runtime")
        .block_on(running.finished());
    assert!(
        matches!(finished.result, Err(Failure::TooMuchMemory)),
        "{:?}",
        finished.result
    );
    assert!(
        began.elapsed() < Duration::from_secs(10),
        "{:?}",
        began.elapsed()
    );
    assert!(gone_within(
        stop.pid().expect("started"),
        Duration::from_secs(2)
    ));
}

/// A second shape, of a different kind: a filter on a skewed group (0.4 KB, about 1 GB on resvg
/// 0.51), under a limit of 200 MiB. (The flood-only filter shape this test held until job F is 30 MB
/// on resvg 0.51, so it no longer shows a limit at work; the pattern tile above stays.)
#[cfg(target_os = "linux")]
#[test]
fn a_skewed_filter_is_stopped_at_a_small_memory_limit() {
    let request = asset_request(
        skewed_filter_svg(),
        Work {
            convert: Some(ExportPlan::default()),
            ..Work::default()
        },
    );
    let mut limits = limits_ms(60_000);
    limits.memory_kib = 200 * 1024;
    let running = start(real_worker(), request, 1, limits);
    let stop = running.stop_handle();
    let began = Instant::now();
    let finished = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("runtime")
        .block_on(running.finished());
    assert!(
        matches!(finished.result, Err(Failure::TooMuchMemory)),
        "{:?}",
        finished.result
    );
    assert!(
        began.elapsed() < Duration::from_secs(20),
        "{:?}",
        began.elapsed()
    );
    assert!(gone_within(
        stop.pid().expect("started"),
        Duration::from_secs(2)
    ));
}

#[cfg(target_os = "linux")]
#[test]
fn the_real_worker_makes_itself_the_first_for_the_out_of_memory_killer() {
    let request = asset_request(
        heavy_svg(100, 20),
        Work {
            convert: Some(ExportPlan::default()),
            ..Work::default()
        },
    );
    let running = start(real_worker(), request, 1, limits_ms(60_000));
    let stop = running.stop_handle();
    std::thread::sleep(Duration::from_millis(500));
    let pid = stop.pid().expect("started");
    let score = std::fs::read_to_string(format!("/proc/{pid}/oom_score_adj")).expect("readable");
    stop.stop();
    drop(running);
    assert_eq!(score.trim(), "1000");
    assert!(gone_within(pid, Duration::from_secs(2)));
}

#[cfg(target_os = "linux")]
#[test]
fn on_linux_the_program_is_started_as_its_own_image() {
    let program = crate::worker::run::Program::this_program().expect("this program");
    assert_eq!(program.path(), std::path::Path::new("/proc/self/exe"));
}

#[test]
fn the_program_names_itself_as_a_worker() {
    let program = Program::this_program().expect("this program");
    assert!(!program.path().as_os_str().is_empty());
}

#[test]
fn a_program_that_cannot_be_started_is_one_error() {
    let missing = Program::new(PathBuf::from("/nonexistent/logolig-worker"), []);
    let finished = run_to_the_end(missing, svg_request(), 1, limits_ms(1000));
    assert!(
        matches!(&finished.result, Err(Failure::CouldNotStart(why)) if !why.is_empty()),
        "{:?}",
        finished.result
    );
}

#[test]
fn a_request_that_does_not_fit_starts_nothing() {
    let request = Request {
        source: Source::Path("a".repeat(5000).into()),
        work: Work::default(),
    };
    let running = start(
        Program::new(PathBuf::from("/nonexistent/logolig-worker"), []),
        request,
        1,
        limits_ms(1000),
    );
    let stop = running.stop_handle();
    let finished = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("runtime")
        .block_on(running.finished());
    assert!(
        matches!(finished.result, Err(Failure::BadRequest(Bad::TooLong))),
        "{:?}",
        finished.result
    );
    assert_eq!(stop.pid(), None, "no worker was started");
}
