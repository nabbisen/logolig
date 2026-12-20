//! The focus ring, drawn (RFC 021 amendment of 2026-11-15, RFC 027; job J10 step 3).
//!
//! The rule: keyboard focus is a **neutral** ring outside the control, so it can never merge with a
//! selection mark. "Snapshot per theme" is measured, not compared with a picture: the interface is
//! drawn twice on the CPU renderer, with and without the focus, and the pixels that differ are the
//! ring. They must exist, lie **outside** the control (nothing inside it changes: the box, the tick
//! and the label are as they were), stay within a few pixels of it, and be a neutral grey (no
//! accent hue), on both themes.

use iced::Size;

use super::support::{Case, Combo, Probe, probe_of};
use crate::app::Message;
use logolig_i18n::Locale;

const SCALE: f32 = 2.0;
const SIZE: Size = Size::new(720.0, 700.0);

/// Pixels that differ between two renders of the same size: (x, y, colour of the focused one).
fn differing(a: &[u8], b: &[u8], width_px: usize) -> Vec<(f32, f32, [u8; 3])> {
    a.as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_chunks::<4>().0.iter())
        .enumerate()
        .filter(|(_, (x, y))| x[..3] != y[..3])
        .map(|(i, (_, y))| {
            (
                (i % width_px) as f32 / SCALE,
                (i / width_px) as f32 / SCALE,
                [y[0], y[1], y[2]],
            )
        })
        .collect()
}

fn ring_of(case: Case, dark: bool, target: usize) -> (Vec<(f32, f32, [u8; 3])>, iced::Rectangle) {
    let state = Combo {
        case,
        size: SIZE,
        locale: Locale::En,
        dark,
    }
    .state();
    let theme = if dark {
        crate::ui::theme::dark()
    } else {
        crate::ui::theme::light()
    };
    let width_px = (SIZE.width * SCALE) as usize;

    let mut plain = probe_of(&state, SIZE);
    let before = plain.rgba(&theme, SCALE);
    let mut focused: Probe<'_, Message> = probe_of(&state, SIZE);
    focused.focus_target(target);
    let bounds = focused.focus_targets()[target].bounds;
    let after = focused.rgba(&theme, SCALE);
    (differing(&before, &after, width_px), bounds)
}

#[test]
fn the_ring_is_neutral_and_outside_the_control_on_both_themes() {
    // The Settings page (target 0: the language group) and Customize (target 1: "32 × 32",
    // a checked box, the case where an accent ring would merge with the fill).
    for (case, target, name) in [
        (Case::Settings, 0, "the language group"),
        (Case::CustomizeAdvanced, 1, "the checked 32 x 32 box"),
    ] {
        for dark in [false, true] {
            let theme = if dark { "Dark" } else { "Light" };
            let (ring, bounds) = ring_of(case, dark, target);
            assert!(
                ring.len() > 40,
                "{name}, {theme}: no ring is drawn ({} pixels)",
                ring.len()
            );

            // Outside the control: nothing inside its bounds changes, so the mark and the label
            // are exactly as without focus and the ring cannot touch them.
            let inside: Vec<_> = ring
                .iter()
                .filter(|(x, y, _)| {
                    bounds.contains(iced::Point::new(*x + 0.25, *y + 0.25))
                        && x - bounds.x >= 1.0
                        && y - bounds.y >= 1.0
                        && bounds.x + bounds.width - x >= 2.0
                        && bounds.y + bounds.height - y >= 2.0
                })
                .collect();
            assert!(
                inside.is_empty(),
                "{name}, {theme}: {} ring pixel(s) inside the control, first {:?}",
                inside.len(),
                inside.first()
            );

            // Complete: a stroke on every side, outside the control. A scroll area around the
            // control clips a ring that reaches past its edge, and a clipped ring is no ring.
            let sides = [
                (
                    "left",
                    ring.iter().filter(|(x, _, _)| *x < bounds.x).count(),
                ),
                (
                    "right",
                    ring.iter()
                        .filter(|(x, _, _)| *x > bounds.x + bounds.width)
                        .count(),
                ),
                ("top", ring.iter().filter(|(_, y, _)| *y < bounds.y).count()),
                (
                    "bottom",
                    ring.iter()
                        .filter(|(_, y, _)| *y > bounds.y + bounds.height)
                        .count(),
                ),
            ];
            for (side, count) in sides {
                assert!(
                    count > 20,
                    "{name}, {theme}: the ring has no {side} side outside the control ({count} px): clipped?"
                );
            }

            // Close to the control: within 6 logical pixels of its bounds.
            let far = ring.iter().any(|(x, y, _)| {
                *x < bounds.x - 6.0
                    || *y < bounds.y - 6.0
                    || *x > bounds.x + bounds.width + 6.0
                    || *y > bounds.y + bounds.height + 6.0
            });
            assert!(
                !far,
                "{name}, {theme}: ring pixels farther than 6 px from the control"
            );

            // Neutral: the strongest ring pixels are grey (no accent hue): R, G and B within 10.
            let strongest = ring
                .iter()
                .map(|(_, _, c)| *c)
                .filter(|c| {
                    let luma = (c[0] as u32 + c[1] as u32 + c[2] as u32) / 3;
                    if dark { luma > 200 } else { luma < 55 }
                })
                .collect::<Vec<_>>();
            assert!(
                strongest.len() > 20,
                "{name}, {theme}: no solid ring pixel found ({} of {})",
                strongest.len(),
                ring.len()
            );
            for c in strongest {
                let spread = c.iter().max().unwrap() - c.iter().min().unwrap();
                assert!(
                    spread <= 10,
                    "{name}, {theme}: a ring pixel is not grey: {c:?}"
                );
            }
        }
    }
}

