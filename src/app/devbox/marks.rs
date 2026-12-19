//! Live instruments use native canvas primitives. A changing sensor value
//! never creates a new image handle or changes the widget's saved footprint.
use super::*;
use crate::desktop_theme::{Family, Finish};
use cosmic::iced::{Point, Rectangle, mouse, widget::stack};
use cosmic::widget::canvas;
use std::f32::consts::{FRAC_PI_2, TAU};

pub(in crate::app) fn meter<'a>(
    segments: &[(f32, Color)],
    p: Palette,
    finish: Finish,
) -> Element<'a, Message> {
    let track = Color {
        a: 0.16,
        ..p.accent
    };
    canvas(Meter {
        segments: segments.to_vec(),
        track,
        finish,
    })
    .width(Length::Fill)
    .height(INDICATOR_HEIGHT)
    .into()
}

struct Meter {
    segments: Vec<(f32, Color)>,
    track: Color,
    finish: Finish,
}

impl<Message> canvas::Program<Message, cosmic::Theme> for Meter {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &cosmic::Renderer,
        theme: &cosmic::Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let width = bounds.width;
        let mid = bounds.height * 0.5;
        let family = self.finish.family;
        let plain = theme.cosmic().is_high_contrast;
        let height = if plain {
            bounds.height
        } else {
            match family {
                Family::Air | Family::Folio => 2.,
                Family::Edge => 3.,
                _ => bounds.height,
            }
        };
        let paint = |frame: &mut canvas::Frame, start: f32, end: f32, color: Color| {
            if end <= start {
                return;
            }
            let y = mid - height * 0.5;
            if !plain && family == Family::Signal {
                let pitch = width / (width / 9.).round().max(1.);
                let mut x = (start / pitch).floor() * pitch;
                while x < end {
                    let left = x.max(start);
                    let right = (x + pitch * 0.77).min(end);
                    if right > left {
                        frame.fill_rectangle(
                            Point::new(left, y),
                            Size::new(right - left, height),
                            color,
                        );
                    }
                    x += pitch;
                }
                return;
            }
            let radius = (height * 0.5).min((end - start) * 0.5);
            let track = canvas::Path::rounded_rectangle(
                Point::new(start, y),
                Size::new(end - start, height),
                radius.into(),
            );
            frame.fill(&track, color);
        };
        paint(&mut frame, 0., width, self.track);
        let mut start = 0.;
        for (i, &(fraction, color)) in self.segments.iter().enumerate() {
            if !fraction.is_finite() || fraction <= 0. {
                continue;
            }
            let end = (start + fraction * width).min(width);
            paint(&mut frame, start, end, color);
            if !plain && i == 0 && end > 1. {
                match family {
                    Family::Soda => {
                        let mut x = 4.;
                        while x < end - 5. {
                            frame.stroke(
                                &canvas::Path::line(
                                    Point::new(x, mid + 1.7),
                                    Point::new(x + 3.4, mid - 1.7),
                                ),
                                canvas::Stroke::default().with_width(2.).with_color(Color {
                                    a: 0.52,
                                    ..Color::WHITE
                                }),
                            );
                            x += 7.;
                        }
                    }
                    Family::Folio | Family::Edge | Family::Air => {
                        frame.fill(
                            &canvas::Path::circle(
                                Point::new(end.min((width - 2.5).max(0.)), mid),
                                mid,
                            ),
                            color,
                        );
                    }
                    Family::Aurora | Family::Ink | Family::Mist | Family::Orbit => {
                        let secondary = crate::widget_style::tint(
                            self.finish.second,
                            color,
                            self.finish.strength * 0.62,
                        );
                        let gradient =
                            canvas::gradient::Linear::new(Point::ORIGIN, Point::new(end, 0.))
                                .add_stop(0., secondary)
                                .add_stop(1., color);
                        let path = canvas::Path::rounded_rectangle(
                            Point::new(0., mid - height * 0.5),
                            Size::new(end, height),
                            (end.min(height) * 0.5).into(),
                        );
                        frame.fill(&path, gradient);
                    }
                    _ => {}
                }
            }
            start = end;
        }
        vec![frame.into_geometry()]
    }
}

