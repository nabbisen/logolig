//! Focus stays in view (RFC 027, requirement of 2026-11-19; job J14a).
//!
//! A keyboard user who tabs into a control below the fold must see it: after every Tab and
//! Shift+Tab the focused control lies **fully inside the window and inside every scroll area that
//! holds it** (the control's own bounds; the ring lies 2 px off the control and is 2 px thick, so it
//! reaches 4 px out, and the margin the scrolling leaves keeps it visible). Measured on what `snora::render`
//! does with the key alone (`focus_keys::press_tab`: the event, then the redraw that follows; nothing of the
//! application's), over every page state and size of the matrix, walking forward through all stops,
//! round to the first, round to the last, and back again.

use iced::widget::{column, scrollable, text};
use iced::{Element, Size};

use super::focus_keys::{shift_tab, tab};
use super::support::{Probe, layout_matrix, probe_of};

#[test]
fn after_every_tab_and_shift_tab_the_focused_control_is_fully_visible() {
    let mut problems: Vec<String> = Vec::new();
    let mut moves = 0;
    for combo in layout_matrix() {
        let state = combo.state();
        let mut p = probe_of(&state, combo.size);
        let stops = p.focus_targets().len();
        let mut check = |p: &mut Probe<'_, crate::app::Message>, what: String| {
            moves += 1;
            let view = p.focused_view().expect("a stop is focused after the move");
            if !view.fully_visible() {
                problems.push(format!(
                    "[{}] {what}: the focused control is at {:?} (viewports {:?})",
                    combo.describe(),
                    view.on_screen,
                    view.viewports
                ));
            }
        };
        for i in 0..stops {
            tab(&mut p);
            check(&mut p, format!("Tab to stop {i} of {stops}"));
        }
        // The ends go round: the first stop is at the top of the page again, the last at its foot.
        tab(&mut p);
        check(&mut p, "Tab round to the first stop".to_string());
        shift_tab(&mut p);
        check(&mut p, "Shift+Tab round to the last stop".to_string());
        for i in (0..stops.saturating_sub(1)).rev() {
            shift_tab(&mut p);
            check(&mut p, format!("Shift+Tab back to stop {i} of {stops}"));
        }
    }
    assert!(
        moves > 400,
        "the property ran over {moves} focus moves only"
    );
    problems.dedup();
    assert!(
        problems.is_empty(),
        "{} focus move(s) left the control out of view of {moves}; first ones:\n{}",
        problems.len(),
        problems
            .iter()
            .take(12)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// The check can fail, and the operation fixes what it finds: a list longer than its scroll area,
/// a control far below the fold.
#[test]
fn a_control_below_the_fold_fails_the_check_until_it_is_scrolled_into_view() {
    let long: Element<'_, ()> = scrollable(
        column((0..30).map(|i| {
            snora::control(text(format!("row {i}")), snora::LayoutDirection::Ltr)
                .on_press(())
                .into()
        }))
        .spacing(8),
    )
    .height(200)
    .into();
    let mut p = Probe::new(long, Size::new(300.0, 300.0));
    p.focus_target(25);
    let before = p.focused_view().expect("focused");
    assert!(
        !before.fully_visible(),
        "row 25 starts below the fold: {before:?}"
    );
    p.run_task(crate::focus::keep_in_view::<()>());
    let after = p.focused_view().expect("still focused");
    assert!(after.fully_visible(), "scrolled into view: {after:?}");
    // By the least amount, with room for the ring: the control ends 4 px above the area's edge.
    let (shown, control) = (after.viewports[0], after.on_screen);
    assert!(
        ((shown.y + shown.height) - (control.y + control.height) - 4.0).abs() < 0.6,
        "the control ends {} px above the bottom edge, expected the ring's 4",
        (shown.y + shown.height) - (control.y + control.height)
    );
    // And back up: twenty-five steps of Shift+Tab, the view still where it was.
    for _ in 0..25 {
        p.run_chained(iced_test::core::widget::operation::focusable::focus_previous::<()>());
    }
    let up = p.focused_view().expect("focused");
    assert!(
        !up.fully_visible(),
        "row 0 is above the shown part now: {up:?}"
    );
    p.run_task(crate::focus::keep_in_view::<()>());
    let top = p.focused_view().expect("focused");
    assert!(top.fully_visible(), "scrolled back up: {top:?}");
}