/// Measure, for every focus target of `case`, how far the drawn ring reaches beyond the control on
/// each side: (left, top, right, bottom) in logical pixels, and whether the ring touches the
/// window edge on that side. The ring is the set of pixels that differ with and without focus.
fn ring_sides_at(
    case: Case,
    size: Size,
    scale: f32,
    interface: Option<logolig_core::InterfaceSize>,
) -> Vec<(String, [(f32, bool); 4])> {
    use super::support::label_in;
    use iced::Rectangle;

    fn inter(a: Rectangle, b: Rectangle) -> f32 {
        let w = (a.x + a.width).min(b.x + b.width) - a.x.max(b.x);
        let h = (a.y + a.height).min(b.y + b.height) - a.y.max(b.y);
        if w > 0.0 && h > 0.0 { w * h } else { 0.0 }
    }

    let mut state = Combo {
        case,
        size,
        locale: Locale::En,
        dark: false,
    }
    .state();
    if let Some(interface) = interface {
        state.interface_size = interface;
    }
    let theme = crate::app::resolve_theme(&state);
    let width_px = (size.width * scale) as usize;
    let window = Rectangle {
        x: 0.0,
        y: 0.0,
        width: size.width,
        height: size.height,
    };

    let mut plain = probe_of(&state, size);
    let before = plain.rgba(&theme, scale);
    let seen = plain.walk();
    let targets = plain.focus_targets();
    let mut out = Vec::new();
    for (i, t) in targets.iter().enumerate() {
        // Only controls that are wholly on screen (not scrolled away or half hidden by a scroll area).
        let inside_window = t.bounds.x >= 0.0
            && t.bounds.y >= 0.0
            && t.bounds.x + t.bounds.width <= window.width
            && t.bounds.y + t.bounds.height <= window.height;
        if !inside_window
            || t.area
                .is_some_and(|a| inter(t.bounds, a) < t.bounds.width * t.bounds.height)
        {
            continue;
        }
        let mut focused = probe_of(&state, size);
        focused.focus_target(i);
        let after = focused.rgba(&theme, scale);
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        let mut any = false;
        for (k, (a, b)) in before
            .as_chunks::<4>()
            .0
            .iter()
            .zip(after.as_chunks::<4>().0.iter())
            .enumerate()
        {
            if a[..3] != b[..3] {
                let (x, y) = (k % width_px, k / width_px);
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                any = true;
            }
        }
        if !any {
            continue;
        }
        let (left, top) = (x0 as f32 / scale, y0 as f32 / scale);
        let (right, bottom) = ((x1 + 1) as f32 / scale, (y1 + 1) as f32 / scale);
        let b = t.bounds;
        let touches = |v: f32, edge: f32| (v - edge).abs() < 0.5 / scale + 0.01;
        out.push((
            format!("{:?} {:?}", case, label_in(&seen, b)),
            [
                (b.x - left, touches(left, 0.0)),
                (b.y - top, touches(top, 0.0)),
                (right - (b.x + b.width), touches(right, window.width)),
                (bottom - (b.y + b.height), touches(bottom, window.height)),
            ],
        ));
    }
    out
}

/// A focus ring is never cut by the window edge (RFC 042 D3, snora 0.69 moved the ring 2 px further
/// out, so a control 4 px from the edge now has exactly no room to spare).
///
/// The ring is measured (the pixels that differ with and without focus). A ring is cut by the
/// window when it reaches the window edge on a side where it reaches less far than it does on
/// other controls (the usual reach, the median of all sides, is the ring's own width: no
/// constant to keep in step with the interface library). Narrow window (360 px wide) and the
/// Extra large interface size, every screen of the matrix.
#[test]
fn the_ring_is_never_cut_by_the_window_edge_on_a_narrow_window() {
    use logolig_core::InterfaceSize;

    let mut problems = Vec::new();
    let mut checked = 0;
    for (size, scale, interface) in [
        (Size::new(360.0, 640.0), 1.0_f32, None),
        (
            Size::new(1042.0 / 1.5, 1144.0 / 1.5),
            1.5,
            Some(InterfaceSize::ExtraLarge),
        ),
    ] {
        let mut all = Vec::new();
        for case in super::support::CASES {
            for (name, sides) in ring_sides_at(case, size, scale, interface) {
                all.push((format!("{}x{} {name}", size.width, size.height), sides));
            }
        }
        let mut reach: Vec<f32> = all
            .iter()
            .flat_map(|(_, s)| s.iter().map(|(gap, _)| *gap))
            .filter(|gap| *gap > 1.0)
            .collect();
        reach.sort_by(f32::total_cmp);
        let usual = reach[reach.len() / 2];
        assert!(usual >= 2.0, "the usual ring reach looks wrong: {usual}");
        for (name, sides) in &all {
            checked += 1;
            for (side, (gap, touches)) in ["left", "top", "right", "bottom"].iter().zip(sides) {
                if *touches && *gap < usual - 0.6 {
                    problems.push(format!(
                        "{name}: the ring is cut by the window edge on the {side} side (reaches {gap:.1} px, usual {usual:.1})"
                    ));
                }
            }
        }
    }
    assert!(
        checked > 100,
        "too few focus targets were measured: {checked}"
    );
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
