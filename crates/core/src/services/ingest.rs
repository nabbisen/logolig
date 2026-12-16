//! Source-image ingestion (RFC 014).
//!
//! Accepts a file (or raw bytes), decides the format **by its content** (magic signature), checks
//! the input limits **from the header, before any decode**, and returns a `SourceAsset`.
//!
//! ## Policy
//!
//! The file extension is a hint, never a gate. Decoding is chosen by content. When a **known**
//! extension contradicts the detected format, [`ingest_noted`] / [`ingest_bytes_noted`] also return
//! a [`FormatNote`] so the application can say so once; an unknown or missing extension with
//! recognised content is accepted without a note. Content that is not a recognised format is
//! rejected whatever the extension says.
//!
//! ## Format detection
//!
//! | Magic bytes               | Format |
//! |---------------------------|--------|
//! | `89 50 4E 47 0D 0A 1A 0A` | PNG    |
//! | `3C 3F 78 6D 6C` / `3C 73 76 67` | SVG (UTF-8 XML / direct `<svg`) |
//! | `FF D8 FF`                | JPEG   |
//! | `52 49 46 46 … 57 45 42 50` | WebP (RIFF container) |
//!
//! ## Limits
//!
//! [`MAX_INPUT_BYTES`] for any file, [`MAX_SVG_BYTES`] for an SVG, [`MAX_SIDE`] per side and
//! [`MAX_PIXELS`] (50 megapixels) in total for a raster (checked from the declared dimensions, so no pixel buffer
//! is allocated for an image that is over). Only **regular files** are read: a directory, a FIFO
//! or a device is rejected before anything is read. Errors carry the file **name**, never the
//! directory.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::domain::{FormatNote, Ingested, SourceAsset, SourceKind};
use crate::error::AppError;

/// The largest file Logolig reads: 64 MiB.
pub const MAX_INPUT_BYTES: u64 = 64 * 1024 * 1024;
/// The largest SVG Logolig reads: 8 MiB (an SVG is text that a parser must walk).
pub const MAX_SVG_BYTES: u64 = 8 * 1024 * 1024;
/// The largest width or height of a raster image: 16 384 px.
pub const MAX_SIDE: u32 = 16_384;
/// The largest pixel count of a raster image: 50 megapixels. Measured (RFC 014 D2): the release
/// binary converting an 8 000 x 8 000 image (64 MP) peaked at 1.68 GiB resident, over the 1.5 GiB
/// ceiling; at this limit the peak is under it (see the K1 review request for both numbers).
pub const MAX_PIXELS: u64 = 50_000_000;

/// Whether a raster picture of this declared size is within [`MAX_SIDE`] and [`MAX_PIXELS`]. The
/// one place the two limits are applied: a file the user opens and a picture embedded in an SVG
/// (RFC 045) are held to the same numbers.
pub(crate) fn within_raster_limits(width: u32, height: u32) -> bool {
    width <= MAX_SIDE && height <= MAX_SIDE && u64::from(width) * u64::from(height) <= MAX_PIXELS
}

/// The name a user sees for `path`: the file name, never the directory.
fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "<unnamed>".into())
}

/// Load a file and return a `SourceAsset`.
///
/// Intended to be called via `iced::Task::perform` so the UI thread
/// is not blocked (§2.4). The checks and the policy are those of [`ingest_noted`].
///
/// # Drawing an SVG you did not write
///
/// Drawing an SVG you did not write can take unbounded time and memory (a few hundred bytes can
/// ask for gigabytes), and this library does not bound it. If you accept such files, draw them in
/// a process you can stop, with a time and a memory limit. `logolig-app` does so.
pub async fn ingest(path: PathBuf) -> Result<SourceAsset, AppError> {
    ingest_noted(path).await.map(|ingested| ingested.asset)
}

