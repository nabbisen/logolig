//! Settings page (v1.22.0).
//!
//! When the user selects "Settings" in the side nav, the main body switches
//! to this page. It replaces the v1.18.0 locale and theme popup overlays with
//! a full-page layout — more readable, one click to reach.

use iced::widget::{column, container, row, scrollable, text};
use iced::{Element, Length, Theme};

use logolig_core::{InterfaceSize, MessageKey, ThemeMode};
use logolig_i18n::Locale;

use crate::app::{AppState, Message, resolve_theme};
use crate::ui::choice::radio_group;
use crate::ui::colors;
use crate::ui::type_scale;

/// The text of the theme group's "System" row (RFC 013): it says what System does right now, in
/// words (never by colour alone). A reported theme is named ("System (currently Dark)"); no report,
/// whether no service answered or the system has no preference (the program cannot tell which), says
/// so and that the page is Light. The preview's Surface picker keeps the plain "System".
pub fn system_option_label(state: &AppState) -> String {
    let t = &state.translator;
    let name = match state.system_theme {
        iced::theme::Mode::Dark => MessageKey::ThemeNameDark,
        iced::theme::Mode::Light => MessageKey::ThemeNameLight,
        iced::theme::Mode::None => return t.t(MessageKey::ThemeSystemNotReported),
    };
    t.t_args(MessageKey::ThemeSystemCurrently, &[("theme", &t.t(name))])
}

/// Root view. Called from `shell::body()`.
pub fn view(state: &AppState) -> Element<'_, Message> {
    let theme = resolve_theme(state);
    let t = &state.translator;

    let language_section = section(
        t.t(MessageKey::SidebarLabelLocale),
        radio_group(
            [Some(Locale::Ja), Some(Locale::En), None],
            &state.locale_override,
            |locale| match locale {
                Some(Locale::Ja) => t.t(MessageKey::LocaleNameJa),
                Some(Locale::En) => t.t(MessageKey::LocaleNameEn),
                None => t.t(MessageKey::LocaleSystem),
            },
            Message::LocalePicked,
        )
        .into(),
        &theme,
    );

    let theme_section = section(
        t.t(MessageKey::SidebarLabelTheme),
        radio_group(
            [ThemeMode::Light, ThemeMode::Dark, ThemeMode::System],
            &state.theme,
            |mode| match mode {
                ThemeMode::Light => t.t(MessageKey::ThemeNameLight),
                ThemeMode::Dark => t.t(MessageKey::ThemeNameDark),
                ThemeMode::System => system_option_label(state),
            },
            Message::ThemePicked,
        )
        .into(),
        &theme,
    );

    // RFC 034, J24: how large the whole interface is drawn. It sits after Theme and before the
    // shortcuts. The page itself growing as the choice is made is the preview: the names are not
    // each drawn at their own size (snora's radio labels have one size).
    let interface_size_section = section(
        t.t(MessageKey::SectionInterfaceSize),
        column![
            text(t.t(MessageKey::SectionInterfaceSizeBlurb))
                .size(type_scale::SECONDARY)
                .color(colors::muted_text(&theme)),
            // Fixed id: the update that changes the step asks for the focus back on the group
            // (the layout can switch, and the navigation then moves in the Tab order).
            crate::focus::size_group(radio_group(
                InterfaceSize::all(),
                &state.interface_size,
                |size| t.t(match size {
                    InterfaceSize::Normal => MessageKey::InterfaceSizeNormal,
                    InterfaceSize::Large => MessageKey::InterfaceSizeLarge,
                    InterfaceSize::ExtraLarge => MessageKey::InterfaceSizeExtraLarge,
                    // `InterfaceSize` is `#[non_exhaustive]`: a step added later needs its own name.
                    _ => MessageKey::InterfaceSizeNormal,
                }),
                Message::InterfaceSizeChosen,
            ))
        ]
        .spacing(8)
        .into(),
        &theme,
    );

    let shortcuts_section = shortcuts_section(state, &theme);

    // The page scrolls as one (RFC 026), like Customize: at a height or width that does not hold
    // the content nothing is squeezed out; the content and its order do not change.
    scrollable(
        container(
            column![
                language_section,
                theme_section,
                interface_size_section,
                shortcuts_section
            ]
            .spacing(32)
            .padding([24, 32])
            .max_width(480),
        )
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

// ---------------------------------------------------------------------------
// Section
// ---------------------------------------------------------------------------

fn section<'a>(
    title: String,
    content: Element<'a, Message>,
    theme: &Theme,
) -> Element<'a, Message> {
    let heading = text(title)
        .size(type_scale::TITLE)
        .color(colors::page_title(theme));

    column![heading, content].spacing(12).into()
}

// ---------------------------------------------------------------------------
// Keyboard shortcuts (RFC 019 phase 2)
// ---------------------------------------------------------------------------

/// Width of the column that holds the key combinations.
const SHORTCUT_KEYS_WIDTH: f32 = 140.0;

/// The list of global shortcuts and the honest note about what the keyboard cannot do yet.
///
/// The key labels are not translated; the command key is `Ctrl` (`Cmd` on macOS).
fn shortcuts_section<'a>(state: &'a AppState, theme: &Theme) -> Element<'a, Message> {
    let t = &state.translator;
    let cmd = crate::shortcuts::command_key_label();

    let rows = [
        (format!("{cmd}+O"), MessageKey::ShortcutChooseFile),
        (format!("{cmd}+S"), MessageKey::ShortcutDownloadAll),
        ("Esc".to_string(), MessageKey::ShortcutEscape),
        (format!("{cmd}+1 / 2 / 3"), MessageKey::ShortcutPages),
        ("F1".to_string(), MessageKey::ShortcutHelp),
    ];
    let text_color = theme.extended_palette().background.base.text;

    let list = rows
        .into_iter()
        .fold(column![].spacing(8), |list, (keys, action)| {
            list.push(
                row![
                    text(keys)
                        .size(type_scale::SECONDARY)
                        .color(colors::page_title(theme))
                        .width(Length::Fixed(SHORTCUT_KEYS_WIDTH)),
                    text(t.t(action))
                        .size(type_scale::SECONDARY)
                        .color(text_color),
                ]
                .spacing(12),
            )
        });

    // The note that Tab was not available is gone: it is (RFC 027, J14b).
    section(t.t(MessageKey::ShortcutsSectionTitle), list.into(), theme)
}
