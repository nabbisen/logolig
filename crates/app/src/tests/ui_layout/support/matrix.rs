//! The screens, window sizes and languages the layout tests run over (RFC 035).

use iced::Size;
use logolig_core::{ExportPlan, WebManifestSettings};
use logolig_i18n::{Locale, Translator};

use crate::app::tests::support::result_assets_of_cards;

use crate::app::{AppState, NavPage, Screen};

// ---------------------------------------------------------------------------------------------
// The matrix
// ---------------------------------------------------------------------------------------------

/// The screens of the application that are checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Case {
    Home,
    /// Home after Back from a result: the drop zone and, below it, the history card with "View
    /// results →" (RFC 027 J14b: it was in no case before).
    HomeWithHistory,
    Converting,
    /// The result of the default plan: 7 cards.
    ResultDefault,
    /// The result with every option on: 16 cards.
    ResultAllOptions,
    /// Customize with the advanced settings open and every option on (the widest set of controls).
    CustomizeAdvanced,
    /// The same, with every web manifest field typed in with an invalid value: each of the four
    /// shows its error line (an icon and a sentence; RFC 012).
    CustomizeManifestErrors,
    Settings,
    /// Settings when the system reports Dark / Light (RFC 013): the "System" row reads "System
    /// (currently Dark)" / "System (currently Light)"; plain `Settings` is the not-reported state.
    SettingsSystemDark,
    SettingsSystemLight,
    /// The result of the default plan with the preview panel open (the "View as" and "Surface"
    /// pickers, enabled).
    ResultPreview,
    /// The same with the transparency checker as the context: the Surface picker is disabled.
    ResultPreviewChecker,
}

impl Case {
    /// The Settings page in any of the three states of its "System" row. It marks the selected theme
    /// and so lays out differently on Dark than on Light.
    pub(in super::super) fn is_settings(self) -> bool {
        matches!(
            self,
            Case::Settings | Case::SettingsSystemDark | Case::SettingsSystemLight
        )
    }
}

pub(in super::super) const CASES: [Case; 12] = [
    Case::Home,
    Case::HomeWithHistory,
    Case::Converting,
    Case::ResultDefault,
    Case::ResultAllOptions,
    Case::CustomizeAdvanced,
    Case::CustomizeManifestErrors,
    Case::Settings,
    Case::SettingsSystemDark,
    Case::SettingsSystemLight,
    Case::ResultPreview,
    Case::ResultPreviewChecker,
];

/// The window sizes, in logical pixels. 767 and 768 straddle the mobile breakpoint. 853 × 480 is
/// what a 1280 × 720 window reports at the Extra large interface size (RFC 034, J24: a layout depends
/// only on the logical size, so this size stands for the 150 % step).
pub(in super::super) const SIZES: [(f32, f32); 8] = [
    (1280.0, 720.0),
    (853.0, 480.0),
    (1024.0, 600.0),
    (800.0, 600.0),
    (767.0, 480.0),
    (768.0, 480.0),
    (640.0, 480.0),
    (360.0, 640.0),
];

/// One combination of the matrix.
#[derive(Debug, Clone, Copy)]
pub(in super::super) struct Combo {
    pub(in super::super) case: Case,
    pub(in super::super) size: Size,
    pub(in super::super) locale: Locale,
    pub(in super::super) dark: bool,
}

impl Combo {
    pub(in super::super) fn describe(&self) -> String {
        format!(
            "{:?} {}x{} {} {}",
            self.case,
            self.size.width,
            self.size.height,
            self.locale.as_bcp47(),
            if self.dark { "Dark" } else { "Light" }
        )
    }

    /// The state the application is in for this combination.
    pub(in super::super) fn state(&self) -> AppState {
        let all_options = matches!(
            self.case,
            Case::ResultAllOptions | Case::CustomizeAdvanced | Case::CustomizeManifestErrors
        );
        let export_plan = if all_options {
            ExportPlan {
                monochrome: true,
                include_microsoft_app_logos: true,
                web_manifest: Some(WebManifestSettings::default()),
                ..ExportPlan::default()
            }
        } else {
            ExportPlan::default()
        };
        let mut state = AppState {
            window_size: self.size,
            theme: if self.dark {
                logolig_core::ThemeMode::Dark
            } else {
                logolig_core::ThemeMode::Light
            },
            translator: Translator::for_locale(self.locale),
            locale_override: Some(self.locale),
            export_plan,
            ..AppState::default()
        };
        // The manifest form shows its edit buffers (RFC 012): they start as the plan's values.
        if let Some(manifest) = state.export_plan.web_manifest.as_ref() {
            state.manifest_inputs = crate::app::ManifestInputs::from_settings(manifest);
        }
        if self.case == Case::CustomizeManifestErrors {
            use crate::app::ManifestField::{BackgroundColor, Name, ShortName, ThemeColor};
            for (field, text) in [
                (Name, ""),
                (ShortName, "   "),
                (ThemeColor, "red"),
                (BackgroundColor, "#12"),
            ] {
                state.manifest_inputs.set(field, text.to_string());
            }
        }
        match self.case {
            Case::Home => {}
            Case::HomeWithHistory => state.result_assets = Some(result_assets_of_cards(false)),
            Case::Converting => state.screen = Screen::Converting,
            Case::ResultDefault | Case::ResultAllOptions => {
                state.screen = Screen::Result;
                state.result_assets = Some(result_assets_of_cards(all_options));
            }
            Case::CustomizeAdvanced | Case::CustomizeManifestErrors => {
                state.nav_page = NavPage::Customize;
                state.advanced_extras_open = true;
            }
            Case::Settings => state.nav_page = NavPage::Settings,
            Case::SettingsSystemDark => {
                state.nav_page = NavPage::Settings;
                state.system_theme = iced::theme::Mode::Dark;
            }
            Case::SettingsSystemLight => {
                state.nav_page = NavPage::Settings;
                state.system_theme = iced::theme::Mode::Light;
            }
            Case::ResultPreview | Case::ResultPreviewChecker => {
                state.screen = Screen::Result;
                state.result_assets = Some(result_assets_of_cards(false));
                state.result_preview_open = true;
                if self.case == Case::ResultPreviewChecker {
                    state.preview = Some(logolig_core::PreviewProfile {
                        context: logolig_core::PreviewContext::TransparencyChecker,
                        background: logolig_core::ThemeMode::Light,
                    });
                }
            }
        }
        state
    }
}

/// Every (screen, size, language, theme).
pub(in super::super) fn matrix() -> Vec<Combo> {
    let mut all = Vec::new();
    for case in CASES {
        for (w, h) in SIZES {
            for locale in Locale::all() {
                for dark in [false, true] {
                    all.push(Combo {
                        case,
                        size: Size::new(w, h),
                        locale,
                        dark,
                    });
                }
            }
        }
    }
    all
}

/// The combinations whose layout is measured and hovered: the whole matrix on the Light theme,
/// and the Settings page on both themes. Elsewhere the layout does not depend on the theme, so
/// Dark would repeat every answer; Settings marks the selected theme with a check mark and so
/// lays out differently (both proved over the whole matrix by `theme`).
pub(in super::super) fn layout_matrix() -> Vec<Combo> {
    matrix()
        .into_iter()
        .filter(|combo| !combo.dark || combo.case.is_settings())
        .collect()
}
