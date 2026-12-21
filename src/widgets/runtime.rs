//! Desktop state only. Previews never subscribe. The action types carry
//! stable identities, not just a row number that could have moved.
use super::{clipboard, github, habits, mixer, network, storage};
use crate::drawer::Widget;
use chrono::{Local, NaiveDate};
use cosmic::iced::Subscription;
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Default)]
pub struct State {
    pub audio: Audio,
    pub disk: Disk,
    pub github: Hub,
    pub traffic: network::Traffic,
    pub clips: clipboard::History,
    pub habits: Days,
    pub pad: Pad,
    pub launch_problem: Option<&'static str>,
    /// Set only by the interactive Settings preview. Desktop buttons
    /// launch their targets and never stay selected.
    pub editing_shortcut: Option<usize>,
    pub offsets: BTreeMap<Widget, usize>,
    active: BTreeMap<Widget, u64>,
    capture: bool,
    chart: bool,
    next: u64,
}

#[derive(Default)]
pub struct Pad {
    pub draft: Option<String>,
    pub editing: Option<u64>,
    pub history: clipboard::History,
    pub receiving: bool,
    pub dropping: bool,
    pub problem: Option<&'static str>,
}

#[derive(Clone)]
pub enum PadEdit {
    New,
    Edit(u64),
    Write(String),
    Keep,
    Cancel,
    Paste,
    Hover(bool),
    Drop(String, Vec<u8>),
    Copy(u64),
    Forget(u64),
    Clear,
}

#[derive(Clone)]
pub enum BriefAction {
    Weather,
    Calendar,
    Event(String),
    Countdown,
}

#[derive(Default)]
pub struct Audio {
    pub mix: Option<mixer::Mix>,
    pub error: Option<&'static str>,
    pub drag: Option<(mixer::Target, u16)>,
    pub commit_at: Option<std::time::Instant>,
    pub busy: bool,
    pub refresh: u64,
}

#[derive(Default)]
pub struct Disk {
    pub volumes: Option<Vec<storage::Volume>>,
    pub selected: usize,
    pub scan: Option<Result<storage::Scan, &'static str>>,
    pub scanning: bool,
    pub request: u64,
}

#[derive(Default)]
pub struct Hub {
    pub repository: Option<github::Repository>,
    pub snapshot: Option<github::Snapshot>,
    pub refreshing: bool,
    pub refresh: u64,
    pub error: Option<&'static str>,
}

#[derive(Default)]
pub struct Days {
    pub history: habits::History,
    pub loaded: bool,
    pub busy: bool,
    pub error: bool,
}

#[derive(Clone)]
pub enum Action {
    Settings(Widget),
    Page(Widget, usize),
    AudioSlide(mixer::Target, u16),
    AudioCommit(mixer::Target),
    AudioChange(mixer::Target, mixer::Control),
    AudioRefresh,
    Volume(PathBuf),
    Scan,
    CloseScan,
    Inspect(PathBuf),
    Ping(network::Link),
    GitRefresh,
    GitOpen(github::Repository, String),
    Habit(u64, NaiveDate, bool),
    RetryHistory,
    Launch(super::desk::Shortcut),
    MoveShortcut(super::desk::Shortcut, super::desk::Shortcut),
    Pad(PadEdit),
    Brief(BriefAction),
    PauseClips,
    RetryClips,
    Copy(u64),
    Remove(u64),
    Clear,
}

