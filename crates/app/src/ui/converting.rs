//! Converting screen (v1.16.0; replaces the old Importing / Exporting split).
//!
//! Shown after file ingestion while the export runs in the background.
//! Design decisions (F2):
//! - Indeterminate progress spinner only — no per-step accuracy.
//!   logolig's processing is fast enough (< 1 s for typical inputs) that
//!   a detailed progress bar would paradoxically make the wait feel longer.
//! - Show the source file name so the user knows what is being processed.
//! - A Cancel button under the file name, there from the first frame (RFC 046): reading a drawing can
//!   take long, and the user can always stop it. It sends `Message::LoadCancelRequested`, as Esc does.

use iced::widget::{Space, column, container, text};
use iced::{Element, Length};

use logolig_core::MessageKey;

use crate::app::{AppState, Message};
use crate::ui::cues;

/// The height of the Cancel button, in logical pixels at the default interface size: the empty slot
/// above the spinner is as high, so that adding the button does not move the spinner. The test
/// `the_cancel_button_is_as_high_as_the_slot_above_the_spinner` measures the button against it.
pub(crate) const CANCEL_SLOT: f32 = 45.0;

/// The name of the file the Converting screen shows under the spinner: the file **being loaded**
/// (`source_path`, set when the load starts), not the source asset, which is still the previous
/// file's until the new one has been read (RFC 049). `None` while no path is known.
pub(crate) fn file_name_shown(state: &AppState) -> Option<String> {
    let path = state.source_path.as_ref()?;
    Some(
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned()),
    )
}

/// View for the Converting screen.
pub fn view<'a>(state: &'a AppState) -> Element<'a, Message> {
    let t = &state.translator;

    // Central label area. iced 0.14 has no built-in circular progress widget;
    // use a "busy icon + text" pattern for now (`ui/cues.rs`).
    // Per ABDD §12, convey "in progress" via a shape (not colour alone), from the bundled icon
    // font (RFC 021).
    //
    let main_label = cues::busy(
        t.t(MessageKey::ImportingMessage),
        crate::ui::type_scale::TITLE,
    );

    // Sub-message: show the source file name so the user knows what is being converted.
    // Defensively handle the case where the file name is not yet available:
    // show only the "please wait" message.
    let processing_subtext: Element<'a, Message> = if let Some(name) = file_name_shown(state) {
        let label = format!("{}: {}", t.t(MessageKey::PreviewSourceLabel), name);
        text(label).size(crate::ui::type_scale::BODY).into()
    } else {
        text(t.t(MessageKey::ImportingPleaseWait))
            .size(crate::ui::type_scale::BODY)
            .into()
    };

    // Cancel, under the file name (RFC 046). The spinner and the name stay where they were: the group
    // is centred in the page, so the room the button takes below is given above as well, and a test
    // holds `CANCEL_SLOT` to the button's real height.
    let cancel =
        crate::ui::control(text(t.t(MessageKey::CancelButton)).size(crate::ui::type_scale::BODY))
            .padding([12, 16])
            .on_press(Message::LoadCancelRequested)
            .style(crate::ui::result_view::secondary_button_style);

    let inner = column![
        Space::new().height(Length::Fixed(CANCEL_SLOT)),
        main_label,
        processing_subtext,
        cancel,
    ]
    .spacing(12)
    .align_x(iced::alignment::Horizontal::Center);

    container(inner)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
}