/// Like [`ingest`], and also returns the [`FormatNote`] when the extension contradicts the content.
///
/// # Drawing an SVG you did not write
///
/// Drawing an SVG you did not write can take unbounded time and memory (a few hundred bytes can
/// ask for gigabytes), and this library does not bound it. If you accept such files, draw them in
/// a process you can stop, with a time and a memory limit. `logolig-app` does so.
pub async fn ingest_noted(path: PathBuf) -> Result<Ingested, AppError> {
    ingest_with(path, analyse).await
}

/// [`ingest_noted`] with the analysis given, so a test can see **where** it runs.
///
/// The read and the analysis are one job on the blocking pool (RFC 030, RFC 045 S4): the analysis
/// parses an SVG, which is CPU-bound work and must not occupy an executor worker.
async fn ingest_with(
    path: PathBuf,
    analyse: impl FnOnce(PathBuf, Vec<u8>) -> Result<Ingested, AppError> + Send + 'static,
) -> Result<Ingested, AppError> {
    // The read is blocking I/O (what `tokio::fs::read` does, with the checks that it does not
    // make); the analysis follows it in the same job.
    let name = name_of(&path);
    tokio::task::spawn_blocking(move || {
        let raw = read_regular_file(&path)?;
        analyse(path, raw)
    })
    .await
    .map_err(|e| AppError::io(name, format!("the read did not finish: {e}")))?
}

/// Synchronous version for tests (inject hand-crafted bytes directly).
/// Not used in the production I/O path (always go through the async version).
///
/// # Drawing an SVG you did not write
///
/// Drawing an SVG you did not write can take unbounded time and memory (a few hundred bytes can
/// ask for gigabytes), and this library does not bound it. If you accept such files, draw them in
/// a process you can stop, with a time and a memory limit. `logolig-app` does so.
pub fn ingest_bytes(path: impl AsRef<Path>, bytes: Vec<u8>) -> Result<SourceAsset, AppError> {
    ingest_bytes_noted(path, bytes).map(|ingested| ingested.asset)
}

/// Like [`ingest_bytes`], and also returns the [`FormatNote`].
///
/// # Drawing an SVG you did not write
///
/// Drawing an SVG you did not write can take unbounded time and memory (a few hundred bytes can
/// ask for gigabytes), and this library does not bound it. If you accept such files, draw them in
/// a process you can stop, with a time and a memory limit. `logolig-app` does so.
pub fn ingest_bytes_noted(path: impl AsRef<Path>, bytes: Vec<u8>) -> Result<Ingested, AppError> {
    analyse(path.as_ref().to_path_buf(), bytes)
}

/// Reads a regular file, at most [`MAX_INPUT_BYTES`]: the size is checked from the metadata
/// **before** reading, the file type before anything is opened (a FIFO would block the open, a
/// device would read without end), and the read itself stops one byte past the limit.
fn read_regular_file(path: &Path) -> Result<Vec<u8>, AppError> {
    let name = || name_of(path);
    // `metadata` follows a symlink: a link to a regular file is accepted, a link to a directory
    // is not.
    let meta = std::fs::metadata(path).map_err(|e| AppError::io(name(), e.to_string()))?;
    if !meta.is_file() {
        return Err(AppError::unsupported_file(name()));
    }
    if meta.len() > MAX_INPUT_BYTES {
        return Err(AppError::input_too_large(name(), MAX_INPUT_BYTES));
    }
    let file = std::fs::File::open(path).map_err(|e| AppError::io(name(), e.to_string()))?;
    // The path may have been replaced between the two calls: ask the opened file again.
    let meta = file
        .metadata()
        .map_err(|e| AppError::io(name(), e.to_string()))?;
    if !meta.is_file() {
        return Err(AppError::unsupported_file(name()));
    }
    let mut raw = Vec::with_capacity(meta.len().min(MAX_INPUT_BYTES) as usize);
    file.take(MAX_INPUT_BYTES + 1)
        .read_to_end(&mut raw)
        .map_err(|e| AppError::io(name(), e.to_string()))?;
    Ok(raw)
}

