//! Both pictures always get the full display rectangle. Move only the two
//! clipping rectangles so widgets never reflow underneath the pointer.
use super::Message;
use cosmic::iced::advanced::widget::{Tree, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Renderer as _, Shell, Widget, layout, renderer};
use cosmic::iced::{Color, Event, Length, Rectangle, Size, keyboard, mouse, touch, window};
use cosmic::{Element, Renderer, Theme};

pub(super) fn split<'a>(
    before: Element<'a, Message>,
    after: Element<'a, Message>,
) -> Element<'a, Message> {
    Element::new(Split([before, after].map(|scene| {
        let tree = Tree::new(&scene);
        (scene, tree)
    })))
}

// The two read-only pictures can contain identically named native controls.
// Iced moves named state between frames by ID across the entire window. Give
// each picture a private tree so neither can take the other's button state.
// Only the divider itself needs to retain state on a view rebuild.
struct Split<'a>([(Element<'a, Message>, Tree); 2]);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Drag {
    Mouse,
    Touch(touch::Finger),
}

struct State {
    position: f32,
    drag: Option<Drag>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            position: 0.5,
            drag: None,
        }
    }
}

impl State {
    fn move_to(&mut self, bounds: Rectangle, x: f32) {
        self.position = ((x - bounds.x) / bounds.width.max(1.)).clamp(0., 1.);
    }

    fn change(&mut self, event: &Event, cursor: mouse::Cursor, bounds: Rectangle) -> bool {
        match *event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if self.drag.is_none() && cursor.is_over(bounds) =>
            {
                self.drag = Some(Drag::Mouse);
                if let Some(p) = cursor.position() {
                    self.move_to(bounds, p.x);
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position })
                if self.drag == Some(Drag::Mouse) =>
            {
                self.move_to(bounds, position.x);
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Mouse(mouse::Event::CursorLeft)
                if self.drag == Some(Drag::Mouse) =>
            {
                self.drag = None;
            }
            Event::Touch(touch::Event::FingerPressed { id, position })
                if self.drag.is_none() && bounds.contains(position) =>
            {
                self.drag = Some(Drag::Touch(id));
                self.move_to(bounds, position.x);
            }
            Event::Touch(touch::Event::FingerMoved { id, position })
                if self.drag == Some(Drag::Touch(id)) =>
            {
                self.move_to(bounds, position.x);
            }
            Event::Touch(
                touch::Event::FingerLifted { id, .. } | touch::Event::FingerLost { id, .. },
            ) if self.drag == Some(Drag::Touch(id)) => self.drag = None,
            Event::Window(window::Event::Unfocused) => {
                self.drag = None;
                return false;
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(key),
                modifiers,
                ..
            }) if modifiers.is_empty() => {
                use keyboard::key::Named;
                self.position = match key {
                    Named::ArrowLeft => self.position - 0.05,
                    Named::ArrowRight => self.position + 0.05,
                    Named::Home => 0.,
                    Named::End => 1.,
                    _ => return false,
                }
                .clamp(0., 1.);
            }
            _ => return false,
        }
        true
    }
}

