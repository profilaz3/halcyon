//! One placement slot and native surface per stack. Keeping the window while
//! changing pages preserves pointer and keyboard focus. Each page still owns
//! its controls, input regions and widget identity.
use super::*;
mod controls;
mod swipe;
#[cfg(test)]
mod tests;
use crate::config::stacks::{self as groups, MIN_DRAG};
use crate::layout as geometry;

const WHEEL_DISTANCE: f32 = 42.;
const WHEEL_PAUSE: Duration = Duration::from_millis(180);

#[derive(Debug, Clone, Copy)]
pub enum StackAction {
    Step(i8),
    Show(Widget),
    Wheel(mouse::ScrollDelta),
    Separate,
    FollowMusic(bool),
}

pub(in crate::app) fn stack_key(key: &keyboard::Key) -> Option<StackAction> {
    use keyboard::key::Named;
    match key {
        keyboard::Key::Named(Named::PageUp) => Some(StackAction::Step(-1)),
        keyboard::Key::Named(Named::PageDown) => Some(StackAction::Step(1)),
        _ => None,
    }
}

/// When a smaller output needs a tighter column, edit the rectangle people
/// can see. Keep the original preferences for every axis they leave alone.
pub(super) struct StackFit {
    members: Vec<Widget>,
    saved_at: [f32; 2],
    saved_size: [f32; 2],
    shown_at: [f32; 2],
    shown_size: [f32; 2],
}

impl StackFit {
    pub(super) fn show(stack: &mut WidgetStack, card: Card, screen: [f32; 2]) -> Self {
        let shown_at = geometry::encode(card.at, card.size, screen);
        Self {
            members: stack.members.clone(),
            saved_at: std::mem::replace(&mut stack.position, shown_at),
            saved_size: std::mem::replace(&mut stack.size, card.size),
            shown_at,
            shown_size: card.size,
        }
    }

    pub(super) fn restore(&self, stacks: &mut [WidgetStack]) {
        let Some(group) = stacks
            .iter_mut()
            .find(|group| group.members == self.members)
        else {
            return;
        };
        for axis in 0..2 {
            if group.position[axis] == self.shown_at[axis] {
                group.position[axis] = self.saved_at[axis];
            }
            if group.size[axis] == self.shown_size[axis] {
                group.size[axis] = self.saved_size[axis];
            }
        }
    }
}

#[derive(Default)]
pub(in crate::app) struct StackPlayback {
    automatic_music: bool,
    hosts: std::collections::BTreeSet<Widget>,
    wheel: Option<(Widget, Instant, f32)>,
}

impl StackPlayback {
    // A wheel notch means one page. Pixel deltas need a threshold so a small
    // touchpad movement or momentum tail doesn't skip several pages.
    fn step(&mut self, owner: Widget, delta: mouse::ScrollDelta, now: Instant) -> i8 {
        let dominant = |x: f32, y: f32| if x.abs() > y.abs() { x } else { y };
        let y = match delta {
            mouse::ScrollDelta::Lines { x, y } => dominant(x, y),
            mouse::ScrollDelta::Pixels { x, y } => {
                let y = dominant(x, y);
                if !y.is_finite() || y == 0. {
                    return 0;
                }
                let previous = self.wheel.filter(|(w, time, _)| {
                    *w == owner && now.saturating_duration_since(*time) < WHEEL_PAUSE
                });
                if previous.is_some_and(|(_, _, distance)| distance == 0.) {
                    // Momentum can outlast the pause. Require a real gap
                    // between gestures, including after their last event.
                    self.wheel = Some((owner, now, 0.));
                    return 0;
                }
                let sum = previous.map_or(y, |(_, _, distance)| distance + y);
                if sum.abs() < WHEEL_DISTANCE {
                    self.wheel = Some((owner, now, sum));
                    return 0;
                }
                self.wheel = Some((owner, now, 0.));
                sum
            }
        };
        if y > 0. {
            -1
        } else if y < 0. {
            1
        } else {
            0
        }
    }
}

