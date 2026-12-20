//! Application state: screens, navigation pages, `AppState`, and the helpers that read it.

use std::path::PathBuf;

use iced::Theme;
use snora::Toast;

use logolig_core::{
    ExportPlan, MessageKey, PreviewCache, PreviewProfile, SettingsStore, SourceAsset, ThemeMode,
};
use logolig_i18n::{Locale, Translator, detect_system_locale};

use super::Message;
use super::toast::push_warning_toast;

// ----------------------------------------------------------------------
// State model
// ----------------------------------------------------------------------

/// Screen state (§4.2).
///
/// The former `Failed` variant has been removed. Errors are expressed as toasts.
/// Since v1.16.0 the screen state is simplified to three variants:
///
/// - `Empty`: waiting for file input. Drop zone shown.
/// - `Converting`: conversion in progress after file input.
///   Prior to v1.15 this was split into `Importing` and `Exporting`;
///   v1.16 unified them into a single in-memory conversion step.
/// - `Result`: conversion complete. Asset cards and save buttons shown.
///
/// The former `Preview` screen (context preview with surface picker) was removed
/// in v1.16.0. The new flow is drop → convert → inspect result.
/// A collapsible preview panel remains on the Result screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Screen {
    #[default]
    Empty,
    Converting,
    Result,
}

/// The part of the state a rejected file restores (see `AppState::ingest_return`).
#[derive(Debug, Clone)]
pub struct IngestReturn {
    /// The screen that was showing when the file was started.
    pub screen: Screen,
    /// The path of the file that was loaded then.
    pub source_path: Option<PathBuf>,
    /// Whether the preview section of the Result screen was open.
    pub result_preview_open: bool,
}

/// Application-wide state (§4.1).
#[derive(Debug)]
pub struct AppState {
    pub screen: Screen,
    pub theme: ThemeMode,
    /// How large the interface is drawn (RFC 034, J24). Loaded from the settings file at boot, so the
    /// first frame is already at the saved size; `app::scale_for` hands it to iced.
    pub interface_size: logolig_core::InterfaceSize,
    pub source_path: Option<PathBuf>,
    /// Set when the name of the loaded file contradicts its content (RFC 014): the one notice has
    /// been shown, and for a JPEG it already contained the JPEG advisory.
    pub source_format_note: Option<logolig_core::FormatNote>,
    /// What a file that cannot be loaded must give back (RFC 011 / RFC 014, K1b): set when a file is
    /// started and **kept while another is started before it has loaded**, so it always holds what was
    /// on screen before the first of them; cleared when a file has loaded. The result, the source and
    /// the preview are not in it: they are not cleared until the new file has loaded.
    pub ingest_return: Option<IngestReturn>,
    /// The system theme iced last reported (RFC 013). Session-only, never saved: the setting stays
    /// `ThemeMode::System`; `Mode::None` means "no preference or nothing answered" and resolves to Light.
    pub system_theme: iced::theme::Mode,
    pub source_asset: Option<SourceAsset>,
    pub preview: Option<PreviewProfile>,
    /// Resized raster cache for context preview rendering (§5.2).
    /// Rebuilt when the source asset is loaded or the resize algorithm changes.
    pub preview_cache: Option<PreviewCache>,
    pub export_plan: ExportPlan,
    /// snora toast queue. All error and success notifications go through this.
    pub toasts: Vec<Toast<Message>>,
    /// Monotonic counter used to assign unique IDs to toasts.
    pub next_toast_id: u64,

    // v1.3.0: text buffer for the custom-size input in the Customize page.
    // Transient UI state: belongs in the app layer, not in logolig (core).
    pub png_size_input: String,
    /// The edit buffers of the four web manifest fields (RFC 012). The plan only receives valid values.
    pub manifest_inputs: super::ManifestInputs,

    // v1.4.0: settings persistence store. Loaded at startup via load_or_default();
    // updated immediately on every settings change.
    //
    // Kept as `Option<>` so that a storage-init failure degrades gracefully:
    // the app continues to work; only persistence is disabled. E.g. if the
    // config directory is read-only.
    // `locale` is stored in PersistedSettings for i18n (v1.5) even though
    // v1.4 only reads and writes it without applying it.
    pub store: Option<crate::native_store::NativeStore>,