pub(super) const ROW_GROWTH: f32 = 44.;

pub(super) struct Gauge {
    title: &'static str,
    value: f32,
    cache: f32,
    detail: String,
    hot: bool,
}

impl Gauge {
    fn new(section: DevboxSection, m: &Metrics) -> Option<Self> {
        let mut cache = 0.;
        let mut hot = false;
        let (title, value, detail) = match section {
            DevboxSection::Cpu if m.measured => {
                hot = m.cpu_temperature.is_some_and(|temp| temp >= 85.);
                (
                    "CPU",
                    m.cpu / 100.,
                    m.cpu_temperature
                        .map_or_else(String::new, |t| format!("{t:.0}°C")),
                )
            }
            DevboxSection::Memory if m.memory_total > 0. => {
                cache = (m.memory_cache / m.memory_total).clamp(0., 1.);
                ("Memory", m.memory_used / m.memory_total, memory_summary(m))
            }
            DevboxSection::Disk => {
                let (used, total) = m.disk.filter(|(_, t)| *t > 0.)?;
                (
                    "Disk",
                    (used / total) as f32,
                    format!("{used:.0} / {total:.0} GB"),
                )
            }
            DevboxSection::Gpu if m.gpus.len() == 1 && !m.gpus[0].asleep => {
                let gpu = &m.gpus[0];
                ("GPU", gpu.utilization? / 100., gpu_detail(gpu))
            }
            _ => return None,
        };
        value.is_finite().then_some(Self {
            title,
            value,
            cache,
            detail,
            hot,
        })
    }

    fn view<'a>(self, height: f32, accent: Color, p: Palette) -> Element<'a, Message> {
        let large = height >= 88.;
        let diameter = if large { height - 16. } else { height.min(61.) };
        let track = canvas(Ring {
            value: self.value,
            cache: self.cache,
            accent,
        })
        .width(diameter)
        .height(diameter);
        let color = if self.hot {
            crate::widget_style::warning_ink(HOT)
        } else {
            p.foreground
        };
        let value = metric_text(
            format!("{:.0}%", self.value * 100.),
            if large { 18. } else { 13. },
            color,
        );
        let label = metric_text(self.title, if large { 12. } else { 11. }, p.muted);
        let contents = if large {
            column::with_children(vec![value, label])
                .align_x(Alignment::Center)
                .into()
        } else {
            value
        };
        let dial = stack(vec![
            track.into(),
            container(contents)
                .width(diameter)
                .height(diameter)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .into(),
        ]);
        let contents: Element<'a, Message> = if large {
            column::with_children(vec![dial.into(), metric_text(self.detail, 11., p.muted)])
                .align_x(Alignment::Center)
                .spacing(1.)
                .into()
        } else {
            let details = self
                .detail
                .split(" · ")
                .map(|s| metric_text(s.replace(" / ", "/"), 10., p.muted));
            let text = column::with_children(
                std::iter::once(metric_text(self.title, 12., p.foreground))
                    .chain(details)
                    .collect::<Vec<_>>(),
            )
            .spacing(1.);
            row::with_children(vec![dial.into(), text.into()])
                .align_y(Alignment::Center)
                .spacing(5.)
                .into()
        };
        container(contents)
            .width(Length::Fill)
            .height(height)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into()
    }
}

/// Only pair adjacent readings. Multiple GPUs or a sleeping device keep
/// their individual rows, without suppressing earlier CPU and memory rings.
pub(super) fn orbit_gauges(
    sections: &[DevboxSection],
    prefs: &DevboxPreferences,
    m: &Metrics,
    capacity: usize,
) -> Vec<[Gauge; 2]> {
    if prefs.memory_cache || prefs.swap || MetricHistories::any_enabled(prefs) {
        return Vec::new();
    }
    sections
        .chunks_exact(2)
        .take(capacity)
        .map_while(|pair| Some([Gauge::new(pair[0], m)?, Gauge::new(pair[1], m)?]))
        .collect()
}

