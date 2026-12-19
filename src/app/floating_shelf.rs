//! A small on-demand layer above normal windows. A drag must start on
//! this connection for the compositor to route data directly to another app.
use super::*;
use crate::activity_island::floating::{Action, List, WIDTH};
use cosmic::iced::platform_specific::shell::commands::layer_surface::set_size;

// Leave the top row of the destination window available for navigation.
const TOOLBAR_CLEARANCE: i32 = 70;

pub(super) struct FloatingShelf {
    pub id: window::Id,
    pub output: Option<crate::displays::WlOutput>,
    pub list: List,
}

impl Cards {
    pub(super) fn escape_floating_shelf(&mut self) -> Task<Message> {
        if let Some(shelf) = self.floating_shelf.as_mut().filter(|s| s.list.dragging) {
            return Task::batch([
                shelf.list.cancel_drag(),
                set_keyboard_interactivity(shelf.id, KeyboardInteractivity::OnDemand),
            ]);
        }
        if let Some(shelf) = self.floating_shelf.as_ref().filter(|s| s.list.editing()) {
            return self.floating_shelf_action(shelf.id, List::back());
        }
        self.close_floating_shelf()
    }

    pub(super) fn close_floating_shelf(&mut self) -> Task<Message> {
        let Some(mut shelf) = self.floating_shelf.take() else {
            return Task::none();
        };
        let close = edge::destroy(shelf.id);
        if shelf.list.dragging {
            shelf.list.cancel_drag().chain(close)
        } else {
            close
        }
    }

    pub(super) fn open_floating_shelf(&mut self, name: &str, list: List) -> Task<Message> {
        if !self.config.activity_island.shelf
            || self.rain.lifecycle.locked
            || self.rain.lifecycle.sleeping
        {
            return Task::none();
        }
        let output = self
            .displays
            .outputs()
            .iter()
            .find(|o| o.info.name.as_deref() == Some(name))
            .or(self.selected_output.as_ref())
            .map(|o| o.handle.clone());
        if let Some(open) = &self.floating_shelf {
            if open.list.editing() || open.list.dragging {
                return Task::none();
            }
            if open.output == output && !list.requested_tools() {
                return self.floating_shelf_action(open.id, Action::Refresh);
            }
        }
        let close = self.close_floating_shelf();
        let id = window::Id::unique();
        let create = get_layer_surface(SctkLayerSurfaceSettings {
            id,
            output: output.clone().map(IcedOutput::Output).unwrap_or_default(),
            layer: Layer::Top,
            anchor: Anchor::TOP | Anchor::RIGHT,
            margin: IcedMargin {
                top: TOOLBAR_CLEARANCE,
                right: 16,
                ..Default::default()
            },
            size: Some((Some(WIDTH), Some(list.height()))),
            keyboard_interactivity: KeyboardInteractivity::OnDemand,
            exclusive_zone: 0,
            namespace: "halcyon-floating-shelf".into(),
            ..Default::default()
        });
        self.floating_shelf = Some(FloatingShelf { id, output, list });
        let read = self.floating_shelf_action(id, Action::Refresh);
        close.chain(create).chain(read)
    }

    pub(super) fn floating_shelf_action(
        &mut self,
        id: window::Id,
        action: Action,
    ) -> Task<Message> {
        let Some(shelf) = self.floating_shelf.as_mut().filter(|s| s.id == id) else {
            return Task::none();
        };
        match action {
            Action::Close => self.close_floating_shelf(),
            Action::Refresh => {
                let load = shelf.list.refresh();
                cosmic::task::future(async move { Message::FloatingShelf(id, load.await) })
            }
            Action::Loaded(..) | Action::Tools(_) => {
                let before = shelf.list.size();
                let task = match action {
                    Action::Loaded(rev, result) => {
                        if !shelf.list.loaded(rev, result) {
                            return Task::none();
                        }
                        shelf.list.tools_ready()
                    }
                    Action::Tools(edit) => shelf.list.tools(edit),
                    _ => unreachable!(),
                }.map(move |value| cosmic::Action::App(Message::FloatingShelf(id, value)));
                let [width, height] = shelf.list.size();
                if [width, height] == before {
                    task
                } else {
                    Task::batch([set_size(id, Some(width), Some(height)), task])
                }
            }
            Action::Copy(index) => shelf.list.copy(index),
            Action::Dragging(dragging) if shelf.list.dragging != dragging => {
                // Files can still have the keyboard when a row is grabbed.
                // Route Escape here just until the pointer is released.
                shelf.list.dragging = dragging;
                let mode = if dragging {
                    KeyboardInteractivity::Exclusive
                } else {
                    KeyboardInteractivity::OnDemand
                };
                set_keyboard_interactivity(id, mode)
            }
            Action::Dragging(_) => Task::none(),
        }
    }
}