impl Cards {
    pub(in crate::app) fn widget_keyboard(&self, widget: Widget) -> KeyboardInteractivity {
        // COSMIC chooses the target on pointer-down. A mode change on release
        // would show a caret but leave the first keystrokes in the previous app.
        if widget == Widget::Scratchpad || self.stack_for(widget).is_some() {
            KeyboardInteractivity::OnDemand
        } else {
            KeyboardInteractivity::None
        }
    }
    pub(in crate::app) fn stack_editing(&self, owner: Widget) -> bool {
        let page = self.stack_page(owner);
        self.interacting_tool == Some(page)
            || (page == Widget::Notes && self.note_lifted() && self.peek_note_surface().is_none())
    }

    /// The slot can become a stack or a single card without changing size.
    /// In that case Wayland keeps the window and its old keyboard mode.
    pub(super) fn sync_stack_hosts(&mut self) -> Task<Message> {
        if self.stacks().is_empty() && self.stack_playback.hosts.is_empty() {
            return Task::none();
        }
        let hosts = self
            .stacks()
            .iter()
            .filter_map(|s| {
                let mut members = self.stack_members(s);
                let first = members.next()?;
                members.next().map(|_| first)
            })
            .collect::<std::collections::BTreeSet<_>>();
        let previous = std::mem::replace(&mut self.stack_playback.hosts, hosts);
        let mut tasks = Vec::new();
        for &widget in previous.symmetric_difference(&self.stack_playback.hosts) {
            if !self.stack_editing(widget) {
                tasks.push(set_keyboard_interactivity(
                    self.widget_id(widget),
                    self.widget_keyboard(widget),
                ));
            }
            if widget.is_tool() && !self.stack_playback.hosts.contains(&widget) {
                tasks.push(set_input_zone(
                    self.widget_id(widget),
                    &self.card_input_rects(widget),
                ));
            }
        }
        Task::batch(tasks)
    }

    fn stacks(&self) -> &[WidgetStack] {
        if self.layout_editor.active && self.layout_editor.pinning.is_none() {
            &self.layout_editor.stacks
        } else {
            &self.config.widget_stacks
        }
    }

    fn member_available(&self, widget: Widget) -> bool {
        self.config.widget_visible(widget) && self.widget_available(widget)
    }

    // Only the first enabled member's monitor owns the slot. Widgets pinned
    // elsewhere remain independent and come back when the outputs match.
    fn stack_members<'a>(&'a self, stack: &'a WidgetStack) -> impl Iterator<Item = Widget> + 'a {
        let owner = stack
            .members
            .iter()
            .copied()
            .find(|&w| self.member_available(w));
        stack.members.iter().copied().filter(move |&w| {
            self.member_available(w)
                && owner.is_some_and(|first| self.same_widget_display(first, w))
        })
    }

    pub(in crate::app) fn stack_for(&self, widget: Widget) -> Option<&WidgetStack> {
        let stack = self.stacks().iter().find(|s| s.members.contains(&widget))?;
        (self.stack_members(stack).nth(1).is_some()
            && self.stack_members(stack).any(|w| w == widget))
        .then_some(stack)
    }

    pub(in crate::app) fn slot_owner(&self, widget: Widget) -> Widget {
        self.stack_for(widget)
            .and_then(|s| self.stack_members(s).next())
            .unwrap_or(widget)
    }

    pub(in crate::app) fn stack_page(&self, widget: Widget) -> Widget {
        let Some(stack) = self.stack_for(widget) else {
            return widget;
        };
        let selected = if self.stack_playback.automatic_music
            && stack.follow_music
            && !self.layout_editor.active
            && self.stack_members(stack).any(|w| w == Widget::Music)
        {
            Widget::Music
        } else {
            stack.selected
        };
        self.stack_members(stack)
            .find(|&w| w == selected)
            .or_else(|| self.stack_members(stack).next())
            .unwrap_or(widget)
    }

