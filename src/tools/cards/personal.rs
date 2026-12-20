//! Each card uses the same desktop renderer in Settings, with synthetic
//! inputs and no actions connected. Layout thresholds use the inner viewport.
mod clips;
mod desk;
mod graphs;
mod launcher;
mod lists;
mod readings;
mod samples;
mod scratchpad;
#[cfg(test)]
mod tests;

use super::*;
use crate::widgets::{
    clipboard, countdown, github, habits, mixer, network,
    runtime::{Action, State},
    storage,
};
use chrono::{Duration, Local};
type Card = Element<'static, Action>;

pub(crate) fn sample(widget: Widget, config: &Config, size: [f32; 2]) -> Card {
    let mut config = config.clone();
    let state = samples::readings(widget, &mut config);
    sample_view(widget, &config, size, &state)
}

fn sample_view(widget: Widget, config: &Config, size: [f32; 2], state: &State) -> Card {
    let example = (widget == Widget::Briefing).then(crate::widgets::desk::Brief::example);
    render(widget, config, size, state, example.as_ref())
}

pub(crate) fn view(
    widget: Widget,
    config: &Config,
    [width, height]: [f32; 2],
    state: &State,
) -> Card {
    render(widget, config, [width, height], state, None)
}

pub(crate) fn briefing(
    config: &Config,
    size: [f32; 2],
    state: &State,
    brief: &crate::widgets::desk::Brief,
) -> Card {
    render(Widget::Briefing, config, size, state, Some(brief))
}

fn render(
    widget: Widget,
    config: &Config,
    [width, height]: [f32; 2],
    state: &State,
    brief: Option<&crate::widgets::desk::Brief>,
) -> Card {
    let _scope = crate::widget_style::scope(config);
    let p = config.palette();
    let inset = match widget {
        Widget::QuickLaunch if height < 120. => [8, 10],
        Widget::QuickLaunch => [14, 14],
        Widget::Scratchpad if height < 140. => [9, 13],
        Widget::Scratchpad => [14, 16],
        _ => [PADDING; 2],
    };
    let pane = Pane {
        config,
        state,
        p,
        w: (width - 2. * f32::from(inset[1])).max(1.),
        h: (height - 2. * f32::from(inset[0])).max(1.),
    };
    let body = match widget {
        Widget::Mixer => pane.audio(),
        Widget::Storage => pane.storage(),
        Widget::Network => pane.network(),
        Widget::Github => pane.github(),
        Widget::Clipboard => pane.clipboard(),
        Widget::Countdown => pane.countdown(),
        Widget::Habits => pane.habits(),
        Widget::QuickLaunch => pane.launcher(),
        Widget::Scratchpad => pane.scratchpad(),
        Widget::Briefing => pane.brief(brief.unwrap_or(&crate::widgets::desk::Brief::default())),
        _ => unreachable!("not a personal widget"),
    };
    let frame = frame_inset(body, config, height, None, inset);
    if widget == Widget::Scratchpad && !state.pad.history.private && state.pad.draft.is_none() {
        desk::drop_area(frame)
    } else {
        frame
    }
}

struct Pane<'a> {
    config: &'a Config,
    state: &'a State,
    p: Palette,
    w: f32,
    h: f32,
}

fn wide(content: Card) -> Card {
    container(content).width(Length::Fill).into()
}
/// In a list the whole row is actionable, including the gap between
/// the text and its trailing indicator. Compact chips keep their natural width.
fn row_action(body: Card, action: Option<Action>, label: impl Into<String>) -> Card {
    match action {
        Some(action) => cosmic::widget::button::custom(body)
            .name(label.into())
            .padding(0)
            .width(Length::Fill)
            .class(cosmic::theme::Button::Text)
            .on_press(action)
            .into(),
        None => body,
    }
}

