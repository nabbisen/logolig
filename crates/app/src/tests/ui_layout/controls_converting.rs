//! The Converting screen's control (RFC 046, job S2): Cancel, there from the first frame. It is a
//! `snora::control`: a Tab stop, and Enter, Space and a click each send the one message that stops
//! the worker of the file being read.

use iced::Size;
use logolig_i18n::Locale;

use super::controls::{Region, press_three_ways};
use super::support::{Case, Combo};

fn state(size: Size, locale: Locale) -> crate::app::AppState {
    Combo {
        case: Case::Converting,
        size,
        locale,
        dark: false,
    }
    .state()
}

#[test]
fn cancel_is_a_tab_stop_and_stops_the_load() {
    for size in [
        Size::new(1280.0, 720.0),
        Size::new(360.0, 640.0),
        Size::new(360.0, 480.0),
    ] {
        for (locale, label) in [(Locale::En, "Cancel"), (Locale::Ja, "キャンセル")] {
            let s = state(size, locale);
            press_three_ways(&s, size, (Region::Page, label, 0), "LoadCancelRequested");
        }
    }
}

/// Adding the button must not move the spinner and the file name: the group is centred, so the
/// button's room below is matched by an empty slot above. The slot is a constant; this holds it to
/// the button's real height, at every size and in both languages.
#[test]
fn the_cancel_button_is_as_high_as_the_slot_above_the_spinner() {
    use super::support::probe_of;
    for size in [Size::new(1280.0, 720.0), Size::new(360.0, 480.0)] {
        for (locale, label) in [(Locale::En, "Cancel"), (Locale::Ja, "キャンセル")] {
            let s = state(size, locale);
            let mut p = probe_of(&s, size);
            let seen = p.walk();
            let text = seen
                .iter()
                .find(|item| item.text == label)
                .expect("the label of the button");
            let centre = text.bounds.center();
            let height = p
                .focus_targets()
                .iter()
                .map(|target| target.bounds)
                .find(|bounds| bounds.contains(centre))
                .expect("the button is a focus target")
                .height;
            assert!(
                (height - crate::ui::converting::CANCEL_SLOT).abs() < 0.5,
                "{locale:?} at {size:?}: the button is {height} px high, the slot {}",
                crate::ui::converting::CANCEL_SLOT
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The file name under the spinner (RFC 049): the file being loaded, never the one that was there.
// ---------------------------------------------------------------------------------------------

use super::support::probe_of;
use std::path::PathBuf;

const TINY_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8"/></svg>"#;

/// The texts the Converting screen shows for `state`.
fn texts(state: &crate::app::AppState) -> Vec<String> {
    let size = Size::new(1280.0, 720.0);
    let mut probe = probe_of(state, size);
    probe.walk().into_iter().map(|item| item.text).collect()
}

fn source_line(state: &crate::app::AppState) -> Vec<String> {
    texts(state)
        .into_iter()
        .filter(|text| text.starts_with("Source:"))
        .collect()
}

/// A session that shows `first.svg` (the source asset is its file) and has begun to load `second`.
fn loading_over(first: &str, second: &str) -> crate::app::AppState {
    let asset = logolig_core::services::ingest::ingest_bytes(first, TINY_SVG.to_vec())
        .expect("a tiny svg is an svg");
    let mut state = crate::app::AppState {
        screen: crate::app::Screen::Converting,
        source_asset: Some(asset),
        source_path: Some(PathBuf::from(second)),
        ..crate::app::AppState::default()
    };
    state.translator = logolig_i18n::Translator::for_locale(Locale::En);
    state
}

#[test]
fn the_screen_names_the_file_being_loaded_not_the_one_that_was_there() {
    let state = loading_over("/home/u/first.svg", "/home/u/second.svg");
    assert_eq!(source_line(&state), vec!["Source: second.svg".to_string()]);
}

#[test]
fn a_raster_file_in_its_in_process_phase_names_the_same_file() {
    // The worker has answered for `new.png` (the source asset is now it) and the screen is still Converting.
    let state = loading_over("/home/u/new.png", "/home/u/new.png");
    assert_eq!(source_line(&state), vec!["Source: new.png".to_string()]);
}

#[test]
fn with_no_source_path_the_please_wait_line_stays() {
    let mut state = loading_over("/home/u/first.svg", "unused");
    state.source_path = None;
    let all = texts(&state);
    assert!(all.iter().any(|text| text == "Please wait…"), "{all:?}");
    assert!(
        !all.iter().any(|text| text.starts_with("Source:")),
        "no file is named when none is being loaded: {all:?}"
    );
}
