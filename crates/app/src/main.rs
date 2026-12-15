// Keep main.rs thin (§10). All app logic lives in `app::run`.
// A release build for Windows is a GUI program, so that starting it opens no console window beside the
// application (RFC 037, job B3). It then has no standard output or error: a panic message or an error
// returned by `main` is not shown. A debug build keeps the console. `scripts/pe-gui.sh` checks the
// built executable.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod app;
mod focus;
mod native_store;
mod portal;
mod result;
mod shell;
mod shortcuts;
mod task_queue;
#[cfg(test)]
mod tests;
mod toast_time;
mod ui;
mod window;
mod worker;

fn main() -> iced::Result {
    // RFC 046: the program started as its own worker for one request (see `worker`).
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == worker::ARGUMENT)
    {
        worker::run_process();
    }
    app::run()
}
