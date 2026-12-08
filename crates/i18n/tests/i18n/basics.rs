//! The English dictionary, `Translator`, `AppError` texts and `Locale` (v1.5.0).

use logolig::{AppError, MessageKey};
use logolig_i18n::{Locale, Translator};

#[test]
fn english_dictionary_loads_without_panic() {
    let t = Translator::for_locale(Locale::En);
    assert_eq!(t.t(MessageKey::AppTitle), "Logolig");
}

#[test]
fn translator_returns_template_text_for_simple_key() {
    let t = Translator::for_locale(Locale::En);
    assert_eq!(t.t(MessageKey::CloseButton), "Close");
    assert_eq!(t.t(MessageKey::ResetButton), "Reset to defaults");
    assert_eq!(t.t(MessageKey::ExportButton), "Export");
}

#[test]
fn translator_substitutes_placeholders() {
    let t = Translator::for_locale(Locale::En);
    let result = t.t_args(
        MessageKey::ToastExportBody,
        &[("count", "7"), ("dir", "/tmp/out")],
    );
    assert!(
        result.contains("7"),
        "count placeholder should be substituted"
    );
    assert!(
        result.contains("/tmp/out"),
        "dir placeholder should be substituted"
    );
    assert!(
        !result.contains("{count}"),
        "raw placeholder should not remain"
    );
    assert!(!result.contains("{dir}"));
}

#[test]
fn translator_leaves_unknown_placeholders_intact() {
    // Unspecified placeholders are left as-is (easier to debug).
    let t = Translator::for_locale(Locale::En);
    let result = t.t_args(MessageKey::ToastExportBody, &[("count", "1")]);
    assert!(
        result.contains("{dir}"),
        "missing placeholder should remain literal: {result}"
    );
}

#[test]
fn translate_error_uses_app_error_args() {
    let t = Translator::for_locale(Locale::En);
    let err = AppError::io("/tmp/foo.png", "permission denied");
    let translated = t.translate_error(&err);
    assert!(translated.contains("/tmp/foo.png"));
    assert!(translated.contains("permission denied"));
    assert!(!translated.contains("{path}"));
    assert!(!translated.contains("{cause}"));
}

#[test]
fn translate_error_handles_all_variants() {
    let t = Translator::for_locale(Locale::En);
    let cases = [
        AppError::unsupported_file("foo.bin"),
        AppError::io("/x", "denied"),
        AppError::input_too_large("big.png", 64 * 1024 * 1024),
        AppError::image_too_large("huge.png", 5_000_000_000),
        AppError::svg_repeats_picture("logo.svg"),
        AppError::manifest_invalid("theme_color"),
        AppError::decode("bad PNG"),
        AppError::rasterize("bad SVG"),
        AppError::resize("zero size"),
        AppError::export("staging fail"),
        AppError::not_implemented("future thing"),
    ];
    for err in &cases {
        let translated = t.translate_error(err);
        assert!(
            !translated.contains('{') || !translated.contains('}'),
            "Error variant {err:?} left a placeholder: {translated}"
        );
    }
}

#[test]
fn locale_from_bcp47_handles_common_forms() {
    // English
    assert_eq!(Locale::from_bcp47("en"), Some(Locale::En));
    assert_eq!(Locale::from_bcp47("en-US"), Some(Locale::En));
    assert_eq!(Locale::from_bcp47("en_US"), Some(Locale::En));
    assert_eq!(Locale::from_bcp47("EN"), Some(Locale::En));
    // Japanese (v1.6.0)
    assert_eq!(Locale::from_bcp47("ja"), Some(Locale::Ja));
    assert_eq!(Locale::from_bcp47("ja-JP"), Some(Locale::Ja));
    assert_eq!(Locale::from_bcp47("ja_JP"), Some(Locale::Ja));
    // POSIX form (e.g. macOS / Linux `LANG=ja_JP.UTF-8`)
    assert_eq!(Locale::from_bcp47("ja_JP.UTF-8"), Some(Locale::Ja));
    // Unresolvable
    assert_eq!(Locale::from_bcp47("xx"), None);
    assert_eq!(Locale::from_bcp47(""), None);
}

#[test]
fn locale_round_trips_through_bcp47() {
    for loc in Locale::all() {
        let tag = loc.as_bcp47();
        assert_eq!(
            Locale::from_bcp47(tag),
            Some(loc),
            "round-trip failed for {loc:?}"
        );
    }
}

#[test]
fn translator_default_is_english() {
    let t = Translator::default();
    assert_eq!(t.locale(), Locale::En);
    assert_eq!(t.t(MessageKey::AppTitle), "Logolig");
}
