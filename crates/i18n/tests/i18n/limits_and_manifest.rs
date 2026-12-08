//! Input limits and the format notice (RFC 014), the web manifest messages (RFC 012), the drop-zone wording (RFC 038).

use logolig::{AppError, MessageKey};
use logolig_i18n::{Locale, Translator};

/// The user texts of the new errors state the limit and the next step, show the file name only (the
/// error carries the name, never a directory), and leave no placeholder, in both languages.
#[test]
fn input_limit_errors_state_the_limit_and_the_next_step_in_both_languages() {
    use logolig::services::ingest::{MAX_INPUT_BYTES, MAX_PIXELS, MAX_SIDE, MAX_SVG_BYTES};
    for locale in [Locale::En, Locale::Ja] {
        let t = Translator::for_locale(locale);
        let file = t.translate_error(&AppError::input_too_large("big.png", MAX_INPUT_BYTES));
        assert!(file.contains("big.png"), "{locale:?}: {file}");
        assert!(
            file.contains("64"),
            "{locale:?}: the file limit in MiB: {file}"
        );
        let svg = t.translate_error(&AppError::input_too_large("big.svg", MAX_SVG_BYTES));
        assert!(
            svg.contains('8') && !svg.contains("64"),
            "{locale:?}: {svg}"
        );
        let image = t.translate_error(&AppError::image_too_large("huge.png", 4_900_000_000));
        assert!(image.contains("huge.png"), "{locale:?}: {image}");
        assert!(
            image.contains(&(MAX_PIXELS / 1_000_000).to_string()),
            "{locale:?}: the pixel limit: {image}"
        );
        assert!(
            image.contains(&MAX_SIDE.to_string()),
            "{locale:?}: the side limit: {image}"
        );
        for text in [&file, &svg, &image] {
            assert!(!text.contains('/'), "{locale:?}: no path in {text}");
            assert!(
                !text.contains('{') && !text.contains('}'),
                "{locale:?}: a placeholder is left in {text}"
            );
        }
    }
    // The next step, in words: English names it.
    let t = Translator::for_locale(Locale::En);
    assert!(
        t.translate_error(&AppError::image_too_large("a.png", 1))
            .contains("Reduce the size")
    );
    assert!(
        t.translate_error(&AppError::input_too_large("a.png", MAX_INPUT_BYTES))
            .contains("smaller file")
    );
    assert!(
        t.translate_error(&AppError::unsupported_file("a.bin"))
            .contains("PNG, SVG, WebP or JPEG")
    );
}

#[test]
fn the_format_notice_names_both_formats_in_both_languages() {
    for locale in [Locale::En, Locale::Ja] {
        let t = Translator::for_locale(locale);
        assert!(!t.t(MessageKey::ToastFormatMismatchTitle).is_empty());
        let body = t.t_args(
            MessageKey::ToastFormatMismatchBody,
            &[("detected", "JPEG"), ("named", "PNG")],
        );
        assert!(
            body.contains("JPEG") && body.contains("PNG"),
            "{locale:?}: {body}"
        );
        assert!(!body.contains('{'), "{locale:?}: {body}");
    }
}

// ---------------------------------------------------------------------------
// RFC 012: web manifest input messages
// ---------------------------------------------------------------------------

#[test]
fn the_manifest_messages_say_what_is_accepted_in_both_languages() {
    let en = Translator::for_locale(Locale::En);
    assert_eq!(
        en.t(MessageKey::WebManifestColorError),
        "Use a color like #1A2B3C or #1AB"
    );
    assert_eq!(en.t(MessageKey::WebManifestNameError), "Enter a name");
    let ja = Translator::for_locale(Locale::Ja);
    assert!(ja.t(MessageKey::WebManifestColorError).contains("#1A2B3C"));
    assert!(ja.t(MessageKey::WebManifestColorError).contains("#1AB"));
    for locale in [Locale::En, Locale::Ja] {
        let t = Translator::for_locale(locale);
        let err = t.translate_error(&AppError::manifest_invalid("theme_color"));
        assert!(err.contains("theme_color"), "{locale:?}: {err}");
        assert!(!err.contains('{'), "{locale:?}: {err}");
        for key in [
            MessageKey::ToastManifestResetTitle,
            MessageKey::ToastManifestResetBody,
        ] {
            assert!(!t.t(key).is_empty(), "{locale:?} {key:?}");
        }
    }
}

/// RFC 038 (job W1): the drop-zone wording is true on every system: the click is named first and
/// always works; a drop is something that may also work, never "the way".
#[test]
fn drop_zone_wording_names_the_click_first_and_the_drop_only_if_the_system_allows_it() {
    let en = Translator::for_locale(Locale::En);
    assert_eq!(
        en.t(MessageKey::DropZoneHeadline),
        "Choose a PNG, SVG, WebP, or JPEG"
    );
    assert_eq!(
        en.t(MessageKey::DropZoneSecondary),
        "Click anywhere here, or drop a file if your system allows it."
    );
    let ja = Translator::for_locale(Locale::Ja);
    assert_eq!(
        ja.t(MessageKey::DropZoneHeadline),
        "PNG / SVG / WebP / JPEG を選択"
    );
    assert_eq!(
        ja.t(MessageKey::DropZoneSecondary),
        "クリックして選べます。対応するシステムではドロップも可能です。"
    );
    assert_eq!(
        ja.t(MessageKey::ToastDialogUnavailableChooserBody),
        "このシステムでは、ファイルダイアログを利用できません。ファイルダイアログを備えたデスクトップポータル (例: xdg-desktop-portal-gtk) をインストールするか、お使いのシステムが対応していれば、ウィンドウにファイルをドロップしてください。"
    );
    // The chooser-unavailable advice never promises a drop unconditionally.
    for locale in [Locale::En, Locale::Ja] {
        let body = Translator::for_locale(locale).t(MessageKey::ToastDialogUnavailableChooserBody);
        assert!(
            !body.contains("instead") && !body.contains("ドラッグ"),
            "{body}"
        );
    }
}

/// RFC 045 S2: the error for an SVG that repeats a large picture names the file only and the next
/// step, in both languages, and leaves no placeholder.
#[test]
fn the_error_for_a_repeated_large_picture_names_the_file_and_the_next_step() {
    for locale in [Locale::En, Locale::Ja] {
        let t = Translator::for_locale(locale);
        let text = t.translate_error(&AppError::svg_repeats_picture("logo.svg"));
        assert!(text.contains("logo.svg"), "{locale:?}: {text}");
        assert!(!text.contains('/'), "{locale:?}: no path in {text}");
        assert!(
            !text.contains('{') && !text.contains('}'),
            "{locale:?}: a placeholder is left in {text}"
        );
    }
    let en = Translator::for_locale(Locale::En)
        .translate_error(&AppError::svg_repeats_picture("logo.svg"));
    assert_eq!(
        en,
        "logo.svg uses one large embedded picture too many times, so Logolig cannot read it safely. Use the picture once, or make it smaller, and try again."
    );
}
