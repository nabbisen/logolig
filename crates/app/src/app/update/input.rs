//! Handlers for the input path: choosing a file, ingest, the SVG analysis and the preview build
//! (RFC 017: extracted from `update`; every body is the old arm body unchanged).

use std::path::PathBuf;

use iced::Task;

use logolig_core::{
    MessageKey, PreviewCache, PreviewProfile,
    services::transparency_audit::audit as audit_transparency,
};

use super::super::toast::push_format_mismatch_notice;
use super::super::toast::{
    Complaint, is_non_square, push_dialog_unavailable_toast, push_error_toast,
    push_jpeg_input_warning, push_non_square_warning, push_svg_parts_warning,
    push_transparency_warning,
};
use super::super::{AppState, DialogKind, Message, Screen};
use super::convert::fail;

/// Handler for `Message::PickFileRequested`.
pub(super) fn pick_file_requested(state: &mut AppState) -> Task<Message> {
    // RFC 011 and RFC 031: one dialog at a time, of any kind. The flag is cleared by the
    // dialog's own answer (`FilePicked`, the Save answers), never by a drop.
    if state.dialog_open {
        return Task::none();
    }
    state.dialog_open = true;
    // Launch the native file picker as a Task (§12 accessibility alternative).
    // Result arrives as Message::FilePicked(Option<PathBuf>).
    // v1.12.0: re-select also reuses this message (keeps current screen,
    // cancelling returns to whatever screen was active).
    crate::task_queue::pick_file_task(
        state.translator.t(MessageKey::FileDialogChooseTitle),
        state.translator.t(MessageKey::FileDialogImagesFilter),
    )
}

/// Handler for `Message::DialogUnavailable` (RFC 031): the dialog was not opened because there is
/// positive evidence that none can appear. The dialog is over, so the flag is cleared, and the user
/// is told once.
pub(super) fn dialog_unavailable(state: &mut AppState, kind: DialogKind) -> Task<Message> {
    state.dialog_open = false;
    push_dialog_unavailable_toast(state, kind);
    Task::none()
}

/// Handler for `Message::IngestCompleted`: a **raster** file was read (RFC 046: an SVG is handled
/// by its worker as a whole, `load::load_finished`). The program's own preview and conversion start.
pub(super) fn ingest_completed(
    state: &mut AppState,
    job: u64,
    ingested: logolig_core::Ingested,
) -> Task<Message> {
    // RFC 011: only the newest job may change anything; a stale result is dropped first.
    if job != state.job_id {
        return Task::none();
    }
    let arc = apply_ingested(state, ingested);
    // v1.16.0: ingest complete → auto-convert. Two parallel tasks are launched:
    //   (a) preview build (for the collapsible preview panel)
    //   (b) conversion (in-memory, assembles ResultAssets)
    // (b) completion transitions to Screen::Result.
    Task::batch([
        crate::task_queue::build_preview_task(
            arc.clone(),
            state.export_plan.algorithm,
            state.job_id,
        ),
        crate::task_queue::convert_task(arc, state.export_plan.clone(), state.job_id),
    ])
}

/// What a file that has been read does to the state, without starting any task: the file becomes the
/// source, the old result and preview go, the screen is Converting, and the file's notices are
/// raised (RFC 014, RFC 010). Shared by the raster path above and the SVG path of the worker.
pub(super) fn apply_ingested(
    state: &mut AppState,
    ingested: logolig_core::Ingested,
) -> std::sync::Arc<logolig_core::SourceAsset> {
    let logolig_core::Ingested { asset, note } = ingested;
    // A rebuild of the previews that is still running was made for the file that was the source
    // until now: stop it, so its answer cannot be taken for this file's (RFC 046, job S3).
    super::load::stop(&mut state.rebuild_stop);
    // RFC 010: decide before `asset` is moved into the state.
    let non_square = is_non_square(asset.intrinsic_size);
    // Arc the asset so it can be moved into an async task. SourceAsset is Clone (Arc<[u8]>-backed)
    // so this is cheap.
    let arc = std::sync::Arc::new(asset.clone());
    // The new file has loaded: what a rejection would have restored is no longer wanted, and the old
    // result and preview section go (they were kept until now).
    state.ingest_return = None;
    state.result_preview_open = false;
    state.source_asset = Some(asset);
    state.preview = Some(PreviewProfile::default());
    state.preview_cache = None;
    // v1.24.0: clear the previous history now that a new file is being
    // processed. The history card (if shown) disappears at this point.
    state.result_assets = None;
    state.screen = Screen::Converting;
    // v1.7.0: reset transparency status for the new image.
    // Audit runs in PreviewBuilt; this prevents:
    // - stale warnings carrying over on re-load
    // - duplicate warning toasts for the same image
    state.transparency = None;
    // RFC 014: the name contradicts the content: one notice (for a JPEG it carries the JPEG
    // advisory too, so `preview_built` does not push a second one).
    state.source_format_note = note;
    if let Some(note) = note {
        push_format_mismatch_notice(state, note);
    }
    // RFC 010: one advisory per loaded image when the logo will be padded.
    if non_square {
        push_non_square_warning(state);
    }
    arc
}

