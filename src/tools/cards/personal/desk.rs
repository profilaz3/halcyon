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
        let mut header = vec![line(date, 12., p.accent)];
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
            top.push(ink_icon(icon, if short { 19 } else { 24 }, p.accent));
            top.push(light(temp, if short { 22. } else { 28. }, p.foreground));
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
        let mut body = vec![identified(head, "briefing-weather")];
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
        down(body, 8)
    }

    pub(super) fn launcher(&self) -> Card {
        let w = Widget::QuickLaunch;
        let p = self.p;
        let items = &self.config.quick_launch.items;
        if items.is_empty() {
            return self.setup(
                w,
                "Pin the apps, folders and links you reach for.",
                "Choose shortcuts",
            );
        }
        let labels = self.config.quick_launch.show_labels;
        let cols = (self.w / if labels { 68. } else { 54. })
            .floor()
            .clamp(2., 8.) as usize;
        let budget = if self.state.launch_problem.is_some() {
            self.h - 24.
        } else {
            self.h
        };
        let rows = ((budget - 34.) / if labels { 56. } else { 42. })
            .floor()
            .max(1.) as usize;
        let (range, page) = self.page(w, items.len(), cols * rows);
        let mut actions: Vec<_> = page.into_iter().collect();
        actions.push(identified(
            tool(
                "list-add-symbolic",
                "Edit shortcuts",
                Action::Settings(w),
                p.accent,
            ),
            "quick_launch-add",
        ));
        let mut body = vec![self.heading("Quick Launch", actions)];
        let h = ((budget - 33.) / range.len().div_ceil(cols) as f32 - 4.).clamp(37., 83.);
        let size = (h - if labels { 21. } else { 8. }).clamp(20., 40.) as u16;
        let width = (self.w / cols as f32).floor();
        let start = range.start;
        for (r, chunk) in items[range].chunks(cols).enumerate() {
            let mut buttons = vec![];
            for (i, item) in chunk.iter().enumerate() {
                let icon = icon::from_name(item.icon().to_owned())
                    .fallback(Some(icon::IconFallback::Names(vec![
                        "application-x-executable".into(),
                    ])))
                    .size(size)
                    .icon();
                let mut parts = vec![icon.into()];
                if labels {
                    parts.push(
                        container(line(&item.name, 12., p.foreground))
                            .max_width(width - 6.)
                            .clip(true)
                            .into(),
                    );
                }
                let cap = column::with_children(parts)
                    .spacing(4)
                    .align_x(Alignment::Center);
                let content = container(cap).center_x(width).center_y(h).clip(true);
                let action = cosmic::widget::button::custom(content)
                    .name(item.name.clone())
                    .padding(0)
                    .class(cosmic::theme::Button::Text)
                    .on_press(Action::Launch(item.clone()));
                let button = if labels && item.name.chars().count() as f32 * 7. < width - 6. {
                    action.into()
                } else {
                    cosmic::widget::tooltip(
                        action,
                        cosmic::widget::text::body(item.name.clone()),
                        cosmic::widget::tooltip::Position::Top,
                    )
                    .into()
                };
                buttons.push(identified(
                    button,
                    format!("quick_launch-{}", start + r * cols + i),
                ));
            }
            body.push(across(buttons, 0));
        }
        if let Some(error) = self.state.launch_problem {
            body.push(line(error, 12., warning()));
        }
        down(body, 4)
    }

    pub(super) fn scratchpad(&self) -> Card {
        let p = self.p;
        let w = Widget::Scratchpad;
        let board = &self.state.pad;
        let clips = &board.history;
        if clips.private {
            return self.message(w, "Hidden while locked or in fullscreen.", None);
        }
        if board.dropping {
            return self.message(w, "Drop to keep a copy here", None);
        }
        if let Some(draft) = &board.draft {
            let keep = (!draft.trim().is_empty()).then_some(Action::Pad(PadEdit::Keep));
            let input = cosmic::widget::text_input("Type a note or link", draft.clone())
                .id("scratchpad-input".into())
                .on_input(|text| Action::Pad(PadEdit::Write(text)))
                .on_submit_maybe(keep.clone().map(|action| move |_| action.clone()));
            return down(
                vec![
                    self.heading(
                        "New note",
                        vec![
                            chip(None, "Cancel", Some(Action::Pad(PadEdit::Cancel)), p, false),
                            identified(chip(None, "Keep", keep, p, true), "scratchpad-keep"),
                        ],
                    ),
                    input.into(),
                    line("Only kept in this session", 12., p.muted),
                ],
                8,
            );
        }
        let new_note = || {
            identified(
                chip(
                    Some("list-add-symbolic"),
                    "Note",
                    (!board.receiving).then_some(Action::Pad(PadEdit::New)),
                    p,
                    false,
                ),
                "scratchpad-new",
            )
        };
        let paste = identified(
            chip(
                None,
                if board.receiving {
                    "Pasting…"
                } else {
                    "Paste"
                },
                (!board.receiving).then_some(Action::Pad(PadEdit::Paste)),
                p,
                true,
            ),
            "scratchpad-paste",
        );
        let (range, page) = self.page(
            w,
            clips.items.len(),
            ((self.h - 64.) / 36.).floor().max(1.) as usize,
        );
        let mut actions: Vec<_> = page.into_iter().collect();
        actions.push(paste);
        let mut rows = vec![self.heading("Scratchpad", actions)];
        if clips.items.is_empty() {
            rows.push(pad());
            rows.push(label(
                board
                    .problem
                    .unwrap_or("Drop text, links or a picture here, or paste a copy."),
                13.,
                if board.problem.is_some() {
                    warning()
                } else {
                    p.muted
                },
            ));
            rows.push(pad());
            rows.push(across(
                vec![new_note(), wide(line("Clears on exit", 12., p.muted))],
                10,
            ));
            return down(rows, 5);
        }
        for (index, (id, clip)) in clips.items[range.clone()].iter().enumerate() {
            let show = self.config.scratchpad.show_preview;
            let (icon, kind) = match clip {
                clipboard::Clip::Png { preview, .. } if show => (
                    cosmic::widget::image(preview.clone())
                        .width(32.)
                        .height(26.)
                        .into(),
                    "Image",
                ),
                clipboard::Clip::Png { .. } => {
                    (ink_icon("image-x-generic-symbolic", 17, p.accent), "Image")
                }
                clipboard::Clip::Text(s)
                    if s.starts_with("http://") || s.starts_with("https://") =>
                {
                    (graphs::link(p.accent), "Link")
                }
                _ => (ink_icon("text-x-generic-symbolic", 17, p.accent), "Text"),
            };
            let title = if show {
                clip.label()
            } else {
                format!("{kind} {}", range.start + index + 1)
            };
            let contents = across(
                vec![
                    icon,
                    wide(line(title, 13., p.foreground)),
                    ink_icon(
                        if clips.copied == Some(*id) {
                            "emblem-ok-symbolic"
                        } else {
                            "edit-copy-symbolic"
                        },
                        13,
                        p.muted,
                    ),
                ],
                7,
            );
            let copy = row_action(
                container(contents).center_y(28).into(),
                Some(Action::Pad(PadEdit::Copy(*id))),
                format!("Copy {kind}"),
            );
            rows.push(across(
                vec![
                    wide(identified(copy, format!("scratchpad-copy-{id}"))),
                    identified(
                        tool(
                            "window-close-symbolic",
                            "Remove item",
                            Action::Pad(PadEdit::Forget(*id)),
                            p.muted,
                        ),
                        format!("scratchpad-forget-{id}"),
                    ),
                ],
                6,
            ));
        }
        rows.push(pad());
        let status = board.problem.unwrap_or(if clips.copy_failed {
            "Copy failed"
        } else if clips.copied.is_some() {
            "Copied"
        } else {
            "Click to copy"
        });
        let action = press(
            line("Clear", 12., p.accent),
            Some(Action::Pad(PadEdit::Clear)),
            "Clear scratchpad",
        );
        rows.push(across(
            vec![
                new_note(),
                wide(line(status, 12., p.muted)),
                identified(action, "scratchpad-clear"),
            ],
            6,
        ));
        down(rows, 4)
    }
}
