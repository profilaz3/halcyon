//! Explicit, calendar-bound meeting controls. Note text never crosses the
//! session socket, and changing speakers never changes the microphone.
use super::*;
use crate::{tools::notes, widgets::mixer};
use cosmic::iced::Alignment;

pub(super) const EXTRA: f32 = 82.;
const MAX_DRAFT: usize = 1024;

#[derive(Default)]
pub struct Session {
    key: Option<String>,
    generation: u64,
    microphone: Option<mixer::Channel>,
    checked: bool,
    switching: bool,
    warning: Option<&'static str>,
    text: String,
    saving: bool,
    status: Option<&'static str>,
}

#[derive(Clone)]
pub enum Action {
    Open(String),
    Input(u64, Option<mixer::Channel>),
    SetMute(u64, mixer::Target, bool),
    Changed(u64, Option<mixer::Channel>, bool),
    Type(u64, String),
    Save(u64),
    Saved(u64, Result<(), &'static str>),
}

impl std::fmt::Debug for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Meeting action")
    }
}

fn send(action: Action) -> Message {
    Message::Live(Msg::Meeting(action))
}

fn current(input: Result<mixer::Mix, &'static str>) -> Option<mixer::Channel> {
    input.ok()?.main(mixer::Kind::Input).cloned()
}

async fn set_input(target: mixer::Target, muted: bool) -> (Option<mixer::Channel>, bool) {
    let before = current(mixer::read().await);
    if !before.as_ref().is_some_and(|c| c.target == target) {
        return (before, false);
    }
    let _ = mixer::apply(target.clone(), mixer::Control::Mute(muted)).await;
    let after = current(mixer::read().await);
    let verified = after
        .as_ref()
        .is_some_and(|c| c.target == target && c.muted == muted);
    (after, verified)
}

fn append(path: &std::path::Path, title: &str, when: &str, line: &str) -> Result<(), &'static str> {
    let original =
        notes::load_from(path).map_err(|_| "Couldn’t read Notes. Your draft is still here.")?;
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let prefix = if original.text.is_empty() || original.text.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    let next = format!(
        "{}{prefix}{when} · {title} — {}",
        original.text,
        line.trim()
    );
    if next.len() > notes::MAX_TEXT_BYTES {
        return Err("Notes is full. Free some space and try again.");
    }
    crate::config::with_nonblocking_locks(|| notes::save_at(path, &original.text, &next))
        .map(|_| ())
        .map_err(|error| match error {
            notes::SaveError::Conflict(_) => "Notes changed. Check Notes and try again.",
            _ => "Couldn’t save. Your draft is still here.",
        })
}