    pub(in crate::app) fn page_visible(&self, widget: Widget) -> bool {
        self.stack_page(widget) == widget
    }

    /// Whether `widget` has a card of its own on the display being arranged,
    /// drawn or waiting for room.
    pub(super) fn arranged_slot(&self, widget: Widget) -> bool {
        self.arranging_widget(widget) && self.slot_owner(widget) == widget
    }

    /// Whether Arrange draws a card for `widget`.
    pub(in crate::app) fn arrange_slot(&self, widget: Widget) -> bool {
        self.arranged_slot(widget) && !self.layout_editor.waiting.contains(&widget)
    }

    pub(super) fn stack_minimum_height(&self, widget: Widget) -> Option<f32> {
        let stack = self.stack_for(widget)?;
        Some(groups::minimum_size(self.stack_members(stack))[1])
    }

    pub(super) fn stack_size(&self, stack: &WidgetStack) -> [f32; 2] {
        let screen =
            self.widget_screen(self.stack_members(stack).next().unwrap_or(stack.members[0]));
        groups::fitted_size(self.stack_members(stack), stack.size, screen)
    }

    pub(in crate::app) fn stack_music_transition(&mut self, was_playing: bool, playing: bool) {
        if !playing {
            self.stack_playback.automatic_music = false;
        } else if !was_playing
            && !self.layout_editor.active
            && self.interacting_tool.is_none()
            && !self.note_lifted()
            && self.menu.is_none()
            && self
                .stack_for(Widget::Music)
                .is_some_and(|stack| stack.follow_music)
        {
            self.stack_playback.automatic_music = true;
        }
    }

    // Observe uncaptured wheel events once, after the child widget has had a
    // chance to handle its own scrollable content.
    pub(in crate::app) fn stack_wheel(
        &mut self,
        id: window::Id,
        delta: mouse::ScrollDelta,
    ) -> Task<Message> {
        if !self.output_known || self.stacks().is_empty() {
            return Task::none();
        }
        let target = if self.layout_editor.active && id == self.ids[5] {
            let pointer = self.layout_editor.pointer;
            Widget::ALL.into_iter().find(|&w| {
                if !self.arrange_slot(w) || self.stack_for(w).is_none() {
                    return false;
                }
                let slot = self.arrange_box(w);
                [pointer.x, pointer.y]
                    .into_iter()
                    .enumerate()
                    .all(|(axis, pos)| {
                        (slot.at[axis]..slot.at[axis] + slot.size[axis]).contains(&pos)
                    })
            })
        } else if !self.layout_editor.active {
            Widget::ALL
                .into_iter()
                .find(|&w| self.widget_id(w) == id && self.slot_owner(w) == w)
                .map(|owner| self.stack_page(owner))
        } else {
            None
        };
        match target {
            Some(widget) => self.stack_action(widget, StackAction::Wheel(delta)),
            None => Task::none(),
        }
    }