    // v1.5.0: i18n
    /// Active translator. Swap this with `Translator::for_locale(new)` on locale
    /// change; the entire UI reflects the new language after one repaint.
    pub translator: Translator,
    /// User-selected locale override. `None` means use the OS locale.
    /// Changed via the Settings page; persisted in `PersistedSettings.locale`.
    pub locale_override: Option<Locale>,

    // v1.7.0: transparency audit
    /// Transparency status of the most recently loaded image.
    /// `None` means no image is loaded or the audit has not run yet.
    /// Used to prevent duplicate warning toasts for the same image.
    pub transparency: Option<logolig_core::TransparencyReport>,
    // v1.10.0: `preview_checker: bool` was replaced by a PreviewContext variant
    // to prevent meaningless combined states (e.g. tab + checker simultaneously).

    // v1.17.0: `advanced_groups` (AdvancedGroupExpansion) removed;
    // Settings became flat in v1.17.0; accordion state no longer needed.

    // ---------------------------------------------------------------
    // v1.16.0: state for the new screen structure (Empty / Converting / Result)
    // ---------------------------------------------------------------
    /// In-memory conversion result.
    ///
    /// `Some` only while on the Result screen. Cleared on new file input;
    /// populated when conversion completes. The save buttons and the ZIP button read
    /// byte slices from here and write them via `rfd`.
    ///
    /// Prior to v1.16 conversion wrote directly to disk so no in-memory state
    /// was needed. v1.16 made conversion memory-only; the user triggers saves
    /// explicitly.
    pub result_assets: Option<crate::result::ResultAssets>,

    /// Whether the collapsible preview panel on the Result screen is open.
    /// Session-only; not persisted.
    pub result_preview_open: bool,

    // ---------------------------------------------------------------
    // v1.26.1: drag-and-drop feedback state
    // ---------------------------------------------------------------
    /// Whether an OS file drag is currently hovering over the window.
    ///
    /// This is visual feedback only. The actual import still starts from
    /// `Message::FileDropped(path)`. Some Linux Wayland compositors do not
    /// deliver native file-drop events through iced/winit; the drop zone is
    /// also a large click target so users always have an accessible fallback.
    pub file_drag_hovering: bool,

    // ---------------------------------------------------------------
    // v1.17.0 → v1.22.0: window state
    // ---------------------------------------------------------------
    /// Current window size in logical pixels.
    ///
    /// Used for the mobile breakpoint check (`is_mobile`).
    /// The former use to compute the Right Sheet width is no longer relevant;
    /// the Customize page now spans the full body width.

    ///
    /// Defaults to 1280×720; updated by `Message::WindowResized`.
    pub window_size: iced::Size<f32>,

    /// Whether the 'Advanced extras' collapsible in the Customize page is open.
    /// Groups the less-common settings (apple-touch, HTML snippet, web manifest,
    /// monochrome, resize algorithm, vectorize_on_raster). Session-only.
    pub advanced_extras_open: bool,

    // ---------------------------------------------------------------
    // v1.18.0 → v1.22.0: side nav
    // ---------------------------------------------------------------

    // ---------------------------------------------------------------
    /// Currently selected side-nav page.
    ///
    /// - `Home`      — core app flow (drop zone / converting / result).
    /// - `Customize` — output settings (replaces the former right-side drawer).
    /// - `Settings`  — language and theme (replaces the former popup pickers).
    pub nav_page: NavPage,

    // ---------------------------------------------------------------
    // RFC 011: conversion job identity
    // ---------------------------------------------------------------
    /// Id of the newest job; results that carry another id are stale.
    ///
    /// Monotonic, starts at 0, and is incremented only when a new file starts loading
    /// (`start_ingest`). The four asynchronous results (ingest, preview, conversion, SVG
    /// analysis) carry the id of the job that started them.
    pub job_id: u64,
    /// What the workers of RFC 046 are started with: this program and the standard limits, and in a
    /// test a stand-in program and small limits.
    pub worker: crate::worker::Setup,
    /// How to stop the worker that is reading the newest file (RFC 046). `Some` from the start of
    /// the file to the end of its worker (an answer, a failure, or Cancel).
    pub load_stop: Option<crate::worker::Stop>,
    /// How to stop the worker that rebuilds the previews of an SVG. A newer file, or a newer
    /// rebuild, stops it. With `load_stop` that is **two workers at most** at a time.
    pub rebuild_stop: Option<crate::worker::Stop>,
    /// A file dialog (the chooser or a Save dialog) is open and has not answered yet.
    ///
    /// While it is set a further dialog request does nothing; the dialog's answer (cancel or
    /// choice) clears it, a drop never does (RFC 031).
    pub dialog_open: bool,
}

