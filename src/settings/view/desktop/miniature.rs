//! Static diagrams for the shape and edge pickers. Reuse the current wallpaper
//! and bar paint, exaggerating just the thickness so a side dock stays legible.
use super::*;
use crate::settings::desktop::PanelStyle;
use cosmic::iced::{Point, Rectangle, Size, mouse};
use cosmic::widget::canvas;

#[derive(Clone, Copy, PartialEq)]
pub(in crate::settings::view) struct Bar {
    pub edge: Anchor,
    shape: PanelStyle,
    kind: PanelKind,
    color: Color,
}

impl Bar {
    pub fn current(settings: &Settings, draft: &PanelDraft) -> Self {
        let paint = paint::Bars::current(
            &settings.config,
            settings.desktop.islands.installation.installed(),
            settings.desktop.bar_colors,
        );
        Self::from_draft(draft, paint)
    }

    pub fn from_draft(draft: &PanelDraft, paint: paint::Bars) -> Self {
        let kind = draft.kind();
        let shape = if paint.installed && draft.islands().known().is_some_and(|s| s.enabled) {
            PanelStyle::Islands
        } else if draft.extend().known() == Some(&true) {
            PanelStyle::FullWidth
        } else {
            PanelStyle::Compact
        };
        Self {
            edge: draft.anchor().known().copied().unwrap_or(match kind {
                PanelKind::Dock => Anchor::Bottom,
                PanelKind::Panel => Anchor::Top,
            }),
            shape,
            kind,
            color: paint.draft(draft).color,
        }
    }

    pub fn picture<'a>(
        self,
        settings: &Settings,
        shape: PanelStyle,
        height: f32,
    ) -> Element<'a, Message> {
        scene(
            settings.profiles.home_image().cloned(),
            height,
            [Self { shape, ..self }],
        )
    }
}

pub(in crate::settings::view) fn scene<'a>(
    wallpaper: Option<cosmic::widget::image::Handle>,
    height: f32,
    bars: impl IntoIterator<Item = Bar>,
) -> Element<'a, Message> {
    // No new image loads. A neutral surface also works for a solid color
    // background, and while the current wallpaper is still loading.
    let wallpaper = match wallpaper {
        Some(handle) => gallery::cover(handle, Length::Fill, height, 6.),
        None => container(cosmic::widget::space())
            .width(Length::Fill)
            .height(height)
            .class(cosmic::theme::Container::custom(|theme| {
                cosmic::iced::widget::container::Style {
                    background: Some(surface_color(theme, BASE).into()),
                    border: Border::default().rounded(6.),
                    ..Default::default()
                }
            }))
            .into(),
    };
    let bars = bars
        .into_iter()
        .map(|bar| canvas(bar).width(Length::Fill).height(height).into());
    cosmic::iced::widget::stack(std::iter::once(wallpaper).chain(bars))
        .width(Length::Fill)
        .height(height)
        .into()
}

impl Bar {
    fn paint(&self, frame: &mut canvas::Frame, size: Size) {
        let horizontal = self.edge.horizontal();
        let (length, depth) = if horizontal {
            (size.width, size.height)
        } else {
            (size.height, size.width)
        };
        let thickness = (depth * 0.23).min(if horizontal { 10. } else { 8. });
        let margin = (depth * 0.07).min(3.);
        if thickness < 3. || length < 20. {
            return;
        }
        let cross = match self.edge {
            Anchor::Top | Anchor::Left => margin,
            Anchor::Bottom | Anchor::Right => depth - thickness - margin,
        };
        let path = |start, inset, width, height, radius: f32| {
            let (p, s) = if horizontal {
                (Point::new(start, cross + inset), Size::new(width, height))
            } else {
                (Point::new(cross + inset, start), Size::new(height, width))
            };
            canvas::Path::rounded_rectangle(p, s, radius.into())
        };
        let ink = crate::desktop_theme::ink(Color::WHITE, self.color);
        let bar = |frame: &mut canvas::Frame, start, length, radius| {
            let path = path(start, 0., length, thickness, radius);
            frame.fill(
                &path,
                Color {
                    a: self.color.a.max(0.88),
                    ..self.color
                },
            );
            frame.stroke(
                &path,
                canvas::Stroke::default()
                    .with_color(Color { a: 0.6, ..ink })
                    .with_width(0.9),
            );
        };
        let span = match self.shape {
            PanelStyle::FullWidth => length - 4.,
            PanelStyle::Compact => length * 0.63,
            PanelStyle::Islands => length - 8.,
        };
        let start = (length - span) / 2.;
        if self.shape == PanelStyle::Islands {
            let part = (span - 8.) / 3.;
            for i in 0..3 {
                let x = start + (part + 4.) * i as f32;
                bar(frame, x, part, thickness / 2.);
                frame.fill(
                    &path(x + part * 0.25, thickness / 2. - 1., part * 0.5, 2., 1.),
                    ink,
                );
            }
        } else {
            bar(
                frame,
                start,
                span,
                if self.shape == PanelStyle::Compact {
                    thickness / 2.
                } else {
                    2.
                },
            );
            let dot = (thickness * 0.48).min(if horizontal { 5. } else { 3.5 });
            let center = thickness / 2.;
            if self.kind == PanelKind::Dock {
                let step = dot + 2.;
                let count = (((span - 4.) / step) as usize).min(if horizontal { 6 } else { 4 });
                for i in 0..count {
                    let x = (length - count as f32 * step) / 2. + 1. + step * i as f32;
                    frame.fill(&path(x, center - dot / 2., dot, dot, 1.3), ink);
                }
            } else {
                frame.fill(&path(start + 3., center - 1.5, span * 0.19, 3., 1.), ink);
                for i in 0..(if span < 26. { 1 } else { 3 }) {
                    frame.fill(
                        &path(start + span - 6. - 4. * i as f32, center - 1.5, 3., 3., 1.5),
                        ink,
                    );
                }
            }
        }
    }
}

#[derive(Default)]
pub(in crate::settings::view) struct State {
    last: std::cell::Cell<Option<Bar>>,
    geometry: canvas::Cache,
}

impl canvas::Program<Message, cosmic::Theme> for Bar {
    type State = State;

    fn draw(
        &self,
        state: &State,
        renderer: &cosmic::Renderer,
        _: &cosmic::Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        if state.last.replace(Some(*self)) != Some(*self) {
            state.geometry.clear();
        }
        vec![state.geometry.draw(renderer, bounds.size(), |frame| {
            self.paint(frame, bounds.size())
        })]
    }
}
