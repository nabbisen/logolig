//! Result screen (v1.16.0; replaces ExportReady).
//!
//! ## Layout (RFC 026)
//!
//! Three parts: a fixed header with "Back", a scrolling middle with everything the user may want
//! to look at, and a fixed footer with "Download all". The two controls that matter are never
//! behind a scroll, whatever the window height, the number of cards or the language.
//!
//! ```text
//! ┌──────────────────────────────────────────────────────┐
//! │ [← Back]                                    (header) │
//! ├──────────────────────────────────────────────────────┤
//! │ ✓  Conversion complete!                              │
//! │ Generated assets                         (the middle │
//! │ │favicon.ico│ │icon-16.png│ │icon-32.png│  scrolls)  │
//! │ │ [thumb]   │ │ [thumb]   │ │ [thumb]   │            │
//! │ │ ICO 46 K  │ │ 16×16 .6K │ │ 32×32 1 K │            │
//! │ │    [↓]    │ │    [↓]    │ │    [↓]    │            │
//! │ ▶ Preview                                            │
//! ├──────────────────────────────────────────────────────┤
//! │             [↓ Download all]                (footer) │
//! └──────────────────────────────────────────────────────┘
//! ```

use iced::widget::{Space, column, container, image, row, text};
use iced::{Background, Border, Color, Element, Length, Padding, Theme};

use snora::Icon;
use snora::lucide;
use snora::widget::icon_element_sized;

use logolig::{MessageKey, Rgba8};
use logolig_i18n::Translator;

use crate::app::{AppState, Message, resolve_theme};
use crate::result::{ResultAssetItem, ResultAssetKind, ResultAssets};
use crate::ui::colors;
use crate::ui::cues;
use crate::ui::type_scale;

/// Entry point for the Result screen.
pub fn view<'a>(state: &'a AppState) -> Element<'a, Message> {
    let t = &state.translator;
    let theme = resolve_theme(state);

    // If result_assets is None (unexpected state or old flow)
    // fall back to the preview_panel so nothing breaks.
    // In normal operation, IngestCompleted → Converting → ConvertCompleted
    // always produces Some, so this branch is never reached.
    let Some(assets) = state.result_assets.as_ref() else {
        return crate::ui::preview_panel::view(state);
    };

    // 1. Headline: ✓ Conversion complete!
    let headline = container(
        row![
            // Success marker. Per ABDD §12, convey success by a shape (not colour alone): the
            // lucide check icon (RFC 021: a state cue is never a text glyph). The large size
            // makes it the focal element.
            cues::success(type_scale::HEADING),
            text(t.t(MessageKey::ResultSuccessHeadline))
                .size(type_scale::HEADING)
                .color(colors::page_title(&theme)),
        ]
        .spacing(12)
        .align_y(iced::Alignment::Center),
    )
    .center_x(Length::Fill)
    .padding(Padding::default().top(8).bottom(4));

    // 2. Sub-heading: generated assets list
    let subheading = text(t.t(MessageKey::ResultAssetsSubheading))
        .size(type_scale::SECONDARY)
        .color(colors::muted_text(&theme));

    // 3. Asset card grid (3 columns)
    // v1.20.0: 2 columns on mobile, 3 on desktop.
    // 1 column is too tall for 7–12 items; 2 columns fits 4–6 per screen,
    // an acceptable scroll amount on mobile.
    // RFC 034 J22: the larger text needs wider cards: below 900 px the desktop layout also takes two
    // columns, so that the longest file name ("mono/apple-touch-icon.png") stays on one line and the
    // Save buttons of a row stay level.
    let columns = if crate::app::is_mobile(state) || state.window_size.width < THREE_COLUMNS_FROM {
        2
    } else {
        3
    };
    let compact = crate::app::is_mobile(state);
    let grid = build_grid(assets, columns, compact, &theme, t);

    // 4. ZIP "Download all" button: the fixed footer.
    let download_all = container(
        snora::control(
            row![
                icon_element_sized::<Message>(
                    &Icon::Lucide(lucide::Download),
                    type_scale::ICON_SMALL
                ),
                text(t.t(MessageKey::ResultDownloadAllButton)).size(type_scale::BODY),
            ]
            .spacing(10)
            .align_y(iced::Alignment::Center),
        )
        .padding([12, 28])
        .on_press(Message::DownloadAllRequested)
        .style(crate::ui::styles::primary_button_style),
    )
    .center_x(Length::Fill)
    .padding(Padding::default().top(16).bottom(8));

    // 5. Preview collapsible section — optional, user-expanded
    // Shows as a toggle button; when expanded, embeds the preview_panel
    // with View-as / Surface picker.
    // The state is a chevron from the icon font (RFC 021: no text glyph as a state cue).
    let chevron = if state.result_preview_open {
        lucide::ChevronDown
    } else {
        lucide::ChevronRight
    };
    // `keeps_focus`: pressing it from the keyboard adds or removes Tab stops, and the focus
    // stays on this control (snora 0.66, RFC-137); a click focuses nothing.
    let preview_toggle = snora::control(
        row![
            icon_element_sized::<Message>(&Icon::Lucide(chevron), type_scale::ICON_SMALL),
            text(t.t(MessageKey::ResultPreviewToggle)).size(type_scale::BODY),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center),
    )
    .keeps_focus("disclosure-preview-toggle")
    .padding([6, 12])
    .on_press(Message::ResultPreviewToggled)
    .style(toggle_button_style);

    // 6. Preview panel (expanded state only)
    let preview_panel: Element<'a, Message> = if state.result_preview_open {
        // Embeds the existing preview_panel directly. Headings / action rows
        // come from this screen, so using preview_panel::view() as a collapsible
        // can double-render titles. Acceptable in phase B;
        // refactor to "preview only" in a later version.
        //
        //
        crate::ui::preview_panel::view(state)
    } else {
        Space::new().height(Length::Shrink).into()
    };

    // 7. Header: the Back button only (re-selecting drops a new file, so explicit Re-select was
    //    removed in v1.16). Fixed, like the footer.
    let header = row![
        snora::control(text(t.t(MessageKey::EditCancelButton)).size(type_scale::BODY))
            .padding([12, 16])
            .on_press(Message::EditCancelled)
            .style(secondary_button_style),
        Space::new().width(Length::Fill),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);

    // The middle is the one scroll area: everything the user may want to look at, in order
    // (the asset list can be long). v1.22.0 put "Download all" after the preview; RFC 026 keeps
    // it after everything else and makes it a fixed footer, so it is always in view.
    let middle = column![
        headline,
        container(subheading).center_x(Length::Fill),
        grid,
        container(preview_toggle).center_x(Length::Fill),
        preview_panel,
    ]
    .spacing(12)
    .padding(Padding::default().left(8).right(8).top(4).bottom(8));

    let middle = iced::widget::scrollable(middle)
        .width(Length::Fill)
        .height(Length::Fill);

    column![
        container(header).padding(Padding::default().left(8).right(8).top(8)),
        middle,
        download_all,
    ]
    .spacing(4)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// The window width from which the result grid has three columns.
