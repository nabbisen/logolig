//! Customize page content (§5.3).
//!
//! Contains all export settings. Originally a right-side sheet ("drawer"),
//! promoted to a full-page view in v1.22.0 via the Customize nav item.
//!
//! ## v1.10.0: information architecture revision
//!
//! Sections are arranged in the user's natural decision order:
//!
//! 1. **What to export** — artifact types and size groups
//! 2. **Extras** — Web manifest, monochrome (secondary, quieter visual weight)
//! 3. **Rendering quality** — resize algorithm
//!
//! Advanced (rarely-touched) settings are collapsed under a disclosure
//! chevron. The default PNG / ICO sizes are shown but visually de-emphasised
//! to signal "you probably don't need to change these".

pub(crate) mod choices;
mod manifest;
mod styles;
mod svg;

use iced::widget::{column, row, text, text_input};
use iced::{Alignment, Element, Length, Padding};

use snora::Icon;
use snora::lucide;
use snora::widget::icon_element_sized;

use logolig_core::{MessageKey, VtracerPreset};

use crate::app::{AppState, Message, resolve_theme};
use crate::ui::choice::{checkbox, radio_group};
use crate::ui::colors;
use crate::ui::type_scale;
use choices::preset_message_key;
use manifest::{subsection, web_manifest_body};
use styles::{extras_header_style, reset_button_style, secondary_drawer_button_style};
use svg::{algorithm_row, svg_subsection};

// v1.14.0: HEADING_COLOR / MUTED_COLOR / BADGE_MUTED_BG hardcoded constants
// moved to theme-aware helpers in `crate::ui::colors`.
// Fixes "grey text invisible on grey background" in dark mode.

