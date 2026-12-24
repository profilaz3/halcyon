//! Route desktop input and window events to the active surfaces.
use super::*;
use cosmic::iced::{Event, event, keyboard, mouse};

impl Cards {
    pub(super) fn window_events(&self) -> Subscription<Message> {
        // Replacing an iced subscription cancels its queued events. The
        // output listener must survive an unplug that changes every widget
        // ID while the announcement for a reconnect is already in flight.
        let windows = event::listen_with(geometry);
        let targets = (
            self.ids,
            self.sidebar.drag.is_some(),
            self.layout_editor.active,
            self.sidebar.focus.is_some(),
            self.menu.map(|(id, _)| id),
            self.note_typing_surface(),
            self.interacting_tool.map(|widget| self.surface_of(widget)),
            self.reading_window.map(|(id, _)| id),
            // Never open together, and they take the same input.
            self.peek
                .as_ref()
                .map(|p| p.id)
                .or(self.look_switcher.as_ref().map(|s| s.id)),
            self.floating_shelf.as_ref().map(|s| s.id),
        );
        let input = event::listen_with(input)
            .with(targets)
            .filter_map(|(targets, message)| {
                let (
                    ids,
                    dragging,
                    arranging,
                    drawer_keys,
                    menu,
                    note,
                    interacting,
                    reading,
                    peek,
                    shelf,
                ) = targets;
                match &message {
                    Message::PeekEscape(id) => {
                        (Some(*id) == peek || Some(*id) == shelf).then_some(message)
                    }
                    Message::KeyInput(id, key, modifiers) => {
                        if Some(*id) == reading || Some(*id) == peek || Some(*id) == shelf {
                            return Some(message);
                        }
                        if arranging {
                            Some(Message::SurfaceInput(
                                *id,
                                Box::new(Message::LayoutKey(key.clone(), modifiers.shift())),
                            ))
                        } else {
                            ((drawer_keys && *id == ids[2])
                                || Some(*id) == menu
                                || Some(*id) == interacting
                                || (ids.contains(id) && layout::stack_key(key).is_some()))
                            .then_some(message)
                        }
                    }
                    Message::Unfocused(id) => {
                        if Some(*id) == peek {
                            return Some(message);
                        }
                        if arranging {
                            Some(Message::SurfaceInput(
                                *id,
                                Box::new(Message::LayoutCancelDrag),
                            ))
                        } else {
                            (Some(*id) == note || Some(*id) == interacting).then_some(message)
                        }
                    }
                    Message::PointerLeft(id) => {
                        if Some(*id) == note {
                            Some(message)
                        } else {
                            // Treated as before: plain pointer motion.
                            let event = mouse::Event::CursorLeft;
                            ((arranging && *id == ids[5]) || *id == ids[2] || *id == ids[3])
                                .then_some(Message::Pointer(*id, event))
                        }
                    }
                    Message::SurfaceClosed(id) => (Some(*id) == menu
                        || Some(*id) == reading
                        || Some(*id) == peek
                        || Some(*id) == shelf)
                        .then_some(message),
                    Message::Pointer(id, event) => {
                        // Ignore motion over ordinary cards, but finish drags released elsewhere.
                        let released =
                            matches!(event, mouse::Event::ButtonReleased(mouse::Button::Left));
                        (*id == ids[2]
                            || *id == ids[3]
                            || (arranging && *id == ids[5])
                            || ((dragging || arranging) && released))
                            .then_some(message)
                    }
                    Message::LayoutKey(..) | Message::LayoutCancelDrag => {
                        arranging.then_some(message)
                    }
                    _ => Some(message),
                }
            });
        Subscription::batch([windows, input])
    }
}

fn geometry(event: Event, _: event::Status, id: window::Id) -> Option<Message> {
    match event {
        Event::Window(window::Event::Opened { size, .. })
        | Event::Window(window::Event::Resized(size)) => Some(Message::SurfaceResized(id, size)),
        Event::PlatformSpecific(event::PlatformSpecific::Wayland(
            event::wayland::Event::Output(event, output),
        )) => Some(Message::OutputChanged(event, output)),
        _ => None,
    }
}

fn input(event: Event, status: event::Status, id: window::Id) -> Option<Message> {
    match event {
        Event::Mouse(mouse::Event::WheelScrolled { delta }) if status == event::Status::Ignored => {
            Some(Message::StackWheel(id, delta))
        }
        Event::Mouse(event) => {
            match event {
                mouse::Event::CursorMoved { position } => {
                    if let Ok(mut pointer) = POINTER.lock() {
                        *pointer = Some((id, position));
                    }
                    if let Ok(mut moved) = restart::POINTER_MOVED.lock() {
                        *moved = Some(Instant::now());
                    }
                }
                mouse::Event::CursorLeft => {
                    return Some(Message::PointerLeft(id));
                }
                _ => {}
            }
            Some(Message::Pointer(id, event))
        }
        Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. })
            if status == event::Status::Ignored =>
        {
            Some(Message::KeyInput(id, key, modifiers))
        }
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::Escape),
            ..
        }) => Some(Message::PeekEscape(id)),
        Event::Window(window::Event::Unfocused) => Some(Message::Unfocused(id)),
        Event::Window(window::Event::Closed) => Some(Message::SurfaceClosed(id)),
        _ => None,
    }
}
