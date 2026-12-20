//! The framed format between the program and its worker (RFC 046, job S1).
//!
//! Hand-written, no dependency. Both directions use the same **frame**:
//!
//! ```text
//! magic (4 bytes) | length (u32, little endian) | body (length bytes)
//! ```
//!
//! The request's magic is `LGWQ`, the answer's `LGWA`. A reader checks the magic and the length
//! **before** it reads or allocates the body: a length over the maximum of that direction is
//! refused unread. Inside a body every number is little endian, every text is a `u32` length and
//! UTF-8 bytes, every list is a `u32` count and the items, a flag is one byte (0 or 1), a choice
//! is one tag byte; each text and each count has its own maximum below, and a body that is not
//! used up exactly is refused. Anything that does not fit is a [`Bad`] and ends the request as a
//! bad answer; nothing is guessed or repaired.

use std::io::Read;

use logolig_core::services::ingest::{MAX_INPUT_BYTES, MAX_SVG_BYTES};

/// The first four bytes of a request frame (`LGWQ`).
pub const REQUEST_MAGIC: [u8; 4] = [0x4C, 0x47, 0x57, 0x51];
/// The first four bytes of an answer frame (`LGWA`).
pub const ANSWER_MAGIC: [u8; 4] = [0x4C, 0x47, 0x57, 0x41];
/// Magic and length.
pub const HEADER_LEN: usize = 8;

/// The largest request body: an SVG (the library's own limit) and the settings around it.
pub const MAX_REQUEST: usize = MAX_SVG_BYTES as usize + 256 * 1024;
/// The largest answer body: the largest file the library reads (a raster file comes back whole)
/// and the room for the pictures and files made from an SVG.
pub const MAX_ANSWER: usize = 256 * 1024 * 1024;
/// The largest raw file in a body: an SVG in a request, any file in an answer.
pub const MAX_RAW_REQUEST: usize = MAX_SVG_BYTES as usize;
pub const MAX_RAW_ANSWER: usize = MAX_INPUT_BYTES as usize;
/// The longest text (a path, an error's detail, a manifest field), in bytes.
pub const MAX_TEXT: usize = 4096;
/// The longest relative path of a produced file, in bytes.
pub const MAX_NAME: usize = 256;
/// The most sizes in a list of sizes (the plan allows 16 to 1024 and the exporter drops doubles).
pub const MAX_SIZES: usize = 4096;
/// The most files one conversion can return.
pub const MAX_ARTIFACTS: usize = 2048;
/// The longest side of a picture in an answer (the previews are 16 and 120 px).
pub const MAX_IMAGE_SIDE: u32 = 1024;

/// Why a frame or a body was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bad {
    /// The bytes end before the frame or the field does.
    Truncated,
    /// A length over its maximum.
    TooLong,
    /// A frame that does not begin with the magic of its direction.
    Magic,
    /// A tag byte that names nothing.
    Tag,
    /// A text that is not UTF-8.
    Text,
    /// A flag that is neither 0 nor 1.
    Flag,
    /// A count over its maximum.
    Count,
    /// A picture whose size is zero, over the maximum, or does not match its bytes.
    Picture,
    /// Bytes left in a body after its last field.
    Trailing,
}

/// Builds a body.
#[derive(Default)]
pub struct Put(pub Vec<u8>);

impl Put {
    pub fn u8(&mut self, value: u8) {
        self.0.push(value);
    }

    pub fn flag(&mut self, value: bool) {
        self.0.push(u8::from(value));
    }

    pub fn u32(&mut self, value: u32) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }

    pub fn u64(&mut self, value: u64) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }

    /// A count or a length; it must fit a `u32`.
    pub fn count(&mut self, value: usize) -> Result<(), Bad> {
        self.u32(u32::try_from(value).map_err(|_| Bad::TooLong)?);
        Ok(())
    }

    /// Bytes with their length, refused when over `max`.
    pub fn bytes(&mut self, bytes: &[u8], max: usize) -> Result<(), Bad> {
        if bytes.len() > max {
            return Err(Bad::TooLong);
        }
        self.count(bytes.len())?;
        self.0.extend_from_slice(bytes);
        Ok(())
    }

    pub fn text(&mut self, text: &str, max: usize) -> Result<(), Bad> {
        self.bytes(text.as_bytes(), max)
    }
}

