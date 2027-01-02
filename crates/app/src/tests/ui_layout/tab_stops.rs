//! The Tab stops (RFC 027, job J14a): their order, and their completeness against the pointer.
//!
//! * **Order.** Read in Tab order, the stops go down the page and, within a row, left to right (a
//!   row is a set of stops whose tops are within 8 px). Tab order is the order of the tree, and the
//!   layout puts navigation first; this checks that no page lets Tab jump around.
//! * **Every stop is pointable.** Each stop lies in an interactive area of the RFC 035 hover scan:
//!   a control the keyboard reaches must be one the pointer can use, or the model has an orphan.
//!   **A radio group's stop** (RFC 047) is pointable when every option but the chosen one shows the
//!   hand inside the group's box; a disabled group is no stop, shows **not-allowed** (and no hand)
//!   over every row, and none of it is a clickable area (RFC 054 D4: snora shows that pointer over
//!   a disabled control, and the probe tells it from the hand).
//! * **Every interactive area is a stop.** No exceptions: the controls that were not yet
//!   `snora::control`s were listed by name until RFC 027's J14b migrated the last (a stale entry
//!   failed the test); the list is gone and the test asserts completeness.

use iced::{Rectangle, Size};

use super::support::{
    Case, Finding, Hand, Probe, Seen, hand_faults, hand_over, label_in, layout_matrix, probe_of,
    radio_groups,
};

#[test]
fn every_interactive_area_is_a_tab_stop_and_every_stop_is_an_interactive_area() {
    let mut missing: Vec<Finding> = Vec::new();
    let mut orphans: Vec<Finding> = Vec::new();
    for combo in layout_matrix() {
        let state = combo.state();
        // Tall, so that nothing is below the viewport (as the hit-area scan does).
        let mut p = probe_of(&state, Size::new(combo.size.width, 4000.0));
        let seen = p.walk();
        let areas = p.interactive_areas(&seen);
        let stops = p.focus_targets();
        for area in &areas {
            if stops.iter().any(|s| s.bounds.contains(area.center())) {
                continue;
            }
            missing.push(Finding {
                combo: combo.describe(),
                what: format!("{:?} is clickable and no Tab stop", label_in(&seen, *area)),
            });
        }
        orphans.extend(
            orphan_stops(&mut p, &seen, &areas)
                .into_iter()
                .map(|what| Finding {
                    combo: combo.describe(),
                    what,
                }),
        );
    }
    assert!(
        missing.is_empty(),
        "{} control(s) outside the Tab order:\n{}",
        missing.len(),
        join(&missing)
    );
    assert!(
        orphans.is_empty(),
        "{} orphan stop(s):\n{}",
        orphans.len(),
        join(&orphans)
    );
}

/// The Tab stops the pointer cannot use. A radio group's stop is judged option by option (only the
/// options a click would change show the hand, so its centre may show none); every other stop by
/// the interactive area at its centre.
fn orphan_stops<M>(probe: &mut Probe<'_, M>, seen: &[Seen], areas: &[Rectangle]) -> Vec<String> {
    let groups = radio_groups(probe, seen);
    let mut found = Vec::new();
    for stop in probe.focus_targets() {
        if let Some(group) = groups.iter().find(|g| g.stop == Some(stop.bounds)) {
            let first = &group.rows[0].label;
            found.extend(
                hand_faults(probe, group)
                    .into_iter()
                    .map(|fault| format!("the radio group of {first:?}: {fault}")),
            );
        } else if !areas.iter().any(|a| a.contains(stop.bounds.center())) {
            found.push(format!(
                "a Tab stop at {:?} is no interactive area",
                stop.bounds
            ));
        }
    }
    found
}

/// The number of options of each radio group of a screen, top to bottom, and whether the group is a
/// Tab stop. This pins that the two properties above (and the hit areas) see every group.
fn groups_of(case: Case) -> &'static [(usize, bool)] {
    match case {
        Case::Settings | Case::SettingsSystemDark | Case::SettingsSystemLight => {
            &[(3, true), (3, true), (3, true)]
        }
        Case::CustomizeAdvanced | Case::CustomizeManifestErrors => &[(3, true), (5, true)],
        Case::ResultPreview => &[(3, true), (3, true)],
        // The checker: "View as" works, "Surface" is disabled and no stop.
        Case::ResultPreviewChecker => &[(3, true), (3, false)],
        Case::Home
        | Case::HomeWithHistory
        | Case::Converting
        | Case::ResultDefault
        | Case::ResultAllOptions => &[],
    }
}

