//! Settings uses the panel's own capsule and presentation logic. Demo never
//! starts an Application, reads the file shelf or handles applet commands.
use super::*;
use preferences::{AppRule, Preferences};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Essential,
    Balanced,
    Everything,
}
impl Profile {
    pub const ALL: [Self; 3] = [Self::Essential, Self::Balanced, Self::Everything];

    pub fn name(self) -> &'static str {
        match self {
            Self::Essential => "Essential",
            Self::Balanced => "Balanced",
            Self::Everything => "Everything",
        }
    }
    // One list drives matching, the write and its precise Undo scope. Timers
    // are always available. Never opt in to phone access or alter text,
    // popup takeover, app rules, gestures, style or reminder time here.
    pub fn fields(self, p: &Preferences) -> [(&'static str, bool, bool); 14] {
        let regular = self != Self::Essential;
        let all = self == Self::Everything;
        [
            ("media", p.media, true),
            ("calendar", p.calendar, regular),
            ("notifications", p.notifications, regular),
            ("shelf", p.shelf, regular),
            ("system", p.system, true),
            ("battery", p.battery, true),
            ("microphone", p.microphone, true),
            ("camera", p.camera, true),
            ("bluetooth", p.bluetooth, regular),
            ("low_battery", p.low_battery, true),
            ("updates", p.updates, regular),
            ("sound", p.sound, all),
            ("network", p.network, all),
            ("device_banners", p.device_banners, all),
        ]
    }
    pub fn matches(self, p: &Preferences) -> bool {
        self.fields(p).iter().all(|(_, was, to)| was == to)
    }
    pub fn changes(self, p: &Preferences) -> serde_json::Value {
        serde_json::Value::Object(
            self.fields(p)
                .into_iter()
                .filter(|(_, was, to)| was != to)
                .map(|(key, _, to)| (key.into(), to.into()))
                .collect(),
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sample {
    Music,
    Meeting,
    Notification,
    Transfer,
    Shelf,
}
impl Sample {
    pub const ALL: [Self; 5] = [
        Self::Music,
        Self::Meeting,
        Self::Notification,
        Self::Transfer,
        Self::Shelf,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Music => "Music",
            Self::Meeting => "Meeting",
            Self::Notification => "Notification",
            Self::Transfer => "File transfer",
            Self::Shelf => "Shelf",
        }
    }
    pub fn disabled(self, p: &Preferences) -> Option<(&'static str, &'static str)> {
        match self {
            Self::Shelf if !p.shelf => Some(("shelf", "File shelf")),
            Self::Music if !p.media => Some(("media", "Playing media")),
            Self::Meeting if !p.calendar => Some(("calendar", "Upcoming meetings")),
            Self::Notification if !p.notifications => Some(("notifications", "Notifications")),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Input {
    Try(Sample),
    Open(bool),
    Playback,
    Dismiss,
    Track,
    Hint(&'static str),
    ShelfItem(usize),
    ShelfMore(bool),
    Hover,
    Ignore,
}
impl Input {
    // Deliberately no catch-all forwarding path to Applet::update. New
    // provider actions are inert in Settings until explicitly simulated.
    fn from_capsule(event: Message) -> Self {
        match event {
            Message::Open | Message::Hold => Self::Open(true),
            Message::Enter(false) => Self::Hover,
            Message::Close | Message::Swipe | Message::Secondary => Self::Open(false),
            Message::Control(Command::Play { .. } | Command::Pause { .. }) | Message::Middle => {
                Self::Playback
            }
            Message::Control(Command::Previous { .. } | Command::Next { .. }) => Self::Track,
            Message::Dismiss | Message::NoteDismiss(_) | Message::NotesClear => Self::Dismiss,
            Message::NoteMenu(_) => Self::Hint("In the panel, this opens notification rules."),
            Message::Join(_) => Self::Hint("In the panel, Join opens the meeting link."),
            Message::NoteAction(..) => {
                Self::Hint("In the panel, this opens the notification’s app.")
            }
            Message::Choose | Message::ShowNotes => {
                Self::Hint("In the panel, this opens your list of activities.")
            }
            Message::Shelf(shelf::Msg::Select(i)) => Self::ShelfItem(i),
            Message::Shelf(shelf::Msg::More(open)) => Self::ShelfMore(open),
            Message::Shelf(shelf::Msg::Copy(_)) => {
                Self::Hint("On the panel, copy a file and paste it in Files.")
            }
            Message::Control(Command::OpenShelf { .. }) => {
                Self::Hint("Float Shelf opens a small window with drag handles.")
            }
            Message::Shelf(_) => Self::Hint("Only the real Shelf can change your files."),
            Message::Settings(_) | Message::Control(_) | Message::Live(_) => {
                Self::Hint("This control only takes effect on the real panel.")
            }
            _ => Self::Ignore,
        }
    }
}

pub(crate) struct Demo {
    app: Applet,
    pub sample: Sample,
    pub open: bool,
    pub dismissed: bool,
    pub hint: Option<&'static str>,
}
impl Demo {
    pub fn new(config: &crate::config::Config, attached: bool) -> Box<Self> {
        let mut app = Applet::initial(
            Core::default(),
            config.clock.format_24h,
            shelf::Shelf::default(),
        );
        app.supported = true;
        app.active = true;
        app.panel_frame.attached = attached;
        // A closed channel satisfies the renderer's presence check but
        // cannot send a command to a widget service.
        app.commands = Some(tokio::sync::mpsc::channel(1).0);
        app.snapshot.preferences = config.activity_island.clone();
        app.snapshot.focus.key = "sample".into();
        app.snapshot.quiet = Some(false);
        app.snapshot.reduced_motion = true;
        app.host_reveals = true;
        app.popups = Some(app.snapshot.preferences.takes_popups());
        let mut demo = Box::new(Self {
            app,
            sample: Sample::Music,
            open: true,
            dismissed: false,
            hint: None,
        });
        demo.load();
        demo
    }
    pub fn sync(
        &mut self,
        config: &crate::config::Config,
        attached: bool,
        background: cosmic::applet::cosmic_panel_config::CosmicPanelBackground,
        opacity: f32,
    ) {
        // Recolor an open sample without restarting it or losing its state.
        // The applet's own palette still honors the independent dark style.
        self.app.core.applet.background = background;
        self.app.panel_frame.opacity = opacity;
        let p = &config.activity_island;
        if &self.app.snapshot.preferences != p
            || self.app.format_24h != config.clock.format_24h
            || self.app.panel_frame.attached != attached
        {
            self.app.snapshot.preferences = p.clone();
            self.app.popups = Some(p.takes_popups());
            self.app.format_24h = config.clock.format_24h;
            self.app.panel_frame.attached = attached;
            self.hint = None;
            self.load();
        }
    }
    fn load(&mut self) {
        self.dismissed = false;
        let a = &mut self.app;
        let now = Instant::now();
        a.now_ms = chrono::Utc::now().timestamp_millis();
        let s = &mut a.snapshot;
        s.music = None;
        s.music_source = None;
        s.music_tint = None;
        s.music_art = None;
        s.timing = None;
        s.calendar = None;
        a.notes.clear();
        a.ui.jobs = transfers::Tracker::default();
        a.shelf = shelf::Shelf::default();
        a.kind = match self.sample {
            Sample::Shelf => {
                a.shelf = shelf::Shelf::example();
                Kind::Idle
            }
            Sample::Music => {
                s.music_source = Some("Sample player".into());
                // The same local cover as the Music widget preview. Feed the
                // capsule a real thumbnail without opening a media session.
                if let widget::image::Handle::Rgba {
                    width,
                    height,
                    pixels,
                    ..
                } = crate::tools::cards::recipe::sample_art()
                {
                    s.music_tint = tint::dominant(pixels);
                    s.music_art = tint::thumbnail(pixels, *width, *height);
                }
                s.music = Some(bridge::Music {
                    key: "song".into(),
                    title: "Blue Hour".into(),
                    artist: "Mira Vale".into(),
                    playing: true,
                    play: true,
                    pause: true,
                    next: true,
                    previous: true,
                });
                s.timing = Some(bridge::MusicTiming {
                    key: "song".into(),
                    position_ms: 84_000,
                    length_ms: 228_000,
                    rate: 0.,
                });
                a.music_sampled = now;
                Kind::Music
            }
            Sample::Meeting => {
                let start = a.now_ms + s.preferences.lead_ms();
                s.calendar = Some(bridge::Calendar {
                    key: "sample".into(),
                    title: "Design review".into(),
                    starts_at_ms: start,
                    ends_at_ms: start + 30 * 60_000,
                    all_day: false,
                    join: Some("https://example.invalid/meeting".into()),
                    color: Some([93, 193, 241]),
                });
                Kind::Calendar
            }
            Sample::Notification => {
                a.notes.push(notifications::Note {
                    id: 1,
                    app: "Chat".into(),
                    icon: String::new(),
                    title: "Sam Rivera".into(),
                    body: "The new designs are ready.".into(),
                    actions: Vec::new(),
                    default: true,
                    urgent: false,
                    low: false,
                    resident: false,
                    at_ms: a.now_ms,
                    entry: String::new(),
                    timeout_ms: 0,
                    progress: None,
                    outcome: None,
                });
                Kind::Notification(1)
            }
            Sample::Transfer => {
                a.ui.jobs.update(
                    transfers::Update {
                        key: "copy".into(),
                        app: "Files".into(),
                        progress: Some(0.64),
                        visible: Some(true),
                        ..Default::default()
                    },
                    now,
                );
                Kind::Transfer
            }
        };
        a.keep_art();
        a.capture_source();
        self.expand(self.open);
    }
    fn expand(&mut self, open: bool) {
        self.open = open;
        self.app
            .motion
            .retarget(if open { 1. } else { 0. }, false, Instant::now());
        self.app.popup_extra = self.app.content_extra();
    }
    pub fn muted(&self) -> bool {
        let source = match self.sample {
            Sample::Notification => "Chat",
            Sample::Transfer => "Files",
            _ => return false,
        };
        self.app.snapshot.preferences.rule_for(source, "") == Some(AppRule::Mute)
    }
    pub fn description(&self) -> &'static str {
        let a = &self.app;
        if let Some(hint) = self.hint {
            return hint;
        }
        if self.muted() {
            return "Your app rules mute this example.";
        }
        match self.sample {
            Sample::Music => "Try play, pause or next. Your player stays untouched.",
            Sample::Meeting if a.snapshot.preferences.reveals => {
                "Opens briefly at your reminder time when the panel is available."
            }
            Sample::Meeting => "At reminder time, the meeting appears without opening.",
            Sample::Notification if a.notes.first().is_some_and(|n| a.reveals(n)) => {
                "Opens briefly unless Do Not Disturb is on."
            }
            Sample::Notification if a.snapshot.preferences.takes_popups() => {
                "Listed quietly in the island."
            }
            Sample::Notification => "Listed in the island. COSMIC handles popups.",
            Sample::Transfer => "Progress stays compact while files are copying.",
            Sample::Shelf => {
                "Drag files or folders onto the Island. Pick one to copy or open More."
            }
        }
    }
    pub fn update(&mut self, input: Input) {
        match input {
            Input::Ignore => return,
            Input::Hover if !self.app.snapshot.preferences.open_on_hover || self.open => return,
            _ => {}
        }
        self.hint = None;
        match input {
            Input::Try(sample) => {
                self.sample = sample;
                self.open = true;
                self.load();
            }
            Input::Open(on) => self.expand(on),
            Input::Hover => self.expand(true),
            Input::Playback => {
                if let Some(m) = self.app.snapshot.music.as_mut() {
                    m.playing = !m.playing;
                }
            }
            Input::Track => {
                if let Some(m) = self.app.snapshot.music.as_mut() {
                    m.title = if m.title == "Blue Hour" {
                        "Afterglow"
                    } else {
                        "Blue Hour"
                    }
                    .into();
                    m.playing = true;
                    if let Some(timing) = self.app.snapshot.timing.as_mut() {
                        timing.position_ms = 0;
                    }
                }
            }
            Input::Dismiss => {
                self.dismissed = true;
                self.hint = Some("Only the sample was dismissed.");
            }
            Input::ShelfMore(open) => self.app.shelf.more = open,
            Input::ShelfItem(i) => {
                if i < self.app.shelf.items.len() {
                    self.app.shelf.selected = i;
                    self.app.shelf.more = false;
                }
            }
            Input::Hint(text) => self.hint = Some(text),
            Input::Ignore => {}
        }
    }
    pub fn view(&self) -> Element<'_, Input> {
        self.app
            .capsule_view(self.open, true)
            .map(Input::from_capsule)
    }
}