/// Reads a body, refusing whatever does not fit.
pub struct Take<'a>(&'a [u8]);

impl<'a> Take<'a> {
    pub fn new(body: &'a [u8]) -> Self {
        Self(body)
    }

    /// The next `n` bytes, refused when the body has fewer.
    pub fn take_exact(&mut self, n: usize) -> Result<&'a [u8], Bad> {
        if n > self.0.len() {
            return Err(Bad::Truncated);
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(head)
    }

    pub fn u8(&mut self) -> Result<u8, Bad> {
        Ok(self.take_exact(1)?[0])
    }

    pub fn flag(&mut self) -> Result<bool, Bad> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Bad::Flag),
        }
    }

    pub fn u32(&mut self) -> Result<u32, Bad> {
        let b = self.take_exact(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn u64(&mut self) -> Result<u64, Bad> {
        let b = self.take_exact(8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    /// A count that must not pass `max`.
    pub fn count(&mut self, max: usize) -> Result<usize, Bad> {
        let n = self.u32()? as usize;
        if n > max {
            return Err(Bad::Count);
        }
        Ok(n)
    }

    pub fn bytes(&mut self, max: usize) -> Result<&'a [u8], Bad> {
        let n = self.u32()? as usize;
        if n > max {
            return Err(Bad::TooLong);
        }
        self.take_exact(n)
    }

    pub fn text(&mut self, max: usize) -> Result<String, Bad> {
        String::from_utf8(self.bytes(max)?.to_vec()).map_err(|_| Bad::Text)
    }

    /// The body must be used up.
    pub fn done(&self) -> Result<(), Bad> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(Bad::Trailing)
        }
    }
}

/// A body in its frame. The body must be within `max`.
pub fn frame(magic: [u8; 4], body: &[u8], max: usize) -> Result<Vec<u8>, Bad> {
    if body.len() > max {
        return Err(Bad::TooLong);
    }
    let mut out = Vec::with_capacity(HEADER_LEN + body.len());
    out.extend_from_slice(&magic);
    out.extend_from_slice(
        &u32::try_from(body.len())
            .map_err(|_| Bad::TooLong)?
            .to_le_bytes(),
    );
    out.extend_from_slice(body);
    Ok(out)
}

/// What reading a frame gave.
#[derive(Debug, PartialEq, Eq)]
pub enum Frame {
    /// The whole body.
    Body(Vec<u8>),
    /// The input ended before the first byte: nothing was said.
    Nothing,
    /// Something was said and does not fit.
    Refused(Bad),
}

/// Reads one frame. The length is judged before the body is read, and the body is never allocated
/// ahead of the bytes that arrive, so a length that lies costs nothing.
pub fn read_frame(input: &mut impl Read, magic: [u8; 4], max: usize) -> Frame {
    let mut header = [0u8; HEADER_LEN];
    let mut got = 0;
    while got < HEADER_LEN {
        match input.read(&mut header[got..]) {
            Ok(0) => {
                return if got == 0 {
                    Frame::Nothing
                } else {
                    Frame::Refused(Bad::Truncated)
                };
            }
            Ok(n) => got += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return Frame::Refused(Bad::Truncated),
        }
    }
    if header[..4] != magic {
        return Frame::Refused(Bad::Magic);
    }
    let length = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
    if length > max {
        return Frame::Refused(Bad::TooLong);
    }
    let mut body = Vec::new();
    match input.take(length as u64).read_to_end(&mut body) {
        Ok(_) if body.len() == length => Frame::Body(body),
        _ => Frame::Refused(Bad::Truncated),
    }
}
