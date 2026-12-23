//! Projects existing provider state into the panel view; the applet owns no accounts.
use super::*;
use crate::activity_island::bridge::{self, Command, Event, Snapshot};
use crate::activity_island::timer;
use crate::tools::{focus, music};

fn short(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .take(180)
        .collect()
}
fn key(value: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(value.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
/// How long COSMIC's popups stay with an island that left, in case the panel
/// is only restarting it.
const POPUPS_GRACE: std::time::Duration = std::time::Duration::from_secs(10);
/// When the panel is looked at again after its island left: a panel going
/// down may close its islands a moment before it is gone itself.
const HOST_RECHECK: std::time::Duration = std::time::Duration::from_secs(1);
impl Cards {
    pub(super) fn publish_activity(&mut self) {
        let next = self.config.activity_island.clone();
        if self.activity.preferences.takes_popups() && !next.takes_popups() {
            crate::activity_island::popups::restore_soon();
        }
        if !next.system || !self.activity.preferences.system {
            self.activity.system.clear();
        }
        self.activity.preferences = next;
        self.activity.publish(self.activity_snapshot());
    }
    /// The panel the last island ran in has stopped, so no island is on
    /// its way back from it.
    fn island_host_gone(&self) -> bool {
        self.activity.left_host.is_some_and(|host| !host.alive())
    }
    /// The current reading in the person's own unit. A saved or failed one
    /// has to say so, which only the weather widget has room for.
    fn weather_now(&self) -> Option<String> {
        let now = &self.weather.as_ref()?.current;
        let (at, failed) = (self.weather_at.as_deref(), self.weather_error);
        weather_status(&self.config, at, failed, chrono::Local::now())
            .is_none()
            .then(|| {
                let degrees = forecast_temperature_in(self.config.weather, Some(&now.temperature_2m));
                format!("{degrees} {}", data::weather_description(now.weather_code))
            })
    }
    pub(super) fn activity_snapshot(&self) -> Snapshot {
        if self.sharing.enabled {
            // A reconnecting or older applet must never be sent titles,
            // artwork, device names or appointments while protected.
            let mut preferences = self.config.activity_island.clone();
            preferences.app_rules.clear();
            return Snapshot {
                preferences,
                quiet: Some(true),
                dnd: self.activity.dnd,
                timer: self.activity.timer,
                ..Snapshot::default()
            };
        }
        let focus = &self.tools.focus;
        let now = focus::now_ms();
        let playing = self
            .current_player()
            .filter(|_| self.config.activity_island.media);
        let local_track = playing
            .filter(|_| !self.activity.quiet)
            .and_then(|p| p.media_url.as_deref())
            .and_then(bridge::lyrics::LocalTrack::from_uri);
        let music = playing.map(|p| bridge::Music {
            key: music_key(p),
            title: short(&p.title),
            artist: short(&p.artists.join(", ")),
            playing: p.status == music::Playback::Playing,
            play: p.can_control && p.can_play,
            pause: p.can_control && p.can_pause,
            next: p.can_control && p.can_next,
            previous: p.can_control && p.can_previous,
        });
        let day = |ms| {
            chrono::DateTime::from_timestamp_millis(ms)
                .map(|at| at.with_timezone(&chrono::Local).date_naive())
        };
        let mut ongoing: Option<bridge::Calendar> = None;
        let calendar = self
            .calendar_today
            .as_ref()
            .filter(|data| {
                self.config.activity_island.calendar
                    && self.calendar_connection.connected()
                    && data.connection_revision == self.calendar_connection.revision
            })
            .and_then(|data| {
                data.events
                    .iter()
                    .filter_map(|event| {
                        if event.all_day {
                            return None;
                        }
                        let start = chrono::DateTime::parse_from_rfc3339(&event.start)
                            .ok()?
                            .timestamp_millis();
                        let end = chrono::DateTime::parse_from_rfc3339(&event.end)
                            .ok()?
                            .timestamp_millis();
                        (end > now).then(|| bridge::Calendar {
                            key: event.details_key(),
                            title: if self.config.calendar_private {
                                "Busy".into()
                            } else {
                                short(&event.title)
                            },
                            starts_at_ms: start,
                            ends_at_ms: end,
                            all_day: false,
                            join: (!self.config.calendar_private)
                                .then(|| event.join_url())
                                .flatten(),
                            color: event
                                .source_color()
                                .map(|c| [c.r, c.g, c.b].map(|v| (v * 255.).round() as u8)),
                        })
                    })
                    .inspect(|event| {
                        if event.join.is_some()
                            && event.starts_at_ms <= now
                            && ongoing.as_ref().is_none_or(|c| c.starts_at_ms < event.starts_at_ms)
                        {
                            ongoing = Some(event.clone());
                        }
                    })
                    .min_by_key(|e| {
                        // What is on now comes after the next event today,
                        // and before tomorrow's.
                        (
                            day(e.starts_at_ms) > day(now),
                            e.starts_at_ms.saturating_add(120_000) <= now,
                            e.starts_at_ms,
                        )
                    })
            });
        let art = playing
            .and_then(|p| p.art_url.as_ref())
            .and_then(|url| self.activity.tints.iter().find(|(u, ..)| u == url));
        Snapshot {
            music_pinned: self.config.widget_visible(Widget::Music),
            messages_pinned: self.config.widget_visible(Widget::Messages),
            focus_pinned: self.config.widget_visible(Widget::Focus),
            calendar_pinned: self.config.widget_visible(Widget::Calendar),
            devices_pinned: self.config.widget_visible(Widget::Devices),
            calendar_minute: if calendar.is_some() {
                now.div_euclid(60_000)
            } else {
                0
            },
            preferences: self.config.activity_island.clone(),
            music_source: playing.map(|p| key(&format!("{}:{:?}", p.bus, p.owner))),
            quiet: Some(self.activity.quiet),
            dnd: self.activity.dnd,
            timing: playing.and_then(|p| {
                Some(bridge::MusicTiming {
                    key: music_key(p),
                    position_ms: p.position_at(std::time::Instant::now())? / 1000,
                    length_ms: p.length_us.filter(|n| *n > 0)? / 1000,
                    rate: if p.rate.is_finite() {
                        p.rate.clamp(0., 16.)
                    } else {
                        1.
                    },
                })
            }),
            system: self
                .activity
                .system
                .iter()
                .filter(|a| self.config.activity_island.source(a.source))
                .cloned()
                .collect(),
            music,
            focus: bridge::Focus {
                key: focus_key(focus),
                label: focus.phase.title().into(),
                ends_at_ms: match focus.status {
                    focus::Status::Running { ends_at } => Some(ends_at),
                    _ => None,
                },
                remaining_ms: if matches!(focus.status, focus::Status::Running { .. }) {
                    focus.length
                } else {
                    focus.remaining(now, &self.config.focus)
                },
                running: matches!(focus.status, focus::Status::Running { .. }),
                done: matches!(focus.status, focus::Status::Done),
                ready: matches!(focus.status, focus::Status::Ready),
            },
            weather: calendar.as_ref().and_then(|_| self.weather_now()),
            ongoing: ongoing.filter(|c| calendar.as_ref().is_none_or(|e| e.key != c.key)),
            calendar,
            calendar_problem: self.calendar_today_error,
            calendar_reason: self
                .calendar_needs_you()
                .filter(|_| self.calendar_today_error)
                .map(|(reason, _)| reason.to_string()),
            music_problem: self.tools.music_problem
                || matches!(self.tools.feed, Some(music::Feed::Unavailable(_))),
            reduced_motion: !self.config.settings_animations,
            timer: self.activity.timer,
            music_seek: playing.is_some_and(|p| p.seek_request(0.).is_some()),
            music_tint: art.and_then(|(_, tint, _)| *tint),
            music_art: art.and_then(|(_, _, thumb)| thumb.clone()),
            music_album: playing.map(|p| short(&p.album)).unwrap_or_default(),
            music_levels: playing.is_some() && self.visualizer_available() && !self.activity.quiet,
            music_local: local_track.is_some(),
            local_track,
            messages: (self.config.activity_island.messages && self.activity.clients > 0)
                .then(|| {
                    crate::activity_island::messages::project(
                        &self.tools.messages,
                        self.config.messages.show_text,
                    )
                }),
            devices: if self.config.activity_island.system {
                self.tools
                    .devices
                    .iter()
                    .take(bridge::DEVICES)
                    .cloned()
                    .collect()
            } else {
                Vec::new()
            },
        }
    }
    /// Applies a timer command (None: only see whether it ended) and keeps
    /// the file in step. The chime plays unless Do Not Disturb is on.
    pub(super) fn timer_command(&mut self, command: Option<&Command>) {
        let now = chrono::Utc::now().timestamp_millis();
        let before = self.activity.timer;
        let timer = &mut self.activity.timer;
        match (command, timer.as_mut()) {
            (Some(Command::TimerStart { ms }), _) => *timer = Some(timer::Timer::start(*ms, now)),
            (Some(Command::TimerAdd { ms }), Some(t)) => t.add((*ms).clamp(0, timer::MAX_MS), now),
            (Some(Command::TimerPause), Some(t)) => t.pause(now),
            (Some(Command::TimerResume), Some(t)) => t.resume(now),
            (Some(Command::TimerCancel), _) => *timer = None,
            _ => {}
        }
        if let Some(t) = timer.as_mut()
            && t.expire(now)
            && !self.activity.dnd
        {
            timer::chime();
        }
        if self.activity.timer != before
            && let Some(path) = timer::path()
            && let Err(error) = timer::save_to(&path, self.activity.timer.as_ref())
        {
            eprintln!("Could not keep the timer: {error}");
        }
    }
    /// The quick timer as a focus round (ADR 0010): its time left, running or
    /// paused, then the Focus widget on the desktop. A focus session already
    /// under way is kept, and so is the timer.
    pub(super) fn timer_to_focus(&mut self) -> Task<Message> {
        let now = chrono::Utc::now().timestamp_millis();
        let Some(t) = self.activity.timer.filter(|t| !t.done) else {
            return Task::none();
        };
        if matches!(
            self.tools.focus.status,
            focus::Status::Running { .. } | focus::Status::Paused { .. }
        ) {
            self.raise_notice(
                "Focus timer",
                "A Focus session is already under way, so the quick timer keeps running. \
                 Stop the session first to turn the timer into one.",
                String::new(),
                None,
            );
            return Task::none();
        }
        self.tools
            .focus
            .adopt(t.total_ms, t.remaining(now), t.running(), focus::now_ms());
        if let Err(error) = self.tools.focus.save() {
            eprintln!("Focus timer: {error}");
        }
        self.timer_command(Some(&Command::TimerCancel));
        self.pin_from_island(Widget::Focus)
    }
    pub(super) fn activity_message(&mut self, event: Event) -> Task<Message> {
        match event {
            Event::RefreshCalendar => {}
            Event::PlayerVisibility => return self.sync_spectrum(),
            // Expiry is a timer command like any other: it saves and chimes.
            Event::TimerDue => self.timer_command(None),
            Event::Settled => {
                if self.activity.clients == 0 {
                    crate::activity_island::popups::restore_soon();
                }
            }
            Event::Quiet(quiet) => {
                self.activity.quiet = quiet.quiet;
                self.activity.dnd = quiet.dnd;
            }
            Event::System(state) => {
                self.activity.system = state;
            }
            Event::Left(host) => self.activity.left_host = host,
            Event::Clients(n) => {
                let before = self.activity.clients;
                self.activity.clients = n;
                if n != before {
                    // An island arriving cancels a pending restore.
                    self.activity.departures += 1;
                }
                if n == 0 {
                    self.activity.system.clear();
                    self.activity.quiet = true;
                    // The island that took COSMIC's popups is gone, or the
                    // panel is restarting it. Give it back only if no island
                    // returns in time: restoring and retaking within a
                    // restart rewrote COSMIC's setting twice and let popups
                    // flash in between. A panel that is gone itself is not
                    // restarting its island: notifications come back now.
                    if self.island_host_gone() {
                        crate::activity_island::popups::restore_soon();
                        return Task::none();
                    }
                    let departure = self.activity.departures;
                    return Task::batch([
                        cosmic::task::future(async move {
                            tokio::time::sleep(HOST_RECHECK).await;
                            Message::Activity(Event::CheckHost(departure))
                        }),
                        cosmic::task::future(async move {
                            tokio::time::sleep(POPUPS_GRACE).await;
                            Message::Activity(Event::Released(departure))
                        }),
                    ]);
                }
                if before == 0 && n > 0 {
                    return Task::batch(self.refresh_visible_data());
                }
            }
            Event::Released(departure) => {
                if departure == self.activity.departures && self.activity.clients == 0 {
                    crate::activity_island::popups::restore_soon();
                }
            }
            Event::CheckHost(departure) => {
                if departure == self.activity.departures
                    && self.activity.clients == 0
                    && self.island_host_gone()
                {
                    // Nothing waits for the grace now.
                    self.activity.departures += 1;
                    crate::activity_island::popups::restore_soon();
                }
            }
            // The island's Try again on a calendar that couldn't refresh.
            Event::Command(Command::RefreshCalendar) => self.retry_calendar_now(),
            Event::Command(Command::OpenShelf { output }) => {
                if let Some(list) = crate::activity_island::floating::List::session() {
                    return self.open_floating_shelf(&output, list);
                }
            }
            Event::Command(Command::ShelfTools { output, item, annotate }) => {
                if let Some(mut list) = crate::activity_island::floating::List::session() {
                    list.request_tools(item, annotate);
                    return self.open_floating_shelf(&output, list);
                }
            }
            Event::Command(Command::PinMusic) if self.config.activity_island.media => {
                return self.pin_from_island(Widget::Music);
            }
            Event::Command(Command::PinMessages) if self.config.activity_island.messages => {
                return self.pin_from_island(Widget::Messages);
            }
            Event::Command(Command::PinFocus) => return self.pin_from_island(Widget::Focus),
            Event::Command(Command::TimerToFocus) => return self.timer_to_focus(),
            Event::Command(Command::PinCalendar) if self.config.activity_island.calendar => {
                return self.pin_from_island(Widget::Calendar);
            }
            Event::Command(Command::PinDevices) if self.config.activity_island.system => {
                return self.pin_from_island(Widget::Devices);
            }
            Event::Command(Command::OpenMessages) => {
                if self.config.activity_island.messages {
                    return self.update_tool(crate::tools::cards::Action::MessagesOpen);
                }
            }
            Event::Command(Command::NoteRule { app, entry, rule }) => {
                return self.save_note_rule(&app, &entry, rule);
            }
            Event::Command(
                command @ (Command::TimerStart { .. }
                | Command::TimerAdd { .. }
                | Command::TimerPause
                | Command::TimerResume
                | Command::TimerCancel),
            ) => self.timer_command(Some(&command)),
            Event::Command(Command::Seek { key, position_ms }) => {
                if let Some(player) = self.current_player().filter(|p| music_key(p) == key)
                    && let Some(length) = player.length_us.filter(|n| *n > 0)
                    && let Some(mut request) = player.seek_request(0.)
                {
                    request.position_us = position_ms
                        .saturating_mul(1000)
                        .clamp(0, length.saturating_sub(1));
                    return self.update_tool(crate::tools::cards::Action::MusicSeek(request));
                }
            }
            Event::Command(command) => {
                if let Some((key, action)) = island_focus(&command) {
                    // A click on a card the desktop has since replaced does nothing.
                    if key != focus_key(&self.tools.focus) {
                        return Task::none();
                    }
                    return action.map_or_else(Task::none, |action| self.update_tool(action));
                }
                let music_command = match command {
                    Command::Play { key } => (key, music::Command::Play),
                    Command::Pause { key } => (key, music::Command::Pause),
                    Command::Next { key } => (key, music::Command::Next),
                    Command::Previous { key } => (key, music::Command::Previous),
                    Command::Raise { key } => (key, music::Command::Raise),
                    _ => return Task::none(),
                };
                if let Some(player) = self
                    .current_player()
                    .filter(|p| music_key(p) == music_command.0)
                {
                    if player.allows(music_command.1) {
                        return self.update_tool(crate::tools::cards::Action::Music(
                            music::TransportRequest {
                                bus: player.bus.clone(),
                                command: music_command.1,
                            },
                        ));
                    }
                }
            }
        }
        Task::none()
    }
}
impl Cards {
    /// An app rule chosen in the island: saved like a Settings change, so
    /// Settings lists it and the island hears it back in the next snapshot.
    fn save_note_rule(
        &mut self,
        app: &str,
        entry: &str,
        rule: Option<crate::activity_island::preferences::AppRule>,
    ) -> Task<Message> {
        let mut next = self.config.activity_island.clone();
        next.set_rule(app, entry, rule);
        if next.app_rules == self.config.activity_island.app_rules {
            return Task::none();
        }
        let changes = serde_json::json!({ "app_rules": next.app_rules });
        self.save_config_later(
            "Activity island rule",
            rule_failure(app, entry, rule),
            None,
            move || crate::config::Config::save_activity_preferences(changes),
        )
    }
}
/// What the desktop says when an app rule chosen in the island isn't saved.
/// The island stops waiting for it after a few seconds and the app's
/// notifications show as before, so it says so, with Try again.
fn rule_failure(
    app: &str,
    entry: &str,
    rule: Option<crate::activity_island::preferences::AppRule>,
) -> super::config_writes::Failure {
    use crate::activity_island::preferences::AppRule;
    let title = match rule {
        Some(AppRule::Mute) => format!("Couldn’t mute {app}"),
        _ => format!("Couldn’t save the rule for {app}"),
    };
    let body = match rule {
        Some(AppRule::Mute) => format!("Notifications from {app} will still show."),
        _ => format!("Notifications from {app} show as before."),
    };
    super::config_writes::Failure::notice(
        title,
        body,
        Some(Message::Activity(Event::Command(Command::NoteRule {
            app: app.into(),
            entry: entry.into(),
            rule,
        }))),
    )
}
/// What the player says it can do. Raising asks nothing of playback, as on
/// the cards.
fn music_key(p: &music::Player) -> String {
    key(&format!(
        "{:?}:{:?}:{:?}:{:?}:{}",
        p.bus, p.owner, p.track_id, p.media_url, p.title
    ))
}
/// A Focus command's session key and the desktop card action it stands
/// for; no action for a length the card doesn't offer.
fn island_focus(command: &Command) -> Option<(&str, Option<crate::tools::cards::Action>)> {
    use crate::tools::cards::Action;
    Some(match command {
        Command::Focus { key } => (key, Some(Action::FocusToggle)),
        Command::FocusSkip { key } => (key, Some(Action::FocusSkip)),
        Command::FocusStop { key } => (key, Some(Action::FocusReset)),
        Command::FocusMinutes { key, minutes } => (
            key,
            matches!(minutes, 15 | 25 | 50).then_some(Action::FocusMinutes(*minutes)),
        ),
        _ => return None,
    })
}

fn focus_key(s: &focus::Session) -> String {
    key(&format!("{s:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn island_focus_commands_map_to_the_desktop_cards_actions() {
        use crate::tools::cards::Action;
        let key = || "focus-1".to_string();
        let cases = [
            (Command::Focus { key: key() }, Some(Action::FocusToggle)),
            (Command::FocusSkip { key: key() }, Some(Action::FocusSkip)),
            (Command::FocusStop { key: key() }, Some(Action::FocusReset)),
            (Command::FocusMinutes { key: key(), minutes: 25 }, Some(Action::FocusMinutes(25))),
            // Only the card's own lengths.
            (Command::FocusMinutes { key: key(), minutes: 30 }, None),
        ];
        for (command, action) in cases {
            let (sent, mapped) = island_focus(&command).unwrap();
            assert_eq!(sent, "focus-1");
            assert_eq!(format!("{mapped:?}"), format!("{action:?}"), "{command:?}");
        }
        assert!(island_focus(&Command::PinFocus).is_none());
    }

    #[test]
    fn activity_island_raise_needs_only_the_players_own_permission() {
        let mut player = music::Player {
            bus: "org.mpris.MediaPlayer2.test".into(),
            key: String::new(),
            owner: None,
            seeked: false,
            identity: "Test".into(),
            status: music::Playback::Playing,
            title: "Song".into(),
            artists: Vec::new(),
            album: String::new(),
            art_url: None,
            media_url: None,
            track_id: None,
            can_seek: false,
            length_us: None,
            position_us: None,
            rate: 1.,
            sampled: std::time::Instant::now(),
            can_play: true,
            can_pause: true,
            can_next: true,
            can_previous: true,
            can_control: false,
            can_raise: true,
        };
        assert!(player.allows(music::Command::Raise));
        assert!(!player.allows(music::Command::Pause));
        player.can_control = true;
        player.can_raise = false;
        assert!(!player.allows(music::Command::Raise));
        assert!(player.allows(music::Command::Pause));
    }
    #[test]
    fn activity_island_privacy_revision_and_provider_demand() {
        if crate::displays::test_support::isolated(
            "app::activity::tests::activity_island_privacy_revision_and_provider_demand",
        ) {
            return;
        }
        let (mut cards, _) = Cards::init(
            Core::default(),
            Config {
                widgets_visible: false,
                ..Default::default()
            },
        );
        assert!(!cards.music_demand());
        assert!(!cards.calendar_demand());
        let _ = cards.activity_message(Event::Clients(1));
        assert!(cards.music_demand());
        assert!(cards.calendar_demand());
        cards.calendar_connection = crate::calendar::Connection {
            backend: crate::calendar::Backend::Google,
            account: "private@example.invalid".into(),
            revision: "r1".into(),
            calendar_id: "private".into(),
            ..Default::default()
        };
        let now = chrono::Utc::now();
        cards.calendar_today = Some(CalendarData {
            connection_revision: "r1".into(),
            events: vec![crate::data::CalendarEvent {
                title: "Private appointment".into(),
                start: now.to_rfc3339(),
                end: (now + chrono::Duration::minutes(30)).to_rfc3339(),
                url: "https://private.invalid/secret".into(),
                meeting_url: Some("https://meet.example.invalid/call".into()),
                ..Default::default()
            }],
            ..Default::default()
        });
        cards.config.calendar_private = true;
        let projected = cards.activity_snapshot();
        assert_eq!(projected.calendar.as_ref().unwrap().title, "Busy");
        let wire = serde_json::to_string(&projected).unwrap();
        assert!(!wire.contains("Private appointment"));
        assert!(!wire.contains("private.invalid"));
        assert!(!wire.contains("meet.example.invalid"));
        assert!(!wire.contains("example.invalid"));
        let mut next = cards.calendar_today.as_ref().unwrap().events[0].clone();
        next.title = "Next appointment".into();
        next.start = (now + chrono::Duration::minutes(3)).to_rfc3339();
        next.end = (now + chrono::Duration::minutes(20)).to_rfc3339();
        cards.calendar_today.as_mut().unwrap().events[0].start =
            (now - chrono::Duration::minutes(3)).to_rfc3339();
        cards.calendar_today.as_mut().unwrap().events.push(next);
        cards.config.calendar_private = false;
        assert_eq!(
            cards.activity_snapshot().calendar.unwrap().title,
            "Next appointment",
            "ongoing meeting cannot obscure the upcoming one"
        );
        assert_eq!(cards.activity_snapshot().ongoing.unwrap().title, "Private appointment");
        cards.config.calendar_private = true;
        assert!(cards.activity_snapshot().ongoing.is_none());
        cards.config.calendar_private = false;
        cards.config.activity_island.calendar = false;
        assert!(cards.activity_snapshot().ongoing.is_none());
        assert!(!cards.calendar_demand());
        assert!(cards.activity_snapshot().calendar.is_none());
        cards.config.activity_island.calendar = true;
        cards.calendar_connection.revision = "r2".into();
        assert!(cards.activity_snapshot().calendar.is_none());
        let _ = cards.activity_message(Event::Clients(0));
        assert!(!cards.music_demand());
        assert!(!cards.calendar_demand());
    }
    /// The open island shows today's event with the day's weather above it.
    #[test]
    fn the_island_gets_todays_event_first_and_only_current_weather_with_it() {
        if crate::displays::test_support::isolated(
            "app::activity::tests::the_island_gets_todays_event_first_and_only_current_weather_with_it",
        ) {
            return;
        }
        let (mut cards, _) = Cards::init(Core::default(), Config::default());
        cards.calendar_connection = crate::calendar::Connection {
            backend: crate::calendar::Backend::Google,
            account: "person@example.invalid".into(),
            revision: "r1".into(),
            calendar_id: "work".into(),
            ..Default::default()
        };
        let now = chrono::Utc::now();
        let event = |title: &str, from: i64, to: i64| crate::data::CalendarEvent {
            title: title.into(),
            start: (now + chrono::Duration::minutes(from)).to_rfc3339(),
            end: (now + chrono::Duration::minutes(to)).to_rfc3339(),
            ..Default::default()
        };
        let calendar = |events| {
            Some(CalendarData { connection_revision: "r1".into(), events, ..Default::default() })
        };
        let day = 24 * 60;
        cards.calendar_today =
            calendar(vec![event("Tomorrow", day, day + 30), event("On now", -20, 20)]);
        let mut weather = crate::app::settings_preview::weather_sample(now.date_naive());
        weather.current.temperature_2m = 3.6;
        weather.current.weather_code = 3;
        cards.weather = Some(weather);
        cards.weather_at = Some(now.to_rfc3339());
        cards.weather_error = false;
        let sent = cards.activity_snapshot();
        assert_eq!(sent.calendar.unwrap().title, "On now");
        let expected = format!(
            "{} {}",
            forecast_temperature_in(cards.config.weather, Some(&3.6)),
            data::weather_description(3)
        );
        assert_eq!(sent.weather, Some(expected));
        cards.weather_error = true;
        assert!(cards.activity_snapshot().weather.is_none(), "the refresh failed");
        cards.weather_error = false;
        cards.weather_at = Some((now - chrono::Duration::days(1)).to_rfc3339());
        assert!(cards.activity_snapshot().weather.is_none(), "yesterday's reading");
        cards.weather_at = Some(now.to_rfc3339());
        cards.calendar_today = calendar(Vec::new());
        let sent = cards.activity_snapshot();
        assert!(sent.calendar.is_none() && sent.weather.is_none());
    }
    /// A panel restart takes the island away for a moment. COSMIC's popups
    /// stay off unless no island is back within the grace; before, they
    /// were restored at once and taken again when the island returned.
    #[test]
    fn popups_return_only_when_no_island_comes_back_in_time() {
        if crate::displays::test_support::isolated(
            "app::activity::tests::popups_return_only_when_no_island_comes_back_in_time",
        ) {
            return;
        }
        let (mut cards, _) = Cards::init(
            Core::default(),
            Config {
                widgets_visible: false,
                ..Default::default()
            },
        );
        let restores = || crate::activity_island::popups::RESTORES.with(|count| count.get());
        let start = restores();
        let _ = cards.activity_message(Event::Clients(1));
        let _ = cards.activity_message(Event::Clients(0));
        assert_eq!(restores() - start, 0, "restored while the panel restarts");
        let restart = cards.activity.departures;
        let _ = cards.activity_message(Event::Clients(1));
        let _ = cards.activity_message(Event::Released(restart));
        assert_eq!(restores() - start, 0, "the island came back in time");

        let _ = cards.activity_message(Event::Clients(0));
        let gone = cards.activity.departures;
        let _ = cards.activity_message(Event::Released(restart));
        assert_eq!(restores() - start, 0, "a stale grace restored");
        let _ = cards.activity_message(Event::Released(gone));
        assert_eq!(restores() - start, 1, "no island returned");
        // Turning the takeover off in Settings still gives them back at once.
        cards.activity.preferences.notifications = true;
        cards.activity.preferences.replace_popups = true;
        cards.config.activity_island.replace_popups = false;
        cards.publish_activity();
        assert_eq!(restores() - start, 2);
    }
    /// A panel that stops for good takes its island with it. Waiting out
    /// the grace lost ten seconds of notifications for nothing.
    #[test]
    fn d12_popups_return_at_once_when_the_panel_itself_is_gone() {
        if crate::displays::test_support::isolated(
            "app::activity::tests::d12_popups_return_at_once_when_the_panel_itself_is_gone",
        ) {
            return;
        }
        use crate::activity_island::bridge::Host;
        let (mut cards, _) = Cards::init(
            Core::default(),
            Config {
                widgets_visible: false,
                ..Default::default()
            },
        );
        let restores = || crate::activity_island::popups::RESTORES.with(|count| count.get());
        // A panel that ran an island: a child of this test, the island its
        // own child, read the way the bridge reads a connecting island.
        let mut panel = std::process::Command::new("sh")
            .args(["-c", "sleep 30 & echo $!; wait"])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        std::io::BufRead::read_line(
            &mut std::io::BufReader::new(panel.stdout.as_mut().unwrap()),
            &mut line,
        )
        .unwrap();
        let island: u32 = line.trim().parse().unwrap();
        let host = Host::parent_of(island).expect("the island's panel");
        assert_eq!(Some(host), Host::parent_of(island));
        assert!(host.alive());
        // The panel is still there: it may be restarting the island.
        let start = restores();
        let _ = cards.activity_message(Event::Clients(1));
        let _ = cards.activity_message(Event::Left(Some(host)));
        let _ = cards.activity_message(Event::Clients(0));
        let departure = cards.activity.departures;
        let _ = cards.activity_message(Event::CheckHost(departure));
        assert_eq!(restores() - start, 0, "the panel is restarting its island");
        // The panel stops, and its island goes with it.
        let _ = cards.activity_message(Event::Clients(1));
        unsafe { libc::kill(island as i32, libc::SIGKILL) };
        unsafe { libc::kill(panel.id() as i32, libc::SIGKILL) };
        // Not reaped yet: a panel that exited is gone even so.
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(!host.alive());
        let _ = cards.activity_message(Event::Left(Some(host)));
        let _ = cards.activity_message(Event::Clients(0));
        assert_eq!(restores() - start, 1, "restored at once");
        let _ = panel.wait();
        assert!(!host.alive());
        // Gone a moment after its island, the check after a second sees it,
        // and the grace that follows restores nothing twice.
        let _ = cards.activity_message(Event::Clients(1));
        let _ = cards.activity_message(Event::Left(None));
        let _ = cards.activity_message(Event::Clients(0));
        let departure = cards.activity.departures;
        let _ = cards.activity_message(Event::CheckHost(departure));
        assert_eq!(restores() - start, 1, "no panel known: the grace decides");
        cards.activity.left_host = Some(host);
        let _ = cards.activity_message(Event::CheckHost(departure));
        assert_eq!(
            restores() - start,
            2,
            "the panel went down after its island"
        );
        let _ = cards.activity_message(Event::Released(departure));
        assert_eq!(restores() - start, 2);
    }
    #[test]
    fn a_quick_timer_becomes_a_focus_round_unless_one_runs() {
        if crate::displays::test_support::isolated(
            "app::activity::tests::a_quick_timer_becomes_a_focus_round_unless_one_runs",
        ) {
            return;
        }
        use crate::activity_island::timer::Timer;
        let (mut cards, _) = Cards::init(Core::default(), Config::default());
        let now = chrono::Utc::now().timestamp_millis();
        // Ten minutes, three gone: a focus round with seven left, saved.
        cards.activity.timer = Some(Timer::start(600_000, now - 180_000));
        let _ = cards.activity_message(Event::Command(Command::TimerToFocus));
        assert!(cards.activity.timer.is_none(), "the quick timer ends");
        assert!(cards.tools.focus.running());
        assert_eq!(cards.tools.focus.phase, focus::Phase::Focus);
        let left = cards.tools.focus.remaining(focus::now_ms(), &cards.config.focus);
        assert!((415_000..=420_000).contains(&left), "{left}");
        assert_eq!(cards.tools.focus.length, 600_000);
        assert_eq!(cards.tools.focus, focus::Session::load());
        // A session under way stays, and so does the timer.
        let session = cards.tools.focus.clone();
        cards.activity.timer = Some(Timer::start(300_000, now));
        let _ = cards.activity_message(Event::Command(Command::TimerToFocus));
        assert_eq!(cards.tools.focus, session);
        assert!(cards.activity.timer.is_some());
        assert!(cards.notice.is_some(), "it says why");
        // A paused timer becomes a paused round; a finished one stays as it is.
        let _ = cards.update_tool(crate::tools::cards::Action::FocusReset);
        let mut paused = Timer::start(300_000, now);
        paused.pause(now + 60_000);
        cards.activity.timer = Some(paused);
        let _ = cards.activity_message(Event::Command(Command::TimerToFocus));
        assert_eq!(
            cards.tools.focus.status,
            focus::Status::Paused { remaining: 240_000 }
        );
        let _ = cards.update_tool(crate::tools::cards::Action::FocusReset);
        let mut done = Timer::start(1_000, now - 5_000);
        done.expire(now);
        cards.activity.timer = Some(done);
        let _ = cards.activity_message(Event::Command(Command::TimerToFocus));
        assert!(!cards.tools.focus.running() && cards.activity.timer.is_some());
        // halcyon-ctl timer focus asks the same.
        assert!(matches!(
            Cards::command(&serde_json::json!({"action": "timer", "do": "focus"})),
            Some(Message::Activity(Event::Command(Command::TimerToFocus)))
        ));
    }
    #[test]
    fn activity_island_focus_command_is_fenced_and_uses_shared_session() {
        if crate::displays::test_support::isolated(
            "app::activity::tests::activity_island_focus_command_is_fenced_and_uses_shared_session",
        ) {
            return;
        }
        let (mut cards, _) = Cards::init(Core::default(), Config::default());
        let initial = cards.tools.focus.clone();
        let _ = cards.activity_message(Event::Command(Command::Focus {
            key: "stale".into(),
        }));
        assert_eq!(cards.tools.focus, initial);
        let key = focus_key(&initial);
        let _ = cards.activity_message(Event::Command(Command::Focus { key: key.clone() }));
        assert!(cards.tools.focus.running());
        assert_eq!(cards.tools.focus, focus::Session::load());
        let started = cards.tools.focus.clone();
        let _ = cards.activity_message(Event::Command(Command::Focus { key }));
        assert_eq!(cards.tools.focus, started);
        let a = cards.activity_snapshot();
        let b = cards.activity_snapshot();
        assert_eq!(a, b);

        // A click reaches the dispatcher through its originating surface.
        // The bridge must publish the pause without waiting for a timer tick.
        cards.output_known = true;
        cards.publish_activity();
        assert!(cards.activity.published().focus.ends_at_ms.is_some());
        let _ = cards.update(Message::SurfaceMessage(
            cards.display_generation,
            Box::new(Message::Tool(crate::tools::cards::Action::FocusToggle)),
        ));
        assert!(!cards.tools.focus.running());
        assert_eq!(cards.activity.published().focus.ends_at_ms, None);
    }
}
