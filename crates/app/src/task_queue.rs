//! Async task helpers.
//!
//! Wraps `iced::Task::perform` to keep the heavy-lifting closures out of
//! the UI layer.
//!
//! This module depends on both `iced::Task` and `crate::app::Message`,
//! so it lives in logolig-app rather than logolig (core).

use std::path::PathBuf;
use std::sync::Arc;

use iced::Task;

use logolig::{
    AppError, ExportPlan, InMemoryArtifact, ResizeAlgorithm, Rgba8, SourceAsset, SvgReport,
};

use crate::app::Message;
use crate::result::{ResultAssetItem, ResultAssetKind, ResultAssets};

/// Spawn a file ingestion task.
///
/// Completion is delivered as `Message::IngestCompleted(job, Result<_,_>)`; `job` is the id of
/// the job that started it (RFC 011).
pub fn ingest_task(path: PathBuf, job: u64) -> Task<Message> {
    Task::perform(
        logolig::services::ingest::ingest_noted(path),
        move |result| Message::IngestCompleted(job, result),
    )
}

/// Opens an rfd native file picker; the chosen path is sent as
/// Cancellation sends `FilePicked(None)` (§5.1, §12 alternative path).
///
/// `AsyncFileDialog::pick_file()` returns a `FileHandle`; call `.path()`
/// to get a `&Path`, then clone to a `PathBuf` before sending as an iced Task message.
/// `title` and `filter` are the translated title of the dialog and the name of its filter.
pub fn pick_file_task(title: String, filter: String) -> Task<Message> {
    Task::perform(
        async move {
            // RFC 031: with positive evidence that no dialog can appear, say so instead.
            if crate::portal::no_dialog_can_appear().await {
                return None;
            }
            Some(
                rfd::AsyncFileDialog::new()
                    .add_filter(filter, &["png", "svg", "webp", "jpg", "jpeg"])
                    .set_title(title)
                    .pick_file()
                    .await
                    .map(|handle| handle.path().to_path_buf()),
            )
        },
        |picked| match picked {
            Some(path) => Message::FilePicked(path),
            None => Message::DialogUnavailable(crate::app::DialogKind::Chooser),
        },
    )
}

/// Spawn the analysis of an SVG source (RFC 015 phase 2a): which parts of it are not shown.
///
/// CPU-bound (it parses the whole file), run on the blocking pool via [`analysis_report`]
/// (RFC 030). The result carries the source path so the receiver can discard it if a newer file
/// has been loaded in the meantime.
pub fn analyze_svg_task(asset: Arc<SourceAsset>, job: u64) -> Task<Message> {
    let path = asset.path.clone();
    Task::perform(
        analysis_report(move || logolig::services::svg::analyze(&asset.raw)),
        move |report| Message::SvgAnalyzed(job, path, report),
    )
}

/// Run the analysis `work` on the blocking pool. A job that panics gives the empty report: the
/// analysis only adds a notice, so there is nothing to tell the user about its failure (the
/// preview and the conversion report their own).
async fn analysis_report(work: impl FnOnce() -> SvgReport + Send + 'static) -> SvgReport {
    run_blocking("analysis", move || Ok(work()))
        .await
        .unwrap_or_default()
}

/// Spawn a task that generates preview images (16×16 and 120×120). CPU-bound,
/// run on the blocking pool via `run_blocking` (RFC 030).
///
/// `SourceAsset` is wrapped in `Arc` so that `raw: Arc<[u8]>`
/// to avoid copying the raw byte buffer.
pub fn build_preview_task(
    asset: Arc<SourceAsset>,
    algorithm: ResizeAlgorithm,
    job: u64,
) -> Task<Message> {
    Task::perform(
        run_blocking("preview", move || {
            logolig::services::preview::build_preview(&asset, algorithm)
        }),
        move |result| Message::PreviewBuilt(job, result),
    )
}

