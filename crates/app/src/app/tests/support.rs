//! Test helpers shared by the topic files of `app/tests/`: source assets, results and SVG fixtures.

use super::*;
use std::sync::Arc;

use crate::result::{ResultAssetItem, ResultAssetKind, ResultAssets};

pub(super) fn dummy_source_asset() -> SourceAsset {
    SourceAsset {
        path: PathBuf::from("logo.png"),
        kind: logolig_core::SourceKind::Png,
        raw: Arc::<[u8]>::from([0x89, b'P', b'N', b'G'].as_slice()),
        intrinsic_size: Some((1, 1)),
    }
}

/// An ingest result without a format note (the common case).
pub(super) fn plain(asset: SourceAsset) -> logolig_core::Ingested {
    logolig_core::Ingested { asset, note: None }
}

/// An ingest result whose file name contradicts its content (RFC 014).
pub(super) fn noted(
    asset: SourceAsset,
    named: logolig_core::SourceKind,
    detected: logolig_core::SourceKind,
) -> logolig_core::Ingested {
    logolig_core::Ingested {
        asset,
        note: Some(logolig_core::FormatNote { named, detected }),
    }
}

pub(super) fn dummy_result_assets() -> ResultAssets {
    ResultAssets {
        items: vec![ResultAssetItem {
            file_name: "favicon-snippet.html".to_string(),
            relative_path: "favicon-snippet.html".to_string(),
            bytes: b"<link rel=\"icon\" href=\"/favicon.ico\">".to_vec(),
            kind: ResultAssetKind::HtmlSnippet,
            dimensions: None,
            thumbnail: None,
        }],
    }
}

pub(super) fn ingest_ok(state: &mut AppState, size: Option<(u32, u32)>) {
    let asset = SourceAsset {
        intrinsic_size: size,
        ..dummy_source_asset()
    };
    // The result of the current job (RFC 011).
    let job = state.job_id;
    let _ = update(state, Message::IngestCompleted(job, Ok(plain(asset))));
}

pub(super) const SVG_TEXT: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><text x="2" y="30" font-size="20">Hi</text></svg>"#;
pub(super) const SVG_IMAGE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="64" height="64"><image width="8" height="8" xlink:href="/some/file.png"/></svg>"#;
pub(super) const SVG_BOTH: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="64" height="64"><image width="8" height="8" xlink:href="/some/file.png"/><text x="2" y="30" font-size="20">Hi</text></svg>"#;
/// An SVG with a picture embedded as a `data:` URL that Logolig refuses (RFC 045): an SVG inside
/// an SVG.
pub(super) const SVG_REFUSED_PICTURE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="64" height="64"><image width="8" height="8" xlink:href="data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' width='8' height='8'/%3E"/></svg>"#;
/// An SVG with an ordinary embedded picture (a 1 x 1 PNG): nothing is refused.
pub(super) const SVG_EMBEDDED_PNG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="64" height="64"><image width="8" height="8" xlink:href="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=="/></svg>"#;
pub(super) const SVG_PLAIN: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><rect width="8" height="8"/></svg>"#;

pub(super) fn svg_asset(path: &str) -> SourceAsset {
    SourceAsset {
        path: PathBuf::from(path),
        kind: logolig_core::SourceKind::Svg,
        raw: Arc::<[u8]>::from(b"<svg/>".as_slice()),
        intrinsic_size: Some((64, 64)),
    }
}

/// State with `logo.svg` as the current source, as after a successful ingest.
pub(super) fn state_with_svg_source() -> AppState {
    AppState {
        source_asset: Some(svg_asset("logo.svg")),
        ..AppState::default()
    }
}

pub(super) fn analyzed(state: &mut AppState, path: &str, svg: &str) {
    let report = logolig_core::services::svg::analyze(svg.as_bytes());
    let job = state.job_id;
    let _ = update(
        state,
        Message::SvgAnalyzed(job, PathBuf::from(path), report),
    );
}

/// A preview cache for `path` with fully opaque pixels, as the preview build would deliver
/// for a source without transparency (the audit of the first cache raises an advisory toast).
pub(super) fn opaque_preview_cache(
    path: &str,
    algorithm: logolig_core::ResizeAlgorithm,
) -> logolig_core::PreviewCache {
    let raster = |side: u32| {
        logolig_core::Rgba8::try_from_raw(
            side,
            side,
            Arc::<[u8]>::from(vec![0xFF; (side * side * 4) as usize]),
        )
        .expect("a square of side*side*4 bytes")
    };
    logolig_core::PreviewCache {
        source_path: PathBuf::from(path),
        algorithm,
        tab_16: raster(16),
        icon_120: raster(120),
    }
}