fn across(parts: Vec<Card>, gap: u16) -> Card {
    row::with_children(parts)
        .spacing(gap)
        .width(Length::Fill)
        .align_y(Alignment::Center)
        .into()
}
fn down(parts: Vec<Card>, gap: u16) -> Card {
    column::with_children(parts)
        .spacing(gap)
        .width(Length::Fill)
        .into()
}
fn pad() -> Card {
    cosmic::iced::widget::space().height(Length::Fill).into()
}
fn identified(card: Card, id: impl Into<String>) -> Card {
    container(card)
        .id(cosmic::widget::Id::new(id.into()))
        .into()
}
fn ink_icon(icon_name: &'static str, size: u16, tone: Color) -> Card {
    container(icon::from_name(icon_name).size(size).icon())
        .class(cosmic::theme::Container::custom(move |_| {
            cosmic::iced::widget::container::Style {
                icon_color: Some(tone),
                ..Default::default()
            }
        }))
        .into()
}
fn tool(name: &'static str, title: &str, click: Action, color: Color) -> Card {
    let glyph = tinted(
        ink_icon(name, 16, color),
        Color { a: 0.08, ..color },
        color,
        [6, 6],
        16.,
    );
    press(glyph, Some(click), title)
}
fn quiet_tool(icon: &'static str, name: &'static str, click: Action, tone: Color) -> Card {
    let glyph = container(ink_icon(icon, 16, tone))
        .center_x(28.)
        .center_y(28.);
    crate::tip::widget_tip(press(glyph.into(), Some(click), name), name)
}
fn short_number(value: f64, unit: &str) -> String {
    if value < 10. && value > 0. {
        format!("{value:.1} {unit}")
    } else {
        format!("{value:.0} {unit}")
    }
}
fn bytes(n: u64) -> String {
    let mut value = n as f64;
    for unit in ["B", "KB", "MB", "GB", "TB", "PB"] {
        if value < 1000. || unit == "PB" {
            return short_number(value, unit);
        }
        value /= 1000.;
    }
    unreachable!()
}

