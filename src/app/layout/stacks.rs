//! A stack is one placement slot. Its front page keeps its own native surface,
//! input targets and widget identity. Hidden pages retain their providers.
use super::*;
mod controls;
#[cfg(test)]
mod tests;
use crate::layout::{self as geometry, EDGE_GAPS};

const STRIP: f32 = 34.;
const MIN_DRAG: f32 = 12.;
const WHEEL_DISTANCE: f32 = 42.;
const WHEEL_PAUSE: Duration = Duration::from_millis(180);

#[derive(Debug, Clone, Copy)]
pub enum StackAction {
    Step(i8),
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

#[derive(Default)]
pub(in crate::app) struct StackPlayback {
    automatic_music: bool,
    wheel: Option<(Widget, Instant, f32)>,
}

impl StackPlayback {
    // A wheel notch means one page. Pixel deltas need a threshold so a small
    // touchpad movement or momentum tail doesn't skip several pages.
    fn step(&mut self, owner: Widget, delta: mouse::ScrollDelta, now: Instant) -> i8 {
        let y = match delta {
            mouse::ScrollDelta::Lines { y, .. } => y,
            mouse::ScrollDelta::Pixels { y, .. } => {
                let previous = self.wheel.filter(|(w, time, _)| {
                    *w == owner && now.saturating_duration_since(*time) < WHEEL_PAUSE
                });
                if previous.is_some_and(|(_, _, distance)| distance == 0.) {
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
        if self.stack_for(widget).is_some() {
            KeyboardInteractivity::OnDemand
        } else {
            KeyboardInteractivity::None
        }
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

    pub(in crate::app) fn arrange_slot(&self, widget: Widget) -> bool {
        self.arranging_widget(widget) && self.slot_owner(widget) == widget
    }

    pub(super) fn stack_size(&self, stack: &WidgetStack) -> [f32; 2] {
        let screen = self.widget_screen(stack.members[0]);
        let mut size = stack.size;
        for &widget in &stack.members {
            let min = geometry::minimum_size(widget);
            size[0] = size[0].max(min[0]);
            size[1] = size[1].max(min[1] + STRIP);
        }
        [0, 1].map(|axis| size[axis].min((screen[axis] - 2. * EDGE_GAPS[axis]).max(1.)))
    }

    pub(super) fn stack_content_size(size: [f32; 2]) -> [f32; 2] {
        [size[0], (size[1] - STRIP).max(1.)]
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
                .find(|&w| self.widget_id(w) == id && self.page_visible(w))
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
            || self.note_lifted()
            || self.interacting_tool.is_some()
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
                let Some(index) = pages.iter().position(|w| *w == current) else {
                    return Task::none();
                };
                let next =
                    (index as isize + isize::from(direction)).rem_euclid(pages.len() as isize);
                stacks[i].selected = pages[next as usize];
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
            // Keep edges free for ordinary placement and near misses.
            [pointer.x, pointer.y]
                .into_iter()
                .enumerate()
                .all(|(axis, value)| {
                    let inset = (b.size[axis] * 0.16).min(48.);
                    (b.at[axis] + inset..=b.at[axis] + b.size[axis] - inset).contains(&value)
                })
        })
    }

    pub(super) fn join_stack(&mut self, member: Widget, owner: Widget) {
        let b = self.arrange_box(owner);
        if let Some(stack) = self
            .layout_editor
            .stacks
            .iter_mut()
            .find(|s| s.members.contains(&owner))
        {
            stack.members.push(member);
            stack.selected = member;
        } else {
            self.layout_editor.stacks.push(WidgetStack {
                members: vec![owner, member],
                selected: member,
                position: geometry::encode(b.at, b.size, self.screen_size),
                size: b.size,
                follow_music: false,
            });
        }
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