impl Widget<Message, Theme, Renderer> for Split<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn layout(
        &mut self,
        _: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let size = limits.max();
        let exact = layout::Limits::new(size, size);
        let layers = self
            .0
            .iter_mut()
            .map(|(picture, state)| picture.as_widget_mut().layout(state, renderer, &exact))
            .collect();
        layout::Node::with_children(size, layers)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        if state.change(event, cursor, layout.bounds()) {
            shell.capture_event();
            shell.request_redraw();
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        if tree.state.downcast_ref::<State>().drag.is_some() || cursor.is_over(layout.bounds()) {
            mouse::Interaction::ResizingHorizontally
        } else {
            mouse::Interaction::None
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(view) = bounds.intersection(viewport) else {
            return;
        };
        let left = tree.state.downcast_ref::<State>().position * bounds.width;
        let x = bounds.x + left;
        let clips = [
            Rectangle {
                width: left,
                ..bounds
            },
            Rectangle {
                x,
                width: bounds.width - left,
                ..bounds
            },
        ];
        for (i, child) in layout.children().enumerate() {
            if let Some(clip) = clips[i].intersection(&view) {
                renderer.with_layer(clip, |renderer| {
                    let (picture, state) = &self.0[i];
                    picture.as_widget().draw(
                        state,
                        renderer,
                        theme,
                        style,
                        child,
                        mouse::Cursor::Unavailable,
                        // Stacks open their own rendering layers. Each must
                        // inherit the visible half, even on the GPU renderer.
                        &clip,
                    )
                });
            }
        }

        // Paired light and dark edges keep the grip visible on either wallpaper.
        let y = bounds.center_y();
        renderer.with_layer(view, |renderer| {
            let mut rect = |x, y, width, height, radius: f32, color: Color| {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            x,
                            y,
                            width,
                            height,
                        },
                        border: cosmic::iced::Border {
                            radius: radius.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                    color,
                );
            };
            let ink = Color::from_rgba(0.04, 0.05, 0.08, 0.75);
            rect(x - 2., bounds.y, 4., bounds.height, 0., ink);
            rect(x - 1., bounds.y, 2., bounds.height, 0., Color::WHITE);
            rect(x - 16., y - 16., 32., 32., 16., ink);
            rect(x - 14., y - 14., 28., 28., 14., Color::WHITE);
            for offset in [-4., 0., 4.] {
                rect(x + offset - 1., y - 6., 2., 12., 1., ink);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmic::iced::Point;

    #[test]
    fn repeated_controls_on_both_sides_keep_independent_state() {
        let mut frame = crate::native_test::Native::new(Size::new(240., 120.));
        let picture = || {
            cosmic::widget::button::standard("Refresh")
                .id("same-button".into())
                .width(Length::Fill)
                .height(Length::Fill)
                .on_press(Message::Preview)
                .into()
        };
        for _ in 0..3 {
            let view = split(picture(), picture());
            assert!(frame.focus_stops(view).is_empty());
            frame.render(split(picture(), picture()), &cosmic::Theme::dark());
        }
    }

    #[test]
    fn keyboard_moves_the_divider_and_leaves_alt_left_for_back() {
        use keyboard::{Modifiers, key::Named};
        let area = Rectangle::new(Point::ORIGIN, Size::new(900., 600.));
        let mut state = State::default();
        let mut press = |name, modifiers| {
            let key = keyboard::Key::Named(name);
            let event = Event::Keyboard(keyboard::Event::KeyPressed {
                key: key.clone(),
                modified_key: key,
                physical_key: keyboard::key::Physical::Unidentified(
                    keyboard::key::NativeCode::Unidentified,
                ),
                location: keyboard::Location::Standard,
                modifiers,
                text: None,
                repeat: false,
            });
            (
                state.change(&event, mouse::Cursor::Unavailable, area),
                state.position,
            )
        };
        let plain = Modifiers::empty();
        assert_eq!(press(Named::ArrowLeft, Modifiers::ALT), (false, 0.5));
        assert_eq!(press(Named::ArrowLeft, plain), (true, 0.45));
        assert_eq!(press(Named::ArrowRight, plain), (true, 0.5));
        assert_eq!(press(Named::End, plain), (true, 1.));
        assert_eq!(press(Named::ArrowRight, plain), (true, 1.));
        assert_eq!(press(Named::Home, plain), (true, 0.));
    }

    #[test]
    fn a_drag_has_one_owner_and_cannot_be_left_running() {
        use touch::Event::*;
        let area = Rectangle::new(Point::new(10., 20.), Size::new(100., 80.));
        let a = touch::Finger(1);
        let b = touch::Finger(2);
        let mut state = State::default();
        let mut send = |event: touch::Event| {
            let captured = state.change(&Event::Touch(event), mouse::Cursor::Unavailable, area);
            (captured, state.position)
        };
        assert_eq!(
            send(FingerPressed {
                id: a,
                position: Point::new(30., 40.)
            }),
            (true, 0.2)
        );
        assert_eq!(
            send(FingerMoved {
                id: b,
                position: area.center()
            }),
            (false, 0.2)
        );
        assert_eq!(
            send(FingerMoved {
                id: a,
                position: Point::new(300., 40.)
            }),
            (true, 1.)
        );
        assert_eq!(
            send(FingerLost {
                id: a,
                position: area.center()
            }),
            (true, 1.)
        );
        assert!(state.drag.is_none());
        let cursor = mouse::Cursor::Available(area.center());
        assert!(state.change(
            &Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            cursor,
            area
        ));
        assert_eq!(state.position, 0.5);
        assert!(!state.change(&Event::Window(window::Event::Unfocused), cursor, area));
        assert!(state.drag.is_none());
    }
}