/// Run CPU-bound `work` on tokio's blocking pool and wait for it (RFC 030).
///
/// Synchronous work inside an `async` block occupies an executor worker; the measurement in
/// RFC 030 showed that events delivered through subscriptions (keyboard shortcuts, drag and
/// drop) were not served until it ended. On the blocking pool the executor stays free.
///
/// A job that panics (or a pool that shuts down) is reported as an `AppError` named after
/// `label`, never lost and never re-thrown on the UI side.
async fn run_blocking<T, F>(label: &'static str, work: F) -> Result<T, AppError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, AppError> + Send + 'static,
{
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| AppError::export(format!("{label} task failed: {e}")))?
}

// ---------------------------------------------------------------------------
// v1.16.0 / v1.19.0: in-memory conversion task
// ---------------------------------------------------------------------------

/// Post-ingest conversion task (introduced v1.16.0, simplified v1.19.0).
///
/// Conversion results are held in memory (`ResultAssets`); only written
/// to disk when the user requests a download.
/// UI receives `Message::ConvertCompleted` and transitions to the Result screen.
///
/// ## v1.19.0 changes
///
/// The old implementation (v1.16) used a temp directory with `exporter::run`,
/// then read results back. v1.19.0 added `exporter::run_in_memory` to
/// logolig (core), eliminating the temp-directory round-trip.
/// Benefits:
/// - Zero disk I/O → compatible with a future browser port
/// - No risk of leaking temp directories on panic
/// - Better performance: favicon output is typically < 1 MB,
///   so in-memory is natural
///
/// Renamed from `convert_in_memory_task` to `convert_task` in v1.19:
/// "in_memory" is now implied (all conversions are in-memory).
pub fn convert_task(asset: Arc<SourceAsset>, plan: ExportPlan, job: u64) -> Task<Message> {
    Task::perform(
        run_blocking("conversion", move || run_convert(&asset, &plan)),
        move |result| Message::ConvertCompleted(job, result),
    )
}

fn run_convert(asset: &SourceAsset, plan: &ExportPlan) -> Result<ResultAssets, AppError> {
    // Assemble all artifacts in memory.
    let in_memory = logolig::services::exporter::run_in_memory(asset, plan)?;
    // Convert to ResultAssets (for UI card rendering).
    collect_assets(in_memory)
}

/// Convert `Vec<InMemoryArtifact>` to `ResultAssets` for UI card display.
///
/// For each artifact:
/// 1. Classify kind (PngMono / Png / Ico / Svg / HtmlSnippet / WebManifest)
/// 2. Extract dimensions (from PNG IHDR / ICO header)
/// 3. Build thumbnail (PNG / ICO only, decoded via image crate)
///
/// Fails if an artifact path is not a plain relative path (see
/// [`relative_path_string`]), so a producer bug can never reach a ZIP entry name.
fn collect_assets(in_memory: Vec<InMemoryArtifact>) -> Result<ResultAssets, AppError> {
    let mut items = Vec::with_capacity(in_memory.len());
    for art in in_memory {
        let relative_path = relative_path_string(&art.relative_path)?;
        let file_name = art
            .relative_path
            .file_name()
            .and_then(|n| n.to_str())
            .map(String::from)
            .unwrap_or_else(|| "(unknown)".to_string());
        let kind = classify_asset(&file_name, &art.relative_path);
        let dimensions = derive_dimensions(kind, &art.bytes);
        let thumbnail = build_thumbnail(kind, &art.bytes);
        items.push(ResultAssetItem {
            file_name,
            relative_path,
            bytes: art.bytes,
            kind,
            dimensions,
            thumbnail,
        });
    }
    Ok(ResultAssets { items })
}

/// Joins the components of `path` with `/` (identical on Windows and Unix).
///
/// Only plain relative paths are accepted: every component must be a normal,
/// valid-UTF-8 component. `..`, root and drive-prefix components are rejected,
/// which rules out path traversal ("zip slip") in archives built from the result.
fn relative_path_string(path: &std::path::Path) -> Result<String, AppError> {
    use std::path::Component;

    let mut parts: Vec<&str> = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => parts.push(part.to_str().ok_or_else(|| {
                AppError::export(format!(
                    "artifact path is not valid UTF-8: {}",
                    path.display()
                ))
            })?),
            _ => {
                return Err(AppError::export(format!(
                    "artifact path is not a plain relative path: {}",
                    path.display()
                )));
            }
        }
    }
    if parts.is_empty() {
        return Err(AppError::export("artifact path is empty"));
    }
    Ok(parts.join("/"))
}

