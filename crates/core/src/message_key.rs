//! Translation keys (v1.5.0).
//!
//! Every UI string and error message is referenced through this enum.
//! `logolig-i18n` holds per-locale dictionaries and maps `MessageKey` to strings.
//!
//! ## Why an enum
//!
//! String keys (e.g. `"error.io"`) would work, but using an enum gives:

//!
//! 1. **Exhaustiveness**: the dictionary `match` fails to compile the moment
//!    logolig (core) adds a new key — translation drift is caught at compile time.
//! 2. **Rename safety**: renaming `ErrorIo` to `ErrorReadFailed` lets the IDE
//!    update every reference in one step.
//! 3. **Dead-key detection**: unused keys surface as `dead_code` warnings.
//!
//! ## Why in logolig (core)
//!
//! `AppError::key()` returns a `MessageKey`, so core owns the enum.
//! Placing it in logolig-i18n would reverse the dependency direction.
//!
//! ## Structure
//!
//! The enum is intentionally flat. Nested namespaces like `"app.title"` are
//! avoided; prefix conventions (`AppTitle`) serve the same purpose and let
//! translators see all N keys in one place.

use serde::{Deserialize, Serialize};

/// Key for every UI string and error message.
///
/// To add a new string:
/// 1. Add a variant here.
/// 2. Add the key to each locale dictionary (e.g. en.toml).
/// 3. Fill the exhaustive match in `Translator` — it will fail to compile otherwise.
///
/// This three-step process makes translation omissions a compile-time error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MessageKey {
    // --- Application-wide ---
    /// App title ("Logolig").
    AppTitle,

    // --- Drop zone ---
    DropZoneInstruction,
    DropZoneSecondary,
    DropZoneAcceptedFormats,
    ChooseFileButton,
    ChangeFileButton,
    ImportingMessage,

    // --- Preview screen ---
    PreviewBrowserTab,
    PreviewSmartphoneHome,
    PreviewBackgroundLight,
    PreviewBackgroundDark,
    PreviewBackgroundSystem,
    PreviewSourceLabel,
    PreviewNoSource,

    // --- Advanced settings ---
    AdvancedTitle,
    AdvancedBlurb,
    SectionResize,
    SectionResizeBlurb,
    AlgorithmLabel,
    SectionSvg,
    SectionSvgBlurb,
    IncludeSvgLabel,
    VectorizeOnRasterLabel,
    /// "Preset:" label of the trace-preset pick list that was nested under the SVG option.
    #[deprecated(
        since = "1.28.0",
        note = "unused: the trace preset is the 'SVG conversion' group (`SectionSvgConversion` and the `VtracerPreset*` keys); removed at the next major version"
    )]
    PresetLabel,
    SectionFiles,
    SectionFilesBlurb,
    IncludeIcoLabel,
    IncludeAppleTouchLabel,
    IncludeHtmlSnippetLabel,
    SectionPngSizes,
    SectionPngSizesBlurb,
    SectionIcoSizes,
    SectionIcoSizesBlurb,
    SizeAddButton,
    SizeChipRemove,
    SizeInputPlaceholder,
    EmptySetLabel,
    ResetButton,
    CloseButton,

    // --- Buttons / actions ---
    ExportButton,
    ToggleAdvancedButton,
    ToggleThemeButton,

    // --- Resize algorithm names ---
    AlgorithmLanczos3,
    AlgorithmMitchellNetravali,
    AlgorithmCatmullRom,
    AlgorithmBilinear,
    AlgorithmNearest,

    // --- vtracer preset names ---
    VtracerPresetSharp,
    VtracerPresetDefault,
    VtracerPresetPhotoRich,

    // --- Locale selection (v1.5.0) ---
    SectionLanguage,
    SectionLanguageBlurb,
    LanguageEnglish,
    LanguageJapanese,
    LanguageSystemDefault,

    // --- Toast titles / bodies ---
    ToastExportTitle,
    ToastExportBody,
    ToastResetTitle,
    ToastResetBody,
    ToastSettingsLoadFailedTitle,
    ToastSettingsLoadFailedBody,
    ToastSettingsSaveFailedTitle,
    ToastSettingsSaveFailedBody,
    ToastSizeAlreadyInSetTitle,
    ToastPngSizeAlreadyInSetBody,
    ToastIcoSizeAlreadyInSetBody,
    ToastInvalidSizeTitle,
    ToastInvalidSizeBody,
    ToastSizeOutOfRangeTitle,
    ToastPngSizeOutOfRangeBody,
    ToastIcoSizeOutOfRangeBody,

    // --- Errors (AppError key mapping) ---
    ErrorUnsupportedFile,
    ErrorIo,
    /// The file is larger than the input limit (RFC 014); states the limit and the next step.
    ErrorInputTooLarge,
    /// The image is larger than the size limits (RFC 014); states the limits and the next step.
    ErrorImageTooLarge,
    ErrorDecode,
    ErrorRasterize,
    ErrorResize,
    ErrorExport,
    /// The web manifest settings are invalid (RFC 012); `{field}` names the manifest field.
    ErrorManifestInvalid,
    ErrorNotImplemented,

    // --- Transparency checker (v1.7.0) ---
    /// Warning toast title for a fully-opaque source.
    ToastFullyOpaqueTitle,
    /// Warning toast body for a fully-opaque source.
    ToastFullyOpaqueBody,
    /// Warning toast title for a fully-transparent source.
    ToastFullyTransparentTitle,
    /// Warning toast body for a fully-transparent source.
    ToastFullyTransparentBody,
    /// Transparency checker toggle label ("Show transparency checker").
    PreviewCheckerLabel,

    // --- Web manifest (v1.8.0) ---
    SectionWebManifest,
    SectionWebManifestBlurb,
    IncludeWebManifestLabel,
    WebManifestNameLabel,
    WebManifestNamePlaceholder,
    WebManifestShortNameLabel,
    WebManifestShortNamePlaceholder,
    WebManifestThemeColorLabel,
    WebManifestBackgroundColorLabel,
    /// Toast title when a hex colour input is not valid `#RRGGBB`.
    ToastInvalidColorTitle,
    /// Toast body when a hex colour input is invalid (includes the input placeholder).
    ToastInvalidColorBody,

    // --- Monochrome output (v1.9.0) ---
    /// Monochrome output section heading in settings.
    SectionMonochrome,
    /// Monochrome section description (mono/ subdirectory, PNG/ICO targets, etc.).
    SectionMonochromeBlurb,
    /// Checkbox label.
    IncludeMonochromeLabel,

    // --- v1.10.0: UI information architecture refresh ---
    /// "View as:" label on the main screen.
    PickerLabelViewAs,
    /// "Surface:" label on the main screen.
    PickerLabelSurface,
    /// "Transparency checker" preview context label.
    PreviewTransparencyChecker,
    /// "What to export" group heading in advanced settings.
    GroupWhatToExport,
    /// "Extras" group heading in advanced settings.
    GroupExtras,
    /// "Rendering quality" group heading in advanced settings.
    GroupRenderingQuality,
    /// "App preferences" group heading in advanced settings.
    GroupAppPreferences,

    // --- v1.10.2: Main screen refresh ---
    /// App tagline shown in muted text next to the app name.
    AppTagline,
    /// Slim eye-catcher text in the drop zone.
    DropZoneHeadline,
    /// Language button tooltip in the header.
    TooltipLanguage,
    /// Theme button tooltip in the header.
    TooltipTheme,
    /// Advanced settings button tooltip in the header.
    TooltipAdvanced,
    /// Close button tooltip in the header.
    TooltipClose,

    // --- v1.11.0: JPEG support ---
    /// Toast title for JPEG input: explains JPEG cannot store transparency
    /// (distinct from the generic "fully opaque" warning).
    ToastJpegInputTitle,
    /// Toast body for JPEG input. Suggests converting to PNG.
    ToastJpegInputBody,
    /// Toast title when no file dialog can appear on this system (RFC 031).
    ToastDialogUnavailableTitle,
    /// Toast body when the file chooser cannot appear: names drag and drop and a portal backend.
    ToastDialogUnavailableChooserBody,
    /// Toast body when a Save dialog cannot appear: names a portal backend.
    ToastDialogUnavailableSaveBody,
    /// Notice title: the file's name suggests another format than its content (RFC 014).
    ToastFormatMismatchTitle,
    /// Notice body (`{detected}`, `{named}`): the content decides and the file is used as `{detected}`.
    ToastFormatMismatchBody,
    /// The JPEG sentence that follows the notice when the detected format is JPEG (RFC 014): the
    /// advisory's news without its opening sentence, so a mislabelled JPEG is one short toast.
    ToastFormatMismatchJpegTail,
    /// Inline message under a web manifest colour field that holds an invalid value (RFC 012).
    WebManifestColorError,
    /// Inline message under a web manifest name field that is empty (RFC 012).
    WebManifestNameError,
    /// Warning title: invalid web manifest values in the settings file were reset to the defaults.
    ToastManifestResetTitle,
    /// Warning body of the same notice.
    ToastManifestResetBody,
    /// Toast title for a non-square source (RFC 010): the logo is shown in full with padding.
    ToastNonSquareInputTitle,
    /// Toast body for a non-square source. Suggests a square version of the logo.
    ToastNonSquareInputBody,
    /// Toast title for an SVG with parts that are not shown (RFC 015 phase 2a).
    ToastSvgPartsTitle,
    /// Toast body sentence: the SVG refers to image files on the computer (not read).
    ToastSvgImagesBody,
    /// Toast body sentence: pictures embedded in the SVG were not drawn (RFC 045): an SVG or a
    /// GIF inside it, or pictures that are very large or very many.
    ToastSvgPicturesBody,
    /// Toast body sentence: the SVG contains text (not drawn yet).
    ToastSvgTextBody,

    // --- v1.12.0: Edit screen navigation + preview area refresh ---
    /// Edit/preview screen page title ("Preview & Generate Favicon").
    PageTitleEdit,
    /// Preview panel section title.
    SectionTitlePreview,
    /// "Back" button on the edit screen (returns to the startup screen).
    EditCancelButton,
    /// "Re-select" button on the edit screen (re-opens the file picker).
    EditRepickButton,

    // --- v1.16.0: Screen structure revision (Empty / Converting / Result) ---
    /// Converting screen status message ("Please wait…").
    ImportingPleaseWait,
    /// Result screen headline "✓ Conversion complete!".
    ResultSuccessHeadline,
    /// Result screen sub-heading listing the generated assets.
    ResultAssetsSubheading,
    /// "Save all (ZIP)" button on the Result screen. The name is historical: the text says "Save all"
    /// (the program is offline and nothing is downloaded), and a public name is never renamed in 1.x.
    ResultDownloadAllButton,
    /// Accessibility label / tooltip for the individual download button on each asset card.
    ResultDownloadOne,
    /// "View preview" collapsible section label on the Result screen.
    ResultPreviewToggle,

    // --- v1.17.0: Settings drawer converted to Right Sheet + flat layout ---
    /// Drawer title "Settings".
    SettingsTitle,
    /// "Icon sizes (PNG files)" section heading (RFC 034, J23: was "PNG output sizes").
    SectionPngOutputSizes,
    /// One-line blurb under the "Icon sizes (PNG files)" heading; explains "favicon" (RFC 034, J23).
    SectionPngOutputSizesBlurb,
    /// "+ Add another size" button (appended to the PNG size list).
    AddCustomSize,
    /// Placeholder of the custom-size field (RFC 034, J23: it was a hard-coded English string).
    CustomSizePlaceholder,
    /// "Turning a picture into SVG" section heading (the trace-preset group).
    SectionSvgConversion,
    /// Blurb under the "Turning a picture into SVG" heading: when the group applies (RFC 034, J23).
    SectionSvgConversionBlurb,
    /// SVG conversion slider left label ("Simple").
    #[deprecated(
        since = "1.28.0",
        note = "unused: the slider is gone, the 'SVG conversion' group uses the `VtracerPreset*` names; removed at the next major version"
    )]
    SvgConversionSimple,
    /// SVG conversion slider right label ("Detailed").
    #[deprecated(
        since = "1.28.0",
        note = "unused: the slider is gone, the 'SVG conversion' group uses the `VtracerPreset*` names; removed at the next major version"
    )]
    SvgConversionDetailed,
    /// "Transparent areas" section heading (RFC 034, J23: was "Other").
    SectionMisc,
    /// "Keep transparent areas (alpha)" toggle label.
    KeepTransparency,
    /// Blurb under the "Transparent areas" heading: what turning the option off does (RFC 034, J23).
    KeepTransparencyBlurb,
    /// "Advanced settings" collapsible section heading.
    AdvancedExtrasSection,

    // --- v1.26.0: Microsoft app logos ---
    /// Microsoft app logo section heading.
    SectionMicrosoftAppLogos,
    /// Microsoft app logo section description.
    SectionMicrosoftAppLogosBlurb,
    /// Checkbox label for the minimal Microsoft app logo set.
    IncludeMicrosoftAppLogosLabel,

    // --- v1.18.0: Left sidebar + picker popups (nav redesigned in v1.22.0) ---
    /// Sidebar Settings icon label/tooltip (legacy; nav changed in v1.22.0).
    SidebarLabelSettings,
    /// Sidebar Language icon label/tooltip (legacy; nav changed in v1.22.0).
    SidebarLabelLocale,
    /// Sidebar Theme icon label/tooltip (legacy; nav changed in v1.22.0).
    SidebarLabelTheme,
    /// Language picker 'Japanese' row.
    LocaleNameJa,
    /// Language picker 'English' row.
    LocaleNameEn,
    /// Language picker 'Follow system' row (= `LocalePicked(None)`).
    LocaleSystem,
    /// Theme picker 'Light' row.
    ThemeNameLight,
    /// Theme picker 'Dark' row.
    ThemeNameDark,
    /// Theme picker 'Follow system' row.
    #[deprecated(
        since = "1.29.0",
        note = "unused: the row says what System does now (`ThemeSystemCurrently`, `ThemeSystemNotReported`); removed at the next major version"
    )]
    ThemeSystem,
    /// Theme picker 'System' row when the system reports a theme (RFC 013): a template with
    /// `{theme}`, the name of the theme in use (`ThemeNameLight` or `ThemeNameDark`).
    ThemeSystemCurrently,
    /// Theme picker 'System' row when the system reports no theme (RFC 013): it covers "no service"
    /// and "no preference" alike, which the program cannot tell apart; the page is Light.
    ThemeSystemNotReported,

    // --- v1.22.0: side-nav three items ---
    /// Side-nav 'Home' label.
    NavHome,
    /// Side-nav 'Customize' label.
    NavCustomize,
    /// Side-nav 'Settings' label.
    NavSettings,

    // --- v1.24.0: history card on the Empty screen ---
    /// Section label for the last-conversion card ("Last conversion").
    HistoryLastConversionLabel,
    /// Button label to return to the Result screen ("View results →").
    HistoryViewResultsButton,

    // --- RFC 019 phase 2: keyboard shortcut list on the Settings page ---
    /// Section title of the shortcut list ("Keyboard shortcuts").
    ShortcutsSectionTitle,
    /// Action text: open the file chooser.
    ShortcutChooseFile,
    /// Action text: save all results as a ZIP ("Save all (ZIP)"). The name is historical, as for
    /// `ResultDownloadAllButton`.
    ShortcutDownloadAll,
    /// Action text for Esc: close the newest message, or go back to the start.
    ShortcutEscape,
    /// Action text: switch to Home, Customize or Settings.
    ShortcutPages,
    /// Action text for F1: show this list.
    ShortcutHelp,
    /// The note that Tab traversal between buttons and fields is not available yet.
    #[deprecated(
        since = "1.28.0",
        note = "unused: Tab moves the focus through every control now (RFC 027); removed at the next major version"
    )]
    ShortcutsLimitNote,

    // --- RFC 034, J24: interface size ---
    /// "Interface size" heading of the Settings page section (RFC 034, J24).
    SectionInterfaceSize,
    /// The one line under it: what the setting does (no claim about the system's own scaling: it is not followed under X11).
    SectionInterfaceSizeBlurb,
    /// "Normal" (100 %) option.
    InterfaceSizeNormal,
    /// "Large" (125 %) option.
    InterfaceSizeLarge,
    /// "Extra large" (150 %) option.
    InterfaceSizeExtraLarge,

    // --- RFC 016, K4: text that was written in the code ---
    /// Title of the persistent error toast (generic: the body says what failed).
    ToastErrorTitle,
    /// Name of the file filter in the "choose a file" dialog.
    FileDialogImagesFilter,
    /// Title of the "choose a file" dialog.
    FileDialogChooseTitle,
    /// The history card: how many files the last conversion made (no plural form: a label and a number).
    HistoryFileCount,
    /// Caption under the browser-tab mock-up of the preview.
    PreviewBrowserTabCaption,
    /// Caption under the phone home-screen mock-up of the preview.
    PreviewSmartphoneHomeCaption,
    /// Badge on the result cards of the grayscale PNG files (the mono folder).
    ResultBadgePngMono,

    // --- RFC 046: SVG work in a worker process that can be stopped ---
    /// The Cancel button of the Converting screen (it stops the worker of the file being read).
    CancelButton,
    /// Body of the error toast when an SVG could not be converted in time or in the memory it may
    /// use (or its worker died while drawing it): the drawing is too complex.
    ToastSvgTooComplexBody,
    /// Body of the error toast when the worker could not be run or said something unreadable: a
    /// fault of the program or the machine, not of the user's drawing.
    ToastSvgNotRunBody,
}
