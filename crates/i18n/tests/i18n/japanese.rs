//! The Japanese dictionary (v1.6.0).

use logolig_core::{AppError, MessageKey};
use logolig_i18n::{Locale, Translator};

#[test]
fn japanese_dictionary_loads_without_panic() {
    // If ja.toml has a syntax error or missing field, Translator::for_locale
    // will panic at startup. Successful parse is the first assertion.
    let _t = Translator::for_locale(Locale::Ja);
}

#[test]
fn japanese_translator_locale_is_ja() {
    let t = Translator::for_locale(Locale::Ja);
    assert_eq!(t.locale(), Locale::Ja);
}

#[test]
fn japanese_app_title_is_logolig() {
    // Brand name is not localised; verify "Logolig" is returned in Japanese too
    let t = Translator::for_locale(Locale::Ja);
    assert_eq!(t.t(MessageKey::AppTitle), "Logolig");
}

#[test]
fn japanese_translation_differs_from_english_for_ui_text() {
    // Non-brand keys (descriptions etc.) should differ from their English equivalents.
    // Catching this property would reveal a regression like "ja.toml is just a copy
    // of en.toml".
    let en = Translator::for_locale(Locale::En);
    let ja = Translator::for_locale(Locale::Ja);
    let differing_keys = [
        MessageKey::DropZoneInstruction,
        MessageKey::AdvancedTitle,
        MessageKey::ResetButton,
        MessageKey::CloseButton,
        MessageKey::ExportButton,
        MessageKey::SectionLanguage,
        MessageKey::ToastNonSquareInputTitle,
        MessageKey::ToastNonSquareInputBody,
        MessageKey::ToastSvgPartsTitle,
        MessageKey::ToastSvgImagesBody,
        MessageKey::ToastSvgPicturesBody,
        MessageKey::ToastSvgTextBody,
    ];
    for key in differing_keys {
        let en_text = en.t(key);
        let ja_text = ja.t(key);
        assert_ne!(
            en_text, ja_text,
            "{:?} should differ between en/ja but both are {:?}",
            key, en_text
        );
    }
}

#[test]
fn japanese_every_key_has_non_empty_translation() {
    // Verify the same key set in Japanese. TOML-level missing fields are caught
    // by serde, but this test catches "filled with empty string"
    // as an additional guard.
    let t = Translator::for_locale(Locale::Ja);
    let keys = [
        MessageKey::AppTitle,
        MessageKey::DropZoneInstruction,
        MessageKey::DropZoneSecondary,
        MessageKey::ChooseFileButton,
        MessageKey::AdvancedTitle,
        MessageKey::SectionResize,
        MessageKey::SectionSvg,
        MessageKey::SectionFiles,
        MessageKey::SectionPngSizes,
        MessageKey::SectionIcoSizes,
        MessageKey::SectionLanguage,
        MessageKey::ResetButton,
        MessageKey::CloseButton,
        MessageKey::ExportButton,
        MessageKey::ToggleAdvancedButton,
        MessageKey::ToggleThemeButton,
        MessageKey::AlgorithmLanczos3,
        MessageKey::VtracerPresetSharp,
        MessageKey::LanguageEnglish,
        MessageKey::LanguageJapanese,
        MessageKey::LanguageSystemDefault,
        MessageKey::ToastExportTitle,
        MessageKey::ToastExportBody,
        MessageKey::ToastResetTitle,
        MessageKey::ToastInvalidSizeTitle,
        MessageKey::ToastNonSquareInputTitle,
        MessageKey::ToastNonSquareInputBody,
        MessageKey::ToastSvgPartsTitle,
        MessageKey::ToastSvgImagesBody,
        MessageKey::ToastSvgPicturesBody,
        MessageKey::ToastSvgTextBody,
        MessageKey::CancelButton,
        MessageKey::ToastSvgTooComplexBody,
        MessageKey::ToastSvgNotRunBody,
        MessageKey::ToastFormatMismatchTitle,
        MessageKey::ToastFormatMismatchBody,
        MessageKey::ToastFormatMismatchJpegTail,
        MessageKey::WebManifestColorError,
        MessageKey::WebManifestNameError,
        MessageKey::ToastManifestResetTitle,
        MessageKey::ToastManifestResetBody,
        MessageKey::ErrorManifestInvalid,
        MessageKey::ThemeSystemCurrently,
        MessageKey::ThemeSystemNotReported,
        MessageKey::ErrorUnsupportedFile,
        MessageKey::ErrorIo,
        MessageKey::ErrorInputTooLarge,
        MessageKey::ErrorImageTooLarge,
        MessageKey::ErrorDecode,
        MessageKey::ErrorRasterize,
        MessageKey::ErrorResize,
        MessageKey::ErrorExport,
        MessageKey::ErrorNotImplemented,
    ];
    for key in keys {
        let s = t.t(key);
        assert!(!s.is_empty(), "ja key {:?} translated to empty string", key);
    }
}

#[test]
fn japanese_placeholder_substitution_works() {
    // ToastExportBody = "{count} ファイルを {dir} に書き出しました"
    let t = Translator::for_locale(Locale::Ja);
    let s = t.t_args(
        MessageKey::ToastExportBody,
        &[("count", "12"), ("dir", "/tmp/icons")],
    );
    assert_eq!(s, "12 ファイルを /tmp/icons に書き出しました");
}

#[test]
fn japanese_translate_error_substitutes_args() {
    // error_io = "{path} の入出力エラー: {cause}"
    let t = Translator::for_locale(Locale::Ja);
    let err = AppError::io("/tmp/foo", "permission denied");
    let s = t.translate_error(&err);
    assert!(s.contains("/tmp/foo"), "path missing: {s}");
    assert!(s.contains("permission denied"), "cause missing: {s}");
    assert!(s.contains("入出力"), "Japanese keyword missing: {s}");
}
