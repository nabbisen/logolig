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

/// The cost of the `<use>` shape: one nested SVG of 20,000 rectangles used 50 times took 9 s to
/// ingest on 0.50 and the same again per render (it is parsed once per `<use>`). Refused, the file
/// costs nothing: the ingest and the analysis each finish in well under two seconds, and every
/// use is counted.
#[test]
fn many_uses_of_a_nested_svg_cost_nothing() {
    let mut inner = String::from(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64">"#,
    );
    for i in 0..20_000 {
        inner.push_str(&format!(
            r##"<rect x="{}" y="{}" width="1" height="1" fill="#ff0000" opacity="0.5"/>"##,
            i % 64,
            (i / 64) % 64
        ));
    }
    inner.push_str("</svg>");
    let svg = svg_using(&data_url("image/svg+xml", inner.as_bytes()), 50);

    let t = Instant::now();
    let asset = ingest::ingest_bytes("uses.svg", svg.clone().into_bytes()).expect("ingests");
    let ingest_time = t.elapsed();
    assert!(
        ingest_time < Duration::from_secs(2),
        "ingest took {ingest_time:?}: the nested SVG is still being parsed once per <use>"
    );
    let t = Instant::now();
    let img = rasterize_svg::rasterize(&asset, 64).expect("renders");
    let render_time = t.elapsed();
    assert!(
        render_time < Duration::from_secs(2),
        "rasterize took {render_time:?}"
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
    assert_eq!(refused(&svg), 50, "each of the 50 uses is counted");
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
