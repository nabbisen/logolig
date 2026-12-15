//! The real worker, from outside (RFC 046, job S1): the built `logolig` started as
//! `logolig --svg-worker`, spoken to in the format as `worker/wire.rs` describes it, **written out
//! by hand here** (not by the program's own codec), so that this test also checks the format.
//!
//! Frame: `magic (4) | length (u32 LE) | body`; request magic `LGWQ`, answer magic `LGWA`.

use std::io::{Read, Write};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

const WORKER: &str = env!("CARGO_BIN_EXE_logolig");

fn worker() -> Child {
    Command::new(WORKER)
        .arg("--svg-worker")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("the worker starts")
}

fn framed(magic: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = magic.to_vec();
    out.extend_from_slice(&u32::try_from(body.len()).expect("small").to_le_bytes());
    out.extend_from_slice(body);
    out
}

/// A request for the bytes of an SVG held in memory (source tag 1: path, then raw), with the given
/// work flags and whatever follows them.
fn asset_request(svg: &[u8], flags: u8, after_flags: &[u8]) -> Vec<u8> {
    let mut body = vec![1u8];
    let path = b"logo.svg";
    body.extend_from_slice(&u32::try_from(path.len()).expect("small").to_le_bytes());
    body.extend_from_slice(path);
    body.extend_from_slice(&u32::try_from(svg.len()).expect("small").to_le_bytes());
    body.extend_from_slice(svg);
    body.push(flags);
    body.extend_from_slice(after_flags);
    framed(b"LGWQ", &body)
}

/// The default plan as the format writes it: eight flags (ico, apple touch, html, svg, vectorize,
/// monochrome, transparency, microsoft logos), the algorithm, the preset, the two lists of sizes,
/// and no manifest.
fn default_plan() -> Vec<u8> {
    let mut plan = vec![1, 1, 1, 1, 1, 0, 1, 0, 0, 1];
    for sizes in [&[32u32, 192, 512][..], &[16, 32, 48][..]] {
        plan.extend_from_slice(&u32::try_from(sizes.len()).expect("small").to_le_bytes());
        for size in sizes {
            plan.extend_from_slice(&size.to_le_bytes());
        }
    }
    plan.push(0);
    plan
}

const TINY: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32"><rect width="32" height="32" fill="#369"/></svg>"##;

/// One long path (20,000 segments) used `rows` x `cols` times through a nested `use`: tens of
/// seconds of work for a converting worker (RFC 046 P0).
fn heavy_svg(rows: u32, cols: u32) -> Vec<u8> {
    let mut seed: u32 = 7;
    let mut d = String::from("M 0 0");
    let (mut x, mut y) = (0.0f32, 0.0f32);
    for _ in 0..20_000 {
        for v in [&mut x, &mut y] {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *v =
                (*v + (seed >> 8) as f32 / (1u32 << 24) as f32 * 12.0 - 6.0).rem_euclid(90.0) + 1.0;
        }
        d.push_str(&format!(" L {x:.1} {y:.1}"));
    }
    let row: String = (0..cols)
        .map(|c| format!("<use xlink:href=\"#p\" x=\"{}\"/>", c * 3 % 900))
        .collect();
    let rows: String = (0..rows)
        .map(|r| format!("<use xlink:href=\"#row\" y=\"{}\"/>", r * 7 % 900))
        .collect();
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"1024\" height=\"1024\"><defs><path id=\"p\" d=\"{d}\" fill=\"none\" stroke=\"#3c47b8\" stroke-width=\"0.2\"/><g id=\"row\">{row}</g></defs>{rows}</svg>").into_bytes()
}

/// A request that keeps the worker busy for tens of seconds: the conversion of the heavy file.
fn busy_request() -> Vec<u8> {
    asset_request(&heavy_svg(100, 20), 4, &default_plan())
}

fn wait_for_exit(child: &mut Child, within: Duration) -> Option<ExitStatus> {
    let until = Instant::now() + within;
    while Instant::now() < until {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(status);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    child.try_wait().ok().flatten()
}

/// Ends a worker the test started and no longer needs.
fn finish(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn the_worker_answers_a_request_written_by_hand() {
    let mut child = worker();
    let mut input = child.stdin.take().expect("its input");
    input
        .write_all(&asset_request(TINY, 0, &[]))
        .expect("the request is written");
    let mut answer = Vec::new();
    child
        .stdout
        .take()
        .expect("its output")
        .read_to_end(&mut answer)
        .expect("the answer");
    // Done (1), an SVG (kind 1), no file, no report, no previews, no conversion.
    assert_eq!(answer, framed(b"LGWA", &[1, 1, 0, 0, 0, 0]));
    assert!(
        child.wait().expect("ended").success(),
        "an answered worker ends with 0"
    );
}

#[test]
fn a_request_that_does_not_fit_is_refused_with_no_answer() {
    for garbage in [&b"this is not a request"[..], &[][..]] {
        let mut child = worker();
        let mut input = child.stdin.take().expect("its input");
        let _ = input.write_all(garbage);
        drop(input);
        let mut answer = Vec::new();
        child
            .stdout
            .take()
            .expect("its output")
            .read_to_end(&mut answer)
            .expect("read");
        assert!(
            answer.is_empty(),
            "no answer to a request that does not fit"
        );
        assert_eq!(child.wait().expect("ended").code(), Some(2));
    }
}

#[test]
fn a_worker_that_is_busy_ends_itself_when_its_input_closes() {
    let mut child = worker();
    let mut input = child.stdin.take().expect("its input");
    input
        .write_all(&busy_request())
        .expect("the request is written");
    std::thread::sleep(Duration::from_millis(400));
    assert!(
        child.try_wait().expect("asked").is_none(),
        "the file was to keep the worker busy"
    );
    drop(input);
    let status = wait_for_exit(&mut child, Duration::from_secs(3));
    let ended = status.is_some();
    finish(&mut child);
    assert_eq!(
        status.and_then(|s| s.code()),
        Some(3),
        "ended (at all: {ended}) by the closed input"
    );
}

/// What the end of a parent does: its pipe ends close. A process that holds the only other end of
/// the worker's input stands for the parent, and is killed with SIGKILL (`kill -9`).
#[cfg(unix)]
#[test]
fn a_worker_whose_parent_is_killed_with_kill_9_ends_itself() {
    let mut child = worker();
    let mut input = child.stdin.take().expect("its input");
    input
        .write_all(&busy_request())
        .expect("the request is written");
    // The parent is a process that holds the pipe: the test lets go of its own end.
    let mut parent = Command::new("sleep")
        .arg("600")
        .stdout(Stdio::from(input))
        .spawn()
        .expect("a stand-in parent");
    std::thread::sleep(Duration::from_millis(400));
    assert!(
        child.try_wait().expect("asked").is_none(),
        "the worker is to be busy"
    );
    parent.kill().expect("kill -9 of the parent");
    let _ = parent.wait();
    let status = wait_for_exit(&mut child, Duration::from_secs(3));
    finish(&mut child);
    assert_eq!(
        status.and_then(|s| s.code()),
        Some(3),
        "the worker did not end by itself"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn the_worker_raises_its_own_oom_score() {
    let mut child = worker();
    let mut input = child.stdin.take().expect("its input");
    input
        .write_all(&busy_request())
        .expect("the request is written");
    std::thread::sleep(Duration::from_millis(300));
    let score = std::fs::read_to_string(format!("/proc/{}/oom_score_adj", child.id()));
    finish(&mut child);
    drop(input);
    assert_eq!(score.expect("readable").trim(), "1000");
}
