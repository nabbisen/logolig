//! The program's side (RFC 046, job S1): start a worker, hold it to its limits, hear its answer.
//!
//! One worker per request. The request is encoded and the worker is waited on by **plain threads**,
//! never by tokio's blocking pool: the async side only awaits a channel, so a runtime that is
//! dropped while a worker runs has nothing to wait for, and the worker ends itself when the
//! program's end closes its standard input. Each request has its own [`Stop`].

use std::ffi::OsString;
use std::io::Write;
#[cfg(target_os = "linux")]
use std::path::Path;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use iced::futures::channel::oneshot;
use logolig_core::AppError;

use super::answer::{Outcome, Reply};
use super::limits::Limits;
use super::request::{Request, Source};
use super::wire::{ANSWER_MAGIC, Bad, Frame, MAX_ANSWER, read_frame};

/// The program to start as a worker, and its arguments. Injectable: a test names a stand-in.
#[derive(Debug, Clone)]
pub struct Program {
    pub(super) path: PathBuf,
    args: Vec<OsString>,
}

impl Program {
    /// This program, in worker mode.
    ///
    /// On Linux it is `/proc/self/exe`: the image that runs now, even after a package upgrade has
    /// replaced the file (`current_exe()` would then name a file that is gone, RFC 046 P0, Q4).
    /// Elsewhere, `current_exe()`.
    pub fn this_program() -> std::io::Result<Self> {
        #[cfg(target_os = "linux")]
        let own = {
            let image = PathBuf::from("/proc/self/exe");
            if image.exists() {
                image
            } else {
                std::env::current_exe()?
            }
        };
        #[cfg(not(target_os = "linux"))]
        let own = std::env::current_exe()?;
        Ok(Self::new(own, [OsString::from(super::ARGUMENT)]))
    }

    /// Any program with any arguments: for a stand-in worker in a test.
    pub fn new(path: PathBuf, args: impl IntoIterator<Item = OsString>) -> Self {
        Self {
            path,
            args: args.into_iter().collect(),
        }
    }
}

/// Why a request ended without an answer from the work itself.
///
/// The text of how a worker died, or why it did not start, and the `Bad` of a refused frame are kept
/// so that the tests can tell each case from the others; the program does not read them. It shows
/// the user a sentence by kind (RFC 046, S2 decision 4) and has no log to put them in (and is not to
/// get one), so the compiler says so, and `expect` makes it say so loudly the day a use is added.
/// The tests that read them run on Unix (they start stand-in programs), so a test build for another
/// system has the same unread payloads as the program and says so in the same way.
#[derive(Debug, Clone)]
#[cfg_attr(not(all(test, unix)), expect(dead_code))]
pub enum Failure {
    /// The time limit passed; the worker was killed.
    TooLong,
    /// The memory limit passed (Linux); the worker was killed.
    TooMuchMemory,
    /// [`Stop::stop`] was called; the worker was killed. Nothing is said to the user.
    Cancelled,
    /// The request does not fit the format (a path or an SVG too long): it was never sent.
    BadRequest(Bad),
    /// The worker could not be started.
    CouldNotStart(String),
    /// The worker ended by itself without a valid answer (a panic, an abort, a signal, an exit
    /// code other than 0); the text is how the system describes how it ended.
    Died(String),
    /// The worker ended cleanly and said nothing.
    NoAnswer,
    /// The worker said something that does not fit the format; it was killed.
    BadAnswer(Bad),
    /// The worker answered: the work failed with this error (it keeps its translation).
    Work(AppError),
}

/// The end of a request. `job` is the number the request was started with (RFC 011): a result for
/// a job that is no longer the newest is dropped by the one existing rule.
#[derive(Debug, Clone)]
pub struct Finished {
    pub job: u64,
    pub result: Result<Outcome, Failure>,
}

