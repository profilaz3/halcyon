//! Small, event-driven plots. No animation timer or per-pixel history.
use super::*;
use cosmic::iced::{Point, Radians, Rectangle, mouse, widget::canvas};

enum Symbol {
    Note,
    Disk,
    Branch,
    Link,
    Network,
}

pub(super) fn note(c: Color) -> Card {
    symbol(Symbol::Note, c)
}
pub(super) fn disk(c: Color) -> Card {
    symbol(Symbol::Disk, c)
}
pub(super) fn branch(c: Color) -> Card {
    symbol(Symbol::Branch, c)
}
pub(super) fn link(c: Color) -> Card {
    symbol(Symbol::Link, c)
}
pub(super) fn network(c: Color) -> Card {
    symbol(Symbol::Network, c)
}

fn symbol(kind: Symbol, c: Color) -> Card {
    cosmic::widget::canvas(Plot::Icon(kind, c))
        .width(18.)
        .height(18.)
        .into()
}

enum Plot {
    Repository(Palette),
    Waiting(Palette),
    Icon(Symbol, Color),
    Week(Vec<bool>, Palette),
    Capacity(f32, Color, Color),
    Rates(Vec<Option<network::Rate>>, Palette),
    Activity([u16; github::DAYS], Palette),
}

pub(super) fn welcome(widget: Widget, p: Palette) -> Option<Card> {
    let art = match widget {
        Widget::Github => Plot::Repository(p),
        Widget::Network => Plot::Waiting(p),
        _ => return None,
    };
    Some(cosmic::widget::canvas(art).width(152.).height(46.).into())
}

pub(super) fn week(days: Vec<bool>, p: Palette) -> Card {
    cosmic::widget::canvas(Plot::Week(days, p))
        .width(61.)
        .height(10.)
        .into()
}

pub(super) fn capacity(volume: &storage::Volume, p: Palette, size: f32) -> Card {
    let used = volume.used().clamp(0., 1.);
    let color = if used >= 0.9 { warning() } else { p.accent };
    let ring = cosmic::widget::canvas(Plot::Capacity(
        used,
        color,
        mix(p.accent, p.background, 0.16),
    ))
    .width(size)
    .height(size);
    let amount = line(
        format!("{:.0}%", used * 100.),
        (size * 0.205).clamp(12., 20.),
        p.foreground,
    );
    cosmic::iced::widget::stack(vec![
        ring.into(),
        container(amount).center_x(size).center_y(size).into(),
    ])
    .width(size)
    .height(size)
    .into()
}

pub(super) fn upload_color(p: Palette) -> Color {
    if p.accent.g > p.accent.r && p.accent.g > p.accent.b {
        warning()
    } else {
        crate::desktop_theme::ink(Color::from_rgb8(101, 211, 185), p.background)
    }
}

pub(super) fn rates(t: &network::Traffic, p: Palette, height: f32) -> Card {
    cosmic::widget::canvas(Plot::Rates(t.points.iter().copied().collect(), p))
        .width(Length::Fill)
        .height(height)
        .into()
}

pub(super) fn activity(data: &github::Activity, p: Palette, size: f32) -> Card {
    cosmic::widget::canvas(Plot::Activity(data.days, p))
        .width(size * 6. / 7.)
        .height(size)
        .into()
}

