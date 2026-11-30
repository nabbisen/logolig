// Keep main.rs thin (§10). All app logic lives in `app::run`.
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

fn main() -> iced::Result {
    app::run()
}