pub(super) fn orbit_row<'a>(
    pair: [Gauge; 2],
    index: usize,
    finish: Finish,
    p: Palette,
    extra: f32,
) -> Element<'a, Message> {
    let secondary = crate::desktop_theme::ink(
        crate::widget_style::tint(finish.second, p.accent, finish.strength),
        p.background,
    );
    let mut accents = [p.accent, secondary];
    if index % 2 == 1 {
        accents.reverse();
    }
    let height = 2. * (HEADER_HEIGHT + LINE_GAP + INDICATOR_HEIGHT) + SECTION_GAP + extra;
    let cells = pair
        .into_iter()
        .zip(accents)
        .map(|(gauge, accent)| gauge.view(height, accent, p));
    row::with_children(cells.collect::<Vec<_>>())
        .spacing(4.)
        .into()
}

struct Ring {
    value: f32,
    cache: f32,
    accent: Color,
}

impl<Message> canvas::Program<Message, cosmic::Theme> for Ring {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &cosmic::Renderer,
        _: &cosmic::Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let center = frame.center();
        let diameter = bounds.width.min(bounds.height);
        let width = diameter * 0.071;
        let radius = diameter * 0.44;
        let track = canvas::Stroke::default()
            .with_width(width)
            .with_line_cap(canvas::LineCap::Round);
        frame.stroke(
            &canvas::Path::circle(center, radius),
            track.clone().with_color(Color {
                a: 0.17,
                ..self.accent
            }),
        );
        let value = self.value.clamp(0., 1.);
        for (portion, a) in [((value + self.cache).min(1.), 0.4), (value, 1.)] {
            if portion <= 0. || (self.cache <= 0. && a < 1.) {
                continue;
            }
            let arc = canvas::Path::new(|b| {
                b.arc(canvas::path::Arc {
                    center,
                    radius,
                    start_angle: (-FRAC_PI_2).into(),
                    end_angle: (TAU * portion - FRAC_PI_2).into(),
                })
            });
            frame.stroke(&arc, track.clone().with_color(Color { a, ..self.accent }));
        }
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orbit_keeps_pairs_before_multiple_gpus_and_all_device_readings() {
        let mut config = Config::default();
        config.appearance.family = Some(Family::Orbit);
        let sections = config.devbox.ordered_sections();
        let gpu = data::GpuMetrics {
            utilization: Some(57.),
            memory: Some((384 << 20, 512 << 20)),
            ..Default::default()
        };
        let mut m = Metrics {
            measured: true,
            cpu: 31.,
            memory_used: 8.,
            memory_total: 16.,
            disk: Some((72., 256.)),
            gpus: vec![gpu],
            ..Default::default()
        };
        let prefs = &config.devbox;
        let grid = orbit_gauges(&sections, prefs, &m, 2);
        assert_eq!(grid.len(), 2);
        assert_eq!(grid[1][1].detail, "384 / 512 MB");
        assert_eq!(orbit_gauges(&sections, prefs, &m, 1).len(), 1);
        assert!(orbit_gauges(&sections, prefs, &m, 0).is_empty());
        m.gpus[0].asleep = true;
        assert_eq!(orbit_gauges(&sections, prefs, &m, 2).len(), 1);
        m.gpus.push(data::GpuMetrics {
            utilization: Some(22.),
            memory: Some((276 << 20, 512 << 20)),
            ..Default::default()
        });
        let gauges = orbit_gauges(&sections, prefs, &m, 3);
        assert_eq!(gauges.len(), 1);
        assert_eq!(gauges[0][0].title, "CPU");
        assert_eq!(gauges[0][1].title, "Memory");
        let histories = MetricHistories::default();
        for height in [natural_height(&config, 2), 347.] {
            let mut native = crate::native_test::Native::new(Size::new(364., height));
            let card = || super::super::view(&config, &m, &histories, height);
            native.capture(
                card(),
                &cosmic::Theme::dark(),
                &format!("orbit-gpus-{height}"),
            );
            let labels = native.all_text(card());
            assert!(!labels.iter().any(|text| text.contains("384 / 512")));
            assert!(labels.iter().any(|text| text.contains("276 / 512 MB")));
            for label in [
                "CPU", "31%", "Memory", "Disk", "GPU 1", "Sleeping", "GPU 2", "22%", "Network",
                "Uptime",
            ] {
                assert!(labels.iter().any(|text| text == label), "{labels:?}");
            }
        }
    }
}
