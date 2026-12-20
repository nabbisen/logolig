//! What the program asks of a worker (RFC 046, job S1).
//!
//! A request is **where the bytes are** and **what to do with them**. The worker decides what the
//! bytes are (`ingest_noted`), so the application never decides what an SVG is: the first thing a
//! worker does is the library's own ingestion, and for a raster file that is all it does.
//!
//! Body: `source tag` (0: a path, 1: an asset), the path as bytes, for an asset the raw bytes;
//! then the work: a byte of flags (bit 0 analysis, 1 previews, 2 conversion; other bits refused),
//! the algorithm if previews, the plan if conversion.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use logolig_core::{ExportPlan, ResizeAlgorithm};

use super::plan_codec::{put_algorithm, put_plan, take_algorithm, take_plan};
use super::wire::{Bad, MAX_RAW_REQUEST, MAX_REQUEST, MAX_TEXT, Put, REQUEST_MAGIC, Take, frame};

/// Where the bytes are.
#[derive(Debug, Clone)]
pub enum Source {
    /// A file: the worker reads it, with the library's checks.
    Path(PathBuf),
    /// Bytes the application already holds (a rebuild of the previews): the worker runs the
    /// library's checks on them as it would on a file read. `path` is only their name.
    Asset { path: PathBuf, raw: Arc<[u8]> },
}

/// What to do once the bytes are known to be an SVG. A raster file is only ingested.
#[derive(Debug, Clone, Default)]
pub struct Work {
    /// The report of the parts that are not shown (RFC 015).
    pub analyse: bool,
    /// The two previews, with this algorithm.
    pub preview: Option<ResizeAlgorithm>,
    /// The conversion, with this plan.
    pub convert: Option<ExportPlan>,
}

#[derive(Debug, Clone)]
pub struct Request {
    pub source: Source,
    pub work: Work,
}

const ANALYSE: u8 = 1;
const PREVIEW: u8 = 2;
const CONVERT: u8 = 4;

#[cfg(unix)]
fn path_bytes(path: &Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    path.as_os_str().as_bytes().to_vec()
}

#[cfg(unix)]
fn path_from(bytes: &[u8]) -> Result<PathBuf, Bad> {
    use std::os::unix::ffi::OsStrExt;
    Ok(PathBuf::from(std::ffi::OsStr::from_bytes(bytes)))
}

/// Windows paths are sequences of 16-bit units that need not be valid UTF-16: they cross as the
/// units, two bytes each, so a file name the system accepts is never refused here.
#[cfg(windows)]
fn path_bytes(path: &Path) -> Vec<u8> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str()
        .encode_wide()
        .flat_map(u16::to_le_bytes)
        .collect()
}

#[cfg(windows)]
fn path_from(bytes: &[u8]) -> Result<PathBuf, Bad> {
    use std::os::windows::ffi::OsStringExt;
    if bytes.len() % 2 != 0 {
        return Err(Bad::Text);
    }
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    Ok(PathBuf::from(std::ffi::OsString::from_wide(&units)))
}

pub fn put_path(out: &mut Put, path: &Path) -> Result<(), Bad> {
    out.bytes(&path_bytes(path), MAX_TEXT)
}

pub fn take_path(from: &mut Take) -> Result<PathBuf, Bad> {
    path_from(from.bytes(MAX_TEXT)?)
}

impl Request {
    /// The request as a frame. Refused when it does not fit (a path or a text too long, an SVG
    /// over the library's limit): such a request is never sent.
    pub fn encode(&self) -> Result<Vec<u8>, Bad> {
        let mut out = Put::default();
        match &self.source {
            Source::Path(path) => {
                out.u8(0);
                put_path(&mut out, path)?;
            }
            Source::Asset { path, raw } => {
                out.u8(1);
                put_path(&mut out, path)?;
                out.bytes(raw, MAX_RAW_REQUEST)?;
            }
        }
        let work = &self.work;
        out.u8(if work.analyse { ANALYSE } else { 0 }
            | if work.preview.is_some() { PREVIEW } else { 0 }
            | if work.convert.is_some() { CONVERT } else { 0 });
        if let Some(algorithm) = work.preview {
            put_algorithm(&mut out, algorithm);
        }
        if let Some(plan) = &work.convert {
            put_plan(&mut out, plan)?;
        }
        frame(REQUEST_MAGIC, &out.0, MAX_REQUEST)
    }

    /// The request in a frame's body.
    pub fn decode(body: &[u8]) -> Result<Self, Bad> {
        let mut from = Take::new(body);
        let source = match from.u8()? {
            0 => Source::Path(take_path(&mut from)?),
            1 => Source::Asset {
                path: take_path(&mut from)?,
                raw: Arc::from(from.bytes(MAX_RAW_REQUEST)?),
            },
            _ => return Err(Bad::Tag),
        };
        let flags = from.u8()?;
        if flags & !(ANALYSE | PREVIEW | CONVERT) != 0 {
            return Err(Bad::Tag);
        }
        let work = Work {
            analyse: flags & ANALYSE != 0,
            preview: if flags & PREVIEW != 0 {
                Some(take_algorithm(&mut from)?)
            } else {
                None
            },
            convert: if flags & CONVERT != 0 {
                Some(take_plan(&mut from)?)
            } else {
                None
            },
        };
        from.done()?;
        Ok(Self { source, work })
    }
}
