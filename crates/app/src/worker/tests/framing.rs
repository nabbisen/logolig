//! What the format refuses: a length over its maximum (unread), a wrong magic, a short frame,
//! a text, a count or a picture that does not fit, a request that does not fit.

use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Arc;

use crate::worker::request::{Request, Source, Work};
use crate::worker::serve::read_request;
use crate::worker::wire::{
    ANSWER_MAGIC, Bad, Frame, HEADER_LEN, MAX_RAW_REQUEST, MAX_REQUEST, MAX_TEXT, Put,
    REQUEST_MAGIC, Take, frame, read_frame,
};

use super::support::{full_plan, plain_request, svg_request};

fn header(magic: [u8; 4], length: u32) -> Vec<u8> {
    let mut bytes = magic.to_vec();
    bytes.extend_from_slice(&length.to_le_bytes());
    bytes
}

#[test]
fn a_frame_comes_back_whole() {
    let framed = frame(ANSWER_MAGIC, b"abc", 16).expect("fits");
    assert_eq!(framed.len(), HEADER_LEN + 3);
    assert_eq!(
        read_frame(&mut Cursor::new(framed), ANSWER_MAGIC, 16),
        Frame::Body(b"abc".to_vec())
    );
}

#[test]
fn a_length_over_the_maximum_is_refused_before_the_body_is_read() {
    // The header says 17 and the maximum is 16; a body follows. Refused at the header: the
    // reader's position shows that not a byte of the body was taken.
    let mut bytes = header(ANSWER_MAGIC, 17);
    bytes.extend_from_slice(&[0; 17]);
    let mut input = Cursor::new(bytes);
    assert_eq!(
        read_frame(&mut input, ANSWER_MAGIC, 16),
        Frame::Refused(Bad::TooLong)
    );
    assert_eq!(input.position(), HEADER_LEN as u64);
}

#[test]
fn a_length_of_four_gigabytes_costs_nothing() {
    let mut input = Cursor::new(header(ANSWER_MAGIC, u32::MAX));
    assert_eq!(
        read_frame(&mut input, ANSWER_MAGIC, 1024),
        Frame::Refused(Bad::TooLong)
    );
}

#[test]
fn a_body_over_the_maximum_is_not_framed() {
    assert_eq!(frame(ANSWER_MAGIC, &[0; 17], 16).err(), Some(Bad::TooLong));
}

#[test]
fn a_frame_of_the_other_direction_is_refused() {
    let framed = frame(REQUEST_MAGIC, b"abc", 16).expect("fits");
    assert_eq!(
        read_frame(&mut Cursor::new(framed), ANSWER_MAGIC, 16),
        Frame::Refused(Bad::Magic)
    );
}

#[test]
fn a_short_frame_is_truncated_and_silence_is_nothing() {
    assert_eq!(
        read_frame(&mut Cursor::new(Vec::new()), ANSWER_MAGIC, 16),
        Frame::Nothing
    );
    let framed = frame(ANSWER_MAGIC, b"abcdef", 16).expect("fits");
    for cut in 1..framed.len() {
        assert_eq!(
            read_frame(&mut Cursor::new(framed[..cut].to_vec()), ANSWER_MAGIC, 16),
            Frame::Refused(Bad::Truncated),
            "cut at {cut}"
        );
    }
}

#[test]
fn a_text_a_count_a_flag_and_bytes_that_do_not_fit_are_refused() {
    let mut put = Put::default();
    assert_eq!(put.text("abcd", 3), Err(Bad::TooLong));

    let mut put = Put::default();
    put.u32(1000);
    assert_eq!(Take::new(&put.0).count(999), Err(Bad::Count));

    assert_eq!(Take::new(&[2]).flag(), Err(Bad::Flag));

    let mut put = Put::default();
    put.u32(2);
    put.0.extend_from_slice(&[0xFF, 0xFE]);
    assert_eq!(Take::new(&put.0).text(16), Err(Bad::Text));

    let mut put = Put::default();
    put.u32(4);
    put.0.extend_from_slice(b"abc");
    assert_eq!(Take::new(&put.0).bytes(16).err(), Some(Bad::Truncated));

    assert_eq!(Take::new(&[1, 2]).done(), Err(Bad::Trailing));
}

