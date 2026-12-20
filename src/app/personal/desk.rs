use super::*;
use crate::widgets::{
    desk::{Appointment, Brief, Shortcut, Target},
    runtime::{BriefAction, PadEdit},
};

impl Cards {
    pub(in crate::app) fn daily_brief(&self) -> Brief {
        let now = Local::now();
        let today = now.date_naive();
        let c = &self.config;
        let city = c.location.as_ref().map(|l| l.name.clone());
        let weather = self.weather.as_ref().filter(|_| city.is_some()).map(|w| {
            let current = &w.current;
            let description = data::weather_description(current.weather_code).into();
            let icon = match current.weather_code {
                0 | 1 if current.is_day == 0 => "weather-clear-night-symbolic",
                0 | 1 => "weather-clear-symbolic",
                2 | 3 => "weather-few-clouds-symbolic",
                45 | 48 => "weather-fog-symbolic",
                71..=77 | 85 | 86 => "weather-snow-symbolic",
                95..=99 => "weather-storm-symbolic",
                _ => "weather-showers-symbolic",
            };
            (
                forecast_temperature_in(c.weather, Some(&current.temperature_2m)),
                description,
                icon,
            )
        });
        let weather_status = weather.as_ref().and_then(|_| {
            weather_status(c, self.weather_at.as_deref(), self.weather_error, now)
                .map(|status| status.replace('\n', " · "))
        });
        let mut brief = Brief {
            weather_status,
            weather,
            city,
            ..Default::default()
        };
        if c.briefing.show_agenda {
            let data = self.calendar_month_data(today);
            let connected = self.calendar_connection.connected();
            let agenda = recipe::calendar::reading(
                c,
                data.filter(|_| connected),
                &[today],
                now,
                false,
                connected,
                if today.with_day(1) == Some(self.month) {
                    self.calendar_error
                } else {
                    self.calendar_today_error
                },
            );
            brief.calendar_note = agenda.status;
            brief.events = agenda
                .agenda
                .into_iter()
                .map(|e| Appointment {
                    time: e.time,
                    title: e.title,
                    key: e.details,
                })
                .collect();
        }
        brief.reminder = c.countdown.event.as_ref().and_then(|event| {
            let r = event.reading(now, c.clock.format_24h)?;
            (r.value != "Reached").then(|| {
                (
                    event.title.clone(),
                    format!("{} {}", r.value, r.unit).trim_end().into(),
                )
            })
        });
        brief
    }
    pub(super) fn brief_action(&mut self, action: BriefAction) -> Task<Message> {
        match action {
            BriefAction::Calendar if self.calendar_connection.connected() => {
                self.calendar_details = None;
                self.open_reading(Widget::Calendar)
            }
            BriefAction::Calendar => self.handle_update(Message::WidgetSettings(Widget::Calendar)),
            BriefAction::Weather if self.config.location.is_some() => {
                self.open_reading(Widget::Weather)
            }
            BriefAction::Weather => self.handle_update(Message::WidgetSettings(Widget::Weather)),
            BriefAction::Event(key)
                if self.config.briefing.show_agenda
                    && !self.config.calendar_private
                    && self
                        .daily_brief()
                        .events
                        .iter()
                        .any(|e| e.key.as_ref() == Some(&key)) =>
            {
                self.handle_update(Message::AgendaLink(Widget::Calendar, key))
            }
            BriefAction::Event(_) => Task::none(),
            BriefAction::Countdown => {
                self.handle_update(Message::WidgetSettings(Widget::Countdown))
            }
        }
    }

    pub(super) fn shortcut_action(
        &mut self,
        session: Session,
        shortcut: Shortcut,
    ) -> Task<Message> {
        if !self.config.quick_launch.items.contains(&shortcut) || !shortcut.valid() {
            return Task::none();
        }
        self.tools.personal.launch_problem = None;
        match &shortcut.target {
            Target::App { id, .. } => self.launch("gtk-launch", vec![id.clone()]),
            Target::Link { url } => self.launch("xdg-open", vec![url.clone()]),
            Target::Folder { path } => {
                let path = path.clone();
                cosmic::task::future(async move {
                    let exists = tokio::task::spawn_blocking(move || path.is_dir())
                        .await
                        .unwrap_or(false);
                    Message::Personal((session, Event::OpenFolder(shortcut, exists)))
                })
            }
        }
    }