/// The one place the policy and the limits live: size, format by content, header dimensions.
fn analyse(path: PathBuf, raw: Vec<u8>) -> Result<Ingested, AppError> {
    let name = name_of(&path);
    // 1. The size of the bytes (the second check; the first was the file's length).
    if raw.len() as u64 > MAX_INPUT_BYTES {
        return Err(AppError::input_too_large(name, MAX_INPUT_BYTES));
    }
    // 2. The extension is a hint that is compared, never a gate.
    let ext_kind = path
        .extension()
        .and_then(|e| e.to_str())
        .and_then(SourceKind::from_extension);
    // 3. The content decides.
    let kind = detect_kind(&raw).ok_or_else(|| AppError::unsupported_file(name.clone()))?;
    if kind == SourceKind::Svg && raw.len() as u64 > MAX_SVG_BYTES {
        return Err(AppError::input_too_large(name, MAX_SVG_BYTES));
    }
    // 4. The declared dimensions, from the header, before any decode.
    let intrinsic_size = match kind {
        SourceKind::Png => parse_png_size(&raw),
        SourceKind::Svg => parse_svg_size(&raw),
        SourceKind::Webp => parse_webp_size(&raw),
        SourceKind::Jpeg => parse_jpeg_size(&raw),
    };
    if kind != SourceKind::Svg
        && let Some((w, h)) = intrinsic_size
        && !within_raster_limits(w, h)
    {
        return Err(AppError::image_too_large(name, u64::from(w) * u64::from(h)));
    }
    let note = ext_kind
        .filter(|named| *named != kind)
        .map(|named| FormatNote {
            named,
            detected: kind,
        });
    Ok(Ingested {
        asset: SourceAsset {
            path,
            kind,
            raw: Arc::<[u8]>::from(raw),
            intrinsic_size,
        },
        note,
    })
}

/// The size a raster header declares, read by `ingest`'s own lenient parsers (`None` when they
/// cannot tell). For a picture embedded in an SVG whose header the exact readers refused: a
/// header that still says "too large" is announced as too large (RFC 045).
pub(crate) fn lenient_header_size(bytes: &[u8], kind: SourceKind) -> Option<(u32, u32)> {
    match kind {
        SourceKind::Png => parse_png_size(bytes),
        SourceKind::Webp => parse_webp_size(bytes),
        SourceKind::Jpeg => parse_jpeg_size(bytes),
        SourceKind::Svg => None,
    }
}

// ---------------------------------------------------------------------------
// Internal: magic byte detection and header parsing
// ---------------------------------------------------------------------------

const PNG_MAGIC: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// JPEG magic bytes (SOI marker). Added in v1.11.0.
/// JPEG starts with `FF D8 FF` (third byte varies: `FF E0` JFIF / `FF E1` Exif
/// etc., so some implementations check only 2 bytes, but we check 3 to
/// avoid accidental matches).
const JPEG_MAGIC: &[u8] = &[0xFF, 0xD8, 0xFF];

/// WebP is a RIFF container. The first 12 bytes are:
///   "RIFF" (4) + file-size LE (4) + "WEBP" (4)
/// We do not distinguish VP8 / VP8L / VP8X here (image-webp handles that).
fn looks_like_webp(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP"
}

fn detect_kind(bytes: &[u8]) -> Option<SourceKind> {
    if bytes.starts_with(PNG_MAGIC) {
        return Some(SourceKind::Png);
    }
    if bytes.starts_with(JPEG_MAGIC) {
        return Some(SourceKind::Jpeg);
    }
    if looks_like_webp(bytes) {
        return Some(SourceKind::Webp);
    }
    if looks_like_svg(bytes) {
        return Some(SourceKind::Svg);
    }
    // No recognised signature: rejected, whatever the extension says.
    None
}

