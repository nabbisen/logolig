//! Texts of the advisories fixed by the architect (RFC 010, RFC 015 phase 2a): do not reword.

use logolig_core::MessageKey;
use logolig_i18n::{Locale, Translator};

#[test]
fn non_square_toast_texts_match_the_specification() {
    let en = Translator::for_locale(Locale::En);
    assert_eq!(
        en.t(MessageKey::ToastNonSquareInputTitle),
        "Your logo is not square"
    );
    assert_eq!(
        en.t(MessageKey::ToastNonSquareInputBody),
        "It is shown in full, with empty space around it, so the icon may look small. A square version of your logo gives a larger icon."
    );
    let ja = Translator::for_locale(Locale::Ja);
    assert_eq!(
        ja.t(MessageKey::ToastNonSquareInputTitle),
        "ロゴが正方形ではありません"
    );
    assert_eq!(
        ja.t(MessageKey::ToastNonSquareInputBody),
        "ロゴ全体を表示するため、アイコンの周りに余白が付きます。正方形のロゴ画像を用意すると、アイコンを大きく表示できます。"
    );
}

// ---------------------------------------------------------------------------
// RFC 015 phase 2a: SVG advisory texts (fixed by the architect; do not reword)
// ---------------------------------------------------------------------------

#[test]
fn svg_toast_texts_match_the_specification() {
    let en = Translator::for_locale(Locale::En);
    assert_eq!(
        en.t(MessageKey::ToastSvgPartsTitle),
        "Some parts of your SVG are not shown"
    );
    assert_eq!(
        en.t(MessageKey::ToastSvgImagesBody),
        "It refers to image files on your computer. For your safety Logolig does not read them. Embed the images in the SVG to include them."
    );
    assert_eq!(
        en.t(MessageKey::ToastSvgPicturesBody),
        "Some pictures inside it are not drawn, for your safety: SVG or GIF pictures placed in the SVG, and pictures that are very large or very many. Use fewer, smaller PNG, JPEG or WebP pictures."
    );
    assert_eq!(
        en.t(MessageKey::ToastSvgTextBody),
        "Logolig does not draw text in SVG files yet. Convert the text to outlines (paths) in your design tool and load the SVG again."
    );
    let ja = Translator::for_locale(Locale::Ja);
    assert_eq!(
        ja.t(MessageKey::ToastSvgPartsTitle),
        "SVG の一部が表示されません"
    );
    assert_eq!(
        ja.t(MessageKey::ToastSvgImagesBody),
        "SVG がこのコンピューター上の画像ファイルを参照しています。安全のため、Logolig はそれらを読み込みません。画像を SVG に埋め込むと反映されます。"
    );
    assert_eq!(
        ja.t(MessageKey::ToastSvgPicturesBody),
        "SVG の中の一部の画像は、安全のため描画されません。描画されないのは、SVG や GIF の画像、大きすぎる画像、多すぎる画像です。小さな PNG・JPEG・WebP の画像を少なめに使ってください。"
    );
    assert_eq!(
        ja.t(MessageKey::ToastSvgTextBody),
        "Logolig は SVG 内の文字をまだ描画できません。デザインツールで文字をアウトライン化（パス化）してから、SVG を読み込み直してください。"
    );
}
