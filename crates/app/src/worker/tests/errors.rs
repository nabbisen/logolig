//! Every `AppError` crosses and is rebuilt as the same variant, with its key and arguments.

use std::sync::Mutex;

use logolig_core::AppError;

use crate::worker::error_codec::{intern, put_error, take_error};
use crate::worker::wire::{Bad, MAX_TEXT, Put, Take};

/// One of each variant. **The `match` in `which` has no wildcard: a variant added to `AppError`
/// does not compile here until it is listed (and the codec carries it).**
fn all_errors() -> Vec<AppError> {
    vec![
        AppError::unsupported_file("a.bin"),
        AppError::io("a.svg", "permission denied"),
        AppError::input_too_large("a.svg", 8 * 1024 * 1024),
        AppError::image_too_large("a.png", 123_456_789),
        AppError::decode("bad header"),
        AppError::rasterize("bad path"),
        AppError::resize("zero size"),
        AppError::export("no room"),
        AppError::manifest_invalid("theme_color"),
        AppError::not_implemented("a feature"),
    ]
}

fn which(error: &AppError) -> usize {
    match error {
        AppError::UnsupportedFile { .. } => 0,
        AppError::Io { .. } => 1,
        AppError::InputTooLarge { .. } => 2,
        AppError::ImageTooLarge { .. } => 3,
        AppError::Decode { .. } => 4,
        AppError::Rasterize { .. } => 5,
        AppError::Resize { .. } => 6,
        AppError::Export { .. } => 7,
        AppError::ManifestInvalid { .. } => 8,
        AppError::NotImplemented { .. } => 9,
    }
}

fn through(error: &AppError) -> Result<AppError, Bad> {
    let mut put = Put::default();
    put_error(&mut put, error)?;
    let mut take = Take::new(&put.0);
    let back = take_error(&mut take)?;
    take.done()?;
    Ok(back)
}

#[test]
fn the_list_holds_every_variant_once() {
    let numbers: Vec<usize> = all_errors().iter().map(which).collect();
    assert_eq!(numbers, (0..numbers.len()).collect::<Vec<_>>());
}

#[test]
fn every_variant_comes_back_as_itself_with_its_message() {
    for error in all_errors() {
        let back = through(&error).expect("crosses");
        assert_eq!(which(&back), which(&error), "{error:?}");
        assert_eq!(format!("{back:?}"), format!("{error:?}"));
        // What the translation reads.
        assert_eq!(back.key(), error.key(), "{error:?}");
        assert_eq!(back.args(), error.args(), "{error:?}");
        assert_eq!(back.to_string(), error.to_string());
    }
}

#[test]
fn a_tag_that_names_no_variant_is_refused() {
    assert_eq!(take_error(&mut Take::new(&[10])).err(), Some(Bad::Tag));
    assert_eq!(take_error(&mut Take::new(&[255])).err(), Some(Bad::Tag));
}

#[test]
fn a_text_over_its_maximum_is_refused_both_ways() {
    let long = "x".repeat(MAX_TEXT + 1);
    assert_eq!(
        through(&AppError::export(long.clone())).err(),
        Some(Bad::TooLong)
    );
    // The reader refuses a length that lies.
    let mut put = Put::default();
    put.u8(7);
    put.u32(u32::MAX);
    assert_eq!(take_error(&mut Take::new(&put.0)).err(), Some(Bad::TooLong));
}

#[test]
fn an_error_cut_anywhere_is_refused() {
    for error in all_errors() {
        let mut put = Put::default();
        put_error(&mut put, &error).expect("fits");
        for cut in 0..put.0.len() {
            assert!(
                take_error(&mut Take::new(&put.0[..cut])).is_err(),
                "{error:?} at {cut}"
            );
        }
    }
}

#[test]
fn the_names_that_become_static_text_are_kept_once_and_are_few() {
    let seen = Mutex::new(Vec::new());
    let first = intern(&seen, 3, "one".to_string()).expect("kept");
    let again = intern(&seen, 3, "one".to_string()).expect("kept");
    assert!(std::ptr::eq(first, again), "the same name is kept once");
    intern(&seen, 3, "two".to_string()).expect("kept");
    intern(&seen, 3, "three".to_string()).expect("kept");
    assert_eq!(intern(&seen, 3, "four".to_string()).err(), Some(Bad::Count));
    // One that is known still passes when the table is full.
    assert!(intern(&seen, 3, "two".to_string()).is_ok());
}
