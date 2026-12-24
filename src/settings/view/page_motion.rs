//! A navigation change keeps one live, interactive page. Never cache old
//! pixels or retain the previous page's controls, focus or accessibility tree.
use super::paced::Paced;
use super::pages::AppSettingsPage;
use super::{Message, Page, Settings};
use crate::settings::wizard::Step;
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
    section: AppSettingsPage,
    depth: usize,
    searching: bool,
    setup: Option<Step>,
}
#[derive(Clone, Copy, Debug)]
struct Motion {
    route: Route,
    press: Option<Point>,
    origin: Option<Point>,
    center: Option<Point>,
    scale: f32,
    offset: Vector,
    fade: Option<Paced>,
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
    /// Call for every frame, before it is drawn.
    fn frame(&mut self, now: Instant) {
        if let Some(fade) = &mut self.fade {
            fade.frame(now);
        }
        self.advance(now);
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
        let place = |route: Route| (route.page, route.section, route.searching, route.setup);
        if place(previous) == place(next) {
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
            (self.scale, self.offset) = if next.setup.is_some() {
                (0., Vector::new(if back { -8. } else { 8. }, 0.))
            } else if opening {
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
        self.fade = Some(Paced::new(
            self.shown,
            Segment::new(
                self.shown,
                0.,
                now,
                Duration::from_millis(ms).mul_f32(self.shown.sqrt()),
                Curve::Open,
            ),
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
    /// Whether changes on screen are animated.
    pub(in crate::settings) fn moves(&self) -> bool {
        self.config.settings_animations && self.system_animations && !self.system_reduce_motion
    }

    /// The section Settings shows. Other pages have none, so what was open
    /// there last does not matter to them.
    fn section(&self) -> AppSettingsPage {
        if self.page == Page::General {
            self.app_settings_page
        } else {
            AppSettingsPage::default()
        }
    }

    pub(super) fn moving_page<'a>(
        &self,
        child: Element<'a, Message>,
        searching: bool,
    ) -> Element<'a, Message> {
        Element::new(PageContent {
            child,
            route: Route {
                page: self.page,
                section: self.section(),
                depth: self.history.len(),
                searching,
                setup: None,
            },
            animate: self.moves(),
        })
    }

    /// Keep navigation and the primary action stationary. A change to a
    /// widget, its preview or the window size stays within the same step.
    pub(super) fn moving_setup<'a>(
        &self,
        child: Element<'a, Message>,
        step: Step,
    ) -> Element<'a, Message> {
        Element::new(PageContent {
            child,
            route: Route {
                page: self.page,
                section: self.section(),
                depth: step.index() * 2 + usize::from(matches!(step, Step::Bars | Step::Arrange)),
                searching: false,
                setup: Some(step),
            },
            animate: self.moves(),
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
        let motion = tree.state.downcast_mut::<Motion>();
        let changed_step = motion.route.setup != self.route.setup;
        motion.change(self.route, self.animate, Instant::now());
        if changed_step {
            // A long widget list must not leave Review scrolled halfway down.
            tree.children[0] = Tree::new(&self.child);
        } else {
            tree.children[0].diff(&mut self.child);
        }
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
            Event::Window(window::Event::RedrawRequested(now)) if motion.fade.is_some() => {
                motion.frame(*now);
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
            section: AppSettingsPage::default(),
            depth,
            searching: false,
            setup: None,
        }
    }

    /// The first frame of a change was drawn just before `now`.
    fn on_screen(motion: &mut Motion, now: Instant) {
        motion.frame(now - Duration::from_millis(1));
        motion.frame(now);
    }

    #[test]
    fn setup_moves_between_steps_only_and_stops_for_reduced_motion() {
        let setup = |step: Step| Route {
            setup: Some(step),
            ..route(Page::Overview, step.index())
        };
        let now = Instant::now();
        let mut m = Motion::new(setup(Step::Look));
        m.change(setup(Step::Widgets), true, now);
        assert!(m.offset.x > 0. && m.scale == 0.);
        on_screen(&mut m, now);
        let mut last = 1.;
        for ms in [18, 50, 90, 120, 160] {
            let t = now + Duration::from_millis(ms);
            m.change(setup(Step::Widgets), true, t);
            m.advance(t);
            assert!((0.0..last).contains(&m.shown));
            last = m.shown;
        }
        assert!(m.fade.is_none());
        let later = now + Duration::from_millis(200);
        m.change(setup(Step::Look), true, later);
        assert!(m.offset.x < 0.);
        m.change(setup(Step::Look), false, later);
        assert!(m.fade.is_none() && m.shown == 0.);
    }

    #[test]
    fn a_section_of_settings_moves_in_and_back_out_like_a_page() {
        let now = Instant::now();
        let home = route(Page::General, 0);
        let updates = Route {
            section: AppSettingsPage::Updates,
            ..route(Page::General, 1)
        };
        let mut motion = Motion::new(home);
        motion.change(updates, true, now);
        assert!(motion.offset.x > 0. && motion.fade.is_some());
        on_screen(&mut motion, now);
        let later = now + Duration::from_millis(400);
        motion.advance(later);
        assert!(motion.fade.is_none());
        motion.change(home, true, later);
        assert!(motion.offset.x < 0. && motion.fade.is_some());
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
        on_screen(&mut motion, start);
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
        on_screen(&mut motion, mid);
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
