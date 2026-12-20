//! The retired `logolig-app` program says where the program went, on standard error, and fails.

use std::process::Command;

fn run() -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_logolig-app"))
        .output()
        .expect("the program starts")
}

#[test]
fn it_exits_with_status_1() {
    assert_eq!(run().status.code(), Some(1));
}

#[test]
fn it_tells_what_to_type_on_standard_error() {
    let out = run();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("cargo install logolig`"),
        "the message names the command: {err}"
    );
    assert!(
        err.contains("renamed to logolig"),
        "the message says what happened: {err}"
    );
    assert!(out.stdout.is_empty(), "nothing on standard output");
}

#[test]
fn the_installed_program_is_not_called_logolig() {
    // `logolig` would clash with the real program in ~/.cargo/bin.
    let path = std::path::Path::new(env!("CARGO_BIN_EXE_logolig-app"));
    assert_eq!(
        path.file_stem().and_then(|s| s.to_str()),
        Some("logolig-app")
    );
}

#[test]
fn the_manifest_has_no_dependencies_and_no_other_binary() {
    let manifest = include_str!("../Cargo.toml");
    assert!(!manifest.contains("[dependencies]"), "no dependencies");
    assert!(
        !manifest.contains("[[bin]]"),
        "the only program is the default one, logolig-app"
    );
}
