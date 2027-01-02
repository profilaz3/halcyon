//! Staged setup: welcome, look, widgets, review, completion.
//! Choices stay in the wizard until one guarded Apply; leaving can retain or
//! forget the draft without changing the desktop.
pub mod follow_up;
pub mod service;
pub mod widgets;
use crate::desktop::DesktopStore;
use crate::desktop::panels::{AutoHide, MAX_RADIUS, PanelDraft, PanelKind};
use crate::desktop::profiles::{self, Profile};
use crate::desktop::store::LatestChange;
use crate::displays::Registry;
use crate::drawer::Widget;
use crate::layout_state::Snapshot;
use dock_islands_core::Placement;
use serde_json::json;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Welcome,
    Look,
    /// Optional dock and panel editor, also resumable from older setups.
    Bars,
    Widgets,
    /// The order view of the widgets step.
    Arrange,
    /// Older saved progress and the city shortcut on Review. Both open Widgets.
    Weather,
    /// Review: every choice, then Apply and finish.
    Ready,
    /// The ending: what was applied, Undo, and what comes next.
    Done,
}

impl Step {
    /// The welcome screen, three decisions and the ending.
    pub const ALL: [Self; 5] = [
        Self::Welcome,
        Self::Look,
        Self::Widgets,
        Self::Ready,
        Self::Done,
    ];
    pub const COUNT: usize = Self::ALL.len() - 2;
    fn widget_tab(self) -> bool {
        matches!(self, Self::Widgets | Self::Weather | Self::Arrange)
    }
    pub fn index(self) -> usize {
        let step = match self {
            Self::Bars | Self::Arrange | Self::Weather => Self::Widgets,
            other => other,
        };
        Self::ALL
            .iter()
            .position(|known| *known == step)
            .unwrap_or(0)
    }
    fn next(self) -> Option<Self> {
        if self == Self::Bars {
            return Some(Self::Widgets);
        }
        Self::ALL.get(self.index() + 1).copied()
    }
    fn back(self) -> Option<Self> {
        self.index().checked_sub(1).map(|index| Self::ALL[index])
    }
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Welcome => "welcome",
            Self::Look => "look",
            Self::Bars => "bars",
            Self::Widgets => "widgets",
            Self::Arrange => "arrange",
            Self::Weather => "weather",
            Self::Ready => "ready",
            Self::Done => "done",
        }
    }
    fn parse(key: &str) -> Option<Self> {
        match key {
            "bars" => Some(Self::Bars),
            "arrange" => Some(Self::Arrange),
            "weather" => Some(Self::Weather),
            key => Self::ALL.into_iter().find(|step| step.key() == key),
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Welcome => "Halcyon",
            Self::Look => "Start with",
            Self::Bars => "Dock and panel",
            Self::Widgets | Self::Arrange | Self::Weather => "Your widgets",
            Self::Ready => "Review",
            Self::Done => "Done",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Pill,
    Rounded,
    Square,
}

impl Shape {
    pub const ALL: [Self; 3] = [Self::Pill, Self::Rounded, Self::Square];
    pub fn title(self) -> &'static str {
        match self {
            Self::Pill => "Pill",
            Self::Rounded => "Rounded",
            Self::Square => "Square",
        }
    }
    pub fn radius(self) -> u32 {
        match self {
            Self::Pill => MAX_RADIUS,
            Self::Rounded => 12,
            Self::Square => 0,
        }
    }
    /// The shape a bar with corner `radius` has; a bar without one is a pill.
    pub fn of_radius(radius: Option<u32>) -> Self {
        match radius {
            Some(0) => Self::Square,
            Some(radius) if radius < 40 => Self::Rounded,
            _ => Self::Pill,
        }
    }
}

/// The dock and panel choices. The default is what every starter look sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bars {
    /// Islands, kept together; otherwise one bar across the screen.
    pub islands: bool,
    pub panel_shape: Shape,
    pub dock_shape: Shape,
    /// The dock floats off the screen edge.
    pub floating: bool,
    /// Keep auto-hide distinct from hiding only under a window.
    pub visibility: AutoHide,
}

impl Bars {
    fn saved_value(self, touched: Touched) -> serde_json::Value {
        json!({
            "islands": self.islands, "panel": self.panel_shape.title(),
            "dock": self.dock_shape.title(), "floating": self.floating,
            "visibility": self.visibility, "hides": self.visibility != AutoHide::Never,
            "touched": [touched.islands, touched.panel_shape, touched.dock_shape,
                touched.floating, touched.hides],
        })
    }
    fn saved(value: &serde_json::Value) -> Option<(Self, Touched)> {
        let shape = |key: &str| {
            let title = value[key].as_str()?;
            Shape::ALL.into_iter().find(|shape| shape.title() == title)
        };
        let touched = value["touched"].as_array()?;
        let flag = |index: usize| {
            touched
                .get(index)
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
        };
        Some((
            Self {
                islands: value["islands"].as_bool()?,
                panel_shape: shape("panel")?,
                dock_shape: shape("dock")?,
                floating: value["floating"].as_bool()?,
                // Older drafts offered only these two choices. The flag
                // for an untouched dock is replaced from its source below.
                visibility: match value.get("visibility") {
                    Some(mode) => serde_json::from_value(mode.clone()).ok()?,
                    None if value["hides"].as_bool()? => AutoHide::OnOverlap,
                    None => AutoHide::Never,
                },
            },
            Touched {
                islands: flag(0),
                panel_shape: flag(1),
                dock_shape: flag(2),
                floating: flag(3),
                hides: flag(4),
            },
        ))
    }
    /// What these bars become with a look's own choices on top.
    fn with_look(mut self, profile: &Profile, islands_available: bool) -> Self {
        if let Some(panel) = &profile.panel {
            if let Some(radius) = panel.border_radius {
                self.panel_shape = Shape::of_radius(Some(radius));
            }
            if let Some(islands) = &panel.islands {
                self.islands = islands.enabled && islands_available;
            }
        }
        if let Some(dock) = &profile.dock {
            if let Some(radius) = dock.border_radius {
                self.dock_shape = Shape::of_radius(Some(radius));
            }
            self.floating = dock.floating.unwrap_or(self.floating);
            self.visibility = dock.autohide.unwrap_or(self.visibility);
        }
        self
    }

    /// Changing the starting point mustn't carry across values from the
    /// previous look that the person didn't pick. Apply uses the same mask.
    fn with_edits(mut self, edits: Self, touched: Touched) -> Self {
        if touched.panel_shape {
            self.panel_shape = edits.panel_shape;
        }
        if touched.islands {
            self.islands = edits.islands;
        }
        if touched.dock_shape {
            self.dock_shape = edits.dock_shape;
        }
        if touched.floating {
            self.floating = edits.floating;
        }
        if touched.hides {
            self.visibility = edits.visibility;
        }
        self
    }

    pub fn starter(islands: bool) -> Self {
        Self {
            islands,
            panel_shape: Shape::Pill,
            dock_shape: Shape::Pill,
            floating: true,
            visibility: AutoHide::Never,
        }
    }

    /// What the dock and panel show now, so an untouched step shows (and
    /// keeps) the person's own setup.
    pub fn current(store: &DesktopStore, islands_available: bool) -> Self {
        use crate::desktop::panels::{PanelDraft, PanelKind};
        let shape = Shape::of_radius;
        let dock = PanelDraft::load(store, PanelKind::Dock).ok();
        let panel = PanelDraft::load(store, PanelKind::Panel).ok();
        Self {
            islands: islands_available
                && panel
                    .as_ref()
                    .and_then(|panel| panel.islands().known().map(|islands| islands.enabled))
                    .unwrap_or(false),
            panel_shape: shape(
                panel
                    .as_ref()
                    .and_then(|panel| panel.radius().known().copied()),
            ),
            dock_shape: shape(
                dock.as_ref()
                    .and_then(|dock| dock.radius().known().copied()),
            ),
            floating: dock
                .as_ref()
                .and_then(|dock| dock.floating().known().copied())
                .unwrap_or(false),
            visibility: dock
                .as_ref()
                .and_then(|dock| dock.autohide().known().copied())
                .unwrap_or(AutoHide::Never),
        }
    }

    /// A dock-and-panel-only record with just the `touched` choices, so
    /// everything else stays as the person has it. `None` when nothing was
    /// touched.
    pub fn profile(
        self,
        touched: Touched,
        islands_available: bool,
        gap: u16,
    ) -> Result<Option<Profile>, String> {
        let mut panel = serde_json::Map::new();
        if touched.panel_shape {
            panel.insert("border_radius".into(), json!(self.panel_shape.radius()));
        }
        if touched.islands && islands_available {
            if self.islands {
                panel.insert("keep_style".into(), json!(true));
            }
            panel.insert("floating".into(), json!(self.islands));
            panel.insert("margin".into(), json!(if self.islands { 6 } else { 0 }));
            let islands = dock_islands_core::Settings {
                enabled: self.islands,
                placement: Placement::Together,
                gap,
                ..Default::default()
            };
            panel.insert(
                "islands".into(),
                serde_json::to_value(islands).expect("islands serialize"),
            );
        }
        let mut dock = serde_json::Map::new();
        if touched.dock_shape {
            dock.insert("border_radius".into(), json!(self.dock_shape.radius()));
        }
        if touched.floating {
            if self.floating {
                dock.insert("keep_style".into(), json!(true));
            }
            dock.insert("floating".into(), json!(self.floating));
            dock.insert("margin".into(), json!(if self.floating { 6 } else { 0 }));
        }
        if touched.hides {
            dock.insert("autohide".into(), json!(self.visibility));
        }
        if panel.is_empty() && dock.is_empty() {
            return Ok(None);
        }
        let mut record = json!({
            "format": "desktop-cards-profile", "version": profiles::VERSION, "name": "Dock and panel",
        });
        if !panel.is_empty() {
            record["panel"] = panel.into();
        }
        if !dock.is_empty() {
            record["dock"] = dock.into();
        }
        profiles::import(record.to_string().as_bytes())
            .map(Some)
            .map_err(|error| error.to_string())
    }
}

