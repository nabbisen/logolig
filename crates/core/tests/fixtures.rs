//! Minimal test fixtures.
//!
//! Uses `ingest_bytes` (synchronous) to avoid pulling in an async runtime.
//! Async ingestion is tested separately via `#[tokio::test]`.

#![allow(dead_code)]

use std::path::PathBuf;

/// 16×16 SVG with a blue grid centred.
/// Has explicit width/height attributes for reliable resvg parsing.
///
/// Uses `r##"…"##` raw-string delimiter because the SVG contains
/// `fill="#3366cc"` — the `"#` sequence would terminate `r#"…"#` prematurely.
pub const SVG_16: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16">
  <rect x="2" y="2" width="12" height="12" fill="#3366cc"/>
</svg>"##;

/// 4×4 red PNG.
///
/// Raw bytes produced by encoding with the `image` crate, embedded directly.
/// 4×4 is chosen so the IHDR width/height is 0x00000004 — easy to verify
/// `parse_png_size` behaviour by eye.
pub fn png_4x4_red() -> Vec<u8> {
    let mut buf = image::RgbaImage::new(4, 4);
    for px in buf.pixels_mut() {
        *px = image::Rgba([0xCC, 0x33, 0x33, 0xFF]);
    }
    let mut out = Vec::new();
    let dynamic = image::DynamicImage::ImageRgba8(buf);
    dynamic
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("PNG encoding for fixture should not fail");
    out
}

/// 8×8 blue WebP (v1.1.0 fixture).
///
/// The image crate WebP encoder requires at least 8×8,
/// hence larger than the 4×4 PNG fixture. Used for magic-byte + intrinsic_size tests.
pub fn webp_8x8_blue() -> Vec<u8> {
    let mut buf = image::RgbaImage::new(8, 8);
    for px in buf.pixels_mut() {
        *px = image::Rgba([0x33, 0x66, 0xCC, 0xFF]);
    }
    let mut out = Vec::new();
    let dynamic = image::DynamicImage::ImageRgba8(buf);
    dynamic
        .write_to(
            &mut std::io::Cursor::new(&mut out),
            image::ImageFormat::WebP,
        )
        .expect("WebP encoding for fixture should not fail");
    out
}

/// 8×8 red JPEG (v1.11.0 fixture).
///
/// 8×8 is the safe minimum for JPEG. Encoded via the `jpeg` feature of the image crate.
/// Used for magic-byte (`FF D8 FF`) + `parse_jpeg_size` SOF marker tests.
pub fn jpeg_8x8_red() -> Vec<u8> {
    let mut buf = image::RgbImage::new(8, 8);
    for px in buf.pixels_mut() {
        *px = image::Rgb([0xCC, 0x33, 0x33]);
    }
    let mut out = Vec::new();
    let dynamic = image::DynamicImage::ImageRgb8(buf);
    dynamic
        .write_to(
            &mut std::io::Cursor::new(&mut out),
            image::ImageFormat::Jpeg,
        )
        .expect("JPEG encoding for fixture should not fail");
    out
}

/// 4×4 semi-transparent red PNG (v1.21.0 fixture for the keep-transparency tests).
///
/// All pixels `(R=0xCC, G=0x33, B=0x33, A=0x80)` (~50% opacity).
/// When flattened with `keep_transparency=false`, all pixels should become
/// `A=255` at a midpoint between red and white.
pub fn png_4x4_half_alpha_red() -> Vec<u8> {
    let mut buf = image::RgbaImage::new(4, 4);
    for px in buf.pixels_mut() {
        *px = image::Rgba([0xCC, 0x33, 0x33, 0x80]);
    }
    let mut out = Vec::new();
    let dynamic = image::DynamicImage::ImageRgba8(buf);
    dynamic
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("PNG encoding for fixture should not fail");
    out
}

/// Solid-colour PNG of any size (RFC 010 non-square fixtures).
pub fn png_rgba(width: u32, height: u32, rgba: [u8; 4]) -> Vec<u8> {
    let mut buf = image::RgbaImage::new(width, height);
    for px in buf.pixels_mut() {
        *px = image::Rgba(rgba);
    }
    let mut out = Vec::new();
    let dynamic = image::DynamicImage::ImageRgba8(buf);
    dynamic
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("PNG encoding for fixture should not fail");
    out
}

// ---------------------------------------------------------------------------
// SVG fixtures for RFC 015 phase 2a (tests/svg.rs)
// ---------------------------------------------------------------------------

/// 64×64 SVG whose only content is an `<image>` pointing at `href`.
pub fn svg_with_image(href: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="64" height="64" viewBox="0 0 64 64"><image x="0" y="0" width="64" height="64" xlink:href="{href}"/></svg>"#
    )
}

/// 128×128 SVG that draws only text (no shapes).
pub const SVG_TEXT_ONLY: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128"><text x="8" y="100" font-size="100" font-family="sans-serif" fill="#000000">Aa</text></svg>"##;

/// 64×64 SVG with a text element and two `<image>` references (`href1`, `href2`).
pub fn svg_text_and_two_images(href1: &str, href2: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="64" height="64" viewBox="0 0 64 64"><image x="0" y="0" width="32" height="32" xlink:href="{href1}"/><image x="32" y="32" width="32" height="32" xlink:href="{href2}"/><text x="4" y="60" font-size="20" font-family="sans-serif">Hi</text></svg>"#
    )
}

/// 64×64 SVG with a solid green square (used as the "nested SVG" target).
pub const SVG_GREEN_64: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64"><rect width="64" height="64" fill="#00c800"/></svg>"##;