impl canvas::Program<Action, cosmic::Theme> for Plot {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &cosmic::Renderer,
        _: &cosmic::Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        use std::f32::consts::{FRAC_PI_2, TAU};
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let (w, h) = (bounds.width, bounds.height);
        if w < 6. || h < 6. {
            return vec![];
        }
        let stroke = |color, width| {
            canvas::Stroke::default()
                .with_width(width)
                .with_color(color)
                .with_line_cap(canvas::LineCap::Round)
        };
        match self {
            Self::Icon(kind, c) => {
                let at = Point::new;
                let line = |frame: &mut canvas::Frame, a, b| {
                    frame.stroke(&canvas::Path::line(a, b), stroke(*c, 1.6));
                };
                match kind {
                    Symbol::Note => {
                        let page = canvas::Path::rounded_rectangle(
                            at(1.6, 2.5),
                            cosmic::iced::Size::new(14.8, 13.),
                            2.7.into(),
                        );
                        frame.stroke(&page, stroke(*c, 1.5));
                        line(&mut frame, at(5.4, 3.3), at(5.4, 14.7));
                        line(&mut frame, at(8.4, 7.), at(13., 7.));
                        line(&mut frame, at(8.4, 10.6), at(11.5, 10.6));
                    }
                    Symbol::Disk => {
                        for y in [2., 10.] {
                            let slot = canvas::Path::rounded_rectangle(
                                at(1.5, y),
                                cosmic::iced::Size::new(15., 6.),
                                2.2.into(),
                            );
                            frame.stroke(&slot, stroke(*c, 1.5));
                            frame.fill(&canvas::Path::circle(at(13.3, y + 3.), 1.), *c);
                        }
                    }
                    Symbol::Branch => {
                        for (x, y) in [(4., 3.5), (14., 5.), (4., 14.5)] {
                            frame.stroke(&canvas::Path::circle(at(x, y), 2.1), stroke(*c, 1.6));
                        }
                        line(&mut frame, at(4., 5.6), at(4., 12.4));
                        frame.stroke(
                            &canvas::Path::new(|b| {
                                b.move_to(at(14., 7.1));
                                b.bezier_curve_to(at(14., 12.), at(4., 8.), at(4., 12.4));
                            }),
                            stroke(*c, 1.6),
                        );
                    }
                    Symbol::Link => {
                        for invert in [false, true] {
                            let pt = |x: f32, y: f32| {
                                if invert {
                                    at(18. - x, 18. - y)
                                } else {
                                    at(x, y)
                                }
                            };
                            frame.stroke(
                                &canvas::Path::new(|b| {
                                    b.move_to(pt(7.2, 6.2));
                                    b.line_to(pt(10.6, 2.8));
                                    b.bezier_curve_to(pt(13.7, -0.3), pt(18.3, 4.3), pt(15.2, 7.4));
                                    b.line_to(pt(11.8, 10.8));
                                }),
                                stroke(*c, 1.8),
                            );
                        }
                        line(&mut frame, at(6.5, 11.5), at(11.5, 6.5));
                    }
                    Symbol::Network => {
                        for r in [5., 9., 13.] {
                            let arc = canvas::Path::new(|b| {
                                b.arc(canvas::path::Arc {
                                    center: at(9., 15.6),
                                    radius: r,
                                    start_angle: Radians(-FRAC_PI_2 - 0.65),
                                    end_angle: Radians(-FRAC_PI_2 + 0.65),
                                })
                            });
                            frame.stroke(&arc, stroke(*c, 1.7));
                        }
                        frame.fill(&canvas::Path::circle(at(9., 14.7), 1.5), *c);
                    }
                }
            }
            Self::Repository(p) => {
                let point = Point::new;
                let path = canvas::Path::new(|b| {
                    b.move_to(point(23., 32.));
                    b.bezier_curve_to(point(49., 32.), point(34., 12.), point(60., 12.));
                    b.line_to(point(90., 12.));
                    b.bezier_curve_to(point(116., 12.), point(102., 32.), point(129., 32.));
                });
                let rail = mix(p.accent, p.background, 0.45);
                frame.stroke(
                    &canvas::Path::line(point(4., 32.), point(148., 32.)),
                    stroke(rail, 2.),
                );
                frame.stroke(&path, stroke(p.accent, 2.));
                for (x, y, color) in [
                    (23., 32., rail),
                    (60., 12., p.accent),
                    (90., 12., p.accent),
                    (129., 32., p.accent),
                ] {
                    let node = canvas::Path::circle(point(x, y), 4.5);
                    frame.fill(&node, p.background);
                    frame.stroke(&node, stroke(color, 2.));
                }
                frame.fill(&canvas::Path::circle(point(129., 32.), 2.), p.accent);
            }
            Self::Waiting(p) => {
                let center = Point::new(w / 2., h / 2.);
                for sign in [-1., 1.] {
                    for i in 0..5 {
                        let x = center.x + sign * (30. + 10. * i as f32);
                        let dot = canvas::Path::circle(Point::new(x, center.y), 1.8);
                        frame.fill(&dot, mix(p.accent, p.background, 0.60 - i as f32 * 0.1));
                    }
                }
                frame.fill(
                    &canvas::Path::circle(center, 22.),
                    Color { a: 0.1, ..p.accent },
                );
                for radius in [7., 12., 17.] {
                    let wave = canvas::Path::new(|b| {
                        b.arc(canvas::path::Arc {
                            center: Point::new(center.x, center.y + 8.),
                            radius,
                            start_angle: Radians(-FRAC_PI_2 - 0.74),
                            end_angle: Radians(-FRAC_PI_2 + 0.74),
                        })
                    });
                    frame.stroke(&wave, stroke(p.accent, 2.));
                }
                frame.fill(
                    &canvas::Path::circle(Point::new(center.x, center.y + 7.), 1.8),
                    p.accent,
                );
            }
            Self::Week(days, p) => {
                for (i, &complete) in days.iter().enumerate() {
                    let point = Point::new(3.5 + i as f32 * 9., h / 2.);
                    let dot = canvas::Path::circle(point, 2.8);
                    if complete {
                        frame.fill(&dot, p.accent);
                    } else if i == days.len() - 1 {
                        frame.stroke(&dot, stroke(p.muted, 1.));
                    } else {
                        frame.fill(&dot, mix(p.muted, p.background, 0.24));
                    }
                }
            }
            Self::Capacity(fraction, accent, track) => {
                let center = Point::new(w * 0.5, h * 0.5);
                let width = (w * 0.092).clamp(4., 10.);
                let radius = ((w.min(h) - width) / 2. - 1.).max(1.);
                frame.stroke(&canvas::Path::circle(center, radius), stroke(*track, width));
                if *fraction > 0. {
                    frame.stroke(
                        &canvas::Path::new(|b| {
                            b.arc(canvas::path::Arc {
                                center,
                                radius,
                                start_angle: Radians(-FRAC_PI_2),
                                end_angle: Radians(fraction * TAU - FRAC_PI_2),
                            })
                        }),
                        stroke(*accent, width),
                    );
                }
            }
            Self::Activity(days, p) => {
                let max = f32::from(*days.iter().max().unwrap_or(&1)).max(1.);
                let cell = (h / 7.).min(w / 6.);
                let side = (cell - 1.5).max(1.);
                for (i, &n) in days.iter().enumerate() {
                    let pt = Point::new((i / 7) as f32 * cell + 0.75, (i % 7) as f32 * cell + 0.75);
                    let strength = if n == 0 {
                        0.12
                    } else {
                        0.32 + 0.68 * (f32::from(n) / max).sqrt()
                    };
                    frame.fill(
                        &canvas::Path::rounded_rectangle(
                            pt,
                            cosmic::iced::Size::new(side, side),
                            (side * 0.25).into(),
                        ),
                        mix(p.accent, p.background, strength),
                    );
                }
            }
            Self::Rates(samples, p) => {
                let max = samples
                    .iter()
                    .flatten()
                    .flat_map(|sample| sample.per_second)
                    .fold(1_f32, f32::max);
                // Start with a short readable span. Expand to the actual
                // measured history and leave a break for each missed reading.
                let interval = |sample: &Option<network::Rate>| {
                    sample
                        .map_or(network::INTERVAL, |r| r.elapsed)
                        .as_secs_f32()
                };
                let span = samples.iter().map(interval).sum::<f32>().max(12.);
                let scale = (w - 6.) / span;
                let bottom = h - 3.;
                for y in [3., h * 0.5, bottom] {
                    frame.stroke(
                        &canvas::Path::line(Point::new(1., y), Point::new(w - 1., y)),
                        stroke(Color { a: 0.16, ..p.muted }, 1.),
                    );
                }
                for (channel, color) in [p.accent, upload_color(*p)].into_iter().enumerate() {
                    let mut last = None;
                    let mut x = w - 3.;
                    for sample in samples.iter().rev() {
                        let right = x;
                        x -= interval(sample) * scale;
                        let Some(rate) = sample else {
                            last = None;
                            continue;
                        };
                        let current = Point::new(
                            right,
                            bottom - (h - 6.) * (rate.per_second[channel] / max).clamp(0., 1.),
                        );
                        if let Some(previous) = last {
                            let line = canvas::Path::line(previous, current);
                            frame.fill(
                                &canvas::Path::new(|b| {
                                    b.move_to(previous);
                                    b.line_to(current);
                                    b.line_to(Point::new(current.x, bottom));
                                    b.line_to(Point::new(previous.x, bottom));
                                    b.close();
                                }),
                                Color { a: 0.10, ..color },
                            );
                            frame.stroke(&line, stroke(color, 1.7));
                        } else {
                            frame.fill(&canvas::Path::circle(current, 2.5), color);
                        }
                        last = Some(current);
                    }
                }
            }
        }
        vec![frame.into_geometry()]
    }
}
