//! Hit-test the scaled part frames reported by the renderer. A split layout
//! and a compacted card never need a second, approximate layout algorithm.
use super::*;
use crate::recipes::{Part, Recipe};
use crate::settings::recipes::Message as Edit;
use cosmic::iced::advanced::widget::{Operation, tree};
use cosmic::iced::advanced::{Clipboard, Shell};
use cosmic::iced::{Event, Point, keyboard, touch};
use cosmic::{Renderer, Theme};

pub(in crate::settings::view) fn builder(
    child: Element<'static, Message>,
    size: [f32; 2],
    height: f32,
    recipe: &Recipe,
    selected: Option<Part>,
    enabled: bool,
) -> Element<'static, Message> {
    let sample = Sample {
        tree: Tree::new(&child),
        child,
        height,
        source: Some(size.into()),
    };
    Element::new(Parts {
        sample,
        targets: Frames {
            ids: recipe
                .parts
                .iter()
                .map(|p| (*p, cosmic::widget::Id::new(format!("builder-part-{p:?}"))))
                .collect(),
            regions: Vec::new(),
        },
        selected,
        enabled,
    })
}

struct Frames {
    ids: Vec<(Part, cosmic::widget::Id)>,
    regions: Vec<(Part, Rectangle)>,
}

impl Operation for Frames {
    fn traverse(&mut self, f: &mut dyn FnMut(&mut dyn Operation)) {
        f(self);
    }

    fn container(&mut self, id: Option<&cosmic::widget::Id>, bounds: Rectangle) {
        if let Some((part, _)) = self.ids.iter().find(|(_, name)| Some(name) == id) {
            self.regions.push((*part, bounds));
        }
    }
}

struct Parts {
    sample: Sample<'static>,
    targets: Frames,
    selected: Option<Part>,
    enabled: bool,
}

#[derive(Default)]
struct State {
    dragging: Option<(Part, Option<touch::Finger>)>,
    over: Option<Part>,
}

impl Parts {
    fn target(&self, at: Point, bounds: Rectangle, viewport: Rectangle) -> Option<Part> {
        if !self.enabled || !bounds.contains(at) || !viewport.contains(at) {
            return None;
        }
        let point = Point::new(at.x - bounds.x, at.y - bounds.y);
        self.targets
            .regions
            .iter()
            .filter(|(_, area)| {
                point.x >= area.x
                    && point.x <= area.x + area.width
                    && (point.y - area.center_y()).abs() <= (area.height * 0.5 + 3.).max(6.)
            })
            .min_by(|(_, a), (_, b)| {
                (point.y - a.center_y())
                    .abs()
                    .total_cmp(&(point.y - b.center_y()).abs())
            })
            .map(|(part, _)| *part)
    }
}

impl Widget<Message, Theme, Renderer> for Parts {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn size(&self) -> Size<Length> {
        self.sample.size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let node = self.sample.layout(tree, renderer, limits);
        let original = Layout::new(&node).children().next().unwrap();
        let scale = node.size().width / original.bounds().width.max(1.);
        self.targets.regions.clear();
        self.sample.child.as_widget_mut().operate(
            &mut self.sample.tree,
            original,
            renderer,
            &mut self.targets,
        );
        for (_, frame) in &mut self.targets.regions {
            *frame = Rectangle {
                x: frame.x * scale,
                y: frame.y * scale,
                width: frame.width * scale,
                height: frame.height * scale,
            };
        }
        let state = tree.state.downcast_mut::<State>();
        if !self.enabled
            || state.dragging.is_some_and(|(from, _)| {
                !self.targets.regions.iter().any(|(part, _)| *part == from)
            })
        {
            *state = State::default();
        }
        node
    }

    fn operate(
        &mut self,
        _: &mut Tree,
        layout: Layout<'_>,
        _: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let origin = layout.bounds().position() - Point::ORIGIN;
        for (part, frame) in &self.targets.regions {
            if let Some((_, id)) = self.targets.ids.iter().find(|(p, _)| p == part) {
                operation.container(Some(id), *frame + origin);
            }
        }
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
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let (point, finger) = match event {
            Event::Touch(
                touch::Event::FingerPressed { id, position }
                | touch::Event::FingerMoved { id, position }
                | touch::Event::FingerLifted { id, position },
            ) => (Some(*position), Some(*id)),
            _ => (cursor.position(), None),
        };
        let hit = point.and_then(|p| self.target(p, layout.bounds(), *viewport));
        let captured = state.dragging.is_some_and(|(_, id)| id == finger);
        match event {
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(keyboard::key::Named::Escape),
                ..
            }) if state.dragging.is_some() => {
                *state = State::default();
            }
            Event::Touch(touch::Event::FingerLost { .. })
            | Event::Window(cosmic::iced::window::Event::Unfocused)
            | Event::Mouse(mouse::Event::CursorLeft) => {
                *state = State::default();
                shell.request_redraw();
                return;
            }
            Event::Touch(touch::Event::FingerPressed { .. })
            | Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if state.dragging.is_none() =>
            {
                let Some(part) = hit else {
                    return;
                };
                state.dragging = Some((part, finger));
                state.over = hit;
            }
            Event::Touch(touch::Event::FingerMoved { .. })
            | Event::Mouse(mouse::Event::CursorMoved { .. })
                if captured || state.dragging.is_none() =>
            {
                if hit != state.over {
                    state.over = hit;
                    shell.request_redraw();
                }
                if !captured {
                    return;
                }
            }
            Event::Touch(touch::Event::FingerLifted { .. })
            | Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                if captured =>
            {
                if let (Some((from, _)), Some(to)) = (state.dragging.take(), hit) {
                    shell.publish(Message::Recipe(if from == to {
                        Edit::Pick(from)
                    } else {
                        Edit::Place(from, to)
                    }));
                }
                state.over = None;
            }
            _ => return,
        }
        shell.capture_event();
        shell.request_redraw();
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        if tree.state.downcast_ref::<State>().dragging.is_some() {
            mouse::Interaction::Grabbing
        } else if cursor
            .position()
            .and_then(|p| self.target(p, layout.bounds(), *viewport))
            .is_some()
        {
            mouse::Interaction::Grab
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
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.sample
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
        let state = tree.state.downcast_ref::<State>();
        let active = state.over.or(self.selected);
        for (part, area) in &self.targets.regions {
            if active != Some(*part) {
                continue;
            }
            let bounds = *area + (layout.bounds().position() - Point::ORIGIN);
            if let Some(bounds) = bounds.intersection(viewport) {
                let accent: Color = theme.cosmic().accent_color().into();
                renderer.fill_quad(
                    renderer::Quad {
                        bounds,
                        border: Border {
                            color: accent,
                            width: if state.dragging.is_some() { 2. } else { 1. },
                            radius: 6.into(),
                        },
                        ..Default::default()
                    },
                    Color {
                        a: if state.dragging.is_some() { 0.24 } else { 0.1 },
                        ..accent
                    },
                );
            }
        }
    }
}