/// The result cards of a conversion for the layout tests (RFC 035): the 7 cards of the default
/// plan, or 16 with every option on (monochrome set, Microsoft logos, web manifest).
pub(crate) fn result_assets_of_cards(all_options: bool) -> ResultAssets {
    let item = |path: &str, kind: ResultAssetKind, dims: Option<(u32, u32)>, bytes: usize| {
        ResultAssetItem {
            file_name: path.rsplit('/').next().unwrap_or(path).to_string(),
            relative_path: path.to_string(),
            bytes: vec![0; bytes],
            kind,
            dimensions: dims,
            // Image cards show a decoded thumbnail, the text cards a placeholder.
            thumbnail: dims.map(|_| {
                logolig_core::Rgba8::try_from_raw(
                    32,
                    32,
                    Arc::<[u8]>::from(vec![0x80; 32 * 32 * 4]),
                )
                .expect("32 x 32 x 4 bytes")
            }),
        }
    };
    use ResultAssetKind::{HtmlSnippet, Ico, Png, PngMono, Svg, WebManifest};
    let mut items = vec![
        item("favicon.svg", Svg, None, 49_459),
        item("favicon.ico", Ico, Some((16, 16)), 11_468),
        item("favicon-32.png", Png, Some((32, 32)), 2_764),
        item("favicon-192.png", Png, Some((192, 192)), 58_163),
        item("favicon-512.png", Png, Some((512, 512)), 247_808),
        item("apple-touch-icon.png", Png, Some((180, 180)), 52_428),
        item("favicon-snippet.html", HtmlSnippet, None, 406),
    ];
    if all_options {
        items.extend([
            item("mono/favicon-32.png", PngMono, Some((32, 32)), 1_200),
            item("mono/favicon-192.png", PngMono, Some((192, 192)), 9_800),
            item("mono/favicon-512.png", PngMono, Some((512, 512)), 41_000),
            item("mono/favicon.ico", Ico, Some((16, 16)), 4_100),
            item("StoreLogo.png", Png, Some((50, 50)), 3_000),
            item("Square44x44Logo.png", Png, Some((44, 44)), 2_800),
            item("Square150x150Logo.png", Png, Some((150, 150)), 38_000),
            item("manifest.webmanifest", WebManifest, None, 380),
        ]);
    }
    ResultAssets { items }
}

/// A result bundle with one item named `name`, to tell two jobs' results apart.
pub(super) fn assets_named(name: &str) -> ResultAssets {
    ResultAssets {
        items: vec![ResultAssetItem {
            file_name: name.to_string(),
            relative_path: name.to_string(),
            bytes: Vec::new(),
            kind: ResultAssetKind::HtmlSnippet,
            dimensions: None,
            thumbnail: None,
        }],
    }
}

/// The task a message starts, as a count of started units (0 = nothing).
pub(super) fn units_of(state: &mut AppState, message: Message) -> usize {
    update(state, message).units()
}

// ---------------------------------------------------------------------------------------------
// RFC 046, job S2: what a worker answers, and running the tasks the handlers return
// ---------------------------------------------------------------------------------------------

use crate::worker::tests::support::Previews;
use crate::worker::{Failure, Finished, Outcome};

/// A square picture of one colour with the given alpha (`0x80`: a mix that raises no advisory).
pub(super) fn square(side: u32, alpha: u8) -> logolig_core::Rgba8 {
    let pixel = [0x20, 0x40, 0x60, alpha];
    let pixels: Vec<u8> = pixel.repeat((side * side) as usize);
    logolig_core::Rgba8::try_from_raw(side, side, Arc::<[u8]>::from(pixels))
        .expect("a square of side*side*4 bytes")
}

/// The two previews a worker delivers, with this alpha (`0xFF` raises the "fully opaque" advisory).
pub(super) fn previews(alpha: u8) -> Previews {
    Previews {
        tab_16: square(16, alpha),
        icon_120: square(120, alpha),
    }
}

/// Two artifacts that need no decoding: the SVG and the HTML snippet.
pub(super) fn artifacts() -> Vec<logolig_core::InMemoryArtifact> {
    ["favicon.svg", "favicon-snippet.html"]
        .into_iter()
        .map(|name| logolig_core::InMemoryArtifact {
            relative_path: PathBuf::from(name),
            bytes: name.as_bytes().to_vec(),
        })
        .collect()
}

/// What a worker says about an SVG that went well: the file, the report (text and an external
/// image: one advisory), the previews (a mix of alpha: no advisory) and the two artifacts.
pub(super) fn svg_outcome(path: &str) -> Outcome {
    Outcome {
        kind: logolig_core::SourceKind::Svg,
        ingested: Some(plain(svg_asset(path))),
        analysis: Some(logolig_core::services::svg::analyze(SVG_BOTH.as_bytes())),
        preview: Some(Ok(previews(0x80))),
        conversion: Some(Ok(artifacts())),
    }
}

/// What a worker says about a raster file: the file read, and nothing else.
pub(super) fn raster_outcome() -> Outcome {
    Outcome {
        kind: logolig_core::SourceKind::Png,
        ingested: Some(plain(dummy_source_asset())),
        analysis: None,
        preview: None,
        conversion: None,
    }
}

/// The message a load ends with.
pub(super) fn finished(job: u64, result: Result<Outcome, Failure>) -> Message {
    Message::LoadFinished(
        logolig_core::ExportPlan::default().algorithm,
        Finished { job, result },
    )
}

/// Runs a task to its end and gives the messages it sent, in order (a runtime of its own).
pub(super) fn run_task(task: Task<Message>) -> Vec<Message> {
    use iced_test::futures::futures::StreamExt as _;
    let Some(stream) = iced_test::runtime::task::into_stream(task) else {
        return Vec::new();
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("a runtime");
    runtime.block_on(async move {
        stream
            .filter_map(|action| async move {
                match action {
                    iced_test::runtime::Action::Output(message) => Some(message),
                    _ => None,
                }
            })
            .collect::<Vec<_>>()
            .await
    })
}

/// Hands each message to `update`, as the runtime does with what a task sent.
pub(super) fn apply(state: &mut AppState, messages: Vec<Message>) {
    for message in messages {
        let _ = update(state, message);
    }
}

/// A state that is loading `name` as job 1: a file was dropped on it.
pub(super) fn loading(name: &str) -> AppState {
    let mut state = AppState::default();
    let _ = update(&mut state, Message::FileDropped(PathBuf::from(name)));
    state
}

/// The text the Converting screen's failure toast shows, in the state's language.
pub(super) fn only_toast_body(state: &AppState) -> String {
    assert_eq!(
        state.toasts.len(),
        1,
        "exactly one toast: {:?}",
        state.toasts
    );
    state.toasts[0].message.clone()
}
