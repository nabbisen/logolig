//! The probe: what an interface laid out on the CPU renderer is made of, and where (RFC 035).

use std::sync::{Arc, Mutex};

use iced::{Element, Font, Pixels, Point, Rectangle, Renderer, Size, Theme, mouse};
use iced_test::core::widget::{self, Operation as _};
use iced_test::core::{Event, clipboard};
use iced_test::runtime::{UserInterface, user_interface};
use iced_test::selector::{Candidate, Selector as _};

use super::*;
use crate::app::Message;

/// What a piece of the widget tree is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Kind {
    Text,
    TextInput,
    Container,
    Scrollable,
    Other,
}

/// One piece of the widget tree: its layout bounds and the part of it a viewport shows.
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) struct Seen {
    pub(in super::super) kind: Kind,
    /// The text of a `Text` or `TextInput`, empty for the rest.
    pub(in super::super) text: String,
    pub(in super::super) bounds: Rectangle,
    pub(in super::super) visible: Option<Rectangle>,
}

/// An interface laid out on the CPU renderer.
pub(in super::super) struct Probe<'a, M = Message> {
    renderer: Renderer,
    ui: UserInterface<'a, M, Theme, Renderer>,
    pub(in super::super) size: Size,
}

impl<'a, M> Probe<'a, M> {
    pub(in super::super) fn new(element: Element<'a, M>, size: Size) -> Self {
        Self::with_cache(element, size, user_interface::Cache::default())
    }

    /// An interface that goes on from `cache`: the widget state (focus, scroll offsets) of an
    /// earlier build of the same tree, as iced keeps it across a rebuilt view.
    pub(in super::super) fn with_cache(
        element: Element<'a, M>,
        size: Size,
        cache: user_interface::Cache,
    ) -> Self {
        // The font system first: it is process-global and must be the hermetic one before any
        // text is measured.
        super::super::fonts::ensure();
        let mut renderer = iced_test::futures::futures::executor::block_on(
            <Renderer as iced_test::core::renderer::Headless>::new(
                Font::with_name("Fira Sans"),
                Pixels(16.0),
                // The CPU renderer, named here and not through the environment: no GPU, the
                // same result on every machine, and far faster than probing for an adapter.
                Some("tiny-skia"),
            ),
        )
        .expect("a headless renderer");
        let ui = UserInterface::build(element, size, cache, &mut renderer);
        Self { renderer, ui, size }
    }

    /// Ends the interface and keeps its widget state for the next build.
    pub(in super::super) fn into_cache(self) -> user_interface::Cache {
        self.ui.into_cache()
    }

    /// Runs an operation on the tree the way the runtime does, following `Outcome::Chain`
    /// (iced's `focus_next` is a `count` pass chained to a second pass).
    pub(in super::super) fn run_chained(
        &mut self,
        op: impl iced_test::core::widget::Operation + 'static,
    ) {
        use iced_test::core::widget::operation::Outcome;
        let mut current: Box<dyn iced_test::core::widget::Operation> = Box::new(op);
        loop {
            self.ui.operate(&self.renderer, current.as_mut());
            match current.finish() {
                Outcome::Chain(next) => current = next,
                _ => break,
            }
        }
    }

    /// Every focus target of the tree in the order Tab visits them (tree order): where it is,
    /// whether it is a text input, and whether it holds the focus now.
    pub(in super::super) fn focus_targets(&mut self) -> Vec<FocusTarget> {
        let found = Arc::new(Mutex::new((Vec::new(), false)));
        self.ui.operate(
            &self.renderer,
            &mut FocusScan {
                found: found.clone(),
                inside: Vec::new(),
                entering: None,
            },
        );
        let (targets, _) = std::mem::take(&mut *found.lock().expect("the focus scan"));
        targets
    }

