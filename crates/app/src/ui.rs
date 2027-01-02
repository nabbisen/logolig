pub mod advanced_drawer;
pub mod choice;
pub mod colors;
pub mod command_keys;
pub mod contrast;
pub mod converting;
pub mod cues;
pub mod customize_page;
pub mod drop_zone;
pub mod preview_panel;
pub mod result_view;
pub mod settings_page;
pub mod sidebar;
pub mod styles;
pub mod theme;
pub mod type_scale;

/// A control (RFC 054 D2). The one place that says which way the application is laid out: **left to
/// right, in both of its languages.** snora needs the direction to put a disabled control's slash at
/// the start of its content; the day the application has a right-to-left language this function, and
/// the `AppLayout`'s `direction` in `shell.rs`, are the places that learn it.
pub(crate) fn control<'a, Message: Clone + 'a>(
    content: impl Into<iced::Element<'a, Message>>,
) -> snora::Control<'a, Message> {
    snora::control(content, snora::LayoutDirection::Ltr)
}