/// v1.22.0: side-nav page discriminant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NavPage {
    /// Main app screen (drop zone → converting → result).
    #[default]
    Home,
    /// Output settings (PNG sizes, ICO, apple-touch, monochrome, etc.).
    Customize,
    /// Language and theme selection.
    Settings,
}

// v1.17.0: AdvancedGroupExpansion / AdvancedGroup removed; settings are flat now.

impl AppState {
    /// Boot function. Loads persisted settings via NativeStore and applies them to AppState.
    ///
    /// On failure shows an error toast and falls back to a default AppState.
    /// The app remains functional even if persistence is unavailable (§ABDD).
    ///
    /// ## i18n initialisation (v1.5.0)
    ///
    /// 1. Use `PersistedSettings.locale` (BCP-47 tag, e.g. "en") if present.
    /// 2. Otherwise detect the OS locale via `sys-locale`.
    /// 3. Fall back to English if neither is supported.
    ///
    /// The resolved Translator is stored in `state.translator`; views call
    /// `state.translator.t(MessageKey::...)` to get localised strings.
    pub fn boot() -> Self {
        let mut state = Self::default();
        let store = crate::native_store::NativeStore::new();
        let mut persisted_locale_tag: Option<String> = None;
        match store.load_or_default() {
            Ok(persisted) => {
                state.export_plan = persisted.export_plan;
                state.theme = persisted.theme;
                state.interface_size = persisted.interface_size;
                persisted_locale_tag = persisted.locale.clone();
                state.store = Some(store);
            }
            Err(err) => {
                // Storage init failure is non-fatal — the app continues.
                // Translator is still default (English) at this point.
                // Once the locale is resolved the next repaint updates all UI strings.
                // This toast stays in English until it expires.
                let title = state.translator.t(MessageKey::ToastSettingsLoadFailedTitle);
                let body = state.translator.t_args(
                    MessageKey::ToastSettingsLoadFailedBody,
                    &[("error", &err.to_string())],
                );
                push_warning_toast(&mut state, &title, &body);
                // store stays None; subsequent persist_settings() calls are no-ops.
            }
        }

        // Locale resolution:
        //   1. PersistedSettings.locale (user override) takes priority.
        //   2. Fall back to OS detection.
        //   3. Use English if nothing resolves.
        let resolved_locale = persisted_locale_tag
            .as_deref()
            .and_then(Locale::from_bcp47)
            .map(|loc| (Some(loc), loc))
            .unwrap_or_else(|| (None, detect_system_locale()));
        state.locale_override = resolved_locale.0;
        state.translator = Translator::for_locale(resolved_locale.1);

        // RFC 012: bad web manifest values in the settings file become the defaults, with one warning (in
        // the language just resolved).
        super::persist::sanitize_loaded_manifest(&mut state);

        state
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            screen: Screen::default(),
            theme: ThemeMode::default(),
            interface_size: logolig_core::InterfaceSize::default(),
            source_path: None,
            source_format_note: None,
            ingest_return: None,
            system_theme: iced::theme::Mode::None,
            source_asset: None,
            preview: None,
            preview_cache: None,
            export_plan: ExportPlan::default(),
            toasts: Vec::new(),
            next_toast_id: 0,
            png_size_input: String::new(),
            manifest_inputs: super::ManifestInputs::default(),
            store: None,
            translator: Translator::default(),
            locale_override: None,
            transparency: None,
            // v1.16.0
            result_assets: None,
            result_preview_open: false,
            // v1.26.1
            file_drag_hovering: false,
            // v1.17.0
            window_size: iced::Size::new(1280.0, 720.0),
            advanced_extras_open: false,
            // v1.18.0 → v1.22.0
            nav_page: NavPage::Home,
            // RFC 011
            job_id: 0,
            worker: crate::worker::Setup::default(),
            load_stop: None,
            rebuild_stop: None,
            dialog_open: false,
        }
    }
}

