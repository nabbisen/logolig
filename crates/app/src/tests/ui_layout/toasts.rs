//! A toast's time, through the real view (RFC 032, RFC 047).
//!
//! Since `snora` 0.70 the toast stack keeps each toast's countdown and publishes the toast's
//! `on_dismiss` (`Message::DismissToast`) when it ends; the application only removes the toast.
//! The stack reads the time **from the redraw event alone**, so each test draws the view at the
//! times it chooses: nothing sleeps and no clock is set.

use std::time::Duration;

use iced::mouse::Cursor;
use iced::time::Instant;
use iced::{Size, window};
use iced_test::core::Event;
use logolig_core::AppError;
use snora::{Toast, ToastIntent, ToastLifetime};

use super::focus_after::Session;
use super::support::{Case, Kind};
use crate::app::Message;

const DESKTOP: Size = Size::new(1042.0, 1144.0);
const PHONE: Size = Size::new(360.0, 480.0);
/// The lifetime of the toasts below, unless a test needs another one.
const SECS: u64 = 4;
/// A body long enough that three such toasts do not fit a [`PHONE`] window.
const LONG: &str = "A long message that takes several lines in a narrow window, so that the three \
                    of them do not fit one above the other and the stack must choose which to show.";

fn toast_of(id: u64, secs: u64, body: &str) -> Toast<Message> {
    Toast::new(
        id,
        ToastIntent::Success,
        format!("Toast {id}"),
        body.to_string(),
        Message::DismissToast(id),
    )
    .with_lifetime(ToastLifetime::seconds(secs))
}

fn toast(id: u64) -> Toast<Message> {
    toast_of(id, SECS, "A short message.")
}

/// The application with these toasts, and the time of its first redraw.
struct Run {
    s: Session,
    start: Instant,
}

impl Run {
    fn new(size: Size, toasts: Vec<Toast<Message>>) -> Self {
        let mut s = Session::new(Case::Home, size);
        s.state.toasts = toasts;
        Self {
            s,
            start: super::support::epoch(),
        }
    }

    fn redraw_event(&self, secs: f64) -> Event {
        Event::Window(window::Event::RedrawRequested(
            self.start + Duration::from_secs_f64(secs),
        ))
    }

    /// Draws the view `secs` seconds after the start and applies what it publishes, as the runtime
    /// does. Returns the ids of the toasts it dismissed, in ascending order.
    fn redraw(&mut self, secs: f64, cursor: Cursor) -> Vec<u64> {
        let event = self.redraw_event(secs);
        // A Tab in this run redraws at the time of the last redraw, never earlier.
        self.s.now = self.start + Duration::from_secs_f64(secs);
        let (_status, messages) = self.s.with(|p| p.send(&[event], cursor));
        let mut dismissed = Vec::new();
        for message in messages {
            if let Message::DismissToast(id) = message {
                dismissed.push(id);
            }
            self.s.apply(message);
        }
        dismissed.sort_unstable();
        dismissed
    }

    /// The pointer on the title of toast `id`.
    fn on(&mut self, id: u64) -> Cursor {
        let title = format!("Toast {id}");
        let at = self.s.with(|p| {
            p.walk()
                .iter()
                .find(|x| x.kind == Kind::Text && x.text == title)
                .unwrap_or_else(|| panic!("{title:?} is not drawn"))
                .bounds
                .center()
        });
        Cursor::Available(at)
    }

    /// The ids of the toasts in the state.
    fn ids(&self) -> Vec<u64> {
        self.s.state.toasts.iter().map(|t| t.id).collect()
    }

    /// The ids of the toasts that are on the screen.
    fn drawn(&mut self) -> Vec<u64> {
        let ids = self.ids();
        let mut drawn: Vec<u64> = self.s.with(|p| {
            let seen = p.walk();
            ids.into_iter()
                .filter(|id| {
                    let title = format!("Toast {id}");
                    seen.iter()
                        .any(|x| x.kind == Kind::Text && x.text == title && x.visible.is_some())
                })
                .collect()
        });
        drawn.sort_unstable();
        drawn
    }

