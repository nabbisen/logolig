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

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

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

/// The most the raster pictures of one SVG may be charged in total: what one picture may be on
/// its own (RFC 045), so a document may hold one picture at the limit, or many smaller ones that
/// add up to it. The same number as `ingest`'s, not a copy of it.
const EMBEDDED_BUDGET: u64 = super::ingest::MAX_PIXELS;

/// The least that one use of a raster picture is charged, in pixels: 64 x 64. Drawing costs
/// about 0.1 ms per use however small the picture is (measured, release), and `usvg` makes a use
/// of 37 bytes, so without a floor 8 MiB of `<use>` is 22 seconds of drawing.
const EMBEDDED_MIN_CHARGE: u64 = 64 * 64;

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
///   the places the decoders do and allocate nothing. A header that cannot be read (a damaged
///   picture, or a type that the bytes do not match) is not drawn and **not counted**: it is not
///   too large or too many, so the notice would be wrong. GIF is refused: Logolig does not read it
///   and the size of its first frame is not the size in its first bytes.
/// * The raster pictures of one document share [`EMBEDDED_BUDGET`]. Every use is charged (the
///   resolver is called once per use): the larger of the picture's pixels, its bytes (the tree
///   keeps the bytes of every accepted use) and [`EMBEDDED_MIN_CHARGE`]. A picture that would
///   take the total over the budget is refused and charged nothing.
///
/// The budget belongs to the options it is made with, which is to say to one parse of one
/// document.
fn embedded_resolver(refused: Arc<AtomicUsize>) -> usvg::ImageHrefDataResolverFn<'static> {
    let default = usvg::ImageHrefResolver::default_data_resolver();
    let spent = Mutex::new(0u64);
    Box::new(move |mime, data, opts| {
        let accepted = match classify(mime, &data) {
            Embedded::Svg | Embedded::Gif => false,
            Embedded::Raster(format) => match declared_size(&data, format) {
                // A picture whose header cannot be read is damaged (or is not what it says it is):
                // it is not drawn, as the renderer could not draw it either, and it is not
                // counted, because the notice speaks of pictures that are too large or too many
                // (RFC 045 S2) -- unless what the header does say is a size over the limits (an
                // extended WebP of 16 million pixels a side is refused by the reader itself).
                None => {
                    if declares_too_much(&data, format) {
                        refused.fetch_add(1, Ordering::SeqCst);
                    }
                    return None;
                }
                Some((w, h)) => {
                    let charge = (u64::from(w) * u64::from(h))
                        .max(data.len() as u64)
                        .max(EMBEDDED_MIN_CHARGE);
                    super::ingest::within_raster_limits(w, h)
                        && charge_within_budget(&spent, charge)
                }
            },
            Embedded::Other => return default(mime, data, opts),
        };
        if !accepted {
            refused.fetch_add(1, Ordering::SeqCst);
            return None;
        }
        default(mime, data, opts)
    })
}

