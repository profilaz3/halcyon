//! A navigation change keeps one live, interactive page. Never cache old
//! pixels or retain the previous page's controls, focus or accessibility tree.
use super::{Message, Page, Settings};
use crate::transition::easing::{Curve, Segment};
use cosmic::iced::advanced::Renderer as _;
use cosmic::iced::advanced::widget::{Operation, Tree, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, overlay, renderer};
use cosmic::iced::{
    Event, Length, Point, Rectangle, Size, Transformation, Vector, mouse, touch, window,
};
use cosmic::{Element, Renderer, Theme};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Route {
    page: Page,
    depth: usize,
    searching: bool,
}
#[derive(Clone, Copy, Debug)]
struct Motion {
    route: Route,
    press: Option<Point>,
    origin: Option<Point>,
    center: Option<Point>,
    scale: f32,
    offset: Vector,
    fade: Option<Segment>,
    shown: f32,
}
impl Motion {
    fn new(route: Route) -> Self {
        Self {
            route,
            press: None,
            origin: None,
            center: None,
            scale: 0.,
            offset: Vector::ZERO,
            fade: None,
            shown: 0.,
        }
    }
    fn advance(&mut self, now: Instant) {
        if let Some(fade) = self.fade {
            self.shown = fade.at(now);
            if !fade.active(now) {
                self.fade = None;
            }
        }
    }
    fn change(&mut self, next: Route, animate: bool, now: Instant) {
        let previous = self.route;
        self.route = next;
        if !animate {
            self.fade = None;
            self.shown = 0.;
            self.press = None;
            self.origin = None;
            return;
        }
        if (previous.page, previous.searching) == (next.page, next.searching) {
            return;
        }
        self.advance(now);
        let opening = previous.page == Page::Overview
            && crate::settings::navigation::widget_of(next.page).is_some();
        let closing = next.page == Page::Overview
            && crate::settings::navigation::widget_of(previous.page).is_some();
        if opening {
            self.origin = self.press;
        }
        self.press = None;
        // A quick reversal picks up the exact transform that was on screen.
        // Changing direction must never restart a full entrance at the edge.
        if self.shown == 0. {
            self.shown = 1.;
            let back = next.depth < previous.depth || previous.searching;
            self.center = (opening || closing).then_some(self.origin).flatten();
            (self.scale, self.offset) = if opening {
                (-0.054, Vector::ZERO)
            } else if closing {
                (0.032, Vector::ZERO)
            } else if previous.searching != next.searching {
                (0., Vector::new(0., 7.))
            } else {
                (0., Vector::new(if back { -13. } else { 13. }, 0.))
            };
        }
        let ms = if opening || closing { 190 } else { 157 };
        self.fade = Some(Segment::new(
            self.shown,
            0.,
            now,
            Duration::from_millis(ms).mul_f32(self.shown.sqrt()),
            Curve::Open,
        ));
    }
    fn transform(&self, bounds: Rectangle) -> Transformation {
        if self.shown == 0. {
            return Transformation::IDENTITY;
        }
        let anchor = self
            .center
            .filter(|p| bounds.contains(*p))
            .unwrap_or_else(|| bounds.center());
        let scale = self.shown * self.scale;
        Transformation::translate(
            self.shown * self.offset.x - anchor.x * scale,
            self.shown * self.offset.y - anchor.y * scale,
        ) * Transformation::scale(1. + scale)
    }
}

struct PageContent<'a> {
    child: Element<'a, Message>,
    route: Route,
    animate: bool,
}
impl Settings {
    pub(super) fn moving_page<'a>(
        &self,
        child: Element<'a, Message>,
        searching: bool,
    ) -> Element<'a, Message> {
        Element::new(PageContent {
            child,
            route: Route {
                page: self.page,
                depth: self.history.len(),
                searching,
            },
            animate: self.config.settings_animations
                && self.system_animations
                && !self.system_reduce_motion,
        })
    }
}

fn unproject(event: &Event, inverse: Transformation) -> Option<Event> {
    match event {
        Event::Mouse(mouse::Event::CursorMoved { position }) => {
            Some(Event::Mouse(mouse::Event::CursorMoved {
                position: *position * inverse,
            }))
        }
        Event::Touch(touch) => {
            use touch::Event::*;
            let mut touch = *touch;
            let (FingerPressed { position, .. }
            | FingerMoved { position, .. }
            | FingerLifted { position, .. }
            | FingerLost { position, .. }) = &mut touch;
            *position = *position * inverse;
            Some(Event::Touch(touch))
        }
        _ => None,
    }
}