const THREE_COLUMNS_FROM: f32 = 900.0;

/// Build an asset card grid with the given number of columns.
///
/// v1.20.0: column count is a parameter (3 desktop / 2 mobile).
fn build_grid<'a>(
    assets: &'a ResultAssets,
    columns: usize,
    compact: bool,
    theme: &Theme,
    t: &Translator,
) -> Element<'a, Message> {
    let mut col = column![].spacing(12);
    let mut cur_row = row![].spacing(12);
    let mut count_in_row = 0usize;
    for (idx, item) in assets.items.iter().enumerate() {
        cur_row = cur_row.push(asset_card(idx, item, compact, theme, t));
        count_in_row += 1;
        if count_in_row == columns {
            col = col.push(cur_row);
            cur_row = row![].spacing(12);
            count_in_row = 0;
        }
    }
    // Flush any partial final row (fill trailing cells with Space)
    if count_in_row > 0 {
        for _ in count_in_row..columns {
            cur_row = cur_row.push(Space::new().width(Length::FillPortion(1)));
        }
        col = col.push(cur_row);
    }
    col.into()
}

/// One asset card.
fn asset_card<'a>(
    idx: usize,
    item: &'a ResultAssetItem,
    compact: bool,
    theme: &Theme,
    t: &Translator,
) -> Element<'a, Message> {
    // Source file name (abbreviated)
    let file_name_text = text(item.relative_path.clone())
        .size(type_scale::SECONDARY)
        .color(colors::file_name(theme));

    // Thumbnail area: decoded raster for images, placeholder icon for text
    let thumb: Element<'a, Message> = match &item.thumbnail {
        Some(rgba) => raster_thumbnail(rgba),
        None => placeholder_thumbnail(item.kind, theme),
    };

    // Meta row: badge (ICO / PNG / SVG / HTML / JSON) + dimensions (images) + size
    let badge = text(item.kind.badge_label(t))
        .size(type_scale::SECONDARY)
        .color(colors::section_label(theme));
    let size_label = text(item.size_display())
        .size(type_scale::SECONDARY)
        .color(colors::muted_text(theme));
    let dim_text: Element<'a, Message> = if let Some(d) = item.dimensions_display() {
        text(d)
            .size(type_scale::SECONDARY)
            .color(colors::muted_text(theme))
            .into()
    } else {
        Space::new().width(Length::Shrink).into()
    };
    // On a phone the card is about 140 px wide inside: kind, dimensions and size do not fit one line at
    // 14 px (they wrapped, and the size broke in two), so the size takes a line of its own (J22).
    let meta_row: Element<'a, Message> = if compact {
        column![row![badge, dim_text].spacing(8), size_label]
            .spacing(2)
            .into()
    } else {
        row![
            badge,
            dim_text,
            Space::new().width(Length::Fill),
            size_label
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center)
        .into()
    };

    // Download button uses icon + text so the action is visible without hover.
    let dl_button = snora::control(
        row![
            icon_element_sized::<Message>(&Icon::Lucide(lucide::Download), type_scale::ICON_SMALL),
            text(t.t(MessageKey::ResultDownloadOne))
                .size(type_scale::BODY)
                .color(colors::file_name(theme)),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center),
    )
    .padding([6, 12])
    .on_press(Message::DownloadOneRequested(idx))
    .style(download_button_style);

    let inner = column![
        file_name_text,
        thumb,
        meta_row,
        container(dl_button).center_x(Length::Fill)
    ]
    .spacing(8);

    container(inner)
        .padding(12)
        .width(Length::FillPortion(1))
        .style(|theme: &Theme| {
            let palette = theme.extended_palette();
            iced::widget::container::Style {
                background: Some(Background::Color(palette.background.weak.color)),
                border: Border {
                    color: palette.background.strong.color,
                    width: 1.0,
                    radius: 8.0.into(),
                },
                ..Default::default()
            }
        })
        .into()
}

