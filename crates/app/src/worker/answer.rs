//! What a worker says back (RFC 046, job S1).
//!
//! Body: a tag (0: the work failed as a whole, with the `AppError`; 1: the work was done). A done
//! answer is the kind of source the worker found, the ingested file when the request named a path
//! (its raw bytes, the size the header declares, the note about a name that contradicts the
//! content), and then, for each part asked for, its own result: absent, done, or its own
//! `AppError` (a preview that fails does not take the conversion with it, as before).

use std::path::Path;
use std::sync::Arc;

use logolig_core::{
    AppError, FormatNote, InMemoryArtifact, Ingested, Rgba8, SourceAsset, SourceKind, SvgReport,
};

use super::error_codec::{put_error, take_error};
use super::wire::{
    ANSWER_MAGIC, Bad, MAX_ANSWER, MAX_ARTIFACTS, MAX_IMAGE_SIDE, MAX_NAME, MAX_RAW_ANSWER, Put,
    Take, frame,
};

/// The two previews of the Home screen.
#[derive(Debug, Clone)]
pub struct Previews {
    pub tab_16: Rgba8,
    pub icon_120: Rgba8,
}

/// What a worker did with a request.
#[derive(Debug, Clone)]
pub struct Outcome {
    /// What the worker found the bytes to be.
    pub kind: SourceKind,
    /// The file as ingested; present when the request named a path.
    pub ingested: Option<Ingested>,
    /// Present when the analysis was asked for and the source is an SVG.
    pub analysis: Option<SvgReport>,
    /// Present when the previews were asked for and the source is an SVG.
    pub preview: Option<Result<Previews, AppError>>,
    /// Present when the conversion was asked for and the source is an SVG.
    pub conversion: Option<Result<Vec<InMemoryArtifact>, AppError>>,
}

/// The whole answer of a worker.
#[derive(Debug, Clone)]
pub enum Reply {
    /// The bytes could not even be ingested.
    Failed(AppError),
    Done(Outcome),
}

/// The tag of a kind. Exhaustive: a new kind does not compile until it is given one.
fn kind_tag(kind: SourceKind) -> u8 {
    match kind {
        SourceKind::Png => 0,
        SourceKind::Svg => 1,
        SourceKind::Webp => 2,
        SourceKind::Jpeg => 3,
    }
}

const KINDS: [SourceKind; 4] = [
    SourceKind::Png,
    SourceKind::Svg,
    SourceKind::Webp,
    SourceKind::Jpeg,
];

fn take_kind(from: &mut Take) -> Result<SourceKind, Bad> {
    KINDS.get(usize::from(from.u8()?)).copied().ok_or(Bad::Tag)
}

fn put_picture(out: &mut Put, picture: &Rgba8) {
    out.u32(picture.width);
    out.u32(picture.height);
    out.0.extend_from_slice(&picture.pixels);
}

fn take_picture(from: &mut Take) -> Result<Rgba8, Bad> {
    let (width, height) = (from.u32()?, from.u32()?);
    if width == 0 || height == 0 || width > MAX_IMAGE_SIDE || height > MAX_IMAGE_SIDE {
        return Err(Bad::Picture);
    }
    let pixels = from.take_exact(width as usize * height as usize * 4)?;
    Rgba8::try_from_raw(width, height, Arc::from(pixels)).ok_or(Bad::Picture)
}

fn put_ingested(out: &mut Put, ingested: &Ingested) -> Result<(), Bad> {
    let asset = &ingested.asset;
    out.u8(kind_tag(asset.kind));
    out.bytes(&asset.raw, MAX_RAW_ANSWER)?;
    out.flag(asset.intrinsic_size.is_some());
    if let Some((width, height)) = asset.intrinsic_size {
        out.u32(width);
        out.u32(height);
    }
    out.flag(ingested.note.is_some());
    if let Some(note) = ingested.note {
        out.u8(kind_tag(note.named));
        out.u8(kind_tag(note.detected));
    }
    Ok(())
}

/// `path` is the name the request gave the file; the answer does not repeat it.
fn take_ingested(from: &mut Take, path: &Path) -> Result<Ingested, Bad> {
    let kind = take_kind(from)?;
    let raw: Arc<[u8]> = Arc::from(from.bytes(MAX_RAW_ANSWER)?);
    let intrinsic_size = if from.flag()? {
        Some((from.u32()?, from.u32()?))
    } else {
        None
    };
    let note = if from.flag()? {
        Some(FormatNote {
            named: take_kind(from)?,
            detected: take_kind(from)?,
        })
    } else {
        None
    };
    Ok(Ingested {
        asset: SourceAsset {
            path: path.to_path_buf(),
            kind,
            raw,
            intrinsic_size,
        },
        note,
    })
}

