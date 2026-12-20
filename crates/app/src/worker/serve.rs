//! The worker's side (RFC 046, job S1): read one request, do the work, say one answer.
//!
//! The program is started as itself with [`super::ARGUMENT`] (see `main.rs`). [`run_process`] is
//! that process; [`serve`] is the same job on any reader and writer, so a test can run it without
//! a process.

use std::io::{Read, Write};
use std::path::Path;
use std::process::exit;

use logolig_core::services::ingest::{ingest_bytes_noted, ingest_noted};
use logolig_core::{AppError, Ingested, SourceKind};

use super::answer::{Outcome, Previews, Reply};
use super::request::{Request, Source, Work};
use super::wire::{Bad, Frame, MAX_REQUEST, REQUEST_MAGIC, read_frame};

/// Exit code: the request was refused (it did not fit).
const EXIT_BAD_REQUEST: i32 = 2;
/// Exit code: the parent closed standard input, so nobody waits for an answer.
const EXIT_PARENT_GONE: i32 = 3;
/// Exit code: the answer could not be written (or did not fit).
const EXIT_NO_ANSWER: i32 = 4;

/// Why [`serve`] ended without an answer.
#[derive(Debug)]
// The worker's own tests tell a refused request by the `Bad` it holds; the process only needs the
// exit code of the kind. `expect` (not `allow`): a use of the field makes the build say so.
#[cfg_attr(not(test), expect(dead_code))]
pub enum Refused {
    /// No request, or one that does not fit.
    Request(Bad),
    /// The answer does not fit its frame, or could not be written.
    Answer,
}

/// The file's name for an error, as the library gives it: the name, never the directory.
fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The library's own ingestion of what the request names.
fn ingest(source: &Source) -> Result<Ingested, AppError> {
    match source {
        // `ingest_noted` is the function the application calls today. It runs its read and
        // its analysis on the blocking pool of a runtime, so this process has one, of one thread.
        Source::Path(path) => tokio::runtime::Builder::new_current_thread()
            .build()
            .map_err(|e| AppError::io(name_of(path), e.to_string()))?
            .block_on(ingest_noted(path.clone())),
        Source::Asset { path, raw } => ingest_bytes_noted(path, raw.to_vec()),
    }
}

/// The work of one request: what the application did in its own process until now.
pub fn handle(request: Request) -> Reply {
    let Request { source, work } = request;
    let ingested = match ingest(&source) {
        Ok(ingested) => ingested,
        Err(error) => return Reply::Failed(error),
    };
    let kind = ingested.asset.kind;
    // A raster file is only ingested: its conversion stays in the application.
    let mut outcome = Outcome {
        kind,
        ingested: None,
        analysis: None,
        preview: None,
        conversion: None,
    };
    if kind == SourceKind::Svg {
        outcome = svg_parts(outcome, &ingested, &work);
    }
    if matches!(source, Source::Path(_)) {
        outcome.ingested = Some(ingested);
    }
    Reply::Done(outcome)
}

fn svg_parts(mut outcome: Outcome, ingested: &Ingested, work: &Work) -> Outcome {
    let asset = &ingested.asset;
    if work.analyse {
        outcome.analysis = Some(logolig_core::services::svg::analyze(&asset.raw));
    }
    if let Some(algorithm) = work.preview {
        outcome.preview = Some(
            logolig_core::services::preview::build_preview(asset, algorithm).map(|cache| {
                Previews {
                    tab_16: cache.tab_16,
                    icon_120: cache.icon_120,
                }
            }),
        );
    }
    if let Some(plan) = &work.convert {
        outcome.conversion = Some(logolig_core::services::exporter::run_in_memory(asset, plan));
    }
    outcome
}

/// Reads one request.
pub fn read_request(input: &mut impl Read) -> Result<Request, Bad> {
    match read_frame(input, REQUEST_MAGIC, MAX_REQUEST) {
        Frame::Body(body) => Request::decode(&body),
        Frame::Nothing => Err(Bad::Truncated),
        Frame::Refused(bad) => Err(bad),
    }
}

/// Writes one answer.
pub fn write_reply(output: &mut impl Write, reply: &Reply) -> Result<(), Refused> {
    let frame = reply.encode().map_err(|_| Refused::Answer)?;
    output
        .write_all(&frame)
        .and_then(|()| output.flush())
        .map_err(|_| Refused::Answer)
}

/// One request in, one answer out. `after_request` runs once the request is read and before the
/// work begins (the process uses it to start watching its standard input).
pub fn serve(
    input: &mut impl Read,
    output: &mut impl Write,
    after_request: impl FnOnce(),
) -> Result<(), Refused> {
    let request = read_request(input).map_err(Refused::Request)?;
    after_request();
    write_reply(output, &handle(request))
}

/// Past this the kernel's out-of-memory killer takes this process before any other: a second line
/// behind the parent's limit. Raising one's own score needs no privilege; where it does not work,
/// nothing is lost.
#[cfg(target_os = "linux")]
fn first_to_go_when_memory_runs_out() {
    let _ = std::fs::write("/proc/self/oom_score_adj", "1000");
}

/// Ends the process when standard input closes. The parent keeps it open while it waits, and
/// whatever ends the parent (even `kill -9`) closes it: the worker never outlives its parent.
/// `std` only, the same on every platform.
fn end_with_the_parent() {
    std::thread::spawn(|| {
        let mut byte = [0u8; 1];
        loop {
            match std::io::stdin().read(&mut byte) {
                Ok(0) => exit(EXIT_PARENT_GONE),
                Ok(_) => {}
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => exit(EXIT_PARENT_GONE),
            }
        }
    });
}

/// The worker process: never returns.
pub fn run_process() -> ! {
    #[cfg(target_os = "linux")]
    first_to_go_when_memory_runs_out();
    // `Stdin` and `Stdout` themselves (not their locks): each call takes the lock for itself, so
    // the thread that watches standard input is never kept waiting by a lock held for the work.
    let served = serve(
        &mut std::io::stdin(),
        &mut std::io::stdout(),
        end_with_the_parent,
    );
    exit(match served {
        Ok(()) => 0,
        Err(Refused::Request(_)) => EXIT_BAD_REQUEST,
        Err(Refused::Answer) => EXIT_NO_ANSWER,
    });
}
