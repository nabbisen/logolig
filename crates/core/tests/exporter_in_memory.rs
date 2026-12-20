//! End-to-end tests for the export orchestrator: `run_in_memory`.

#![allow(clippy::field_reassign_with_default)]

mod fixtures;

use fixtures::fresh_tmp_dir;

use logolig_core::ExportPlan;
use logolig_core::services::exporter::run;
use logolig_core::services::exporter::run_in_memory;
use logolig_core::services::ingest::ingest_bytes;

// ---------------------------------------------------------------------------
// v1.19.0: run_in_memory unit tests
// ---------------------------------------------------------------------------
//
// `run_in_memory` is the in-memory variant of `run`, introduced in v1.16.0
// for the "drop file → auto-convert → Result screen" flow.
// Zero disk I/O; no temp directory needed.
//
// The existing 12 tests continue to cover `run` (disk version) — since `run`
// is now a thin wrapper around `run_in_memory`, passing tests for `run`
// also covers most of the in-memory logic. These additional tests verify:
// - Artifact count / order / relative paths
// - Byte-for-byte match with `run` output
// - Subdirectories (mono/) expressed in relative_path
// - Failure (empty ico_sizes) → nothing written (zero disk side-effects)

#[test]
fn run_in_memory_returns_default_artifact_set_from_png_source() {
    let asset = ingest_bytes("tile.png", fixtures::png_4x4_red()).unwrap();
    let plan = ExportPlan::default();

    let artifacts = run_in_memory(&asset, &plan).expect("in-memory run should succeed");

    // v1.2.0 default: 7 files (same set as run).
    let expected_names = [
        "favicon.svg",
        "favicon.ico",
        "favicon-32.png",
        "favicon-192.png",
        "favicon-512.png",
        "apple-touch-icon.png",
        "favicon-snippet.html",
    ];
    let actual_names: Vec<String> = artifacts
        .iter()
        .map(|a| a.relative_path.to_string_lossy().to_string())
        .collect();
    for name in expected_names {
        assert!(
            actual_names.iter().any(|n| n == name),
            "missing artifact: {} (have: {:?})",
            name,
            actual_names
        );
    }
    assert_eq!(artifacts.len(), expected_names.len());
}

