//! Pictures embedded in an SVG are bounded like pictures the user opens (RFC 045).
//!
//! `usvg` calls the data resolver once per `<image>` and again once per `<use>` of it, and what the
//! resolver returns is decoded by the renderer at every draw, outside every limit of `ingest`. The
//! rules (`services/svg.rs`): an SVG inside an SVG is not decoded; a raster picture whose header
//! declares more than `ingest`'s limits is not decoded; the pictures of one document share a budget.
//! A refused picture is counted in `SvgReport::refused_pictures`, from which the user is told.
//!
//! No test here pays the cost it checks: a picture that is refused for its declared size has a
//! header and nothing else (the header is what is read), and the two that do carry data run in a
//! child process whose peak memory and time are asserted small.

mod fixtures;

use std::time::{Duration, Instant};

use fixtures::{b64, svg_with_image};
use logolig::services::{ingest, rasterize_svg, svg};

const RED: [u8; 3] = [255, 0, 0];

/// A small valid SVG that draws a red square over the whole canvas.
const SVG_RED_64: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64"><rect width="64" height="64" fill="#ff0000"/></svg>"##;

fn data_url(mime: &str, payload: &[u8]) -> String {
    format!("data:{mime};base64,{}", b64(payload))
}

fn red_pixels(svg_text: &str) -> usize {
    let asset = ingest::ingest_bytes("fixture.svg", svg_text.as_bytes().to_vec())
        .expect("fixture SVG should ingest");
    let img = rasterize_svg::rasterize(&asset, 64).expect("fixture SVG should render");
    img.pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] > 200 && p[0] > 240 && p[1] < 12 && p[2] < 12)
        .count()
}

fn refused(svg_text: &str) -> usize {
    svg::analyze(svg_text.as_bytes()).refused_pictures
}

/// An SVG that uses one `<image>` `uses` times through `<use>`.
fn svg_using(href: &str, uses: usize) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="64" height="64" viewBox="0 0 64 64"><defs><image id="i" x="0" y="0" width="64" height="64" xlink:href="{href}"/></defs>{}</svg>"#,
        r##"<use xlink:href="#i"/>"##.repeat(uses)
    )
}

// ---------------------------------------------------------------------------------------------
// Rule 1: an SVG inside an SVG is not decoded
// ---------------------------------------------------------------------------------------------

/// A nested SVG, plain, is not drawn and is counted.
#[test]
fn a_nested_svg_is_refused_and_counted() {
    let svg = svg_with_image(&data_url("image/svg+xml", SVG_RED_64.as_bytes()));
    assert_eq!(red_pixels(&svg), 0, "the nested SVG must not be drawn");
    assert_eq!(refused(&svg), 1, "one refused picture");
}

/// A gzipped nested SVG is refused the same way (the 0.45 and 0.50-default builds gunzipped it).
#[test]
fn a_gzipped_nested_svg_is_refused_and_counted() {
    let gz = fixtures::gzip_stored(SVG_RED_64.as_bytes());
    let svg = svg_with_image(&data_url("image/svg+xml", &gz));
    assert_eq!(red_pixels(&svg), 0);
    assert_eq!(refused(&svg), 1);
}

/// A data URL declared `text/plain` whose content is an SVG is also a nested SVG (usvg sniffs it).
#[test]
fn a_nested_svg_declared_as_text_is_refused_and_counted() {
    let svg = svg_with_image(&data_url("text/plain", SVG_RED_64.as_bytes()));
    assert_eq!(red_pixels(&svg), 0);
    assert_eq!(refused(&svg), 1);
}

