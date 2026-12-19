//! Give the page's own controls first refusal. A blank part of a card
//! can be pulled to switch pages with a mouse or a finger. Only the current
//! page is rendered, so private clipboard content disappears immediately.
use super::{Message, StackAction, Widget};
use cosmic::iced::advanced::widget::{Operation, Tree, tree};
use cosmic::iced::advanced::{
    Clipboard, Layout, Renderer as _, Shell, Widget as IcedWidget, layout, overlay, renderer,
};
use cosmic::iced::{
    Event, Length, Point, Rectangle, Size, Transformation, Vector, mouse, touch, window,
};
use cosmic::{Element, Renderer, Theme};
use std::time::{Duration, Instant};

const DISTANCE: f32 = super::WHEEL_DISTANCE;
const SLOP: f32 = 5.;
const SETTLE: Duration = Duration::from_millis(190);
const INSET: f32 = 0.032;

pub(super) fn wrap(
    content: Element<'_, Message>,
    page: Widget,
    enabled: bool,
    animate: bool,
) -> Element<'_, Message> {
    Element::new(Page {
        content,
        page,
        enabled,
        animate,
    })
}

struct Page<'a> {
    content: Element<'a, Message>,
    page: Widget,
    enabled: bool,
    animate: bool,
}

#[derive(Clone, Copy)]
struct Pull {
    finger: Option<touch::Finger>,
    start: Point,
    delta: Vector,
}
impl Pull {
    fn distance(self) -> f32 {
        if self.delta.x.abs() > self.delta.y.abs() {
            self.delta.x
        } else {
            self.delta.y
        }
    }

    // Move with the pointer. Let small movements during a click pass.
    fn offset(self) -> Vector {
        let peak = self.distance().abs();
        if peak <= SLOP {
            return Vector::ZERO;
        }
        let fraction = ((peak - SLOP) / (DISTANCE - SLOP)).min(1.);
        self.delta * (fraction / peak)
    }
}

struct State {
    page: Widget,
    pull: Option<Pull>,
    settle: Option<(Instant, Vector)>,
}
impl State {
    fn offset(&self, now: Instant) -> Vector {
        if let Some(pull) = self.pull {
            return pull.offset();
        }
        self.settle.map_or(Vector::ZERO, |(start, from)| {
            let elapsed = now.saturating_duration_since(start);
            from * (1. - crate::transition::easing::Curve::Release.progress(elapsed, SETTLE))
        })
    }

    fn drag(
        &mut self,
        finger: Option<touch::Finger>,
        point: Point,
        released: bool,
        animate: bool,
        shell: &mut Shell<'_, Message>,
    ) {
        let Some(pull) = self.pull.as_mut().filter(|p| p.finger == finger) else {
            return;
        };
        pull.delta = point - pull.start;
        let distance = pull.distance();
        if released {
            let offset = pull.offset();
            self.pull = None;
            // A short pull eases back. On a full swipe the next card
            // settles from the opposite edge, following the gesture.
            let changed = distance.abs() >= DISTANCE;
            self.settle = (animate && offset != Vector::ZERO)
                .then(|| (Instant::now(), if changed { -offset } else { offset }));
            if changed {
                let step = if distance < 0. { 1 } else { -1 };
                shell.publish(Message::Stack(self.page, StackAction::Step(step)));
                shell.capture_event();
            }
        }
        if animate {
            shell.request_redraw();
        }
    }
}

impl IcedWidget<Message, Theme, Renderer> for Page<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State {
            page: self.page,
            pull: None,
            settle: None,
        })
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&mut self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<State>();
        if state.page != self.page {
            state.page = self.page;
            state.pull = None;
            if self.animate && state.settle.is_none() {
                state.settle = Some((Instant::now(), Vector::new(0., 1.)));
            }
            tree.children[0] = Tree::new(&self.content);
        } else {
            tree.children[0].diff(self.content.as_widget_mut());
        }
        if !self.enabled {
            state.pull = None;
        }
        if !self.animate {
            state.settle = None;
        }
    }
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        op: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, op);
    }
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        self.content
            .as_widget()
            .a11y_nodes(layout, &tree.children[0], cursor)
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let child = self.content.as_widget_mut();
        child.update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        let state = tree.state.downcast_mut::<State>();
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            if let Some((start, _)) = state.settle {
                if now.saturating_duration_since(start) < SETTLE {
                    shell.request_redraw();
                } else {
                    state.settle = None;
                }
            }
            return;
        }
        if !self.enabled {
            return;
        }
        if shell.is_event_captured() && matches!(event, Event::Mouse(_) | Event::Touch(_)) {
            state.pull = None;
            return;
        }
        let start = |finger, position: Point| {
            let at = mouse::Cursor::Available(position);
            let interaction =
                child.mouse_interaction(&tree.children[0], layout, at, viewport, renderer);
            (layout.bounds().contains(position)
                && viewport.contains(position)
                && matches!(
                    interaction,
                    mouse::Interaction::None | mouse::Interaction::Idle
                ))
            .then_some(Pull {
                finger,
                start: position,
                delta: Vector::ZERO,
            })
        };
        match *event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                state.pull = cursor.position().and_then(|at| start(None, at));
            }
            Event::Touch(touch::Event::FingerPressed { id, position }) => {
                state.pull = if state.pull.is_none() {
                    start(Some(id), position)
                } else {
                    None
                };
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                state.drag(None, position, false, self.animate, shell)
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if let Some(at) = cursor.position() {
                    state.drag(None, at, true, self.animate, shell);
                } else {
                    state.pull = None;
                }
            }
            Event::Touch(touch::Event::FingerMoved { id, position }) => {
                state.drag(Some(id), position, false, self.animate, shell)
            }
            Event::Touch(touch::Event::FingerLifted { id, position }) => {
                state.drag(Some(id), position, true, self.animate, shell)
            }
            Event::Touch(touch::Event::FingerLost { .. })
            | Event::Mouse(mouse::Event::CursorLeft)
            | Event::Window(window::Event::Unfocused) => {
                if state.pull.take().is_some() {
                    shell.request_redraw();
                }
            }
            _ => {}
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
        let state = tree.state.downcast_ref::<State>();
        let draw = |r: &mut Renderer| {
            self.content.as_widget().draw(
                &tree.children[0],
                r,
                theme,
                style,
                layout,
                cursor,
                viewport,
            )
        };
        if !self.animate {
            return draw(renderer);
        }
        let offset = state.offset(Instant::now());
        if offset == Vector::ZERO {
            return draw(renderer);
        }
        let center = layout.bounds().center();
        let inset = INSET * offset.x.abs().max(offset.y.abs());
        // A small lift keeps the whole face inside its real input bounds.
        let shift = Vector::new(
            offset.x * layout.bounds().width,
            offset.y * layout.bounds().height,
        ) * (INSET * 0.45);
        renderer.with_transformation(
            Transformation::translate(center.x + shift.x, center.y + shift.y)
                * Transformation::scale(1. - inset)
                * Transformation::translate(-center.x, -center.y),
            draw,
        );
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        if tree
            .state
            .downcast_ref::<State>()
            .pull
            .is_some_and(|drag| drag.distance().abs() > SLOP)
        {
            return mouse::Interaction::Grabbing;
        }
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }
    fn drag_destinations(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        rects: &mut cosmic::iced::advanced::clipboard::DndDestinationRectangles,
    ) {
        self.content
            .as_widget()
            .drag_destinations(&tree.children[0], layout, renderer, rects);
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}