impl Widget<Message, Theme, Renderer> for PageContent<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Motion>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Motion::new(self.route))
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child)]
    }
    fn diff(&mut self, tree: &mut Tree) {
        tree.state
            .downcast_mut::<Motion>()
            .change(self.route, self.animate, Instant::now());
        tree.children[0].diff(&mut self.child);
    }
    fn size(&self) -> Size<Length> {
        self.child.as_widget().size()
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.child
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.child
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        self.child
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
        let motion = tree.state.downcast_mut::<Motion>();
        match event {
            Event::Window(window::Event::RedrawRequested(_)) if motion.fade.is_some() => {
                motion.advance(Instant::now());
                if motion.fade.is_some() {
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                motion.press = cursor.position_over(layout.bounds());
            }
            Event::Touch(touch::Event::FingerPressed { position, .. }) => {
                motion.press = layout.bounds().contains(*position).then_some(*position);
            }
            Event::Keyboard(_) => motion.press = None,
            _ => (),
        }
        let transform = motion.transform(layout.bounds());
        let (cursor, event_at) = if transform == Transformation::IDENTITY {
            (cursor, None)
        } else {
            let inverse = transform.inverse();
            (cursor * inverse, unproject(event, inverse))
        };
        self.child.as_widget_mut().update(
            &mut tree.children[0],
            event_at.as_ref().unwrap_or(event),
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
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
        let motion = tree.state.downcast_ref::<Motion>();
        let cursor = if motion.fade.is_some() {
            cursor * motion.transform(layout.bounds()).inverse()
        } else {
            cursor
        };
        self.child.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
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
        let transform = tree
            .state
            .downcast_ref::<Motion>()
            .transform(layout.bounds());
        let draw = |renderer: &mut Renderer, cursor| {
            self.child.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                layout,
                cursor,
                viewport,
            )
        };
        if transform == Transformation::IDENTITY {
            draw(renderer, cursor);
        } else if let Some(clip) = layout.bounds().intersection(viewport) {
            renderer.with_layer(clip, |renderer| {
                renderer.with_transformation(transform, |renderer| {
                    draw(renderer, cursor * transform.inverse())
                });
            });
        }
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.child.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route(page: Page, depth: usize) -> Route {
        Route {
            page,
            depth,
            searching: false,
        }
    }

    #[test]
    fn a_reversed_open_keeps_its_anchor_and_stops_on_time() {
        let first = route(Page::Overview, 0);
        let next = route(Page::Clock, 1);
        let start = Instant::now();
        let bounds = Rectangle {
            x: 40.,
            y: 62.,
            width: 900.,
            height: 630.,
        };
        let anchor = Point::new(209., 240.);
        let mut motion = Motion::new(first);
        motion.press = Some(anchor);
        motion.change(next, true, start);
        let initial = motion.transform(bounds);
        assert!(initial.scale_factor() < 1.);
        let near = |a: Point, b: Point| (a.x - b.x).abs() + (a.y - b.y).abs() < 0.001;
        assert!(near(anchor * initial, anchor));
        let mid = start + Duration::from_millis(53);
        motion.advance(mid);
        let interrupted = motion.transform(bounds);
        assert!(initial.scale_factor() < interrupted.scale_factor());
        motion.change(first, true, mid);
        assert_eq!(motion.transform(bounds), interrupted);
        motion.advance(mid + Duration::from_millis(190));
        assert!(motion.fade.is_none());
        assert_eq!(motion.transform(bounds), Transformation::IDENTITY);
    }

    #[test]
    fn input_follows_the_drawn_target_and_reduced_motion_cancels_midway() {
        let mut motion = Motion::new(route(Page::Overview, 0));
        let start = Instant::now();
        let next = route(Page::Clock, 1);
        motion.change(next, true, start);
        let bounds = Rectangle::with_size(Size::new(550., 380.));
        let actual = Point::new(171., 113.);
        let transform = motion.transform(bounds);
        let finger = Event::Touch(touch::Event::FingerPressed {
            id: touch::Finger(1),
            position: actual * transform,
        });
        let Some(Event::Touch(touch::Event::FingerPressed { position, .. })) =
            unproject(&finger, transform.inverse())
        else {
            panic!("Touch was not delivered");
        };
        assert!((position.x - actual.x).abs() + (position.y - actual.y).abs() < 0.001);
        motion.change(next, false, start + Duration::from_millis(18));
        assert!(motion.fade.is_none());
        assert_eq!(motion.transform(bounds), Transformation::IDENTITY);
    }
}