    /// Is the stop number `index` of `total` one of the navigation items? By the order of the
    /// tree: the side bar's three items come first on a desktop window (width from 768), the
    /// bottom bar's three come last on a phone. (Position cannot say: an unscrolled page overlaps
    /// the bottom bar's coordinates.)
    pub(in super::super) fn is_navigation_stop(&self, index: usize, total: usize) -> bool {
        if self.size.width >= 768.0 {
            index < NAV_ITEMS
        } else {
            index + NAV_ITEMS >= total
        }
    }

    /// Focuses the target at `index` of [`Probe::focus_targets`] **by identity**, not by counting
    /// Tab presses in the caller: nothing is focused first, so `index + 1` steps of `focus_next`
    /// reach it, and the result is checked against a second scan.
    pub(in super::super) fn focus_target(&mut self, index: usize) {
        for _ in 0..=index {
            self.run_chained(widget::operation::focusable::focus_next::<()>());
        }
        let now: Vec<bool> = self.focus_targets().iter().map(|t| t.focused).collect();
        assert_eq!(
            now.iter().position(|f| *f),
            Some(index),
            "the focus is not on target {index}: {now:?}"
        );
    }

    /// Focuses the `k`-th text input (0-based) of the tree, whatever precedes it in the Tab order.
    pub(in super::super) fn focus_text_input(&mut self, k: usize) {
        let index = self
            .focus_targets()
            .iter()
            .enumerate()
            .filter(|(_, t)| t.text_input)
            .nth(k)
            .map(|(i, _)| i)
            .unwrap_or_else(|| panic!("there is no text input number {k}"));
        self.focus_target(index);
    }

    /// The interface as pixels (RGBA, `scale` pixels per logical pixel), drawn with `theme` on the
    /// CPU renderer, with whatever holds the focus drawn as focused.
    pub(in super::super) fn rgba(&mut self, theme: &Theme, scale: f32) -> Vec<u8> {
        use iced_test::core::renderer::Headless as _;
        let mut messages: Vec<M> = Vec::new();
        let _ = self.ui.update(
            &[Event::Window(iced::window::Event::RedrawRequested(
                iced::time::Instant::now(),
            ))],
            mouse::Cursor::Unavailable,
            &mut self.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        self.ui.draw(
            &mut self.renderer,
            theme,
            // What the runtime passes: the theme's own text colour is the default of every `text`
            // that sets no colour (a fixed black here made such text invisible on Dark).
            &iced_test::core::renderer::Style {
                text_color: iced_test::core::theme::Base::base(theme).text_color,
            },
            mouse::Cursor::Unavailable,
        );
        let background = iced_test::core::theme::Base::base(theme).background_color;
        self.renderer.screenshot(
            Size::new(
                (self.size.width * scale) as u32,
                (self.size.height * scale) as u32,
            ),
            scale,
            background,
        )
    }

    /// Runs what a `Task` asks of the widget tree, as the runtime does: every widget operation it
    /// yields, in order (a task that yields none, or `Task::none()`, changes nothing).
    pub(in super::super) fn run_task<T: 'static>(&mut self, task: iced::Task<T>) {
        use iced_test::futures::futures::StreamExt as _;
        let Some(mut stream) = iced_test::runtime::task::into_stream(task) else {
            return;
        };
        while let Some(action) = iced_test::futures::futures::executor::block_on(stream.next()) {
            if let iced_test::runtime::Action::Widget(operation) = action {
                self.run_chained(operation);
            }
        }
    }

    /// Where the focused control is on the screen and which viewports show it, if a control has
    /// the focus. The focus scan reports layout positions; each scroll area that holds the
    /// control (its content contains the control's centre) moves it by its current offset.
    pub(in super::super) fn focused_view(&mut self) -> Option<FocusedView> {
        let found = Arc::new(Mutex::new(ViewScan::default()));
        self.ui.operate(
            &self.renderer,
            &mut ViewScanOp {
                found: found.clone(),
            },
        );
        let scan = std::mem::take(&mut *found.lock().expect("the view scan"));
        let (layout, holders) = scan.focused?;
        let mut on_screen = layout;
        let mut viewports = Vec::new();
        for number in holders {
            let (bounds, _content, translation) = scan.scrollables[number];
            on_screen.x -= translation.x;
            on_screen.y -= translation.y;
            viewports.push(bounds);
        }
        Some(FocusedView {
            on_screen,
            viewports,
            window: Rectangle::new(Point::ORIGIN, self.size),
        })
    }