    pub(super) fn pad_action(&mut self, session: Session, edit: PadEdit) -> Task<Message> {
        let in_peek = self
            .peek
            .as_ref()
            .is_some_and(|peek| peek.widgets.contains(&Widget::Scratchpad));
        let s = &mut self.tools.personal;
        let pad = &mut s.pad;
        if pad.history.private {
            return Task::none();
        }
        pad.problem = None;
        match edit {
            PadEdit::New | PadEdit::Edit(_) if !pad.receiving && pad.draft.is_none() => {
                let (editing, draft) = if let PadEdit::Edit(id) = edit {
                    if !self.config.scratchpad.show_preview {
                        return Task::none();
                    }
                    let Some(note) = pad
                        .history
                        .items
                        .iter()
                        .find(|(key, _)| *key == id)
                        .and_then(|(_, clip)| clip.editable_note())
                    else {
                        return Task::none();
                    };
                    (Some(id), note.to_owned())
                } else {
                    (None, String::new())
                };
                let task = if in_peek {
                    Task::none()
                } else if self.can_interact_with_tool(Widget::Scratchpad) {
                    self.interact_with_tool(Widget::Scratchpad)
                } else {
                    return Task::none();
                };
                self.tools.personal.pad.editing = editing;
                self.tools.personal.pad.draft = Some(draft);
                return task.chain(cosmic::widget::text_input::focus("scratchpad-input".into()));
            }
            PadEdit::Write(text) if pad.draft.is_some() => {
                pad.draft = Some(text.chars().take(2000).collect());
            }
            PadEdit::Keep | PadEdit::Cancel if pad.draft.is_some() => {
                let draft = pad.draft.take().unwrap();
                let editing = pad.editing.take();
                if matches!(edit, PadEdit::Keep)
                    && !draft.trim().is_empty()
                    && editing.is_none_or(|id| {
                        self.config.scratchpad.show_preview
                            && pad.history.items.iter().any(|(key, _)| *key == id)
                    })
                {
                    if let Some(id) = editing {
                        pad.history.remove(id);
                    }
                    // This text was composed here. It is never sent to a clipboard unless copied.
                    let text = if editing.is_some() {
                        draft.as_str()
                    } else {
                        draft.trim()
                    };
                    pad.history.push(clipboard::Clip::Text(text.into()));
                    s.offsets.remove(&Widget::Scratchpad);
                }
                if self.interacting_tool == Some(Widget::Scratchpad) {
                    return self.leave_tool();
                }
            }
            PadEdit::Hover(value) => pad.dropping = value,
            PadEdit::Paste | PadEdit::Drop(..) if !pad.receiving && pad.draft.is_none() => {
                pad.history.generation = pad.history.generation.wrapping_add(1);
                pad.receiving = true;
                pad.dropping = false;
                let ticket = pad.history.generation;
                return cosmic::task::future(async move {
                    let clip = match edit {
                        PadEdit::Drop(mime, data) => {
                            tokio::task::spawn_blocking(move || clipboard::from_drop(&mime, data))
                                .await
                                .ok()
                                .flatten()
                        }
                        _ => clipboard::paste().await,
                    };
                    Message::Personal((session, Event::PadClip(ticket, clip)))
                });
            }
            PadEdit::Copy(id) => {
                if pad.history.select(id) {
                    s.offsets.remove(&Widget::Scratchpad);
                }
            }
            PadEdit::Forget(id) => pad.history.remove(id),
            PadEdit::Clear => {
                pad.history.generation = pad.history.generation.wrapping_add(1);
                pad.receiving = false;
                pad.history.clear();
                s.offsets.remove(&Widget::Scratchpad);
            }
            _ => {}
        }
        Task::none()
    }
}