#[derive(Debug)]
pub(super) struct Shared {
    stopped: AtomicBool,
    /// The worker's process id, 0 until it has started.
    pub(super) pid: AtomicU32,
}

/// The way to stop one request: a kill, with no message.
#[derive(Debug, Clone)]
pub struct Stop(pub(super) Arc<Shared>);

impl Stop {
    /// Kills the worker of this request (at once if it runs, never if it has finished). The
    /// request then ends with [`Failure::Cancelled`].
    pub fn stop(&self) {
        self.0.stopped.store(true, Ordering::SeqCst);
    }
}

/// A request that runs.
struct Running {
    job: u64,
    answer: oneshot::Receiver<Finished>,
}

impl Running {
    /// Waits for the end. Only awaits a channel: nothing here occupies a thread.
    pub async fn finished(self) -> Finished {
        let job = self.job;
        // A sender dropped without a word: the thread that waits for the worker could not run.
        self.answer.await.unwrap_or_else(|_| Finished {
            job,
            result: Err(Failure::CouldNotStart(
                std::io::Error::from(std::io::ErrorKind::OutOfMemory).to_string(),
            )),
        })
    }
}

/// A request that has not started: its [`Stop`] exists, and the worker is started when the future
/// is first polled, so that whoever builds the future and never runs it starts nothing. A stop
/// made before that start is seen first thing: no worker is ever started for it.
pub fn launch(
    program: Program,
    request: Request,
    job: u64,
    limits: Limits,
) -> (Stop, impl Future<Output = Finished> + Send + 'static) {
    let shared = Arc::new(Shared {
        stopped: AtomicBool::new(false),
        pid: AtomicU32::new(0),
    });
    let stop = Stop(shared.clone());
    let finished = async move {
        start_with(&shared, program, request, job, limits)
            .finished()
            .await
    };
    (stop, finished)
}

fn start_with(
    shared: &Arc<Shared>,
    program: Program,
    request: Request,
    job: u64,
    limits: Limits,
) -> Running {
    let (sender, answer) = oneshot::channel();
    let waiting = shared.clone();
    // A plain thread. If it cannot be made, `sender` is dropped with it and `finished` says so.
    let _ = std::thread::Builder::new().spawn(move || {
        let result = supervise(&program, &request, &waiting, limits);
        let _ = sender.send(Finished { job, result });
    });
    Running { job, answer }
}

/// The text of how a process ended.
fn describe(status: ExitStatus) -> String {
    status.to_string()
}

/// What the worker's standard output gave.
enum Heard {
    Frame(Frame),
    /// The reader could not run.
    Lost,
}

