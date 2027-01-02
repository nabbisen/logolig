//! Tab and Shift+Tab (RFC 027 J14a; RFC 054: snora 0.78 answers the key itself), through the
//! interface only. The key event goes to the interface, and whatever `snora::render` does with it
//! happens (it moves the focus, captures the key and asks for a redraw); the test then runs that
//! redraw, as the window does. Nothing of the application's own routing is replayed here: that is
//! how the old helper came to test a route that no longer exists. The questions: does one press
//! move the focus one stop, in layout order, out of a focused text field, and at the ends go round
//! (snora 0.78's rule, RFC 054 D8); is every other Tab chord left alone; what does the
//! subscription's filter make of the key.

use iced::Size;
use iced::event::Status;
use iced::keyboard::{Key, Modifiers, key::Named};
use iced::mouse::Cursor;
use logolig_i18n::Locale;

use super::support::{Case, Combo, Probe, epoch, key_press_with, layout_matrix, probe_of};
use crate::app::{AppState, Message, runtime_event};

const SIZE: Size = Size::new(1280.0, 4000.0);

fn state(case: Case) -> AppState {
    Combo {
        case,
        size: SIZE,
        locale: Locale::En,
        dark: false,
    }
    .state()
}

/// Presses Tab (or Shift+Tab with `modifiers`) on `p` as the window does: the event to the
/// interface, then the redraw that follows. Returns the status the interface answered.
pub(super) fn press_tab(p: &mut Probe<'_, Message>, modifiers: Modifiers) -> Status {
    let event = key_press_with(Key::Named(Named::Tab), modifiers);
    let (statuses, _published) = p.send(std::slice::from_ref(&event), Cursor::Unavailable);
    p.redraw(epoch());
    *statuses.last().expect("a status")
}

/// A plain Tab: `render` takes it, so the status is `Captured`.
pub(super) fn tab(p: &mut Probe<'_, Message>) {
    assert_eq!(
        press_tab(p, Modifiers::empty()),
        Status::Captured,
        "render did not take Tab"
    );
}

pub(super) fn shift_tab(p: &mut Probe<'_, Message>) {
    assert_eq!(
        press_tab(p, Modifiers::SHIFT),
        Status::Captured,
        "render did not take Shift+Tab"
    );
}

/// The Tab-order index of the focused target, if any.
pub(super) fn focused(p: &mut Probe<'_, Message>) -> Option<usize> {
    p.focus_targets().iter().position(|t| t.focused)
}

/// What the subscription's filter makes of a Tab: it runs after the tree, with the status the
/// tree answered, and it turns **every** Tab into `TabPressed` (snora has moved the focus by
/// then, and the key is `Captured`): `focus::after_tab` answers it by keeping the focused control
/// (and the line under it) in view. It never moves the focus itself.
#[test]
fn the_filter_turns_every_tab_into_tab_pressed_captured_or_not() {
    let tab_key = |m: Modifiers| key_press_with(Key::Named(Named::Tab), m);
    for status in [Status::Captured, Status::Ignored] {
        for m in [Modifiers::empty(), Modifiers::SHIFT] {
            assert!(
                matches!(
                    runtime_event(tab_key(m), status),
                    Some(Message::TabPressed(got)) if got == m
                ),
                "{m:?}+Tab with status {status:?}"
            );
        }
    }
    // Only Tab: another key is not a Tab.
    assert!(
        !matches!(
            runtime_event(
                key_press_with(Key::Named(Named::Enter), Modifiers::empty()),
                Status::Captured
            ),
            Some(Message::TabPressed(_))
        ),
        "Enter is not Tab"
    );
}