/// Classify asset kind from file name and relative path.
fn classify_asset(file_name: &str, relative_path: &std::path::Path) -> ResultAssetKind {
    let name = file_name.to_ascii_lowercase();
    // Parent dir "mono" → treat as monochrome variant.
    let is_mono = relative_path
        .parent()
        .and_then(|p| p.file_name())
        .map(|n| n == "mono")
        .unwrap_or(false);
    if name.ends_with(".ico") {
        ResultAssetKind::Ico
    } else if name.ends_with(".svg") {
        ResultAssetKind::Svg
    } else if name.ends_with(".png") {
        if is_mono {
            ResultAssetKind::PngMono
        } else {
            ResultAssetKind::Png
        }
    } else if name.ends_with(".html") {
        ResultAssetKind::HtmlSnippet
    } else if name.ends_with(".webmanifest") || name.ends_with(".json") {
        ResultAssetKind::WebManifest
    } else {
        // Unexpected format. Fall back to text-like (HtmlSnippet) so it
        // can still be downloaded.
        ResultAssetKind::HtmlSnippet
    }
}

/// Parse image dimensions for PNG or ICO. Returns `None` on failure.
fn derive_dimensions(kind: ResultAssetKind, bytes: &[u8]) -> Option<(u32, u32)> {
    match kind {
        ResultAssetKind::Png | ResultAssetKind::PngMono => parse_png_size(bytes),
        ResultAssetKind::Ico => {
            // ICO header: 6-byte signature + 16-byte entries.
            // Width/height are at bytes 4 and 5 of the first entry (0 = 256).
            if bytes.len() >= 8 {
                let w = match bytes[6] {
                    0 => 256,
                    n => n as u32,
                };
                let h = match bytes[7] {
                    0 => 256,
                    n => n as u32,
                };
                Some((w, h))
            } else {
                None
            }
        }
        // SVG uses viewBox (logically scalable) → return None.
        ResultAssetKind::Svg => None,
        _ => None,
    }
}

/// Extract width/height from PNG IHDR (8-byte signature + 13-byte IHDR payload).
fn parse_png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 24 {
        return None;
    }
    if bytes[0..8] != [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A] {
        return None;
    }
    let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    Some((w, h))
}

/// Pre-decode image assets for card thumbnail display. Returns `None` on failure
/// (asset is treated as text-like and shown with a placeholder icon).
fn build_thumbnail(kind: ResultAssetKind, bytes: &[u8]) -> Option<Rgba8> {
    if !kind.has_visual_thumbnail() {
        return None;
    }
    let format = match kind {
        ResultAssetKind::Png | ResultAssetKind::PngMono => image::ImageFormat::Png,
        ResultAssetKind::Ico => image::ImageFormat::Ico,
        // SVG: no raster thumbnail — show badge only.
        _ => return None,
    };
    let img = image::load_from_memory_with_format(bytes, format).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let pixels: std::sync::Arc<[u8]> = rgba.into_raw().into();
    Rgba8::try_from_raw(w, h, pixels)
}

// ---------------------------------------------------------------------------
// v1.16.0: download dialog + write tasks
// ---------------------------------------------------------------------------

/// Show a save dialog for a single file. Default file name is `default_name`.
pub fn pick_save_one_task(idx: usize, default_name: String) -> Task<Message> {
    Task::perform(
        async move {
            // RFC 031: with positive evidence that no dialog can appear, say so instead.
            if crate::portal::no_dialog_can_appear().await {
                return None;
            }
            let dialog = rfd::AsyncFileDialog::new().set_file_name(&default_name);
            let chosen = dialog.save_file().await;
            Some((idx, chosen.map(|h| h.path().to_path_buf())))
        },
        |picked| match picked {
            Some((idx, path)) => Message::DownloadOneTargetPicked(idx, path),
            None => Message::DialogUnavailable(crate::app::DialogKind::Save),
        },
    )
}