/// A part's result: 0 absent, 1 done, 2 failed.
fn put_part<T>(
    out: &mut Put,
    part: &Option<Result<T, AppError>>,
    put: impl FnOnce(&mut Put, &T) -> Result<(), Bad>,
) -> Result<(), Bad> {
    match part {
        None => out.u8(0),
        Some(Ok(done)) => {
            out.u8(1);
            put(out, done)?;
        }
        Some(Err(error)) => {
            out.u8(2);
            put_error(out, error)?;
        }
    }
    Ok(())
}

fn take_part<T>(
    from: &mut Take,
    take: impl FnOnce(&mut Take) -> Result<T, Bad>,
) -> Result<Option<Result<T, AppError>>, Bad> {
    Ok(match from.u8()? {
        0 => None,
        1 => Some(Ok(take(from)?)),
        2 => Some(Err(take_error(from)?)),
        _ => return Err(Bad::Tag),
    })
}

fn put_artifacts(out: &mut Put, artifacts: &Vec<InMemoryArtifact>) -> Result<(), Bad> {
    if artifacts.len() > MAX_ARTIFACTS {
        return Err(Bad::Count);
    }
    out.count(artifacts.len())?;
    for artifact in artifacts {
        out.text(&artifact.relative_path.to_string_lossy(), MAX_NAME)?;
        out.bytes(&artifact.bytes, MAX_ANSWER)?;
    }
    Ok(())
}

fn take_artifacts(from: &mut Take) -> Result<Vec<InMemoryArtifact>, Bad> {
    let n = from.count(MAX_ARTIFACTS)?;
    let mut artifacts = Vec::new();
    for _ in 0..n {
        artifacts.push(InMemoryArtifact {
            relative_path: from.text(MAX_NAME)?.into(),
            bytes: from.bytes(MAX_ANSWER)?.to_vec(),
        });
    }
    Ok(artifacts)
}

impl Reply {
    /// The answer as a frame. Refused when it does not fit (the worker then says nothing and
    /// the parent reports a worker that died).
    pub fn encode(&self) -> Result<Vec<u8>, Bad> {
        let mut out = Put::default();
        match self {
            Reply::Failed(error) => {
                out.u8(0);
                put_error(&mut out, error)?;
            }
            Reply::Done(outcome) => {
                out.u8(1);
                out.u8(kind_tag(outcome.kind));
                out.flag(outcome.ingested.is_some());
                if let Some(ingested) = &outcome.ingested {
                    put_ingested(&mut out, ingested)?;
                }
                out.flag(outcome.analysis.is_some());
                if let Some(report) = &outcome.analysis {
                    out.flag(report.has_text);
                    out.u64(report.ignored_external_images as u64);
                    out.u64(report.refused_pictures as u64);
                }
                put_part(&mut out, &outcome.preview, |out, previews| {
                    put_picture(out, &previews.tab_16);
                    put_picture(out, &previews.icon_120);
                    Ok(())
                })?;
                put_part(&mut out, &outcome.conversion, put_artifacts)?;
            }
        }
        frame(ANSWER_MAGIC, &out.0, MAX_ANSWER)
    }

    /// The answer in a frame's body. `path` is the name of the file the request named (it gives
    /// the ingested file its path; for an asset it is not used).
    pub fn decode(body: &[u8], path: &Path) -> Result<Self, Bad> {
        let mut from = Take::new(body);
        let reply = match from.u8()? {
            0 => Reply::Failed(take_error(&mut from)?),
            1 => {
                let kind = take_kind(&mut from)?;
                let ingested = if from.flag()? {
                    Some(take_ingested(&mut from, path)?)
                } else {
                    None
                };
                let analysis = if from.flag()? {
                    // `SvgReport` is `#[non_exhaustive]`: built on its default, field by field.
                    let mut report = SvgReport::default();
                    report.has_text = from.flag()?;
                    report.ignored_external_images =
                        usize::try_from(from.u64()?).map_err(|_| Bad::Count)?;
                    report.refused_pictures =
                        usize::try_from(from.u64()?).map_err(|_| Bad::Count)?;
                    Some(report)
                } else {
                    None
                };
                let preview = take_part(&mut from, |from| {
                    Ok(Previews {
                        tab_16: take_picture(from)?,
                        icon_120: take_picture(from)?,
                    })
                })?;
                let conversion = take_part(&mut from, take_artifacts)?;
                Reply::Done(Outcome {
                    kind,
                    ingested,
                    analysis,
                    preview,
                    conversion,
                })
            }
            _ => return Err(Bad::Tag),
        };
        from.done()?;
        Ok(reply)
    }
}
