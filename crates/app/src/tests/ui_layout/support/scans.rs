//! The widget-tree scans the probe answers with: where the focus is, and every focus target.

use std::sync::{Arc, Mutex};

use iced::Rectangle;
use iced_test::core::widget;

/// Where the focused control is (see [`Probe::focused_view`]).
#[derive(Debug, Clone)]
pub(in super::super) struct FocusedView {
    pub(in super::super) on_screen: Rectangle,
    pub(in super::super) viewports: Vec<Rectangle>,
    pub(in super::super) window: Rectangle,
}

impl FocusedView {
    /// Is the control fully inside the window and inside every scroll area that holds it?
    pub(in super::super) fn fully_visible(&self) -> bool {
        let inside = |r: &Rectangle, v: &Rectangle| {
            r.x >= v.x - 0.5
                && r.y >= v.y - 0.5
                && r.x + r.width <= v.x + v.width + 0.5
                && r.y + r.height <= v.y + v.height + 0.5
        };
        inside(&self.on_screen, &self.window)
            && self.viewports.iter().all(|v| inside(&self.on_screen, v))
    }
}

#[derive(Default)]
pub(super) struct ViewScan {
    /// Every scroll area in traversal order: bounds, content bounds, translation.
    pub(super) scrollables: Vec<(Rectangle, Rectangle, iced::Vector)>,
    pub(super) entering: Option<usize>,
    pub(super) inside: Vec<usize>,
    /// The focused control and the scroll areas that hold it (by the tree, not by coordinates).
    pub(super) focused: Option<(Rectangle, Vec<usize>)>,
}

pub(super) struct ViewScanOp {
    pub(super) found: Arc<Mutex<ViewScan>>,
}

impl widget::Operation for ViewScanOp {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn widget::Operation)) {
        let entered = self.found.lock().expect("the view scan").entering.take();
        if let Some(area) = entered {
            self.found.lock().expect("the view scan").inside.push(area);
        }
        operate(self);
        if entered.is_some() {
            self.found.lock().expect("the view scan").inside.pop();
        }
    }

    fn scrollable(
        &mut self,
        _id: Option<&widget::Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        translation: iced::Vector,
        _state: &mut dyn widget::operation::Scrollable,
    ) {
        let mut scan = self.found.lock().expect("the view scan");
        scan.entering = Some(scan.scrollables.len());
        scan.scrollables.push((bounds, content_bounds, translation));
    }

    fn focusable(
        &mut self,
        _id: Option<&widget::Id>,
        bounds: Rectangle,
        state: &mut dyn widget::operation::Focusable,
    ) {
        if state.is_focused() {
            let mut scan = self.found.lock().expect("the view scan");
            let inside = scan.inside.clone();
            scan.focused = Some((bounds, inside));
        }
    }
}

/// The navigation has three items (Home, Customize, Settings).
pub(in super::super) const NAV_ITEMS: usize = 3;

/// One focus target of the tree (see [`Probe::focus_targets`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in super::super) struct FocusTarget {
    pub(in super::super) bounds: Rectangle,
    pub(in super::super) text_input: bool,
    pub(in super::super) focused: bool,
    /// The viewport of the innermost scroll area that holds the control (by the tree), if any.
    /// A control in an area has layout bounds in the area's unscrolled content space; a control
    /// outside one (a fixed header or footer) is where it is on the screen.
    pub(in super::super) area: Option<Rectangle>,
}

/// Collects the focus targets in tree order. `iced`'s text input announces itself as a text
/// input first and as a focus target second, so a pending flag marks the next target.
pub(super) struct FocusScan {
    pub(super) found: Arc<Mutex<(Vec<FocusTarget>, bool)>>,
    /// Viewports of the scroll areas around the control being visited, innermost last.
    pub(super) inside: Vec<Rectangle>,
    /// The area whose children are about to be traversed.
    pub(super) entering: Option<Rectangle>,
}

impl widget::Operation for FocusScan {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn widget::Operation)) {
        let entered = self.entering.take();
        if let Some(area) = entered {
            self.inside.push(area);
        }
        operate(self);
        if entered.is_some() {
            self.inside.pop();
        }
    }

    fn scrollable(
        &mut self,
        _id: Option<&widget::Id>,
        bounds: Rectangle,
        _content_bounds: Rectangle,
        _translation: iced::Vector,
        _state: &mut dyn widget::operation::Scrollable,
    ) {
        self.entering = Some(bounds);
    }

    fn text_input(
        &mut self,
        _id: Option<&widget::Id>,
        _bounds: Rectangle,
        _state: &mut dyn widget::operation::TextInput,
    ) {
        self.found.lock().expect("the focus scan").1 = true;
    }

    fn focusable(
        &mut self,
        _id: Option<&widget::Id>,
        bounds: Rectangle,
        state: &mut dyn widget::operation::Focusable,
    ) {
        let mut found = self.found.lock().expect("the focus scan");
        let text_input = std::mem::take(&mut found.1);
        found.0.push(FocusTarget {
            bounds,
            text_input,
            focused: state.is_focused(),
            area: self.inside.last().copied(),
        });
    }
}