#[test]
fn every_radio_group_is_found_and_a_disabled_one_is_no_stop_and_shows_not_allowed_and_no_hand() {
    for combo in layout_matrix() {
        let state = combo.state();
        let mut p = probe_of(&state, Size::new(combo.size.width, 4000.0));
        let seen = p.walk();
        let mut groups = radio_groups(&mut p, &seen);
        groups.sort_by(|a, b| a.rows[0].bounds.y.total_cmp(&b.rows[0].bounds.y));
        let shape: Vec<(usize, bool)> = groups
            .iter()
            .map(|g| (g.rows.len(), g.stop.is_some()))
            .collect();
        assert_eq!(shape, groups_of(combo.case), "{}", combo.describe());
        let areas = p.interactive_areas(&seen);
        for group in groups.iter().filter(|g| g.stop.is_none()) {
            for row in &group.rows {
                assert_eq!(
                    hand_over(&mut p, row.bounds),
                    Hand::NotAllowed,
                    "{}: {:?} of a disabled group shows not-allowed, not the hand",
                    combo.describe(),
                    row.label
                );
                assert!(
                    !areas.iter().any(|a| a.intersects(&row.bounds)),
                    "{}: {:?} of a disabled group is a clickable area",
                    combo.describe(),
                    row.label
                );
            }
        }
    }
}

/// Tab order: the **regions** in the order of the tree (the side bar on a desktop window, then the
/// page, then the bottom bar on a phone), and within a region down the page and, within a row,
/// left to right; within the page, a fixed header, the scroll area and a fixed footer in that
/// order on the screen, and the stops inside one area by their place in its content.
#[test]
fn tab_order_goes_down_the_page_and_left_to_right_within_a_row() {
    let mut problems: Vec<Finding> = Vec::new();
    let mut compared = 0;
    for combo in layout_matrix() {
        let state = combo.state();
        let mut p = probe_of(&state, Size::new(combo.size.width, 4000.0));
        let stops = p.focus_targets();
        // 0 side bar, 1 page, 2 bottom bar (by the order of the tree: see `is_navigation_stop`).
        let total = stops.len();
        let region = |p: &super::support::Probe<'_, crate::app::Message>, i: usize| {
            if !p.is_navigation_stop(i, total) {
                1
            } else if p.size.width >= 768.0 {
                0
            } else {
                2
            }
        };
        for (i, pair) in stops.windows(2).enumerate() {
            compared += 1;
            let (ra, rb) = (region(&p, i), region(&p, i + 1));
            let (a, b) = (pair[0].bounds, pair[1].bounds);
            let ok = if ra != rb {
                ra < rb
            } else {
                pair_in_order(&pair[0], &pair[1])
            };
            if !ok {
                problems.push(Finding {
                    combo: combo.describe(),
                    what: format!(
                        "Tab goes from ({:.0}, {:.0}) in region {ra} to ({:.0}, {:.0}) in region {rb}",
                        a.x, a.y, b.x, b.y
                    ),
                });
            }
        }
        let _ = &mut p;
    }
    assert!(
        compared > 100,
        "only {compared} neighbouring stops were compared"
    );
    assert!(
        problems.is_empty(),
        "{} jump(s):\n{}",
        problems.len(),
        join(&problems)
    );
}

/// Does Tab from stop `a` to stop `b` of the same region go the right way? Two stops in the same
/// scroll area: by their place in its content. Two in different zones (a fixed header, an area, a
/// fixed footer): by where the zones are on the screen (an area's content overlaps whatever lies
/// below it while it is unscrolled).
fn pair_in_order(a: &super::support::FocusTarget, b: &super::support::FocusTarget) -> bool {
    if a.area == b.area {
        in_order(a.bounds, b.bounds)
    } else {
        in_order(a.area.unwrap_or(a.bounds), b.area.unwrap_or(b.bounds))
    }
}

/// Does Tab from `a` to `b` go down the page, or right within a row (tops within 8 px)?
fn in_order(a: iced::Rectangle, b: iced::Rectangle) -> bool {
    if (a.y - b.y).abs() < 8.0 {
        b.x >= a.x - 0.5
    } else {
        b.y > a.y
    }
}