/// Adds `charge` to `spent` if the total stays within [`EMBEDDED_BUDGET`]; says whether it did.
fn charge_within_budget(spent: &Mutex<u64>, charge: u64) -> bool {
    // Nothing between taking the lock and writing the number can panic, so a poisoned lock holds
    // a right number: use it.
    let mut so_far = spent.lock().unwrap_or_else(PoisonError::into_inner);
    match so_far.checked_add(charge) {
        Some(total) if total <= EMBEDDED_BUDGET => {
            *so_far = total;
            true
        }
        _ => false,
    }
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
/// as `format` (the renderer would try to decode it as that format all the same): the picture is
/// damaged, or is not what its type says.
fn declared_size(data: &[u8], format: image::ImageFormat) -> Option<(u32, u32)> {
    image::ImageReader::with_format(std::io::Cursor::new(data), format)
        .into_dimensions()
        .ok()
}

/// Whether the header of a picture that the exact readers refused still declares a size over
/// `ingest`'s limits, read by `ingest`'s own lenient parsers.
fn declares_too_much(data: &[u8], format: image::ImageFormat) -> bool {
    use crate::domain::SourceKind;
    let kind = match format {
        image::ImageFormat::Png => SourceKind::Png,
        image::ImageFormat::Jpeg => SourceKind::Jpeg,
        image::ImageFormat::WebP => SourceKind::Webp,
        _ => return false,
    };
    super::ingest::lenient_header_size(data, kind)
        .is_some_and(|(w, h)| !super::ingest::within_raster_limits(w, h))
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

// ---------------------------------------------------------------------------------------------
// RFC 045 S2: the pre-scan
// ---------------------------------------------------------------------------------------------

/// The largest product, in bytes, of the longest `data:` URL of an SVG and the number of its
/// `<use` elements that `ingest` accepts (RFC 045, S2).
///
/// Why a product: `usvg` base64-decodes a `data:` URL once per **use** of the `<image>` that holds
/// it, before it calls the resolver, so no rule of the resolver can stop that cost, and the cost
/// is linear in (bytes of the URL) x (uses). Measured (release, this machine, one parse; a load
/// makes three): about 1.2 seconds per 10^9 of the product (1.3 MB x 1 000 uses = 1.55 s;
/// 2.8 MB x 5 000 = 16.5 s). 1.5 x 10^9 keeps one parse near 2 s. An honest SVG is far under it:
/// a 500 KB embedded picture used 100 times is 5 x 10^7 (a thirtieth).
pub(crate) const MAX_REPEATED_URL_BYTES: u64 = 1_500_000_000;

/// What [`scan_repetition`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Repetition {
    /// Length in bytes of the longest `data:` URL (to its closing quote; to the end of the file
    /// when it has none).
    pub longest_data_url: u64,
    /// Number of `<use` elements.
    pub uses: u64,
}

impl Repetition {
    /// Whether (longest URL) x (uses) is over [`MAX_REPEATED_URL_BYTES`].
    pub(crate) fn is_too_much(self) -> bool {
        self.longest_data_url.saturating_mul(self.uses) > MAX_REPEATED_URL_BYTES
    }
}

/// One pass over the bytes of an SVG, before `usvg` sees it: the longest `data:` URL and the
/// number of `<use` elements. Linear, allocates nothing, never parses.
///
/// * A `data:` URL runs from `data:` to the quote that closes it: the same kind as the quote
///   just before it; with none just before it, the first quote of either kind; with none at all,
///   to the end of the file.
/// * `<use` counts when the next byte is whitespace, `/` or `>` (`<user>` and `<use-x>` do not).
/// * Comments (`<!-- -->`) and CDATA sections are skipped, so a `<use` or a `data:` in one is
///   not counted. A `<use` inside an attribute value is counted: over-counting only refuses
///   more, and an attribute value cannot hold a `<` in well-formed XML anyway.
pub(crate) fn scan_repetition(bytes: &[u8]) -> Repetition {
    const COMMENT: &[u8] = b"<!--";
    const CDATA: &[u8] = b"<![CDATA[";
    let mut found = Repetition::default();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'<' => {
                let rest = &bytes[i..];
                if rest.starts_with(COMMENT) {
                    i += skip_past(&rest[COMMENT.len()..], b"-->") + COMMENT.len();
                    continue;
                }
                if rest.starts_with(CDATA) {
                    i += skip_past(&rest[CDATA.len()..], b"]]>") + CDATA.len();
                    continue;
                }
                if rest.starts_with(b"<use")
                    && rest
                        .get(4)
                        .is_some_and(|b| b.is_ascii_whitespace() || *b == b'/' || *b == b'>')
                {
                    found.uses += 1;
                }
                i += 1;
            }
            b'd' if bytes[i..].starts_with(b"data:") => {
                let quote = i
                    .checked_sub(1)
                    .map(|p| bytes[p])
                    .filter(|b| *b == b'"' || *b == b'\'');
                let rest = &bytes[i..];
                let len = match quote {
                    Some(q) => rest.iter().position(|b| *b == q),
                    None => rest.iter().position(|b| *b == b'"' || *b == b'\''),
                }
                .unwrap_or(rest.len());
                found.longest_data_url = found.longest_data_url.max(len as u64);
                // The URL holds no `<use` that counts: go on after it.
                i += len.max(1);
            }
            _ => i += 1,
        }
    }
    found
}

/// How many bytes of `haystack` come before and including the first `needle`; all of them when
/// it is not there.
fn skip_past(haystack: &[u8], needle: &[u8]) -> usize {
    haystack
        .windows(needle.len())
        .position(|w| w == needle)
        .map_or(haystack.len(), |p| p + needle.len())
}

#[cfg(test)]
mod tests;