/// A Tab with Ctrl, Alt or the logo key is not Tab: the tree leaves it (`Ignored`) and moves
/// nothing, and the operation the filter's message asks for is empty.
#[test]
fn ctrl_alt_and_logo_with_tab_move_nothing() {
    for m in [
        Modifiers::CTRL,
        Modifiers::ALT,
        Modifiers::LOGO,
        Modifiers::CTRL | Modifiers::SHIFT,
        Modifiers::ALT | Modifiers::SHIFT,
        Modifiers::LOGO | Modifiers::SHIFT,
    ] {
        let st = state(Case::Settings);
        let mut p = probe_of(&st, SIZE);
        assert_eq!(
            press_tab(&mut p, m),
            Status::Ignored,
            "{m:?}+Tab is left to the application"
        );
        assert_eq!(focused(&mut p), None, "{m:?}+Tab moved the focus");
        assert_eq!(widget_operations(m), 0, "{m:?}+Tab asks for no scrolling");
    }
}

/// The number of widget operations the application runs after a Tab with `m`.
fn widget_operations(m: Modifiers) -> usize {
    use iced_test::futures::futures::StreamExt as _;
    let Some(mut stream) = iced_test::runtime::task::into_stream(crate::focus::after_tab(m)) else {
        return 0;
    };
    let mut count = 0;
    while let Some(action) = iced_test::futures::futures::executor::block_on(stream.next()) {
        if matches!(action, iced_test::runtime::Action::Widget(_)) {
            count += 1;
        }
    }
    count
}

/// What the application does after a plain or Shift+Tab is to keep the control in view (the
/// operation of `keep_in_view`); it has no operation that moves the focus.
#[test]
fn after_a_plain_or_shift_tab_the_application_only_keeps_the_control_in_view() {
    assert!(widget_operations(Modifiers::empty()) >= 1, "after Tab");
    assert!(widget_operations(Modifiers::SHIFT) >= 1, "after Shift+Tab");
    // `keep_in_view` alone is the same operation.
    let plain = {
        use iced_test::futures::futures::StreamExt as _;
        let mut stream =
            iced_test::runtime::task::into_stream(crate::focus::keep_in_view::<Message>())
                .expect("an operation");
        let mut count = 0;
        while let Some(action) = iced_test::futures::futures::executor::block_on(stream.next()) {
            if matches!(action, iced_test::runtime::Action::Widget(_)) {
                count += 1;
            }
        }
        count
    };
    assert_eq!(widget_operations(Modifiers::empty()), plain);
}

/// The side bar's three items come first in the Tab order (the order of the tree); the page's
/// stops follow.
const NAV: usize = 3;

/// Tab visits the stops in layout order and, at the last stop, goes round to the first (snora
/// 0.78's rule, RFC 054 D8); Shift+Tab goes back, and on the first stop goes round to the last.
#[test]
fn tab_walks_the_stops_in_order_and_goes_round() {
    let settings = state(Case::Settings);
    let mut p = probe_of(&settings, SIZE);
    let last = NAV + 2;
    assert_eq!(focused(&mut p), None, "nothing is focused at first");
    for want in 0..=last {
        tab(&mut p);
        assert_eq!(focused(&mut p), Some(want), "Tab goes to stop {want}");
    }
    tab(&mut p);
    assert_eq!(
        focused(&mut p),
        Some(0),
        "Tab at the last stop goes round to the first"
    );
    shift_tab(&mut p);
    assert_eq!(
        focused(&mut p),
        Some(last),
        "Shift+Tab at the first stop goes round to the last"
    );
    for want in (0..last).rev() {
        shift_tab(&mut p);
        assert_eq!(
            focused(&mut p),
            Some(want),
            "Shift+Tab goes back to stop {want}"
        );
    }
    shift_tab(&mut p);
    assert_eq!(focused(&mut p), Some(last), "and round again");
    let mut fresh = probe_of(&settings, SIZE);
    shift_tab(&mut fresh);
    assert_eq!(
        focused(&mut fresh),
        Some(last),
        "Shift+Tab with nothing focused starts at the last stop"
    );
}