#[derive(Clone)]
pub enum Event {
    Click(Action),
    Audio(Result<mixer::Mix, &'static str>),
    AudioCommitDue(std::time::Instant),
    AudioChanged(Result<(), &'static str>),
    Volumes(Vec<storage::Volume>),
    Scanned(u64, Result<storage::Scan, &'static str>),
    Network(Option<network::Sample>),
    Latency(network::Link, Result<f32, &'static str>),
    Github(
        github::Repository,
        u64,
        Result<github::Snapshot, &'static str>,
    ),
    History(Result<habits::History, String>),
    Clipboard(u64, clipboard::Event),
    Selection(u64, clipboard::Status),
    Private(bool),
    PadPrivate(bool),
    PadClip(u64, Option<clipboard::Clip>),
    PadSelection(u64, clipboard::Status),
    OpenFolder(super::desk::Shortcut, bool),
    Tick,
}

impl std::fmt::Debug for Event {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Widget event")
    }
}

pub fn disks() -> Subscription<Event> {
    use cosmic::iced::futures::SinkExt;
    Subscription::run(|| {
        cosmic::iced::stream::channel(1, async move |mut out| {
            loop {
                let volumes = tokio::task::spawn_blocking(storage::volumes)
                    .await
                    .unwrap_or_default();
                if out.send(Event::Volumes(volumes)).await.is_err() {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
            }
        })
    })
}

pub fn folders(request: u64) -> Subscription<Event> {
    use cosmic::iced::futures::SinkExt;
    Subscription::run_with(request, |id| {
        let id = *id;
        cosmic::iced::stream::channel(1, async move |mut out| {
            let (cancel, stop) = tokio::sync::oneshot::channel::<()>();
            let report =
                tokio::task::spawn_blocking(move || storage::scan_home(|| cancel.is_closed()))
                    .await
                    .unwrap_or(Err("Could not inspect Home"));
            drop(stop);
            let _ = out.send(Event::Scanned(id, report)).await;
        })
    })
}

pub fn traffic() -> Subscription<Event> {
    use cosmic::iced::futures::SinkExt;
    Subscription::run(|| {
        cosmic::iced::stream::channel(1, async move |mut out| {
            loop {
                let sample = tokio::task::spawn_blocking(network::sample)
                    .await
                    .unwrap_or_default();
                if out.send(Event::Network(sample)).await.is_err() {
                    break;
                }
                tokio::time::sleep(network::INTERVAL).await;
            }
        })
    })
}

pub fn repository(repo: github::Repository, refresh: u64, chart: bool) -> Subscription<Event> {
    use cosmic::iced::futures::SinkExt;
    Subscription::run_with((repo, refresh, chart), |seed| {
        let (repo, revision, chart) = seed.clone();
        cosmic::iced::stream::channel(1, async move |mut out| {
            loop {
                let result = github::fetch(&repo, chart).await;
                let retry = github::retry_after(&result);
                if out
                    .send(Event::Github(repo.clone(), revision, result))
                    .await
                    .is_err()
                {
                    break;
                }
                tokio::time::sleep(retry).await;
            }
        })
    })
}

pub fn history() -> Subscription<Event> {
    use cosmic::iced::futures::SinkExt;
    Subscription::run(|| {
        cosmic::iced::stream::channel(1, async move |mut out| {
            let result = tokio::task::spawn_blocking(habits::History::read)
                .await
                .unwrap_or_else(|_| Err("Read failed".into()));
            let _ = out.send(Event::History(result)).await;
        })
    })
}

pub fn clock(minutes: bool) -> Subscription<Event> {
    use chrono::Timelike;
    use cosmic::iced::futures::SinkExt;
    Subscription::run_with(minutes, |minutes| {
        let minutes = *minutes;
        cosmic::iced::stream::channel(1, async move |mut out| {
            loop {
                let now = Local::now();
                // Re-read the clock at least hourly for DST and time-zone changes.
                let wait = if minutes {
                    60 - now.second()
                } else {
                    3600 - now.minute() * 60 - now.second()
                };
                tokio::time::sleep(std::time::Duration::from_secs(wait as u64)).await;
                if out.send(Event::Tick).await.is_err() {
                    break;
                }
            }
        })
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Session(pub Widget, u64);

impl State {
    pub fn session(&self, widget: Widget) -> Option<Session> {
        self.active
            .get(&widget)
            .copied()
            .map(|n| Session(widget, n))
    }

    /// End a closed card's work, including any old clicks queued by the
    /// compositor. A reopened card cannot accept the old feed's reply.
    pub fn sync(&mut self, widget: Widget, visible: bool, config: &crate::config::Config) {
        if widget == Widget::Scratchpad && !config.scratchpad.enabled && !visible {
            self.pad = Default::default();
        }
        let changed = match widget {
            Widget::Github => {
                self.github.repository != config.github.repository
                    || self.chart != config.github.show_chart
            }
            Widget::Clipboard => self.capture != config.clipboard.capture,
            Widget::Scratchpad => self.pad.editing.is_some() && !config.scratchpad.show_preview,
            _ => false,
        };
        if self.active.contains_key(&widget) {
            if visible && !changed {
                return;
            }
            self.active.remove(&widget);
            self.offsets.remove(&widget);
            match widget {
                Widget::Mixer => self.audio = Default::default(),
                Widget::Storage => self.disk = Default::default(),
                Widget::Github => self.github = Default::default(),
                Widget::Network => {
                    // Retain today's observed byte count, never extrapolate over the gap.
                    self.traffic.record(None);
                }
                Widget::Clipboard => {
                    self.clips = Default::default();
                    self.capture = false;
                }
                Widget::Habits => self.habits = Default::default(),
                Widget::QuickLaunch => self.launch_problem = None,
                Widget::Scratchpad => {
                    self.pad.receiving = false;
                    self.pad.dropping = false;
                    self.pad.draft = None;
                    self.pad.editing = None;
                    self.pad.history.private = true;
                    self.pad.history.copied = None;
                    if !config.scratchpad.enabled {
                        self.pad = Default::default();
                    }
                }
                _ => {}
            }
        }
        if visible {
            self.next = self.next.wrapping_add(1);
            self.active.insert(widget, self.next);
            if widget == Widget::Github {
                self.github.repository = config.github.repository.clone();
                self.chart = config.github.show_chart;
            }
            if widget == Widget::Clipboard {
                self.capture = config.clipboard.capture;
            }
        }
    }

    pub fn subscriptions(
        &self,
        config: &crate::config::Config,
        sharing: bool,
    ) -> Subscription<(Session, Event)> {
        use Widget::*;
        let mut feeds = Vec::new();
        for (&widget, &generation) in &self.active {
            let session = Session(widget, generation);
            let mut add = |s: Subscription<Event>| feeds.push(s.with(session));
            match widget {
                Mixer => {
                    add(mixer::subscription(self.audio.refresh).map(Event::Audio));
                    if !self.audio.busy
                        && let Some(at) = self.audio.commit_at
                    {
                        add(crate::schedule::wake_at(at)
                            .with(at)
                            .map(|(at, _)| Event::AudioCommitDue(at)));
                    }
                }
                Storage => {
                    add(disks());
                    if self.disk.scanning {
                        add(folders(self.disk.request));
                    }
                }
                Network => add(traffic()),
                Github => {
                    if let Some(repo) = self.github.repository.clone() {
                        add(repository(repo, self.github.refresh, self.chart));
                    }
                }
                Habits if !config.habits.items.is_empty() => {
                    if !self.habits.loaded {
                        add(history());
                    }
                    add(clock(false));
                }
                Countdown => {
                    if let Some(event) = &config.countdown.event {
                        add(clock(event.time.is_some()));
                    }
                }
                Briefing => add(clock(false)),
                Scratchpad if !crate::tools::preview() => {
                    add(crate::activity_island::quiet::subscription()
                        .map(|s| Event::PadPrivate(s.quiet)));
                    if let Some(source) = self.pad.history.source() {
                        add(source.map(|(ticket, status)| Event::PadSelection(ticket, status)));
                    }
                }
                Clipboard if self.capture && !crate::tools::preview() => {
                    add(crate::activity_island::quiet::subscription()
                        .map(|s| Event::Private(s.quiet)));
                    if let Some(source) = self.clips.source() {
                        add(source.map(|(ticket, status)| Event::Selection(ticket, status)));
                    }
                    if self.clips.listening(sharing) {
                        add(clipboard::subscription(self.clips.generation)
                            .map(|(id, event)| Event::Clipboard(id, event)));
                    }
                }
                _ => {}
            }
        }
        Subscription::batch(feeds)
    }
}

impl Action {
    pub fn widget(&self) -> Widget {
        match self {
            Self::Settings(w) | Self::Page(w, _) => *w,
            Self::AudioSlide(..)
            | Self::AudioCommit(_)
            | Self::AudioChange(..)
            | Self::AudioRefresh => Widget::Mixer,
            Self::Volume(_) | Self::Scan | Self::CloseScan | Self::Inspect(_) => Widget::Storage,
            Self::Ping(_) => Widget::Network,
            Self::GitRefresh | Self::GitOpen(..) => Widget::Github,
            Self::Habit(..) | Self::RetryHistory => Widget::Habits,
            Self::Launch(_) | Self::MoveShortcut(..) => Widget::QuickLaunch,
            Self::Pad(_) => Widget::Scratchpad,
            Self::Brief(_) => Widget::Briefing,
            Self::RetryClips | Self::PauseClips | Self::Copy(_) | Self::Remove(_) | Self::Clear => {
                Widget::Clipboard
            }
        }
    }
}
