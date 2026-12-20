//! The texts of the SVG worker (RFC 046, job S2), fixed by the architect: do not reword.
//!
//! Two sentences, because the interface must not mislead: "too complex" is right for a time limit,
//! a memory limit and a crash while drawing, and **wrong** when the worker could not be run or said
//! something unreadable (a fault of the program or the machine, not of the user's drawing).

use logolig_core::MessageKey;
use logolig_i18n::{Locale, Translator};

#[test]
fn the_worker_texts_match_the_specification() {
    let en = Translator::for_locale(Locale::En);
    assert_eq!(en.t(MessageKey::CancelButton), "Cancel");
    assert_eq!(
        en.t(MessageKey::ToastSvgTooComplexBody),
        "This SVG is too complex to convert. Simplify the drawing, or export it as a PNG and load that."
    );
    assert_eq!(
        en.t(MessageKey::ToastSvgNotRunBody),
        "The conversion could not be run. Try again, or export the drawing as a PNG and load that."
    );
    let ja = Translator::for_locale(Locale::Ja);
    assert_eq!(ja.t(MessageKey::CancelButton), "キャンセル");
    assert_eq!(
        ja.t(MessageKey::ToastSvgTooComplexBody),
        "この SVG は複雑すぎるため、変換できませんでした。図形を単純にするか、PNG に書き出してから読み込んでください。"
    );
    assert_eq!(
        ja.t(MessageKey::ToastSvgNotRunBody),
        "変換を実行できませんでした。もう一度試すか、PNG に書き出してから読み込んでください。"
    );
}

/// The two failure sentences are not the same sentence: one blames the drawing, the other does not.
#[test]
fn the_two_failure_sentences_differ_in_both_languages() {
    for locale in [Locale::En, Locale::Ja] {
        let t = Translator::for_locale(locale);
        assert_ne!(
            t.t(MessageKey::ToastSvgTooComplexBody),
            t.t(MessageKey::ToastSvgNotRunBody),
            "{locale:?}"
        );
    }
}