impl Applet {
    fn meetings(&self, now: i64) -> impl Iterator<Item = &bridge::Calendar> {
        self.snapshot
            .ongoing
            .iter()
            .chain(self.snapshot.calendar.iter())
            .filter(move |c| {
                self.active
                    && self.live()
                    && self.snapshot.preferences.calendar
                    && self.snapshot.quiet == Some(false)
                    && !self.snapshot.calendar_problem
                    && c.ends_at_ms > now
                    && c.ends_at_ms > c.starts_at_ms
                    && !c.all_day
                    && c.join.is_some()
            })
    }
    pub(in crate::activity_island) fn meeting_choice(&self, now: i64) -> Option<&bridge::Calendar> {
        self.meetings(now).next()
    }
    fn selected_meeting(&self, now: i64) -> Option<&bridge::Calendar> {
        let key = self.ui.meeting.key.as_ref()?;
        self.meetings(now).find(|event| *key == event.key)
    }
    pub(in crate::activity_island) fn in_meeting(&self) -> bool {
        self.popup.is_some()
            && self.kind == Kind::Calendar
            && !self.chooser
            && self.ui.view == View::Meeting
            && self.selected_meeting(self.now_ms).is_some()
    }
    pub(in crate::activity_island) fn expire_meeting(&mut self) -> bool {
        if self.ui.meeting.key.is_some() && self.selected_meeting(self.now_ms).is_none() {
            let generation = self.ui.meeting.generation.wrapping_add(1);
            self.ui.meeting = Session {
                generation,
                ..Default::default()
            };
            if self.ui.view == View::Meeting {
                self.ui.view = View::Card;
                return true;
            }
        }
        false
    }
    pub(in crate::activity_island) fn meeting_subscription(&self) -> Option<Subscription<Message>> {
        if !self.in_meeting() || !self.snapshot.preferences.microphone || crate::tools::preview() {
            return None;
        }
        let id = self.ui.meeting.generation;
        Some(
            mixer::subscription(id)
                .with(id)
                .map(|(id, result)| send(Action::Input(id, current(result)))),
        )
    }
    pub(super) fn meeting_update(&mut self, action: Action, now: Instant) -> Task<Message> {
        let now_ms = chrono::Utc::now().timestamp_millis();
        if let Action::Open(key) = action {
            if self.kind != Kind::Calendar
                || self.popup.is_none()
                || !self.showing_activity_card()
                || !self.meetings(now_ms).any(|e| e.key == key)
            {
                return Task::none();
            }
            let session = &mut self.ui.meeting;
            if session.key.as_ref() != Some(&key) {
                *session = Session {
                    key: Some(key),
                    generation: session.generation.wrapping_add(1),
                    ..Default::default()
                };
            }
            session.microphone = None;
            session.checked = false;
            self.ui.view = View::Meeting;
            self.next_clock = now;
            return self.regrow(now);
        }
        let Some(event) = self.selected_meeting(now_ms) else {
            return Task::none();
        };
        let title = event.title.clone();
        let visible = self.in_meeting();
        let mic = visible && self.snapshot.preferences.microphone;
        let session = &mut self.ui.meeting;
        let id = session.generation;
        match action {
            Action::Input(gen_id, device) if gen_id == id && mic && !session.switching => {
                session.microphone = device;
                session.checked = true;
            }
            Action::SetMute(gen_id, target, muted)
                if gen_id == id
                    && mic
                    && !session.switching
                    && session
                        .microphone
                        .as_ref()
                        .is_some_and(|c| c.target == target && c.muted != muted) =>
            {
                session.switching = true;
                session.warning = None;
                return cosmic::task::future(async move {
                    let (device, ok) = set_input(target, muted).await;
                    send(Action::Changed(id, device, ok))
                });
            }
            Action::Changed(gen_id, device, ok) if gen_id == id && session.switching => {
                session.switching = false;
                session.checked = true;
                session.microphone = device;
                session.warning = (!ok).then_some("Check the default input");
            }
            Action::Type(gen_id, text) if gen_id == id && visible && !session.saving => {
                if text.len() <= MAX_DRAFT && !text.chars().any(char::is_control) {
                    session.text = text;
                    session.status = None;
                } else {
                    session.status = Some("Use a short, single-line note.");
                }
            }
            Action::Save(gen_id)
                if gen_id == id
                    && visible
                    && !session.saving
                    && !session.text.trim().is_empty() =>
            {
                session.saving = true;
                session.status = Some("Saving…");
                let line = session.text.clone();
                let at = chrono::Local::now();
                let time = crate::config::time_of_day(&at, self.format_24h);
                let when = format!("{}, {time}", at.format("%b %-d"));
                return cosmic::task::future(async move {
                    let result = tokio::task::spawn_blocking(move || {
                        append(
                            &notes::path().ok_or("Notes is unavailable.")?,
                            &title,
                            &when,
                            &line,
                        )
                    })
                    .await
                    .unwrap_or(Err("Couldn’t save. Your draft is still here."));
                    send(Action::Saved(id, result))
                });
            }
            Action::Saved(gen_id, result) if gen_id == id && session.saving => {
                session.saving = false;
                session.status = Some(match result {
                    Ok(()) => {
                        session.text.clear();
                        "Saved to Notes"
                    }
                    Err(error) => error,
                });
            }
            _ => {}
        }
        Task::none()
    }