/// Lightweight SVG detection. Comments or BOMs may precede the XML declaration,
/// so treat the file as SVG if `<svg` appears anywhere in the first 1 KB.
fn looks_like_svg(bytes: &[u8]) -> bool {
    let head_len = bytes.len().min(1024);
    let head = &bytes[..head_len];
    if let Ok(s) = std::str::from_utf8(head) {
        let low = s.to_ascii_lowercase();
        low.contains("<svg")
    } else {
        false
    }
}

/// Read width and height from the PNG IHDR chunk.
/// PNG layout: 8-byte magic followed immediately by the IHDR chunk:
///   8 (magic) + 4 (length) + 4 ("IHDR") + 4 (width BE) + 4 (height BE) ...
fn parse_png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    // Offset where the IHDR width field starts
    const W_OFF: usize = 16;
    if bytes.len() < W_OFF + 8 {
        return None;
    }
    if !bytes.starts_with(PNG_MAGIC) {
        return None;
    }
    if &bytes[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes(bytes[W_OFF..W_OFF + 4].try_into().ok()?);
    let h = u32::from_be_bytes(bytes[W_OFF + 4..W_OFF + 8].try_into().ok()?);
    if w == 0 || h == 0 { None } else { Some((w, h)) }
}

/// Delegate SVG dimension extraction to usvg.
/// usvg fills in width/height even for SVGs that only have a viewBox.
/// On parse failure, return `None` and let ingest succeed.
/// (The error is more contextual if it appears at rasterise time.)
fn parse_svg_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let opt = crate::services::svg::options();
    let tree = usvg::Tree::from_data(bytes, &opt).ok()?;
    let size = tree.size();
    Some((size.width().ceil() as u32, size.height().ceil() as u32))
}

/// Extract WebP dimensions from the first chunk of the RIFF container.
///
/// WebP has three sub-formats:
/// - **VP8** (Lossy): width/height as 14-bit values starting 6 bytes after the chunk header
/// - **VP8L** (Lossless): 14-bit values, 1-based, starting 1 byte after the chunk header
/// - **VP8X** (Extended): 24-bit values, 1-based, starting 4 bytes after the chunk header
///
/// Returns `None` on failure (the proper decoder provides detailed errors at decode time).
/// For favicons, VP8 / VP8L dominate. VP8X (animation/alpha extension)
/// gets minimal support only.
fn parse_webp_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if !looks_like_webp(bytes) {
        return None;
    }
    // RIFF header (12 bytes) is followed immediately by chunks.
    // Each chunk header: FourCC (4 bytes) + size LE (4 bytes).
    if bytes.len() < 12 + 8 {
        return None;
    }
    let chunk_fourcc = &bytes[12..16];
    let chunk_data = &bytes[20..];

    match chunk_fourcc {
        b"VP8 " => {
            // VP8 lossy: width/height near bytes 7–10 of the keyframe header.
            // 3-byte start code + 3 bytes of version/flags = skip 6 bytes.
            if chunk_data.len() < 10 {
                return None;
            }
            // 0x3FFF mask extracts 14 bits (top 2 bits are scale flags)
            let w_raw = u16::from_le_bytes([chunk_data[6], chunk_data[7]]);
            let h_raw = u16::from_le_bytes([chunk_data[8], chunk_data[9]]);
            let w = (w_raw & 0x3FFF) as u32;
            let h = (h_raw & 0x3FFF) as u32;
            (w > 0 && h > 0).then_some((w, h))
        }
        b"VP8L" => {
            // VP8L lossless: after 1-byte signature, width-1 and height-1 are packed
            // as 14-bit values each (little-endian).
            if chunk_data.len() < 5 {
                return None;
            }
            // Verify the 0x2F signature byte
            if chunk_data[0] != 0x2F {
                return None;
            }
            let b1 = chunk_data[1] as u32;
            let b2 = chunk_data[2] as u32;
            let b3 = chunk_data[3] as u32;
            let b4 = chunk_data[4] as u32;
            let w = (b1 | ((b2 & 0x3F) << 8)) + 1;
            let h = ((b2 >> 6) | (b3 << 2) | ((b4 & 0x0F) << 10)) + 1;
            (w > 0 && h > 0).then_some((w, h))
        }
        b"VP8X" => {
            // VP8X: 1-byte flags + 3-byte reserved + width-1 (24-bit LE)
            // + height-1 (24-bit LE).
            if chunk_data.len() < 10 {
                return None;
            }
            let w = (chunk_data[4] as u32
                | ((chunk_data[5] as u32) << 8)
                | ((chunk_data[6] as u32) << 16))
                + 1;
            let h = (chunk_data[7] as u32
                | ((chunk_data[8] as u32) << 8)
                | ((chunk_data[9] as u32) << 16))
                + 1;
            (w > 0 && h > 0).then_some((w, h))
        }
        _ => None,
    }
}

