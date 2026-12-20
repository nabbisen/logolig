//! The worker's work, in this process: the same answers the library gives, as the format carries them.

use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Arc;

use logolig_core::{
    AppError, ExportPlan, ResizeAlgorithm, SourceAsset, SourceKind, WebManifestSettings,
};

use crate::worker::answer::{Outcome, Reply};
use crate::worker::request::{Request, Source, Work};
use crate::worker::serve::{Refused, serve};
use crate::worker::wire::{ANSWER_MAGIC, Bad, Frame, MAX_ANSWER, read_frame};

use super::support::{TempFile, full_plan, svg_request, tiny_svg};

/// Runs a request through `serve` on bytes, as the worker process does on its pipes.
fn through_serve(request: &Request) -> Reply {
    let mut output = Vec::new();
    let mut input = Cursor::new(request.encode().expect("fits"));
    let mut hook_ran = false;
    serve(&mut input, &mut output, || hook_ran = true).expect("served");
    assert!(hook_ran, "the hook runs after the request is read");
    let Frame::Body(body) = read_frame(&mut output.as_slice(), ANSWER_MAGIC, MAX_ANSWER) else {
        panic!("an answer frame");
    };
    let path = match &request.source {
        Source::Path(path) | Source::Asset { path, .. } => path.clone(),
    };
    Reply::decode(&body, &path).expect("an answer")
}

fn done(reply: Reply) -> Outcome {
    match reply {
        Reply::Done(outcome) => outcome,
        Reply::Failed(error) => panic!("failed: {error:?}"),
    }
}

fn asset() -> SourceAsset {
    SourceAsset {
        path: PathBuf::from("logo.svg"),
        kind: SourceKind::Svg,
        raw: Arc::from(tiny_svg()),
        intrinsic_size: None,
    }
}

#[test]
fn an_svg_gives_what_the_library_gives() {
    let outcome = done(through_serve(&svg_request()));
    let asset = asset();
    assert_eq!(outcome.kind, SourceKind::Svg);
    assert!(outcome.ingested.is_none(), "an asset is not sent back");
    assert_eq!(
        outcome.analysis,
        Some(logolig_core::services::svg::analyze(&asset.raw))
    );

    let direct = logolig_core::services::preview::build_preview(&asset, ResizeAlgorithm::Lanczos3)
        .expect("a preview");
    let previews = outcome.preview.expect("previews").expect("built");
    assert_eq!(previews.tab_16.pixels, direct.tab_16.pixels);
    assert_eq!(previews.icon_120.pixels, direct.icon_120.pixels);

    let direct = logolig_core::services::exporter::run_in_memory(&asset, &ExportPlan::default())
        .expect("a conversion");
    let artifacts = outcome.conversion.expect("conversion").expect("done");
    assert_eq!(artifacts.len(), direct.len());
    for (got, want) in artifacts.iter().zip(&direct) {
        assert_eq!(got.relative_path, want.relative_path);
        assert_eq!(got.bytes, want.bytes);
    }
}

#[test]
fn only_the_work_asked_for_is_done() {
    let request = Request {
        work: Work {
            analyse: true,
            ..Work::default()
        },
        ..svg_request()
    };
    let outcome = done(through_serve(&request));
    assert!(outcome.analysis.is_some());
    assert!(outcome.preview.is_none() && outcome.conversion.is_none());
}

#[test]
fn a_file_is_read_by_the_worker_and_comes_back_ingested() {
    let file = TempFile::with("by-path.svg", &tiny_svg());
    let request = Request {
        source: Source::Path(file.0.clone()),
        work: Work {
            analyse: true,
            ..Work::default()
        },
    };
    let outcome = done(through_serve(&request));
    let ingested = outcome.ingested.expect("the file as ingested");
    assert_eq!(ingested.asset.kind, SourceKind::Svg);
    assert_eq!(ingested.asset.path, file.0);
    assert_eq!(&ingested.asset.raw[..], &tiny_svg()[..]);
    assert_eq!(ingested.asset.intrinsic_size, Some((32, 32)));
    assert!(ingested.note.is_none());
    assert!(outcome.analysis.is_some());
}

#[test]
fn a_name_that_contradicts_the_content_is_noted() {
    let file = TempFile::with("really-an-svg.png", &tiny_svg());
    let outcome = done(through_serve(&Request {
        source: Source::Path(file.0.clone()),
        work: Work::default(),
    }));
    let note = outcome.ingested.expect("ingested").note.expect("a note");
    assert_eq!(
        (note.named, note.detected),
        (SourceKind::Png, SourceKind::Svg)
    );
}

#[test]
fn a_raster_file_is_only_ingested_whatever_is_asked() {
    let mut png = Vec::new();
    image::DynamicImage::new_rgba8(8, 8)
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("a png");
    let file = TempFile::with("raster.png", &png);
    let outcome = done(through_serve(&Request {
        source: Source::Path(file.0.clone()),
        work: svg_request().work,
    }));
    assert_eq!(outcome.kind, SourceKind::Png);
    let ingested = outcome.ingested.expect("ingested");
    assert_eq!(&ingested.asset.raw[..], &png[..]);
    assert_eq!(ingested.asset.intrinsic_size, Some((8, 8)));
    assert!(
        outcome.analysis.is_none() && outcome.preview.is_none() && outcome.conversion.is_none()
    );
}

#[test]
fn what_the_library_refuses_comes_back_as_the_same_error() {
    let missing = std::env::temp_dir().join("logolig-worker-test-no-such-file.svg");
    let reply = through_serve(&Request {
        source: Source::Path(missing),
        work: Work::default(),
    });
    assert!(matches!(
        reply,
        Reply::Failed(AppError::Io { ref path, .. }) if path == "logolig-worker-test-no-such-file.svg"
    ));

    let not_an_image = TempFile::with("text.svg", b"just words");
    let reply = through_serve(&Request {
        source: Source::Path(not_an_image.0.clone()),
        work: Work::default(),
    });
    assert!(matches!(
        reply,
        Reply::Failed(AppError::UnsupportedFile { .. })
    ));
}

#[test]
fn a_part_that_fails_does_not_take_the_others_with_it() {
    let plan = ExportPlan {
        web_manifest: Some(WebManifestSettings {
            name: String::new(),
            ..WebManifestSettings::default()
        }),
        ..full_plan()
    };
    let request = Request {
        work: Work {
            convert: Some(plan),
            ..svg_request().work
        },
        ..svg_request()
    };
    let outcome = done(through_serve(&request));
    assert!(matches!(
        outcome.conversion,
        Some(Err(AppError::ManifestInvalid { field: "name" }))
    ));
    assert!(matches!(outcome.preview, Some(Ok(_))));
    assert!(outcome.analysis.is_some());
}

#[test]
fn a_request_that_does_not_fit_gets_no_answer() {
    let mut output = Vec::new();
    let garbage = b"this is not a request at all".to_vec();
    let refused = serve(&mut Cursor::new(garbage), &mut output, || {}).err();
    assert!(matches!(refused, Some(Refused::Request(Bad::Magic))));
    assert!(
        output.is_empty(),
        "nothing is said to a request that does not fit"
    );

    let refused = serve(&mut Cursor::new(Vec::new()), &mut output, || {}).err();
    assert!(matches!(refused, Some(Refused::Request(_))));
}
