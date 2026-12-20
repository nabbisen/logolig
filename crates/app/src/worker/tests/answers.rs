//! The answer across the pipe: every part comes back, and what does not fit is refused.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use logolig_core::{
    AppError, FormatNote, InMemoryArtifact, Ingested, Rgba8, SourceAsset, SourceKind, SvgReport,
};

use crate::worker::answer::{Outcome, Previews, Reply};
use crate::worker::wire::{
    ANSWER_MAGIC, Bad, Frame, HEADER_LEN, MAX_ARTIFACTS, MAX_IMAGE_SIDE, Put, read_frame,
};

const NAME: &str = "logo.svg";

fn picture(side: u32) -> Rgba8 {
    let pixels: Vec<u8> = (0..side * side * 4).map(|i| (i % 251) as u8).collect();
    Rgba8::try_from_raw(side, side, Arc::from(pixels)).expect("a picture")
}

fn report() -> SvgReport {
    let mut report = SvgReport::default();
    report.has_text = true;
    report.ignored_external_images = 3;
    report.refused_pictures = 2;
    report
}

fn artifacts() -> Vec<InMemoryArtifact> {
    vec![
        InMemoryArtifact {
            relative_path: PathBuf::from("favicon.ico"),
            bytes: vec![1, 2, 3],
        },
        InMemoryArtifact {
            relative_path: PathBuf::from("mono").join("icon-32.png"),
            bytes: Vec::new(),
        },
    ]
}

fn ingested(kind: SourceKind, note: Option<FormatNote>) -> Ingested {
    Ingested {
        asset: SourceAsset {
            path: PathBuf::from(NAME),
            kind,
            raw: Arc::from(vec![9u8; 40]),
            intrinsic_size: Some((32, 48)),
        },
        note,
    }
}

fn everything() -> Reply {
    Reply::Done(Outcome {
        kind: SourceKind::Svg,
        ingested: Some(ingested(
            SourceKind::Svg,
            Some(FormatNote {
                named: SourceKind::Png,
                detected: SourceKind::Svg,
            }),
        )),
        analysis: Some(report()),
        preview: Some(Ok(Previews {
            tab_16: picture(16),
            icon_120: picture(120),
        })),
        conversion: Some(Ok(artifacts())),
    })
}

/// The body of an encoded answer.
fn body_of(reply: &Reply) -> Vec<u8> {
    reply.encode().expect("fits")[HEADER_LEN..].to_vec()
}

fn through(reply: &Reply) -> Result<Reply, Bad> {
    let framed = reply.encode()?;
    match read_frame(&mut framed.as_slice(), ANSWER_MAGIC, usize::MAX) {
        Frame::Body(body) => Reply::decode(&body, Path::new(NAME)),
        Frame::Nothing => Err(Bad::Truncated),
        Frame::Refused(bad) => Err(bad),
    }
}

fn same(back: &Reply, sent: &Reply) {
    assert_eq!(format!("{back:?}"), format!("{sent:?}"));
}

#[test]
fn an_answer_with_every_part_comes_back_equal() {
    let sent = everything();
    same(&through(&sent).expect("crosses"), &sent);
}

#[test]
fn a_raster_file_is_only_ingested() {
    let sent = Reply::Done(Outcome {
        kind: SourceKind::Webp,
        ingested: Some(ingested(SourceKind::Webp, None)),
        analysis: None,
        preview: None,
        conversion: None,
    });
    same(&through(&sent).expect("crosses"), &sent);
}

#[test]
fn an_answer_for_an_asset_carries_no_file() {
    let sent = Reply::Done(Outcome {
        kind: SourceKind::Svg,
        ingested: None,
        analysis: Some(report()),
        preview: None,
        conversion: None,
    });
    same(&through(&sent).expect("crosses"), &sent);
}

#[test]
fn each_part_keeps_its_own_failure() {
    let sent = Reply::Done(Outcome {
        kind: SourceKind::Svg,
        ingested: None,
        analysis: None,
        preview: Some(Err(AppError::rasterize("preview failed"))),
        conversion: Some(Err(AppError::manifest_invalid("name"))),
    });
    same(&through(&sent).expect("crosses"), &sent);
}

#[test]
fn a_failed_request_comes_back_as_the_same_error() {
    for error in [
        AppError::io("a.svg", "gone"),
        AppError::unsupported_file("a.bin"),
    ] {
        let sent = Reply::Failed(error);
        same(&through(&sent).expect("crosses"), &sent);
    }
}

#[test]
fn the_ingested_file_takes_the_path_of_the_request() {
    let framed = everything().encode().expect("fits");
    let Frame::Body(body) = read_frame(&mut framed.as_slice(), ANSWER_MAGIC, usize::MAX) else {
        panic!("a frame");
    };
    let Reply::Done(outcome) = Reply::decode(&body, Path::new("/elsewhere/other.svg")).expect("ok")
    else {
        panic!("done");
    };
    assert_eq!(
        outcome.ingested.expect("ingested").asset.path,
        Path::new("/elsewhere/other.svg")
    );
}

