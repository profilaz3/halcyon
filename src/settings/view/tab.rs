//! Tab goes on from the last click. Buttons give up the focus on a press, so
//! Tab would otherwise start over at the window's own buttons.
use cosmic::iced::advanced::widget::Operation;
use cosmic::iced::advanced::widget::operation::{Focusable, Outcome, Scrollable};
use cosmic::iced::{Point, Rectangle, Vector};
use cosmic::widget::Id;
use std::any::Any;

/// The control pressed last. The page's wrapper keeps it. Its name stays the
/// same when the press moves the page.
#[derive(Default)]
pub(super) struct Pressed(pub(super) Option<Id>);

/// Finds the controls that show at a point of the window, the inner ones
/// last.
pub(super) struct Under {
    at: Point,
    pub(super) controls: Vec<Id>,
    offset: Vector,
    /// What the scroll areas around the current control let through.
    view: Option<Rectangle>,
    pending: Option<(Rectangle, Vector)>,
}
impl Under {
    pub(super) fn new(at: Point) -> Self {
        Self {
            at,
            controls: Vec::new(),
            offset: Vector::ZERO,
            view: None,
            pending: None,
        }
    }
    fn shown(&self, bounds: Rectangle) -> Option<Rectangle> {
        let bounds = bounds - self.offset;
        match self.view {
            Some(view) => bounds.intersection(&view),
            None => Some(bounds),
        }
    }
}
impl Operation for Under {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
        let before = (self.offset, self.view);
        if let Some((view, translation)) = self.pending.take() {
            self.view = Some(self.shown(view).unwrap_or_default());
            self.offset += translation;
        }
        visit(self);
        (self.offset, self.view) = before;
    }
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        bounds: Rectangle,
        _: Rectangle,
        translation: Vector,
        _: &mut dyn Scrollable,
    ) {
        self.pending = Some((bounds, translation));
    }
    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, _: &mut dyn Focusable) {
        if self
            .shown(bounds)
            .is_some_and(|shown| shown.contains(self.at))
        {
            self.controls.extend(id.cloned());
        }
    }
}

/// Takes the focus from every control but these. A pressed control keeps the
/// press to itself, so a button further down would never give up its focus.
pub(super) struct Leave(pub(super) Vec<Id>);
impl Operation for Leave {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
        visit(self);
    }
    fn focusable(&mut self, id: Option<&Id>, _: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() && !id.is_some_and(|id| self.0.contains(id)) {
            state.unfocus();
        }
    }
}

/// Moves the focus to the next control, or to the one before.
pub(in crate::settings) fn step(backwards: bool) -> impl Operation {
    Find {
        backwards,
        pressed: None,
        focused: None,
        stops: Vec::new(),
    }
}

struct Find {
    backwards: bool,
    pressed: Option<Id>,
    focused: Option<usize>,
    stops: Vec<Option<Id>>,
}
impl Operation for Find {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
        visit(self);
    }
    fn focusable(&mut self, id: Option<&Id>, _: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() {
            self.focused = Some(self.stops.len());
        }
        self.stops.push(id.cloned());
    }
    fn custom(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn Any) {
        if let Some(Pressed(control)) = state.downcast_ref() {
            self.pressed.clone_from(control);
        }
    }
    fn finish(&self) -> Outcome<()> {
        let total = self.stops.len();
        if total == 0 {
            return Outcome::None;
        }
        let from = self.focused.or_else(|| {
            let pressed = self.pressed.as_ref()?;
            self.stops
                .iter()
                .position(|stop| stop.as_ref() == Some(pressed))
        });
        let to = match (from, self.backwards) {
            (Some(from), false) => (from + 1) % total,
            (Some(from), true) => (from + total - 1) % total,
            (None, false) => 0,
            (None, true) => total - 1,
        };
        Outcome::Chain(Box::new(Focus { to, current: 0 }))
    }
}

/// Focuses the control at `to`. From then on the focus marks the place, so
/// the press is forgotten.
struct Focus {
    to: usize,
    current: usize,
}
impl Operation for Focus {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
        visit(self);
    }
    fn focusable(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn Focusable) {
        match (self.current == self.to, state.is_focused()) {
            (true, false) => state.focus(),
            (false, true) => state.unfocus(),
            _ => {}
        }
        self.current += 1;
    }
    fn custom(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn Any) {
        if let Some(Pressed(control)) = state.downcast_mut() {
            *control = None;
        }
    }
}