impl Pane<'_> {
    fn heading(&self, title: impl Into<String>, actions: Vec<Card>) -> Card {
        let mut row = vec![wide(card_title(title, self.p))];
        row.extend(actions);
        across(row, 6)
    }
    fn quiet_heading(&self, title: &str, summary: Vec<Card>, controls: Vec<Card>) -> Card {
        let row = |content: Vec<Card>| -> Card {
            container(self.heading(title, content)).center_y(28.).into()
        };
        reveal(row(summary), row(controls))
    }
    fn message(&self, w: Widget, note: &str, action: Option<(&str, Action)>) -> Card {
        let p = self.p;
        // Keep the explanation and its action together at every card size.
        // Empty plots use an illustration, never made-up data points.
        let mut parts = Vec::new();
        if let Some(art) = graphs::welcome(w, p) {
            parts.extend([art, card_title(w.title(), p)]);
        } else {
            let glyph = if w == Widget::Storage {
                graphs::disk(p.accent)
            } else {
                ink_icon(w.icon(), 18, p.accent)
            };
            parts.push(
                row::with_children(vec![glyph, card_title(w.title(), p)])
                    .spacing(7)
                    .align_y(Alignment::Center)
                    .into(),
            );
        }
        self.explanation(parts, note, action)
    }

    fn explanation(
        &self,
        mut parts: Vec<Card>,
        note: &str,
        action: Option<(&str, Action)>,
    ) -> Card {
        let p = self.p;
        parts.push(
            text::body(note.to_owned())
                .size(13.)
                .line_height(1.25)
                .font(font())
                .align_x(Alignment::Center)
                .class(cosmic::theme::Text::Color(p.muted))
                .into(),
        );
        if let Some((title, action)) = action {
            let id = format!("{}-action", action.widget().key());
            parts.push(identified(chip(None, title, Some(action), p, true), id));
        }
        let content = column::with_children(parts)
            .spacing(if self.h >= 174. { 12 } else { 7 })
            .align_x(Alignment::Center);
        container(content)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into()
    }
    fn setup(&self, w: Widget, note: &str, title: &str) -> Card {
        self.message(w, note, Some((title, Action::Settings(w))))
    }

    /// The position is an offset into the items. A change of size keeps the
    /// current item visible and removing the last item cannot leave a blank page.
    fn page_range(&self, w: Widget, count: usize, capacity: usize) -> std::ops::Range<usize> {
        let capacity = capacity.max(1);
        let offset = self
            .state
            .offsets
            .get(&w)
            .copied()
            .unwrap_or_default()
            .min(count.saturating_sub(1));
        let start = offset / capacity * capacity;
        start..count.min(start + capacity)
    }

    fn page(
        &self,
        w: Widget,
        count: usize,
        capacity: usize,
    ) -> (std::ops::Range<usize>, Option<Card>) {
        let capacity = capacity.max(1);
        let std::ops::Range { start, end } = self.page_range(w, count, capacity);
        let button = (count > capacity).then(|| {
            let title = format!("{}/{}", start / capacity + 1, count.div_ceil(capacity));
            let next = if end == count { 0 } else { end };
            let content = across(
                vec![
                    line(title, 12., self.p.muted),
                    ink_icon("go-next-symbolic", 13, self.p.muted),
                ],
                4,
            );
            // Keep the compact control at its natural width beside the title.
            let body = tinted(
                container(content).width(43.).center_y(24.).into(),
                Color {
                    a: 0.08,
                    ..self.p.muted
                },
                self.p.muted,
                [1, 7],
                15.,
            );
            identified(
                press(body, Some(Action::Page(w, next)), "Next page"),
                format!("{}-next", w.key()),
            )
        });
        (start..end, button)
    }

    fn countdown(&self) -> Card {
        let p = self.p;
        let Some(event) = &self.config.countdown.event else {
            return self.setup(
                Widget::Countdown,
                "Days until your next event.",
                "Choose a date",
            );
        };
        let Some(reading) = event.reading(Local::now(), self.config.clock.format_24h) else {
            return self.setup(
                Widget::Countdown,
                "This time is unavailable in your time zone.",
                "Edit time",
            );
        };
        let headline = self.quiet_heading(
            &event.title,
            vec![],
            vec![quiet_tool(
                "edit-symbolic",
                "Edit countdown",
                Action::Settings(Widget::Countdown),
                p.muted,
            )],
        );
        let tile = self.w >= 270. && self.h >= 139.;
        let large = self.h >= 191. && self.w >= 348.;
        let edge = if large { 80. } else { 58. };
        let available = self.w - if tile { edge + 18. } else { 0. };
        let size = if reading.unit.is_empty() {
            (available / (reading.value.chars().count().max(1) as f32 * 0.64))
                .clamp(22., 52.)
                .min(self.h * 0.30)
        } else {
            let digits = reading.value.chars().count().max(1) as f32;
            (self.h * 0.33)
                .clamp(30., 62.)
                .min(((available - 61.) / (digits * 0.59)).max(18.))
        };
        let mut figure = vec![light(reading.value, size, p.accent)];
        if !reading.unit.is_empty() {
            figure.push(line(reading.unit, 16., p.foreground));
        }
        let details = vec![
            row::with_children(figure)
                .align_y(Alignment::Center)
                .spacing(9)
                .into(),
            line(reading.when, if large { 15. } else { 13. }, p.muted),
        ];
        let body = if tile && let Ok(date) = event.date.parse::<chrono::NaiveDate>() {
            let month = container(line(
                date.format("%b").to_string().to_uppercase(),
                if large { 14. } else { 12. },
                crate::widget_style::on_accent(p),
            ))
            .center_x(edge)
            .center_y(edge * 0.34)
            .into();
            let day = container(line(
                date.format("%-d").to_string(),
                edge * 0.40,
                p.foreground,
            ))
            .center_x(edge)
            .center_y(edge * 0.66)
            .into();
            let face = |content: Card, color, top| {
                let radius: [f32; 4] = if top {
                    [10., 10., 0., 0.]
                } else {
                    [0., 0., 10., 10.]
                };
                container(content)
                    .class(cosmic::theme::Container::custom(move |_| {
                        cosmic::iced::widget::container::Style {
                            background: Some(Background::Color(color)),
                            border: Border {
                                radius: radius.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }
                    }))
                    .into()
            };
            let leaf = column::with_children(vec![
                face(month, p.accent, true),
                face(day, mix(p.accent, p.background, 0.13), false),
            ])
            .width(edge)
            .into();
            across(vec![wide(down(details, 2)), leaf], 12)
        } else {
            down(details, 2)
        };
        let mut parts = vec![headline, pad(), body, pad()];
        if self.config.countdown.show_progress {
            parts.push(track(reading.progress, p.accent, p));
        }
        down(parts, 3)
    }
}
