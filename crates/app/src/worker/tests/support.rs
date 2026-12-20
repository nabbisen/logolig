//! What the tests share: sample data, a way to wait, stand-in workers.

#[cfg(unix)]
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use logolig_core::{ExportPlan, ResizeAlgorithm, VtracerPreset, WebManifestSettings};

use crate::worker::limits::Limits;
use crate::worker::request::{Request, Source, Work};
use crate::worker::run::{Finished, Stop, launch};

// What the tests of the application's state reach through here: the worker's own types that the
// program itself does not need to name.
pub use crate::worker::answer::Previews;
pub use crate::worker::run::Program;
pub use crate::worker::wire::Bad;

/// A small, valid SVG.
pub fn tiny_svg() -> Vec<u8> {
    br##"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32" viewBox="0 0 32 32"><rect width="32" height="32" fill="#3366cc"/></svg>"##.to_vec()
}

/// A plan with **every** field away from its default, so that a field the codec drops shows.
pub fn full_plan() -> ExportPlan {
    let default = ExportPlan::default();
    ExportPlan {
        include_ico: !default.include_ico,
        include_apple_touch: !default.include_apple_touch,
        png_sizes: vec![16, 64, 1024],
        include_html_snippet: !default.include_html_snippet,
        algorithm: ResizeAlgorithm::Nearest,
        ico_sizes: vec![24, 256],
        include_svg: !default.include_svg,
        vectorize_on_raster: !default.vectorize_on_raster,
        vtracer_preset: VtracerPreset::PhotoRich,
        web_manifest: Some(WebManifestSettings {
            name: "A name".into(),
            short_name: "Short".into(),
            theme_color: "#102030".into(),
            background_color: "#405060".into(),
        }),
        monochrome: !default.monochrome,
        keep_transparency: !default.keep_transparency,
        include_microsoft_app_logos: !default.include_microsoft_app_logos,
        ..default
    }
}

/// A request for the bytes of a small SVG, with all the work asked for.
pub fn svg_request() -> Request {
    Request {
        source: Source::Asset {
            path: PathBuf::from("logo.svg"),
            raw: Arc::from(tiny_svg()),
        },
        work: Work {
            analyse: true,
            preview: Some(ResizeAlgorithm::Lanczos3),
            convert: Some(ExportPlan::default()),
        },
    }
}

/// A request that a stand-in can be given: nothing asked for beyond the ingestion.
pub fn plain_request() -> Request {
    Request {
        source: Source::Asset {
            path: PathBuf::from("logo.svg"),
            raw: Arc::from(tiny_svg()),
        },
        work: Work::default(),
    }
}

/// Limits for a test: a short time, the standard memory limit.
pub fn limits_ms(time: u64) -> Limits {
    Limits {
        time: Duration::from_millis(time),
        ..Limits::standard()
    }
}

impl Stop {
    /// The worker's process id, once it has started.
    pub fn pid(&self) -> Option<u32> {
        Some(self.0.pid.load(Ordering::SeqCst)).filter(|pid| *pid != 0)
    }
}

impl Program {
    /// The program that will be started.
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }
}

/// A request that was started at once, on a thread of its own (the program starts a request when
/// its task is polled; a test of the machinery wants it running now).
pub struct Running {
    stop: Stop,
    answer: iced::futures::channel::oneshot::Receiver<Finished>,
}

impl Running {
    pub fn stop_handle(&self) -> Stop {
        self.stop.clone()
    }

    pub async fn finished(self) -> Finished {
        self.answer.await.expect("the request ends with an answer")
    }
}

/// Starts a worker for `request` and returns at once.
pub fn start(program: Program, request: Request, job: u64, limits: Limits) -> Running {
    let (stop, run) = launch(program, request, job, limits);
    let (sender, answer) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = sender.send(iced::futures::executor::block_on(run));
    });
    Running { stop, answer }
}

/// Starts a request and waits for its end, on a runtime of its own.
pub fn run_to_the_end(program: Program, request: Request, job: u64, limits: Limits) -> Finished {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("a runtime");
    runtime.block_on(start(program, request, job, limits).finished())
}

/// A stand-in worker: `sh -c <script>`, with `arguments` after it (`$1`, `$2`, ...).
#[cfg(unix)]
pub fn sh(script: &str, arguments: &[&Path]) -> Program {
    let mut args: Vec<std::ffi::OsString> = vec!["-c".into(), script.into(), "stand-in".into()];
    args.extend(arguments.iter().map(|a| a.as_os_str().to_owned()));
    Program::new(PathBuf::from("sh"), args)
}

/// A file in the system's temporary folder, removed with the value.
pub struct TempFile(pub PathBuf);

