use super::*;
use crate::widgets::{
    desk::Brief,
    runtime::{BriefAction, PadEdit},
};
use cosmic::iced::clipboard::dnd::DndAction;
use std::borrow::Cow;

pub(super) fn drop_area(body: Card) -> Card {
    let types = [
        "image/png",
        "image/jpeg",
        "text/uri-list",
        "text/plain;charset=utf-8",
        "text/plain",
        "UTF8_STRING",
    ];
    cosmic::widget::dnd_destination(body, types.into_iter().map(Cow::Borrowed).collect())
        .action(DndAction::Copy)
        .preferred_action(DndAction::Copy)
        .on_enter(|_, _, _| Action::Pad(PadEdit::Hover(true)))
        .on_leave(|| Action::Pad(PadEdit::Hover(false)))
        .on_finish(|mime, data, _, _, _| Action::Pad(PadEdit::Drop(mime, data)))
        .into()
}

impl Pane<'_> {
    pub(super) fn brief(&self, b: &Brief) -> Card {
        let p = self.p;
        let now = Local::now();
        let short = self.h < 151.;
        let date = now.format("%a, %b %-d").to_string();
        let mut header = vec![line(date, if short { 14. } else { 12. }, p.accent)];
        if !short {
            use chrono::Timelike;
            header.push(card_title(
                match now.hour() {
                    5..=11 => "Good morning",
                    12..=17 => "Good afternoon",
                    18..=22 => "Good evening",
                    _ => "Tonight",
                },
                p,
            ));
        }
        let mut top = vec![wide(down(header, 2))];
        if let Some((temp, _, icon)) = &b.weather {
            top.push(ink_icon(icon, if short { 20 } else { 27 }, p.accent));
            top.push(light(temp, if short { 23. } else { 32. }, p.foreground));
        } else {
            top.push(ink_icon("weather-few-clouds-symbolic", 18, p.accent));
        }
        let mut rows = vec![];
        if !short || b.weather.is_none() {
            let text = match (&b.weather, &b.city) {
                (Some((_, desc, _)), Some(city)) => format!("{city} · {desc}"),
                (Some((_, desc, _)), _) => desc.clone(),
                (_, Some(city)) => format!("Check the forecast for {city}"),
                _ => "Choose a city for weather →".into(),
            };
            rows.push(line(text, 12., p.muted));
        }
        // Even a compact briefing must distinguish saved temperatures
        // from current ones. Reserve a row before counting appointments.
        if let Some(status) = &b.weather_status {
            rows.push(line(status, 12., p.muted));
        }
        let header_height = if short {
            if rows.is_empty() { 28. } else { 48. }
        } else if b.weather_status.is_some() {
            85.
        } else {
            65.
        };
        rows.insert(0, across(top, 6));
        let head = row_action(
            down(rows, 3),
            Some(Action::Brief(BriefAction::Weather)),
            "Weather",
        );
        let head = identified(head, "briefing-weather");
        let mut body = vec![];
        let reminders = b.reminder.as_ref();
        let slots = (((self.h - header_height - 6.) / 26.).floor() as usize).max(1);
        let show_reminder = reminders.is_some() && (slots > 1 || !self.config.briefing.show_agenda);
        let slots = slots.saturating_sub(usize::from(show_reminder));
        if self.config.briefing.show_agenda {
            let note = b
                .calendar_note
                .as_deref()
                .or_else(|| b.events.is_empty().then_some("No more events today"));
            let mut available = slots;
            if let Some(note) = note {
                body.push(identified(
                    row_action(
                        across(
                            vec![
                                ink_icon("x-office-calendar-symbolic", 15, p.muted),
                                wide(line(note, 12., p.muted)),
                            ],
                            6,
                        ),
                        Some(Action::Brief(BriefAction::Calendar)),
                        "Calendar",
                    ),
                    "briefing-calendar",
                ));
                available = available.saturating_sub(1);
            }
            for (index, e) in b.events.iter().take(available).enumerate() {
                let timing = container(line(&e.time, 12., p.accent))
                    .width((self.w * 0.32).clamp(68., 104.))
                    .clip(true)
                    .into();
                let item = across(vec![timing, wide(line(&e.title, 14., p.foreground))], 6);
                let action = e
                    .key
                    .clone()
                    .map_or(BriefAction::Calendar, BriefAction::Event);
                body.push(identified(
                    row_action(
                        item,
                        Some(Action::Brief(action)),
                        format!("{} {}", e.time, e.title),
                    ),
                    format!("briefing-event-{index}"),
                ));
            }
            if b.events.len() > available && self.h >= 185. && available > 1 {
                body.pop();
                let count = b.events.len() - available + 1;
                body.push(row_action(
                    wide(line(format!("{count} more in Calendar →"), 12., p.accent)),
                    Some(Action::Brief(BriefAction::Calendar)),
                    "Open Calendar",
                ));
            }
        }
        if show_reminder && let Some((title, when)) = reminders {
            let row = across(
                vec![
                    ink_icon("alarm-symbolic", 15, p.accent),
                    wide(line(title, 13., p.foreground)),
                    line(when, 12., p.accent),
                ],
                7,
            );
            body.push(identified(
                row_action(
                    row,
                    Some(Action::Brief(BriefAction::Countdown)),
                    "Countdown",
                ),
                "briefing-reminder",
            ));
        } else if !self.config.briefing.show_agenda && reminders.is_none() {
            body.push(row_action(
                wide(line("Add a countdown →", 13., p.accent)),
                Some(Action::Brief(BriefAction::Countdown)),
                "Add a countdown",
            ));
        }
        // Keep the agenda's hit regions even. Let them grow with the card
        // until the rows are as tall as a comfortable pointer target.
        let row_height = ((self.h - header_height - 5.) / body.len().max(1) as f32).clamp(18., 42.);
        let mut rows = vec![head];
        if !body.is_empty() {
            let agenda = body
                .into_iter()
                .map(|row| container(row).center_y(row_height).into())
                .collect();
            rows.push(down(agenda, 0));
        }
        down(rows, 5)
    }
}