/// The dock and panel choices someone actually made on that step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Touched {
    pub islands: bool,
    pub panel_shape: bool,
    pub dock_shape: bool,
    pub floating: bool,
    pub hides: bool,
}

impl Touched {
    fn any(self) -> bool {
        self.islands || self.panel_shape || self.dock_shape || self.floating || self.hides
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    /// The identity of the page which rendered a control; survives worker queues.
    Rendered(Step, u64, Box<Message>),
    Start,
    /// Complete first launch with the existing desktop, then choose widgets.
    KeepDesktop,
    /// Skips setup from Welcome, before anything changed. Setup stays
    /// unfinished, so Home keeps offering it.
    Leave,
    Next,
    Back,
    /// Returns to a step from Ready's summary.
    Show(Step),
    Skip,
    Cancel,
    /// Leaves with every choice kept for later. The desktop stays as it is.
    KeepForLater,
    AskLeave(bool),
    /// Writes every choice as one desktop change.
    ApplyAll,
    /// Undoes that one change. The ending then says so, with the choices
    /// kept for another try.
    UndoSetup,
    /// Back to the desktop as it is: no starter look.
    KeepCurrent,
    /// The look's widgets, dock and panel as its picture shows them, or the
    /// person's own layout with only the look's colors and wallpaper.
    MatchTheme(bool),
    /// Keep the dock and panel as they are, or shape them here.
    KeepBars(bool),
    Finish,
    Look(&'static str),
    Islands(bool),
    PanelShape(Shape),
    DockShape(Shape),
    Floating(bool),
    Visibility(AutoHide),
    Startup(bool),
    ShowEdgeHandle(bool),
    Widget(Widget),
    GroupWidgets(bool),
    WidgetSet(widgets::Set),
    ClearWidgets,
    SelectWidget(String),
    MoveWidget(String, i8),
    MoveSelected(i8),
    DragWidget(String),
    OverWidget(String),
    LeaveWidget(String),
    DropWidget,
    CancelWidgetDrag,
    UndoWidgetChange,
    SetupWidgetOrder,
    UseSetupWidgets,
    /// Opens the less common widgets, sets and order on the widgets step.
    MoreWidgets(bool),
    WidgetDisplay(Option<String>),
    MoveWidgetsHere,
}

impl Message {
    pub fn action(&self) -> &Self {
        match self {
            Self::Rendered(_, _, action) => action.action(),
            other => other,
        }
    }
}
fn next_view() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// Drag completion is observed outside the row, including lost focus/Escape.
pub fn widget_input(
    event: cosmic::iced::Event,
    status: cosmic::iced::event::Status,
) -> Option<Message> {
    use cosmic::iced::{
        Event,
        keyboard::{self, key::Named},
        mouse,
    };
    match event {
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
            Some(Message::DropWidget)
        }
        Event::Mouse(mouse::Event::CursorLeft)
        | Event::Window(cosmic::iced::window::Event::Unfocused) => Some(Message::CancelWidgetDrag),
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(Named::Escape),
            ..
        }) => Some(Message::CancelWidgetDrag),
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(key),
            modifiers,
            ..
        }) if modifiers.alt()
            && !modifiers.control()
            && !modifiers.logo()
            && status == cosmic::iced::event::Status::Ignored =>
        {
            match key {
                Named::ArrowUp => Some(Message::MoveSelected(-1)),
                Named::ArrowDown => Some(Message::MoveSelected(1)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// What Settings does after a wizard message.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    None,
    /// The desktop changed: reread preferences and editors.
    Changed,
    /// Setup closes with its choices saved for later; nothing was written.
    Left,
    /// Skipped from Welcome: nothing chosen, and setup isn't finished.
    Skipped,
    BrowseWidgets,
    /// Apply wrote every choice (`changed` when the desktop changed). The
    /// widgets start now, and at sign-in when `startup`, so the ending's
    /// "ready" is true even if the window closes there.
    Applied {
        changed: bool,
        startup: bool,
    },
    /// Undo setup put the desktop back. `service` is how the widgets ran
    /// before Apply started them, to put back too, and `islands` whether
    /// Apply turned Islands on.
    Undone {
        changed: bool,
        service: Option<Service>,
        islands: bool,
    },
    /// The wizard is over. Apply already started the widgets; `service`
    /// and `islands` put things back as they were after Cancel.
    Done {
        service: Option<Service>,
        islands: bool,
    },
}

/// How the widgets ran: now, and at sign-in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Service {
    pub running: bool,
    pub startup: bool,
}

/// What one Apply changed, as the ending says it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    pub lines: Vec<String>,
    pub changed: bool,
    /// How the widgets ran before this Apply started them, when known.
    pub service_before: Option<Service>,
    /// This Apply turned Islands on, so undoing it turns Islands off.
    pub started_islands: bool,
}

#[derive(Clone)]
struct BarInset {
    target: crate::desktop::panels::Output,
    edge: usize,
    thickness: f32,
    reserved: super::profiles::signature::Reservation,
}

#[derive(Clone)]
pub struct Wizard {
    pub step: Step,
    view_id: u64,
    /// The starter look on the desktop, chosen here.
    pub look: Option<&'static str>,
    pub bars: Bars,
    /// The single-bar alternative to Islands, in the preview's orientation.
    pub panel_span: &'static str,
    /// The dock and panel as the desktop shows them; Skip returns to these.
    applied_bars: Bars,
    /// Explicit choices stay in the draft if Undo returns to Review.
    touched: Touched,
    pub islands_available: bool,
    /// The wizard's own desktop changes, oldest first, for Cancel. Kept in a
    /// state file too, so Cancel still works after closing and reopening.
    changes: Vec<LatestChange>,
    pub error: Option<String>,
    /// A live request belongs to this ending, never to the saved draft.
    pub service_change: service::Change,
    /// The technical text behind `error`, for its Details: the sentence it
    /// belongs to, then the text.
    error_details: Option<(String, String)>,
    pub startup: bool,
    /// The person chose Start at sign-in themselves.
    pub startup_touched: bool,
    /// Only offered on a new desktop with an untouched edge menu.
    pub show_edge_handle: bool,
    /// The chosen city waits here until Apply, so leaving leaves it unsaved.
    pub city: Option<crate::config::Location>,
    /// Asking how to leave: keep the choices or forget them.
    pub leaving: bool,
    /// Change came from Review, so Next goes straight back to it.
    pub(super) returning: bool,
    /// What Apply did, for the ending.
    pub applied: Option<Applied>,
    /// Undo setup just put the desktop back: the ending says so, and the
    /// choices stay for Change choices.
    pub undone: bool,
    pub widgets: widgets::Draft,
    /// The row with the less common widgets is open. Never saved.
    pub more_widgets: bool,
    /// The completion preview follows the desktop. Keep the uncommitted
    /// choices separately until Undo succeeds or setup is closed.
    widgets_before_apply: Option<Box<widgets::Draft>>,
    pub displays: Registry,
    geometry: Snapshot,
    other_geometry: Vec<Snapshot>,
    bar_insets: Vec<BarInset>,
    visited: Vec<Step>,
    pub keep_bars: bool,
    /// Present only after opting into the cover in step one. A saved draft
    /// with just the old widget switch must never start restyling bars.
    keep_before_cover: Option<bool>,
}

/// Setup in progress, kept between Settings sessions.
const STATE_FILE: &str = "setup-wizard.json";
const STATE_FORMAT: &str = "halcyon-setup";

impl Wizard {
    /// `bars` is what the desktop shows now (`Bars::current`); `startup`
    /// whether the cards start at sign-in now (on for a first run).
    pub fn new(islands_available: bool, bars: Bars, startup: bool) -> Self {
        let config = crate::config::Config::load();
        let geometry = crate::layout_state::read(&config);
        let widgets = widgets::Draft::new(
            &config,
            &widgets::raw().unwrap_or_else(|_| json!({})),
            &geometry,
        );
        Self {
            widgets,
            more_widgets: false,
            widgets_before_apply: None,
            geometry,
            other_geometry: Vec::new(),
            displays: Registry::default(),
            bar_insets: Vec::new(),
            visited: Vec::new(),
            keep_bars: true,
            keep_before_cover: None,
            step: Step::Welcome,
            view_id: next_view(),
            look: None,
            bars,
            applied_bars: bars,
            panel_span: "Full width",
            touched: Touched::default(),
            islands_available,
            changes: Vec::new(),
            error: None,
            service_change: service::Change::Idle,
            error_details: None,
            startup,
            startup_touched: false,
            show_edge_handle: true,
            city: None,
            leaving: false,
            returning: false,
            applied: None,
            undone: false,
        }
    }

