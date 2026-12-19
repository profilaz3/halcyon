//! More room for the track already on the music card. The same real player,
//! transport and seek hold drive both presentations.
use super::*;
use bridge::{
    lyrics::Excerpt,
    media::{Levels, Reply},
};
use cosmic::iced::Alignment;

#[derive(Default)]
pub struct Details {
    track: Option<String>,
    levels: Option<Levels>,
    lyrics: bool,
    requested: bool,
    loaded: bool,
    lines: Option<Excerpt>,
}

impl Applet {
    pub(in crate::activity_island) fn show_player_button(&self) -> bool {
        self.ui.view == View::Card
            && self.live()
            && self.snapshot.active_track().is_some()
            && self.selected_source_matches()
    }
    pub(in crate::activity_island) fn player_button<'a>(
        &self,
        p: Palette,
        tint: Color,
        reveal: f32,
    ) -> Option<Element<'a, Message>> {
        if !self.show_player_button() {
            return None;
        }
        let key = self.snapshot.active_track()?.to_owned();
        let button = widget::button::icon(
            widget::icon::from_name("view-fullscreen-symbolic").symbolic(true),
        )
        .icon_size(16)
        .padding(12)
        .width(40)
        .height(40)
        .id("activity-expand-player".into())
        .name("Expand player")
        .class(capsule_button(p, tint, reveal, Role::Ghost))
        .on_press(Message::Live(Msg::Player(key)));
        Some(self.tip(p, button, "Expand player", widget::tooltip::Position::Top))
    }
    pub(in crate::activity_island) fn in_player(&self) -> bool {
        self.popup.is_some()
            && self.ui.view == View::Player
            && self.kind == Kind::Music
            && !self.chooser
            && !self.shelf_shown()
            && !self.listing()
            && self.live()
            && self.snapshot.active_track().is_some()
            && self.selected_source_matches()
    }
    pub(super) fn remember_player(&mut self) {
        self.ui.output_player = self
            .snapshot
            .active_track()
            .filter(|_| self.in_player())
            .map(|key| (key.to_owned(), self.ui.player.lyrics));
    }

    pub(super) fn restore_player(&mut self) -> bool {
        if self.ui.view == View::Outputs
            && let Some((key, lyrics)) = self.ui.output_player.take()
            && self.snapshot.active_track() == Some(key.as_str())
            && self.kind == Kind::Music
            && self.popup.is_some()
            && self.selected_source_matches()
        {
            self.ui.view = View::Player;
            self.ui.player.lyrics =
                lyrics && self.snapshot.music_local && self.music_progress().is_some();
            self.next_clock = Instant::now();
            return true;
        }
        false
    }

    pub(super) fn open_player(&mut self, key: String, now: Instant) -> Task<Message> {
        if self.popup.is_none()
            || self.kind != Kind::Music
            || !self.showing_activity_card()
            || !self.show_player_button()
            || self.snapshot.active_track() != Some(&key)
        {
            return Task::none();
        }
        self.ui.view = View::Player;
        self.next_clock = now;
        self.regrow(now)
    }
    pub(super) fn toggle_lyrics(&mut self, key: String) -> Task<Message> {
        if !self.in_player()
            || self.snapshot.active_track() != Some(&key)
            || !self.snapshot.music_local
            || self.music_progress().is_none()
        {
            return Task::none();
        }
        let d = &mut self.ui.player;
        d.lyrics = !d.lyrics;
        d.loaded = false;
        d.requested = false;
        d.lines = None;
        self.next_clock = Instant::now();
        if !d.lyrics {
            self.send(Command::InspectTrack {
                key: Some(key),
                lyrics_at: None,
            })
        } else {
            Task::none()
        }
    }
    pub(in crate::activity_island) fn player_clock(&self) -> Option<Duration> {
        if !self.snapshot.music.as_ref()?.playing || self.music_progress().is_none() {
            return None;
        }
        Some(if self.ui.player.lyrics && self.ui.player.lines.is_some() {
            Duration::from_millis(150)
        } else {
            Duration::from_secs(1)
        })
    }
    fn player_position(&self) -> Option<(i64, i64)> {
        let m = self.snapshot.music.as_ref()?;
        Some(shown_position(
            self.ui.seek.as_ref(),
            &m.key,
            self.music_progress()?,
            m.playing,
            Instant::now(),
        ))
    }
    pub(in crate::activity_island) fn receive_player(&mut self, reply: Reply) {
        if !self.in_player() {
            return;
        }
        let active = self.snapshot.active_track();
        let player = &mut self.ui.player;
        match reply {
            Reply::Levels { key, bars }
                if Some(key.as_str()) == active && self.snapshot.show_levels() =>
            {
                player.levels = Some(bars)
            }
            Reply::Lyrics { key, lines }
                if Some(key.as_str()) == active && player.lyrics && player.requested =>
            {
                player.requested = false;
                player.loaded = true;
                player.lines = lines;
            }
            _ => {}
        }
    }
    /// Tell the bridge when the panel actually needs data. A view change,
    /// quiet mode, player replacement or a disconnection ends the visit.
    pub(in crate::activity_island) fn sync_player(&mut self) -> Task<Message> {
        if self.ui.view != View::Outputs
            || self.popup.is_none()
            || self
                .ui
                .output_player
                .as_ref()
                .is_some_and(|(key, _)| self.snapshot.active_track() != Some(key.as_str()))
        {
            self.ui.output_player = None;
        }
        if self.ui.view != View::Player && self.ui.player.track.is_none() {
            return Task::none();
        }
        let showing = self.in_player();
        let mut task = Task::none();
        if self.ui.view == View::Player
            && (self.snapshot.active_track().is_none() || !self.selected_source_matches())
        {
            self.ui.view = View::Card;
            task = self.resize_popup();
        }
        let desired = showing.then(|| self.snapshot.active_track()).flatten();
        let position = self.player_position().map(|(at, _)| at);
        let dragging = self.ui.seek.as_ref().is_some_and(|hold| hold.dragging);
        let d = &mut self.ui.player;
        let mut send = false;
        if desired != d.track.as_deref() {
            let resize = d.lyrics && showing;
            *d = Details {
                // Output selection may restore the lyrics toggle, never its contents.
                lyrics: showing && d.track.is_none() && d.lyrics,
                track: desired.map(str::to_owned),
                ..Default::default()
            };
            send = true;
            if resize {
                task = self.resize_popup();
            }
        }
        let d = &mut self.ui.player;
        if !self.snapshot.show_levels() {
            d.levels = None;
        }
        if d.lyrics && (!self.snapshot.music_local || position.is_none()) {
            d.lyrics = false;
            d.lines = None;
            send = true;
        }
        let request = d.lyrics
            && !d.requested
            && !dragging
            && (!d.loaded
                || d.lines.as_ref().is_some_and(|line| {
                    position.is_some_and(|at| !(line.from_ms..line.to_ms).contains(&at))
                }));
        if (send || request)
            && let Some(sender) = &self.commands
        {
            let msg = Command::InspectTrack {
                key: d.track.clone(),
                lyrics_at: if request { position } else { None },
            };
            d.requested = request;
            if let Err(tokio::sync::mpsc::error::TrySendError::Full(command)) = sender.try_send(msg)
            {
                let tx = sender.clone();
                return Task::batch([
                    task,
                    cosmic::task::future(async move {
                        let _ = tx.send(command).await;
                        Message::Noop
                    }),
                ]);
            }
        }
        task
    }

    pub(super) fn player_extra(&self) -> f32 {
        84. + if self.ui.player.lyrics { 54. } else { 0. }
    }
    pub(super) fn player_view<'a>(
        &'a self,
        p: Palette,
        tint: Color,
        reveal: f32,
    ) -> Element<'a, Message> {
        let Some(track) = self.snapshot.music.as_ref().filter(|_| self.in_player()) else {
            return self.text("Player unavailable", 14., p.quiet);
        };
        let meta = self.music_content();
        let primary = alpha(p.ink, reveal);
        let secondary = alpha(p.quiet, reveal);
        let ink = alpha(tint, reveal);
        let d = &self.ui.player;
        let artist = match (meta.meta.is_empty(), self.snapshot.music_album.is_empty()) {
            (false, false) => format!("{} · {}", meta.meta, self.snapshot.music_album),
            (_, false) => self.snapshot.music_album.clone(),
            _ => meta.meta,
        };
        let mut details = widget::column([
            self.text(meta.title, 17., primary),
            self.text(artist, 13., secondary),
        ])
        .spacing(3)
        .width(Length::Fill);
        let mut strip = widget::row([])
            .align_y(Alignment::Center)
            .spacing(8)
            .width(Length::Fill);
        if let Some(bars) = d.levels.filter(|_| self.snapshot.show_levels()) {
            let mut wave = widget::row([])
                .spacing(2)
                .height(26.)
                .align_y(Alignment::Center);
            for level in bars {
                let h = 2. + 24. * (f32::from(level) / 255.);
                let fill = alpha(tint, (0.55 + 0.45 * f32::from(level) / 255.) * reveal);
                wave = wave.push(
                    widget::container(widget::Space::new())
                        .width(4.)
                        .height(h)
                        .class(cosmic::theme::Container::custom(move |_| {
                            widget::container::Style {
                                background: Some(fill.into()),
                                border: Border {
                                    radius: 3.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            }
                        })),
                );
            }
            strip = strip.push(wave);
        } else {
            strip =
                strip.push(self.text(if track.playing { "Playing" } else { "Paused" }, 12., ink));
        }
        if self.snapshot.music_local && self.music_progress().is_some() {
            strip = strip
                .push(widget::Space::new().width(Length::Fill))
                .push(self.label_button(
                    p,
                    "player-lyrics",
                    "Lyrics",
                    tint,
                    reveal,
                    if d.lyrics { Role::Primary } else { Role::Quiet },
                    Some(Message::Live(Msg::Lyrics(track.key.clone()))),
                ));
        }
        details = details.push(strip.height(32.));
        let header = widget::row([self.artwork(p, tint, reveal, &track.key), details.into()])
            .spacing(15)
            .align_y(Alignment::Center)
            .width(Length::Fill);
        let mut body = widget::column([header.into()])
            .spacing(9)
            .width(Length::Fill);
        if d.lyrics {
            let (line, next) = if let Some(excerpt) = &d.lines {
                (
                    if excerpt.line.is_empty() {
                        "♪"
                    } else {
                        &excerpt.line
                    },
                    excerpt.next.as_str(),
                )
            } else if d.requested || !d.loaded {
                ("Looking for timed lyrics…", "")
            } else {
                (
                    "No timed lyrics found",
                    "Put a matching .lrc file beside this track.",
                )
            };
            body = body.push(
                widget::column([self.text(line, 16., ink), self.text(next, 13., secondary)])
                    .spacing(2)
                    .height(45.),
            );
        }
        if let Some(slider) = self.scrubber(p, tint, reveal) {
            body = body.push(slider);
        } else if let Some((at, total)) = self.music_progress() {
            body = body.push(self.text(
                format!("{}  /  {}", timer_clock(at), timer_clock(total)),
                12.,
                secondary,
            ));
        }
        body = body.push(self.actions(p, tint, reveal));
        widget::container(body)
            .padding([1, 12])
            .width(Length::Fill)
            .into()
    }
}
