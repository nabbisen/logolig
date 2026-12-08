//! SVG parsing options and source analysis (RFC 015 phase 2a).
//!
//! ## Why this module exists
//!
//! `usvg::Options::default()` lets an SVG name a local file in `<image href="...">`
//! (an absolute path, a path relative to the process working directory, or a nested
//! SVG) and reads it, already when the file is ingested and again when it is rendered.
//! The pixels of that file would then end up in the generated icons. [`options`] is the
//! single place where parse options are built; it accepts `data:` images only, so no
//! file outside the SVG is ever read.
//!
//! It also keeps the two parse sites (`ingest::parse_svg_size` and
//! `rasterize_svg::rasterize_to_canvas`) from diverging.
//!
//! This phase does **not** load fonts: SVG `<text>` still renders as nothing.
//! [`analyze`] lets the application say so, plainly, once per loaded SVG.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// What an SVG contains that Logolig does not show.
///
/// `#[non_exhaustive]` so that later phases can add fields (for example substituted fonts)
/// without breaking callers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SvgReport {
    /// The SVG contains text that would be drawn (not drawn yet): text that usvg would try to
    /// draw and that has content. Text that is never drawn (for example inside an unused
    /// `<defs>`) and empty text elements do not count: nothing is lost there.
    pub has_text: bool,
    /// Number of `<image>` references to something other than a `data:` URL
    /// (absolute path, relative path, nested SVG file) that were refused.
    pub ignored_external_images: usize,
    /// Number of embedded pictures (`data:` URLs) that were refused (RFC 045).
    pub refused_pictures: usize,
}

/// The one parse-options builder for SVG sources.
///
/// Only `data:` images are resolved; every other reference resolves to nothing. The font
/// resolver stays the default one (no font is loaded in this phase), so rendering is unchanged.
/// A picture embedded as a `data:` URL is checked first (RFC 045, [`embedded_resolver`]).
pub(crate) fn options() -> usvg::Options<'static> {
    options_counting(Arc::new(AtomicUsize::new(0)))
}

/// [`options`], with `refused` counting the embedded pictures that were not accepted.
pub(crate) fn options_counting(refused: Arc<AtomicUsize>) -> usvg::Options<'static> {
    usvg::Options {
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: embedded_resolver(refused),
            resolve_string: Box::new(|_href, _opts| None),
        },
        ..usvg::Options::default()
    }
}

/// The resolver for pictures embedded in an SVG as `data:` URLs (RFC 045).
///
/// `usvg` calls it once per `<image>` and again once per `<use>` of that image, and decodes
/// nothing itself: the renderer decodes what is returned, at every draw, outside every limit that
/// `ingest` applies to a file the user opens. So the resolver is where an embedded picture is
/// bounded. A picture that is not accepted resolves to nothing (it is not drawn) and is counted.
///
/// * An SVG inside an SVG is never accepted, plain or compressed: it is parsed once per use, and
///   what a small file expands to has no bound.
/// * A raster picture is accepted only if its header, read as the declared type (the renderer
///   decodes by the declared type, so that is what must be checked), is of a size `ingest` would
///   accept. JPEG, PNG and WebP are read by `image`'s header readers, which take the numbers from
///   the places the decoders do and allocate nothing. GIF is refused: Logolig does not read it
///   and the size of its first frame is not the size in its first bytes.
fn embedded_resolver(refused: Arc<AtomicUsize>) -> usvg::ImageHrefDataResolverFn<'static> {
    let default = usvg::ImageHrefResolver::default_data_resolver();
    Box::new(move |mime, data, opts| {
        let accepted = match classify(mime, &data) {
            Embedded::Svg | Embedded::Gif => false,
            Embedded::Raster(format) => declared_size(&data, format)
                .is_some_and(|(w, h)| super::ingest::within_raster_limits(w, h)),
            Embedded::Other => return default(mime, data, opts),
        };
        if !accepted {
            refused.fetch_add(1, Ordering::SeqCst);
            return None;
        }
        default(mime, data, opts)
    })
}

/// What an embedded picture is, from its declared type (and, for `text/plain`, from its bytes).
enum Embedded {
    Svg,
    Gif,
    Raster(image::ImageFormat),
    /// A type that `usvg` does not resolve: it resolves to nothing, as before.
    Other,
}

fn classify(mime: &str, data: &[u8]) -> Embedded {
    use image::ImageFormat;
    match mime {
        "image/svg+xml" => Embedded::Svg,
        "image/png" => Embedded::Raster(ImageFormat::Png),
        "image/jpg" | "image/jpeg" => Embedded::Raster(ImageFormat::Jpeg),
        "image/webp" => Embedded::Raster(ImageFormat::WebP),
        "image/gif" => Embedded::Gif,
        // `usvg` takes the type from the bytes, and falls back to an SVG.
        "text/plain" => match image::guess_format(data) {
            Ok(ImageFormat::Png) => Embedded::Raster(ImageFormat::Png),
            Ok(ImageFormat::Jpeg) => Embedded::Raster(ImageFormat::Jpeg),
            Ok(ImageFormat::WebP) => Embedded::Raster(ImageFormat::WebP),
            Ok(ImageFormat::Gif) => Embedded::Gif,
            _ => Embedded::Svg,
        },
        _ => Embedded::Other,
    }
}

/// The size that the header of `data`, read as `format`, declares. `None` when it cannot be read
/// as `format`: the renderer would try to decode it as that format all the same.
fn declared_size(data: &[u8], format: image::ImageFormat) -> Option<(u32, u32)> {
    image::ImageReader::with_format(std::io::Cursor::new(data), format)
        .into_dimensions()
        .ok()
}

/// Inspect an SVG for parts that are not shown.
///
/// The parse is analysis-only and uses two counting hooks:
///
/// * `resolve_string` is called for every image reference that is not a `data:` URL;
/// * `font_resolver.select_font` is called when usvg converts text that it would draw. With no
///   font database usvg drops such text from the tree, so the tree itself cannot tell; the
///   hook (a documented usvg extension point) can.
///
/// Input that cannot be parsed yields `SvgReport::default()`; the ingest and render paths
/// report their own errors for such files.
pub fn analyze(bytes: &[u8]) -> SvgReport {
    let images = Arc::new(AtomicUsize::new(0));
    let texts = Arc::new(AtomicUsize::new(0));
    let image_counter = Arc::clone(&images);
    let text_counter = Arc::clone(&texts);

    let refused = Arc::new(AtomicUsize::new(0));
    let mut opt = options_counting(Arc::clone(&refused));
    opt.image_href_resolver.resolve_string = Box::new(move |_href, _opts| {
        image_counter.fetch_add(1, Ordering::SeqCst);
        None
    });
    opt.font_resolver = usvg::FontResolver {
        select_font: Box::new(move |_font, _db| {
            text_counter.fetch_add(1, Ordering::SeqCst);
            None
        }),
        select_fallback: usvg::FontResolver::default_fallback_selector(),
    };

    if usvg::Tree::from_data(bytes, &opt).is_err() {
        return SvgReport::default();
    }
    SvgReport {
        has_text: texts.load(Ordering::SeqCst) > 0,
        ignored_external_images: images.load(Ordering::SeqCst),
        refused_pictures: refused.load(Ordering::SeqCst),
    }
}
