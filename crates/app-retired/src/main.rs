//! `logolig-app` was renamed to `logolig` (RFC 051). This program only says so.

use std::process::ExitCode;

/// What the program prints to standard error.
const MESSAGE: &str = "logolig-app was renamed to logolig: run `cargo install logolig`.\n\
                       The project: https://github.com/nabbisen/logolig";

fn main() -> ExitCode {
    eprintln!("{MESSAGE}");
    ExitCode::from(1)
}
