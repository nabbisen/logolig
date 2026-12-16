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
