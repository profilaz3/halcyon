//! Scope only the blanket repaint that follows a message batch (ADR 0039).
use crate::core::window::Id;
use std::cell::Cell;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Redraw {
    All,
    /// Only these windows, or none at all.
    Only(Vec<Id>),
}

thread_local! {
    // The Program trait has no repaint return value. Capture a hint only
    // while calling update, never while polling its tasks or subscriptions.
    static REQUEST: Cell<Option<Redraw>> = const { Cell::new(None) };
}

/// Limit this synchronous update's automatic repaint to one window. Call it
/// once for each window the message changed, or pass None when the message
/// has no visible effect. An unmarked message keeps the usual repaint of
/// every window. This never cancels input, layout, animation or compositor
/// requests.
pub fn redraw_only(window: Option<Id>) {
    let target = Redraw::Only(window.into_iter().collect());
    REQUEST.set(Some(match REQUEST.take() {
        Some(request) => request.merge(target),
        None => target,
    }));
}

impl Redraw {
    pub(crate) const NONE: Self = Self::Only(Vec::new());

    pub(crate) fn capture<T>(update: impl FnOnce() -> T) -> (T, Self) {
        let previous = REQUEST.take();
        let value = update();
        let target = REQUEST.replace(previous).unwrap_or(Self::All);
        (value, target)
    }

    pub(crate) fn merge(self, other: Self) -> Self {
        match (self, other) {
            (Self::Only(mut windows), Self::Only(more)) => {
                for id in more {
                    if !windows.contains(&id) {
                        windows.push(id);
                    }
                }
                Self::Only(windows)
            }
            _ => Self::All,
        }
    }

    pub(crate) fn includes(&self, id: Id) -> bool {
        match self {
            Self::All => true,
            Self::Only(windows) => windows.contains(&id),
        }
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
        let [first, second, third] = [(); 3].map(|()| Id::unique());
        let (a, b) = (Redraw::Only(vec![first]), Redraw::Only(vec![second]));
        assert_eq!(a.clone().merge(a.clone()), a);
        assert_eq!(a.clone().merge(Redraw::NONE), a);
        assert_eq!(Redraw::NONE.merge(b.clone()), b);
        let both = a.clone().merge(b.clone());
        assert!(both.includes(first) && both.includes(second));
        assert!(!both.includes(third));
        for request in [a, b, both, Redraw::NONE] {
            assert_eq!(Redraw::All.merge(request.clone()), Redraw::All);
            assert_eq!(request.merge(Redraw::All), Redraw::All);
        }
    }

    #[test]
    fn one_update_can_name_several_windows() {
        let [first, second, third] = [(); 3].map(|()| Id::unique());
        let (_, request) = Redraw::capture(|| {
            redraw_only(None);
            redraw_only(Some(first));
            redraw_only(Some(second));
        });
        assert!(request.includes(first) && request.includes(second));
        assert!(!request.includes(third));
    }
}