/// Text inside nested groups (drawn).
pub const SVG_TEXT_IN_GROUPS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><g><g><text x="2" y="30" font-size="20">Hi</text></g></g></svg>"##;

/// Text defined in `<defs>` and drawn through `<use>`.
pub const SVG_TEXT_VIA_USE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="64" height="64"><defs><text id="t" x="2" y="30" font-size="20">Hi</text></defs><use xlink:href="#t"/></svg>"##;

/// Text only inside `<defs>`: never drawn.
pub const SVG_TEXT_ONLY_IN_DEFS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><defs><text id="t" x="2" y="30" font-size="20">Hi</text></defs><rect width="8" height="8"/></svg>"##;

/// An empty text element: nothing to draw.
pub const SVG_EMPTY_TEXT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><text x="2" y="30" font-size="20"></text></svg>"##;

/// Create a unique temporary directory (temp_dir + nanoseconds).
pub fn fresh_tmp_dir(label: &str) -> PathBuf {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("logolig-test-{label}-{pid}-{nanos}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Minimal base64 encoder (no new dependency): standard alphabet with padding.
pub fn b64(data: &[u8]) -> String {
    use std::fmt::Write as _;
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        let _ = write!(out, "{}", T[(n >> 18) as usize & 63] as char);
        let _ = write!(out, "{}", T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// A valid gzip stream holding `data`, written with one stored (uncompressed) deflate block, so
/// the test needs no compression crate and no large payload. CRC-32 and length as RFC 1952 says.
pub fn gzip_stored(data: &[u8]) -> Vec<u8> {
    let crc = crc32(data);
    let len = u16::try_from(data.len()).expect("a stored block holds at most 65535 bytes");
    let mut out = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 3];
    out.push(1); // BFINAL = 1, BTYPE = 00 (stored)
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&(!len).to_le_bytes());
    out.extend_from_slice(data);
    out.extend_from_slice(&crc.to_le_bytes());
    out.extend_from_slice(&u32::from(len).to_le_bytes());
    out
}

/// CRC-32 (IEEE, reflected), as gzip and PNG use it.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// The signature, the IHDR chunk and an empty IDAT chunk of a PNG that says it is `width` x `height` (8-bit grey), and
/// nothing else: no pixel data, so a test can carry the header of a picture of any size without
/// carrying the picture. The CRC is right, so a reader of the header believes it.
pub fn png_header_only(width: u32, height: u32) -> Vec<u8> {
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 0, 0, 0, 0]); // 8-bit, grey, deflate, adaptive filter, no interlace
    let mut crc_input = b"IHDR".to_vec();
    crc_input.extend_from_slice(&ihdr);
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    out.extend_from_slice(&13u32.to_be_bytes());
    out.extend_from_slice(&crc_input);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
    // One IDAT chunk holding an empty zlib stream: a reader of the header (`png` stops at the
    // first IDAT) needs the chunk to exist; no pixel is in it.
    let idat = [
        b'I', b'D', b'A', b'T', 0x78, 0x9C, 0x03, 0x00, 0x00, 0x00, 0x00, 0x01,
    ];
    out.extend_from_slice(&8u32.to_be_bytes());
    out.extend_from_slice(&idat);
    out.extend_from_slice(&crc32(&idat).to_be_bytes());
    out
}

/// A JPEG whose frame header (SOF) says it is `width` x `height`: the 8x8 fixture with the two
/// numbers replaced. The data is that of the 8x8 picture; only the header is of interest.
pub fn jpeg_declaring(width: u16, height: u16) -> Vec<u8> {
    let mut jpeg = jpeg_8x8_red();
    let sof = jpeg
        .windows(2)
        .position(|w| w == [0xFF, 0xC0] || w == [0xFF, 0xC2])
        .expect("the fixture has a SOF marker");
    jpeg[sof + 5..sof + 7].copy_from_slice(&height.to_be_bytes());
    jpeg[sof + 7..sof + 9].copy_from_slice(&width.to_be_bytes());
    jpeg
}

/// The beginning of an extended WebP (VP8X) whose canvas is 16,777,216 x 16,777,216: a header
/// and no picture.
pub fn webp_declaring_a_huge_canvas() -> Vec<u8> {
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&22u32.to_le_bytes());
    out.extend_from_slice(b"WEBPVP8X");
    out.extend_from_slice(&10u32.to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]); // flags
    out.extend_from_slice(&[0xFF, 0xFF, 0xFF]); // canvas width - 1
    out.extend_from_slice(&[0xFF, 0xFF, 0xFF]); // canvas height - 1
    out
}

/// A GIF of 1 x 1 (the smallest valid one is a header, a screen descriptor and the trailer).
pub fn gif_1x1() -> Vec<u8> {
    b"GIF89a\x01\x00\x01\x00\x00\x00\x00;".to_vec()
}

/// `png` with an ancillary text chunk of `padding` bytes after its IHDR: the same picture, as many
/// bytes bigger as asked (a decoder skips the chunk; a reader that copies the file pays for it).
pub fn png_with_padding(png: &[u8], padding: usize) -> Vec<u8> {
    const AFTER_IHDR: usize = 8 + 4 + 4 + 13 + 4;
    let mut data = b"k\0".to_vec();
    data.resize(2 + padding, b'A');
    let mut crc_input = b"tEXt".to_vec();
    crc_input.extend_from_slice(&data);
    let mut out = png[..AFTER_IHDR].to_vec();
    out.extend_from_slice(&u32::try_from(data.len()).expect("fits").to_be_bytes());
    out.extend_from_slice(&crc_input);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
    out.extend_from_slice(&png[AFTER_IHDR..]);
    out
}
