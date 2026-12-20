//! Native Activity island: a fixed panel slot and an overlapping popup.
//! The desktop supplies a bounded projection of its existing providers.
pub(crate) mod bridge;
mod devices;
mod downloads;
mod host;
mod inbox;
mod live;
pub(crate) use live::timer_clock;
pub(crate) mod messages;
mod motion;
mod notifications;
mod outputs;
mod overview;
mod palette;
pub(crate) mod playground;
pub(crate) mod popups;
pub mod preferences;
// Clipboard history uses the same conservative session and fullscreen privacy gate.
pub(crate) mod quiet;
#[cfg(test)]
pub(crate) mod test_bus;
mod reactive;
mod renderer;
mod shelf;
mod screenshots;
pub(crate) use shelf::floating;
mod surface;
pub(crate) mod system;
#[cfg(test)]
mod tests;
pub(crate) mod timer;
pub(crate) mod tint;
mod transfers;
use bridge::{ClientEvent, Command, Snapshot};
#[cfg(test)]
use palette::contrast;
use palette::{Palette, accent};
use reactive::{NOTE_REVEAL, PENDING_PAUSE};
use cosmic::app::{Core, Task};
use cosmic::iced::{Color, Length, Subscription, keyboard, window};
use cosmic::{Application, Element, widget};
use std::time::{Duration, Instant};
pub use renderer::choose as choose_renderer;
/// A comfortable default when a panel proxy omits the output geometry.
const WIDTH: f32 = 472.;
const HEIGHT: f32 = 148.;
pub(crate) const COMPACT_WIDTH: f32 = 220.;
const COMPACT_HEIGHT: f32 = 32.;
/// Other activities shown as icons beside the title, at most.
const OVERVIEW: usize = 3;
/// Do Not Disturb, as COSMIC's own applets draw it.
const MOON: &str = "weather-clear-night-symbolic";
/// The Settings page that holds the island's own options.
const SETTINGS_PAGE: &str = "activity-island";
/// Privacy dots: green while a camera is on, orange for a microphone.
const DOT: f32 = 6.;
/// Room around a privacy dot that still opens its card.
const DOT_REACH: f32 = 4.;
const ICON_BADGE: f32 = 22.;
const BADGE_WIDTH: f32 = 30.;
const OVERVIEW_GAP: f32 = 2.;
/// The width of `icons` app icons and `badges` count badges side by side.
fn overview_width(icons: usize, badges: usize) -> f32 {
    let items = icons + badges;
    if items == 0 {
        return 0.;
    }
    icons as f32 * ICON_BADGE + badges as f32 * BADGE_WIDTH + (items - 1) as f32 * OVERVIEW_GAP
}
/// Notifications listed in the open island, at most; the rest are counted.
const LIST_ROWS: usize = 5;
const ROW_HEIGHT: f32 = 44.;
const ROW_GAP: f32 = 4.;
/// Clear all beneath the rows on a Standard bar, with a little air above it.
const LIST_FOOTER: f32 = 40.;
/// "and N more" beneath the rows on an island, when some do not fit.
const MORE_LINE: f32 = ROW_GAP + 22.;
/// Space for a header button and its gap next to Collapse.
const HEADER_BUTTON_ROOM: f32 = 28. + 2.;
/// The room a card has below its title line, as the chooser uses it.
const LIST_ROOM: f32 = HEIGHT - 50.;
/// The height of a list of `rows` notifications and what follows them.
#[cfg(test)]
fn list_height(rows: usize, footer: f32) -> f32 {
    rows as f32 * (ROW_HEIGHT + ROW_GAP) - ROW_GAP + footer
}
/// How long ago a notification arrived, as a list row says it.
fn note_age(at_ms: i64, now_ms: i64, format_24h: bool) -> String {
    let minutes = (now_ms - at_ms).max(0) / 60_000;
    match minutes {
        0 => "now".into(),
        1..60 => format!("{minutes} min"),
        _ => clock_time(at_ms, format_24h),
    }
}
/// The pointer rests this long before the capsule opens, so crossing it on the
/// way to something else does nothing. Motion can only postpone it up to the cap.
const HOVER_DELAY: Duration = Duration::from_millis(150);
const HOVER_MAX_WAIT: Duration = Duration::from_millis(600);
const LEAVE_GRACE: Duration = Duration::from_millis(480);
/// The panel proxy withholds the popup's pointer enter until the next motion,
/// and sends nothing when the pointer had already gone while the popup mapped.
/// This bounds that otherwise stuck-open view and leaves time to read it.
const UNENTERED_GRACE: Duration = Duration::from_secs(5);
/// How long a Do Not Disturb switch made here waits for the desktop.
const DND_SETTLE: Duration = Duration::from_secs(3);
/// How long Clear all can be undone, with the island open on it.
const CLEAR_UNDO: Duration = Duration::from_secs(5);
#[cfg(test)]
thread_local! {
    /// The notifications Clear all had COSMIC dismiss, in a test.
    static DISMISSED: std::cell::RefCell<Vec<u32>> = const { std::cell::RefCell::new(Vec::new()) };
}
/// Escape with the pointer still on the capsule must not reopen it on the next
/// small motion. Leaving the capsule ends this sooner.
const ESCAPE_HOVER_BLOCK: Duration = Duration::from_secs(10);
/// How long "Starting Halcyon…" waits for the desktop to answer after
/// systemd started it.
const START_WAIT: Duration = Duration::from_secs(15);
/// The card's title when the desktop could not be started.
const START_FAILED: &str = "Could not start Halcyon";
/// The card's title when the desktop started but never answered.
const START_STOPPED: &str = "Halcyon started but stopped again";
/// The Settings page that explains why the desktop isn't running.
const HELP_PAGE: &str = crate::settings::HELP_PAGE;
#[derive(Clone, Copy, PartialEq)]
enum Role {
    /// The title: always visible, never a filled control.
    Identity,
    Transport,
    /// The one main action for the current activity.
    Primary,
    /// A secondary labeled action.
    Quiet,
    /// A secondary icon action, resting without a fill.
    Ghost,
    /// A list row under the pointer: lit as hovered even while the pointer
    /// is on one of the buttons laid over it.
    Lit,
    /// A small count that must read as a control on any panel.
    Badge,
}
impl Palette {
    fn accent(self, kind: Kind) -> Color {
        self.readable(kind.accent())
    }
}
fn alpha(color: Color, a: f32) -> Color {
    Color { a, ..color }
}
/// The pin glyph: COSMIC's own, else the freedesktop name other themes use.
fn pin_glyph() -> widget::icon::Named {
    widget::icon::from_name("pin-symbolic")
        .symbolic(true)
        .fallback(Some(widget::icon::IconFallback::Names(vec![
            "view-pin-symbolic".into(),
        ])))
}
fn entry_style(p: Palette, tint: Color) -> cosmic::theme::TextInput {
    let appearance = move |border_color| widget::text_input::Appearance {
        background: alpha(p.ink, 0.06).into(),
        border_radius: 9.0.into(),
        border_offset: None,
        border_width: 1.5,
        border_color,
        label_color: p.quiet,
        placeholder_color: p.quiet,
        selected_text_color: p.on_accent(tint),
        text_color: Some(p.ink),
        icon_color: Some(p.ink),
        selected_fill: tint,
    };
    cosmic::theme::TextInput::Custom {
        active: Box::new(move |_| appearance(p.line)),
        hovered: Box::new(move |_| appearance(p.quiet)),
        focused: Box::new(move |_| appearance(tint)),
        error: Box::new(move |_| appearance(p.line)),
        disabled: Box::new(move |_| appearance(p.line)),
    }
}