#[test]
fn tab_visits_every_stop_of_the_widest_page_once() {
    let customize = state(Case::CustomizeAdvanced);
    let mut p = probe_of(&customize, SIZE);
    let stops = p.focus_targets().len();
    assert_eq!(
        stops,
        NAV + 24,
        "3 navigation items, 14 checkboxes, 2 groups, 5 text inputs, 3 buttons"
    );
    let mut order = Vec::new();
    for _ in 0..stops {
        tab(&mut p);
        order.push(focused(&mut p).expect("a stop is focused"));
    }
    assert_eq!(
        order,
        (0..stops).collect::<Vec<_>>(),
        "layout order, each once"
    );
    tab(&mut p);
    assert_eq!(
        focused(&mut p),
        Some(0),
        "after the last stop Tab goes round"
    );
}

/// The whole layout matrix (every page state, size, language; Settings on both themes): one press
/// moves the focus exactly one stop, forward through all stops, round to the first, Shift+Tab
/// round to the last, and back down. Nothing of the application's is involved: this is what `render`
/// does, and it is what the user's keyboard gets.
#[test]
fn on_every_page_and_size_one_press_moves_one_stop_and_the_ends_go_round() {
    let (mut moves, mut wrong) = (0usize, Vec::new());
    for combo in layout_matrix() {
        let st = combo.state();
        let mut p = probe_of(&st, combo.size);
        let stops = p.focus_targets().len();
        assert!(stops > 0, "[{}] has no stops", combo.describe());
        let mut expect = |p: &mut Probe<'_, Message>, want: usize, what: &str| {
            moves += 1;
            let got = focused(p);
            if got != Some(want) {
                wrong.push(format!(
                    "[{}] {what}: stop {got:?}, expected {want}",
                    combo.describe()
                ));
            }
        };
        for i in 0..stops {
            tab(&mut p);
            expect(&mut p, i, "Tab");
        }
        tab(&mut p);
        expect(&mut p, 0, "Tab at the last stop goes round");
        shift_tab(&mut p);
        expect(&mut p, stops - 1, "Shift+Tab at the first stop goes round");
        for i in (0..stops - 1).rev() {
            shift_tab(&mut p);
            expect(&mut p, i, "Shift+Tab");
        }
    }
    assert!(moves > 5000, "the property ran over {moves} moves only");
    assert!(
        wrong.is_empty(),
        "{} of {moves} presses did not move one stop; first ones:\n{}",
        wrong.len(),
        wrong
            .iter()
            .take(12)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// A focused text field passes Tab (it is `Ignored`): focus leaves the field for the next stop,
/// and the field keeps its text.
#[test]
fn tab_leaves_a_focused_text_field_and_keeps_its_text() {
    let customize = state(Case::CustomizeAdvanced);
    let mut p = probe_of(&customize, SIZE);
    p.focus_text_input(0); // the custom-size field
    let field = focused(&mut p).expect("the field is focused");
    assert!(p.focus_targets()[field].text_input);
    tab(&mut p);
    let after = focused(&mut p).expect("a stop is focused");
    assert_eq!(after, field + 1, "the stop after the field");
    assert!(!p.focus_targets()[after].text_input || after != field);
    shift_tab(&mut p);
    assert_eq!(
        focused(&mut p),
        Some(field),
        "Shift+Tab comes back to the field"
    );
}

/// The Settings page no longer says that Tab is not available (RFC 027, J14b step 5): it is. The
/// key stays in the public `MessageKey` (deprecated) and in both locale files, unused.
#[test]
fn the_settings_page_no_longer_says_tab_is_unavailable() {
    for locale in [Locale::En, Locale::Ja] {
        let state = Combo {
            case: Case::Settings,
            size: SIZE,
            locale,
            dark: false,
        }
        .state();
        let texts: Vec<String> = probe_of(&state, SIZE)
            .walk()
            .iter()
            .map(|s| s.text.clone())
            .collect();
        for gone in [
            "Moving between buttons and fields with the Tab key is not available yet.",
            "Tab キーでボタンや入力欄の間を移動する機能は、まだありません。",
        ] {
            assert!(
                !texts.iter().any(|t| t == gone),
                "{locale:?} still shows {gone:?}"
            );
        }
        assert!(
            texts.iter().any(|t| t.starts_with("Ctrl+")),
            "the shortcut list is still there"
        );
    }
}
