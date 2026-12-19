//! A short liquid sheen on entry and an optional, pointer-driven edge light.
//! Neither animation owns a timer or changes the card's input region.
use cosmic::iced::advanced::widget::{Operation, Tree, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, overlay, renderer};
use cosmic::iced::{Event, Length, Point, Rectangle, Size, Vector, mouse, window};
use cosmic::{Element, Renderer, Theme};

pub fn sheen<'a, Message: 'a>(
    content: Element<'a, Message>,
    animate: bool,
    highlight: Option<(cosmic::iced::Color, f32)>,
) -> Element<'a, Message> {
    painted(content, animate, highlight, None)
}
pub fn painted<'a, Message: 'a>(
    content: Element<'a, Message>,
    animate: bool,
    highlight: Option<(cosmic::iced::Color, f32)>,
    frame: Option<super::wallpaper::Frame>,
) -> Element<'a, Message> {
    Element::new(Sheen {
        content,
        animate,
        highlight,
        frame,
        glass: None,
        album: None,
        backing: None,
    })
}
pub fn dark_glass<'a, Message: 'a>(
    content: Element<'a, Message>,
    accent: cosmic::iced::Color,
    radius: f32,
    backing: f32,
    animate: bool,
    highlight: bool,
) -> Element<'a, Message> {
    Element::new(Sheen {
        content,
        animate: false,
        highlight: highlight.then_some((accent, radius)),
        frame: None,
        backing: (backing > 0.).then_some((radius, backing)),
        album: None,
        glass: Some(
            cosmic::iced::widget::shader(super::dark_glass::Program {
                accent,
                backing,
                radius,
                animate,
            })
            .into(),
        ),
    })
}
pub fn album_light<'a, M: 'a>(
    content: Element<'a, M>,
    program: super::dark_glass::AlbumLight,
) -> Element<'a, M> {
    Element::new(Sheen {
        content,
        animate: false,
        backing: None,
        frame: None,
        highlight: None,
        album: Some((program.artwork_id.clone(), program.spread, program.radius)),
        glass: Some(cosmic::iced::widget::shader(program).into()),
    })
}
struct Sheen<'a, Message> {
    content: Element<'a, Message>,
    frame: Option<super::wallpaper::Frame>,
    animate: bool,
    highlight: Option<(cosmic::iced::Color, f32)>,
    glass: Option<Element<'a, Message>>,
    album: Option<(cosmic::widget::Id, f32, f32)>,
    backing: Option<(f32, f32)>,
}
struct FindArtwork<'a> {
    id: &'a cosmic::widget::Id,
    center: Option<Point>,
}
impl Operation for FindArtwork<'_> {
    fn container(&mut self, id: Option<&cosmic::widget::Id>, bounds: Rectangle) {
        if id == Some(self.id) {
            self.center = Some(bounds.center());
        }
    }

    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
        if self.center.is_none() {
            visit(self);
        }
    }
}
#[derive(Default)]
struct State {
    paint: super::wallpaper::Cache,
    hover: bool,
    pointer: Option<Point>,
    software_mask: std::cell::RefCell<Option<([f32; 3], cosmic::iced::advanced::svg::Handle)>>,
    start: Option<std::time::Instant>,
}
impl State {
    fn strength(&self) -> f32 {
        self.start.map_or(0., |start| {
            1. - crate::transition::easing::Curve::Fade
                .progress(start.elapsed(), std::time::Duration::from_millis(220))
        })
    }
}
impl<Message> Widget<Message, Theme, Renderer> for Sheen<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn children(&self) -> Vec<Tree> {
        let mut children = vec![Tree::new(&self.content)];
        if let Some(glass) = &self.glass {
            children.push(Tree::new(glass));
        }
        children
    }
    fn diff(&mut self, tree: &mut Tree) {
        tree.children[0].diff(self.content.as_widget_mut());
        if let Some(glass) = &mut self.glass {
            if tree.children.len() == 1 {
                tree.children.push(Tree::new(&*glass));
            } else {
                tree.children[1].diff(glass.as_widget_mut());
            }
        } else {
            tree.children.truncate(1);
        }
    }
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let content = self.content.as_widget_mut();
        let node = content.layout(&mut tree.children[0], renderer, limits);
        if let Some((id, _, _)) = &self.album {
            let mut artwork = FindArtwork { id, center: None };
            let layout = Layout::new(&node);
            content.operate(&mut tree.children[0], layout, renderer, &mut artwork);
            tree.children[1].state.downcast_mut::<super::dark_glass::AlbumState>().center =
                artwork.center.map(|point| Point::ORIGIN + (point - layout.position()));
        }
        node
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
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
        if let Some(glass) = &mut self.glass {
            glass.as_widget_mut().update(
                &mut tree.children[1],
                event,
                layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }
        self.content.as_widget_mut().update(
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
        if self.highlight.is_none() {
            state.pointer = None;
        } else if matches!(
            event,
            Event::Mouse(
                mouse::Event::CursorEntered
                    | mouse::Event::CursorMoved { .. }
                    | mouse::Event::CursorLeft
            )
        ) {
            let pointer = match event {
                Event::Mouse(mouse::Event::CursorLeft) => None,
                _ if cursor.is_over(*viewport) => cursor.position_in(layout.bounds()),
                _ => None,
            };
            if pointer != state.pointer {
                state.pointer = pointer;
                shell.request_redraw();
            }
        }
        let hover = cursor.is_over(layout.bounds());
        if hover != state.hover {
            state.hover = hover;
            if self.animate && hover {
                state.start = Some(std::time::Instant::now());
                shell.request_redraw();
            }
        }
        if !self.animate {
            state.start = None;
        }
        if matches!(event, Event::Window(window::Event::RedrawRequested(_))) {
            if state.strength() > 0. {
                shell.request_redraw();
            } else {
                state.start = None;
            }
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
        // Decoration is behind the card and its fully opaque text and controls.
        if let Some(frame) = self.frame
            && !theme.cosmic().is_high_contrast
        {
            frame.draw(
                renderer,
                layout.bounds(),
                viewport,
                &tree.state.downcast_ref::<State>().paint,
            );
        }
        if let Some((_, spread, radius)) = &self.album
            && matches!(renderer, Renderer::Secondary(_))
        {
            let state = tree.children[1]
                .state
                .downcast_ref::<super::dark_glass::AlbumState>();
            state.draw_software(renderer, layout.bounds(), viewport, *spread, *radius);
        } else if let Some(glass) = &self.glass {
            glass.as_widget().draw(
                &tree.children[1],
                renderer,
                theme,
                style,
                layout,
                cursor,
                viewport,
            );
        }
        if let Some((radius, alpha)) = self.backing
            && matches!(renderer, Renderer::Secondary(_))
        {
            use cosmic::iced::advanced::svg::{Handle, Renderer as _, Svg};
            let bounds = layout.bounds();
            if let Some(clip) = bounds.intersection(viewport) {
                let (w, h) = (bounds.width, bounds.height);
                let shape = [w, h, radius];
                let mut mask = tree.state.downcast_ref::<State>().software_mask.borrow_mut();
                if mask.as_ref().is_none_or(|(key, _)| *key != shape) {
                    let inset = 6_f32.min(0.25 * w.min(h));
                    let (iw, ih, r) = (w - 2. * inset, h - 2. * inset, (radius - inset).max(0.));
                    let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><defs><filter id="f" filterUnits="userSpaceOnUse" x="0" y="0" width="{w}" height="{h}"><feGaussianBlur stdDeviation="3"/></filter><clipPath id="c"><rect width="{w}" height="{h}" rx="{radius}"/></clipPath></defs><g clip-path="url(#c)"><rect x="{inset}" y="{inset}" width="{iw}" height="{ih}" rx="{r}" filter="url(#f)"/></g></svg>"##);
                    *mask = Some((shape, Handle::from_memory(svg.into_bytes())));
                }
                if let Some((_, handle)) = mask.as_ref() {
                    let mut svg = Svg::new(handle.clone());
                    svg.opacity = alpha;
                    renderer.draw_svg(svg, bounds, clip);
                }
            }
        }
        let draw_content = |renderer: &mut Renderer| {
            self.content.as_widget().draw(
                &tree.children[0], renderer, theme, style, layout, cursor, viewport,
            );
        };
        if self.backing.is_some() || self.frame.is_some() {
            // Keep the backing below every foreground quad, image and text run.
            // The native renderer batches each primitive type within a layer.
            use cosmic::iced::advanced::Renderer as _;
            renderer.with_layer(*viewport, draw_content);
        } else {
            draw_content(renderer);
        }
        if let Some((tint, radius)) = self.highlight
            && !theme.cosmic().is_high_contrast
            && tree.state.downcast_ref::<State>().pointer.is_some()
            && cursor.is_over(*viewport)
            && let Some(pointer) = cursor.position_in(layout.bounds())
            && let Some(clip) = layout.bounds().intersection(viewport)
        {
            use cosmic::iced::advanced::Renderer as _;
            renderer.with_layer(clip, |renderer| {
                highlight_edges(renderer, layout.bounds(), pointer, tint, radius);
            });
        }
        let strength = if self.animate {
            tree.state.downcast_ref::<State>().strength()
        } else {
            0.
        };
        if strength > 0. {
            use cosmic::iced::advanced::Renderer as _;
            let b = layout.bounds();
            let bounds = Rectangle {
                x: b.x + 28.,
                y: b.y + 1.,
                width: (b.width - 56.).max(0.),
                height: 1.5,
            };
            if bounds.intersects(viewport) {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds,
                        border: cosmic::iced::Border {
                            radius: 1.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                    cosmic::iced::Color::from_rgba(1., 1., 1., strength * 0.22),
                );
            }
        }
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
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
        rectangles: &mut cosmic::iced::advanced::clipboard::DndDestinationRectangles,
    ) {
        self.content
            .as_widget()
            .drag_destinations(&tree.children[0], layout, renderer, rectangles);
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn material_sheen_settles_without_an_idle_animation_clock() {
        let mut state = State::default();
        assert_eq!(state.strength(), 0.);
        state.start = Some(std::time::Instant::now());
        assert!(state.strength() > 0.9);
        state.start = Some(std::time::Instant::now() - std::time::Duration::from_millis(221));
        assert_eq!(state.strength(), 0.);
    }
}

/// Fade toward the corners and from one edge to the next. Painting only
/// inside the first few pixels keeps text, faces and artwork unchanged.
fn highlight_edges(
    renderer: &mut Renderer,
    bounds: Rectangle,
    pointer: Point,
    tint: cosmic::iced::Color,
    radius: f32,
) {
    use cosmic::iced::{Border, advanced::Renderer as _, gradient};
    let (w, h) = (bounds.width, bounds.height);
    let pad = radius.min(w.min(h) * 0.5) + 2.;
    let stroke = 2.;
    let reach = (w.min(h) * 0.85).clamp(48., 144.);
    for (horizontal, at, distance, offset) in [
        (true, pointer.x, pointer.y, 1.),
        (true, pointer.x, h - pointer.y, h - stroke - 1.),
        (false, pointer.y, pointer.x, 1.),
        (false, pointer.y, w - pointer.x, w - stroke - 1.),
    ] {
        let available = if horizontal { w } else { h };
        let length = (available - 2. * pad).min(120.);
        if distance >= reach || length < 12. {
            continue;
        }
        let start = (at - length / 2.).clamp(pad, (available - pad - length).max(pad));
        let center = ((at - start) / length).clamp(0.18, 0.82);
        let alpha = (1. - distance / reach).clamp(0., 1.).powi(2) * 0.53;
        let (x, y, width, height, angle) = if horizontal {
            (start, offset, length, stroke, std::f32::consts::FRAC_PI_2)
        } else {
            (offset, start, stroke, length, std::f32::consts::PI)
        };
        renderer.fill_quad(
            renderer::Quad {
                bounds: Rectangle {
                    x: bounds.x + x,
                    y: bounds.y + y,
                    width,
                    height,
                },
                border: Border {
                    radius: 1.into(),
                    ..Default::default()
                },
                ..Default::default()
            },
            gradient::Linear::new(angle)
                .add_stop(0., tint.scale_alpha(0.))
                .add_stop(center, tint.scale_alpha(alpha))
                .add_stop(1., tint.scale_alpha(0.)),
        );
    }
}
