//! Events the tests send, the probe of a state, and the shape of a finding.

use iced::{Point, Rectangle, Size, mouse};
use iced_test::core::Event;

use super::*;
use crate::app::{AppState, Message};

/// The interface of `state` laid out at `size`.
pub(in super::super) fn probe_of(state: &AppState, size: Size) -> Probe<'_, Message> {
    Probe::new(crate::shell::view(state), size)
}

/// A fixed first instant for the tests' redraws: the tests move time by choosing the instants they
/// draw at (RFC 054 U1), never by reading the clock again.
pub(in super::super) fn epoch() -> std::time::Instant {
    static EPOCH: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    *EPOCH.get_or_init(std::time::Instant::now)
}

/// A key press as the window delivers it, without text (arrows, Enter, Space, Tab).
pub(in super::super) fn key_press(key: iced::keyboard::Key) -> Event {
    key_press_with(key, iced::keyboard::Modifiers::empty())
}

/// [`key_press`] with modifiers held.
pub(in super::super) fn key_press_with(
    key: iced::keyboard::Key,
    modifiers: iced::keyboard::Modifiers,
) -> Event {
    Event::Keyboard(iced_test::core::keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key,
        physical_key: iced_test::core::keyboard::key::Physical::Code(
            iced_test::core::keyboard::key::Code::Escape,
        ),
        location: iced_test::core::keyboard::Location::Standard,
        modifiers,
        repeat: false,
        text: None,
    })
}

/// The events of a left click at `at`: the pointer moves there, presses and releases.
pub(in super::super) fn click_events(at: Point) -> Vec<Event> {
    vec![
        Event::Mouse(mouse::Event::CursorMoved { position: at }),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ]
}

/// A finding: one property failing at one place.
#[derive(Debug, Clone)]
pub(in super::super) struct Finding {
    pub(in super::super) combo: String,
    pub(in super::super) what: String,
}

impl std::fmt::Display for Finding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.combo, self.what)
    }
}

/// The label of the first text that lies inside `area`, for naming a control in a finding.
pub(in super::super) fn label_in(seen: &[Seen], area: Rectangle) -> String {
    seen.iter()
        .find(|s| {
            s.kind == Kind::Text && !s.text.trim().is_empty() && area.contains(s.bounds.center())
        })
        .map(|s| s.text.clone())
        .unwrap_or_else(|| "(no label)".to_string())
}
