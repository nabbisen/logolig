//! The texts of a file dialog that cannot appear (RFC 031), and the deprecated keys.

use logolig_core::MessageKey;
use logolig_i18n::{Locale, Translator};

#[test]
fn dialog_unavailable_texts_exist_in_both_languages_and_differ() {
    let en = Translator::for_locale(Locale::En);
    let ja = Translator::for_locale(Locale::Ja);
    for key in [
        MessageKey::ToastDialogUnavailableTitle,
        MessageKey::ToastDialogUnavailableChooserBody,
        MessageKey::ToastDialogUnavailableSaveBody,
    ] {
        assert!(!en.t(key).trim().is_empty(), "{key:?} en");
        assert!(!ja.t(key).trim().is_empty(), "{key:?} ja");
        assert_ne!(en.t(key), ja.t(key), "{key:?}");
    }
}

#[test]
fn dialog_unavailable_texts_match_the_specification() {
    let en = Translator::for_locale(Locale::En);
    assert_eq!(
        en.t(MessageKey::ToastDialogUnavailableChooserBody),
        "No file dialog is available on this system. Install a desktop portal with a file dialog (for example xdg-desktop-portal-gtk), or, if your system allows it, drop a file onto the window."
    );
    assert_eq!(
        en.t(MessageKey::ToastDialogUnavailableSaveBody),
        "No save dialog is available on this system. Install a desktop portal with a file dialog (for example xdg-desktop-portal-gtk)."
    );
}

/// Keys deprecated in 1.28.0 (RFC 021, RFC 027) and 1.29.0 (RFC 013) stay in the public `MessageKey` until the next major
/// version, so a caller that still names one gets its text. The attribute is on this test only.
#[test]
#[allow(deprecated)]
fn the_deprecated_keys_still_translate() {
    for locale in [Locale::En, Locale::Ja] {
        let t = Translator::for_locale(locale);
        for key in [
            MessageKey::PresetLabel,
            MessageKey::SvgConversionSimple,
            MessageKey::SvgConversionDetailed,
            MessageKey::ShortcutsLimitNote,
            MessageKey::ThemeSystem,
        ] {
            assert!(!t.t(key).is_empty(), "{locale:?} {key:?}");
        }
    }
}