    /// Setup someone left before finishing, with its changes, if any.
    pub fn resume(
        store: &DesktopStore,
        islands_available: bool,
        bars: Bars,
        startup: bool,
    ) -> Option<Self> {
        let path = store.state_file(STATE_FILE).ok()?;
        if std::fs::metadata(&path).ok()?.len() > 2 * 1024 * 1024 {
            return None;
        }
        let text = std::fs::read_to_string(path).ok()?;
        let saved: serde_json::Value = serde_json::from_str(&text).ok()?;
        if saved["format"] != STATE_FORMAT {
            return None;
        }
        let mut wizard = Self::new(islands_available, bars, startup);
        wizard.step = saved["step"]
            .as_str()
            .and_then(Step::parse)
            .unwrap_or(Step::Look);
        wizard.look = saved["look"]
            .as_str()
            .and_then(profiles::preset)
            .map(|preset| preset.id);
        wizard.changes = saved["changes"]
            .as_array()?
            .iter()
            .filter_map(|change| LatestChange::decode(change.as_str()?).ok())
            .collect();
        if let Some(value) = saved.get("widgets") {
            // A malformed draft never reaches the transaction layer; old sessions still resume.
            let mut draft: widgets::Draft = serde_json::from_value(value.clone()).ok()?;
            if !draft.valid() {
                return None;
            }
            if draft.signature {
                draft.set_cover(wizard.look);
            }
            draft.migrate_move();
            if wizard.step == Step::Done && saved["applied"].is_object() && draft.has_changes() {
                // Self::new already read the committed layout for the preview.
                wizard.widgets.display = draft.display.clone();
                wizard.widgets_before_apply = Some(Box::new(draft));
            } else {
                wizard.widgets = draft;
            }
        }
        wizard.visited = saved["visited"]
            .as_array()
            .map(|steps| {
                steps
                    .iter()
                    .take(32)
                    .filter_map(|s| Step::parse(s.as_str()?))
                    .collect()
            })
            .unwrap_or_default();
        wizard.startup = saved["startup"].as_bool().unwrap_or(startup);
        wizard.startup_touched = saved["startup_touched"].as_bool().unwrap_or(false);
        wizard.show_edge_handle = saved["show_edge_handle"].as_bool().unwrap_or(true);
        wizard.keep_bars = saved["keep_bars"].as_bool().unwrap_or(false);
        if wizard.arrangement().is_some() {
            wizard.keep_before_cover = saved["keep_before_cover"].as_bool();
        }
        wizard.returning = saved["returning"].as_bool().unwrap_or(false);
        wizard.city = serde_json::from_value(saved["city"].clone()).ok();
        if saved["applied"].is_object() {
            wizard.applied = Some(Applied {
                lines: saved["applied"]["lines"]
                    .as_array()
                    .map(|lines| {
                        lines
                            .iter()
                            .take(32)
                            .filter_map(|line| Some(line.as_str()?.to_owned()))
                            .collect()
                    })
                    .unwrap_or_default(),
                changed: saved["applied"]["changed"].as_bool().unwrap_or(false),
                service_before: saved["applied"]["service_before"]
                    .as_object()
                    .map(|service| Service {
                        running: service.get("running").and_then(|v| v.as_bool()) == Some(true),
                        startup: service.get("startup").and_then(|v| v.as_bool()) == Some(true),
                    }),
                started_islands: saved["applied"]["started_islands"] == true,
            });
        }
        wizard.undone = wizard.step == Step::Done && saved["undone"].as_bool() == Some(true);
        if let Some(choices) = saved.get("bars").and_then(Bars::saved) {
            wizard.bars = choices.0;
            wizard.touched = choices.1;
        }
        if wizard.applied.is_none() {
            // A saved setup may predate changes to the current bars.
            wizard.refresh_bars();
        }
        if matches!(wizard.step, Step::Weather) {
            wizard.step = Step::Widgets;
        }
        wizard.capture_insets(Some(store));
        Some(wizard)
    }

    /// Whether setup was left unfinished (Home offers to resume it).
    pub fn pending(store: &DesktopStore) -> bool {
        store.state_file(STATE_FILE).is_ok_and(|path| path.exists())
    }

    fn save(&self, store: &DesktopStore) -> Result<(), String> {
        let path = store.state_file(STATE_FILE).map_err(|e| e.to_string())?;
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(store.state_dir())
            .map_err(|e| e.to_string())?;
        let changes: Vec<String> = self
            .changes
            .iter()
            .filter_map(|change| change.encode().ok())
            .collect();
        // Persist exactly one bounded draft. An applied desktop is available
        // from the config itself, but its pre-Apply choices are not.
        let widgets = self
            .widgets_before_apply
            .as_deref()
            .filter(|_| self.step == Step::Done && self.applied.is_some())
            .unwrap_or(&self.widgets);
        let state = json!({
            "format": STATE_FORMAT, "version": 1, "step": self.step.key(),
            "look": self.look, "changes": changes, "widgets": widgets,
            "visited": self.visited.iter().map(|s| s.key()).collect::<Vec<_>>(),
            "startup": self.startup, "startup_touched": self.startup_touched,
            "show_edge_handle": self.show_edge_handle,
            "keep_bars": self.keep_bars, "returning": self.returning,
            "keep_before_cover": self.keep_before_cover,
            "city": self.city,
            "bars": self.bars.saved_value(self.touched),
            "applied": self.applied.as_ref().map(|applied| json!({
                "lines": applied.lines,
                "changed": applied.changed,
                "service_before": applied.service_before.map(|service| json!({
                    "running": service.running, "startup": service.startup,
                })),
                "started_islands": applied.started_islands,
            })),
            "undone": self.undone,
        });
        crate::config::write_config_text(&path, Some(&state.to_string()))
    }

    /// Whether the dock and panel step holds choices of its own.
    pub fn has_bar_choices(&self) -> bool {
        self.touched.any()
    }

    /// Which dock and panel values this step will write over the look.
    pub fn bar_choices(&self) -> Touched {
        self.touched
    }

    /// Saves progress after a choice made outside `update`.
    pub fn remember(&mut self, store: &DesktopStore) {
        if let Err(error) = self.save(store) {
            self.fail(format!("Could not save setup progress: {error}"));
        }
    }

    /// Setup says `error` as a plain sentence; the technical text stays for
    /// its Details.
    pub fn fail(&mut self, error: String) {
        let shown = crate::desktop::store::message::plain_failure(&error);
        self.fail_with(shown, error);
    }
    /// Setup says `shown`, with `details` under Details.
    pub fn fail_with(&mut self, shown: String, details: String) {
        self.error_details = (details != shown).then(|| (shown.clone(), details));
        self.error = Some(shown);
    }
    /// The technical text behind the error setup shows now.
    pub fn error_details(&self) -> Option<&str> {
        if self.error.is_none() {
            return self
                .service_change
                .failure()
                .map(|failure| failure.details.as_str());
        }
        self.error_details
            .as_ref()
            .filter(|(shown, _)| self.error.as_ref() == Some(shown))
            .map(|(_, details)| details.as_str())
    }

    /// Setup is over: nothing to resume.
    pub fn forget(store: &DesktopStore) {
        if let Ok(path) = store.state_file(STATE_FILE) {
            let _ = crate::config::write_config_text(&path, None);
        }
    }

    /// A successful global Undo already reversed this exact receipt. Removing
    /// it by ID leaves unrelated and conflicting wizard receipts available to Cancel.
    pub fn forget_undone(&mut self, id: &str, store: &DesktopStore) {
        let before = self.changes.len();
        self.changes.retain(|change| change.id != id);
        if before == self.changes.len() {
            return;
        }
        if self.changes.is_empty() {
            self.look = None;
            self.widgets.set_cover(None);
        }
        self.bars = Bars::current(store, self.islands_available);
        self.applied_bars = self.bars;
        self.capture_insets(Some(store));
        if let Err(error) = self.save(store) {
            self.fail(format!("Could not save setup progress: {error}"));
        }
    }