/// The sections of the Customize page, without the footer and without a scroll area.
pub fn body<'a>(state: &'a AppState) -> Element<'a, Message> {
    let t = &state.translator;
    let theme = resolve_theme(state);

    // ----- v1.17.0: right-sheet layout + flat section structure -----
    //
    // Section layout per design spec:
    //  1. Title row ("Settings" + × close button)  [removed in v1.22.0]
    //  2. PNG output sizes: checkboxes + "add custom size"
    //  3. SVG conversion: 3-position slider (Sharp / Default / PhotoRich)
    //  4. Misc: keep-transparency toggle
    //  5. ▶ Advanced settings (collapsible)
    //  6. Footer: ↻ Reset (left-aligned)
    //
    // The v1.15 three-accordion layout (`accordion_group` × 3) is replaced by
    // a flat vertical layout. Only "Advanced" remains collapsible,
    // as a place to hide settings that are rarely needed but should
    // remain accessible (chevron `▶` / `▼`).
    //
    // ICO generation section removed in v1.17.0 (confirmed in Q4). favicon.ico
    // is always output at default sizes (16/32/48 multi-frame); no user toggle.
    // Old ICO size editor removed entirely.

    // ─────────────────────────────────────────────────────────────
    // (1) PNG output sizes: 6 fixed checkboxes + custom size input
    // ─────────────────────────────────────────────────────────────
    //
    // Six preset PNG sizes (16/32/48/96/192/512).
    // 180 (apple-touch) is controlled separately; 256 is available via custom size.
    //
    // Each checkbox reflects whether the size is in export_plan.png_sizes:
    // checking adds it, unchecking removes it. Uses existing
    // PngSizeAddRequested / PngSizeRemoveRequested messages.
    let preset_sizes: [u32; 6] = [16, 32, 48, 96, 192, 512];
    let mut sizes_col = column![
        text(t.t(MessageKey::SectionPngOutputSizes))
            .size(type_scale::TITLE)
            .color(colors::section_label(&theme)),
        blurb(t.t(MessageKey::SectionPngOutputSizesBlurb), &theme),
    ]
    .spacing(8);
    for px in preset_sizes {
        let checked = state.export_plan.png_sizes.contains(&px);
        let label = format!("{} × {}", px, px);
        sizes_col = sizes_col.push(checkbox(checked).label(label).on_toggle(move |on| {
            if on {
                Message::PngPresetSizeAdded(px)
            } else {
                Message::PngSizeRemoveRequested(px)
            }
        }));
    }

    // Show any user-added sizes not in the preset list as removable custom chips.
    let mut custom_present: Vec<u32> = state
        .export_plan
        .png_sizes
        .iter()
        .copied()
        .filter(|p| !preset_sizes.contains(p))
        .collect();
    custom_present.sort();
    for px in &custom_present {
        let label = format!("{} × {}", px, px);
        let removed = *px;
        sizes_col = sizes_col.push(
            checkbox(true)
                .label(label)
                .on_toggle(move |_| Message::PngSizeRemoveRequested(removed)),
        );
    }

    // Custom size input: text_input + Add button in one row.

    let custom_input = row![
        text_input(
            &t.t(MessageKey::CustomSizePlaceholder),
            &state.png_size_input
        )
        .on_input(Message::PngSizeInputChanged)
        .on_submit(Message::PngSizeAddRequested)
        .size(type_scale::BODY)
        .padding(6)
        .style(crate::ui::styles::input_style)
        .width(Length::Fixed(80.0)),
        crate::ui::control(text(t.t(MessageKey::AddCustomSize)).size(type_scale::BODY))
            .padding([6, 10])
            .on_press(Message::PngSizeAddRequested)
            .style(secondary_drawer_button_style),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    // The button's label can be long (Japanese at 16 px): when the two do not fit one line the button
    // moves under the field instead of wrapping its text (RFC 034 J22).
    .wrap()
    .vertical_spacing(6);
    sizes_col = sizes_col.push(custom_input);

    // ─────────────────────────────────────────────────────────────
    // (2) SVG conversion mode: one group of three named presets (RFC 021)
    // ─────────────────────────────────────────────────────────────
    //
    // The vtracer preset (Sharp / Default / PhotoRich) is the one setting behind this section. It
    // was once a Simple-to-Detailed slider and, in Advanced, a pick list of the same three
    // presets under other names; now there is one control, in the main section, by the
    // descriptive names. The stored value is unchanged. The group is one Tab stop and the arrow
    // keys choose.
    let svg_section = column![
        text(t.t(MessageKey::SectionSvgConversion))
            .size(type_scale::TITLE)
            .color(colors::section_label(&theme)),
        blurb(t.t(MessageKey::SectionSvgConversionBlurb), &theme),
        radio_group(
            VtracerPreset::all(),
            &state.export_plan.vtracer_preset,
            |preset| t.t(preset_message_key(*preset)),
            Message::VtracerPresetChanged,
        ),
    ]
    .spacing(6);

    // ─────────────────────────────────────────────────────────────
    // (3) Misc: keep-transparency toggle
    // ─────────────────────────────────────────────────────────────
    //
    // Implemented in v1.21.0. When off, raster outputs (PNG/ICO/mono) are
    // flattened against white via services::flatten. SVG outputs are unaffected.
    let misc_section = column![
        text(t.t(MessageKey::SectionMisc))
            .size(type_scale::TITLE)
            .color(colors::section_label(&theme)),
        blurb(t.t(MessageKey::KeepTransparencyBlurb), &theme),
        checkbox(state.export_plan.keep_transparency)
            .label(t.t(MessageKey::KeepTransparency))
            .on_toggle(Message::KeepTransparencyToggled),
    ]
    .spacing(8);

    // ─────────────────────────────────────────────────────────────
    // (4) ▶ Advanced settings (collapsible): rarely-needed settings
    // ─────────────────────────────────────────────────────────────
    //
    // Advanced settings not shown in the main sections:
    // - Apple touch icon (180×180 PNG)
    // - HTML snippet output
    // - Web manifest + its fields
    // - Monochrome (BT.709 greyscale)
    // - Resize algorithm
    // - Vectorise raster (vectorize_on_raster)
    // The state is a chevron from the icon font (RFC 021: no text glyph as a state cue).
    let extras_chevron = if state.advanced_extras_open {
        lucide::ChevronDown
    } else {
        lucide::ChevronRight
    };
    // `keeps_focus`: pressing it from the keyboard adds or removes Tab stops, and the focus
    // stays on this control (snora 0.66, RFC-137); a click focuses nothing.
    let extras_header = crate::ui::control(
        row![
            icon_element_sized::<Message>(&Icon::Lucide(extras_chevron), type_scale::ICON_SMALL),
            text(t.t(MessageKey::AdvancedExtrasSection))
                .size(type_scale::BODY)
                .color(colors::group_heading(&theme)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .keeps_focus("disclosure-advanced-header")
    .padding(Padding::default().top(8).bottom(8))
    .width(Length::Fill)
    .on_press(Message::AdvancedExtrasToggled)
    .style(extras_header_style);

    let extras_body: Element<'a, Message> = if state.advanced_extras_open {
        column![
            // Apple touch icon
            checkbox(state.export_plan.include_apple_touch)
                .label(t.t(MessageKey::IncludeAppleTouchLabel))
                .on_toggle(Message::IncludeAppleTouchToggled),
            // HTML snippet
            checkbox(state.export_plan.include_html_snippet)
                .label(t.t(MessageKey::IncludeHtmlSnippetLabel))
                .on_toggle(Message::IncludeHtmlSnippetToggled),
            // SVG output toggle + vectorise-raster (grouped)
            svg_subsection(state),
            // Web manifest (with child fields)
            subsection(
                &t.t(MessageKey::SectionWebManifest),
                Some(&t.t(MessageKey::SectionWebManifestBlurb)),
                web_manifest_body(state),
                colors::muted_text(&theme),
            ),
            // Microsoft app logos
            subsection(
                &t.t(MessageKey::SectionMicrosoftAppLogos),
                Some(&t.t(MessageKey::SectionMicrosoftAppLogosBlurb)),
                checkbox(state.export_plan.include_microsoft_app_logos)
                    .label(t.t(MessageKey::IncludeMicrosoftAppLogosLabel))
                    .on_toggle(Message::IncludeMicrosoftAppLogosToggled)
                    .into(),
                colors::muted_text(&theme),
            ),
            // Monochrome
            subsection(
                &t.t(MessageKey::SectionMonochrome),
                Some(&t.t(MessageKey::SectionMonochromeBlurb)),
                checkbox(state.export_plan.monochrome)
                    .label(t.t(MessageKey::IncludeMonochromeLabel))
                    .on_toggle(Message::IncludeMonochromeToggled)
                    .into(),
                colors::muted_text(&theme),
            ),
            // Resize algorithm
            subsection(
                &t.t(MessageKey::SectionResize),
                Some(&t.t(MessageKey::SectionResizeBlurb)),
                algorithm_row(state),
                colors::muted_text(&theme),
            ),
        ]
        .spacing(12)
        .into()
    } else {
        iced::widget::Space::new().height(Length::Shrink).into()
    };

    let extras_section = column![extras_header, extras_body].spacing(2);

    // ─────────────────────────────────────────────────────────────
    // Main body: the sections, one after the other. The page (`customize_page`) puts them in its
    // one scroll area (RFC 027 J14a: no scroll area inside another).
    // ─────────────────────────────────────────────────────────────
    column![sizes_col, svg_section, misc_section, extras_section,]
        .spacing(20)
        .into()
}

/// The one muted line under a section heading that says what the section is for (RFC 034, J23): the
/// secondary step, in the muted text colour (the same look as the blurbs of the Advanced block).
fn blurb<'a>(sentence: String, theme: &iced::Theme) -> Element<'a, Message> {
    text(sentence)
        .size(type_scale::SECONDARY)
        .color(colors::muted_text(theme))
        .into()
}

/// The footer of the page: "Reset to defaults" (↻ and the label), outside the scroll area, so it
/// stays in view.
pub fn footer<'a>(state: &'a AppState) -> Element<'a, Message> {
    let t = &state.translator;
    row![
        crate::ui::control(
            row![
                text("↻").size(type_scale::BODY),
                text(t.t(MessageKey::ResetButton)).size(type_scale::BODY),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([8, 16])
        .on_press(Message::ExportPlanResetRequested)
        .style(reset_button_style),
        iced::widget::Space::new().width(Length::Fill),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}