    pub(super) fn meeting_view<'a>(
        &'a self,
        p: Palette,
        tint: Color,
        reveal: f32,
    ) -> Element<'a, Message> {
        let Some(event) = self.selected_meeting(self.now_ms) else {
            return self.text("Meeting ended", 14., p.quiet);
        };
        let m = &self.ui.meeting;
        let id = m.generation;
        let left = event.ends_at_ms.saturating_sub(self.now_ms);
        let elapsed = self.now_ms.saturating_sub(event.starts_at_ms);
        let duration = event.ends_at_ms.saturating_sub(event.starts_at_ms);
        let (clock, line, fraction) = if elapsed < 0 {
            (
                elapsed.saturating_neg(),
                format!(
                    "Starts at {} · {} min",
                    clock_time(event.starts_at_ms, self.format_24h),
                    duration / 60_000
                ),
                0.,
            )
        } else {
            (
                left,
                format!(
                    "{} elapsed · Ends at {}",
                    timer_clock(elapsed.div_euclid(1_000) * 1_000),
                    clock_time(event.ends_at_ms, self.format_24h)
                ),
                (elapsed as f32 / duration as f32).clamp(0., 1.),
            )
        };
        let ring = ring_clock(p, tint, reveal, fraction, clock);
        let header = widget::row([
            ring,
            widget::column([
                self.text(&event.title, 16., alpha(p.ink, reveal)),
                self.text(line, 12., alpha(p.quiet, reveal)),
            ])
            .width(Length::Fill)
            .spacing(3)
            .into(),
            self.label_button(
                p,
                "meeting-join",
                "Join",
                tint,
                reveal,
                Role::Primary,
                event.join.clone().map(Message::Join),
            ),
        ])
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .spacing(10);
        let device = m
            .microphone
            .as_ref()
            .filter(|_| self.snapshot.preferences.microphone);
        let (glyph, label, button) = if let Some(c) = device {
            let glyph = if c.muted {
                "microphone-sensitivity-muted-symbolic"
            } else {
                "audio-input-microphone-symbolic"
            };
            let action = if m.switching {
                "Changing…"
            } else if c.muted {
                "Unmute"
            } else {
                "Mute"
            };
            let button = self.label_button(
                p,
                "meeting-mute",
                action,
                tint,
                reveal,
                Role::Quiet,
                (!m.switching).then(|| send(Action::SetMute(id, c.target.clone(), !c.muted))),
            );
            let label = if let Some(hint) = m.warning {
                hint.to_string()
            } else {
                format!(
                    "{} · {}",
                    if c.muted { "Muted" } else { "Default mic" },
                    c.label
                )
            };
            (glyph, label, button)
        } else {
            let text = if !self.snapshot.preferences.microphone {
                "Mic controls off"
            } else if !m.checked {
                "Checking microphone…"
            } else {
                "No default microphone"
            };
            (
                "audio-input-microphone-symbolic",
                text.to_string(),
                self.label_button(
                    p,
                    "meeting-sound",
                    "Sound settings",
                    tint,
                    reveal,
                    Role::Quiet,
                    Some(Message::SystemSettings(system::Source::Microphone)),
                ),
            )
        };
        let audio = widget::row([
            Self::tinted(
                glyph,
                17,
                alpha(
                    if device.is_some_and(|c| c.muted) {
                        tint
                    } else {
                        p.quiet
                    },
                    reveal,
                ),
            ),
            widget::container(self.text(label, 13., alpha(p.ink, reveal)))
                .width(Length::Fill)
                .into(),
            button,
        ])
        .spacing(8)
        .align_y(Alignment::Center);
        let ready = !m.saving && !m.text.trim().is_empty();
        let mut draft = widget::text_input("Add a meeting note", &m.text)
            .style(entry_style(p, tint))
            .id("meeting-note".into())
            .on_submit_maybe(ready.then_some(move |_| send(Action::Save(id))));
        if !m.saving {
            draft = draft.on_input(move |text| send(Action::Type(id, text)));
        }
        let row = widget::row([
            draft.into(),
            self.label_button(
                p,
                "meeting-save",
                "Save",
                tint,
                reveal,
                Role::Quiet,
                ready.then_some(send(Action::Save(id))),
            ),
        ])
        .align_y(Alignment::Center)
        .spacing(8);
        let content = widget::column([
            header.into(),
            audio.into(),
            row.into(),
            self.text(
                m.status
                    .unwrap_or("Saved notes include the meeting title and time."),
                12.,
                alpha(p.quiet, reveal),
            ),
        ])
        .spacing(8)
        .padding([2, 12])
        .width(Length::Fill);
        content.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activity_island::tests::app;
    use crate::native_test::Native;
    fn event(now: i64) -> bridge::Calendar {
        bridge::Calendar {
            title: "Design review".into(),
            key: "design".into(),
            all_day: false,
            starts_at_ms: now - 6 * 60_000,
            ends_at_ms: now + 24 * 60_000,
            join: Some("https://meet.example.com/review".into()),
            color: Some([42, 200, 182]),
        }
    }
    fn meeting() -> Applet {
        let mut a = app();
        a.popup = Some(window::Id::unique());
        a.kind = Kind::Calendar;
        a.held = true;
        a.snapshot.quiet = Some(false);
        a.snapshot.reduced_motion = true;
        a.snapshot.preferences.style = preferences::IslandStyle::Dark;
        a.snapshot.calendar = Some(event(a.now_ms));
        a.motion.retarget(1., false, Instant::now());
        let _ = a.update(send(Action::Open("design".into())));
        assert!(a.in_meeting());
        a
    }
    fn input() -> mixer::Channel {
        mixer::Channel {
            target: mixer::Target {
                kind: mixer::Kind::Input,
                index: 3,
                identity: "headset".into(),
            },
            label: "USB Headset".into(),
            level: 75,
            muted: false,
            default: true,
        }
    }
    #[test]
    fn meeting_keeps_the_selected_call_and_discards_stale_controls() {
        let mut a = meeting();
        let id = a.ui.meeting.generation;
        let _ = a.update(send(Action::Input(id, Some(input()))));
        let _ = a.update(send(Action::Type(id, "Plan a follow-up".into())));
        let mut s = a.snapshot.clone();
        s.ongoing = s.calendar.take();
        let mut upcoming = event(a.now_ms);
        upcoming.key = "planning".into();
        upcoming.title = "Planning".into();
        upcoming.starts_at_ms += 1_000_000;
        s.calendar = Some(upcoming);
        let _ = a.update(Message::Backend(ClientEvent::Snapshot(s.clone())));
        assert!(a.in_meeting());
        assert_eq!(a.visible_clock_interval(), Some(Duration::from_secs(1)));
        assert_eq!(a.selected_meeting(a.now_ms).unwrap().key, "design");
        let mut ui = Native::new(Size::new(a.popup_width(), a.popup_height()));
        for name in [
            "meeting-note",
            "meeting-save",
            "meeting-join",
            "meeting-mute",
        ] {
            let rect = ui.bounds(a.capsule(true), name);
            assert!(
                rect.width > 20.
                    && rect.y + rect.height < a.popup_height()
                    && rect.x + rect.width <= a.popup_width(),
                "{name} {rect:?}"
            );
        }
        ui.capture(a.capsule(true), &cosmic::Theme::dark(), "island-meeting");
        let mut wrong = input().target;
        wrong.identity = "new".into();
        let _ = a.update(send(Action::SetMute(id, wrong, true)));
        assert!(!a.ui.meeting.switching);
        let _ = a.update(send(Action::SetMute(id, input().target, true)));
        assert!(a.ui.meeting.switching);
        s.quiet = Some(true);
        let _ = a.update(Message::Backend(ClientEvent::Snapshot(s)));
        assert!(!a.in_meeting() && a.ui.meeting.text.is_empty());
        let _ = a.update(send(Action::Changed(id, Some(input()), true)));
        assert!(a.ui.meeting.microphone.is_none());
        assert!(a.meeting_choice(a.now_ms).is_none());
    }

    #[test]
    fn expired_or_private_calls_drop_the_draft_and_device_watch() {
        for private in [true, false] {
            let mut a = meeting();
            let mut s = a.snapshot.clone();
            if private {
                s.calendar.as_mut().unwrap().join = None;
            } else {
                s.calendar.as_mut().unwrap().ends_at_ms = a.now_ms - 1;
            }
            let _ = a.update(Message::Backend(ClientEvent::Snapshot(s)));
            assert!(!a.in_meeting());
            assert_eq!(a.ui.view, View::Card);
            assert!(a.meeting_subscription().is_none());
        }
    }

    #[test]
    fn saving_a_meeting_note_appends_only_to_a_readable_note() {
        let folder =
            std::env::temp_dir().join(format!("halcyon-calls-{:x}", getrandom::u64().unwrap()));
        std::fs::create_dir(&folder).unwrap();
        let path = folder.join("notes.json");
        notes::save_at(&path, "", "Previous note").unwrap();
        append(&path, "Team\nreview", "10:20", "  Finish report ").unwrap();
        let note = notes::load_from(&path).unwrap().text;
        assert_eq!(note, "Previous note\n10:20 · Team review — Finish report");
        assert!(append(&path, "Review", "10:21", &"z".repeat(notes::MAX_TEXT_BYTES)).is_err());
        assert_eq!(notes::load_from(&path).unwrap().text, note);
        std::fs::write(&path, b"broken").unwrap();
        assert!(append(&path, "Review", "10:22", "Please keep").is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"broken");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