    /// Ordinary Settings can undo a receipt while setup is closed. Patch only
    /// that validated receipt in existing progress, without constructing a new
    /// wizard or round-tripping drafts and unknown receipts through `resume`.
    /// Call only after the exact global Undo succeeded, never from history absence.
    pub fn forget_saved_undone(id: &str, store: &DesktopStore) -> Result<(), String> {
        // Preview preferences have their own Undo and must never access the
        // real desktop's unfinished setup state.
        if !store.writable() {
            return Ok(());
        }
        let path = store.state_file(STATE_FILE).map_err(|e| e.to_string())?;
        let metadata = match std::fs::metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error.to_string()),
        };
        if metadata.len() > 2 * 1024 * 1024 {
            return Err("Saved setup progress is too large.".into());
        }
        let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let mut saved: serde_json::Value = serde_json::from_str(&text)
            .map_err(|_| "Saved setup progress is damaged.".to_string())?;
        if saved["format"] != STATE_FORMAT || saved["version"] != 1 {
            return Err("Saved setup progress has an unsupported format or version.".into());
        }
        let changes = saved
            .get_mut("changes")
            .and_then(serde_json::Value::as_array_mut)
            .ok_or("Saved setup receipts are damaged.")?;
        let before = changes.len();
        changes.retain(|change| {
            !change
                .as_str()
                .and_then(|text| LatestChange::decode(text).ok())
                .is_some_and(|change| change.id == id)
        });
        if before == changes.len() {
            return Ok(());
        }
        if changes.is_empty() {
            saved["look"] = serde_json::Value::Null;
        }
        crate::config::write_config_text(&path, Some(&saved.to_string()))
    }

    pub fn has_changes(&self) -> bool {
        !self.changes.is_empty()
    }

    pub fn rendered(&self, action: Message) -> Message {
        match action {
            Message::Rendered(..) => action,
            _ => Message::Rendered(self.step, self.view_id, Box::new(action)),
        }
    }
    pub fn accepts(&self, message: &Message) -> bool {
        if self.service_change.busy()
            && !matches!(message.action(), Message::Finish | Message::KeepForLater)
        {
            return false;
        }
        match message {
            Message::KeepDesktop => self.step == Step::Welcome && !self.has_changes(),
            Message::Rendered(step, id, action) => {
                *step == self.step && *id == self.view_id && self.accepts(action)
            }
            _ => true,
        }
    }
    pub fn admitted(&self, message: Message) -> Option<Message> {
        if !self.accepts(&message) {
            return None;
        }
        match message {
            Message::Rendered(_, _, action) => self.admitted(*action),
            other => Some(other),
        }
    }

    pub fn update(
        &mut self,
        message: Message,
        store: Option<&DesktopStore>,
        config: &crate::config::Config,
    ) -> Outcome {
        let Some(message) = self.admitted(message) else {
            return Outcome::None;
        };
        if matches!(message, Message::DropWidget | Message::OverWidget(_))
            && self.widgets.dragging.is_none()
        {
            return Outcome::None;
        }
        let transient = matches!(
            message,
            Message::KeepDesktop
                | Message::OverWidget(_)
                | Message::LeaveWidget(_)
                | Message::SelectWidget(_)
                | Message::DragWidget(_)
                | Message::CancelWidgetDrag
                | Message::MoreWidgets(_)
        );
        // Re-read the desktop before planning Apply. For a change to
        // either bar, measure the new draft instead of the previous one.
        let changes_bars = matches!(
            &message,
            Message::Look(_)
                | Message::KeepCurrent
                | Message::MatchTheme(_)
                | Message::KeepBars(_)
                | Message::Islands(_)
                | Message::PanelShape(_)
                | Message::DockShape(_)
                | Message::Floating(_)
                | Message::Visibility(_)
                | Message::Skip
                | Message::UndoSetup
        );
        if !transient {
            self.error = None;
            if !changes_bars {
                self.capture_insets(store);
            }
        }
        let outcome = self.handle(message, store, config);
        if !transient {
            if changes_bars {
                self.capture_insets(store);
            }
            let current = if outcome == Outcome::Changed {
                crate::config::Config::try_load().ok()
            } else {
                None
            };
            self.refresh_widgets(current.as_ref().unwrap_or(config), &self.displays.clone());
        }

        if !transient
            && !matches!(outcome, Outcome::Done { .. })
            && let Some(store) = store
        {
            if let Err(e) = self.save(store) {
                self.fail(format!("Could not save setup progress: {e}"));
            }
        }
        outcome
    }

    fn handle(
        &mut self,
        message: Message,
        store: Option<&DesktopStore>,
        config: &crate::config::Config,
    ) -> Outcome {
        match message {
            Message::Rendered(..) => unreachable!("validated before dispatch"),
            Message::Start => self.go(Step::Look),
            Message::KeepDesktop => return Outcome::BrowseWidgets,
            Message::Leave => {
                crate::usage::counts::setup("left");
                return Outcome::Skipped;
            }
            Message::Back => {
                self.widgets.cancel_drag();
                self.leaving = false;
                // Older drafts can contain Review → Done → Review after Undo.
                // Completion describes a transaction, never a page to revisit.
                let previous = std::iter::from_fn(|| self.visited.pop())
                    .find(|step| {
                        *step != Step::Done
                            && *step != self.step
                            && !(self.step.widget_tab() && step.widget_tab())
                    })
                    .or_else(|| self.step.back());
                if let Some(step) = previous {
                    self.returning = self.visited.last() == Some(&Step::Ready);
                    self.undone = false;
                    self.step = step;
                    self.view_id = next_view();
                }
            }
            Message::Show(step) => {
                self.returning = self.step == Step::Ready
                    || (self.returning && self.step.index() == step.index());
                self.go(if step == Step::Weather {
                    Step::Widgets
                } else {
                    step
                });
            }
            Message::AskLeave(on) => self.leaving = on,
            Message::KeepForLater => {
                self.leaving = false;
                crate::usage::counts::setup("kept_for_later");
                return Outcome::Left;
            }
            Message::KeepCurrent => {
                self.restore_bar_choice();
                self.look = None;
                self.widgets.set_cover(None);
                if !self.widgets.customized {
                    self.reset_widgets(config);
                }
                self.refresh_bars();
            }
            Message::MatchTheme(on) => {
                if self.step != Step::Look || self.arrangement().is_none() {
                    return Outcome::None;
                }
                if on {
                    if !self.offers_signature_layout() {
                        return Outcome::None;
                    }
                    self.keep_before_cover.get_or_insert(self.keep_bars);
                    self.keep_bars = false;
                } else {
                    self.restore_bar_choice();
                }
                self.widgets.set_cover(self.look.filter(|_| on));
                self.refresh_bars();
            }
            Message::KeepBars(keep) => {
                if keep {
                    // Keep the other option available if they switch back.
                    self.keep_before_cover = self.keep_before_cover.map(|_| true);
                    self.touched = Touched::default();
                }
                self.keep_bars = keep;
                self.refresh_bars();
            }
            Message::ApplyAll => return self.apply_all(store, config),
            Message::UndoSetup => {
                let changed = self.undo_all(store);
                if self.error.is_none() {
                    crate::usage::counts::setup("undone");
                    let (service, islands) = self.take_started();
                    if let Some(draft) = self.widgets_before_apply.take() {
                        self.widgets = *draft;
                    }
                    self.undone = true;
                    return Outcome::Undone {
                        changed: changed == Outcome::Changed,
                        service,
                        islands,
                    };
                }
                return changed;
            }
            Message::Skip => {
                crate::usage::counts::setup(&format!("skipped.{}", self.step.key()));
                if matches!(self.step, Step::Widgets | Step::Arrange) {
                    self.reset_widgets(config);
                    if self.error.is_none() {
                        self.after_widgets(config);
                    }
                    return Outcome::None;
                }
                // Skipping the dock and panel keeps them as they are.
                if self.step == Step::Bars {
                    self.keep_before_cover = None;
                    self.bars = self.applied_bars;
                    self.touched = Touched::default();
                    self.keep_bars = true;
                    return self.handle(Message::Next, store, config);
                }
                self.advance();
            }
            Message::Next => {
                // A layout that cannot fit stays here with its reason.
                if matches!(self.step, Step::Widgets | Step::Arrange)
                    && self.widget_plan(config).error.is_some()
                {
                    return Outcome::None;
                }
                if self.returning
                    && let Some(review) =
                        self.visited.iter().rposition(|step| *step == Step::Ready)
                {
                    // Review opened this step. Going on returns there, without
                    // leaving the detour behind for its Back button.
                    self.visited.truncate(review + 1);
                    return self.handle(Message::Back, store, config);
                }
                if self.next_is_review() {
                    self.returning = false;
                    self.go(Step::Ready);
                    return Outcome::None;
                }
                self.advance();
            }
            Message::Look(id) => return self.choose_look(id, store, config),
            Message::Islands(on) => {
                self.keep_bars = false;
                self.bars.islands = on && self.islands_available;
                self.touched.islands = true;
            }
            Message::PanelShape(shape) => {
                self.keep_bars = false;
                self.bars.panel_shape = shape;
                self.touched.panel_shape = true;
            }
            Message::DockShape(shape) => {
                self.keep_bars = false;
                self.bars.dock_shape = shape;
                self.touched.dock_shape = true;
            }
            Message::Floating(on) => {
                self.keep_bars = false;
                self.bars.floating = on;
                self.touched.floating = true;
            }
            Message::Visibility(mode) => {
                self.keep_bars = false;
                self.bars.visibility = mode;
                self.touched.hides = true;
            }
            Message::MoreWidgets(open) => self.more_widgets = open,
            Message::Widget(w) => self.widgets.toggle(w),
            Message::GroupWidgets(on) => self.widgets.group(on),
            Message::WidgetSet(set) => self.widgets.choose_set(set),
            Message::ClearWidgets => self.widgets.clear(),
            Message::SelectWidget(key) => self.widgets.focused = Some(key),
            Message::MoveWidget(key, delta) => self.move_widget(&key, delta, config),
            Message::MoveSelected(delta) => {
                if let Some(key) = self.widgets.focused.clone() {
                    self.move_widget(&key, delta, config);
                }
            }
            Message::DragWidget(key) => {
                self.widgets.dragging = Some(key.clone());
                self.widgets.focused = Some(key);
            }
            Message::OverWidget(key) => {
                if self.widgets.dragging.is_some() {
                    self.widgets.over = Some(key);
                }
            }
            Message::LeaveWidget(key) => {
                if self.widgets.over.as_deref() == Some(&key) {
                    self.widgets.over = None;
                }
            }
            Message::DropWidget => {
                if let (Some(key), Some(target)) =
                    (self.widgets.dragging.clone(), self.widgets.over.clone())
                {
                    let plan = self.widget_plan(config);
                    self.widgets.move_to(&key, &target, &plan.visible);
                }
                self.widgets.cancel_drag();
            }
            Message::CancelWidgetDrag => self.widgets.cancel_drag(),
            Message::UndoWidgetChange => self.widgets.undo(),
            Message::SetupWidgetOrder => {
                let visible = self.widget_plan(config).visible;
                self.widgets.reset_order(&visible);
            }
            Message::UseSetupWidgets => {
                let result = (|| -> Result<widgets::Draft, String> {
                    let raw = widgets::raw()?;
                    let layout = self.look.and_then(profiles::preset).and_then(|preset| {
                        let preset = if let Some(store) = store {
                            profiles::fitted(
                                preset,
                                config,
                                &crate::desktop::wallpaper::bundled_dir(store),
                                self.islands_available,
                            )
                        } else {
                            preset
                        };
                        preset.profile.widget_layout
                    });
                    let Some(layout) = layout else {
                        // Color-only looks don't reveal hidden cards or
                        // rearrange the current desktop.
                        let mut draft = widgets::Draft::new(config, &raw, &self.geometry);
                        draft.use_look(&self.widgets, false);
                        return Ok(draft);
                    };
                    let mut projected = serde_json::to_value(config).map_err(|e| e.to_string())?;
                    for field in crate::desktop::store::widget::fields(
                        crate::desktop::store::widget::WidgetGroup::Layout,
                    ) {
                        if let Some(value) =
                            crate::desktop::store::widget::get(&layout, field.pointer)
                        {
                            crate::desktop::store::widget::put(
                                &mut projected,
                                field.pointer,
                                Some(value),
                            )?;
                        }
                    }
                    projected["widgets_visible"] = true.into();
                    let projected = crate::config::check_config_value(&projected)?;
                    let geometry = crate::layout_state::read(&projected);
                    let mut draft = widgets::Draft::new(&projected, &raw, &geometry);
                    draft.use_look(&self.widgets, true);
                    Ok(draft)
                })();
                match result {
                    Ok(draft) => {
                        self.widgets.restore_start(draft);
                        // A whole look starts with the widgets in its picture.
                        if self.offers_cover_bars() {
                            self.widgets.change_cover(self.look);
                        }
                    }
                    Err(e) => self.fail(e),
                }
            }
            Message::WidgetDisplay(display) => {
                if display
                    .as_deref()
                    .is_none_or(|d| self.displays.unique(d).is_some())
                {
                    self.widgets.choose_display(display);
                }
            }
            Message::MoveWidgetsHere => self.widgets.move_here(),
            Message::ShowEdgeHandle(on) => {
                if new_edge_menu(config) {
                    self.show_edge_handle = on;
                }
            }
            Message::Startup(on) => {
                self.startup = on;
                self.startup_touched = true;
            }
            Message::Cancel => {
                let changed = self.undo_all(store);
                if self.error.is_some() {
                    return changed;
                }
                crate::usage::counts::setup("cancelled");
                let (service, islands) = self.take_started();
                return Outcome::Done { service, islands };
            }
            // Apply already started the widgets: Done only closes.
            Message::Finish => {
                crate::usage::counts::setup("finished");
                return Outcome::Done {
                    service: None,
                    islands: false,
                };
            }
        }
        Outcome::None
    }

    fn go(&mut self, step: Step) {
        self.widgets.cancel_drag();
        // The question how to leave belongs to the step that asked it.
        self.leaving = false;
        self.undone &= step == Step::Done;
        if self.step != step {
            self.service_change = service::Change::Idle;
            crate::usage::counts::setup(&format!("reached.{}", step.key()));
            // Choose and Order are tabs. Back should leave this step even
            // after repeatedly alternating between the two.
            if self.step != Step::Done && !(self.step.widget_tab() && step.widget_tab()) {
                self.visited.push(self.step);
                if self.visited.len() > 32 {
                    self.visited.remove(0);
                }
            }
            self.step = step;
            self.view_id = next_view();
        }
    }
    fn advance(&mut self) {
        if let Some(step) = self.step.next() {
            self.go(step);
        }
    }
    fn after_widgets(&mut self, _config: &crate::config::Config) {
        self.go(Step::Ready);
    }
    pub fn refresh_widgets(&mut self, config: &crate::config::Config, displays: &Registry) {
        if self.displays.generation != displays.generation
            || self.displays.contexts(config) != displays.contexts(config)
        {
            self.widgets.cancel_drag();
        }
        let previous_target = self.widgets.target.clone();
        self.displays = displays.clone();
        let projected = self.widgets.config(config);
        self.geometry = crate::layout_state::for_display(
            &projected,
            self.widgets.display.as_deref(),
            false,
            displays,
        );
        if !self.widgets.has_changes()
            && let Ok(raw) = widgets::raw()
        {
            self.widgets.refresh_current(config, &raw, &self.geometry);
        }
        self.widgets.target = self
            .geometry
            .display
            .as_ref()
            .and_then(|d| d.output.clone())
            .unwrap_or_default();
        if previous_target != self.widgets.target
            && (previous_target.is_empty()
                || displays.unique(&previous_target).is_none()
                || displays.same_choice(Some(&previous_target), Some(&self.widgets.target)))
        {
            for target in &mut self.widgets.arranged_on {
                if *target == previous_target {
                    *target = self.widgets.target.clone();
                }
            }
            self.widgets.arranged_on.sort();
            self.widgets.arranged_on.dedup();
        }
        self.other_geometry = displays
            .outputs()
            .iter()
            .filter_map(|o| displays.key(o))
            .filter(|key| key != &self.widgets.target)
            .take(31)
            .map(|key| crate::layout_state::for_display(&projected, Some(&key), false, displays))
            .collect();
    }
    /// A display too small for the chosen widgets, for tests.
    #[cfg(test)]
    pub(crate) fn shrink_display(&mut self, screen: [f32; 2]) {
        self.geometry.screen = screen;
    }
    pub(super) fn arrangement(&self) -> Option<super::profiles::signature::Arrangement> {
        self.look
            .and_then(super::profiles::signature::Arrangement::for_theme)
    }

    /// Going on from here opens Review. The dock and panel opened from the
    /// widgets step belong to that step; older setups had them before it.
    pub(super) fn next_is_review(&self) -> bool {
        self.returning
            || match self.step {
                Step::Widgets | Step::Arrange => true,
                Step::Bars => {
                    matches!(self.visited.last(), Some(Step::Widgets | Step::Arrange))
                }
                _ => false,
            }
    }

    pub(super) fn clock_layout(&self) -> Option<super::profiles::signature::Arrangement> {
        self.widgets.theme_layout().filter(|layout| {
            layout.widgets().contains(&Widget::Clock)
                && self.widgets.active().contains(&Widget::Clock)
        })
    }

    pub(super) fn layout_includes_islands(&self) -> bool {
        self.arrangement().is_some()
            && !self.keep_bars
            && self.islands_available
            && self.bars.islands
    }

    /// The bars someone chose here, not ones that already were like that,
    /// float in groups that only the Islands panel draws.
    pub fn chose_islands(&self) -> bool {
        self.bars.islands && !self.keep_bars && (self.touched.islands || self.uses_cover_bars())
    }

    /// What the last Apply started besides the settings it wrote.
    fn take_started(&mut self) -> (Option<Service>, bool) {
        self.applied
            .take()
            .map(|applied| (applied.service_before, applied.started_islands))
            .unwrap_or_default()
    }

    fn center_panel(&self) -> bool {
        (self.widgets.theme_layout().is_some() || self.uses_cover_bars())
            && self.layout_includes_islands()
    }

    pub fn offers_cover_bars(&self) -> bool {
        self.keep_before_cover.is_some()
    }

    pub fn uses_cover_bars(&self) -> bool {
        self.offers_cover_bars() && !self.keep_bars
    }

    fn restore_bar_choice(&mut self) {
        if let Some(keep) = self.keep_before_cover.take() {
            self.keep_bars = keep && !self.touched.any();
        }
    }

    pub fn offers_signature_layout(&self) -> bool {
        self.arrangement().is_some_and(|layout| {
            self.widgets.signature
                || layout.fits(super::profiles::signature::Area::new(
                    &self.geometry,
                    self.insets_for(&self.geometry, true),
                ))
        })
    }

    /// The chosen look offers its own layout, and the person kept theirs.
    pub(super) fn keeps_layout(&self) -> bool {
        self.offers_signature_layout() && !self.offers_cover_bars() && !self.widgets.signature
    }

    pub(super) fn preview_snapshot(&self) -> &Snapshot {
        &self.geometry
    }

    pub(super) fn shows_city_search(&self) -> bool {
        matches!(self.step, Step::Widgets | Step::Weather)
            && !self.leaving
            && self.widgets.selected(Widget::Weather)
    }

    /// Keep the draft if someone tries another layout, but only apply
    /// a city that still belongs to the selected widgets on Review.
    fn selected_city(&self) -> Option<&crate::config::Location> {
        self.city
            .as_ref()
            .filter(|_| self.widgets.selected(Widget::Weather))
    }

    pub fn widget_plan(&self, config: &crate::config::Config) -> widgets::Plan {
        let theme = self.widgets.theme_layout().is_some();
        let mut plan = self.widgets.plan(
            config,
            self.geometry.clone(),
            &self.displays,
            self.insets_for(&self.geometry, theme),
        );
        if self.widgets.has_changes() {
            for geometry in &self.other_geometry {
                let other = self.widgets.plan(
                    config,
                    geometry.clone(),
                    &self.displays,
                    self.insets_for(geometry, theme),
                );
                if plan.error.is_none() {
                    plan.error = other.error;
                }
                plan.positions.extend(other.positions);
                plan.sizes.extend(other.sizes);
            }
        }
        plan
    }
    fn reset_widgets(&mut self, config: &crate::config::Config) {
        match widgets::raw() {
            Ok(raw) => {
                let customized = self.widgets.customized;
                self.widgets = widgets::Draft::new(config, &raw, &self.geometry);
                self.widgets.customized = customized;
            }
            Err(e) => self.fail(e),
        }
    }
    fn move_widget(&mut self, key: &str, delta: i8, config: &crate::config::Config) {
        let plan = self.widget_plan(config);
        if let Some(index) = plan.visible.iter().position(|w| w.key() == key) {
            let target = index as isize + delta as isize;
            if let Some(w) = usize::try_from(target)
                .ok()
                .and_then(|i| plan.visible.get(i))
            {
                self.widgets.move_to(key, w.key(), &plan.visible);
            }
        }
    }
    fn insets_for(&self, geometry: &Snapshot, reserved_only: bool) -> [f32; 4] {
        use crate::desktop::panels::Output;
        let output = geometry.display.as_ref().and_then(|d| d.output.as_deref());
        // Theme layouts budget their own safe edges inside the work area.
        let mut insets = if reserved_only { [0.; 4] } else { [24.; 4] };
        for BarInset {
            target,
            edge,
            thickness,
            reserved,
        } in &self.bar_insets
        {
            // Active follows compositor focus; without that signal reserve it
            // conservatively. Named bars reserve only their own output.
            if !matches!(target, Output::Name(name) if output.is_some() && !self.displays.same_choice(Some(name), output))
            {
                insets[*edge] += if reserved_only {
                    reserved.inset(geometry)
                } else {
                    *thickness
                };
            }
        }
        insets
    }
    /// The preset alone, before any manual adjustments. The two alternatives
    /// in setup can be pictured without touching the actual wizard state.
    pub(super) fn look_bar(
        &self,
        draft: PanelDraft,
        preset: Option<&profiles::Preset>,
    ) -> PanelDraft {
        let style = preset.and_then(|preset| match draft.kind() {
            PanelKind::Dock => preset.profile.dock.as_ref(),
            PanelKind::Panel => preset.profile.panel.as_ref(),
        });
        let Some(style) = style else {
            return draft;
        };
        let mut shape;
        let style = if self.offers_cover_bars() {
            shape = style.clone();
            super::profiles::signature::shape_for_cover(&draft, &mut shape, self.islands_available);
            &shape
        } else {
            style
        };
        profiles::preview_panel_style(draft, style, self.islands_available)
    }

    /// Share the order used by Apply between the bar preview and widget
    /// placement. A look supplies defaults and explicit edits win.
    pub fn preview_bar(&self, draft: PanelDraft, preset: Option<&profiles::Preset>) -> PanelDraft {
        let installed = self.islands_available;
        let preset = preset.filter(|_| !self.keep_bars);
        let mut draft = self.look_bar(draft, preset);
        let kind = draft.kind();
        let bars = self.bars;
        let touched = self.bar_choices();
        match kind {
            PanelKind::Panel => {
                if touched.panel_shape {
                    draft.set_radius(bars.panel_shape.radius());
                }
                if touched.islands && self.islands_available {
                    let mut islands = draft.islands().known().cloned().unwrap_or_default();
                    islands.enabled = bars.islands;
                    islands.placement = dock_islands_core::Placement::Together;
                    draft.set_islands(islands);
                    if bars.islands {
                        draft.set_keep_style(true);
                    }
                    draft.set_floating(bars.islands);
                    draft.set_margin(if bars.islands { 6 } else { 0 });
                }
                if installed && self.center_panel() {
                    draft.center_panel_islands();
                }
            }
            PanelKind::Dock => {
                if touched.dock_shape {
                    draft.set_radius(bars.dock_shape.radius());
                }
                if touched.floating {
                    if bars.floating {
                        draft.set_keep_style(true);
                    }
                    draft.set_floating(bars.floating);
                    draft.set_margin(if bars.floating { 6 } else { 0 });
                }
                if touched.hides {
                    draft.set_autohide(bars.visibility);
                }
            }
        }
        draft
    }

    /// A package probe may return after a saved theme was restored. Refresh
    /// its preview once, without opting into a host switch or writing settings.
    pub(super) fn installation_changed(&mut self, available: bool) {
        if self.islands_available == available {
            return;
        }
        self.islands_available = available;
        if self.applied.is_some() {
            return;
        }
        let Ok(store) = DesktopStore::from_env() else {
            return;
        };
        self.applied_bars = Bars::current(&store, available);
        self.refresh_bars();
        self.capture_insets(Some(&store));
    }

    fn capture_insets(&mut self, store: Option<&DesktopStore>) {
        use crate::desktop::panels::{Anchor, PanelSize};
        let Some(store) = store else {
            return;
        };
        self.bar_insets.clear();
        let preset = self
            .look
            .filter(|_| !self.keep_bars)
            .and_then(profiles::preset);
        for kind in [PanelKind::Dock, PanelKind::Panel] {
            if let Ok(bar) = PanelDraft::load(store, kind) {
                let before = bar.reserved_thickness();
                let bar = self.preview_bar(bar, preset.as_ref());
                if self.uses_cover_bars() {
                    // Use the actual geometry for side bars and unavailable
                    // hosts. Those cannot adopt the horizontal cover layout.
                    match kind {
                        PanelKind::Panel if !self.touched.islands => {
                            self.bars.islands = self.islands_available
                                && bar.islands().known().is_some_and(|groups| groups.enabled);
                        }
                        PanelKind::Dock if !self.touched.floating => {
                            self.bars.floating = bar
                                .floating()
                                .known()
                                .copied()
                                .unwrap_or(self.applied_bars.floating);
                        }
                        _ => {}
                    }
                }
                if kind == PanelKind::Panel {
                    self.panel_span = match bar.extend().known() {
                        Some(false) => "Compact",
                        _ if bar.anchor().known().is_some_and(|a| !a.horizontal()) => "Full height",
                        _ => "Full width",
                    };
                }
                if !bar.listed() || bar.autohide().known() == Some(&AutoHide::Always) {
                    continue;
                }
                let edge = match bar.anchor().known().copied().unwrap_or(Anchor::Bottom) {
                    Anchor::Left => 0,
                    Anchor::Top => 1,
                    Anchor::Right => 2,
                    Anchor::Bottom => 3,
                };
                let thickness = bar
                    .size()
                    .known()
                    .cloned()
                    .unwrap_or(PanelSize::M)
                    .thickness() as f32
                    + bar.edge_padding() as f32;
                let target = bar
                    .output()
                    .known()
                    .cloned()
                    .unwrap_or(crate::desktop::panels::Output::All);
                let output = match &target {
                    crate::desktop::panels::Output::Name(name) => name.as_str(),
                    _ => "",
                };
                let reserved = super::profiles::signature::Reservation::of(&bar, output, before)
                    .map(|(_, space)| space)
                    .unwrap_or_default();
                self.bar_insets.push(BarInset {
                    target,
                    edge,
                    thickness,
                    reserved,
                });
            }
        }
    }
    /// The bars this setup starts from: the desktop's, with a chosen look on top.
    fn look_bars(&self) -> Bars {
        if self.keep_bars {
            return self.applied_bars;
        }
        match self.look.and_then(profiles::preset) {
            Some(preset) => self
                .applied_bars
                .with_look(&preset.profile, self.islands_available),
            None => self.applied_bars,
        }
    }

    fn refresh_bars(&mut self) {
        self.bars = self.look_bars().with_edits(self.bars, self.touched);
        self.bars.islands &= self.islands_available;
    }

    /// Choosing a look only stages it. Nothing reaches the desktop until Apply.
    fn choose_look(
        &mut self,
        id: &'static str,
        store: Option<&DesktopStore>,
        config: &crate::config::Config,
    ) -> Outcome {
        if self.look == Some(id) {
            return Outcome::None;
        }
        if store.is_none() {
            self.error = Some("Desktop settings are unavailable.".into());
            return Outcome::None;
        }
        if profiles::preset(id).is_none() {
            return Outcome::None;
        }
        // A look gives what its picture shows. Keeping the own layout, and
        // widgets or bars picked here, outlive the look they were chosen with.
        let keeps_layout = self.keeps_layout();
        let own_widgets = self.widgets.customized && !self.widgets.signature;
        let own_bars = self.offers_cover_bars() && self.keep_bars;
        self.look = Some(id);
        self.widgets.set_cover(None);
        self.restore_bar_choice();
        self.refresh_bars();
        // Measure this look beside the person's bars, not the last look's.
        self.capture_insets(store);
        let whole = !keeps_layout && self.offers_signature_layout();
        if whole {
            self.keep_before_cover = Some(self.keep_bars);
            self.keep_bars = own_bars;
            self.refresh_bars();
        }
        if !self.widgets.customized {
            let _ = self.handle(Message::UseSetupWidgets, store, config);
        }
        if whole && !own_widgets {
            self.widgets.set_cover(self.look);
        }
        Outcome::None
    }

    /// The look with the chosen dock and panel values on top of it.
    fn composed(
        &self,
        store: &DesktopStore,
        config: &crate::config::Config,
    ) -> Result<Option<Profile>, String> {
        let gap = self
            .look
            .and_then(profiles::preset)
            .and_then(|preset| preset.profile.panel?.islands)
            .map_or(14, |islands| islands.gap);
        let overlay = self
            .bars
            .profile(self.touched, self.islands_available, gap)?;
        let Some(preset) = self.look.and_then(profiles::preset) else {
            return Ok(overlay);
        };
        let base = {
            let bundled = crate::desktop::wallpaper::bundled_dir(store);
            let mut preset = profiles::fitted(preset, config, &bundled, self.islands_available);
            // The widgets step owns widget choices; they join the same change.
            preset.profile.widget_layout = None;
            if let Some(layout) = self.clock_layout() {
                layout.align_clock(&mut preset.profile, true);
            }
            if self.keep_bars {
                preset.profile.panel = None;
                preset.profile.dock = None;
            } else if self.uses_cover_bars() {
                for (kind, style) in [
                    (PanelKind::Panel, &mut preset.profile.panel),
                    (PanelKind::Dock, &mut preset.profile.dock),
                ] {
                    if let Some(style) = style {
                        let bar = PanelDraft::load(store, kind).map_err(|err| err.to_string())?;
                        super::profiles::signature::shape_for_cover(
                            &bar,
                            style,
                            self.islands_available,
                        );
                    }
                }
            }
            preset.profile
        };
        let mut record = serde_json::to_value(&base).map_err(|e| e.to_string())?;
        if let Some(overlay) = &overlay {
            let overlay = serde_json::to_value(overlay).map_err(|e| e.to_string())?;
            for part in ["panel", "dock"] {
                if let Some(values) = overlay[part].as_object() {
                    if !record[part].is_object() {
                        record[part] = json!({});
                    }
                    for (key, value) in values {
                        if !value.is_null() {
                            record[part][key] = value.clone();
                        }
                    }
                }
            }
        }
        profiles::import_local(record.to_string().as_bytes())
            .map(Some)
            .map_err(|error| error.to_string())
    }

    /// Every choice becomes one desktop change with one Undo. A failure writes
    /// nothing and stays on Review with its reason.
    fn apply_all(
        &mut self,
        store: Option<&DesktopStore>,
        config: &crate::config::Config,
    ) -> Outcome {
        let Some(store) = store else {
            self.error = Some("Desktop settings are unavailable.".into());
            return Outcome::None;
        };
        let lines = self.summary_lines(config);
        let result = (|| -> Result<Option<LatestChange>, String> {
            let plan = self.widget_plan(config);
            if let Some(error) = plan.error.clone() {
                return Err(error);
            }
            let mut widget = self.widgets.patch(&plan, &self.displays)?;
            if let Some(city) = self.selected_city() {
                let raw = widgets::raw()?;
                widget.set(
                    "/location",
                    crate::desktop::store::widget::get(&raw, "/location"),
                    Some(serde_json::to_value(city).map_err(|e| e.to_string())?),
                )?;
            }
            // A first setup shows where the edge menu is; one Undo takes
            // it back with the rest.
            if self.show_edge_handle && new_edge_menu(config) {
                let raw = widgets::raw()?;
                for (pointer, value) in crate::config::edge_menu::new_install() {
                    widget.set(
                        pointer,
                        crate::desktop::store::widget::get(&raw, pointer),
                        Some(value),
                    )?;
                }
            }
            match self.composed(store, config)? {
                Some(profile) => apply_with(
                    store,
                    &profile,
                    self.look.is_some(),
                    self.touched.islands.then_some(self.bars.islands),
                    self.center_panel(),
                    widget,
                ),
                None if widget.is_empty() => Ok(None),
                None => store
                    .apply_owned(
                        &crate::desktop::DesktopPatch::new(),
                        Some(&widget),
                        crate::desktop::Owner::Profile,
                        "Setup",
                    )
                    .map(Some)
                    .map_err(|e| e.to_string()),
            }
        })();
        match result {
            Ok(change) => {
                let changed = change.is_some();
                self.changes.extend(change);
                self.widgets_before_apply = self
                    .widgets
                    .has_changes()
                    .then(|| Box::new(self.widgets.clone()));
                if let Ok(raw) = widgets::raw() {
                    self.widgets.committed(&raw);
                }
                self.bars = Bars::current(store, self.islands_available);
                self.applied_bars = self.bars;
                self.applied = Some(Applied {
                    lines,
                    changed,
                    service_before: None,
                    started_islands: false,
                });
                self.go(Step::Done);
                Outcome::Applied {
                    changed,
                    startup: self.startup,
                }
            }
            Err(error) => {
                self.fail(error);
                Outcome::None
            }
        }
    }

    /// One short line per choice that Apply would change.
    pub fn summary_lines(&self, config: &crate::config::Config) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some(preset) = self.look.and_then(profiles::preset) {
            lines.push(format!("Look: {}", preset.profile.name));
            lines.extend(profiles::colors_line(preset.id));
        }
        if self.center_panel() || self.touched.any() || self.bars != self.applied_bars {
            let panel = if self.center_panel() {
                "centered Islands"
            } else if self.bars.islands {
                "Islands"
            } else {
                self.panel_span
            };
            lines.push(format!(
                "Panel: {panel}, {} corners. Dock: {} corners, {}",
                self.bars.panel_shape.title().to_lowercase(),
                self.bars.dock_shape.title().to_lowercase(),
                match self.bars.visibility {
                    AutoHide::Always => "auto-hide",
                    AutoHide::OnOverlap => "hides if covered",
                    AutoHide::Never => "always visible",
                }
            ));
        }
        let projected = self.widgets.config(config);
        let names = self.widgets.names(
            Widget::ALL
                .into_iter()
                .filter(|widget| projected.widget_selected(*widget)),
        );
        lines.push(if names.is_empty() {
            "Widgets: none".into()
        } else {
            format!("Widgets: {}", names.join(", "))
        });
        if let Some(city) = self.selected_city() {
            lines.push(format!("Weather city: {}", city.name));
        }
        if self.show_edge_handle && new_edge_menu(config) {
            lines.push("Edge menu: a handle on the right edge".into());
        }
        lines
    }

    /// Undoes the wizard's own changes, newest first, leaving anything else
    /// (a chosen city, an edit made elsewhere) alone. A change whose settings
    /// were edited since stays, and stays listed for another try.
    fn undo_all(&mut self, store: Option<&DesktopStore>) -> Outcome {
        let Some(store) = store else {
            return Outcome::None;
        };
        let any = !self.changes.is_empty();
        while let Some(change) = self.changes.last() {
            if let Err(error) = store.undo_change(change) {
                use crate::desktop::UserMessage;
                self.fail_with(
                    format!(
                        "{} Some of setup’s changes stay; undo them from Changes, Panel or Dock.",
                        error.user_message()
                    ),
                    error.to_string(),
                );
                break;
            }
            self.changes.pop();
        }
        // Restore the desktop, retaining only explicit edits for another try.
        if self.error.is_none() {
            self.applied_bars = Bars::current(store, self.islands_available);
            self.refresh_bars();
        }
        if any { Outcome::Changed } else { Outcome::None }
    }
}

