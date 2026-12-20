//! Scope only the blanket repaint that follows a message batch (ADR 0039).
use crate::core::window::Id;
use std::cell::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Redraw {
    All,
    One(Id),
    None,
}

thread_local! {
    // The Program trait has no repaint return value. Capture a hint only
    // while calling update, never while polling its tasks or subscriptions.
    static REQUEST: Cell<Option<Redraw>> = const { Cell::new(None) };
}

/// Limit this synchronous update's automatic repaint to one window.
/// Pass None when the message has no visible effect. An unmarked message
/// keeps the usual repaint of every window. This never cancels input,
/// layout, animation or compositor requests.
pub fn redraw_only(window: Option<Id>) {
    let target = window.map_or(Redraw::None, Redraw::One);
    REQUEST.set(Some(REQUEST.get().map_or(target, |r| r.merge(target))));
}

impl Redraw {
    pub(crate) fn capture<T>(update: impl FnOnce() -> T) -> (T, Self) {
        let previous = REQUEST.take();
        let value = update();
        let target = REQUEST.replace(previous).unwrap_or(Self::All);
        (value, target)
    }

    pub(crate) fn merge(self, other: Self) -> Self {
        match (self, other) {
            (Self::None, r) | (r, Self::None) => r,
            (Self::One(a), Self::One(b)) if a == b => self,
            _ => Self::All,
        }
    }

    pub(crate) fn includes(self, id: Id) -> bool {
        self == Self::All || self == Self::One(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hints_are_local_to_one_synchronous_update() {
        let id = Id::unique();
        let (_, request) = Redraw::capture(|| {
            redraw_only(Some(id));
            assert_eq!(Redraw::capture(|| {}).1, Redraw::All);
        });
        assert!(request.includes(id));
        assert!(!request.includes(Id::unique()));
        assert_eq!(Redraw::capture(|| {}).1, Redraw::All);
        let (_, quiet) = Redraw::capture(|| redraw_only(None));
        assert!(!quiet.includes(id));
    }

    #[test]
    fn shared_batches_preserve_every_requested_window() {
        let a = Redraw::One(Id::unique());
        let b = Redraw::One(Id::unique());
        assert_eq!(a.merge(a), a);
        assert_eq!(a.merge(Redraw::None), a);
        assert_eq!(Redraw::None.merge(b), b);
        assert_eq!(a.merge(b), Redraw::All);
        for request in [a, b, Redraw::None] {
            assert_eq!(Redraw::All.merge(request), Redraw::All);
            assert_eq!(request.merge(Redraw::All), Redraw::All);
        }
    }
}