/// Show a save dialog for the ZIP bundle. Default file name is `favicon-bundle.zip`.
pub fn pick_save_all_task() -> Task<Message> {
    Task::perform(
        async move {
            // RFC 031: with positive evidence that no dialog can appear, say so instead.
            if crate::portal::no_dialog_can_appear().await {
                return None;
            }
            let dialog = rfd::AsyncFileDialog::new()
                .set_file_name("favicon-bundle.zip")
                .add_filter("ZIP", &["zip"]);
            let chosen = dialog.save_file().await;
            Some(chosen.map(|h| h.path().to_path_buf()))
        },
        |picked| match picked {
            Some(path) => Message::DownloadAllTargetPicked(path),
            None => Message::DialogUnavailable(crate::app::DialogKind::Save),
        },
    )
}

/// Write a single file to `path`.
pub fn write_one_task(path: PathBuf, bytes: Vec<u8>) -> Task<Message> {
    Task::perform(
        async move {
            std::fs::write(&path, &bytes)
                .map(|_| path.clone())
                .map_err(|e| {
                    // RFC 014 (D4): the user's text names the file, not the directory.
                    let name = path.file_name().map_or_else(
                        || "<unnamed>".to_string(),
                        |n| n.to_string_lossy().into_owned(),
                    );
                    AppError::export(format!("failed to write {name}: {e}"))
                })
        },
        Message::DownloadOneCompleted,
    )
}

/// Bundle all assets into a ZIP and write to `path`.
pub fn write_zip_task(path: PathBuf, items: Vec<ResultAssetItem>) -> Task<Message> {
    Task::perform(
        async move { write_zip_blocking(&path, &items).map(|_| path.clone()) },
        Message::DownloadAllCompleted,
    )
}

/// Builds the ZIP archive in memory. Entry names are the items' `relative_path`,
/// so the archive has the same layout as the disk export (including `mono/`).
///
/// Nothing touches the disk here; any error (for example a duplicate entry name)
/// is returned before a single byte is written anywhere.
fn build_zip_bytes(items: &[ResultAssetItem]) -> Result<Vec<u8>, AppError> {
    use std::io::Write;
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let unix = zip_time::now_unix();
    let mut opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip_time::dos_time(unix))
        .into_full_options();
    // The extended timestamp (UTC Unix seconds) beside the zone-less DOS time: extractors that read it
    // (Info-ZIP `unzip`, `bsdtar`) show the instant the ZIP was made, in the user's own zone.
    opts.add_extra_field(
        zip_time::EXTENDED_TIMESTAMP_ID,
        zip_time::extended_timestamp_payload(unix),
        false,
    )
    .map_err(|e| AppError::export(format!("zip extra field: {}", e)))?;
    for item in items {
        zip.start_file(item.relative_path.as_str(), opts.clone())
            .map_err(|e| AppError::export(format!("zip start_file: {}", e)))?;
        zip.write_all(&item.bytes)
            .map_err(|e| AppError::export(format!("zip write_all: {}", e)))?;
    }
    let cursor = zip
        .finish()
        .map_err(|e| AppError::export(format!("zip finish: {}", e)))?;
    Ok(cursor.into_inner())
}

/// All-or-nothing: the archive is built first and written with a single
/// `std::fs::write`, so a failure never leaves a partial file at `path`.
fn write_zip_blocking(path: &std::path::Path, items: &[ResultAssetItem]) -> Result<(), AppError> {
    let bytes = build_zip_bytes(items)?;
    std::fs::write(path, bytes)
        .map_err(|e| AppError::export(format!("failed to write zip file: {}", e)))
}

mod zip_time;

#[cfg(test)]
mod tests;