fn supervise(
    program: &Program,
    request: &Request,
    shared: &Shared,
    limits: Limits,
) -> Result<Outcome, Failure> {
    if shared.stopped.load(Ordering::SeqCst) {
        return Err(Failure::Cancelled);
    }
    let bytes = request.encode().map_err(Failure::BadRequest)?;
    let path = match &request.source {
        Source::Path(path) | Source::Asset { path, .. } => path.clone(),
    };
    let start = Instant::now();
    let mut child = Command::new(&program.path)
        .args(&program.args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| Failure::CouldNotStart(e.to_string()))?;
    shared.pid.store(child.id(), Ordering::SeqCst);
    let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
        return Err(end_badly(&mut child, Failure::CouldNotStart(broken_pipe())));
    };
    // The request is written from a thread, so that a worker that does not read cannot hold the
    // limits hostage. The handle comes back and is kept open to the end: closing it is what tells
    // a worker that nobody waits any more.
    let writer = std::thread::Builder::new().spawn(move || {
        let mut input = input;
        let _ = input.write_all(&bytes).and_then(|()| input.flush());
        input
    });
    let (sender, receiver) = mpsc::channel();
    let reader = std::thread::Builder::new().spawn(move || {
        let mut output = output;
        let _ = sender.send(read_frame(&mut output, ANSWER_MAGIC, MAX_ANSWER));
    });
    let (Ok(writer), Ok(reader)) = (writer, reader) else {
        return Err(end_badly(&mut child, Failure::CouldNotStart(broken_pipe())));
    };

    let mut stopped = None;
    let heard = loop {
        // Cancel first: a request that was cancelled gives no answer even if one has arrived.
        if shared.stopped.load(Ordering::SeqCst) {
            stopped = Some(Failure::Cancelled);
        } else if start.elapsed() > limits.time {
            stopped = Some(Failure::TooLong);
        } else if over_memory(child.id(), &limits) {
            stopped = Some(Failure::TooMuchMemory);
        }
        if stopped.is_some() {
            break Heard::Lost;
        }
        match receiver.recv_timeout(limits.poll) {
            Ok(frame) => break Heard::Frame(frame),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break Heard::Lost,
        }
    };

    // The worker has said all it will say, or it must go: either way it ends now. When the
    // output simply ended, the worker is ending too; it is given a moment to be seen as ended
    // by itself, so that how it died is told, not the kill.
    let ended_alone = matches!(
        heard,
        Heard::Frame(Frame::Nothing | Frame::Refused(Bad::Truncated))
    );
    let by_itself = ended_alone.then(|| ended_by_itself(&mut child)).flatten();
    let _ = child.kill();
    let _ = child.wait();
    drop(writer.join());
    let _ = reader.join();

    if let Some(failure) = stopped {
        return Err(failure);
    }
    match heard {
        Heard::Frame(Frame::Body(body)) => match Reply::decode(&body, &path) {
            Ok(Reply::Done(outcome)) => Ok(outcome),
            Ok(Reply::Failed(error)) => Err(Failure::Work(error)),
            Err(bad) => Err(Failure::BadAnswer(bad)),
        },
        Heard::Frame(Frame::Refused(bad)) => match by_itself {
            Some(status) if !status.success() => Err(Failure::Died(describe(status))),
            _ => Err(Failure::BadAnswer(bad)),
        },
        Heard::Frame(Frame::Nothing) | Heard::Lost => match by_itself {
            Some(status) if !status.success() => Err(Failure::Died(describe(status))),
            _ => Err(Failure::NoAnswer),
        },
    }
}

fn broken_pipe() -> String {
    std::io::Error::from(std::io::ErrorKind::BrokenPipe).to_string()
}

/// Ends a worker that is not going to be used and gives `failure` back.
fn end_badly(child: &mut Child, failure: Failure) -> Failure {
    let _ = child.kill();
    let _ = child.wait();
    failure
}

/// The status of a worker whose output ended, if it ends within a moment of its own accord. The
/// kernel closes a process's pipes a little before it can be waited for.
fn ended_by_itself(child: &mut Child) -> Option<ExitStatus> {
    let until = Instant::now() + Duration::from_millis(200);
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(status);
        }
        if Instant::now() >= until {
            return None;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Whether the worker holds more memory than allowed. Linux reads `VmRSS` from `/proc`; no other
/// platform can ask `std` for another process's memory (RFC 046, "P0 result", item 6).
#[cfg(target_os = "linux")]
fn over_memory(pid: u32, limits: &Limits) -> bool {
    resident_kib(Path::new("/proc"), pid).is_some_and(|kib| kib > limits.memory_kib)
}

#[cfg(not(target_os = "linux"))]
fn over_memory(_pid: u32, _limits: &Limits) -> bool {
    false
}

/// The resident memory of `pid` in KiB, from `<proc>/<pid>/status`.
#[cfg(target_os = "linux")]
fn resident_kib(proc: &Path, pid: u32) -> Option<u64> {
    let status = std::fs::read_to_string(proc.join(pid.to_string()).join("status")).ok()?;
    let line = status.lines().find(|line| line.starts_with("VmRSS:"))?;
    line.split_whitespace().nth(1)?.parse().ok()
}
