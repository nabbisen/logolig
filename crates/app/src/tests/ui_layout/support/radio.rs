//! Where the radio groups are and what each of their options takes, read from the layout.
//!
//! Since `snora` 0.71 a radio group shows the hand only where a click would change something, so
//! the chosen option and the space beside a short label show none. The area a pointer can use is
//! then not one rectangle per group, and the layout properties are checked **option by option**.

use iced::{Point, Rectangle};

use super::{Kind, Probe, Seen};

/// The least number of options that make a group: one marked row alone is a checkbox.
const GROUP_MIN: usize = 2;

/// One option of a radio group: the container of its mark and label.
#[derive(Debug, Clone)]
pub(in super::super) struct OptionRow {
    pub(in super::super) label: String,
    pub(in super::super) bounds: Rectangle,
}

/// The options of one group, top to bottom.
#[derive(Debug, Clone)]
pub(in super::super) struct RadioRows {
    /// The box of the Tab stop that holds them; `None` for a group that is no stop (disabled).
    pub(in super::super) stop: Option<Rectangle>,
    pub(in super::super) rows: Vec<OptionRow>,
}

/// Is `inner` inside `outer`, to half a pixel?
fn holds(outer: Rectangle, inner: Rectangle) -> bool {
    inner.x >= outer.x - 0.5
        && inner.y >= outer.y - 0.5
        && inner.x + inner.width <= outer.x + outer.width + 0.5
        && inner.y + inner.height <= outer.y + outer.height + 0.5
}

/// Every row that is a mark (a square box) at its start and one line of text after it.
fn marked_rows(seen: &[Seen]) -> Vec<OptionRow> {
    let containers: Vec<Rectangle> = seen
        .iter()
        .filter(|s| s.kind == Kind::Container)
        .map(|s| s.bounds)
        .collect();
    let marks: Vec<Rectangle> = containers
        .iter()
        .copied()
        .filter(|m| (m.width - m.height).abs() < 0.6 && (16.0..=48.0).contains(&m.width))
        .collect();
    let mut rows: Vec<OptionRow> = Vec::new();
    for row in containers {
        let Some(mark) = marks
            .iter()
            .find(|m| (m.x - row.x).abs() < 0.6 && holds(row, **m) && row.width > m.width + 8.0)
        else {
            continue;
        };
        // The label is the one text after the mark (a disabled option draws its slash, a text
        // too, inside the mark).
        let texts: Vec<&Seen> = seen
            .iter()
            .filter(|t| {
                t.kind == Kind::Text
                    && row.contains(t.bounds.center())
                    && t.bounds.x >= mark.x + mark.width - 0.5
            })
            .collect();
        let [text] = texts[..] else { continue };
        rows.push(OptionRow {
            label: text.text.clone(),
            bounds: row,
        });
    }
    // An option is the outermost such container: one inside it, with the same label, is its
    // content (the row inside its padding), not another option.
    let all = rows.clone();
    let mut outermost: Vec<OptionRow> = Vec::new();
    for row in rows {
        let inside_another = all
            .iter()
            .any(|o| o.label == row.label && o.bounds != row.bounds && holds(o.bounds, row.bounds));
        if !inside_another && !outermost.iter().any(|o| o.bounds == row.bounds) {
            outermost.push(row);
        }
    }
    outermost
}

