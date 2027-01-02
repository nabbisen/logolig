//! Application core (§11).
//!
//! - holds `AppState`
//! - receives `Message` and drives state transitions
//! - wires `view` / `update` / `theme` / `subscription` into iced
//! - errors are surfaced as snora `Toast` notifications, not screen transitions
//!   (aligns with §12 ABDD: state is not expressed through colour alone)
//! - heavy work is offloaded via `iced::Task` to avoid blocking the UI thread (§2.4)
//!
//! ## Layout (RFC 017)
//!
//! | File | Contents |
//! |---|---|
//! | `app.rs` | the runtime wiring: `run`, window title, theme, `subscription`, `view` |
//! | `app/state.rs` | `Screen`, `NavPage`, `AppState`, `resolve_theme`, `is_mobile` |
//! | `app/message.rs` | `Message` |
//! | `app/update.rs`, `app/update/*.rs` | the dispatch and the handlers |
//! | `app/toast.rs` | the toast helpers and the advisory toasts |
//! | `app/persist.rs` | saving the settings |
//! | `app/tests.rs`, `app/tests/*.rs` | the `update` tests, by theme, and `app/tests/support.rs`, the helpers they share |

mod manifest_inputs;
mod message;
mod persist;
mod saved_path;
mod state;
mod toast;
mod update;

pub use manifest_inputs::{ManifestField, ManifestInputs};
pub use message::{DialogKind, Message};
pub use state::{AppState, IngestReturn, NavPage, Screen};
pub(crate) use state::{is_mobile, min_window_size_task, resolve_mode, resolve_theme, scale_for};

use iced::{Element, Subscription, Task, Theme};

use logolig_core::MessageKey;

use update::update;

// ----------------------------------------------------------------------
// Entry point
// ----------------------------------------------------------------------

/// Entry function called from `main`.
///
/// iced 0.14's `application` takes a boot function as its first argument.
/// The window title is supplied via the `.title(...)` builder method.
/// v1.5.0: title is localised via `state.translator.t(MessageKey::AppTitle)`
/// so it updates automatically on locale change.
pub fn run() -> iced::Result {
    // RFC 013: the system theme is asked once at boot (a task) and followed (a subscription): both
    // arrive as `SystemThemeMode`, in order, the last wins.
    iced::application(
        || {
            (
                AppState::boot(),
                // RFC 034, J24: the window's minimum size, asked once the window exists (the boot
                // task runs after the window opened).
                Task::batch([
                    iced::system::theme().map(Message::SystemThemeMode),
                    min_window_size_task(),
                ]),
            )
        },
        update,
        view,
    )
    .font(snora::lucide::LUCIDE_FONT_BYTES)
    .window(crate::window::settings())
    .title(window_title)
    .theme(theme)
    .scale_factor(scale_for)
    .subscription(subscription)
    .run()
}

fn window_title(state: &AppState) -> String {
    state.translator.t(MessageKey::AppTitle)
}

/// Thin wrapper matching the `application().theme()` signature.
fn theme(state: &AppState) -> Theme {
    resolve_theme(state)
}

fn subscription(_state: &AppState) -> Subscription<Message> {
    // Combine two subscriptions:
    //   (a) iced runtime events — window resize, native file drag/drop and global shortcuts;
    //   (b) the operating system's colour scheme.
    // Toasts need none: the toast stack keeps their countdown and publishes `DismissToast`.
    //
    // v1.26.1: use `iced::event::listen_with` instead of `window::events()`.
    // It receives the same window events but keeps all event routing in one
    // runtime-event subscription and lets us observe FileHovered /
    // FilesHoveredLeft for visible drop-zone feedback.
    let runtime_events =
        iced::event::listen_with(|event, status, _id| runtime_event(event, status));

    let system_theme = iced::system::theme_changes().map(Message::SystemThemeMode);
    Subscription::batch([runtime_events, system_theme])
}

/// What the runtime event subscription makes of one event (a pure function so that the headless
/// tests drive the path the application uses).
pub(crate) fn runtime_event(event: iced::Event, status: iced::event::Status) -> Option<Message> {
    match event {
        // RFC 054 D6: `snora::render` moves the focus on Tab itself and captures the key, so this
        // arm does **not** ask for `Ignored` (the Tab it sees is `Captured`) and never moves the
        // focus: it only asks the application to keep the focused control, and the line under it, in
        // view (`focus::after_tab`).
        iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
            key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Tab),
            modifiers,
            ..
        }) => Some(Message::TabPressed(modifiers)),
        // RFC 019 phase 2: global shortcuts. A key a widget used (text typed into a field,
        // its own editing combinations) is not a shortcut.
        iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
            key,
            physical_key,
            modifiers,
            repeat,
            ..
        }) if status == iced::event::Status::Ignored => {
            crate::shortcuts::shortcut_for(&key, physical_key, modifiers, repeat)
                .map(Message::ShortcutPressed)
        }
        iced::Event::Window(iced::window::Event::FileHovered(_)) => Some(Message::FileDragHovered),
        iced::Event::Window(iced::window::Event::FilesHoveredLeft) => Some(Message::FileDragLeft),
        iced::Event::Window(iced::window::Event::FileDropped(path)) => {
            Some(Message::FileDropped(path))
        }
        iced::Event::Window(iced::window::Event::Resized(size)) => {
            Some(Message::WindowResized(size))
        }
        // v1.17.0: also respond to Opened so window_size is set at startup,
        // not just after the first explicit resize.
        iced::Event::Window(iced::window::Event::Opened { size, .. }) => {
            Some(Message::WindowResized(size))
        }
        _ => None,
    }
}

fn view(state: &AppState) -> Element<'_, Message> {
    crate::shell::view(state)
}

#[cfg(test)]
pub(crate) mod tests;