/// The fields of the report, by name. **When a field is added to `SvgReport` this fails: carry
/// the field in `answer.rs` (both ways), give `report()` a non-default value, and list it here.**
#[test]
fn every_field_of_the_report_is_carried() {
    let shown = format!("{:#?}", SvgReport::default());
    let mut found: Vec<&str> = shown
        .lines()
        .filter_map(|line| line.strip_prefix("    "))
        .filter_map(|rest| rest.split_once(": ").map(|(name, _)| name))
        .collect();
    found.sort_unstable();
    assert_eq!(
        found,
        ["has_text", "ignored_external_images", "refused_pictures"]
    );
    let Reply::Done(outcome) = through(&everything()).expect("crosses") else {
        panic!("done");
    };
    assert_eq!(outcome.analysis, Some(report()));
}

#[test]
fn an_answer_cut_anywhere_is_refused_and_never_panics() {
    let body = body_of(&everything());
    for cut in 0..body.len() {
        assert!(
            Reply::decode(&body[..cut], Path::new(NAME)).is_err(),
            "cut at {cut}"
        );
    }
}

#[test]
fn bytes_after_the_last_field_are_refused() {
    let mut body = body_of(&everything());
    body.push(0);
    assert_eq!(
        Reply::decode(&body, Path::new(NAME)).err(),
        Some(Bad::Trailing)
    );
}

#[test]
fn a_tag_that_names_nothing_is_refused() {
    assert_eq!(Reply::decode(&[2], Path::new(NAME)).err(), Some(Bad::Tag));
    // A part tagged 3.
    let sent = Reply::Done(Outcome {
        kind: SourceKind::Svg,
        ingested: None,
        analysis: None,
        preview: None,
        conversion: None,
    });
    let mut body = body_of(&sent);
    let preview_tag = body.len() - 2;
    body[preview_tag] = 3;
    assert_eq!(Reply::decode(&body, Path::new(NAME)).err(), Some(Bad::Tag));
}

fn with_previews(tab: Rgba8, icon: Rgba8) -> Reply {
    Reply::Done(Outcome {
        kind: SourceKind::Svg,
        ingested: None,
        analysis: None,
        preview: Some(Ok(Previews {
            tab_16: tab,
            icon_120: icon,
        })),
        conversion: None,
    })
}

#[test]
fn a_picture_that_does_not_fit_is_refused() {
    // Sides: zero, over the maximum, and a pixel buffer shorter than the sides say.
    let tab_at = |reply: &Reply| body_of(reply);
    let sent = with_previews(picture(16), picture(16));
    let base = tab_at(&sent);
    // Layout: tag 1, kind, no file, no report, preview tag 1, then width and height.
    let width_at = 5;
    for (width, bad) in [(0u32, Bad::Picture), (MAX_IMAGE_SIDE + 1, Bad::Picture)] {
        let mut body = base.clone();
        body[width_at..width_at + 4].copy_from_slice(&width.to_le_bytes());
        assert_eq!(
            Reply::decode(&body, Path::new(NAME)).err(),
            Some(bad),
            "width {width}"
        );
    }
    // 17 wide, 16 high, but 16 x 16 x 4 bytes follow: the rest is then not a body.
    let mut body = base.clone();
    body[width_at..width_at + 4].copy_from_slice(&17u32.to_le_bytes());
    assert!(Reply::decode(&body, Path::new(NAME)).is_err());
}

#[test]
fn more_files_than_the_maximum_are_refused_both_ways() {
    let many = |n: usize| {
        Reply::Done(Outcome {
            kind: SourceKind::Svg,
            ingested: None,
            analysis: None,
            preview: None,
            conversion: Some(Ok((0..n)
                .map(|i| InMemoryArtifact {
                    relative_path: PathBuf::from(format!("{i}.png")),
                    bytes: Vec::new(),
                })
                .collect())),
        })
    };
    assert!(many(MAX_ARTIFACTS).encode().is_ok());
    assert_eq!(many(MAX_ARTIFACTS + 1).encode().err(), Some(Bad::Count));
    // The reader: a count that lies.
    let mut body = body_of(&many(1));
    let count_at = body.len() - (4 + 5 + 4) - 4;
    body[count_at..count_at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(
        Reply::decode(&body, Path::new(NAME)).err(),
        Some(Bad::Count)
    );
}

#[test]
fn a_file_name_over_its_maximum_is_refused() {
    let sent = Reply::Done(Outcome {
        kind: SourceKind::Svg,
        ingested: None,
        analysis: None,
        preview: None,
        conversion: Some(Ok(vec![InMemoryArtifact {
            relative_path: PathBuf::from("n".repeat(257)),
            bytes: Vec::new(),
        }])),
    });
    assert_eq!(sent.encode().err(), Some(Bad::TooLong));
}

#[test]
fn an_answer_that_is_too_large_to_frame_is_not_framed() {
    // More bytes than the answer maximum cannot be framed; the worker then says nothing.
    let mut put = Put::default();
    assert!(put.bytes(&[0; 4], 3).is_err());
}