    pub(in crate::app) fn stack_action(
        &mut self,
        widget: Widget,
        action: StackAction,
    ) -> Task<Message> {
        if self.layout_editor.drag.is_some()
            || self.layout_editor.confirm_discard
            || self.layout_editor.aside
            || self.layout_editor.pinning.is_some()
            || self.menu.is_some()
            || self.stack_editing(widget)
        {
            return Task::none();
        }
        let Some(stack) = self.stack_for(widget) else {
            return Task::none();
        };
        let owner = self.slot_owner(widget);
        let pages: Vec<_> = self.stack_members(stack).collect();
        let current = self.stack_page(widget);
        let mut stacks = self.stacks().to_vec();
        let Some(i) = stacks.iter().position(|s| s.members.contains(&widget)) else {
            return Task::none();
        };
        let action = if let StackAction::Wheel(delta) = action {
            StackAction::Step(self.stack_playback.step(owner, delta, Instant::now()))
        } else {
            action
        };
        match action {
            StackAction::Step(0) => return Task::none(),
            StackAction::Step(direction) => {
                let Some(next) = groups::step(&pages, current, direction) else {
                    return Task::none();
                };
                stacks[i].selected = next;
            }
            StackAction::Show(target) if pages.contains(&target) && target != current => {
                stacks[i].selected = target;
            }
            StackAction::Separate => {
                stacks.remove(i);
            }
            StackAction::FollowMusic(on) if pages.contains(&Widget::Music) => {
                stacks[i].follow_music = on
            }
            _ => return Task::none(),
        }
        if self.layout_editor.active {
            let before = self.layout_editor.state();
            self.layout_editor.stacks = stacks;
            if pages.contains(&Widget::Music) {
                self.stack_playback.automatic_music = false;
            }
            self.layout_editor.selected = Some(owner);
            self.layout_editor.remember(before);
            self.commit_arrange();
            return Task::none();
        }
        if !self.page_visible(widget) {
            return Task::none();
        }
        let saved = crate::config::with_nonblocking_locks(|| {
            crate::desktop::actions::in_action("Widget stack", || self.config.save_stacks(&stacks))
        });
        match saved {
            Ok(config) => {
                if pages.contains(&Widget::Music) {
                    self.stack_playback.automatic_music = false;
                }
                self.apply_config(config)
            }
            Err(error) => {
                self.raise_notice(
                    "Couldn’t change the stack",
                    "Your previous layout is still in place.",
                    error,
                    Some(Message::Stack(widget, action)),
                );
                Task::none()
            }
        }
    }

    pub(super) fn stack_drop_target(&self) -> Option<Widget> {
        let drag = self.layout_editor.drag.as_ref()?;
        let pointer = self.layout_editor.pointer;
        if drag.resize
            || pointer.distance(Point::from(drag.start)) < MIN_DRAG
            || self
                .stacks()
                .iter()
                .any(|s| s.members.contains(&drag.widget))
        {
            return None;
        }
        Widget::ALL.into_iter().find(|&w| {
            if w == drag.widget
                || !self.arrange_slot(w)
                || (self.stack_for(w).is_none()
                    && self.stacks().iter().any(|s| s.members.contains(&w)))
            {
                return false;
            }
            let b = self.arrange_box(w);
            groups::inside_target([pointer.x, pointer.y], b.at, b.size)
        })
    }

    pub(super) fn join_stack(&mut self, member: Widget, owner: Widget) {
        let b = self.arrange_box(owner);
        groups::join(
            &mut self.layout_editor.stacks,
            member,
            owner,
            geometry::encode(b.at, b.size, self.screen_size),
            b.size,
        );
        self.layout_editor.selected = Some(owner);
        self.set_stack_box(owner, b.at, b.size);
    }

    pub(super) fn set_stack_box(&mut self, owner: Widget, point: [f32; 2], size: [f32; 2]) {
        let Some(mut stack) = self.stack_for(owner).cloned() else {
            return;
        };
        stack.size = size;
        let size = self.stack_size(&stack);
        if let Some(stack) = self
            .layout_editor
            .stacks
            .iter_mut()
            .find(|s| s.members.contains(&owner))
        {
            stack.size = size;
            stack.position = geometry::encode(point, size, self.screen_size);
        }
    }

    pub(super) fn settle_stack(&mut self, owner: Widget, before: &LayoutState) -> bool {
        let slot = self.arrange_box(owner);
        let other: Vec<_> = Widget::ALL
            .into_iter()
            .filter(|&w| w != owner && self.arrange_slot(w))
            .map(|w| {
                let b = self.arrange_box(w);
                [b.at[0], b.at[1], b.size[0], b.size[1]]
            })
            .collect();
        let Some(at) = geometry::free_spot(slot.at, slot.size, &other, self.screen_size) else {
            self.layout_editor.restore(before.clone());
            self.layout_editor.error =
                Some("No room for this stack. Move another widget or make it smaller.".into());
            return false;
        };
        self.set_stack_box(owner, at, slot.size);
        true
    }
}