/// The radio groups of an interface: the marked rows inside one Tab stop, and the runs of marked
/// rows that lie in no stop (a disabled group).
pub(in super::super) fn radio_groups<M>(probe: &mut Probe<'_, M>, seen: &[Seen]) -> Vec<RadioRows> {
    let mut rows = marked_rows(seen);
    let mut groups = Vec::new();
    for stop in probe.focus_targets() {
        let (inside, outside): (Vec<_>, Vec<_>) =
            rows.into_iter().partition(|r| holds(stop.bounds, r.bounds));
        rows = outside;
        if inside.len() >= GROUP_MIN {
            groups.push(RadioRows {
                stop: Some(stop.bounds),
                rows: inside,
            });
        }
    }
    // The rest belong to no stop: options that sit directly under one another are one group.
    rows.sort_by(|a, b| {
        (a.bounds.x, a.bounds.y)
            .partial_cmp(&(b.bounds.x, b.bounds.y))
            .expect("finite bounds")
    });
    let mut run: Vec<OptionRow> = Vec::new();
    for row in rows {
        let follows = run.last().is_some_and(|last| {
            (last.bounds.x - row.bounds.x).abs() < 0.6
                && (last.bounds.y + last.bounds.height - row.bounds.y).abs() < 1.0
        });
        if !follows && !run.is_empty() {
            if run.len() >= GROUP_MIN {
                groups.push(RadioRows {
                    stop: None,
                    rows: std::mem::take(&mut run),
                });
            }
            run.clear();
        }
        run.push(row);
    }
    if run.len() >= GROUP_MIN {
        groups.push(RadioRows {
            stop: None,
            rows: run,
        });
    }
    groups
}

/// Points across a row, one pixel inside its edges: the four corners, the edge middles and the
/// middle.
fn points_of(row: Rectangle) -> impl Iterator<Item = Point> {
    let xs = [
        row.x + 1.0,
        row.x + row.width / 2.0,
        row.x + row.width - 1.0,
    ];
    let ys = [
        row.y + 1.0,
        row.y + row.height / 2.0,
        row.y + row.height - 1.0,
    ];
    ys.into_iter()
        .flat_map(move |y| xs.into_iter().map(move |x| Point::new(x, y)))
}

/// How a row answers the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Hand {
    /// Nowhere in the row does the pointer say anything: a click would change nothing and nothing
    /// says so (the chosen option).
    Nowhere,
    /// Over the whole row, to its corners: a click chooses it.
    WholeRow,
    /// In some of the row only: what takes the click is smaller than the option.
    PartOfRow,
    /// Over the whole row the pointer says **not allowed** (snora 0.73 on): the option is disabled;
    /// there is no hand anywhere in it (RFC 054 D4).
    NotAllowed,
}

/// What the pointer finds over `row`.
pub(in super::super) fn hand_over<M>(probe: &mut Probe<'_, M>, row: Rectangle) -> Hand {
    let total = points_of(row).count();
    let hands = points_of(row)
        .filter(|p| probe.is_interactive_at(*p))
        .count();
    let refused = points_of(row)
        .filter(|p| probe.shows_not_allowed_at(*p))
        .count();
    match (hands, refused) {
        (0, 0) => Hand::Nowhere,
        (0, n) if n == total => Hand::NotAllowed,
        (n, 0) if n == total => Hand::WholeRow,
        _ => Hand::PartOfRow,
    }
}

/// What is wrong with the pointer's side of an enabled group, if anything: **every option but the
/// chosen one shows the hand, over its whole row** (a disabled option shows not-allowed instead, RFC 054
/// D4), inside the group's box. So at most one row (the
/// chosen one's) shows none.
pub(in super::super) fn hand_faults<M>(probe: &mut Probe<'_, M>, group: &RadioRows) -> Vec<String> {
    let hands: Vec<(Hand, &OptionRow)> = group
        .rows
        .iter()
        .map(|r| (hand_over(probe, r.bounds), r))
        .collect();
    let mut faults: Vec<String> = hands
        .iter()
        .filter(|(h, _)| *h == Hand::PartOfRow)
        .map(|(_, r)| format!("{:?} shows the hand over part of its row only", r.label))
        .collect();
    let without: Vec<&str> = hands
        .iter()
        .filter(|(h, _)| *h == Hand::Nowhere)
        .map(|(_, r)| r.label.as_str())
        .collect();
    if without.len() > 1 {
        faults.push(format!(
            "{without:?} show no hand; only the chosen option may show none"
        ));
    }
    faults
}
