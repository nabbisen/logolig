//! `AppError` across the pipe (RFC 046, job S1).
//!
//! Every variant crosses and is rebuilt as **the same variant**, so a message keeps its key and its
//! arguments and the user still reads it in their language. The encoder has no wildcard: a variant
//! added to `AppError` does not compile here until it is carried, and `tests/errors.rs` fails until
//! it is listed there too.

use std::sync::Mutex;

use logolig_core::AppError;

use super::wire::{Bad, MAX_TEXT, Put, Take};

/// The most distinct names of the two `&'static str` fields (`ManifestInvalid::field`,
/// `NotImplemented::feature`) that one program run will rebuild.
const MAX_NAMES: usize = 32;

/// A text that has to become a `&'static str`: the names are the program's own, a handful for the
/// whole run, so each is kept once in `seen`. Past `max` distinct names a new one is refused.
pub fn intern(
    seen: &Mutex<Vec<&'static str>>,
    max: usize,
    text: String,
) -> Result<&'static str, Bad> {
    let mut seen = seen.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(known) = seen.iter().find(|known| **known == text) {
        return Ok(known);
    }
    if seen.len() >= max {
        return Err(Bad::Count);
    }
    let kept: &'static str = Box::leak(text.into_boxed_str());
    seen.push(kept);
    Ok(kept)
}

fn static_name(text: String) -> Result<&'static str, Bad> {
    static SEEN: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    intern(&SEEN, MAX_NAMES, text)
}

pub fn put_error(out: &mut Put, error: &AppError) -> Result<(), Bad> {
    match error {
        AppError::UnsupportedFile { path } => {
            out.u8(0);
            out.text(path, MAX_TEXT)
        }
        AppError::Io { path, cause } => {
            out.u8(1);
            out.text(path, MAX_TEXT)?;
            out.text(cause, MAX_TEXT)
        }
        AppError::InputTooLarge { path, limit } => {
            out.u8(2);
            out.text(path, MAX_TEXT)?;
            out.u64(*limit);
            Ok(())
        }
        AppError::ImageTooLarge { path, pixels } => {
            out.u8(3);
            out.text(path, MAX_TEXT)?;
            out.u64(*pixels);
            Ok(())
        }
        AppError::Decode { detail } => {
            out.u8(4);
            out.text(detail, MAX_TEXT)
        }
        AppError::Rasterize { detail } => {
            out.u8(5);
            out.text(detail, MAX_TEXT)
        }
        AppError::Resize { detail } => {
            out.u8(6);
            out.text(detail, MAX_TEXT)
        }
        AppError::Export { detail } => {
            out.u8(7);
            out.text(detail, MAX_TEXT)
        }
        AppError::ManifestInvalid { field } => {
            out.u8(8);
            out.text(field, MAX_TEXT)
        }
        AppError::NotImplemented { feature } => {
            out.u8(9);
            out.text(feature, MAX_TEXT)
        }
    }
}

pub fn take_error(from: &mut Take) -> Result<AppError, Bad> {
    Ok(match from.u8()? {
        0 => AppError::UnsupportedFile {
            path: from.text(MAX_TEXT)?,
        },
        1 => AppError::Io {
            path: from.text(MAX_TEXT)?,
            cause: from.text(MAX_TEXT)?,
        },
        2 => AppError::InputTooLarge {
            path: from.text(MAX_TEXT)?,
            limit: from.u64()?,
        },
        3 => AppError::ImageTooLarge {
            path: from.text(MAX_TEXT)?,
            pixels: from.u64()?,
        },
        4 => AppError::Decode {
            detail: from.text(MAX_TEXT)?,
        },
        5 => AppError::Rasterize {
            detail: from.text(MAX_TEXT)?,
        },
        6 => AppError::Resize {
            detail: from.text(MAX_TEXT)?,
        },
        7 => AppError::Export {
            detail: from.text(MAX_TEXT)?,
        },
        8 => AppError::ManifestInvalid {
            field: static_name(from.text(MAX_TEXT)?)?,
        },
        9 => AppError::NotImplemented {
            feature: static_name(from.text(MAX_TEXT)?)?,
        },
        _ => return Err(Bad::Tag),
    })
}