fn join(findings: &[Finding]) -> String {
    findings
        .iter()
        .take(15)
        .map(|f| f.to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The checks can fail: a control the pointer can use and the keyboard cannot is reported, and a
/// layout whose Tab order jumps back up is reported.
#[test]
fn the_checks_can_fail() {
    use iced::widget::{button, column, text};
    // A plain iced button is clickable and no stop; a snora control is both.
    let mixed: iced::Element<'_, ()> = column![
        button(text("plain")).on_press(()),
        snora::control(text("snora"), snora::LayoutDirection::Ltr).on_press(()),
    ]
    .spacing(20)
    .into();
    let mut p = super::support::Probe::new(mixed, Size::new(300.0, 300.0));
    let seen = p.walk();
    let areas = p.interactive_areas(&seen);
    let stops = p.focus_targets();
    assert_eq!(areas.len(), 2);
    assert_eq!(stops.len(), 1, "only the snora control is a stop");
    let outside: Vec<_> = areas
        .iter()
        .filter(|a| !stops.iter().any(|s| s.bounds.contains(a.center())))
        .collect();
    assert_eq!(
        outside.len(),
        1,
        "the plain button is clickable and no stop"
    );

    // The order rule reports a jump back up and a jump back left within a row, and accepts the
    // forward moves.
    let at = |x: f32, y: f32| iced::Rectangle::new(iced::Point::new(x, y), Size::new(50.0, 20.0));
    assert!(in_order(at(0.0, 0.0), at(0.0, 40.0)), "down");
    assert!(in_order(at(0.0, 0.0), at(80.0, 3.0)), "right in a row");
    assert!(
        !in_order(at(0.0, 100.0), at(0.0, 40.0)),
        "back up is a jump"
    );
    assert!(
        !in_order(at(80.0, 0.0), at(0.0, 2.0)),
        "back left in a row is a jump"
    );
}

/// The probe tells the three answers of a radio option apart (RFC 054 D4): the hand (an option a
/// click chooses), nothing (the chosen one), and **not-allowed** (a disabled option). A disabled
/// option is not a fault and not clickable; an option that answers nothing at all, though it is
/// not the chosen one, is reported.
#[test]
fn the_probe_tells_the_hand_from_not_allowed_and_reports_an_option_with_neither() {
    use super::support::{OptionRow, RadioRows};
    let group: iced::Element<'_, ()> = snora::radio_group(
        ["first", "second", "third"],
        Some(&"first"),
        |_| (),
        snora::LayoutDirection::Ltr,
    )
    .disabled_options(["third"])
    .into();
    let mut p = super::support::Probe::new(group, Size::new(300.0, 300.0));
    let seen = p.walk();
    let areas = p.interactive_areas(&seen);
    assert_eq!(p.focus_targets().len(), 1, "the group is one stop");
    let groups = radio_groups(&mut p, &seen);
    let rows = &groups[0].rows;
    let hands: Vec<Hand> = rows.iter().map(|r| hand_over(&mut p, r.bounds)).collect();
    assert_eq!(
        hands,
        [Hand::Nowhere, Hand::WholeRow, Hand::NotAllowed],
        "chosen, enabled, disabled"
    );
    assert!(
        !areas.iter().any(|a| a.intersects(&rows[2].bounds)),
        "a disabled option is not a clickable area"
    );
    assert_eq!(
        orphan_stops(&mut p, &seen, &areas),
        Vec::<String>::new(),
        "the disabled option is not a fault"
    );
    // Rows that answer nothing at all (plain text under the pointer) are reported.
    let plain_page: iced::Element<'_, ()> =
        iced::widget::column![iced::widget::text("a"), iced::widget::text("b")]
            .spacing(20)
            .into();
    let mut plain = super::support::Probe::new(plain_page, Size::new(300.0, 300.0));
    let walked = plain.walk();
    let row_of = |label: &str| {
        let t = walked.iter().find(|s| s.text == label).expect("the text");
        OptionRow {
            label: label.to_string(),
            bounds: t.bounds,
        }
    };
    let fabricated = RadioRows {
        stop: None,
        rows: vec![row_of("a"), row_of("b")],
    };
    let found = hand_faults(&mut plain, &fabricated);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("show no hand"), "{found:?}");
}

/// A fixed header, a scroll area longer than its viewport and a fixed footer (the Result page):
/// the stops are in order on the screen although the area's unscrolled content overlaps the
/// footer; and the rule reports the footer coming before the header.
#[test]
fn a_fixed_header_an_area_and_a_fixed_footer_are_in_order() {
    use iced::widget::{column, scrollable, text};
    let rows = column((0..30).map(|i| {
        snora::control(text(format!("row {i}")), snora::LayoutDirection::Ltr)
            .on_press(())
            .into()
    }))
    .spacing(8);
    let page: iced::Element<'_, ()> = column![
        snora::control(text("header"), snora::LayoutDirection::Ltr).on_press(()),
        scrollable(rows).height(200),
        snora::control(text("footer"), snora::LayoutDirection::Ltr).on_press(()),
    ]
    .spacing(10)
    .into();
    let mut p = super::support::Probe::new(page, Size::new(300.0, 400.0));
    let stops = p.focus_targets();
    assert_eq!(stops.len(), 32);
    assert!(stops[0].area.is_none() && stops[31].area.is_none() && stops[1].area.is_some());
    // In unscrolled content space the last row lies below the footer: the naive rule fails.
    assert!(
        stops[30].bounds.y > stops[31].bounds.y,
        "the overlap this test is about"
    );
    for pair in stops.windows(2) {
        assert!(pair_in_order(&pair[0], &pair[1]), "{pair:?}");
    }
    assert!(
        !pair_in_order(&stops[31], &stops[0]),
        "footer then header is a jump"
    );
}