    /// Tabs until the last stop of the page has the focus: the close mark of the newest toast.
    fn tab_to_close_mark(&mut self) {
        for _ in 0..20 {
            self.s.tab();
            if let (Some(at), stops) = self.s.focus()
                && at + 1 == stops
            {
                return;
            }
        }
        panic!("Tab never reached the last stop");
    }
}

const NOWHERE: Cursor = Cursor::Unavailable;
const NONE: [u64; 0] = [];

#[test]
fn a_toast_ends_at_its_own_time_and_the_others_stay() {
    let mut run = Run::new(DESKTOP, vec![toast(1), toast_of(2, 10, "A short message.")]);
    assert_eq!(run.redraw(0.0, NOWHERE), NONE);
    assert_eq!(run.drawn(), [1, 2], "both are on screen, so both times run");
    assert_eq!(run.redraw(3.9, NOWHERE), NONE);
    assert_eq!(run.redraw(4.1, NOWHERE), [1]);
    assert_eq!(run.ids(), [2]);
    assert_eq!(run.redraw(9.9, NOWHERE), NONE);
    assert_eq!(run.redraw(10.1, NOWHERE), [2]);
    assert_eq!(run.ids(), NONE);
}

/// The application has no timer of its own for toasts, so the only thing that ends one in a window
/// that nothing else redraws is the wake-up the view asks for.
#[test]
fn the_view_asks_to_be_drawn_again_when_a_toast_ends() {
    let mut run = Run::new(DESKTOP, vec![toast(1)]);
    assert_eq!(run.redraw(0.0, NOWHERE), NONE);
    let event = run.redraw_event(1.0);
    let asked = run.s.with(|p| p.redraw_asked(&[event], NOWHERE));
    assert_eq!(
        asked,
        window::RedrawRequest::At(run.start + Duration::from_secs(SECS))
    );
}

#[test]
fn a_toast_the_pointer_is_on_survives_its_deadline() {
    let mut run = Run::new(DESKTOP, vec![toast(1)]);
    assert_eq!(run.redraw(0.0, NOWHERE), NONE);
    let over = run.on(1);
    for secs in [0.5, 60.0, 10_000.0] {
        assert_eq!(run.redraw(secs, over), NONE, "at {secs} s");
    }
    assert_eq!(run.ids(), [1]);

    // The same times without the pointer end it: the hold is what kept it.
    let mut run = Run::new(DESKTOP, vec![toast(1)]);
    assert_eq!(run.redraw(0.0, NOWHERE), NONE);
    assert_eq!(run.redraw(60.0, NOWHERE), [1]);
}

#[test]
fn leaving_restarts_the_full_countdown() {
    let mut run = Run::new(DESKTOP, vec![toast(1)]);
    assert_eq!(run.redraw(0.0, NOWHERE), NONE);
    let over = run.on(1);
    assert_eq!(run.redraw(0.5, over), NONE);
    assert_eq!(run.redraw(5.0, over), NONE, "past the first deadline");
    // The pointer leaves at 5.1 s: the whole 4 s start again there.
    assert_eq!(run.redraw(5.1, NOWHERE), NONE);
    assert_eq!(run.redraw(9.0, NOWHERE), NONE);
    assert_eq!(run.redraw(9.2, NOWHERE), [1]);
}

#[test]
fn only_the_attended_toast_is_held() {
    let mut run = Run::new(DESKTOP, vec![toast(1), toast(2)]);
    assert_eq!(run.redraw(0.0, NOWHERE), NONE);
    let over = run.on(2);
    assert_eq!(run.redraw(0.5, over), NONE);
    // Toast 1 goes at its time; toast 2 does not, however long the pointer stays.
    assert_eq!(run.redraw(4.1, over), [1]);
    let over = run.on(2); // it may have moved into the gap
    assert_eq!(run.redraw(4.2, over), NONE);
    assert_eq!(run.redraw(60.0, over), NONE);
    assert_eq!(run.ids(), [2]);
}