/// Plans `profile` for all its parts and applies it, with `widget`, as one
/// change; the change's ID, for Undo. `keep_colors` keeps a look's colors from
/// being recomputed for the wallpaper it just set, as Setups does.
/// Whether setup gives the edge menu its first-setup handle: on a first
/// setup, while nobody has changed the menu.
pub(super) fn new_edge_menu(config: &crate::config::Config) -> bool {
    !config.onboarded && config.edge_menu.is_default()
}

fn apply_with(
    store: &DesktopStore,
    profile: &Profile,
    keep_colors: bool,
    islands_choice: Option<bool>,
    center_panel: bool,
    widget: crate::desktop::store::WidgetPatch,
) -> Result<Option<LatestChange>, String> {
    use crate::desktop::panels::PanelKind;
    let installed = profiles::Installed::discover(store);
    let selected = profile.domains().into_iter().collect();
    let options = profiles::PlanOptions {
        center_panel,
        ..Default::default()
    };
    let mut plan = profiles::plan_with(store, &installed, profile, &selected, options);
    if let Some(enabled) = islands_choice {
        plan.choose_islands(store, PanelKind::Panel, enabled)
            .map_err(|error| error.to_string())?;
    }
    plan.add_widget_patch(widget)?;
    if !plan.can_apply() {
        let blocked = plan.blocking_reasons();
        return if blocked.is_empty() {
            Ok(None)
        } else {
            Err(blocked.join(" "))
        };
    }
    if let Some(reason) = plan.recheck().into_iter().next() {
        return Err(reason);
    }
    let latest = profiles::apply(store, &plan).map_err(|error| error.to_string())?;
    if keep_colors {
        let _ = crate::desktop::wallpaper::automatic::keep_manual_colors(store);
    }
    Ok(Some(latest))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WID-04: only a first setup, on a menu nobody changed, gives the edge
    /// menu its visible handle; anyone who already set up keeps theirs.
    #[test]
    fn only_a_first_setup_of_an_untouched_menu_shows_the_edge_handle() {
        let mut config = crate::config::Config::default();
        assert!(new_edge_menu(&config));
        config.onboarded = true;
        assert!(!new_edge_menu(&config), "setup run again");
        config.onboarded = false;
        config.edge_menu.delay_ms = 400;
        assert!(!new_edge_menu(&config), "a menu someone changed");
        // What it writes is valid and reads back as a handle in the middle.
        let mut raw = serde_json::json!({});
        for (pointer, value) in crate::config::edge_menu::new_install() {
            let key = pointer.trim_start_matches("/edge_menu/");
            raw["edge_menu"][key] = value;
        }
        let menu: crate::config::edge_menu::EdgeMenu =
            serde_json::from_value(raw["edge_menu"].clone()).unwrap();
        assert!(menu.validate().is_ok());
        assert!(menu.handle);
        assert_eq!(menu.strip_margins(1000.), [250, 250]);
    }

    #[test]
    fn every_step_after_welcome_is_a_known_usage_count() {
        use crate::usage::counts::known_setup;
        let steps = [
            Step::Look,
            Step::Bars,
            Step::Widgets,
            Step::Arrange,
            Step::Weather,
            Step::Ready,
            Step::Done,
        ];
        for step in steps {
            assert!(known_setup(&format!("reached.{}", step.key())), "{step:?}");
        }
        assert!(
            !known_setup("reached.welcome"),
            "the welcome screen is counted as opened"
        );
        for step in [Step::Bars, Step::Widgets, Step::Arrange] {
            assert!(known_setup(&format!("skipped.{}", step.key())), "{step:?}");
        }
    }

    #[test]
    fn every_dock_and_panel_choice_is_a_valid_record() {
        for islands_available in [true, false] {
            for islands in [true, false] {
                for panel_shape in Shape::ALL {
                    for dock_shape in Shape::ALL {
                        for floating in [true, false] {
                            for visibility in AutoHide::ALL {
                                let bars = Bars {
                                    islands,
                                    panel_shape,
                                    dock_shape,
                                    floating,
                                    visibility,
                                };
                                let all = Touched {
                                    islands: true,
                                    panel_shape: true,
                                    dock_shape: true,
                                    floating: true,
                                    hides: true,
                                };
                                let record = bars.profile(all, islands_available, 12);
                                assert!(record.is_ok(), "{bars:?} {islands_available}: {record:?}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn only_the_choices_made_are_written() {
        let bars = Bars::starter(true);
        assert!(
            bars.profile(Touched::default(), true, 12)
                .unwrap()
                .is_none()
        );
        let only_hiding = Touched {
            hides: true,
            ..Default::default()
        };
        let profile = bars.profile(only_hiding, true, 12).unwrap().unwrap();
        assert!(profile.panel.is_none(), "the panel stays as it is");
        let dock = profile.dock.unwrap();
        assert!(dock.autohide.is_some());
        assert!(dock.border_radius.is_none() && dock.floating.is_none() && dock.margin.is_none());
    }
}

#[cfg(test)]
mod task2_tests {
    use super::*;

    #[test]
    fn ux_staged_islands_choice_is_independent_of_setup_colors() {
        for keep_colors in [false, true] {
            let f = crate::desktop::store::tests::Fixture::new(&format!(
                "ux-staged-islands-{keep_colors}"
            ));
            crate::desktop::islands::fixture_installed(&f.0);
            f.system("com.system76.CosmicPanel", "entries", "[\"Panel\"]");
            f.system("com.system76.CosmicPanel.Panel", "anchor", "Top");
            let path = f.0.join("config.json");
            std::fs::write(&path, "{}").unwrap();
            let store = f.store().with_app_config(path);
            for enabled in [true, false] {
                let mut bars = Bars::starter(enabled);
                bars.islands = enabled;
                let profile = bars
                    .profile(
                        Touched {
                            islands: true,
                            ..Default::default()
                        },
                        true,
                        12,
                    )
                    .unwrap()
                    .unwrap();
                apply_with(
                    &store,
                    &profile,
                    keep_colors,
                    Some(enabled),
                    false,
                    Default::default(),
                )
                .unwrap();
                let raw = store
                    .read_user(&crate::desktop::islands::key(
                        crate::desktop::panels::PanelKind::Panel,
                    ))
                    .unwrap()
                    .unwrap();
                assert_eq!(
                    raw.decode::<dock_islands_core::Settings>().unwrap().enabled,
                    enabled
                );
            }
        }
    }

    #[test]
    fn legacy_dock_visibility_keeps_the_actual_mode_unless_explicitly_changed() {
        let f = crate::desktop::store::tests::Fixture::new("legacy-setup-visibility");
        let store = f.store();
        let path = store.state_file(STATE_FILE).unwrap();
        let current = Bars {
            visibility: AutoHide::Always,
            ..Bars::starter(false)
        };
        let mut wizard = Wizard::new(false, current, false);
        wizard.keep_bars = false;
        wizard.step = Step::Bars;
        wizard.save(&store).unwrap();
        let mut state: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        state["bars"].as_object_mut().unwrap().remove("visibility");
        for (edited, hidden, expected) in [
            (false, true, AutoHide::Always),
            (true, true, AutoHide::OnOverlap),
            (true, false, AutoHide::Never),
        ] {
            state["bars"]["touched"][4] = json!(edited);
            state["bars"]["hides"] = json!(hidden);
            std::fs::write(&path, state.to_string()).unwrap();
            let resumed = Wizard::resume(&store, false, current, false).unwrap();
            assert_eq!(resumed.bars.visibility, expected);
            assert_eq!(resumed.bar_choices().hides, edited);
        }
    }

    #[test]
    fn ux_keep_current_bars_excludes_setup_bars_and_survives_resume() {
        let f = crate::desktop::store::tests::Fixture::new("ux-staged-keep-bars");
        let store = f.store();
        let bars = Bars::starter(false);
        let config = crate::config::Config::default();
        let mut wizard = Wizard::new(false, bars, false);
        wizard.look = Some("calm");
        wizard.keep_bars = false;
        assert!(
            wizard
                .composed(&store, &config)
                .unwrap()
                .unwrap()
                .dock
                .is_some()
        );
        wizard.handle(Message::KeepBars(true), Some(&store), &config);
        let profile = wizard.composed(&store, &config).unwrap().unwrap();
        assert!(profile.dock.is_none() && profile.panel.is_none());
        assert_eq!(wizard.bars, bars);
        wizard.save(&store).unwrap();
        let resumed = Wizard::resume(&store, false, bars, false).unwrap();
        assert!(resumed.keep_bars);
        let profile = resumed.composed(&store, &config).unwrap().unwrap();
        assert!(profile.dock.is_none() && profile.panel.is_none());
    }

    #[test]
    fn ux_already_matching_setup_is_a_successful_noop() {
        let f = crate::desktop::store::tests::Fixture::new("ux-staged-noop");
        f.system("com.system76.CosmicPanel", "entries", "[\"Dock\"]");
        f.system("com.system76.CosmicPanel.Dock", "anchor", "Bottom");
        f.user("com.system76.CosmicPanel.Dock", "padding", "4");
        let profile = profiles::import_local(
            json!({
                "format": "desktop-cards-profile", "version": profiles::VERSION,
                "name": "Already here", "dock": {"padding": 4}
            })
            .to_string()
            .as_bytes(),
        )
        .unwrap();
        assert!(
            apply_with(&f.store(), &profile, false, None, false, Default::default())
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn task2_explicit_wizard_islands_choice_is_saved_for_disabled_installation() {
        let f = crate::desktop::store::tests::Fixture::new("wizard-disabled-installation");
        crate::desktop::islands::fixture_installed(&f.0);
        f.system("com.system76.CosmicPanel", "entries", "[\"Panel\"]");
        f.system("com.system76.CosmicPanel.Panel", "anchor", "Top");
        let path = f.0.join("config.json");
        std::fs::write(&path, "{}").unwrap();
        let store = f.store().with_app_config(path);
        let profile = Bars::starter(true)
            .profile(
                Touched {
                    islands: true,
                    ..Default::default()
                },
                true,
                12,
            )
            .unwrap()
            .unwrap();
        apply_with(
            &store,
            &profile,
            false,
            Some(true),
            false,
            Default::default(),
        )
        .unwrap();
        let raw = store
            .read_user(&crate::desktop::islands::key(
                crate::desktop::panels::PanelKind::Panel,
            ))
            .unwrap()
            .unwrap();
        assert!(raw.decode::<dock_islands_core::Settings>().unwrap().enabled);
    }
}

/// Resolve keyboard reorder against the actually focused native button, not
/// the last clicked row. Tab traversal and pointer selection can differ.
#[derive(Default)]
pub struct FocusedWidget(Option<String>);
impl cosmic::iced::advanced::widget::Operation<String> for FocusedWidget {
    fn traverse(
        &mut self,
        operate: &mut dyn FnMut(&mut dyn cosmic::iced::advanced::widget::Operation<String>),
    ) {
        operate(self);
    }
    fn focusable(
        &mut self,
        id: Option<&cosmic::widget::Id>,
        _: cosmic::iced::Rectangle,
        state: &mut dyn cosmic::iced::advanced::widget::operation::Focusable,
    ) {
        if state.is_focused() {
            for widget in Widget::ALL {
                for prefix in ["wizard-order-", "wizard-up-", "wizard-down-"] {
                    if id
                        == Some(&cosmic::widget::Id::new(format!(
                            "{prefix}{}",
                            widget.key()
                        )))
                    {
                        self.0 = Some(widget.key().into());
                    }
                }
            }
        }
    }
    fn finish(&self) -> cosmic::iced::advanced::widget::operation::Outcome<String> {
        self.0.clone().map_or(
            cosmic::iced::advanced::widget::operation::Outcome::None,
            cosmic::iced::advanced::widget::operation::Outcome::Some,
        )
    }
}