/// Resolves the iced `Theme` from current app state.
///
/// v1.14.0: exposed as `pub(crate)` so UI modules can resolve theme-palette colours.
pub(crate) fn resolve_theme(state: &AppState) -> Theme {
    match resolve_mode(state.theme, state.system_theme) {
        ThemeMode::Dark => crate::ui::theme::dark(),
        ThemeMode::Light | ThemeMode::System => crate::ui::theme::light(),
    }
}

/// The mode a setting resolves to (RFC 013): never `System`. `Light` and `Dark` ignore the system;
/// `System` follows it (`Dark` only when the system reports dark; no report is Light).
pub(crate) fn resolve_mode(setting: ThemeMode, system: iced::theme::Mode) -> ThemeMode {
    match setting {
        ThemeMode::Light => ThemeMode::Light,
        ThemeMode::Dark => ThemeMode::Dark,
        ThemeMode::System => match system {
            iced::theme::Mode::Dark => ThemeMode::Dark,
            iced::theme::Mode::Light | iced::theme::Mode::None => ThemeMode::Light,
        },
    }
}

/// Returns `true` when the window is narrow enough to be treated as mobile (v1.20.0).
///
/// Window width below `MOBILE_BREAKPOINT_PX` (768 px) is considered mobile.
/// 768 px matches Bootstrap's `md` breakpoint and the original iPad mini portrait
/// width — a threshold widely used in web accessibility work.
///
/// Used throughout the UI: sidebar vs. bottom-nav selection, result-view column count,
/// Customize page width, and header padding.
///
/// On first frame `AppState::window_size` defaults to 1280×720, so the check
/// initially returns `false` (desktop). A resize event corrects it shortly after.
pub(crate) fn is_mobile(state: &AppState) -> bool {
    state.window_size.width < MOBILE_BREAKPOINT_PX
}

/// Mobile breakpoint in logical pixels. See [`is_mobile`] for details.
///
/// "Logical" here is **after the interface size** (RFC 034, J24): iced's `scale_factor` multiplies the
/// system's scaling, and `window::Event::Resized` reports the logical size of that scaled viewport. At
/// Extra large (150 %) a 1280 px wide window reports 853, so the breakpoint compares scaled pixels and
/// a larger interface switches to the phone layout at a wider window, which is what keeps it readable.
/// iced sends no `Resized` event when only the scale changes, so choosing a step rescales
/// `AppState::window_size` itself (`update/settings.rs`): the real run of J24 showed the sidebar staying
/// on screen in a 694 px viewport otherwise.
pub(crate) const MOBILE_BREAKPOINT_PX: f32 = 768.0;

/// The smallest logical window the layout is tested at (the headless matrix of RFC 035: 360 × 480).
/// It is logical, so at any interface size the physical minimum grows with the scale: 540 × 720 at
/// Extra large on a 1.0 display.
pub(crate) const MIN_WINDOW_WIDTH_PX: f32 = 360.0;
/// See [`MIN_WINDOW_WIDTH_PX`].
pub(crate) const MIN_WINDOW_HEIGHT_PX: f32 = 480.0;

/// The minimum window size, in logical pixels.
pub(crate) fn min_window_size() -> iced::Size {
    iced::Size::new(MIN_WINDOW_WIDTH_PX, MIN_WINDOW_HEIGHT_PX)
}

/// The factor iced multiplies the system's display scaling by: the chosen interface size.
pub(crate) fn scale_for(state: &AppState) -> f32 {
    state.interface_size.factor()
}

/// Asks the window to hold [`min_window_size`]. winit converts a logical size with the window's
/// **current** scale (the system's times the interface size) at the moment of the call, so the task
/// runs at boot, once the window exists, and again after every change of the interface size.
pub(crate) fn min_window_size_task() -> iced::Task<super::Message> {
    iced::window::oldest().and_then(|id| iced::window::set_min_size(id, Some(min_window_size())))
}