#[test]
fn keyboard_focus_holds_a_toast_and_the_pointer_leaving_does_not_release_it() {
    let mut run = Run::new(DESKTOP, vec![toast(1)]);
    assert_eq!(run.redraw(0.0, NOWHERE), NONE);
    run.tab_to_close_mark();
    assert_eq!(run.redraw(10.0, NOWHERE), NONE, "past the deadline");
    // The pointer comes and goes while the keyboard is still on the toast.
    let over = run.on(1);
    assert_eq!(run.redraw(11.0, over), NONE);
    assert_eq!(run.redraw(12.0, NOWHERE), NONE);
    assert_eq!(run.redraw(100.0, NOWHERE), NONE);
    // Only when the keyboard leaves too does the countdown start again, in full.
    // The key is pressed at 100.1 s: the redraw that follows a Tab is drawn at the test's clock.
    run.s.now = run.start + Duration::from_secs_f64(100.1);
    run.s.press_shift_tab();
    assert_eq!(run.redraw(100.1, NOWHERE), NONE);
    assert_eq!(run.redraw(104.0, NOWHERE), NONE);
    assert_eq!(run.redraw(104.2, NOWHERE), [1]);
}

#[test]
fn a_persistent_error_toast_stays_however_long_and_closes_by_its_mark() {
    let mut run = Run::new(DESKTOP, Vec::new());
    run.s
        .apply(Message::DownloadOneCompleted(Err(AppError::export(
            "disk full",
        ))));
    let error = run.s.state.toasts[0].id;
    assert_eq!(
        run.s.state.toasts[0].lifetime,
        ToastLifetime::Persistent,
        "an error toast is persistent"
    );
    // A transient toast beside it shows that time does pass.
    let transient = error + 100;
    run.s.state.toasts.push(toast(transient));
    assert_eq!(run.redraw(0.0, NOWHERE), NONE);
    assert_eq!(run.redraw(10_000.0, NOWHERE), [transient]);
    assert_eq!(run.redraw(20_000.0, NOWHERE), NONE);
    assert_eq!(run.ids(), [error]);
    // The close mark still dismisses it.
    run.tab_to_close_mark();
    run.s
        .press(iced::keyboard::key::Named::Enter, Default::default());
    assert_eq!(run.ids(), NONE);
}

#[test]
fn dismissing_a_held_toast_leaves_no_hold_behind() {
    let mut run = Run::new(
        DESKTOP,
        vec![toast(1), toast_of(2, 600, "A short message.")],
    );
    assert_eq!(run.redraw(0.0, NOWHERE), NONE);
    let over = run.on(1);
    assert_eq!(run.redraw(0.5, over), NONE);
    run.s.apply(Message::DismissToast(1));
    assert_eq!(run.redraw(1.0, NOWHERE), NONE);
    assert_eq!(run.ids(), [2]);

    // A new toast under the same id (the application never reuses one; this only proves that
    // nothing of the dismissed toast's hold is left) ends at its own time.
    run.s.state.toasts.push(toast(1));
    assert_eq!(run.redraw(2.0, NOWHERE), NONE);
    assert_eq!(run.redraw(6.1, NOWHERE), [1]);
}

/// Three long toasts do not fit a small window: the oldest waits, and its time does not run while
/// it waits.
#[test]
fn a_toast_waiting_for_room_does_not_run_out() {
    let mut run = Run::new(
        PHONE,
        vec![
            toast_of(1, 2, LONG),
            toast_of(2, 10, LONG),
            toast_of(3, 10, LONG),
        ],
    );
    assert_eq!(run.redraw(0.0, NOWHERE), NONE);
    assert_eq!(run.drawn(), [2, 3], "the oldest waits for room");
    assert_eq!(run.redraw(5.0, NOWHERE), NONE, "its 2 s have passed");
    assert_eq!(run.ids(), [1, 2, 3]);

    assert_eq!(run.redraw(10.1, NOWHERE), [2, 3]);
    // Now there is room: it is shown, and gets its whole time from there.
    assert_eq!(run.redraw(10.2, NOWHERE), NONE);
    assert_eq!(run.drawn(), [1]);
    assert_eq!(run.redraw(12.0, NOWHERE), NONE);
    assert_eq!(run.redraw(12.3, NOWHERE), [1]);
}