    /// Delivers events as the window would: the statuses the tree answers and the messages its
    /// widgets published.
    pub(in super::super) fn send(
        &mut self,
        events: &[Event],
        cursor: mouse::Cursor,
    ) -> (Vec<iced_test::core::event::Status>, Vec<M>) {
        let mut messages: Vec<M> = Vec::new();
        let (_state, statuses) = self.ui.update(
            events,
            cursor,
            &mut self.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        (statuses, messages)
    }

    /// The redraw the window runs after an event, at the time `at` (RFC 054 U1): snora brings a
    /// focus that has moved into view when the interface is drawn, and a toast's countdown reads
    /// its time from this event alone. The time is given, never read from a clock, so a test
    /// does not depend on when it runs.
    pub(in super::super) fn redraw(&mut self, at: std::time::Instant) {
        let event = Event::Window(iced::window::Event::RedrawRequested(at));
        let _ = self.send(std::slice::from_ref(&event), mouse::Cursor::Unavailable);
    }

    /// When the interface asks to be drawn again after these events: the runtime wakes the window
    /// then, whether or not anything else happens.
    pub(in super::super) fn redraw_asked(
        &mut self,
        events: &[Event],
        cursor: mouse::Cursor,
    ) -> iced::window::RedrawRequest {
        let mut messages: Vec<M> = Vec::new();
        let (state, _) = self.ui.update(
            events,
            cursor,
            &mut self.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        match state {
            user_interface::State::Updated { redraw_request, .. } => redraw_request,
            user_interface::State::Outdated => panic!("the interface is out of date"),
        }
    }

    /// Every text, container, scrollable and text input of the tree, depth first.
    pub(in super::super) fn walk(&mut self) -> Vec<Seen> {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        let selector = move |candidate: Candidate<'_>| -> Option<()> {
            let mut out = sink.lock().expect("the walk's result");
            out.push(match candidate {
                Candidate::Text {
                    bounds,
                    visible_bounds,
                    content,
                    ..
                } => Seen {
                    kind: Kind::Text,
                    text: content.to_string(),
                    bounds,
                    visible: visible_bounds,
                },
                Candidate::TextInput {
                    bounds,
                    visible_bounds,
                    state,
                    ..
                } => Seen {
                    kind: Kind::TextInput,
                    text: state.text().to_string(),
                    bounds,
                    visible: visible_bounds,
                },
                Candidate::Container {
                    bounds,
                    visible_bounds,
                    ..
                } => Seen {
                    kind: Kind::Container,
                    text: String::new(),
                    bounds,
                    visible: visible_bounds,
                },
                Candidate::Scrollable {
                    bounds,
                    visible_bounds,
                    ..
                } => Seen {
                    kind: Kind::Scrollable,
                    text: String::new(),
                    bounds,
                    visible: visible_bounds,
                },
                Candidate::Focusable {
                    bounds,
                    visible_bounds,
                    ..
                }
                | Candidate::Custom {
                    bounds,
                    visible_bounds,
                    ..
                } => Seen {
                    kind: Kind::Other,
                    text: String::new(),
                    bounds,
                    visible: visible_bounds,
                },
            });
            // Never "found": the walk visits the whole tree.
            None
        };
        let mut operation = selector.find();
        self.ui.operate(
            &self.renderer,
            &mut widget::operation::black_box(&mut operation),
        );
        let _ = operation.finish();
        seen.lock().expect("the walk's result").clone()
    }

    /// The mouse interaction the interface reports with the pointer at `p` (a hover: it changes
    /// nothing in the interface).
    fn interaction_at(&mut self, p: Point) -> mouse::Interaction {
        let mut messages: Vec<M> = Vec::new();
        let events = [Event::Mouse(mouse::Event::CursorMoved { position: p })];
        let (state, _) = self.ui.update(
            &events,
            mouse::Cursor::Available(p),
            &mut self.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        match state {
            user_interface::State::Updated {
                mouse_interaction, ..
            } => mouse_interaction,
            user_interface::State::Outdated => mouse::Interaction::None,
        }
    }

    /// Does the pointer find something to press at `p`? **Not-allowed is not pressable** (RFC 054 D4):
    /// snora (0.73 on) shows that pointer over a control that is disabled, and a click there does
    /// nothing, so it is no hand, no clickable area, and no missing Tab stop.
    pub(in super::super) fn is_interactive_at(&mut self, p: Point) -> bool {
        !matches!(
            self.interaction_at(p),
            mouse::Interaction::None
                | mouse::Interaction::Idle
                | mouse::Interaction::Hidden
                | mouse::Interaction::NotAllowed
        )
    }

    /// Does the pointer say "not allowed" at `p` (a disabled control)?
    pub(in super::super) fn shows_not_allowed_at(&mut self, p: Point) -> bool {
        self.interaction_at(p) == mouse::Interaction::NotAllowed
    }

    /// The rectangle around `p` in which the pointer finds something to press: the contiguous
    /// run of interactive points in each of the four directions, scanned pixel by pixel (a
    /// binary search would jump over a gap between two controls) and refined to a quarter pixel.
    fn extent_around(&mut self, p: Point) -> Rectangle {
        let size = self.size;
        let mut reach = |dx: f32, dy: f32, max: f32| -> f32 {
            let mut near = 0.0_f32;
            while near + 1.0 <= max
                && self
                    .is_interactive_at(Point::new(p.x + dx * (near + 1.0), p.y + dy * (near + 1.0)))
            {
                near += 1.0;
            }
            // The edge lies between `near` and `near + 1`.
            let (mut lo, mut hi) = (near, (near + 1.0).min(max));
            while hi - lo > 0.25 {
                let mid = (lo + hi) / 2.0;
                if self.is_interactive_at(Point::new(p.x + dx * mid, p.y + dy * mid)) {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            lo
        };
        let left = reach(-1.0, 0.0, p.x);
        let right = reach(1.0, 0.0, size.width - p.x);
        let up = reach(0.0, -1.0, p.y);
        let down = reach(0.0, 1.0, size.height - p.y);
        Rectangle::new(
            Point::new(p.x - left, p.y - up),
            Size::new(left + right, up + down),
        )
    }

    /// The interactive areas of the interface: for every visible piece of the tree, five
    /// points (centre and the four quarter points on the axes) are tried; where the pointer
    /// finds something to press, the area around that point is measured. A point inside an area
    /// already found is skipped.
    pub(in super::super) fn interactive_areas(&mut self, seen: &[Seen]) -> Vec<Rectangle> {
        let mut areas: Vec<Rectangle> = Vec::new();
        for piece in seen {
            let Some(v) = piece.visible else { continue };
            // A 3 x 3 grid inside the piece: a control (the slider is 16 px high inside a
            // container four times as tall) need not lie on the centre or on the axes.
            let points = [0.15_f32, 0.5, 0.85].into_iter().flat_map(|fy| {
                [0.15_f32, 0.5, 0.85]
                    .into_iter()
                    .map(move |fx| Point::new(v.x + v.width * fx, v.y + v.height * fy))
            });
            for p in points {
                if areas.iter().any(|a| a.contains(p)) || !self.is_interactive_at(p) {
                    continue;
                }
                // Measure again from the centre of the first measurement, so the result does
                // not depend on which point of the control the search happened to start from.
                let first = self.extent_around(p);
                areas.push(self.extent_around(first.center()));
            }
        }
        areas
    }
}