#[test]
fn a_request_comes_back_with_its_source_and_its_work() {
    for request in [svg_request(), plain_request()] {
        let framed = request.encode().expect("fits");
        let back = read_request(&mut Cursor::new(framed)).expect("a request");
        assert_eq!(format!("{back:?}"), format!("{request:?}"));
    }
    let by_path = Request {
        source: Source::Path(PathBuf::from("/some/dir/logo.svg")),
        work: Work {
            analyse: true,
            preview: None,
            convert: Some(full_plan()),
        },
    };
    let back = read_request(&mut Cursor::new(by_path.encode().expect("fits"))).expect("request");
    assert_eq!(format!("{back:?}"), format!("{by_path:?}"));
}

#[cfg(unix)]
#[test]
fn a_path_that_is_not_utf8_crosses_as_it_is() {
    use std::os::unix::ffi::OsStrExt;
    let path = PathBuf::from(std::ffi::OsStr::from_bytes(b"/tmp/caf\xE9.svg"));
    let request = Request {
        source: Source::Path(path.clone()),
        work: Work::default(),
    };
    let back = read_request(&mut Cursor::new(request.encode().expect("fits"))).expect("request");
    assert!(matches!(back.source, Source::Path(p) if p == path));
}

#[test]
fn a_request_that_does_not_fit_is_never_sent() {
    let long_path = Request {
        source: Source::Path(PathBuf::from("a".repeat(MAX_TEXT + 1))),
        work: Work::default(),
    };
    assert_eq!(long_path.encode().err(), Some(Bad::TooLong));
    let big_svg = Request {
        source: Source::Asset {
            path: PathBuf::from("logo.svg"),
            raw: Arc::from(vec![b' '; MAX_RAW_REQUEST + 1]),
        },
        work: Work::default(),
    };
    assert_eq!(big_svg.encode().err(), Some(Bad::TooLong));
}

#[test]
fn a_request_that_arrives_wrong_is_refused() {
    let good = plain_request().encode().expect("fits");
    // A length over the request maximum.
    let mut long = good.clone();
    long[4..8].copy_from_slice(&u32::try_from(MAX_REQUEST + 1).expect("fits").to_le_bytes());
    assert_eq!(
        read_request(&mut Cursor::new(long)).err(),
        Some(Bad::TooLong)
    );
    // Cut anywhere.
    for cut in 0..good.len() {
        assert!(
            read_request(&mut Cursor::new(good[..cut].to_vec())).is_err(),
            "cut at {cut}"
        );
    }
    // An answer is not a request.
    let mut answer = good.clone();
    answer[..4].copy_from_slice(&ANSWER_MAGIC);
    assert_eq!(
        read_request(&mut Cursor::new(answer)).err(),
        Some(Bad::Magic)
    );
}

#[test]
fn a_request_body_with_an_unknown_tag_or_trailing_bytes_is_refused() {
    let body_of = |request: &Request| request.encode().expect("fits")[HEADER_LEN..].to_vec();
    // Source tag 7.
    let mut body = body_of(&plain_request());
    body[0] = 7;
    assert_eq!(Request::decode(&body).err(), Some(Bad::Tag));
    // A flag bit that names no work: the byte after the source.
    let mut body = body_of(&Request {
        source: Source::Path(PathBuf::from("x")),
        work: Work::default(),
    });
    let work_at = body.len() - 1;
    body[work_at] = 8;
    assert_eq!(Request::decode(&body).err(), Some(Bad::Tag));
    // Something after the last field.
    let mut body = body_of(&svg_request());
    body.push(0);
    assert_eq!(Request::decode(&body).err(), Some(Bad::Trailing));
}
