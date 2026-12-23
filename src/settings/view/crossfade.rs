//! A picture that fades into the next one instead of jumping. Only pictures
//! are kept, and only until the new one covers them: controls and text on top
//! change at once. Reduced motion shows the new picture immediately.
use super::Message;
use super::paced::Paced;
use crate::transition::easing::{Curve, Segment};
use cosmic::iced::advanced::widget::{Tree, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Renderer as _, Shell, Widget, layout, renderer};
use cosmic::iced::widget::image::{self, FilterMethod};
use cosmic::iced::{ContentFit, Event, Length, Rectangle, Rotation, Size, mouse, window};
use cosmic::widget::image::Handle;
use cosmic::{Element, Renderer, Theme};
use std::time::{Duration, Instant};

const DURATION: Duration = Duration::from_millis(180);

struct Layer {
    picture: Handle,
    fade: Option<Paced>,
}

/// The pictures on screen, the newest on top.
struct Layers(Vec<Layer>);

impl Layers {
    /// Changing again midway fades from the mix on screen.
    fn show(&mut self, picture: &Handle, animate: bool, now: Instant) {
        if !animate {
            self.0.clear();
        } else if self
            .0
            .last()
            .is_some_and(|top| top.picture.id() == picture.id())
        {
            return;
        }
        self.0.push(Layer {
            picture: picture.clone(),
            fade: animate
                .then(|| Paced::new(0., Segment::new(0., 1., now, DURATION, Curve::Fade))),
        });
    }

    /// Call for every frame. Lets go of everything a finished picture covers.
    fn frame(&mut self, now: Instant) {
        for fade in self.0.iter_mut().filter_map(|layer| layer.fade.as_mut()) {
            fade.frame(now);
        }
        let done = |layer: &Layer| !layer.fade.is_some_and(|fade| fade.active(now));
        if let Some(covered) = self.0.iter().rposition(done) {
            self.0.drain(..covered);
            self.0[0].fade = None;
        }
    }

    fn fading(&self) -> bool {
        self.0.iter().any(|layer| layer.fade.is_some())
    }
}

struct Crossfade {
    picture: Handle,
    size: Size<Length>,
    radius: f32,
    animate: bool,
}

/// `picture` filling the given frame, cropped to it.
pub(super) fn crossfade<'a>(
    picture: Handle,
    [width, height]: [f32; 2],
    radius: f32,
    animate: bool,
) -> Element<'a, Message> {
    Element::new(Crossfade {
        picture,
        size: Size::new(Length::Fixed(width), Length::Fixed(height)),
        radius,
        animate,
    })
}

impl Widget<Message, Theme, Renderer> for Crossfade {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Layers>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Layers(vec![Layer {
            picture: self.picture.clone(),
            fade: None,
        }]))
    }
    fn diff(&mut self, tree: &mut Tree) {
        tree.state
            .downcast_mut::<Layers>()
            .show(&self.picture, self.animate, Instant::now());
    }
    fn size(&self) -> Size<Length> {
        self.size
    }
    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, self.size.width, self.size.height)
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let layers = tree.state.downcast_mut::<Layers>();
        if let Event::Window(window::Event::RedrawRequested(now)) = event
            && layers.fading()
        {
            layers.frame(*now);
            if layers.fading() {
                shell.request_redraw();
            }
        }
    }
    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        // The software renderer crops a picture only to its layer.
        let Some(frame) = layout.bounds().intersection(viewport) else {
            return;
        };
        let now = Instant::now();
        renderer.with_layer(frame, |renderer| {
            for layer in &tree.state.downcast_ref::<Layers>().0 {
                image::draw(
                    renderer,
                    layout,
                    &layer.picture,
                    None,
                    self.radius.into(),
                    ContentFit::Cover,
                    FilterMethod::default(),
                    Rotation::default(),
                    layer.fade.map_or(1., |fade| fade.at(now)),
                    1.,
                );
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(shade: u8) -> Handle {
        Handle::from_rgba(1, 1, vec![shade; 4])
    }
    fn opacity(layers: &Layers, now: Instant) -> Vec<f32> {
        layers
            .0
            .iter()
            .map(|layer| layer.fade.map_or(1., |fade| fade.at(now)))
            .collect()
    }

    /// The first frame of a change was drawn just before `now`.
    fn on_screen(layers: &mut Layers, now: Instant) {
        layers.frame(now - Duration::from_millis(1));
        layers.frame(now);
    }

    #[test]
    fn a_new_picture_fades_over_the_old_one_and_then_replaces_it() {
        let now = Instant::now();
        let [first, second] = [picture(1), picture(2)];
        let mut layers = Layers(vec![Layer {
            picture: first.clone(),
            fade: None,
        }]);
        layers.show(&first, true, now);
        assert!(!layers.fading(), "the same picture stays still");
        layers.show(&second, true, now);
        assert_eq!(opacity(&layers, now), [1., 0.]);
        on_screen(&mut layers, now);
        let middle = opacity(&layers, now + DURATION / 2);
        assert_eq!(middle[0], 1.);
        assert!((0.4..0.6).contains(&middle[1]), "{middle:?}");
        layers.frame(now + DURATION);
        assert!(!layers.fading());
        assert_eq!(layers.0.len(), 1);
        assert_eq!(layers.0[0].picture.id(), second.id());
    }

    #[test]
    fn a_change_midway_keeps_the_mix_on_screen() {
        let now = Instant::now();
        let mut layers = Layers(vec![Layer {
            picture: picture(1),
            fade: None,
        }]);
        layers.show(&picture(2), true, now);
        on_screen(&mut layers, now);
        let middle = now + DURATION / 2;
        let before = opacity(&layers, middle);
        layers.show(&picture(3), true, middle);
        on_screen(&mut layers, middle);
        let after = opacity(&layers, middle);
        assert_eq!(after[..2], before[..]);
        assert_eq!(after[2], 0.);
        layers.frame(now + DURATION);
        assert_eq!(layers.0.len(), 2, "the first picture is covered");
        layers.frame(middle + DURATION);
        assert_eq!(layers.0.len(), 1);
    }

    #[test]
    fn reduced_motion_shows_the_new_picture_at_once() {
        let now = Instant::now();
        let mut layers = Layers(vec![Layer {
            picture: picture(1),
            fade: None,
        }]);
        layers.show(&picture(2), true, now);
        let last = picture(3);
        layers.show(&last, false, now + DURATION / 3);
        assert!(!layers.fading());
        assert_eq!(layers.0.len(), 1);
        assert_eq!(layers.0[0].picture.id(), last.id());
    }
}