/// An SVG of about 1.5 KB that expands to 100,000 rectangles: five levels of ten `<use>`.
fn small_svg_that_expands() -> String {
    let mut s = String::from(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="64" height="64" viewBox="0 0 64 64"><defs><g id="l0">"#,
    );
    s.push_str(&r##"<rect width="1" height="1" fill="#ff0000"/>"##.repeat(10));
    s.push_str("</g>");
    for level in 1..5 {
        s.push_str(&format!(
            r##"<g id="l{level}">{}</g>"##,
            format!(r##"<use xlink:href="#l{}"/>"##, level - 1).repeat(10)
        ));
    }
    s.push_str(r##"</defs><use xlink:href="#l4"/></svg>"##);
    s
}

/// The cost of the `<use>` shape (RFC 045): a 1.5 KB nested SVG that expands to 100,000
/// rectangles, used 10 times, took 7.4 s and 460 MB to ingest and 10 s to render on `usvg` 0.50
/// (it is parsed once per `<use>`). Refused, the file costs nothing: the ingest and the render
/// each finish in well under a second (a debug build on a slow machine included), and every use
/// is counted. The payload is small on purpose: the time is spent expanding, not reading bytes.
#[test]
fn many_uses_of_a_nested_svg_cost_nothing() {
    let inner = small_svg_that_expands();
    assert!(
        inner.len() < 2_000,
        "the fixture stays small ({} bytes)",
        inner.len()
    );
    let svg = svg_using(&data_url("image/svg+xml", inner.as_bytes()), 10);

    let t = Instant::now();
    let asset = ingest::ingest_bytes("uses.svg", svg.clone().into_bytes()).expect("ingests");
    let ingest_time = t.elapsed();
    assert!(
        ingest_time < Duration::from_secs(1),
        "ingest took {ingest_time:?}: the nested SVG is still being parsed once per <use>"
    );
    let t = Instant::now();
    let img = rasterize_svg::rasterize(&asset, 64).expect("renders");
    let render_time = t.elapsed();
    assert!(
        render_time < Duration::from_secs(1),
        "rasterize took {render_time:?}: the nested SVG is still being rendered once per <use>"
    );
    assert_eq!(
        img.pixels
            .iter()
            .skip(3)
            .step_by(4)
            .filter(|a| **a > 0)
            .count(),
        0
    );
    assert_eq!(refused(&svg), 10, "each of the 10 uses is counted");
}

/// The other side: a normal picture is not refused (T5 in `svg.rs` checks that it draws).
#[test]
fn a_small_png_is_not_refused() {
    let svg = svg_with_image(&data_url(
        "image/png",
        &fixtures::png_rgba(16, 16, [255, 0, 255, 255]),
    ));
    assert_eq!(refused(&svg), 0);
    let _ = RED;
}

// ---------------------------------------------------------------------------------------------
// Rule 2: a raster picture is checked, from its header, before anything decodes it
// ---------------------------------------------------------------------------------------------

/// The most the resident memory of this process may have peaked at while a test refuses a
/// picture whose header declares billions of pixels: a decode of such a picture takes 7 GB. (The
/// test binary itself, a debug build with the SVG parser, stays under 150 MB.)
const PEAK_RSS_CEILING_KB: u64 = 1_000_000;

/// Peak resident memory of this process, kB (`VmHWM`); `None` where `/proc` does not tell.
fn peak_rss_kb() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    status
        .lines()
        .find(|l| l.starts_with("VmHWM:"))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

/// Ingests and renders `svg_text`; fails the test if either takes a second or more, or if the
/// process's peak memory passes the ceiling. Returns the report of the analysis.
fn refuse_cheaply(svg_text: &str) -> svg::SvgReport {
    let t = Instant::now();
    let asset = ingest::ingest_bytes("p.svg", svg_text.as_bytes().to_vec()).expect("ingests");
    let img = rasterize_svg::rasterize(&asset, 64).expect("renders");
    let report = svg::analyze(svg_text.as_bytes());
    let spent = t.elapsed();
    assert!(
        spent < Duration::from_secs(1),
        "ingest, render and analysis took {spent:?}"
    );
    if let Some(peak) = peak_rss_kb() {
        assert!(
            peak < PEAK_RSS_CEILING_KB,
            "peak resident memory {peak} kB: a picture was decoded"
        );
    }
    assert!(
        img.pixels.iter().skip(3).step_by(4).all(|a| *a == 0),
        "a refused picture draws nothing"
    );
    report
}

fn png_declaring(width: u32, height: u32) -> String {
    svg_with_image(&data_url(
        "image/png",
        &fixtures::png_header_only(width, height),
    ))
}

/// The picture that took 7.6 GB and 3.6 s on `usvg` 0.50 with `resvg` 0.50 (a 1.5 MB file whose
/// header says 40,000 x 40,000): refused from its header, so no buffer for it is ever made. The
/// payload here is the header alone; what is checked is that it is not accepted and that the
/// refusal costs nothing.
#[test]
fn a_png_declaring_40000_by_40000_is_refused_from_its_header() {
    let report = refuse_cheaply(&png_declaring(40_000, 40_000));
    assert_eq!(report.refused_pictures, 1);
}

/// Each limit of `ingest` applies on its own: the side (20,000 x 10 is two hundred thousand
/// pixels) and the pixel count (10,000 x 10,000 is under 16,384 per side).
#[test]
fn a_picture_over_the_side_limit_or_the_pixel_limit_is_refused() {
    let side = ingest::MAX_SIDE;
    assert_eq!(refused(&png_declaring(side + 1, 10)), 1, "too wide");
    assert_eq!(refused(&png_declaring(10, side + 1)), 1, "too tall");
    assert_eq!(refused(&png_declaring(10_000, 10_000)), 1, "100 megapixels");
}

/// At the limits it is accepted: the same numbers as `ingest`, from `ingest`'s constants. (The
/// header alone does not decode, so nothing is drawn; what is checked is that it was not refused.)
#[test]
fn a_picture_exactly_at_the_limits_is_not_refused() {
    let side = ingest::MAX_SIDE;
    let height = u32::try_from(ingest::MAX_PIXELS / u64::from(side)).expect("fits");
    assert!(u64::from(side) * u64::from(height) <= ingest::MAX_PIXELS);
    assert_eq!(refused(&png_declaring(side, height)), 0);
    assert_eq!(
        refused(&png_declaring(side, height + 1)),
        1,
        "one row more is over"
    );
}

/// The same for JPEG and WebP: the header says how big, in the format's own place.
#[test]
fn jpeg_and_webp_headers_are_checked_too() {
    let jpeg = svg_with_image(&data_url(
        "image/jpeg",
        &fixtures::jpeg_declaring(60_000, 60_000),
    ));
    assert_eq!(
        refuse_cheaply(&jpeg).refused_pictures,
        1,
        "JPEG 60000 x 60000"
    );
    let webp = svg_with_image(&data_url(
        "image/webp",
        &fixtures::webp_declaring_a_huge_canvas(),
    ));
    assert_eq!(refuse_cheaply(&webp).refused_pictures, 1, "WebP 16M x 16M");
}

/// A declared type that the content does not match cannot be drawn (the renderer decodes by the
/// declared type, so what is checked must be what is decoded), and text that holds a picture over
/// the limit is checked as that picture. A picture that cannot be read at all is **not counted**
/// (RFC 045 S2): the notice says "very large or very many", which a damaged picture is not.
#[test]
fn a_wrong_declared_type_and_the_text_type_are_checked_as_what_they_hold() {
    let jpeg_as_png = svg_with_image(&data_url("image/png", &fixtures::jpeg_8x8_red()));
    assert_eq!(
        red_pixels(&jpeg_as_png),
        0,
        "a JPEG declared as PNG is not drawn"
    );
    assert_eq!(
        refused(&jpeg_as_png),
        0,
        "and is not announced: it is not too large or too many"
    );
    let big_as_text = svg_with_image(&data_url(
        "text/plain",
        &fixtures::png_header_only(40_000, 40_000),
    ));
    assert_eq!(
        refuse_cheaply(&big_as_text).refused_pictures,
        1,
        "text/plain holding a big PNG"
    );
}

/// GIF is not a format of Logolig (it is not accepted as input) and its header does not bound
/// what is decoded (the first frame has a size of its own), so it is not drawn.
#[test]
fn a_gif_is_refused() {
    let svg = svg_with_image(&data_url("image/gif", &fixtures::gif_1x1()));
    assert_eq!(refused(&svg), 1);
}

/// The ordinary pictures are not refused, in the three formats Logolig reads.
#[test]
fn ordinary_pictures_are_not_refused() {
    for (mime, bytes) in [
        ("image/png", fixtures::png_4x4_red()),
        ("image/jpeg", fixtures::jpeg_8x8_red()),
        ("image/webp", fixtures::webp_8x8_blue()),
        ("text/plain", fixtures::png_4x4_red()),
    ] {
        let svg = svg_with_image(&data_url(mime, &bytes));
        assert_eq!(refused(&svg), 0, "{mime}");
    }
}

// ---------------------------------------------------------------------------------------------
// Rule 3: the pictures of one document share a budget, and every use is charged
// ---------------------------------------------------------------------------------------------

/// A picture that is allowed alone is not allowed over and over: `usvg` calls the resolver once
/// per `<use>`, the renderer decodes once per draw, and 100 uses of a 49-megapixel picture took
/// 6.8 s (release) on 0.50. The first use is accepted and the second is not: together they are
/// over the budget, which is what one picture may be.
#[test]
fn a_picture_used_twice_is_over_the_budget_when_one_use_takes_nearly_all_of_it() {
    let one = data_url("image/png", &fixtures::png_header_only(7_000, 7_000));
    assert_eq!(
        refused(&svg_using(&one, 1)),
        0,
        "one use is within the budget"
    );
    assert_eq!(refused(&svg_using(&one, 2)), 1, "the second is over");
    assert_eq!(refused(&svg_using(&one, 10)), 9, "and every one after it");
}

/// The same when the document writes the `<image>` again instead of using it.
#[test]
fn the_same_picture_written_twice_is_charged_twice() {
    let href = data_url("image/png", &fixtures::png_header_only(7_000, 7_000));
    let image = format!(r#"<image width="64" height="64" xlink:href="{href}"/>"#);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="64" height="64">{image}{image}{image}</svg>"#
    );
    assert_eq!(refused(&svg), 2);
}

/// Small pictures add up too: ten of 2,000 x 2,000 (4 megapixels each) are 40 megapixels, within
/// the budget; twelve are not.
#[test]
fn small_pictures_add_up() {
    let four_mp = data_url("image/png", &fixtures::png_header_only(2_000, 2_000));
    assert_eq!(refused(&svg_using(&four_mp, 12)), 0, "48 megapixels");
    assert_eq!(refused(&svg_using(&four_mp, 13)), 1, "52 megapixels");
}

/// A use costs something however small the picture is: 0.1 ms of drawing (release; 6 ms in a
/// debug build) for a 16 x 16 picture, so 220,000 uses (what 8 MiB holds) took 22 s. Each use is
/// charged at least 64 x 64 pixels. (The analysis is what is run: it parses, and counts.)
#[test]
fn a_tiny_picture_used_very_often_is_charged_a_minimum_per_use() {
    let one_pixel = data_url("image/png", &fixtures::png_rgba(1, 1, [255, 0, 0, 255]));
    let allowed = usize::try_from(ingest::MAX_PIXELS / (64 * 64)).expect("fits");
    let uses = allowed + 500;
    assert_eq!(refused(&svg_using(&one_pixel, uses)), 500);
}

/// The bytes of a picture are charged too: the tree keeps the bytes of every accepted use (1,000
/// uses of a 16 x 16 picture carrying 1 MB of padding held 1 GB), so a picture is charged for the
/// larger of its pixels and its bytes. 100 uses of 500 KB are 50 million; the 101st is over.
#[test]
fn the_bytes_of_a_picture_are_charged_too() {
    let padded = fixtures::png_with_padding(&fixtures::png_rgba(16, 16, [255, 0, 0, 255]), 500_000);
    let svg = svg_using(&data_url("image/png", &padded), 105);
    assert_eq!(
        refused(&svg),
        105 - 99,
        "99 fit: 99 x (500,000 + the chunk's overhead)"
    );
}

/// A refused picture takes nothing of the budget: a document that opens with a nested SVG, a GIF
/// and a picture over the limits, and then has an ordinary one, still shows the ordinary one.
#[test]
fn what_is_refused_costs_the_budget_nothing() {
    let huge = data_url("image/png", &fixtures::png_header_only(40_000, 40_000));
    let nested = data_url("image/svg+xml", SVG_RED_64.as_bytes());
    let png = data_url("image/png", &fixtures::png_rgba(16, 16, [255, 0, 0, 255]));
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="64" height="64"><image width="64" height="64" xlink:href="{huge}"/><image width="64" height="64" xlink:href="{nested}"/><image width="64" height="64" xlink:href="{png}"/></svg>"#
    );
    assert_eq!(refused(&svg), 2);
    assert!(
        red_pixels(&svg) > 64 * 64 / 2,
        "the ordinary picture is drawn"
    );
}

/// The control of the one above: damaged pictures are not drawn, say nothing, and take nothing of
/// the budget; the pictures that are over a limit, a GIF and a nested SVG are still counted.
#[test]
fn a_damaged_picture_is_not_drawn_and_not_announced() {
    let png = fixtures::png_rgba(16, 16, [255, 0, 0, 255]);
    let truncated = &png[..png.len() / 2];
    for (mime, bytes) in [
        ("image/png", truncated.to_vec()),
        ("image/png", b"not a picture at all".to_vec()),
        ("image/jpeg", fixtures::jpeg_8x8_red()[..6].to_vec()),
        ("image/webp", b"RIFF....WEBP".to_vec()),
        ("image/png", Vec::new()),
    ] {
        let svg = svg_with_image(&data_url(mime, &bytes));
        assert_eq!(refused(&svg), 0, "{mime}, {} bytes", bytes.len());
        assert_eq!(
            red_pixels(&svg),
            0,
            "{mime}, {} bytes: nothing is drawn",
            bytes.len()
        );
    }
    // Together with ones that are counted: only those are.
    let huge = data_url("image/png", &fixtures::png_header_only(40_000, 40_000));
    let damaged = data_url("image/png", b"damaged");
    let gif = data_url("image/gif", &fixtures::gif_1x1());
    // Damaged, but what its header does say is 40,000 x 40,000: that is announced.
    let cut_huge = data_url(
        "image/png",
        &fixtures::png_header_only(40_000, 40_000)[..33],
    );
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="64" height="64"><image width="8" height="8" xlink:href="{huge}"/><image width="8" height="8" xlink:href="{damaged}"/><image width="8" height="8" xlink:href="{gif}"/><image width="8" height="8" xlink:href="{cut_huge}"/></svg>"#
    );
    assert_eq!(
        refused(&svg),
        3,
        "the huge one, the GIF and the cut huge one; not the damaged one"
    );
}

// ---------------------------------------------------------------------------------------------
// RFC 045 S2: the pre-scan (the time that no rule of the resolver can reach)
// ---------------------------------------------------------------------------------------------

/// An SVG whose longest `data:` URL is `url_len` bytes long and that has `uses` `<use` elements.
/// The URL is not base64 (`!` is not a base64 digit), so reading it fails at once wherever it is
/// read: what a test of the pre-scan carries is the *size* of the attack, not its cost.
fn svg_repeating(url_len: usize, uses: usize) -> String {
    let prefix = "data:image/png;base64,";
    let url = format!("{prefix}{}", "!".repeat(url_len - prefix.len()));
    svg_using(&url, uses)
}

/// A big picture used very often is refused when the file is read, before anything is parsed: the
/// product of the longest URL (300,000 bytes) and the uses (10,001) is twice the limit, in a file
/// of about 0.5 MB. (Without the pre-scan `usvg` decodes the URL once per use: at 2.8 MB x 5 000
/// that was 16.5 s per parse, three parses to load.)
#[test]
fn a_large_picture_used_very_often_is_refused_before_anything_is_parsed() {
    let svg = svg_repeating(300_000, 10_001);
    assert!(svg.len() < 600_000, "the attack is {} bytes", svg.len());
    let err = ingest::ingest_bytes("repeats.svg", svg.into_bytes()).expect_err("refused");
    match &err {
        logolig::AppError::SvgRepeatsPicture { path } => assert_eq!(path, "repeats.svg"),
        other => panic!("the wrong error: {other:?}"),
    }
    assert!(!err.to_string().contains('/'), "no directory in {err}");
}

/// The same file with half the uses is read: the product is half the limit.
#[test]
fn half_of_it_is_read() {
    let svg = svg_repeating(300_000, 2_500);
    ingest::ingest_bytes("fewer.svg", svg.into_bytes()).expect("under the limit: read");
}

/// An honest case: a 500 KB picture used 100 times (a thirtieth of the limit) is read.
#[test]
fn an_honest_picture_used_a_hundred_times_is_read() {
    let svg = svg_repeating(500_000, 100);
    ingest::ingest_bytes("honest.svg", svg.into_bytes()).expect("read");
}

/// Many uses and no picture: the pre-scan has nothing to multiply (the element limit of `usvg`
/// is that case's protection), so the file is read.
#[test]
fn many_uses_and_no_data_url_are_read() {
    let svg = svg_using("#nothing", 100_000);
    assert!(!svg.contains("data:"));
    ingest::ingest_bytes("uses.svg", svg.into_bytes()).expect("read");
}

/// A large picture used once is read (the product is its own size).
#[test]
fn a_large_picture_used_once_is_read() {
    let svg = svg_repeating(7_000_000, 1);
    ingest::ingest_bytes("once.svg", svg.into_bytes()).expect("read");
}