#[test]
fn run_in_memory_bytes_match_disk_run_byte_for_byte() {
    // Run both run_in_memory and run with the same asset + plan;
    // verify every artifact matches byte-for-byte. Confirms `run`
    // is a faithful wrapper (in-memory content survives the disk round-trip).
    let asset = ingest_bytes("tile.png", fixtures::png_4x4_red()).unwrap();
    let plan = ExportPlan::default();

    let in_memory = run_in_memory(&asset, &plan).expect("in-memory should succeed");

    let dir = fresh_tmp_dir("byte-match");
    let report = run(&asset, &plan, &dir).expect("disk should succeed");

    assert_eq!(in_memory.len(), report.artifacts.len());

    for art in &in_memory {
        let on_disk = dir.join(&art.relative_path);
        assert!(on_disk.is_file(), "expected on disk: {}", on_disk.display());
        let disk_bytes = std::fs::read(&on_disk).unwrap();
        assert_eq!(
            art.bytes,
            disk_bytes,
            "byte mismatch for {}",
            art.relative_path.display()
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn run_in_memory_encodes_mono_subdirectory_in_relative_path() {
    // When monochrome is enabled, verify artifacts have subdirectory-prefixed
    // relative paths like `mono/favicon-{size}.png`.
    let asset = ingest_bytes("tile.png", fixtures::png_4x4_red()).unwrap();
    let mut plan = ExportPlan::default();
    plan.monochrome = true;

    let artifacts = run_in_memory(&asset, &plan).expect("should succeed");

    let mono_paths: Vec<String> = artifacts
        .iter()
        .map(|a| a.relative_path.to_string_lossy().to_string())
        .filter(|p| p.starts_with("mono/") || p.starts_with("mono\\"))
        .collect();
    assert!(
        !mono_paths.is_empty(),
        "expected mono/ artifacts but found none. all: {:?}",
        artifacts
            .iter()
            .map(|a| a.relative_path.display().to_string())
            .collect::<Vec<_>>()
    );

    // At least one of mono/favicon.ico or mono/favicon-NN.png must be present
    // (ico is always present since include_ico=true).
    assert!(mono_paths.iter().any(|p| p.ends_with("favicon.ico")));
}

#[test]
fn run_in_memory_returns_err_on_empty_ico_sizes() {
    // An invalid plan (empty ico_sizes + include_ico=true) should return Err.
    // Being in-memory, zero disk side-effects are guaranteed
    // (no files are written).
    let asset = ingest_bytes("tile.png", fixtures::png_4x4_red()).unwrap();
    let mut plan = ExportPlan::default();
    plan.ico_sizes.clear();

    let result = run_in_memory(&asset, &plan);
    assert!(result.is_err(), "expected Err, got {:?}", result.is_ok());
}

#[test]
fn run_in_memory_skips_optional_artifacts_when_disabled() {
    // include_apple_touch=false / include_html_snippet=false / include_svg=false
    // include_ico=false → the ICO relative_path is absent.
    let asset = ingest_bytes("tile.png", fixtures::png_4x4_red()).unwrap();
    let mut plan = ExportPlan::default();
    plan.include_apple_touch = false;
    plan.include_html_snippet = false;
    plan.include_svg = false;
    plan.include_ico = false;

    let artifacts = run_in_memory(&asset, &plan).expect("should succeed");

    let names: Vec<String> = artifacts
        .iter()
        .map(|a| a.relative_path.to_string_lossy().to_string())
        .collect();

    assert!(
        !names.iter().any(|n| n == "apple-touch-icon.png"),
        "apple-touch should be omitted, got: {:?}",
        names
    );
    assert!(
        !names.iter().any(|n| n == "favicon-snippet.html"),
        "html snippet should be omitted, got: {:?}",
        names
    );
    assert!(
        !names.iter().any(|n| n == "favicon.svg"),
        "svg should be omitted, got: {:?}",
        names
    );
    assert!(
        !names.iter().any(|n| n == "favicon.ico"),
        "ico should be omitted, got: {:?}",
        names
    );

    // PNG remains (default 32/192/512).
    assert!(names.iter().any(|n| n == "favicon-32.png"));
    assert!(names.iter().any(|n| n == "favicon-192.png"));
    assert!(names.iter().any(|n| n == "favicon-512.png"));
}

/// The ICO frames carry the pixels of the source's resize (RFC 042 D3, `ico` 0.6).
///
/// `ico` 0.6 writes smaller PNG frames than 0.4 did, so the bytes of `favicon.ico` changed in
/// 1.32.0 and no byte comparison with a 1.31.0 file can hold. What must hold is the pixels: every
/// frame of the default ICO is decoded and compared, value for value, with the same source resized
/// to that frame's size (`canvas::contain_square`, the rule the exporter uses). The source has a
/// gradient and varying transparency so that a colour or alpha error in the encoder shows.
#[test]
fn ico_frames_decode_to_the_pixels_of_the_sources_resize() {
    use logolig_core::domain::Rgba8;
    use logolig_core::services::canvas;
    use std::io::Cursor;
    use std::sync::Arc;

    let (w, h) = (64u32, 64u32);
    let mut img = image::RgbaImage::new(w, h);
    for (x, y, px) in img.enumerate_pixels_mut() {
        *px = image::Rgba([
            (x * 4) as u8,
            (y * 4) as u8,
            (255 - x * 2 - y * 2) as u8,
            (32 + (x + y) * 2) as u8,
        ]);
    }
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(img.clone())
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("fixture PNG");
    let source = Rgba8::try_from_raw(w, h, Arc::from(img.into_raw())).expect("source pixels");

    let plan = ExportPlan::default();
    assert_eq!(plan.ico_sizes, vec![16, 32, 48], "the default ICO sizes");
    let asset = ingest_bytes("gradient.png", png).unwrap();
    let artifacts = run_in_memory(&asset, &plan).expect("in-memory run should succeed");
    let ico_bytes = &artifacts
        .iter()
        .find(|a| a.relative_path.to_string_lossy() == "favicon.ico")
        .expect("favicon.ico")
        .bytes;

    let dir = ico::IconDir::read(Cursor::new(ico_bytes)).expect("the ICO parses");
    assert_eq!(dir.entries().len(), 3, "three frames");
    for entry in dir.entries() {
        let size = entry.width();
        let frame = entry.decode().expect("the frame decodes");
        let expected = canvas::contain_square(&source, size, plan.algorithm).expect("resize");
        assert_eq!(
            (frame.width(), frame.height()),
            (size, size),
            "frame dimensions"
        );
        assert_eq!(
            frame.rgba_data(),
            &expected.pixels[..],
            "the {size} px frame must hold exactly the pixels of the source resized to {size} px"
        );
    }
}