/// Read width and height from a JPEG file (v1.11.0).
///
/// JPEG structure: SOI (FF D8) followed by marker segments.
/// Each segment starts with `FF XX` (XX = marker ID); the next 2 bytes are
/// the segment length (BE, self-inclusive). Dimensions are in the SOF marker:
///
/// - SOF0 (0xC0): Baseline DCT
/// - SOF1 (0xC1): Extended sequential DCT
/// - SOF2 (0xC2): Progressive DCT
/// - SOF3 (0xC3): Lossless
/// - 0xC4 is DHT (not SOF). SOF range: C0-C3 / C5-C7 / C9-CB / CD-CF.
///
/// We extract dimensions from the first SOF marker found.
/// SOF segment payload: [precision(1), height(2 BE), width(2 BE), ...]
///
/// Returns `None` on failure (corrupt/truncated file). The image crate can often
/// still decode successfully even without accurate dimensions here,
/// so this is best-effort.
fn parse_jpeg_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 4 || !bytes.starts_with(JPEG_MAGIC) {
        return None;
    }
    // Start after the SOI (FF D8).
    let mut i = 2usize;
    while i + 4 <= bytes.len() {
        // Markers always start with FF. Multiple consecutive 0xFF bytes are allowed
        // (fill bytes); skip them and treat the next non-FF byte as the marker ID.
        if bytes[i] != 0xFF {
            return None;
        }
        let mut j = i + 1;
        while j < bytes.len() && bytes[j] == 0xFF {
            j += 1;
        }
        if j >= bytes.len() {
            return None;
        }
        let marker = bytes[j];
        i = j + 1;

        // Standalone marker (no segment length field):
        // - SOI (D8), EOI (D9), TEM (01), RST0..RST7 (D0-D7)
        if marker == 0xD8 || marker == 0xD9 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            continue;
        }

        // Read segment length (2-byte BE, self-inclusive).
        if i + 2 > bytes.len() {
            return None;
        }
        let seg_len = u16::from_be_bytes([bytes[i], bytes[i + 1]]) as usize;
        if seg_len < 2 {
            return None;
        }

        // SOF range: C0-C3, C5-C7, C9-CB, CD-CF (DHT=C4, JPG=C8, DAC=CC excluded)
        let is_sof = matches!(
            marker,
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
        );
        if is_sof {
            // SOF segment data follows for seg_len bytes (self-inclusive).
            // Content: precision(1) + height(2 BE) + width(2 BE) + ...
            // i points to seg_len. Data starts at i+2; skip precision (1 byte),
            // so height is at i+3 and width at i+5.
            if i + 7 > bytes.len() {
                return None;
            }
            let h = u16::from_be_bytes([bytes[i + 3], bytes[i + 4]]) as u32;
            let w = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]) as u32;
            return (w > 0 && h > 0).then_some((w, h));
        }

        // Not a SOF marker: skip the entire segment.
        i += seg_len;
    }
    None
}

#[cfg(test)]
mod tests;