/// Handler for `Message::IngestCompleted` with an error.
pub(super) fn ingest_failed(
    state: &mut AppState,
    job: u64,
    err: impl Into<Complaint>,
) -> Task<Message> {
    // RFC 011: only the newest job may change anything; a stale result is dropped first.
    if job != state.job_id {
        return Task::none();
    }
    // RFC 011 / RFC 014 (K1b): the newest file could not be loaded: what was there comes back (the
    // result, the card and the source were never cleared). The screen that was showing returns; if that
    // was `Converting` (a conversion of the previous file was running, and it is superseded and will be
    // dropped as stale) there is nothing to return to, and the ordinary rule of `fail` applies.
    match state.ingest_return.take() {
        Some(kept) => {
            state.source_path = kept.source_path;
            state.result_preview_open = kept.result_preview_open;
            if kept.screen == Screen::Converting {
                fail(state, err)
            } else {
                state.screen = kept.screen;
                push_error_toast(state, err);
                Task::none()
            }
        }
        None => fail(state, err),
    }
}

/// Handler for `Message::SvgAnalyzed`.
pub(super) fn svg_analyzed(
    state: &mut AppState,
    job: u64,
    path: PathBuf,
    report: logolig_core::SvgReport,
) -> Task<Message> {
    // RFC 011: only the newest job may change anything; a stale result is dropped first.
    if job != state.job_id {
        return Task::none();
    }
    // Stale result (another file was loaded since): ignore.
    let is_current = state
        .source_asset
        .as_ref()
        .is_some_and(|asset| asset.path == path);
    if is_current
        && (report.has_text || report.ignored_external_images > 0 || report.refused_pictures > 0)
    {
        push_svg_parts_warning(state, report);
    }
    Task::none()
}

/// Handler for `Message::PreviewBuilt`.
pub(super) fn preview_built(state: &mut AppState, job: u64, cache: PreviewCache) -> Task<Message> {
    // RFC 011: only the newest job may change anything; a stale result is dropped first.
    if job != state.job_id {
        return Task::none();
    }
    // Verify the cache matches the current source and algorithm.
    // Discard stale cache (wrong source or algorithm).
    let asset_path = state.source_asset.as_ref().map(|a| a.path.clone());
    let still_valid = asset_path.as_ref() == Some(&cache.source_path)
        && cache.algorithm == state.export_plan.algorithm;
    if still_valid {
        // v1.7.0: transparency audit
        // Run the transparency audit on the first cache built for this image.
        // Skip if already audited (state.transparency is Some) to avoid
        // duplicate warning toasts when the preview is rebuilt (e.g. after
        // changing the resize algorithm). The audit itself is idempotent,
        // but showing it once per image is the right UX.
        let needs_audit = state.transparency.is_none();
        if needs_audit {
            let report = audit_transparency(&cache.icon_120);
            state.transparency = Some(report);
            if report.needs_warning() {
                // v1.11.0: JPEG cannot carry alpha so the audit always returns
                // FullyOpaque. This is a format constraint, not a user mistake;
                // show the JPEG-specific educational warning instead of the
                // generic fully-opaque warning.

                let is_jpeg = state
                    .source_asset
                    .as_ref()
                    .map(|a| a.kind == logolig_core::SourceKind::Jpeg)
                    .unwrap_or(false);
                if is_jpeg {
                    // RFC 014: a mislabelled JPEG was explained once, with this advisory in it.
                    if state.source_format_note.is_none() {
                        push_jpeg_input_warning(state);
                    }
                } else {
                    push_transparency_warning(state, report);
                }
            }
        }
        state.preview_cache = Some(cache);
    }
    Task::none()
}

/// Handler for `Message::PreviewBuilt`.
pub(super) fn preview_build_failed(
    state: &mut AppState,
    job: u64,
    err: impl Into<Complaint>,
) -> Task<Message> {
    // RFC 011: only the newest job may change anything; a stale result is dropped first.
    if job != state.job_id {
        return Task::none();
    }
    // Preview build failure is non-fatal (source data is intact).
    // Stay on the current screen; notify via toast only.
    push_error_toast(state, err);
    Task::none()
}

/// Shared helper: starts an ingest task for the given file path.
///
/// v1.16.0: the former Screen::Importing was merged into Screen::Converting.
/// All phases (ingest, preview build, asset bundle) now share the Converting state.
pub(super) fn start_ingest(state: &mut AppState, path: PathBuf) -> Task<Message> {
    // RFC 011: a new file is a new job; the results of every earlier job are stale from here on.
    state.job_id += 1;
    state.file_drag_hovering = false;
    // RFC 011 / RFC 014 (K1b): nothing the user has is discarded until the new file has loaded. What a
    // rejected file must give back is kept aside, and **kept** (not overwritten) while a second file
    // is started before the first has loaded: it is what was on screen before the first. The result,
    // the source and the preview stay where they are; `ingest_completed` replaces them on success.
    if state.ingest_return.is_none() {
        state.ingest_return = Some(super::super::IngestReturn {
            screen: state.screen,
            source_path: state.source_path.clone(),
            result_preview_open: state.result_preview_open,
        });
    }
    state.source_path = Some(path.clone());
    state.source_format_note = None;
    state.screen = Screen::Converting;
    // RFC 046: the file is read, analysed, previewed and converted by one worker that can be stopped.
    super::load::start_load(state, path)
}