impl TempFile {
    pub fn with(name: &str, bytes: &[u8]) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "logolig-worker-test-{}-{unique}-{name}",
            std::process::id()
        ));
        std::fs::write(&path, bytes).expect("a temporary file");
        Self(path)
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Does a process with this id exist? (`kill -0`: asks, does not signal.)
#[cfg(unix)]
pub fn exists(pid: u32) -> bool {
    std::process::Command::new("sh")
        .args(["-c", "kill -0 \"$1\" 2>/dev/null", "check"])
        .arg(pid.to_string())
        .status()
        .is_ok_and(|status| status.success())
}

/// Waits up to `within` for the process to be gone.
#[cfg(unix)]
pub fn gone_within(pid: u32, within: Duration) -> bool {
    let until = std::time::Instant::now() + within;
    while std::time::Instant::now() < until {
        if !exists(pid) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    !exists(pid)
}

/// A heavy SVG: one long path (20,000 segments) used `rows` x `cols` times through a nested `use`.
/// Converting it takes tens of seconds (RFC 046 P0): a worker given it is busy for the test.
pub fn heavy_svg(rows: u32, cols: u32) -> Vec<u8> {
    let mut seed: u32 = 7;
    let mut next = |range: f32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1u32 << 24) as f32 * range
    };
    let mut d = String::from("M 0 0");
    let (mut x, mut y) = (0.0f32, 0.0f32);
    for _ in 0..20_000 {
        x = (x + next(12.0) - 6.0).rem_euclid(90.0) + 1.0;
        y = (y + next(12.0) - 6.0).rem_euclid(90.0) + 1.0;
        d.push_str(&format!(" L {x:.1} {y:.1}"));
    }
    let row: String = (0..cols)
        .map(|c| format!("<use xlink:href=\"#p\" x=\"{}\"/>", c * 3 % 900))
        .collect();
    let rows: String = (0..rows)
        .map(|r| format!("<use xlink:href=\"#row\" y=\"{}\"/>", r * 7 % 900))
        .collect();
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"1024\" height=\"1024\" viewBox=\"0 0 1024 1024\"><defs><path id=\"p\" d=\"{d}\" fill=\"none\" stroke=\"#3c47b8\" stroke-width=\"0.2\"/><g id=\"row\">{row}</g></defs>{rows}</svg>"
    )
    .into_bytes()
}

/// The built program, as a worker. The bin is built beside the test binary: cargo builds it for
/// this package's integration tests, so it exists whenever the package's tests run as a whole.
/// Where the test binary lives depends on cargo's layout (`target/debug/deps/` or a build folder
/// further down), so the folder is the first one above it that holds the program. Not found is
/// a failure, never a skip.
pub fn real_worker() -> Program {
    let test_binary = std::env::current_exe().expect("the test binary's own path");
    let name = if cfg!(windows) {
        "logolig.exe"
    } else {
        "logolig"
    };
    let program = test_binary
        .ancestors()
        .skip(1)
        .map(|folder| folder.join(name))
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| {
            panic!(
                "the program `{name}` is not built above {}; run `cargo test` for the whole package (its integration tests build it)",
                test_binary.display()
            )
        });
    Program::new(program, [std::ffi::OsString::from(crate::worker::ARGUMENT)])
}

/// The architect's probe of RFC 046 (the S1 review): 246 bytes that ask for 1.57 GB on resvg 0.50,
/// 0.51 and `main` (a pattern tile of 4000 x 4000 px). It stays heavy when resvg changes, which the
/// flood-only filter shape of RFC 046 P0 did not (resvg 0.51 removed it, job F). Linux only: the memory limit is.
#[cfg(target_os = "linux")]
pub fn pattern_tile() -> Vec<u8> {
    br##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><pattern id="p" width="4000" height="4000" patternUnits="userSpaceOnUse"><rect width="4000" height="4000" fill="red"/></pattern><rect width="100" height="100" fill="url(#p)"/></svg>"##.to_vec()
}

/// A second heavy shape, a filter (RFC 048): a flood in a filter whose region is far wider than the
/// picture, on a group that is skewed by 80 degrees, which a filter must render on a canvas of its
/// own that grows with the skew. 0.4 KB; about 1 GB on resvg 0.51 at 512 px (2.1 GB on 0.50: the
/// flood-only shape of RFC 046 P0, 3 KB and 2.5 GB there, is 30 MB on 0.51 and is not used).
#[cfg(target_os = "linux")]
pub fn skewed_filter_svg() -> Vec<u8> {
    br##"<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512"><filter id="f" filterUnits="userSpaceOnUse" x="-100000" y="-100000" width="200000" height="200000"><feFlood flood-color="red"/></filter><g transform="skewX(80)"><g filter="url(#f)"><rect x="-100000" y="-100000" width="200000" height="200000" fill="#123456"/></g></g></svg>"##.to_vec()
}
