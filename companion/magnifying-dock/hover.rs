// SPDX-License-Identifier: GPL-3.0-only
//! Delay disclosure until the pointer settles. Moving between the icon and the
//! preview must not dismiss it, nor should a delayed hover replace a click.
use super::*;
use std::time::{Duration, Instant};

const DWELL: Duration = Duration::from_millis(550);
const LEAVE: Duration = Duration::from_millis(520);
const SWITCH: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, Copy, Eq, Hash, PartialEq)]
pub struct Ticket {
    deadline: Instant,
    target: Option<u32>,
}

#[derive(Debug, Clone, Copy)]
pub enum Event {
    Slot(u32, bool),
    Surface(window::Id, bool),
    Elapsed(Ticket),
}

#[derive(Default, Clone, Debug)]
pub struct Hover {
    icon: Option<u32>,
    surface: Option<window::Id>,
    pending: Option<Ticket>,
}

impl Hover {
    pub(super) fn cancel_dwell(&mut self) {
        self.pending = None;
    }

    fn update(
        &mut self,
        event: Event,
        preview: Option<(u32, window::Id)>,
        now: Instant,
    ) -> Option<Ticket> {
        match event {
            Event::Slot(id, true) => self.icon = Some(id),
            Event::Slot(id, false) if self.icon == Some(id) => self.icon = None,
            Event::Surface(window, over) if preview.is_some_and(|(_, w)| w == window) => {
                self.surface = over.then_some(window);
            }
            Event::Elapsed(ticket) if self.pending == Some(ticket) && now >= ticket.deadline => {
                return self.pending.take();
            }
            _ => return None,
        }
        let current = preview.map(|(id, _)| id);
        let target = if preview.is_some_and(|(_, window)| self.surface == Some(window)) {
            current
        } else {
            self.icon
        };
        if current == target {
            self.pending = None;
        } else if self.pending.is_none_or(|ticket| ticket.target != target) {
            let delay = match (current, target) {
                (_, None) => LEAVE,
                (None, _) => DWELL,
                _ => SWITCH,
            };
            self.pending = Some(Ticket {
                deadline: now + delay,
                target,
            });
        }
        None
    }

    pub fn timer(&self) -> Subscription<Message> {
        let Some(ticket) = self.pending else {
            return Subscription::none();
        };
        Subscription::run_with(ticket, |ticket| {
            let ticket = *ticket;
            futures::stream::once(async move {
                tokio::time::sleep_until(ticket.deadline.into()).await;
                Message::Hover(Event::Elapsed(ticket))
            })
        })
    }
}

impl CosmicAppList {
    pub(super) fn preview(&self) -> Option<(u32, window::Id)> {
        match &self.popup {
            Some(Popup {
                dock_item,
                id,
                popup_type: PopupType::ToplevelList(c),
                ..
            }) if c.passive => Some((*dock_item, *id)),
            _ => None,
        }
    }

    // Keep the old surface until release, so pointer focus stays on the
    // icon through the press. Never interrupt a held or overflow popup.
    pub(super) fn dismiss_preview(&mut self) -> app::Task<Message> {
        if let Some((_, id)) = self.preview() {
            self.popup = None;
            return destroy_popup(id);
        }
        Task::none()
    }

    pub(super) fn hover_input(&mut self, event: Event) -> app::Task<Message> {
        let preview = self.preview();
        if (self.popup.is_some() && preview.is_none())
            || self.overflow_favorites_popup.is_some()
            || self.overflow_active_popup.is_some()
            || self.dnd_source.is_some()
            || self.dnd_offer.is_some()
        {
            self.hover = Hover::default();
            return Task::none();
        }
        let Some(ticket) = self.hover.update(event, preview, Instant::now()) else {
            return Task::none();
        };
        match (ticket.target, self.core.main_window_id()) {
            (Some(id), Some(parent)) => self.open_chooser(id, parent, true),
            _ if preview.is_some() => self.close_popups(),
            _ => Task::none(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crossing_an_icon_does_not_capture_a_window() {
        let mut hover = Hover::default();
        let now = Instant::now();
        hover.update(Event::Slot(2, true), None, now);
        let first = hover.pending.unwrap();
        assert_eq!(first.deadline, now + DWELL);
        hover.update(Event::Slot(3, true), None, now);
        hover.update(Event::Slot(2, false), None, now);
        let next = hover.pending.unwrap();
        assert_eq!(next.target, Some(3));
        assert_eq!(
            hover.update(Event::Elapsed(first), None, first.deadline),
            None
        );
        hover.update(Event::Slot(3, false), None, now);
        assert_eq!(
            hover.update(Event::Elapsed(next), None, next.deadline),
            None
        );
        assert_eq!(hover.pending, None);
    }

    #[test]
    fn a_queued_hover_cannot_replace_an_explicit_click() {
        let mut hover = Hover::default();
        let now = Instant::now();
        hover.update(Event::Slot(2, true), None, now);
        let ticket = hover.pending.unwrap();
        hover.cancel_dwell();
        assert_eq!(
            hover.update(Event::Elapsed(ticket), None, ticket.deadline),
            None
        );
    }

    #[test]
    fn pointer_can_cross_the_gap_in_either_direction() {
        let window = window::Id::unique();
        let preview = Some((7, window));
        let now = Instant::now();
        let mut hover = Hover::default();
        hover.update(Event::Slot(7, true), None, now);
        let open = hover.pending.unwrap();
        assert_eq!(
            hover.update(Event::Elapsed(open), None, open.deadline),
            Some(open)
        );
        let now = open.deadline;
        hover.update(Event::Slot(7, false), preview, now);
        let close = hover.pending.unwrap();
        assert_eq!(close.deadline, now + LEAVE);
        hover.update(Event::Surface(window, true), preview, now);
        assert_eq!(
            hover.update(Event::Elapsed(close), preview, close.deadline),
            None
        );
        hover.update(Event::Surface(window, false), preview, now);
        hover.update(Event::Slot(7, true), preview, now);
        assert_eq!(hover.pending, None);
        hover.update(Event::Slot(8, true), preview, now);
        let switch = hover.pending.unwrap();
        assert_eq!(switch.deadline, now + SWITCH);
        assert_eq!(switch.target, Some(8));
        hover.update(Event::Slot(8, false), preview, now);
        let close = hover.pending.unwrap();
        assert_eq!(
            hover.update(Event::Elapsed(close), preview, close.deadline),
            Some(close)
        );
        assert_eq!(close.target, None);
    }
}