/// Image thumbnail. `Length::Fill` scales it to fill the available frame.
fn raster_thumbnail<'a>(rgba: &'a Rgba8) -> Element<'a, Message> {
    // image::Handle::from_rgba takes (width, height, Vec<u8>)
    let handle = image::Handle::from_rgba(rgba.width, rgba.height, rgba.pixels.to_vec());
    container(
        image(handle)
            .width(Length::Fill)
            .height(Length::Fixed(80.0))
            .content_fit(iced::ContentFit::Contain),
    )
    .center_x(Length::Fill)
    .center_y(Length::Fixed(80.0))
    .into()
}

/// Placeholder thumbnail for text-based assets (HTML snippet / Web manifest / SVG).
/// Shows a large document icon.
fn placeholder_thumbnail<'a>(kind: ResultAssetKind, theme: &Theme) -> Element<'a, Message> {
    let glyph = match kind {
        ResultAssetKind::HtmlSnippet => "{}",
        ResultAssetKind::WebManifest => "{ }",
        ResultAssetKind::Svg => "<>",
        _ => "•",
    };
    container(
        text(glyph)
            .size(type_scale::HEADING)
            .color(colors::muted_text(theme)),
    )
    .center_x(Length::Fill)
    .center_y(Length::Fixed(80.0))
    .into()
}

/// Collapsible toggle button style (transparent + subtle hover fill).
fn toggle_button_style(
    theme: &Theme,
    status: iced::widget::button::Status,
) -> iced::widget::button::Style {
    let palette = theme.extended_palette();
    let bg = match status {
        iced::widget::button::Status::Hovered => palette.background.weak.color,
        _ => Color::TRANSPARENT,
    };
    iced::widget::button::Style {
        background: Some(Background::Color(bg)),
        text_color: palette.background.weak.text,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    }
}

/// Individual download button style (auxiliary, not over-emphasised).
fn download_button_style(
    theme: &Theme,
    status: iced::widget::button::Status,
) -> iced::widget::button::Style {
    let palette = theme.extended_palette();
    let bg = match status {
        iced::widget::button::Status::Hovered => palette.background.weak.color,
        _ => Color::TRANSPARENT,
    };
    iced::widget::button::Style {
        background: Some(Background::Color(bg)),
        text_color: palette.background.weak.text,
        border: Border {
            color: colors::control_border(theme),
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    }
}

/// "← Back" auxiliary button style (matches preview_panel secondary).
pub(crate) fn secondary_button_style(
    theme: &Theme,
    status: iced::widget::button::Status,
) -> iced::widget::button::Style {
    let palette = theme.extended_palette();
    let bg = match status {
        iced::widget::button::Status::Hovered => palette.background.weak.color,
        _ => Color::TRANSPARENT,
    };
    iced::widget::button::Style {
        background: Some(Background::Color(bg)),
        text_color: palette.background.weak.text,
        border: Border {
            color: colors::control_border(theme),
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    }
}