fn capsule_button(palette: Palette, tint: Color, reveal: f32, role: Role) -> cosmic::theme::Button {
    let style = move |focused: bool, level: usize, disabled: bool| {
        let ink = match role {
            Role::Identity => 1.,
            _ if disabled => 0.32 * reveal,
            _ => reveal,
        };
        let fill = match role {
            Role::Identity => Color::TRANSPARENT,
            Role::Primary if disabled => alpha(palette.ink, 0.05 * reveal),
            // The one filled action, in the activity's own color.
            Role::Primary => {
                let t = [0., 0.14, 0.26][level];
                alpha(
                    Color::from_rgb(
                        tint.r + (palette.ink.r - tint.r) * t,
                        tint.g + (palette.ink.g - tint.g) * t,
                        tint.b + (palette.ink.b - tint.b) * t,
                    ),
                    reveal,
                )
            }
            // The primary round control: a deep disc of the accent.
            Role::Transport => alpha(
                tint,
                if disabled { 0.08 } else { [0.2, 0.28, 0.36][level] } * reveal,
            ),
            Role::Quiet if disabled => alpha(palette.ink, 0.03 * reveal),
            Role::Quiet => alpha(palette.ink, [0.07, 0.13, 0.18][level] * reveal),
            Role::Ghost if disabled => Color::TRANSPARENT,
            Role::Ghost => alpha(palette.ink, [0., 0.1, 0.16][level] * reveal),
            Role::Lit => alpha(palette.ink, [0.1, 0.1, 0.16][level] * reveal),
            Role::Badge => alpha(palette.ink, [0.16, 0.24, 0.3][level]),
        };
        cosmic::widget::button::Style {
            icon_color: Some(if role == Role::Transport {
                alpha(tint, ink)
            } else if role == Role::Identity {
                tint
            } else {
                alpha(palette.ink, ink)
            }),
            text_color: Some(alpha(palette.ink, ink)),
            background: Some(fill.into()),
            border_radius: 24.0.into(),
            outline_width: if focused { 1.5 } else { 0. },
            outline_color: if role == Role::Primary { palette.ink } else { tint },
            ..Default::default()
        }
    };
    cosmic::theme::Button::Custom {
        active: Box::new(move |f, _| style(f, 0, false)),
        hovered: Box::new(move |f, _| style(f, 1, false)),
        pressed: Box::new(move |f, _| style(f, 2, false)),
        disabled: Box::new(move |_| style(false, 0, true)),
    }
}
/// What the capsule says about the selected activity. One title and one short
/// cue travel with the capsule; details appear only once it is open.
#[derive(Debug, Default, PartialEq)]
struct Content {
    title: String,
    cue: String,
    meta: String,
    /// Elapsed share of a running Focus session or a started Calendar event.
    progress: Option<f32>,
    /// Where the line starts: a download with no known total moves a
    /// segment along instead of filling.
    bar_start: f32,
}
/// The first line of a command's error output, which says what failed;
/// the rest is where to look for more.
fn first_line(text: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(|line| line.chars().take(160).collect())
}
fn clock_time(ms: i64, format_24h: bool) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|d| crate::config::time_of_day(&d.with_timezone(&chrono::Local), format_24h))
        .unwrap_or_default()
}
fn clock_range(start: i64, end: i64, format_24h: bool) -> String {
    let (first, last) = (clock_time(start, format_24h), clock_time(end, format_24h));
    let period = |text: &str| text.rsplit(' ').next().map(str::to_owned);
    match first.rsplit_once(' ') {
        Some((time, _)) if period(&first) == period(&last) => format!("{time}–{last}"),
        _ => format!("{first}–{last}"),
    }
}
fn calendar_cue(starts_at_ms: i64, now: i64) -> String {
    if starts_at_ms <= now {
        return "Now".into();
    }
    let minutes = (starts_at_ms - now + 59_999) / 60_000;
    if minutes < 60 {
        format!("In {minutes} min")
    } else {
        format!("In {} h", (minutes + 30) / 60)
    }
}
/// The clock's 24-hour switch in Settings › Clock, the one every Halcyon
/// time follows (`config::time_of_day`); the island showed COSMIC's panel
/// clock format before, so an event read 14:00 on the desktop and 2:00 PM
/// here.
fn read_24h() -> bool {
    // Tests choose the format themselves and never read this account's
    // settings.
    if cfg!(test) {
        return false;
    }
    crate::config::saved_format_24h()
}
pub(crate) const APPLET_ID: &str = "io.github.profilaz3.Halcyon.Activity";
/// The session ledger of restarts into updates (see `crate::upgrade`).
const RESTARTS: &str = "activity-island";
/// How long the island must be left alone before restarting into an update.
const RESTART_QUIET: Duration = Duration::from_secs(2);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Idle,
    System(system::Source),
    Music,
    Focus,
    Calendar,
    /// A desktop notification, by its daemon id.
    Notification(u32),
    /// The quick timer, counting, paused or done.
    Timer,
    /// Copies and downloads in progress.
    Transfer,
    /// A device connecting or running low, or the list of devices.
    Devices,
    Messages,
}
impl Kind {
    fn label(self) -> &'static str {
        match self {
            Self::Idle => "Activities",
            Self::Notification(_) => "Notification",
            Self::System(source) => source.label(),
            Self::Music => "Music",
            Self::Focus => "Focus",
            Self::Calendar => "Calendar",
            Self::Timer => "Timer",
            Self::Transfer => "Transfers",
            Self::Devices => "Devices",
            Self::Messages => "Messages",
        }
    }
    fn icon(self) -> &'static str {
        match self {
            Self::Idle => "view-grid-symbolic",
            Self::Notification(_) => "preferences-system-notifications-symbolic",
            Self::System(source) => source.icon(),
            Self::Music => "audio-x-generic-symbolic",
            Self::Focus => "alarm-symbolic",
            Self::Calendar => "x-office-calendar-symbolic",
            Self::Timer => "alarm-symbolic",
            Self::Transfer => "folder-download-symbolic",
            Self::Devices => "bluetooth-symbolic",
            Self::Messages => "mail-unread-symbolic",
        }
    }
    fn accent(self) -> Color {
        match self {
            Self::Idle => accent::IDLE,
            Self::System(_) => accent::SYSTEM,
            Self::Music => accent::MUSIC,
            Self::Focus => accent::FOCUS,
            Self::Calendar => accent::CALENDAR,
            Self::Notification(_) => accent::NOTIFICATION,
            Self::Timer => accent::TIMER,
            Self::Transfer => accent::JOB,
            Self::Devices => accent::SYSTEM,
            Self::Messages => accent::NOTIFICATION,
        }
    }
    /// A stable widget id fragment.
    fn id(self) -> String {
        match self {
            Self::Idle => "idle".into(),
            Self::Music => "music".into(),
            Self::Focus => "focus".into(),
            Self::Calendar => "calendar".into(),
            Self::System(source) => source.label().to_lowercase(),
            Self::Notification(id) => format!("notification-{id}"),
            Self::Timer => "timer".into(),
            Self::Transfer => "transfer".into(),
            Self::Devices => "devices".into(),
            Self::Messages => "messages".into(),
        }
    }
}
/// The level entered from the activity list, so Back returns to its origin.
#[derive(Clone, Copy, PartialEq)]
enum ActivitySelection {
    Card,
    Detail,
}
struct CardLayout {
    outline: surface::Outline,
    listing: bool,
    shelf: bool,
    panel: bool,
    note: bool,
    position: Option<(i64, i64)>,
}
/// The panel snapshots a popup's input region when creating it. Keep the
/// preview small, then cover it with a child only after a deliberate click.
struct Expansion {
    id: window::Id,
    preview_height: f32,
    ready: bool,
}
struct Resize {
    expansion: Option<Expansion>,
    /// Bottom of the visible outline in popup coordinates.
    height: motion::Motion,
    /// A preview reserves just its content. The expanded surface reserves
    /// space to navigate. The card animates inside the active surface.
    room: f32,
}
pub struct Applet {
    sharing: bool,
    core: Core,
    popup: Option<window::Id>,
    motion: motion::Motion,
    snapshot: Snapshot,
    /// The artwork tile, decoded once per picture from the snapshot.
    art: Option<(String, widget::image::Handle)>,
    commands: Option<tokio::sync::mpsc::Sender<Command>>,
    kind: Kind,
    held: bool,
    hover_deadline: Option<Instant>,
    hover_cap: Instant,
    leave_deadline: Option<Instant>,
    hovered: bool,
    next_clock: Instant,
    priority_deadline: Option<Instant>,
    now_ms: i64,
    problem: Option<String>,
    supported: bool,
    /// The owning Panel can show the island: Islands or a Standard bar.
    active: bool,
    panel_frame: host::Frame,
    starting: bool,
    /// After systemd started the desktop: when to stop waiting for it to
    /// answer and say it stopped again.
    start_deadline: Option<Instant>,
    /// The first line of why the start failed, under `START_FAILED`.
    start_error: Option<String>,
    popup_entered: bool,
    popup_focused: bool,
    hover_block: Option<Instant>,
    format_24h: bool,
    chooser: bool,
    from_activities: Option<ActivitySelection>,
    host_reveals: bool,
    reveal_deadline: Option<Instant>,
    last_reveal: Option<Instant>,
    observed: bool,
    seen_meeting: Option<String>,
    paused_key: Option<String>,
    paused_until: Option<Instant>,
    music_sampled: Instant,
    dismissed_calendar: Option<String>,
    selected_source: Option<String>,
    system_deadlines: Vec<(system::Source, i64, Instant)>,
    promote_popup: Option<window::Id>,
    /// Desktop notifications, newest first. Never leave this process.
    notes: Vec<notifications::Note>,
    /// The panel's notification connection is up.
    notes_ready: bool,
    /// What was last asked of COSMIC's popups: `Some(true)` while taken.
    popups: Option<bool>,
    /// This island's hold on COSMIC's popup limit.
    popup_holder: popups::Holder,
    /// Notifications that arrived while a reveal could not show, oldest
    /// first. They show once the way is clear: fullscreen ended, the screen
    /// unlocked or the island closed.
    pending: Vec<u32>,
    /// When to try showing the pending notifications.
    pending_at: Option<Instant>,
    /// The notifications the showing reveal stands for. Beyond
    /// `SUMMARY_AFTER` it reads as one "N new notifications".
    batch: Vec<u32>,
    /// Do Not Disturb as just switched here, until the desktop reports it.
    dnd_wish: Option<(bool, Instant)>,
    /// The open island came by itself, as a reveal, and has not been taken
    /// in hand. Pointing at it keeps it open but leaves this set, so a
    /// right-click or swipe can still send it away.
    revealed: bool,
    /// The open island lists every notification instead of one.
    list: bool,
    /// Height the open popup has beyond its usual size, for the list.
    popup_extra: f32,
    /// The panel's own logical display size, including fractional scaling.
    display: Option<(i32, i32)>,
    output: Option<crate::displays::WlOutput>,
    /// The window stays large until a shrinking card has finished drawing.
    resize: Option<Resize>,
    /// Reserve the original panel slot until this visit closes, including grab promotion.
    open_slot: Option<f32>,
    /// Notifications that left the list this session, newest first. Kept
    /// in memory only, like `notes`, and bounded.
    recent: Vec<notifications::Recent>,
    /// The Recent section is open.
    recent_open: bool,
    /// The list row the open list starts at; past 0 once "Show N more"
    /// moved it on to older notifications.
    list_from: usize,
    /// Arrivals from muted apps this session.
    muted: usize,
    /// The app group open in the list, by app key; one at a time.
    open_group: Option<String>,
    /// The list row under the pointer, which shows its buttons.
    hover_row: Option<inbox::RowId>,
    /// Tab was pressed in the open list: every row shows its buttons, so
    /// they can be reached without a pointer.
    keyed: bool,
    /// The notification opened in place in the list, message in full.
    expanded: Option<u32>,
    /// How a message fits the list, by its text and width. See `inbox`.
    fits: std::cell::RefCell<std::collections::HashMap<(String, u32, u32), inbox::Fit>>,
    /// The app whose rules menu is open.
    menu: Option<inbox::MenuTarget>,
    /// App rules as just chosen here, until the desktop reports them.
    rules_wish: Option<(Vec<preferences::AppRuleEntry>, Instant)>,
    /// What Clear all took while Undo can still bring it back.
    cleared: Option<Cleared>,
    /// When the next notification's own timeout ends.
    expiry_at: Option<Instant>,
    /// The timer, transfers, scrubber and outputs.
    ui: live::Ui,
    /// Device banners and the list of devices.
    devices: devices::Island,
    /// Files and links dropped on the island.
    shelf: shelf::Shelf,
    /// A working update replaced the program: the new one, and the earliest
    /// moment to restart into it (see `crate::upgrade`).
    updated: Option<(crate::upgrade::Program, Instant)>,
    /// When to restart into the update. Armed only while nothing is in use.
    restart_at: Option<Instant>,
}
/// Notifications Clear all took. They stay open on the server, actions and
/// all, until Undo's time runs out or the island closes; only then does
/// COSMIC hear of the dismissal and do they move to Recent.
struct Cleared {
    notes: Vec<notifications::Note>,
    /// How many were cleared, for the card that says so.
    count: usize,
    until: Instant,
    /// Dismissed already: the closing card still says what happened.
    done: bool,
}
#[derive(Debug, Clone)]
pub enum Message {
    SharingChanged,
    PanelMode(bool),
    PanelObserved(host::Observation),
    Output(crate::displays::OutputEvent, crate::displays::WlOutput),
    Enter(bool),
    Leave(bool),
    /// The pointer moved while waiting to open.
    Moved,
    Hold,
    Open,
    Close,
    PopupGone(window::Id),
    ExpansionDrawn(window::Id),
    Focused(window::Id),
    FocusLost(window::Id),
    Frame(Instant),
    Wake(Duration),
    Surface(cosmic::surface::Action),
    Backend(ClientEvent),
    Select(Kind),
    Choose,
    Dismiss,
    Key(keyboard::Key),
    Control(Command),
    Settings(&'static str),
    SystemSettings(system::Source),
    Start,
    Started(Result<(), String>),
    SettingsOpened(Result<(), String>),
    /// Open the current meeting's checked https link.
    Join(String),
    Notes(notifications::Event),
    /// Run a notification's action; "default" is the notification itself.
    NoteAction(u32, String),
    NoteDismiss(u32),
    NotesClear,
    /// Bring back what Clear all just took.
    ClearUndo,
    /// Open the island on the list of notifications.
    ShowNotes,
    /// Switch COSMIC's Do Not Disturb.
    Dnd(bool),
    /// Middle button: play or pause.
    Middle,
    /// Right button: send a reveal away, otherwise bring the player forward.
    Secondary,
    /// A touchpad swipe over the island.
    Swipe,
    PopupsSet(Result<bool, String>),
    /// Open or close an app's group in the list.
    GroupToggle(String),
    /// Dismiss every notification in an app's group.
    GroupDismiss(String),
    RecentToggle,
    RecentClear,
    /// Show the list from this row: older notifications, or back to the
    /// newest with 0.
    NotesPage(usize),
    /// Open a recent notification, or its app.
    RecentOpen(u32),
    /// Open the island on the Recent list.
    ShowRecent,
    /// Open the rules menu for the app of a notification, live or recent.
    NoteMenu(u32),
    /// The pointer entered (true) or left (false) a row of the list.
    RowHover(inbox::RowId, bool),
    /// Show a notification's whole message in the list, or fold it again.
    NoteExpand(u32),
    MenuClose,
    /// Set, or with `None` reset, the rule for the app in the open menu.
    NoteRule(Option<preferences::AppRule>),
    /// The timer, transfers, scrubber and outputs.
    Live(live::Msg),
    /// Connected devices and their battery.
    Devices(devices::Msg),
    /// The file shelf.
    Shelf(shelf::Msg),
    /// A working update replaced the program.
    Updated(crate::upgrade::Program),
    /// The quiet moment before restarting into the update came.
    RestartDue(Duration),
    Noop,
}
impl Application for Applet {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = APPLET_ID;
    fn core(&self) -> &Core {
        &self.core
    }
    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }
    fn init(core: Core, _: ()) -> (Self, Task<Message>) {
        let mut app = Self::initial(core, read_24h(), shelf::Shelf::load());
        app.sharing = crate::screen_sharing::active();
        (app, Task::none())
    }
    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }
    fn subscription(&self) -> Subscription<Message> {
        let mut all = vec![
            crate::screen_sharing::subscription().map(|_| Message::SharingChanged),
            host::subscription(&self.core.applet).map(Message::PanelObserved),
            crate::upgrade::watch().map(Message::Updated),
            // Initial output events can precede panel activation.
            cosmic::iced::event::listen_with(|event, _, _| match event {
                cosmic::iced::Event::PlatformSpecific(
                    cosmic::iced::event::PlatformSpecific::Wayland(
                        cosmic::iced::event::wayland::Event::Output(event, output),
                    ),
                ) => Some(Message::Output(event, output)),
                _ => None,
            }),
        ];
        if let Some(at) = self.restart_at {
            all.push(crate::schedule::wake_at(at).map(Message::RestartDue));
        }
        if !self.active {
            return Subscription::batch(all);
        }
        all.push(bridge::client().map(Message::Backend));
        if let Some(mic) = self.meeting_subscription() {
            all.push(mic);
        }
        if !self.sharing
            && self.shelf_enabled()
            && let Some(store) = self.shelf.store()
        {
            // Islands on other monitors change the same list.
            all.push(
                crate::watch::read_only_files(vec![store.to_owned()])
                    .map(|()| Message::Shelf(shelf::Msg::StoreChanged)),
            );
        }
        all.push(notifications::subscription().map(Message::Notes));
        all.push(transfers::subscription().map(|u| Message::Live(live::Msg::Transfer(u))));
        all.push(downloads::subscription().map(|u| Message::Live(live::Msg::Transfer(u))));
        if self.screenshots_enabled() {
            all.push(screenshots::subscription().map(|u| Message::Live(live::Msg::Transfer(u))));
        }
        if let Some(at) = self
            .hover_deadline
            .into_iter()
            .chain(self.leave_deadline)
            .chain(self.priority_deadline)
            .chain(self.paused_until)
            .chain(self.reveal_deadline)
            .chain(self.pending_at)
            .chain(self.expiry_at)
            .chain(self.start_deadline)
            .chain(self.cleared.as_ref().filter(|c| !c.done).map(|c| c.until))
            .chain(self.ui.jobs.deadline())
            .chain(self.visible_clock_interval().map(|_| self.next_clock))
            .min()
        {
            all.push(crate::schedule::wake_at(at).map(Message::Wake));
        }
        all.push(cosmic::iced::event::listen_with(
            |event, _, _| match event {
                cosmic::iced::Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => {
                    Some(Message::Key(key))
                }
                cosmic::iced::Event::PlatformSpecific(
                    cosmic::iced::event::PlatformSpecific::Wayland(
                        cosmic::iced::event::wayland::Event::Popup(
                            cosmic::iced::event::wayland::PopupEvent::Unfocused,
                            _,
                            id,
                        ),
                    ),
                ) => Some(Message::FocusLost(id)),
                cosmic::iced::Event::PlatformSpecific(
                    cosmic::iced::event::PlatformSpecific::Wayland(
                        cosmic::iced::event::wayland::Event::Popup(
                            cosmic::iced::event::wayland::PopupEvent::Focused,
                            _,
                            id,
                        ),
                    ),
                ) => Some(Message::Focused(id)),
                _ => None,
            },
        ));
        Subscription::batch(all)
    }
    fn on_close_requested(&self, id: window::Id) -> Option<Message> {
        Some(Message::PopupGone(id))
    }
    fn update(&mut self, message: Message) -> Task<Message> {
        let task = self.handle(message);
        let task = if self.expire_meeting() {
            Task::batch([task, self.resize_popup()])
        } else {
            task
        };
        let sync = self.sync_player();
        self.arm_restart(Instant::now());
        Task::batch([task, sync])
    }
    fn view(&self) -> Element<'_, Message> {
        if !self.active {
            return self
                .core
                .applet
                .autosize_window(widget::Space::new().width(1.).height(1.))
                .into();
        }
        if self.sharing {
            let shield = widget::icon::from_name("security-high-symbolic")
                .symbolic(true)
                .size(16);
            let button: Element<'_, Message> = if self.supported {
                let label = widget::row::with_children(vec![
                    shield.into(),
                    widget::text::body("Screen sharing").size(13.).into(),
                ])
                .align_y(cosmic::iced::Alignment::Center)
                .spacing(7);
                widget::button::custom(label)
                    .name("Screen sharing mode is on. Open Halcyon Settings")
                    .id("sharing-island".into())
                    .class(cosmic::theme::Button::AppletIcon)
                    .padding([2, 9])
                    .on_press(Message::Settings("general"))
                    .into()
            } else {
                self.core
                    .applet
                    .icon_button("security-high-symbolic")
                    .on_press(Message::Settings("general"))
                    .into()
            };
            return self.core.applet.autosize_window(button).into();
        }
        if !self.supported {
            let button = self
                .core
                .applet
                .icon_button("view-more-symbolic")
                .on_press(Message::Hold)
                .into();
            return self.shelf_target(button);
        }
        let pill = self.shelf_target(self.capsule(false));
        self.core.applet.autosize_window(pill).into()
    }
    fn view_window(&self, id: window::Id) -> Element<'_, Message> {
        if self.sharing {
            return widget::space().into();
        }
        if self.popup == Some(id)
            && let Some(child) = self.expansion()
        {
            if child.ready {
                return widget::Space::new()
                    .width(self.popup_width())
                    .height(child.preview_height)
                    .into();
            }
            let mut preview = self.card_surface(true, false);
            preview.window_height = child.preview_height;
            return preview.into();
        }
        let mut card = self.card_surface(true, false);
        if self.expansion().is_some_and(|child| child.id == id && !child.ready) {
            card.handoff = Some(id);
        }
        self.shelf_target(card.into())
    }
}
impl Applet {
    /// The playground supplies an empty shelf and never starts the applet.
    fn initial(core: Core, format_24h: bool, shelf: shelf::Shelf) -> Self {
        let now = Instant::now();
        let supported = core.applet.anchor == cosmic::applet::cosmic_panel_config::PanelAnchor::Top;
        Self {
            core,
            sharing: false,
            popup: None,
            motion: motion::Motion::new(now),
            snapshot: Snapshot::default(),
            art: None,
            commands: None,
            kind: Kind::Idle,
            held: false,
            hover_deadline: None,
            hover_cap: now,
            leave_deadline: None,
            hovered: false,
            next_clock: now,
            priority_deadline: None,
            now_ms: chrono::Utc::now().timestamp_millis(),
            problem: None,
            supported,
            active: false,
            panel_frame: host::Frame::default(),
            starting: false,
            start_deadline: None,
            start_error: None,
            popup_entered: false,
            popup_focused: false,
            hover_block: None,
            format_24h,
            chooser: false,
            from_activities: None,
            host_reveals: false,
            reveal_deadline: None,
            last_reveal: None,
            observed: false,
            seen_meeting: None,
            paused_key: None,
            paused_until: None,
            music_sampled: now,
            dismissed_calendar: None,
            selected_source: None,
            system_deadlines: Vec::new(),
            promote_popup: None,
            notes: Vec::new(),
            notes_ready: false,
            popups: None,
            popup_holder: Default::default(),
            pending: Vec::new(),
            pending_at: None,
            batch: Vec::new(),
            dnd_wish: None,
            revealed: false,
            list: false,
            popup_extra: 0.,
            display: None,
            output: None,
            resize: None,
            open_slot: None,
            recent: Vec::new(),
            recent_open: false,
            list_from: 0,
            muted: 0,
            open_group: None,
            hover_row: None,
            keyed: false,
            expanded: None,
            fits: Default::default(),
            menu: None,
            rules_wish: None,
            cleared: None,
            expiry_at: None,
            ui: live::Ui::default(),
            devices: devices::Island::default(),
            shelf,
            updated: None,
            restart_at: None,
        }
    }
    /// Decodes a new artwork thumbnail; the same picture is never decoded twice.
    fn keep_art(&mut self) {
        match &self.snapshot.music_art {
            None => self.art = None,
            Some(encoded) if self.art.as_ref().is_some_and(|(k, _)| k == encoded) => {}
            Some(encoded) => {
                let side = tint::DISC as u32;
                self.art = tint::thumbnail_pixels(encoded)
                    .and_then(|rgba| tint::disc(&rgba))
                    .map(|rgba| {
                        (
                            encoded.clone(),
                            widget::image::Handle::from_rgba(side, side, rgba),
                        )
                    });
            }
        }
    }
    /// Every surface, text and line colour the island draws, for its style.
    fn palette(&self) -> Palette {
        Palette::new(&self.core.applet, self.snapshot.preferences.style)
    }
    /// Every message, before the restart for an update is re-armed.
    fn handle(&mut self, message: Message) -> Task<Message> {
        let now = Instant::now();
        // Keep receiving changes in the background. Old controls, file
        // drops and shortcut events must not reach the hidden card.
        if self.sharing
            && !matches!(
                &message,
                Message::SharingChanged
                    | Message::PanelMode(_)
                    | Message::PanelObserved(_)
                    | Message::Output(..)
                    | Message::Updated(_)
                    | Message::RestartDue(_)
                    | Message::Notes(_)
                    | Message::Backend(_)
                    | Message::PopupsSet(_)
                    | Message::Live(live::Msg::Transfer(_))
                    | Message::Wake(_)
                    | Message::Frame(_)
                    | Message::Close
                    | Message::PopupGone(_)
                    | Message::Surface(_)
                    | Message::Settings("general")
                    | Message::SettingsOpened(_)
                    | Message::Started(_)
            )
        {
            return Task::none();
        }
        if !self.active
            && matches!(
                &message,
                Message::Enter(_)
                    | Message::Leave(_)
                    | Message::Moved
                    | Message::Hold
                    | Message::Open
                    | Message::Select(_)
                    | Message::Choose
                    | Message::Dismiss
                    | Message::Control(_)
                    | Message::Start
                    | Message::Settings(_)
                    | Message::SystemSettings(_)
                    | Message::Join(_)
                    | Message::NoteAction(..)
                    | Message::NoteDismiss(_)
                    | Message::NotesClear
                    | Message::ClearUndo
                    | Message::ShowNotes
                    | Message::GroupToggle(_)
                    | Message::GroupDismiss(_)
                    | Message::RecentToggle
                    | Message::RecentClear
                    | Message::NotesPage(_)
                    | Message::RecentOpen(_)
                    | Message::ShowRecent
                    | Message::NoteMenu(_)
                    | Message::RowHover(..)
                    | Message::NoteExpand(_)
                    | Message::MenuClose
                    | Message::NoteRule(_)
                    | Message::Dnd(_)
                    | Message::Middle
                    | Message::Secondary
                    | Message::Swipe
                    | Message::Key(_)
                    | Message::Backend(_)
                    | Message::Frame(_)
                    | Message::Wake(_)
                    | Message::Live(_)
                    | Message::Shelf(_)
            )
        {
            return Task::none();
        }
        if crate::tools::preview() && std::env::var_os("HALCYON_ACTIVITY_TRACE").is_some() {
            let tag = match &message {
                Message::Enter(true) => "enter_popup",
                Message::Enter(false) => "enter_panel",
                Message::Leave(true) => "leave_popup",
                Message::Leave(false) => "leave_panel",
                Message::Open => "open",
                Message::Close => "close",
                Message::Control(_) => "control",
                Message::Hold => "hold",
                Message::Choose => "choose",
                Message::Select(Kind::Focus) => "select_focus",
                Message::Key(keyboard::Key::Named(keyboard::key::Named::Escape)) => "escape",
                Message::Key(keyboard::Key::Named(keyboard::key::Named::Tab)) => "tab",
                Message::Frame(_) => "frame",
                Message::Wake(_) => "wake",
                Message::PopupGone(_) => "gone",
                Message::Focused(_) => "focused",
                Message::FocusLost(_) => "focus_lost",
                _ => "other",
            };
            if tag != "other" {
                eprintln!(
                    "activity {tag} p={:.4} target={} popup={}",
                    self.motion.value,
                    self.motion.target(),
                    self.popup.is_some()
                );
            }
        }
        match message {
            Message::Output(event, output) => {
                use crate::displays::OutputEvent;
                match event {
                    OutputEvent::Created(Some(info)) | OutputEvent::InfoUpdate(info)
                        if info.name.as_deref() == Some(&self.core.applet.output_name) =>
                    {
                        self.output = Some(output);
                        let size = info.logical_size.filter(|&(w, h)| w > 0 && h > 0);
                        if self.display != size {
                            let width = self.popup_width();
                            self.display = size;
                            if self.popup.is_some()
                                && (width != self.popup_width()
                                    || self
                                        .resize
                                        .as_ref()
                                        .is_some_and(|s| s.room > self.extra_room()))
                            {
                                return self.destroy_popup();
                            }
                        }
                    }
                    OutputEvent::Removed if self.output.as_ref() == Some(&output) => {
                        self.display = None;
                        self.output = None;
                        return self.destroy_popup();
                    }
                    _ => {}
                }
            }
            Message::PanelObserved(observed) => {
                let changed = self.panel_frame != observed.frame;
                self.host_reveals = observed.reveals_allowed;
                let stop_reveal = !self.host_reveals && self.reveal_deadline.is_some();
                self.panel_frame = observed.frame;
                let mode = self.update(Message::PanelMode(observed.enabled));
                if changed && self.popup.is_some() {
                    self.motion.retarget(0., false, now);
                    return Task::batch([mode, self.destroy_popup()]);
                }
                return if stop_reveal {
                    Task::batch([mode, self.update(Message::Close)])
                } else {
                    mode
                };
            }
            Message::PanelMode(active) => {
                if self.active != active {
                    self.active = active;
                    if !active {
                        self.observed = false;
                        self.reveal_deadline = None;
                        self.pending.clear();
                        self.pending_at = None;
                        self.paused_key = None;
                        self.paused_until = None;
                        self.commands = None;
                        self.snapshot = Snapshot::default();
                        self.ui.jobs.forget(transfers::Job::screenshot);
                        self.priority_deadline = None;
                        self.motion.retarget(0., false, now);
                        return Task::batch([self.destroy_popup(), self.sync_popups()]);
                    }
                }
            }
            Message::SharingChanged => {
                let sharing = crate::screen_sharing::active();
                if self.sharing != sharing {
                    self.sharing = sharing;
                    self.seen_pending();
                    self.observed = false;
                    if sharing {
                        return self.destroy_popup();
                    }
                    self.kind = self.automatic_kind();
                }
            }
            Message::Backend(event) => match event {
                ClientEvent::Player(reply) => self.receive_player(reply),
                ClientEvent::Connected(tx) => {
                    self.commands = Some(tx);
                    self.problem = None;
                    self.starting = false;
                    self.start_deadline = None;
                }
                ClientEvent::Offline => {
                    if self.commands.is_some() {
                        self.problem = None;
                    }
                    self.priority_deadline = None;
                    self.commands = None;
                    self.ui.jobs.forget(transfers::Job::screenshot);
                    self.snapshot = Snapshot {
                        preferences: self.snapshot.preferences.clone(),
                        ..Snapshot::default()
                    };
                    if self.popup.is_none() {
                        self.kind = Kind::Idle;
                    }
                    self.chooser = false;
                    self.from_activities = None;
                    return Task::batch([self.sync_popups(), self.resize_popup()]);
                }
                ClientEvent::Snapshot(mut snapshot) => {
                    // The switch just flipped here wins until the desktop
                    // has seen the change, so it never flickers back.
                    if let Some((wish, until)) = self.dnd_wish {
                        if snapshot.dnd == wish || now >= until {
                            self.dnd_wish = None;
                        } else {
                            snapshot.dnd = wish;
                        }
                    }
                    // So does a rule just chosen in the island.
                    if let Some((wish, until)) = &self.rules_wish {
                        if snapshot.preferences.app_rules == *wish || now >= *until {
                            self.rules_wish = None;
                        } else {
                            snapshot.preferences.app_rules = wish.clone();
                        }
                    }
                    self.now_ms = chrono::Utc::now().timestamp_millis();
                    let system_reveal = self.new_system_reveal(&snapshot);
                    // A timer just finished asks for the island first.
                    let timer_due = snapshot.timer.is_some_and(|t| t.done)
                        && !self.snapshot.timer.is_some_and(|t| t.done);
                    self.observe_playback(&snapshot, now);
                    self.music_sampled = now;
                    self.observe_system_deadlines(&snapshot, now);
                    self.snapshot = snapshot;
                    if !self.snapshot.preferences.open_on_hover {
                        self.hover_deadline = None;
                    }
                    if !self.screenshots_enabled() {
                        self.ui.jobs.forget(transfers::Job::screenshot);
                    }
                    if !self.snapshot.preferences.shelf {
                        self.shelf_closed();
                    }
                    self.keep_art();
                    if !self.snapshot.preferences.notifications {
                        self.ui.jobs.forget(|job| job.note.is_some());
                        self.notes.clear();
                        self.pending.clear();
                        self.recent.clear();
                        self.muted = 0;
                    }
                    self.drop_muted();
                    let popups = self.sync_popups();
                    self.refresh_deadline(now);
                    self.problem = None;
                    if self.popup.is_none()
                        || (self.kind == Kind::Messages
                            && (!self.snapshot.preferences.messages
                                || self.snapshot.messages.is_none()))
                    {
                        self.kind = self.automatic_kind();
                    }
                    if self.snapshot.reduced_motion {
                        self.motion.retarget(self.motion.target(), false, now);
                        if self.motion.target() == 0. && self.popup.is_some() {
                            return Task::batch([popups, self.destroy_popup()]);
                        }
                    }
                    let critical = self.showing_critical();
                    if (self.snapshot.quiet != Some(false)
                        || (!self.snapshot.preferences.reveals && !self.showing_always())
                        || (self.snapshot.dnd && critical.is_none()))
                        && self.reveal_deadline.is_some()
                    {
                        // A critical notice cut short by the lock screen or a
                        // fullscreen app comes back when the person does.
                        if let Some(id) = critical {
                            self.queue_note(id);
                        }
                        self.reveal_deadline = None;
                        return Task::batch([popups, self.update(Message::Close)]);
                    }
                    if self.snapshot.quiet == Some(false) {
                        self.arm_pending(now);
                    }
                    let system_reveal = self.device_reveal(system_reveal, now);
                    let reveal = timer_due.then_some(Kind::Timer).or(system_reveal);
                    let reveal = self.consider_reveal(reveal, now);
                    self.settle_device_banner(now);
                    let resize = self.resize_popup();
                    return Task::batch([popups, reveal, resize]);
                }
            },
            // Panel crossings during a drag are synthetic. Remember a real
            // popup entry for the drop, without changing the drag's grace.
            Message::Enter(popup) if self.shelf.dragging() => self.popup_entered |= popup,
            Message::Leave(popup) if self.shelf.dragging() => self.popup_entered &= !popup,
            Message::Enter(popup) => {
                self.hovered = true;
                self.leave_deadline = None;
                self.popup_entered |= popup;
                if popup {
                    self.reveal_deadline = None;
                }
                if popup && self.popup.is_some() {
                    if self.motion.target() == 0. && self.hover_block.is_none_or(|end| now >= end) {
                        self.motion.retarget(1., self.animates(), now);
                    }
                } else if self.popup.is_none() && self.snapshot.preferences.open_on_hover
                    && self.hover_block.is_none_or(|end| now >= end)
                {
                    self.hover_block = None;
                    self.hover_cap = now + HOVER_MAX_WAIT;
                    self.hover_deadline = Some(now + HOVER_DELAY);
                }
            }
            Message::Moved => {
                if self.hover_deadline.is_some() {
                    self.hover_deadline = Some((now + HOVER_DELAY).min(self.hover_cap));
                }
            }
            Message::Leave(false) if self.popup.is_some() => {
                // Mapping the overlapping popup removes pointer focus from the
                // applet, so this is normally a handoff rather than a departure.
                // Only a popup that has not seen the pointer needs the bound.
                if !self.popup_entered && !self.held {
                    self.hovered = false;
                    self.leave_deadline.get_or_insert(now + UNENTERED_GRACE);
                }
            }
            Message::Leave(popup) => {
                self.hovered = false;
                self.hover_deadline = None;
                if popup {
                    self.popup_entered = false;
                } else {
                    self.hover_block = None;
                }
                if !self.held && self.popup.is_some() {
                    self.leave_deadline = Some(now + LEAVE_GRACE);
                } else if self.popup.is_none() {
                    self.arm_pending(now + LEAVE_GRACE);
                }
            }
            Message::Open => {
                self.hover_deadline = None;
                self.leave_deadline = None;
                self.now_ms = chrono::Utc::now().timestamp_millis();
                self.paused_until = None;
                if self.popup.is_none() {
                    return self.open_from_panel();
                }
                self.motion.retarget(1., self.animates(), now);
            }
            Message::Hold => {
                self.reveal_deadline = None;
                self.revealed = false;
                self.hover_deadline = None;
                self.leave_deadline = None;
                self.hover_block = None;
                self.now_ms = chrono::Utc::now().timestamp_millis();
                if self.popup.is_none() {
                    self.held = true;
                    self.paused_until = None;
                    return self.open_from_panel();
                }
                // A press during dismissal also needs a native grab. Otherwise
                // outside clicks and keyboard focus would still belong to a peek.
                if !self.held || self.motion.target() == 0. {
                    return self.hold_popup();
                }
                return self.update(Message::Close);
            }
            Message::Close => {
                // Closing finishes a Clear all that could still be undone.
                let cleared = self.finish_clear();
                self.promote_popup = None;
                self.reveal_deadline = None;
                if self.held && self.hovered {
                    self.hover_block = Some(now + ESCAPE_HOVER_BLOCK);
                }
                self.held = false;
                self.hover_deadline = None;
                self.leave_deadline = None;
                self.motion.retarget(0., self.animates(), now);
                if !self.motion.active() {
                    return Task::batch([cleared, self.destroy_popup()]);
                }
                return cleared;
            }
            Message::ExpansionDrawn(id) => {
                // The keyboard can arrive before the first configure. Keep
                // the original painted until the child has sent a frame.
                if let Some(child) = self.resize.as_mut().and_then(|s| s.expansion.as_mut())
                    && child.id == id
                {
                    child.ready = true;
                }
            }
            Message::Focused(id) => {
                if self.active_card() == Some(id) {
                    self.popup_focused = true;
                }
            }
            Message::FocusLost(id) => {
                let active = self.active_card();
                if active == Some(id) {
                    self.popup_focused = false;
                }
                if self.promote_popup == Some(id) {
                    return Task::none();
                }
                // The panel can briefly transfer keyboard focus while a
                // pointer click is delivered inside its embedded popup.
                if active == Some(id)
                    && !self.shelf.dragging()
                    && !self.hovered
                    && (self.held || self.leave_deadline.is_none())
                {
                    return self.update(Message::Close);
                }
            }
            Message::PopupGone(id) => {
                if self.expansion().is_some_and(|child| child.id == id) {
                    return self.destroy_popup();
                }
                if self.promote_popup == Some(id) && self.active {
                    self.promote_popup = None;
                    self.popup = None;
                    let source = self.selected_source.clone();
                    // Keep the current content across a grab or a larger peek.
                    let open = self.open_popup_sized();
                    self.selected_source = source;
                    return open;
                }
                if self.popup == Some(id) {
                    return self.popup_closed();
                }
            }
            Message::Frame(at) => {
                if self.popup.is_some() {
                    self.motion.advance(at);
                    if let Some(size) = &mut self.resize {
                        size.height.advance(at);
                    }
                    if !self.motion.active() && self.motion.target() == 0. {
                        return self.destroy_popup();
                    }
                }
            }
            Message::Wake(early) => {
                for at in [
                    &mut self.hover_deadline,
                    &mut self.leave_deadline,
                    &mut self.priority_deadline,
                    &mut self.paused_until,
                    &mut self.reveal_deadline,
                    &mut self.pending_at,
                    &mut self.expiry_at,
                    &mut self.start_deadline,
                ]
                .into_iter()
                .flatten()
                {
                    *at = at.checked_sub(early).unwrap_or(now);
                }
                if self.start_deadline.is_some_and(|at| at <= now) {
                    // systemd started it, but it never answered.
                    self.start_deadline = None;
                    self.starting = false;
                    if self.commands.is_none() {
                        self.problem = Some(START_STOPPED.into());
                    }
                }
                if let Some(cleared) = self.cleared.as_mut().filter(|c| !c.done) {
                    cleared.until = cleared.until.checked_sub(early).unwrap_or(now);
                    if cleared.until <= now {
                        // Undo's time is up: the clear is final and the island closes.
                        return self.update(Message::Close);
                    }
                }
                self.now_ms = chrono::Utc::now().timestamp_millis();
                if self.ui.jobs.tick(now + early) && self.popup.is_none() {
                    self.kind = self.automatic_kind();
                }
                if self.paused_until.is_some_and(|at| at <= now) {
                    self.paused_until = None;
                    self.paused_key = None;
                    if self.popup.is_none() {
                        self.kind = self.automatic_kind();
                    }
                }
                if self.priority_deadline.is_some_and(|at| at <= now) {
                    if self.popup.is_none() {
                        self.kind = self.automatic_kind();
                    }
                }
                if self.reveal_deadline.is_some_and(|at| at <= now) {
                    // A finished timer stays like a critical notice.
                    let critical = self.showing_critical().is_some()
                        || (self.kind == Kind::Timer && self.timer_done() && !self.chooser);
                    self.reveal_deadline = None;
                    if !self.held && !self.hovered {
                        if critical {
                            // Stays until someone points at it or dismisses it.
                            self.reveal_deadline = Some(now + NOTE_REVEAL);
                            return Task::none();
                        }
                        if let Some(next) = self.next_pending(now) {
                            return next;
                        }
                        return self.update(Message::Close);
                    }
                }
                if self.expiry_at.is_some_and(|at| at <= now) {
                    self.expire_notes();
                }
                if self.pending_at.is_some_and(|at| at <= now) {
                    self.pending_at = None;
                    let shown = self.flush_pending(now);
                    if self.reveal_deadline.is_some() {
                        return shown;
                    }
                }
                self.refresh_deadline(now);
                let reveal = self.consider_reveal(None, now);
                if self.reveal_deadline.is_some() {
                    return reveal;
                }
                if let Some(interval) = self.visible_clock_interval() {
                    self.next_clock = crate::schedule::next_clock_tick(now, interval);
                }
                if self.hover_deadline.is_some_and(|at| at <= now) {
                    self.hover_deadline = None;
                    return self.update(Message::Open);
                }
                if self.leave_deadline.is_some_and(|at| at <= now) {
                    self.leave_deadline = None;
                    if !self.held && !self.hovered && self.shelf.drag != shelf::Drag::Over {
                        return self.update(Message::Close);
                    }
                }
                // Activity deadlines can add or retire an overview row.
                return self.resize_popup();
            }
            Message::Choose => {
                self.reveal_deadline = None;
                self.chooser = !self.chooser;
                self.from_activities = None;
                return self.hold_popup();
            }
            Message::GroupToggle(_)
            | Message::GroupDismiss(_)
            | Message::RecentToggle
            | Message::RecentClear
            | Message::NotesPage(_)
            | Message::RecentOpen(_)
            | Message::ShowRecent
            | Message::NoteMenu(_)
            | Message::RowHover(..)
            | Message::NoteExpand(_)
            | Message::MenuClose
            | Message::NoteRule(_) => return self.inbox_update(message, now),
            Message::Notes(event) => {
                // A notification with a percentage is a job as well.
                let job = self.note_transfer(&event, now);
                let notification = self.note_event(event, now);
                return Task::batch([job, notification, self.resize_popup()]);
            }
            Message::Live(msg) => {
                if self.chooser && matches!(msg, live::Msg::TimerPicker) {
                    self.from_activities = Some(ActivitySelection::Detail);
                }
                let action = self.live_update(msg, now);
                return Task::batch([action, self.resize_popup()]);
            }
            Message::Devices(msg) => {
                if self.chooser && matches!(msg, devices::Msg::Open) {
                    self.from_activities = Some(ActivitySelection::Detail);
                }
                return self.devices_update(msg, now);
            }
            Message::Shelf(msg) => {
                if self.chooser && matches!(msg, shelf::Msg::Show) {
                    self.from_activities = Some(ActivitySelection::Detail);
                }
                let action = self.shelf_update(msg, now);
                return Task::batch([action, self.resize_popup()]);
            }
            Message::NoteAction(id, action) => {
                let Some(note) = self.note(id) else {
                    return Task::none();
                };
                if !note.resident {
                    self.forget_note(id);
                }
                let close = self.update(Message::Close);
                let run = cosmic::task::future(async move {
                    Message::SettingsOpened(notifications::invoke(id, action).await)
                });
                return Task::batch([close, run]);
            }
            Message::NoteDismiss(id) => {
                if let Some(note) = self.note(id).cloned() {
                    self.remember(note, false);
                }
                self.forget_note(id);
                let next = self.eligible_kinds().into_iter().find(|k| matches!(k, Kind::Notification(_)));
                let follow = match next {
                    Some(kind) if self.popup.is_some() => {
                        self.kind = kind;
                        self.resize_popup()
                    }
                    _ => self.update(Message::Close),
                };
                let dismiss = cosmic::task::future(async move {
                    Message::SettingsOpened(notifications::dismiss(vec![id]).await)
                });
                return Task::batch([follow, dismiss]);
            }
            Message::NotesClear => {
                let notes: Vec<notifications::Note> = self.notes.drain(..).collect();
                self.open_group = None;
                // The closing card keeps its heading, not Recent's.
                self.list = false;
                self.pending.clear();
                self.batch.clear();
                // An earlier clear still waiting is final now.
                let earlier = self.finish_clear();
                let Some(first) = notes.first().map(|n| n.id).filter(|_| self.popup.is_some())
                else {
                    let dismiss = self.dismiss_cleared(notes);
                    return Task::batch([earlier, self.update(Message::Close), dismiss]);
                };
                // The open island says what went, with Undo, for a few
                // seconds. COSMIC hears of it only then, so Undo brings the
                // notifications back with their actions.
                self.cleared = Some(Cleared {
                    count: notes.len(),
                    notes,
                    until: now + CLEAR_UNDO,
                    done: false,
                });
                self.kind = Kind::Notification(first);
                self.chooser = false;
                self.menu = None;
                self.ui.view = live::View::Card;
                return Task::batch([earlier, self.hold_popup()]);
            }
            Message::ClearUndo => return self.undo_clear(),
            Message::ShowNotes => {
                if !self.notes_shown() || (self.notes.is_empty() && !self.has_recent()) {
                    return Task::none();
                }
                if self.chooser {
                    self.from_activities = Some(ActivitySelection::Card);
                }
                self.chooser = false;
                self.ui.view = live::View::Card;
                self.shelf.open = false;
                self.devices.close();
                self.batch.clear();
                self.reveal_deadline = None;
                self.revealed = false;
                self.hover_deadline = None;
                self.leave_deadline = None;
                self.hover_block = None;
                // The list leads with what the closed island showed: an
                // urgent notification, otherwise the newest.
                if !matches!(self.kind, Kind::Notification(id) if self.note(id).is_some())
                    && let Some(first) = self.notes.iter().find(|n| n.urgent).or(self.notes.first())
                {
                    self.kind = Kind::Notification(first.id);
                }
                self.capture_source();
                self.list = true;
                self.problem = None;
                self.now_ms = chrono::Utc::now().timestamp_millis();
                if self.popup.is_none() {
                    self.held = true;
                    self.paused_until = None;
                    self.seen_pending();
                    return self.open_popup_sized();
                }
                if self.motion.target() == 0. {
                    self.motion.retarget(1., self.animates(), now);
                }
                return self.hold_popup();
            }
            Message::Middle => {
                let Some(m) = self.snapshot.music.as_ref() else {
                    return Task::none();
                };
                if !self.live() || self.snapshot.music_problem {
                    return Task::none();
                }
                let key = m.key.clone();
                let command = if m.playing {
                    m.pause.then_some(Command::Pause { key })
                } else {
                    m.play.then_some(Command::Play { key })
                };
                if let Some(command) = command {
                    return self.update(Message::Control(command));
                }
            }
            Message::Secondary | Message::Swipe if self.revealed && self.popup.is_some() => {
                // Like Escape: the pointer resting here must not reopen it.
                if self.hovered {
                    self.hover_block = Some(now + ESCAPE_HOVER_BLOCK);
                }
                return self.update(Message::Close);
            }
            // Held open on one notification, the right button offers its
            // app's rules, as a list row does.
            Message::Secondary
                if self.popup.is_some()
                    && !self.chooser
                    && !self.listing()
                    && matches!(self.kind, Kind::Notification(id) if self.note(id).is_some()) =>
            {
                if let Kind::Notification(id) = self.kind {
                    return self.update(Message::NoteMenu(id));
                }
            }
            // A row's own right-click opened its rules, or the list is
            // open: the player is not raised from under it.
            Message::Secondary if self.listing() => {}
            Message::Secondary => {
                if let Some(m) = self.snapshot.music.as_ref().filter(|_| self.live()) {
                    let key = m.key.clone();
                    return self.update(Message::Control(Command::Raise { key }));
                }
            }
            Message::Swipe => {}
            Message::Dnd(on) => {
                self.snapshot.dnd = on;
                self.dnd_wish = Some((on, now + DND_SETTLE));
                return cosmic::task::future(async move {
                    Message::SettingsOpened(popups::set_dnd(on).await)
                });
            }
            Message::PopupsSet(result) => {
                if result.is_err() {
                    // Asked again on the next change rather than in a loop.
                    self.popups = None;
                }
            }
            Message::Dismiss => {
                if self.kind == Kind::Calendar && self.selected_source_matches() {
                    self.dismissed_calendar =
                        self.snapshot.calendar.as_ref().map(|c| c.key.clone());
                }
                return self.update(Message::Close);
            }
            Message::Select(kind) => {
                if !self.live()
                    || !(self.eligible_kinds().contains(&kind)
                        || (kind == Kind::Focus && self.secondary_kinds().contains(&kind)))
                {
                    return Task::none();
                }
                self.from_activities = self.chooser.then_some(ActivitySelection::Card);
                self.chooser = false;
                self.list = false;
                self.reset_inbox();
                if kind != Kind::Devices {
                    self.devices.close();
                }
                self.ui.view = live::View::Card;
                self.shelf.open = false;
                self.batch.clear();
                self.kind = kind;
                self.ui.job = None;
                self.capture_source();
                self.problem = None;
                self.now_ms = chrono::Utc::now().timestamp_millis();
                return self.hold_popup();
            }
            Message::Control(command) => {
                if matches!(command, Command::OpenShelf { .. } | Command::ShelfTools { .. }) && !self.shelf_ready() {
                    return Task::none();
                }
                let close_after_send = matches!(
                    command,
                    Command::OpenShelf { .. }
                        | Command::ShelfTools { .. }
                        | Command::PinMusic
                        | Command::PinMessages
                        | Command::PinFocus
                        | Command::PinCalendar
                        | Command::PinDevices
                );
                if let Some(tx) = &self.commands {
                    if tx.try_send(command).is_err() {
                        self.problem = Some("Please try again".into());
                    } else {
                        self.problem = None;
                        if close_after_send {
                            return self.update(Message::Close);
                        }
                    }
                } else {
                    self.problem = Some("Halcyon is reconnecting".into());
                }
            }
            Message::Key(key) => match key.as_ref() {
                keyboard::Key::Named(keyboard::key::Named::Escape) if self.chooser => {
                    return self.update(Message::Choose);
                }
                keyboard::Key::Named(keyboard::key::Named::Escape) if self.menu.is_some() => {
                    self.menu = None;
                    return self.resize_popup();
                }
                keyboard::Key::Named(keyboard::key::Named::Escape) if self.popup.is_some() => {
                    if self.ui.view != live::View::Card {
                        return self.update(Message::Live(live::Msg::Back));
                    }
                    if self.kind == Kind::Devices && self.devices.card {
                        return self.devices_update(devices::Msg::Back, now);
                    }
                    if self.shelf.open {
                        return self.update(Message::Shelf(shelf::Msg::Back));
                    }
                    if self.from_activities == Some(ActivitySelection::Card) {
                        return self.update(Message::Choose);
                    }
                    if self.hovered {
                        self.hover_block = Some(now + ESCAPE_HOVER_BLOCK);
                    }
                    return self.update(Message::Close);
                }
                keyboard::Key::Named(
                    named @ (keyboard::key::Named::ArrowLeft | keyboard::key::Named::ArrowRight),
                ) if self.popup.is_some() && self.held && self.scrub_position().is_some() => {
                    let step = if named == keyboard::key::Named::ArrowLeft {
                        -live::SEEK_STEP
                    } else {
                        live::SEEK_STEP
                    };
                    return self.live_update(live::Msg::SeekBy(step), now);
                }
                keyboard::Key::Named(keyboard::key::Named::Tab) if self.popup.is_some() => {
                    self.keyed = true;
                    return self.hold_popup();
                }
                keyboard::Key::Named(keyboard::key::Named::ArrowDown)
                    if !self.held && self.popup.is_some() =>
                {
                    self.keyed = true;
                    return self.hold_popup();
                }
                keyboard::Key::Named(keyboard::key::Named::ArrowDown) if self.popup.is_none() => {
                    self.held = true;
                    return self.update(Message::Open);
                }
                _ => {}
            },
            Message::Join(url) => {
                let time = chrono::Utc::now().timestamp_millis();
                if !self.snapshot.preferences.calendar
                    || !self.snapshot.calendar.iter().chain(&self.snapshot.ongoing)
                        .any(|e| e.ends_at_ms > time && e.join.as_ref() == Some(&url)) {
                    return Task::none();
                }
                let close = self.update(Message::Close);
                let launch = cosmic::task::future(async move {
                    Message::SettingsOpened(
                        renderer::command("xdg-open")
                            .arg(url)
                            .spawn()
                            .map(|_| ())
                            .map_err(|_| "Could not open the meeting link".into()),
                    )
                });
                return Task::batch([close, launch]);
            }
            Message::SystemSettings(source) => {
                let close = self.update(Message::Close);
                let launch = cosmic::task::future(async move {
                    Message::SettingsOpened(system::open_settings(source).await)
                });
                return Task::batch([close, launch]);
            }
            Message::Settings(page) => {
                // Like a native menu item: the popup has done its job.
                let launch = cosmic::task::future(async move {
                    let opened = match std::env::current_exe() {
                        Ok(exe) => renderer::command(exe)
                            .args(["--settings", page])
                            .status()
                            .await
                            .is_ok_and(|status| status.success()),
                        Err(_) => false,
                    };
                    Message::SettingsOpened(if opened {
                        Ok(())
                    } else {
                        Err("Could not open Settings".into())
                    })
                });
                return Task::batch([self.update(Message::Close), launch]);
            }
            Message::Start => {
                if self.starting || self.commands.is_some() {
                    return Task::none();
                }
                self.starting = true;
                self.start_deadline = None;
                self.start_error = None;
                self.problem = None;
                return cosmic::task::future(async {
                    if crate::tools::preview() {
                        return Message::Started(Err("Start the preview desktop first".into()));
                    }
                    let result = tokio::time::timeout(
                        Duration::from_secs(8),
                        tokio::process::Command::new("systemctl")
                            .args(["--user", "start", crate::paths::SERVICE])
                            .kill_on_drop(true)
                            .output(),
                    )
                    .await;
                    Message::Started(match result {
                        Ok(Ok(out)) if out.status.success() => Ok(()),
                        Ok(Ok(out)) => Err(first_line(&String::from_utf8_lossy(&out.stderr))
                            .unwrap_or_else(|| format!("systemctl ended with {}", out.status))),
                        Ok(Err(error)) => Err(format!("Couldn’t run systemctl: {error}")),
                        Err(_) => Err("systemctl didn’t answer in time".into()),
                    })
                });
            }
            Message::Started(result) => match result {
                // systemd launched it; the card keeps saying so until the
                // desktop answers, or says it stopped again.
                Ok(()) if self.commands.is_none() => {
                    self.start_deadline = Some(now + START_WAIT);
                    bridge::hurry(START_WAIT);
                }
                Ok(()) => self.starting = false,
                Err(error) => {
                    self.starting = false;
                    self.problem = Some(START_FAILED.into());
                    self.start_error = (error != START_FAILED).then_some(error);
                }
            },
            Message::SettingsOpened(result) => {
                // Settings finishing says nothing about an earlier failure.
                if let Err(error) = result {
                    self.problem = Some(error);
                }
            }
            Message::Surface(a) => {
                return cosmic::task::message(cosmic::Action::Cosmic(
                    cosmic::app::Action::Surface(a),
                ));
            }
            Message::Updated(new) => match crate::upgrade::Ledger::session(RESTARTS).plan(&new) {
                crate::upgrade::Plan::Restart { after } => self.updated = Some((new, now + after)),
                crate::upgrade::Plan::Stay => eprintln!(
                    "Halcyon was updated, but the Activity island restarted often lately; it keeps the running version until the next sign-in"
                ),
            },
            Message::RestartDue(early) => {
                if self.restart_due(now + early)
                    && let Some((new, _)) = self.updated.take()
                {
                    // Returns only when the restart cannot be recorded.
                    crate::upgrade::restart(
                        &crate::upgrade::Ledger::session(RESTARTS),
                        &new,
                        "the Activity island",
                    );
                    self.restart_at = None;
                }
            }
            Message::Noop => {}
        }
        Task::none()
    }
    /// Nothing about the island is in use: no island open or on its way, no
    /// reveal showing, no pointer on it, nothing starting.
    fn idle(&self) -> bool {
        self.popup.is_none()
            && self.promote_popup.is_none()
            && !self.held
            && !self.hovered
            && self.hover_deadline.is_none()
            && self.leave_deadline.is_none()
            && self.reveal_deadline.is_none()
            && !self.motion.active()
            && !self.starting
    }
    /// Arms the restart into an update once the island has been left alone
    /// for `RESTART_QUIET`, and disarms it as soon as it is in use again.
    fn arm_restart(&mut self, now: Instant) {
        let Some((_, earliest)) = &self.updated else {
            return;
        };
        if self.idle() {
            let earliest = *earliest;
            self.restart_at
                .get_or_insert_with(|| (now + RESTART_QUIET).max(earliest));
        } else {
            self.restart_at = None;
        }
    }
    fn restart_due(&self, now: Instant) -> bool {
        self.updated.is_some() && self.idle() && self.restart_at.is_some_and(|at| now >= at)
    }
    /// Only the top edge has a slot to grow from. Other edges open as ordinary
    /// anchored popups, already complete.
    fn animates(&self) -> bool {
        self.supported && !self.snapshot.reduced_motion
    }
    fn live(&self) -> bool {
        self.commands.is_some() && !self.snapshot.focus.key.is_empty()
    }
    fn screenshots_enabled(&self) -> bool {
        self.live() && self.active && self.snapshot.preferences.screenshots
            && self.snapshot.quiet == Some(false) && !self.snapshot.dnd
    }
    fn showing_activity_card(&self) -> bool {
        self.live() && !self.chooser && self.ui.view == live::View::Card
            && !self.shelf_shown() && !self.listing()
    }
    /// Wake for the time shown on the visible card. Source changes and activity
    /// boundaries keep their own deadlines while a chooser or a detail is open.
    fn visible_clock_interval(&self) -> Option<Duration> {
        if self.in_meeting() {
            return Some(Duration::from_secs(1));
        }
        if self.in_player() {
            return self.player_clock();
        }
        if !self.showing_activity_card() {
            return None;
        }
        let secondary = self.secondary_kinds();
        if secondary.contains(&Kind::Timer) && self.timer().is_some_and(|t| t.running()) {
            return Some(Duration::from_secs(1));
        }
        let seconds = match self.kind {
            Kind::Music
                if self.popup.is_some()
                    && self.music_progress().is_some()
                    && self.snapshot.music.as_ref().is_some_and(|m| m.playing) => 1,
            Kind::Focus
                if self.snapshot.focus.running
                    && self.snapshot.focus.ends_at_ms.is_some_and(|end| end > self.now_ms) => 1,
            Kind::Timer if self.timer().is_some_and(|t| t.running()) => 1,
            Kind::Calendar
                if self.snapshot.calendar.as_ref().is_some_and(|c| c.ends_at_ms > self.now_ms) => 60,
            _ if secondary.contains(&Kind::Calendar) => 60,
            _ => return None,
        };
        Some(Duration::from_secs(seconds))
    }
    fn refresh_deadline(&mut self, now: Instant) {
        self.priority_deadline = self
            .snapshot
            .calendar
            .as_ref()
            .into_iter()
            .flat_map(|c| {
                [
                    c.starts_at_ms
                        .saturating_sub(self.snapshot.preferences.lead_ms()),
                    c.starts_at_ms,
                    c.starts_at_ms.saturating_add(120_000),
                    c.ends_at_ms,
                ]
            })
            .chain(self.snapshot.focus.ends_at_ms)
            .chain(self.snapshot.system.iter().filter_map(|a| a.expires_ms))
            .filter_map(|at| at.checked_sub(self.now_ms).filter(|delta| *delta > 0))
            .min()
            .and_then(|delta| now.checked_add(Duration::from_millis(delta as u64)));
        self.priority_deadline = self
            .priority_deadline
            .into_iter()
            .chain(
                self.system_deadlines
                    .iter()
                    .map(|(_, _, at)| *at)
                    .filter(|at| *at > now),
            )
            .min();
    }
    fn back_from_detail(&mut self) -> Task<Message> {
        if self.from_activities == Some(ActivitySelection::Detail) {
            self.update(Message::Choose)
        } else {
            self.resize_popup()
        }
    }
    fn expansion(&self) -> Option<&Expansion> {
        self.resize.as_ref()?.expansion.as_ref()
    }
    fn active_card(&self) -> Option<window::Id> {
        self.expansion().map(|child| child.id).or(self.popup)
    }
    fn hold_popup(&mut self) -> Task<Message> {
        self.reveal_deadline = None;
        self.revealed = false;
        self.leave_deadline = None;
        if self.motion.target() == 0. && self.popup.is_some() {
            self.motion.retarget(1., self.animates(), Instant::now());
        }
        if self.held {
            return self.resize_popup();
        }
        self.held = true;
        // A focused preview already owns keyboard input. Map a child at its
        // origin so the panel never replaces the buffer in a visible frame.
        // A press on the panel itself still needs a native grab.
        if let Some(id) = self.popup
            && self.popup_entered
            && self.popup_focused
            && self.promote_popup.is_none()
            && !self.shelf.dragging()
            && self.resize.is_some()
        {
            let room = self.extra_room();
            let preview_height = self.surface_height();
            if let Some(resize) = &mut self.resize && resize.room < room {
                // The pointer might leave before the child receives its
                // first Enter. Never carry the old surface's hover across.
                self.hovered = false;
                self.popup_entered = false;
                let child = window::Id::unique();
                resize.room = room;
                resize.expansion = Some(Expansion {
                    id: child,
                    preview_height,
                    ready: false,
                });
                return Task::batch([self.resize_popup(), self.map_card(child, Some(id))]);
            }
            return self.resize_popup();
        }
        self.remap_popup()
    }
    /// Retire a peek before requesting a new grab or a larger surface.
    /// Otherwise the old popup's teardown can remove the new one's focus.
    fn remap_popup(&mut self) -> Task<Message> {
        if let Some(id) = self.popup {
            self.promote_popup = Some(id);
            self.update(Message::Surface(cosmic::surface::action::destroy_popup(id)))
        } else {
            self.open_popup()
        }
    }
    /// Several notifications open as a list, unless one is being revealed.
    fn wants_list(&self) -> bool {
        self.notes_shown()
            && self.notes.len() > 1
            && !self.chooser
            && !self.revealed
            && self.summary().is_none()
            && matches!(self.kind, Kind::Notification(_))
    }
    /// The open island is listing notifications, Recent or an app's rules.
    fn listing(&self) -> bool {
        self.popup.is_some()
            && !self.chooser
            && self.notes_shown()
            && (self.menu.is_some()
                || (self.list && (!self.notes.is_empty() || self.has_recent())))
            && (self.notes.is_empty() || matches!(self.kind, Kind::Notification(_)))
    }
    /// Closed, the island forgets which group, section or menu was open.
    fn reset_inbox(&mut self) {
        self.open_group = None;
        self.hover_row = None;
        self.keyed = false;
        self.expanded = None;
        self.recent_open = false;
        self.list_from = 0;
        self.menu = None;
        self.arm_expiry();
    }
    fn popup_height(&self) -> f32 {
        self.frame().popup_height() + self.popup_extra + self.header_room()
    }
    fn card_header(&self) -> bool {
        // On a Standard bar the panel title stays legible, even when
        // several activities and privacy dots compete for the same space.
        self.frame().attached && self.open_slot.is_some()
    }
    fn header_room(&self) -> f32 {
        if self.card_header() { surface::CARD_HEADER } else { 0. }
    }
    fn card_width(&self) -> f32 {
        let Some((width, _)) = self.display else {
            return WIDTH;
        };
        let available = width as f32 - self.frame().outer_width(0.) - 16.;
        // Use more of a laptop screen than of a wide monitor. Reserve a
        // little clearance at both edges on narrow portrait displays.
        (width as f32 * 0.37)
            .round()
            .clamp(416., 536.)
            .min(available.max(1.))
    }
    fn popup_width(&self) -> f32 {
        self.frame().outer_width(self.card_width())
    }
    fn extra_room(&self) -> f32 {
        let max = inbox::LIST_MAX - LIST_ROOM;
        let Some((_, height)) = self.display else {
            return max;
        };
        (height as f32 - self.frame().popup_height() - self.header_room() - 16.).clamp(0., max)
    }
    fn surface_height(&self) -> f32 {
        self.resize.as_ref().map_or_else(
            || self.popup_height(),
            |size| self.frame().popup_height() + self.header_room() + size.room,
        )
    }
    /// Hover, click and keyboard opens agree with the resting capsule.
    /// An automatic reveal or a return from a detail keeps its own selection.
    fn open_from_panel(&mut self) -> Task<Message> {
        self.seen_pending();
        if self.live() && self.kind == Kind::Idle {
            self.kind = self.automatic_kind();
            if self.kind == Kind::Idle && self.shelf_ready() {
                return self.open_panel_shelf();
            }
        }
        self.open_popup()
    }
    fn open_popup(&mut self) -> Task<Message> {
        self.list = self.wants_list();
        self.open_popup_sized()
    }
    fn content_extra(&self) -> f32 {
        if !self.live() {
            0.
        } else if self.chooser {
            self.chooser_extra()
        } else if self.list || self.menu.is_some() {
            self.list_extra()
        } else if self.shelf_shown() {
            self.shelf_extra()
        } else if self.live_panel() {
            self.live_extra()
        } else {
            self.secondary_kinds().len() as f32 * overview::ROW
        }
    }
    /// Animate only the visible card. Keeping native dimensions fixed
    /// through navigation preserves the grab, keyboard and scroll.
    fn resize_popup(&mut self) -> Task<Message> {
        if self.popup.is_none() || self.promote_popup.is_some() || self.motion.target() == 0. {
            return Task::none();
        }
        let room = self
            .resize
            .as_ref()
            .map_or_else(|| self.extra_room(), |s| s.room);
        self.popup_extra = self.content_extra().min(room);
        let height = self.outline_bottom();
        let animate = self.animates();
        if let Some(size) = &mut self.resize
            && (size.height.target() != height || !animate)
        {
            size.height.retarget(height, animate, Instant::now());
        }
        Task::none()
    }
    fn open_popup_sized(&mut self) -> Task<Message> {
        if self.sharing {
            return Task::none();
        }
        self.open_slot = Some(self.slot_width());
        let available = self.extra_room();
        self.popup_extra = self.content_extra().min(available);
        // A promoted hover keeps its current outline while the native
        // popup acquires the grab and makes room for the expanded card.
        let now = Instant::now();
        let id = window::Id::unique();
        self.capture_source();
        self.popup = Some(id);
        let target = self.outline_bottom();
        let mut height = self.resize.take().map_or_else(
            || motion::Motion::pixels(target, now),
            |previous| previous.height,
        );
        height.retarget(target, self.animates(), now);
        self.resize = Some(Resize {
            height,
            expansion: None,
            // A peek reserves only its own space. If a drop needs more
            // room, the Shelf remaps it to fit the new items.
            room: if self.held {
                available
            } else {
                self.popup_extra
            },
        });
        self.popup_focused = false;
        self.popup_entered = false;
        self.format_24h = read_24h();
        self.motion.retarget(1., self.animates(), Instant::now());
        self.map_card(id, None)
    }
    fn map_card(&mut self, id: window::Id, parent: Option<window::Id>) -> Task<Message> {
        // The host reserves this fixed slot. The popup never asks the panel to relayout.
        self.update(Message::Surface(
            cosmic::surface::action::app_popup::<Self>(
                |_| cosmic::surface::action::LiveSettings {
                    blur: Some(false),
                    ..Default::default()
                },
                move |s| {
                    let mut p = s.core.applet.get_popup_settings(
                        parent.unwrap_or_else(|| s.core.main_window_id().unwrap()),
                        id,
                        Some((s.popup_width() as u32, s.surface_height() as u32)),
                        None,
                        None,
                    );
                    p.grab = parent.is_none() && s.held;
                    if parent.is_some() {
                        // A child is positioned relative to the preview itself.
                        p.positioner.anchor_rect = cosmic::iced::Rectangle {
                            x: 0,
                            y: 0,
                            width: s.popup_width() as i32,
                            height: 1,
                        };
                        p.positioner.offset = (0, -1);
                    } else if s.supported {
                        p.positioner.anchor_rect = cosmic::iced::Rectangle {
                            x: 0,
                            y: 0,
                            width: s.slot_width() as i32,
                            height: 1,
                        };
                        p.positioner.offset = (0, -1 - s.frame().padding as i32);
                    }
                    p.positioner.size_limits = cosmic::iced::Limits::NONE
                        .width(s.popup_width())
                        .min_height(1.);
                    p.positioner.constraint_adjustment = 3;
                    // COSMIC's popup proxy drops offsets from multi-rectangle
                    // input regions. Keep one bounded native popup input area;
                    // the animated visual remains clipped inside it.
                    p.input_zone = None;
                    p
                },
                // Use view_window so the popup keeps accepting files when
                // it takes the drag from the panel. A custom view bypasses it.
                None,
            ),
        ))
    }
    /// Both a compositor dismissal and our Collapse action end the same visit.
    fn popup_closed(&mut self) -> Task<Message> {
        let now = Instant::now();
        let had_popup = self.popup.take().is_some();
        self.open_slot = None;
        self.resize = None;
        let cleared = self.finish_clear();
        self.cleared = None;
        self.promote_popup = None;
        self.held = false;
        self.chooser = false;
        self.from_activities = None;
        self.list = false;
        self.reset_inbox();
        self.ui.view = live::View::Card;
        self.devices.close();
        self.shelf_closed();
        self.arm_pause_grace();
        self.hover_deadline = None;
        self.leave_deadline = None;
        self.reveal_deadline = None;
        self.hovered = false;
        self.popup_entered = false;
        self.popup_focused = false;
        self.batch.clear();
        self.revealed = false;
        self.selected_source = None;
        self.ui.job = None;
        self.motion.retarget(0., false, now);
        self.now_ms = chrono::Utc::now().timestamp_millis();
        self.kind = self.automatic_kind();
        if had_popup {
            self.arm_pending(now + PENDING_PAUSE);
        }
        cleared
    }
    fn destroy_popup(&mut self) -> Task<Message> {
        let id = self.popup;
        let closed = self.popup_closed();
        if let Some(id) = id {
            Task::batch([
                closed,
                self.update(Message::Surface(cosmic::surface::action::destroy_popup(id))),
            ])
        } else {
            closed
        }
    }
    /// Makes a Clear all final: COSMIC dismisses the notifications and they
    /// move to Recent. The card keeps saying what happened until it closes.
    fn finish_clear(&mut self) -> Task<Message> {
        let Some(cleared) = self.cleared.as_mut().filter(|c| !c.done) else {
            return Task::none();
        };
        cleared.done = true;
        let notes = std::mem::take(&mut cleared.notes);
        self.dismiss_cleared(notes)
    }
    /// Moves cleared notifications to Recent and has COSMIC dismiss them.
    fn dismiss_cleared(&mut self, notes: Vec<notifications::Note>) -> Task<Message> {
        let ids: Vec<u32> = notes.iter().map(|n| n.id).collect();
        // Oldest first, so Recent keeps them newest first.
        for note in notes.into_iter().rev() {
            self.remember(note, false);
        }
        if ids.is_empty() {
            return Task::none();
        }
        #[cfg(test)]
        DISMISSED.with(|dismissed| dismissed.borrow_mut().extend(&ids));
        cosmic::task::future(
            async move { Message::SettingsOpened(notifications::dismiss(ids).await) },
        )
    }
    /// Undo after Clear all: the notifications are back in the list, after
    /// any that came meanwhile, and the island stays open on them.
    fn undo_clear(&mut self) -> Task<Message> {
        let Some(cleared) = self.cleared.take_if(|c| !c.done) else {
            return Task::none();
        };
        let notes: Vec<notifications::Note> = cleared
            .notes
            .into_iter()
            .filter(|n| self.rule(n) != Some(preferences::AppRule::Mute))
            .collect();
        if !self.notes_shown() {
            // Notifications were turned off meanwhile: the clear stands.
            let dismiss = self.dismiss_cleared(notes);
            return Task::batch([dismiss, self.update(Message::Close)]);
        }
        self.notes.extend(notes);
        // The oldest give way to Recent, still open on the server.
        while self.notes.len() > notifications::LIMIT {
            let old = self.notes.pop().expect("more than the limit");
            self.remember(old, true);
        }
        self.arm_expiry();
        let Some(first) = self.notes.iter().find(|n| n.urgent).or(self.notes.first()) else {
            return self.update(Message::Close);
        };
        self.kind = Kind::Notification(first.id);
        self.list = self.notes.len() > 1;
        self.fit_list()
    }
    fn text<'a>(&self, value: impl Into<String>, size: f32, color: Color) -> Element<'a, Message> {
        widget::text(value.into())
            .size(size)
            .wrapping(cosmic::iced::advanced::text::Wrapping::None)
            .ellipsize(cosmic::iced::advanced::text::Ellipsize::End(
                cosmic::iced::advanced::text::EllipsizeHeightLimit::Lines(1),
            ))
            .class(cosmic::theme::Text::Color(color))
            .into()
    }
    /// Tooltips follow the panel palette. The delay keeps them from flashing
    /// over neighbors as the pointer crosses a control.
    fn tip<'a>(
        &self,
        palette: Palette,
        content: impl Into<Element<'a, Message>>,
        label: &str,
        position: widget::tooltip::Position,
    ) -> Element<'a, Message> {
        widget::tooltip(content, self.text(label, 12., palette.ink), position)
            .padding(6)
            .gap(4)
            .delay(Duration::from_millis(500))
            .class(cosmic::theme::Container::custom(move |_| {
                cosmic::widget::container::Style {
                    background: Some(palette.surface.into()),
                    border: cosmic::iced::Border {
                        radius: 8.0.into(),
                        width: 1.,
                        color: alpha(palette.ink, 0.12),
                    },
                    ..Default::default()
                }
            }))
            .into()
    }
    fn content(&self) -> Content {
        let now = self.now_ms;
        if !self.live() {
            let (title, meta) = if let Some(problem) = &self.problem {
                let meta = match (problem.as_str(), &self.start_error) {
                    (START_FAILED, Some(error)) => error.as_str(),
                    (START_STOPPED, _) => "Settings › Help shows what went wrong",
                    _ => "Try again, or open Settings for help",
                };
                (problem.clone(), meta)
            } else if self.commands.is_some() {
                ("Connecting to Halcyon…".into(), "")
            } else if self.starting {
                ("Starting Halcyon…".into(), "This takes a few seconds")
            } else {
                (
                    "Halcyon isn't running".into(),
                    "Widgets and activities are paused",
                )
            };
            return Content {
                title,
                meta: meta.into(),
                ..Default::default()
            };
        }
        if let Some(cleared) = self.cleared.as_ref().filter(|_| self.popup.is_some()) {
            return Content {
                title: match cleared.count {
                    1 => "Cleared 1 notification".into(),
                    count => format!("Cleared {count} notifications"),
                },
                ..Default::default()
            };
        }
        if !self.selected_source_matches() {
            return Content {
                title: self.kind.label().into(),
                meta: "This activity has ended".into(),
                ..Default::default()
            };
        }
        let mut content = match self.kind {
            Kind::Idle => Content {
                title: "Activities".into(),
                meta: {
                    let waiting: Vec<Kind> = self
                        .eligible_kinds()
                        .into_iter()
                        .filter(|kind| *kind != Kind::Idle)
                        .collect();
                    match waiting.as_slice() {
                        [] if self.popup.is_some() && !self.held => "Click to keep open".into(),
                        [] => "No activities right now".into(),
                        [one] => format!("{} is waiting", one.label()),
                        [first, rest @ ..] => {
                            format!("{} and {} more waiting", first.label(), rest.len())
                        }
                    }
                },
                ..Default::default()
            },
            Kind::System(source) => self.system_content(source),
            Kind::Notification(_) if self.summary().is_some() => {
                let count = self.batch.len();
                let mut apps: Vec<&str> = Vec::new();
                for note in self.notes.iter().filter(|n| self.batch.contains(&n.id)) {
                    if !apps.contains(&note.app.as_str()) {
                        apps.push(&note.app);
                    }
                }
                let meta = match apps.as_slice() {
                    [] => String::new(),
                    [one] => (*one).to_owned(),
                    [a, b] => format!("{a} and {b}"),
                    [a, b, rest @ ..] => format!("{a}, {b} and {} more", rest.len()),
                };
                Content {
                    title: format!("{count} new notifications"),
                    meta,
                    ..Default::default()
                }
            }
            Kind::Notification(id) => match self.note(id) {
                Some(n) => Content {
                    title: n.title.clone(),
                    meta: if self.snapshot.preferences.notification_text && !n.body.is_empty() {
                        n.body.clone()
                    } else {
                        n.app.clone()
                    },
                    ..Default::default()
                },
                None => Content {
                    title: "Notification".into(),
                    meta: "This notification was closed".into(),
                    ..Default::default()
                },
            },
            Kind::Music => self.music_content(),
            Kind::Focus => self.focus_content(now),
            Kind::Calendar => self.calendar_content(now),
            Kind::Timer => self.timer_content(),
            Kind::Transfer => self.transfer_content(),
            Kind::Devices => self.devices_content(),
            Kind::Messages => self.messages_content(),
        };
        if let Some(problem) = &self.problem {
            content.meta.clone_from(problem);
        }
        content
    }
    fn music_content(&self) -> Content {
        let problem = self.snapshot.music_problem;
        match &self.snapshot.music {
            Some(m) => Content {
                title: if m.title.is_empty() {
                    "Music".into()
                } else {
                    m.title.clone()
                },
                // Sound is its own signal, so only the exception needs a word.
                cue: if !problem && !m.playing {
                    "Paused".into()
                } else {
                    String::new()
                },
                meta: if problem {
                    "Player unavailable".into()
                } else {
                    m.artist.clone()
                },
                progress: self.music_progress().map(|(p, n)| p as f32 / n as f32),
                bar_start: 0.,
            },
            None if problem => Content {
                title: "Music unavailable".into(),
                meta: "Player not responding".into(),
                ..Default::default()
            },
            None => Content {
                title: "Nothing playing".into(),
                meta: "Start a music app".into(),
                ..Default::default()
            },
        }
    }
    fn focus_content(&self, now: i64) -> Content {
        let f = &self.snapshot.focus;
        let ms = f
            .ends_at_ms
            .map_or(f.remaining_ms, |end| (end - now).max(0));
        let seconds = (ms + 999) / 1000;
        let clock = format!("{}:{:02}", seconds / 60, seconds % 60);
        let session = if f.label == "Focus" {
            "Focus session".to_string()
        } else {
            f.label.clone()
        };
        if f.done || f.ends_at_ms.is_some_and(|end| end <= now) {
            return Content {
                title: format!("{} complete", f.label),
                meta: if f.label == "Focus" {
                    "Ready for a break"
                } else {
                    "Ready to focus"
                }
                .into(),
                ..Default::default()
            };
        }
        match f.ends_at_ms.filter(|_| f.running) {
            Some(end) => Content {
                title: clock,
                cue: f.label.clone(),
                meta: format!("Ends {}", clock_time(end, self.format_24h)),
                progress: (f.remaining_ms > 0)
                    .then(|| 1. - (end - now) as f32 / f.remaining_ms as f32),
                bar_start: 0.,
            },
            None => Content {
                title: clock,
                cue: if f.ready { "Ready" } else { "Paused" }.into(),
                meta: session,
                progress: None,
                bar_start: 0.,
            },
        }
    }
    fn calendar_content(&self, now: i64) -> Content {
        let problem = self.snapshot.calendar_problem;
        match self
            .snapshot
            .calendar
            .as_ref()
            .filter(|c| c.ends_at_ms > now)
        {
            Some(c) => Content {
                title: c.title.clone(),
                cue: calendar_cue(c.starts_at_ms, now),
                meta: if problem {
                    "May be out of date".into()
                } else {
                    clock_range(c.starts_at_ms, c.ends_at_ms, self.format_24h)
                },
                progress: (c.starts_at_ms <= now && c.ends_at_ms > c.starts_at_ms).then(|| {
                    (now - c.starts_at_ms) as f32 / (c.ends_at_ms - c.starts_at_ms) as f32
                }),
                bar_start: 0.,
            },
            None if problem => Content {
                title: "Calendar unavailable".into(),
                meta: self
                    .snapshot
                    .calendar_reason
                    .clone()
                    .unwrap_or_else(|| "Could not refresh your calendar".into()),
                ..Default::default()
            },
            None => Content {
                title: "No upcoming meetings".into(),
                meta: "Timed events appear here".into(),
                ..Default::default()
            },
        }
    }
    /// The pin icon that puts a card's widget on the desktop, or shows it
    /// where it already is.
    fn pin_icon<'a>(
        &self,
        palette: Palette,
        tint: Color,
        reveal: f32,
        id: &'static str,
        pinned: bool,
        command: Command,
    ) -> Element<'a, Message> {
        let label = if pinned {
            "Show on desktop"
        } else {
            "Pin to desktop"
        };
        self.tip(
            palette,
            widget::button::icon(pin_glyph())
                .id(widget::Id::new(id))
                .name(label)
                .icon_size(16)
                .padding(12)
                .width(40)
                .height(44)
                .class(capsule_button(palette, tint, reveal, Role::Quiet))
                .on_press(Message::Control(command)),
            label,
            widget::tooltip::Position::Top,
        )
    }
    fn label_button<'a>(
        &self,
        palette: Palette,
        id: &'static str,
        label: &str,
        tint: Color,
        reveal: f32,
        role: Role,
        press: Option<Message>,
    ) -> Element<'a, Message> {
        let ink = if press.is_some() {
            reveal
        } else {
            0.32 * reveal
        };
        widget::button::custom(
            widget::container(self.text(
                label,
                13.,
                alpha(
                    if role == Role::Primary && press.is_some() {
                        palette.on_accent(tint)
                    } else {
                        palette.ink
                    },
                    ink,
                ),
            ))
                .height(Length::Fill)
                .align_y(cosmic::iced::Alignment::Center),
        )
        .id(id.into())
        .name(label.to_owned())
        .height(Length::Fixed(32.))
        .padding([0, 14])
        .class(capsule_button(palette, tint, reveal, role))
        .on_press_maybe(press)
        .into()
    }
    /// Recent notifications, with how many.
    fn recent_button<'a>(&self, palette: Palette, tint: Color, reveal: f32) -> Element<'a, Message> {
        self.tip(
            palette,
            widget::button::custom(
                widget::row([
                    widget::icon::from_name("document-open-recent-symbolic")
                        .symbolic(true)
                        .size(16)
                        .into(),
                    self.text(self.recent.len().to_string(), 12., alpha(palette.ink, reveal)),
                ])
                .spacing(6)
                .align_y(cosmic::iced::Alignment::Center),
            )
            .id("activity-recent-show".into())
            .name("Recent notifications")
            .height(36)
            .padding([0, 12])
            .class(capsule_button(palette, tint, reveal, Role::Quiet))
            .on_press(Message::ShowRecent),
            "Recent notifications",
            widget::tooltip::Position::Top,
        )
    }
    /// Label the common actions first. In a crowded card each still has
    /// a name for assistive technology and a tooltip.
    #[allow(clippy::too_many_arguments)]
    fn shortcut<'a>(
        &self,
        palette: Palette,
        tint: Color,
        reveal: f32,
        id: &'static str,
        icon: &'static str,
        name: &'static str,
        label: bool,
        active: bool,
        press: Message,
    ) -> Element<'a, Message> {
        let ink = if active {
            palette.on_accent(tint)
        } else {
            palette.ink
        };
        let glyph = match icon {
            "alarm-symbolic" => palette.accent(Kind::Timer),
            MOON if !active => palette.accent(Kind::Focus),
            _ => ink,
        };
        let mut content = widget::row([shelf::tinted(icon, 16, alpha(glyph, reveal))])
            .spacing(7)
            .align_y(cosmic::iced::Alignment::Center);
        if label {
            content = content.push(self.text(name, 13., alpha(ink, reveal)));
        }
        self.tip(
            palette,
            widget::button::custom(
                widget::container(content)
                    .height(Length::Fill)
                    .align_y(cosmic::iced::Alignment::Center),
            )
            .id(id.into())
            .name(name)
            .height(36)
            .padding(if label { [0, 12] } else { [0, 14] })
            .class(capsule_button(
                palette,
                tint,
                reveal,
                if active { Role::Primary } else { Role::Quiet },
            ))
            .on_press(press),
            if active {
                "Turn off Do Not Disturb"
            } else {
                name
            },
            widget::tooltip::Position::Top,
        )
    }
    /// The track's artwork as a disc, or the music glyph on a disc of its
    /// colour. It brings the player forward.
    fn artwork<'a>(
        &self,
        palette: Palette,
        tint: Color,
        reveal: f32,
        key: &str,
    ) -> Element<'a, Message> {
        let size = if self.in_player() { 86. } else { surface::ART };
        // The disc carries its own soft edge, so it is drawn unclipped.
        let content: Element<'a, Message> = match &self.art {
            Some((_, handle)) => widget::image(handle.clone())
                .width(size)
                .height(size)
                .content_fit(cosmic::iced::ContentFit::Fill)
                .opacity(reveal)
                .into(),
            None => {
                let fill = alpha(palette.deep(tint), reveal);
                widget::container(
                    widget::icon::from_name(Kind::Music.icon())
                        .symbolic(true)
                        .size(if self.in_player() { 34 } else { 18 })
                        .icon()
                        .class(cosmic::theme::Svg::custom(move |_| {
                            cosmic::iced::widget::svg::Style {
                                color: Some(alpha(tint, reveal)),
                            }
                        })),
                )
                .width(size)
                .height(size)
                .align_x(cosmic::iced::Alignment::Center)
                .align_y(cosmic::iced::Alignment::Center)
                .class(cosmic::theme::Container::custom(move |_| {
                    cosmic::widget::container::Style {
                        background: Some(fill.into()),
                        border: cosmic::iced::Border {
                            radius: (size / 2.).into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                }))
                .into()
            }
        };
        self.tip(
            palette,
            widget::button::custom(content)
                .id("activity-artwork".into())
                .width(size)
                .height(size)
                .padding(0)
                .class(capsule_button(palette, tint, reveal, Role::Identity))
                .on_press(Message::Control(Command::Raise { key: key.to_owned() })),
            "Show player",
            widget::tooltip::Position::Top,
        )
    }
    fn actions(&self, palette: Palette, tint: Color, reveal: f32) -> Element<'_, Message> {
        let now = self.now_ms;
        let mut row = widget::row([])
            .spacing(4)
            .align_y(cosmic::iced::Alignment::Center);
        if !self.live() {
            row = row.push(self.label_button(
                palette,
                "activity-settings",
                "Settings",
                tint,
                reveal,
                Role::Quiet,
                // After a failed start, Help says why it isn't running.
                Some(Message::Settings(if self.problem.is_some() {
                    HELP_PAGE
                } else {
                    "general"
                })),
            ));
            if self.commands.is_none() && !self.starting {
                row = row.push(self.label_button(
                    palette,
                    "activity-start",
                    if self.problem.is_some() {
                        "Try again"
                    } else {
                        "Start Halcyon"
                    },
                    tint,
                    reveal,
                    Role::Primary,
                    Some(Message::Start),
                ));
            }
            return row.into();
        }
        if let Some(cleared) = &self.cleared {
            if !cleared.done {
                row = row.push(self.label_button(
                    palette,
                    "activity-clear-undo",
                    "Undo",
                    tint,
                    reveal,
                    Role::Primary,
                    Some(Message::ClearUndo),
                ));
            }
            return row.into();
        }
        if !self.selected_source_matches() {
            return self.label_button(
                palette,
                "activity-ended",
                "Other activities",
                tint,
                reveal,
                Role::Quiet,
                Some(Message::Choose),
            );
        }
        match self.kind {
            Kind::Idle => {
                let recent = self.notes_shown() && self.has_recent();
                let shelf = self.shelf_enabled();
                let devices = self.devices_button(palette, tint, reveal);
                let space = self.card_width()
                    - 32.
                    - if shelf {
                        48. + self.shelf_trailing_width()
                    } else {
                        0.
                    }
                    - if recent { 70. } else { 0. }
                    - if devices.is_some() { 58. } else { 0. };
                row = row.spacing(7).push(self.shortcut(
                    palette,
                    tint,
                    reveal,
                    "activity-timer",
                    "alarm-symbolic",
                    "Timer",
                    space >= 186.,
                    false,
                    Message::Live(live::Msg::TimerPicker),
                ));
                if shelf {
                    row = row.push(self.shelf_button(palette, tint, reveal, space >= 230.));
                }
                if recent {
                    row = row.push(self.recent_button(palette, tint, reveal));
                }
                row = row.push_maybe(devices).push(self.shortcut(
                    palette,
                    tint,
                    reveal,
                    "activity-dnd",
                    MOON,
                    "Do Not Disturb",
                    space >= 338.,
                    self.snapshot.dnd,
                    Message::Dnd(!self.snapshot.dnd),
                ));
                return row
                    .push(self.shortcut(
                        palette,
                        tint,
                        reveal,
                        "activity-preferences",
                        "preferences-system-symbolic",
                        "Settings",
                        (292. ..338.).contains(&space) || space >= 400.,
                        false,
                        Message::Settings(SETTINGS_PAGE),
                    ))
                    .into();
            }
            Kind::System(system::Source::Bluetooth) | Kind::Devices if !self.devices.card => {
                let settings = self.kind != Kind::Devices
                    || self
                        .devices
                        .banner
                        .as_ref()
                        .is_some_and(|b| b.device.id.starts_with("bt:"));
                return self.devices_actions(palette, tint, reveal, settings);
            }
            Kind::Messages => {
                return self.label_button(
                    palette,
                    "activity-messages-open",
                    "Open messages",
                    tint,
                    reveal,
                    Role::Primary,
                    Some(Message::Control(Command::OpenMessages)),
                );
            }
            // The open device list is the live view, with its own buttons.
            Kind::Devices => {}
            Kind::System(source) => {
                return self.label_button(
                    palette,
                    "activity-system-settings",
                    match source {
                        system::Source::Updates => "Open updater",
                        system::Source::Power => "Power settings",
                        system::Source::Network => "Network settings",
                        system::Source::Bluetooth => "Bluetooth settings",
                        system::Source::Audio | system::Source::Microphone => "Sound settings",
                        // No camera page in COSMIC: the island's own switch.
                        system::Source::Camera => "Activity settings",
                    },
                    tint,
                    reveal,
                    // A settings link, not an action on the activity itself.
                    Role::Quiet,
                    Some(if source == system::Source::Camera {
                        Message::Settings(SETTINGS_PAGE)
                    } else {
                        Message::SystemSettings(source)
                    }),
                );
            }
            Kind::Notification(_) if self.summary().is_some() => {
                row = row.push(self.label_button(
                    palette,
                    "activity-note-all",
                    "Show all",
                    tint,
                    reveal,
                    Role::Primary,
                    Some(Message::ShowNotes),
                ));
                row = row.push(self.label_button(
                    palette,
                    "activity-note-clear",
                    "Clear all",
                    tint,
                    reveal,
                    Role::Quiet,
                    Some(Message::NotesClear),
                ));
            }
            Kind::Notification(id) => {
                let Some(note) = self.note(id) else {
                    return self.label_button(
                        palette,
                        "activity-ended",
                        "Other activities",
                        tint,
                        reveal,
                        Role::Quiet,
                        Some(Message::Choose),
                    );
                };
                // The card's width decides how many of the app's own buttons
                // fit beside Dismiss; Clear all comes last.
                let mut room = if self.frame().attached {
                    self.card_width() - 24.
                } else {
                    self.card_width() - 32.
                };
                let width = |label: &str| label.chars().count() as f32 * 7.5 + 32.;
                room -= width("Dismiss") + 40.;
                row = row.push(self.label_button(
                    palette,
                    "activity-note-dismiss",
                    "Dismiss",
                    tint,
                    reveal,
                    Role::Quiet,
                    Some(Message::NoteDismiss(id)),
                ));
                // Keep the optional app actions in their own row. Their
                // appearance must never move Clear all into a text button's
                // widget state when a replacement notification arrives.
                let mut actions = widget::row([]).spacing(4);
                for (index, (key, label)) in note.actions.iter().take(2).enumerate() {
                    if width(label) > room {
                        break;
                    }
                    room -= width(label);
                    actions = actions.push(self.label_button(
                        palette,
                        ["activity-note-action-0", "activity-note-action-1"][index],
                        label,
                        tint,
                        reveal,
                        if index == 0 { Role::Primary } else { Role::Quiet },
                        Some(Message::NoteAction(id, key.clone())),
                    ));
                }
                row = row.push(actions);
                // The app's rules stay in reach from the keyboard.
                if self.notes.len() > 1 && width("Clear all") <= room {
                    row = row.push(self.label_button(
                        palette,
                        "activity-note-clear",
                        "Clear all",
                        tint,
                        reveal,
                        Role::Quiet,
                        Some(Message::NotesClear),
                    ));
                }
                row = row.push(self.tip(
                    palette,
                    widget::button::icon(widget::icon::from_name("view-more-symbolic").symbolic(true))
                        .id("activity-note-more".into())
                        .icon_size(16)
                        .padding(8)
                        .width(32)
                        .height(32)
                        .class(capsule_button(palette, tint, reveal, Role::Ghost))
                        .on_press(Message::NoteMenu(id)),
                    "More",
                    widget::tooltip::Position::Top,
                ));
            }
            Kind::Music => match &self.snapshot.music {
                Some(m) => {
                    let transport = |name: &'static str,
                                     label: &'static str,
                                     allowed: bool,
                                     role: Role,
                                     command: Command| {
                        let mut button =
                            widget::button::icon(widget::icon::from_name(name).symbolic(true))
                                // Native icon buttons align their content to the left.
                                // Equal insets center the 16px glyph in its 44px target.
                                .icon_size(16)
                                .padding(14)
                                .width(44)
                                .height(44)
                                .name(label)
                                .id(cosmic::widget::Id::new(format!(
                                    "activity-{}",
                                    label.to_lowercase()
                                )))
                                .class(capsule_button(palette, tint, reveal, role));
                        if allowed && !self.snapshot.music_problem {
                            button = button.on_press(Message::Control(command));
                        }
                        self.tip(palette, button, label, widget::tooltip::Position::Top)
                    };
                    let key = || m.key.clone();
                    let pin = self.pin_icon(
                        palette,
                        tint,
                        reveal,
                        "activity-pin-music",
                        self.snapshot.music_pinned,
                        Command::PinMusic,
                    );
                    row = row
                        .width(Length::Fill)
                        .spacing(0)
                        .push(pin)
                        .push_maybe(self.player_button(palette, tint, reveal))
                        .push(widget::Space::new().width(Length::Fill))
                        .push(transport(
                            "media-skip-backward-symbolic",
                            "Previous",
                            m.previous,
                            Role::Ghost,
                            Command::Previous { key: key() },
                        ))
                        .push(if m.playing {
                            transport(
                                "media-playback-pause-symbolic",
                                "Pause",
                                m.pause,
                                Role::Transport,
                                Command::Pause { key: key() },
                            )
                        } else {
                            transport(
                                "media-playback-start-symbolic",
                                "Play",
                                m.play,
                                Role::Transport,
                                Command::Play { key: key() },
                            )
                        })
                        .push(transport(
                            "media-skip-forward-symbolic",
                            "Next",
                            m.next,
                            Role::Ghost,
                            Command::Next { key: key() },
                        ))
                        .push(widget::Space::new().width(Length::Fill))
                        .push_maybe(self.show_player_button().then(|| widget::Space::new().width(40.)))
                        .push(self.outputs_button(palette, tint, reveal));
                }
                None => {
                    row = row.push(self.label_button(
                        palette,
                        "activity-music-settings",
                        "Music settings",
                        tint,
                        reveal,
                        Role::Quiet,
                        Some(Message::Settings("music")),
                    ));
                }
            },
            Kind::Focus => {
                let f = &self.snapshot.focus;
                let elapsed = f.running && f.ends_at_ms.is_some_and(|end| end <= now);
                let label = if f.done || elapsed {
                    if f.label == "Focus" {
                        "Start break"
                    } else {
                        "Start focus"
                    }
                } else if f.running {
                    "Pause"
                } else if f.ready {
                    "Start"
                } else {
                    "Resume"
                };
                row = row
                    .push(self.pin_icon(
                        palette,
                        tint,
                        reveal,
                        "activity-pin-focus",
                        self.snapshot.focus_pinned,
                        Command::PinFocus,
                    ))
                    .push(self.label_button(
                        palette,
                        "activity-focus-action",
                        label,
                        tint,
                        reveal,
                        Role::Primary,
                        (!elapsed).then(|| Message::Control(Command::Focus { key: f.key.clone() })),
                    ));
            }
            Kind::Timer => return self.timer_actions(palette, tint, reveal),
            Kind::Transfer => return self.transfer_actions(palette, tint, reveal),
            Kind::Calendar => {
                // Only an upcoming event can be dismissed or joined.
                let event = self
                    .snapshot
                    .calendar
                    .as_ref()
                    .filter(|c| c.ends_at_ms > now);
                let join = event.and_then(|c| c.join.clone());
                let event = event.is_some();
                if !event && self.snapshot.calendar_problem {
                    row = row.push(self.label_button(
                        palette,
                        "activity-calendar-retry",
                        "Try again",
                        tint,
                        reveal,
                        Role::Primary,
                        Some(Message::Control(Command::RefreshCalendar)),
                    ));
                }
                if event {
                    // Dismiss is the stronger choice unless there is a meeting to join.
                    row = row.push(self.label_button(
                        palette,
                        "activity-dismiss-calendar",
                        "Dismiss",
                        tint,
                        reveal,
                        Role::Quiet,
                        Some(Message::Dismiss),
                    ));
                }
                if let Some(c) = self.meeting_choice(now) {
                    row = row.push(self.label_button(
                        palette, "activity-meeting",
                        if self.snapshot.ongoing.as_ref().is_some_and(|e| e.key == c.key) { "Ongoing" } else { "Meeting" },
                        tint, reveal, Role::Quiet,
                        Some(Message::Live(live::Msg::Meeting(live::meeting::Action::Open(c.key.clone())))),
                    ));
                }
                row = row.push(self.pin_icon(
                    palette,
                    tint,
                    reveal,
                    "activity-pin-calendar",
                    self.snapshot.calendar_pinned,
                    Command::PinCalendar,
                ));
                row = row.push(match join {
                    Some(url) => self.label_button(
                        palette,
                        "activity-open-calendar",
                        "Join",
                        tint,
                        reveal,
                        Role::Primary,
                        Some(Message::Join(url)),
                    ),
                    None => self.label_button(
                        palette,
                        "activity-open-calendar",
                        "Calendar settings",
                        tint,
                        reveal,
                        Role::Quiet,
                        Some(Message::Settings("calendar")),
                    ),
                });
            }
        }
        row.into()
    }
    fn frame(&self) -> host::Frame {
        if self.supported {
            self.panel_frame
        } else {
            host::Frame::default()
        }
    }
    /// Resolve the card once for each view. Resizing uses the same geometry
    /// as painting, including the shorter controls inside a taller surface.
    fn card_layout(&self, popup: bool, palette: Palette, progress: Option<f32>) -> CardLayout {
        let live = self.live();
        let listing = live && self.listing();
        let shelf = popup && live && !self.chooser && !listing && self.shelf_shown();
        let panel = popup && live && self.live_panel() && !shelf;
        let note = live
            && !self.chooser
            && !listing
            && !shelf
            && matches!(self.kind, Kind::Notification(_));
        // The artwork beside the title changes the height of a compact track.
        let art = popup
            && live
            && !shelf
            && !self.chooser
            && !listing
            && !panel
            && self.kind == Kind::Music
            && self.snapshot.music.is_some();
        let position = (self.kind == Kind::Music)
            .then(|| self.music_progress())
            .flatten();
        let tight = shelf
            || (position.is_none() && progress.is_none() && !note && self.kind != Kind::Transfer);
        let extra = if popup { self.popup_extra } else { 0. };
        let outline = surface::Outline {
            chooser: self.chooser || listing || panel || shelf,
            card_header: popup && self.card_header(),
            card_extra: if self.chooser {
                self.chooser_extra().min(extra)
            } else if listing {
                self.list_card_extra(extra)
            } else if panel {
                self.live_extra().clamp(0., extra)
            } else if shelf {
                self.shelf_extra().clamp(0., extra)
            } else {
                extra
            },
            joined: palette.joins(
                Palette::new(&self.core.applet, preferences::IslandStyle::Theme).surface,
            ),
            art,
            tight,
        };
        CardLayout { outline, listing, shelf, panel, note, position }
    }
    fn outline_bottom(&self) -> f32 {
        self.card_layout(true, self.palette(), self.content().progress)
            .outline
            .bottom(self.frame())
    }
    fn capsule(&self, popup: bool) -> Element<'_, Message> {
        self.capsule_view(popup, false)
    }
    fn capsule_view(&self, popup: bool, embedded: bool) -> Element<'_, Message> {
        self.card_surface(popup, embedded).into()
    }
    fn card_surface(&self, popup: bool, embedded: bool) -> surface::Surface<'_> {
        let palette = self.palette();
        let p = if popup {
            self.motion.value.clamp(0., 1.)
        } else {
            0.
        };
        let width = if embedded { 380. } else { self.card_width() };
        let live = self.live();
        let content = self.content();
        let CardLayout { outline, listing, shelf, panel, note, position } =
            self.card_layout(popup, palette, content.progress);
        let art = outline.art;
        let card_header = outline.card_header;
        let chooser_title = self.chooser && (popup || !self.card_header());
        let recent_only = listing && self.notes.is_empty();
        let shelf_title = shelf && p >= 0.5;
        let shelf_count = (live && p < 0.5 && !self.chooser && self.kind == Kind::Idle)
            .then(|| self.shelf_trailing(palette))
            .flatten();
        let shelf_pill = shelf_count.is_some();
        let (icon, accent) = if shelf || shelf_pill {
            (shelf::ICON, self.shelf_accent(palette))
        } else if recent_only {
            (
                Kind::Notification(0).icon(),
                palette.accent(Kind::Notification(0)),
            )
        } else if live {
            (
                if chooser_title {
                    "view-list-symbolic"
                } else if self.urgent() == Some(system::Source::Power) {
                    "battery-level-10-symbolic"
                } else {
                    self.kind.icon()
                },
                if self.urgent().is_some()
                    || matches!(self.kind, Kind::Notification(id) if self.note(id).is_some_and(|n| n.urgent))
                {
                    palette.warning()
                } else {
                    self.live_accent(palette)
                        .unwrap_or_else(|| palette.accent(self.kind))
                },
            )
        } else {
            ("system-shutdown-symbolic", palette.quiet)
        };
        // Everything beyond the title fades in within the growing outline.
        let reveal = ((p - 0.5) / 0.4).clamp(0., 1.);
        let meta_reveal = ((p - 0.45) / 0.4).clamp(0., 1.);
        // The bottom row waits until the outline has nearly reached it.

        let Content {
            mut title,
            mut cue,
            mut meta,
            progress,
            bar_start,
        } = content;
        // Open, a meeting name gets the whole first line; when moves under it.
        if self.kind == Kind::Calendar && p >= 0.5 && !cue.is_empty() && !self.chooser {
            meta = format!("{cue} · {meta}");
            cue.clear();
        }
        if !popup && self.ui.view == live::View::Jobs && !self.chooser {
            title = "Live activities".into();
            cue.clear();
        }
        let summary = self.summary().is_some();
        if let Some(heading) = self.live_heading(p).filter(|_| !shelf) {
            title = heading;
            cue.clear();
        }
        if popup
            && live
            && self.kind == Kind::Idle
            && p >= 0.5
            && !panel
            && !self.chooser
            && !listing
            && self.cleared.is_none()
            && !shelf
        {
            title = "Quick actions".into();
            if self.shelf_enabled() && self.eligible_kinds().is_empty() {
                meta = "Drag files or folders here to add them to Shelf".into();
            }
        }
        if shelf_pill {
            title = "Shelf".into();
        }
        if shelf_title {
            title = self.shelf_heading();
            cue.clear();
        }
        // Open on the list, the title line names it.
        let heading = listing && p >= 0.5;
        // On an island, Clear all sits beside Collapse while notifications
        // are listed.
        let clear =
            heading && self.menu.is_none() && !self.notes.is_empty() && self.clear_on_title();
        let tools = HEADER_BUTTON_ROOM * if clear { 2. } else { 1. };
        if heading {
            title = match (&self.menu, self.notes.len()) {
                (Some(target), _) => target.app.clone(),
                (None, 0) => "Recent".into(),
                (None, 1) => "1 notification".into(),
                (None, count) => format!("{count} notifications"),
            };
        }
        // Resting, two or more from one app read as that app and a count.
        if live && p < 0.5 && !self.chooser && !shelf && self.summary().is_none()
            && let Kind::Notification(id) = self.kind
            && let Some(n) = self.note(id).filter(|n| !n.urgent)
        {
            let count = self.group_ids(n.app_key()).len();
            if count > 1 {
                title = format!("{} · {count}", n.app);
            }
        }
        // A notification in front stands for the others as a count; behind
        // another activity, the newest one stands for them all as its icon.
        let leads = !self.chooser && matches!(self.kind, Kind::Notification(_));
        let mut more_notes = 0;
        let mut others: Vec<Kind> = Vec::new();
        for kind in self.presented_kinds() {
            if kind == self.kind
                // A camera or microphone on is its dot beside the title, not an icon.
                || (live && matches!(kind, Kind::System(source) if source.privacy()))
            {
                continue;
            }
            if kind == Kind::Transfer
                && matches!(self.kind, Kind::Notification(id)
                if self.ui.jobs.for_note(id).is_some() && self.ui.jobs.iter().len() == 1)
            {
                continue;
            }
            if matches!(kind, Kind::Notification(_)) {
                if leads {
                    // A summary or the list already stands for them.
                    if !summary && !heading {
                        more_notes += 1;
                    }
                    continue;
                }
                if others.iter().any(|k| matches!(k, Kind::Notification(_))) {
                    continue;
                }
            }
            others.push(kind);
        }
        let count_badge = usize::from(!self.chooser && more_notes > 0);
        // Up to three places in all; beyond that the last place says how
        // many more and opens the chooser.
        let places = OVERVIEW - count_badge;
        let (shown, more) = if others.len() > places {
            (&others[..places - 1], others.len() - (places - 1))
        } else {
            (&others[..], 0)
        };
        let others_width = if self.chooser {
            0.
        } else {
            overview_width(shown.len(), count_badge + usize::from(more > 0))
        };
        // A single badge keeps the resting title centred; a row of icons
        // takes the title's balancing space instead.
        let balance = if others_width <= BADGE_WIDTH { others_width } else { 0. };
        let others = if self.chooser { 0 } else { others.len() + count_badge };
        // The cue says when or how far along, so it keeps its full width and
        // the title gives way. This mirrors the title slot in `surface`.
        let compact = COMPACT_WIDTH.min(self.slot_width());
        // A narrow Standard slot puts the full header inside the attached card.
        let attached = self.frame().attached;
        let slot = if attached && !card_header {
            compact - 24.
        } else {
            compact + (width - compact) * p - 2. * (12. + 2. * p)
        } - (32. + tools) * p
            - balance * (1. - p)
            - others_width
            - if others > 0 { 8. } else { 0. };
        // A lens or microphone on shows as a dot, unless it is the card.
        let privacy: Vec<&system::Activity> = [system::Source::Camera, system::Source::Microphone]
            .into_iter()
            .filter(|source| live && self.kind != Kind::System(*source))
            .filter_map(|source| self.system_activity(source))
            .collect();
        let cue_width = if self.chooser || cue.is_empty() {
            0.
        } else {
            cue.chars().count() as f32 * 7. + 12.
        };
        let dnd = live && self.snapshot.dnd;
        let room = slot
            - if shelf_count.is_some() { self.shelf_trailing_width() } else { 0. }
            - 24.
            - privacy.len() as f32 * (DOT + 2. * DOT_REACH)
            - if privacy.is_empty() { 0. } else { 8. }
            - if dnd { 22. } else { 0. };
        // A resting capsule keeps a readable title; the cue waits for the popup.
        // On a Standard bar the title line never widens, so an open card
        // carries the cue in its details instead.
        let tight = room - cue_width < 72.;
        if attached && tight && p >= 0.5 && !cue.is_empty() && !self.chooser {
            meta = format!("{cue} · {meta}");
        }
        let cue = if tight && (p < 0.5 || attached) {
            String::new()
        } else {
            cue
        };
        let art_glyph = art && !attached && p >= 0.5;
        let title_width = (room
            - if cue.is_empty() { 0. } else { cue_width }
            - if art_glyph { (surface::ART - 14.) * reveal } else { 0. }
            - if live { self.devices_trailing_room() } else { 0. }
            - if live && !shelf && p < 0.5 { self.transfer_trailing_room() } else { 0. })
        .max(40.);
        let live_glyph = (live && !self.chooser && !heading && !shelf)
            .then(|| self.live_glyph(palette, accent))
            .flatten();
        let glyph = if art_glyph {
            widget::Space::new()
                .width(16. + (surface::ART - 14.) * reveal)
                .into()
        } else if let Some(glyph) = live_glyph {
            glyph
        } else if shelf || shelf_pill {
            shelf::tinted(icon, 16, accent)
        } else if live
            && !self.chooser
            && !heading
            && self.summary().is_none()
            && matches!(self.kind, Kind::Notification(_))
        {
            self.kind_icon(self.kind, 16)
        } else {
            widget::icon::from_name(icon).symbolic(true).size(16).into()
        };
        let header = (art && attached).then(|| {
            let song = title.clone();
            if card_header {
                title = if self.snapshot.music.as_ref().is_some_and(|m| m.playing) {
                    "Now playing".into()
                } else {
                    "Paused".into()
                };
            }
            song
        });
        // A counting timer keeps its figures still.
        let title_text: Element<'_, Message> =
            match (live && !shelf_title)
                .then(|| self.live_title(palette, p))
                .flatten()
            {
                Some(clock) => clock,
                None => widget::text(if chooser_title {
                    "Activities".to_owned()
                } else {
                    title
                })
                .size(14.)
                .font(cosmic::font::semibold())
                .wrapping(cosmic::iced::advanced::text::Wrapping::None)
                .ellipsize(cosmic::iced::advanced::text::Ellipsize::End(
                    cosmic::iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                ))
                .class(cosmic::theme::Text::Color(palette.ink))
                .into(),
            };
        let mut identity = widget::row([])
            .push(glyph)
            .push(
                widget::container(title_text)
                    .width(Length::Shrink)
                    .max_width(title_width),
            )
            .spacing(8)
            .align_y(cosmic::iced::Alignment::Center);
        // The dots sit together, closer than the title's spacing.
        let mut dots = widget::row([]).align_y(cosmic::iced::Alignment::Center);
        let any_dot = !privacy.is_empty();
        for activity in privacy {
            let camera = activity.source == system::Source::Camera;
            let muted = activity.title.ends_with("muted");
            let color = alpha(
                palette.readable(if camera { accent::CAMERA } else { accent::MICROPHONE }),
                if muted { 0.45 } else { 1. },
            );
            let label = if activity.detail.is_empty() {
                activity.title.clone()
            } else {
                format!("{} · {}", activity.title, activity.detail)
            };
            let dot = widget::container(widget::Space::new().width(DOT).height(DOT))
                    .id(cosmic::widget::Id::new(if camera {
                        "activity-privacy-camera"
                    } else {
                        "activity-privacy-microphone"
                    }))
                    .class(cosmic::theme::Container::custom(move |_| {
                        cosmic::widget::container::Style {
                            background: Some(color.into()),
                            border: cosmic::iced::Border {
                                radius: (DOT / 2.).into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }
                    }));
            // The dot is also the way to that activity's card.
            let source = activity.source;
            dots = dots.push(self.tip(
                palette,
                widget::button::custom(dot)
                    .id(cosmic::widget::Id::new(if camera {
                        "activity-privacy-camera-open"
                    } else {
                        "activity-privacy-microphone-open"
                    }))
                    .padding([7., DOT_REACH])
                    .class(capsule_button(palette, palette.ink, 1., Role::Ghost))
                    .on_press(Message::Select(Kind::System(source))),
                &label,
                widget::tooltip::Position::Bottom,
            ));
        }
        if any_dot {
            identity = identity.push(dots);
        }
        if dnd {
            identity = identity.push(self.tip(
                palette,
                widget::container(widget::icon::from_name(MOON).symbolic(true).size(14))
                    .id(cosmic::widget::Id::new("activity-dnd-on")),
                "Do Not Disturb is on",
                widget::tooltip::Position::Bottom,
            ));
        }
        if !self.chooser && !cue.is_empty() {
            identity = identity.push(
                widget::text(cue.clone())
                    .size(12.)
                    .wrapping(cosmic::iced::advanced::text::Wrapping::None)
                    .class(cosmic::theme::Text::Color(accent)),
            );
        }
        if let Some(ring) = (live && !shelf && (self.kind != Kind::Transfer || p < 0.5))
            .then(|| self.live_trailing(palette, accent))
            .flatten()
        {
            identity = identity.push(ring);
        }
        if let Some(count) = shelf_count {
            identity = identity.push(count);
        }
        // Keep the full hit target while moving the measured identity smoothly
        // from the capsule centre to the expanded reading edge.
        let leading = ((1. - p) * 1000.).round() as u16;
        // On a wide card the title must travel further. Bias the free
        // space to the trailing edge early, before the controls appear.
        let trailing = ((1. + 2. * p + 1.4 * p * p) * 1000.).round() as u16;
        let title_press = match self.kind {
            // Open on the shelf, the title goes back to the card.
            _ if shelf && p > 0.9 => Message::Shelf(shelf::Msg::Back),
            // Open, the notification itself is the target, as in a popup.
            Kind::Notification(_) if live && p > 0.9 && self.summary().is_some() => {
                Message::ShowNotes
            }
            Kind::Notification(id)
                if live
                    && !self.chooser
                    && !listing
                    && p > 0.9
                    && self.note(id).is_some_and(|n| n.default) =>
            {
                Message::NoteAction(id, "default".into())
            }
            // Open on the picker or the outputs, the title goes back.
            _ if live && p > 0.9 && self.ui.view != live::View::Card => {
                Message::Live(live::Msg::Back)
            }
            _ => Message::Hold,
        };
        let title_action = match &title_press {
            Message::Shelf(_) | Message::Live(_) => "Back to activity",
            Message::ShowNotes => "Show notifications",
            Message::NoteAction(..) => "Open notification",
            _ if self.held => "Collapse island",
            _ if popup => "Keep island open",
            _ => "Open island",
        };
        let title = widget::button::custom(
            widget::row([
                widget::Space::new()
                    .width(if leading == 0 {
                        Length::Fixed(0.)
                    } else {
                        Length::FillPortion(leading)
                    })
                    .into(),
                identity.into(),
                widget::Space::new()
                    .width(Length::FillPortion(trailing))
                    .into(),
            ])
            .width(Length::Fill)
            .align_y(cosmic::iced::Alignment::Center),
        )
        .id("activity-title".into())
        .name(title_action)
        .padding([4, 0])
        .width(Length::Fill)
        .height(28)
        .class(capsule_button(palette, accent, 1., Role::Identity))
        .on_press(title_press);
        // Round glyphs on the title line: Collapse, and the list's Clear
        // all, the same ✕ a row dismisses with.
        let round = |icon: &'static str, id: &'static str, press: Message, tip: &'static str| {
            self.tip(
                palette,
                widget::button::icon(widget::icon::from_name(icon).symbolic(true))
                    .id(id.into())
                    .name(tip)
                    .icon_size(16)
                    .padding(6)
                    .width(28)
                    .height(28)
                    .class(capsule_button(palette, accent, reveal, Role::Ghost))
                    .on_press(press),
                tip,
                widget::tooltip::Position::Bottom,
            )
        };
        let collapse = round(
            "go-up-symbolic",
            "activity-collapse",
            Message::Close,
            "Collapse island",
        );
        let home = if live && !self.chooser && self.ui.view == live::View::Jobs {
            round(
                "go-previous-symbolic",
                "activity-home",
                Message::Live(live::Msg::Back),
                "Back to activity",
            )
        } else if live {
            round(
                if self.chooser { "go-previous-symbolic" } else { "view-list-symbolic" },
                "activity-home",
                Message::Choose,
                if self.chooser { "Back to activity" } else { "All activities" },
            )
        } else {
            widget::Space::new().width(28).into()
        };
        let mut buttons = widget::row([home]).spacing(2);
        if clear {
            buttons = buttons.push(round(
                "window-close-symbolic", "activity-note-clear", Message::NotesClear, "Clear all",
            ));
        }
        let pin = widget::row([buttons.into(), collapse]).spacing(2).into();
        let meta = if note {
            // A notification's message may take a second line. Clipped, not
            // ellipsized: wrapped ellipsis keeps a space at the line start.
            widget::container(
                widget::text(meta)
                    .size(12.)
                    .line_height(cosmic::iced::widget::text::LineHeight::Absolute(16.into()))
                    .wrapping(cosmic::iced::advanced::text::Wrapping::Word)
                    .class(cosmic::theme::Text::Color(alpha(palette.quiet, meta_reveal))),
            )
            .height(32)
            .clip(true)
            .into()
        } else if live && !self.chooser && matches!(self.kind, Kind::Calendar | Kind::Focus) {
            // Times in equal cells, so a counting cue never shifts.
            live::tabular_text(&meta, 12., alpha(palette.quiet, meta_reveal))
        } else {
            self.text(meta, 12., alpha(palette.quiet, meta_reveal))
        };
        let meta = match header {
            Some(header) => widget::column([
                widget::text(header)
                    .size(14.)
                    .font(cosmic::font::semibold())
                    .wrapping(cosmic::iced::advanced::text::Wrapping::None)
                    .ellipsize(cosmic::iced::advanced::text::Ellipsize::End(
                        cosmic::iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                    ))
                    .class(cosmic::theme::Text::Color(alpha(palette.ink, meta_reveal)))
                    .into(),
                meta,
            ])
            .spacing(1)
            .into(),
            None => meta,
        };
        let badge = |content: Element<'static, Message>, id: &str, width: f32, press: Message| {
            widget::button::custom(
                widget::container(content)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(cosmic::iced::Alignment::Center)
                    .align_y(cosmic::iced::Alignment::Center),
            )
            .id(cosmic::widget::Id::new(id.to_owned()))
            .width(width)
            .height(20)
            .padding(0)
            .class(capsule_button(palette, accent, 1., Role::Badge))
            .on_press(press)
        };
        let activities: Element<'_, Message> = if others == 0 {
            widget::Space::new().into()
        } else {
            let mut row = widget::row([]).spacing(OVERVIEW_GAP);
            if count_badge > 0 {
                let label = match more_notes {
                    1 => "1 more notification".to_owned(),
                    count => format!("{count} more notifications"),
                };
                row = row.push(self.tip(
                    palette,
                    badge(
                        self.text(
                            format!("+{more_notes}"),
                            11.,
                            palette.accent(Kind::Notification(0)),
                        ),
                        "activity-note-count",
                        BADGE_WIDTH,
                        Message::ShowNotes,
                    ),
                    &label,
                    widget::tooltip::Position::Bottom,
                ));
            }
            for kind in shown {
                let label = match kind {
                    Kind::Notification(id) => self
                        .note(*id)
                        .map(|n| n.app.clone())
                        .filter(|app| !app.is_empty())
                        .unwrap_or_else(|| "Notification".into()),
                    kind => kind.label().into(),
                };
                // Behind another activity, the newest notification opens the
                // list when there are more.
                let press = if matches!(kind, Kind::Notification(_)) && self.notes.len() > 1 {
                    Message::ShowNotes
                } else {
                    Message::Select(*kind)
                };
                row = row.push(self.tip(
                    palette,
                    badge(
                        self.badge_icon(*kind, palette, 14),
                        &format!("activity-other-{}", kind.id()),
                        ICON_BADGE,
                        press,
                    ),
                    &label,
                    widget::tooltip::Position::Bottom,
                ));
            }
            if more > 0 {
                row = row.push(self.tip(
                    palette,
                    badge(
                        self.text(format!("+{more}"), 11., palette.ink),
                        "activity-others",
                        BADGE_WIDTH,
                        Message::Choose,
                    ),
                    "All activities",
                    widget::tooltip::Position::Bottom,
                ));
            }
            row.into()
        };
        let scrubber = (live && !panel)
            .then(|| self.scrubber(palette, accent, reveal))
            .flatten();
        let seeking = scrubber.is_some();
        let times = if let Some(scrubber) = scrubber {
            scrubber
        } else {
            position
                .map(|(at, total)| {
                    let clock = |ms: i64| format!("{}:{:02}", ms / 60_000, ms / 1000 % 60);
                    widget::row([
                        self.text(clock(at), 10., alpha(palette.quiet, reveal)),
                        widget::Space::new().width(Length::Fill).into(),
                        self.text(clock(total), 10., alpha(palette.quiet, reveal)),
                    ])
                    .into()
                })
                .unwrap_or_else(|| widget::Space::new().into())
        };
        let extra = if popup { self.popup_extra } else { 0. };
        let resize = self.resize.as_ref().filter(|_| popup);
        let height_delta = resize.map_or(0., |size| size.height.value - size.height.target());
        surface::Surface {
            embedded,
            palette,
            frame: self.frame(),
            slot_width: self.slot_width(),
            width,
            window_height: self.surface_height(),
            height_delta,
            handoff: None,
            peek: popup && !self.held && self.motion.target() > 0.,
            outline,
            tools,
            others_width: if others > 0 { others_width } else { 0. },
            balance: if others > 0 { balance } else { 0. },
            wrap_meta: note,
            // Hand the title to the popup after its first frame. Restore it at
            // the exact resting frame before destroying the closing popup.
            show_content: popup || self.popup.is_none() || self.motion.value == 0. || self.card_header(),
            children: vec![
                title.into(),
                pin,
                meta,
                if !popup || p <= surface::CONTENT_FROM {
                    widget::Space::new().into()
                } else if self.chooser {
                    self.chooser_view(palette, accent, reveal)
                } else if listing {
                    self.list_view(palette, accent, reveal)
                } else if panel {
                    self.live_view(palette, accent, reveal)
                } else if shelf {
                    self.shelf_view(palette, reveal)
                } else {
                    self.actions(
                        palette,
                        if live {
                            accent
                        } else {
                            palette.soft_ink()
                        },
                        reveal,
                    )
                },
                activities,
                times,
                match self.snapshot.music.as_ref().filter(|_| art) {
                    Some(m) => self.artwork(palette, accent, reveal, &m.key),
                    None => widget::Space::new().into(),
                },
                if popup && p > surface::CONTENT_FROM && !panel && extra >= overview::ROW {
                    self.secondary_view(palette, reveal, extra)
                } else {
                    widget::Space::new().into()
                },
            ],
            progress: p,
            popup,
            animate: popup && (self.motion.active() || resize.is_some_and(|s| s.height.active())),
            waiting: !popup && self.hover_deadline.is_some(),
            // The scrubber is the music's progress line.
            bar: progress
                .filter(|_| !seeking)
                .map(|fraction| (bar_start, fraction, accent)),
        }
    }
}
