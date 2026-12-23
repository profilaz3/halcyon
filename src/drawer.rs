use crate::transition::easing::Segment;
use cosmic::iced::Point;
use std::time::{Duration, Instant};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Widget {
    Calendar,
    Projects,
    Devbox,
    Weather,
    Clock,
    Glance,
    /// Desktop tools: optional, free-floating, off until chosen.
    Music,
    Notes,
    Focus,
    Devices,
    /// The phone's latest text messages, through KDE Connect.
    Messages,
    Markets,
    Folder,
    /// Values from JSON files the person chooses (ADR 0015).
    Tiles,
    Mixer,
    Storage,
    Github,
    Network,
    Clipboard,
    Countdown,
    Habits,
    Briefing,
    QuickLaunch,
    Scratchpad,
}
impl Widget {
    pub const ALL: [Self; 24] = [
        Self::Calendar,
        Self::Projects,
        Self::Devbox,
        Self::Weather,
        Self::Clock,
        Self::Glance,
        Self::Music,
        Self::Notes,
        Self::Focus,
        Self::Devices,
        Self::Messages,
        Self::Markets,
        Self::Folder,
        Self::Tiles,
        Self::Mixer,
        Self::Storage,
        Self::Github,
        Self::Network,
        Self::Clipboard,
        Self::Countdown,
        Self::Habits,
        Self::Briefing,
        Self::QuickLaunch,
        Self::Scratchpad,
    ];
    /// The widgets that existed before desktop tools; their surfaces share
    /// one geometry and are recreated together.
    pub const BASE: [Self; 6] = [
        Self::Calendar,
        Self::Projects,
        Self::Devbox,
        Self::Weather,
        Self::Clock,
        Self::Glance,
    ];
    pub const CARDS: [Self; 4] = [Self::Calendar, Self::Projects, Self::Devbox, Self::Weather];
    /// Tools keep their visibility in their own config section (like Glance)
    /// and have a surface of their own while shown, placed freely.
    pub const TOOLS: [Self; 18] = [
        Self::Music,
        Self::Notes,
        Self::Focus,
        Self::Devices,
        Self::Messages,
        Self::Markets,
        Self::Folder,
        Self::Tiles,
        Self::Mixer,
        Self::Storage,
        Self::Github,
        Self::Network,
        Self::Clipboard,
        Self::Countdown,
        Self::Habits,
        Self::Briefing,
        Self::QuickLaunch,
        Self::Scratchpad,
    ];
    /// Every widget past the daily ones, as Settings lists them under More
    /// widgets: on the Widgets page and in setup.
    pub const MORE: [Self; 20] = [
        Self::Devbox,
        Self::Projects,
        Self::Music,
        Self::Notes,
        Self::Focus,
        Self::Devices,
        Self::Messages,
        Self::Markets,
        Self::Folder,
        Self::Tiles,
        Self::Mixer,
        Self::Storage,
        Self::Github,
        Self::Network,
        Self::Clipboard,
        Self::Countdown,
        Self::Habits,
        Self::Briefing,
        Self::QuickLaunch,
        Self::Scratchpad,
    ];
    pub const PERSONAL: [Self; 10] = [
        Self::Mixer,
        Self::Storage,
        Self::Github,
        Self::Network,
        Self::Clipboard,
        Self::Countdown,
        Self::Habits,
        Self::Briefing,
        Self::QuickLaunch,
        Self::Scratchpad,
    ];
    pub fn is_tool(self) -> bool {
        Self::TOOLS.contains(&self)
    }
    /// Placed by their own position in every layout mode, so moving one
    /// never turns the default arrangement into a custom one.
    pub fn floating(self) -> bool {
        self == Self::Glance || self.is_tool()
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::Calendar => "calendar",
            Self::Projects => "projects",
            Self::Devbox => "devbox",
            Self::Weather => "weather",
            Self::Clock => "clock",
            Self::Glance => "glance",
            Self::Music => "music",
            Self::Notes => "notes",
            Self::Focus => "focus",
            Self::Devices => "devices",
            Self::Messages => "messages",
            Self::Markets => "markets",
            Self::Folder => "folder",
            Self::Tiles => "tiles",
            Self::Mixer => "mixer",
            Self::Storage => "storage",
            Self::Github => "github",
            Self::Network => "network",
            Self::Clipboard => "clipboard",
            Self::Countdown => "countdown",
            Self::Habits => "habits",
            Self::Briefing => "briefing",
            Self::QuickLaunch => "quick_launch",
            Self::Scratchpad => "scratchpad",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Calendar => "Calendar",
            Self::Projects => "Projects",
            Self::Devbox => "System monitor",
            Self::Weather => "Weather",
            Self::Clock => "Clock",
            Self::Glance => "Daily overview",
            Self::Music => "Music",
            Self::Notes => "Notes",
            Self::Focus => "Focus timer",
            Self::Devices => "Devices",
            Self::Messages => "Messages",
            Self::Markets => "Markets",
            Self::Folder => "Folder",
            Self::Tiles => "Data tiles",
            Self::Mixer => "Audio mixer",
            Self::Storage => "Storage",
            Self::Github => "GitHub",
            Self::Network => "Network",
            Self::Clipboard => "Clipboard",
            Self::Countdown => "Countdown",
            Self::Habits => "Habits",
            Self::Briefing => "Daily Briefing",
            Self::QuickLaunch => "Quick Launch",
            Self::Scratchpad => "Scratchpad",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Self::Calendar => "x-office-calendar-symbolic",
            Self::Projects => "folder-symbolic",
            Self::Devbox => "utilities-system-monitor-symbolic",
            Self::Weather => "weather-few-clouds-symbolic",
            Self::Clock => "preferences-system-time-symbolic",
            Self::Glance => "view-grid-symbolic",
            Self::Music => "audio-x-generic-symbolic",
            Self::Notes => "accessories-text-editor-symbolic",
            Self::Focus => "alarm-symbolic",
            Self::Devices => "bluetooth-symbolic",
            Self::Messages => "chat-symbolic",
            Self::Markets => "utilities-system-monitor-symbolic",
            Self::Folder => "folder-symbolic",
            Self::Tiles => "x-office-spreadsheet-symbolic",
            Self::Mixer => "audio-volume-high-symbolic",
            Self::Storage => "drive-harddisk-symbolic",
            Self::Github => "utilities-terminal-symbolic",
            Self::Network => "network-wireless-symbolic",
            Self::Clipboard => "edit-paste-symbolic",
            Self::Countdown => "alarm-symbolic",
            Self::Habits => "emblem-ok-symbolic",
            Self::Briefing => "x-office-document-symbolic",
            Self::QuickLaunch => "view-app-grid-symbolic",
            Self::Scratchpad => "edit-paste-symbolic",
        }
    }
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|widget| widget.key() == key)
    }
}

pub const SIDEBAR_WIDTH: u32 = 212;
/// The built-in menu keeps its controls visible while Other widgets scrolls.
pub const SIDEBAR_HEIGHT: u32 = 702;
/// The rail's layout, top down; `FIRST_ROW` is where the draggable rows
/// start, so a pointer position maps to a row.
pub const RAIL_PADDING: f32 = 12.;
pub const HEADER: f32 = 40.;
pub const HEADER_GAP: f32 = 12.;
pub const SECTION_LABEL: f32 = 16.;
pub const LABEL_GAP: f32 = 6.;
pub const FIRST_ROW: f32 = RAIL_PADDING + HEADER + HEADER_GAP + SECTION_LABEL + LABEL_GAP;
pub const ROW_STEP: f32 = 42.;
pub const ROW_HEIGHT: f32 = 40.;
pub const CARD_GAP: f32 = 14.;
pub const EDGE_DWELL: Duration = Duration::from_secs(1);
/// How far past the edge a hidden menu waits, beyond its own width.
const HIDDEN_PAST: i32 = 8;

pub struct Sidebar {
    pub visible: bool,
    pub hovered: bool,
    pub edge_hovered: bool,
    pub progress: f32,
    pub pointer: Point,
    pub drag: Option<ReorderDrag>,
    /// Opened from the keyboard (`halcyon --toggle drawer`): the row the
    /// keyboard is on. The menu holds the keyboard only then.
    pub focus: Option<usize>,
    /// How long the pointer rests on the edge strip before the menu opens;
    /// `None` when only a click on the strip opens it.
    pub dwell: Option<Duration>,
    /// The menu surface's width, which it slides out of sight by.
    pub width: u32,
    pub duration: Duration,
    dismiss_at: Option<Instant>,
    reveal_at: Option<Instant>,
    slide: Option<Segment>,
}
impl Sidebar {
    pub fn new() -> Self {
        Self {
            visible: false,
            hovered: false,
            edge_hovered: false,
            progress: 0.,
            pointer: Point::ORIGIN,
            drag: None,
            focus: None,
            dwell: Some(EDGE_DWELL),
            width: SIDEBAR_WIDTH,
            duration: crate::config::edge_menu::Speed::default().duration(),
            dismiss_at: None,
            reveal_at: None,
            slide: None,
        }
    }
    fn slide_to(&mut self, visible: bool, now: Instant) {
        if self.visible != visible {
            self.visible = visible;
            self.slide = Some(Segment::reveal(self.progress, visible, now, self.duration));
        }
    }
    pub fn show(&mut self, now: Instant) {
        self.slide_to(true, now);
        self.dismiss_at = None;
        self.reveal_at = None;
    }
    /// Shows the menu for `time`, then lets it slide away unless the
    /// pointer is on it.
    pub fn show_briefly(&mut self, now: Instant, time: Duration) {
        self.show(now);
        self.dismiss_at = Some(now + time);
    }
    pub fn hide(&mut self) {
        self.slide_to(false, Instant::now());
        self.focus = None;
        self.dismiss_at = None;
        self.reveal_at = None;
    }
    pub fn hover(&mut self, edge: bool, entered: bool, now: Instant) {
        if edge {
            let was_hovered = self.edge_hovered;
            self.edge_hovered = entered;
            if !entered {
                self.reveal_at = None;
            } else if !self.visible {
                if !was_hovered && let Some(dwell) = self.dwell {
                    self.reveal_at = Some(now + dwell);
                }
                self.dismiss_at = None;
                return;
            }
        } else {
            self.hovered = entered;
        }
        if entered && (self.visible || self.progress > 0.) {
            self.show(now);
        } else {
            self.dismiss_if_outside(now);
        }
    }
    /// Stops a reveal the pointer started on the edge strip. It starts
    /// again only once the pointer leaves the strip and comes back.
    pub fn cancel_reveal(&mut self) {
        self.reveal_at = None;
    }
    pub fn dismiss_if_outside(&mut self, now: Instant) {
        if !self.hovered
            && !self.edge_hovered
            && self.drag.is_none()
            && (self.visible || self.progress > 0.)
        {
            self.dismiss_at = Some(now + Duration::from_millis(400));
        }
    }
    /// Whether the rail needs its surface: shown, sliding, or holding a
    /// drag. Fully hidden, it draws nothing.
    pub fn needs_surface(&self) -> bool {
        self.visible || self.progress > 0. || self.drag.is_some()
    }
    pub fn animating(&self) -> bool {
        self.progress != if self.visible { 1. } else { 0. }
    }
    pub fn next_transition(&self) -> Option<Instant> {
        self.dismiss_at.into_iter().chain(self.reveal_at).min()
    }
    /// Advances reveal/dismissal and the slide. `slide`: off, the sidebar
    /// is fully shown or hidden on the first frame.
    pub fn tick(&mut self, now: Instant, slide: bool) {
        if self.reveal_at.is_some_and(|at| now >= at) {
            self.reveal_at = None;
            if self.edge_hovered {
                self.show(now);
            }
        }
        if self.dismiss_at.is_some_and(|at| now >= at) {
            self.dismiss_at = None;
            if !self.hovered && !self.edge_hovered && self.drag.is_none() {
                self.slide_to(false, now);
                self.focus = None;
            }
        }
        let target = if self.visible { 1. } else { 0. };
        if !slide || self.progress == target {
            self.slide = None;
        }
        self.progress = self.slide.map_or(target, |s| s.at(now));
        if self.progress == target {
            self.slide = None;
        }
    }
    pub fn margin(&self) -> i32 {
        let hidden = -(self.width as i32) - HIDDEN_PAST;
        (hidden as f32 * (1. - self.progress)).round() as i32
    }
}

/// A place the keyboard can be in the open edge menu, top down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawerItem {
    /// "Show widgets", first in the menu while every widget is hidden.
    ShowWidgets,
    Widget(Widget),
    Arrange,
    Settings,
    /// Opens the menu's page in Settings.
    Customize,
    /// The customized menu's item at this index of its list.
    Entry(usize),
}
/// What a key does in the open edge menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawerKey {
    Next,
    Previous,
    Activate,
    Interact,
    MoveUp,
    MoveDown,
    Close,
}
impl DrawerKey {
    pub fn from_key(
        key: &cosmic::iced::keyboard::Key,
        modifiers: cosmic::iced::keyboard::Modifiers,
    ) -> Option<Self> {
        use cosmic::iced::keyboard::{Key, key::Named};
        Some(match key {
            Key::Named(Named::Escape) => Self::Close,
            Key::Named(Named::ArrowUp) if modifiers.alt() => Self::MoveUp,
            Key::Named(Named::ArrowDown) if modifiers.alt() => Self::MoveDown,
            Key::Named(Named::Tab) if modifiers.shift() => Self::Previous,
            Key::Named(Named::Tab | Named::ArrowDown) => Self::Next,
            Key::Named(Named::ArrowUp | Named::ArrowLeft) => Self::Previous,
            Key::Named(Named::ArrowRight) => Self::Next,
            Key::Named(Named::Enter) if modifiers.shift() => Self::Interact,
            Key::Named(Named::Enter) => Self::Activate,
            Key::Character(c) if c.as_str() == " " => Self::Activate,
            _ => return None,
        })
    }
}

pub struct ReorderDrag {
    pub widget: Widget,
    pub original_order: Vec<Widget>,
    pub moved: bool,
    start: Point,
}
impl ReorderDrag {
    pub fn new(widget: Widget, order: Vec<Widget>, start: Point) -> Self {
        Self {
            widget,
            original_order: order,
            start,
            moved: false,
        }
    }
    pub fn preview(&mut self, point: Point, order: &mut Vec<Widget>) {
        self.moved |= point.distance(self.start) > 6.;
        if !self.moved || !(0. ..=SIDEBAR_WIDTH as f32).contains(&point.x) {
            return;
        }
        let Some(from) = order.iter().position(|w| *w == self.widget) else {
            return;
        };
        let to = ((point.y - FIRST_ROW) / ROW_STEP)
            .floor()
            .clamp(0., (order.len() - 1) as f32) as usize;
        if from != to {
            let item = order.remove(from);
            order.insert(to, item);
        }
    }
    pub fn finish(self, point: Point, order: Vec<Widget>) -> DragResult {
        let inside = (0. ..=SIDEBAR_WIDTH as f32).contains(&point.x)
            && (0. ..=SIDEBAR_HEIGHT as f32).contains(&point.y);
        if !inside {
            return DragResult::Cancel(self.original_order);
        }
        if self.moved {
            return DragResult::Reorder(order);
        }
        let index = self
            .original_order
            .iter()
            .position(|w| *w == self.widget)
            .unwrap_or(0);
        let row_y = point.y - FIRST_ROW - index as f32 * ROW_STEP;
        if (0. ..=ROW_HEIGHT).contains(&row_y) {
            DragResult::Click(self.widget)
        } else {
            DragResult::Cancel(self.original_order)
        }
    }
}
#[derive(Debug, PartialEq)]
pub enum DragResult {
    Click(Widget),
    Reorder(Vec<Widget>),
    Cancel(Vec<Widget>),
}

/// One card of the right column as the column budgets it: the height it
/// wants, and the least it gives up to before anything else has to shrink.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColumnCard {
    pub widget: Widget,
    pub wanted: f32,
    /// A list that scrolls, or a card with little to show (Weather before
    /// a city is chosen), goes down to this first. A card sized to its
    /// content (System monitor, Weather with a reading) has `wanted` here.
    pub least: f32,
}
/// The least a list that scrolls keeps while other cards need the room.
pub const PROJECTS_LEAST: f32 = 150.;

impl ColumnCard {
    /// The running desktop and the first preview must give up space in
    /// the same order, even before the first measurements are published.
    pub fn automatic(widget: Widget, height: f32, empty_weather: bool) -> Self {
        let wanted = if widget == Widget::Projects {
            height.min(300.)
        } else {
            height
        };
        let least = match widget {
            Widget::Projects => wanted.min(PROJECTS_LEAST),
            // The title and city shortcut fit in a short Weather card.
            Widget::Weather if empty_weather => 96.,
            _ => wanted,
        };
        Self {
            widget,
            wanted,
            least,
        }
    }
}

/// Budgets the right-column card heights. When the column is too tall for
/// `available`, cards that scroll or have little to show shrink first,
/// toward their least; only when none of them has room left to give does
/// every card shrink by the same ratio. The stack is centered on the
/// desktop.
pub fn fit_column(cards: &[ColumnCard], available: f32) -> Vec<(Widget, f32)> {
    let gaps = cards.len().saturating_sub(1) as f32 * CARD_GAP;
    let room = (available - gaps).max(0.);
    let least = |card: &ColumnCard| card.least.clamp(0., card.wanted.max(0.));
    let wanted: f32 = cards.iter().map(|card| card.wanted).sum();
    if wanted <= room {
        return cards
            .iter()
            .map(|card| (card.widget, card.wanted))
            .collect();
    }
    let over = wanted - room;
    let give: f32 = cards.iter().map(|card| card.wanted - least(card)).sum();
    if over <= give {
        let share = over / give;
        return cards
            .iter()
            .map(|card| {
                (
                    card.widget,
                    card.wanted - (card.wanted - least(card)) * share,
                )
            })
            .collect();
    }
    let floor: f32 = cards.iter().map(least).sum();
    let scale = room / floor.max(1.);
    cards
        .iter()
        .map(|card| (card.widget, least(card) * scale))
        .collect()
}
/// The column at its old fixed heights, for tests.
#[cfg(test)]
pub fn card_layout(widgets: &[Widget], available: f32) -> Vec<(Widget, f32)> {
    let cards: Vec<ColumnCard> = widgets
        .iter()
        .map(|&widget| {
            let wanted = match widget {
                Widget::Projects => 300.,
                Widget::Devbox => 172.,
                Widget::Weather => crate::widget_presentation::WEATHER_SIZE[1],
                _ => 0.,
            };
            ColumnCard {
                widget,
                wanted,
                least: if widget == Widget::Projects {
                    PROJECTS_LEAST
                } else {
                    wanted
                },
            }
        })
        .collect();
    fit_column(&cards, available)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slide_reverses_in_place_and_repeated_entry_does_not_extend_it() {
        let now = Instant::now();
        for speed in crate::config::edge_menu::Speed::ALL {
            let mut sidebar = Sidebar::new();
            sidebar.duration = speed.duration();
            sidebar.show(now);
            let mid = now + sidebar.duration / 3;
            sidebar.tick(mid, true);
            let seen = sidebar.progress;
            assert!(seen > 0. && seen < 1.);
            sidebar.slide_to(false, mid);
            sidebar.tick(mid, true);
            assert_eq!(sidebar.progress, seen);
            sidebar.tick(mid + sidebar.duration / 6, true);
            assert!(sidebar.progress < seen);
            sidebar.show(mid + sidebar.duration / 6);
            sidebar.show(mid + sidebar.duration);
            sidebar.tick(mid + sidebar.duration * 7 / 6, true);
            assert_eq!(sidebar.progress, 1.);
            assert!(!sidebar.animating());
            sidebar.hide();
            sidebar.tick(now + Duration::from_secs(5), true);
            assert_eq!(sidebar.progress, 0.);
            assert!(!sidebar.needs_surface());
        }
    }
    #[test]
    fn edge_dwell_and_dismissal_wait_without_animation_frames() {
        let now = Instant::now();
        let mut sidebar = Sidebar::new();
        sidebar.hover(true, true, now);
        assert!(!sidebar.animating());
        assert_eq!(sidebar.next_transition(), Some(now + EDGE_DWELL));
        sidebar.tick(now + EDGE_DWELL, true);
        assert!(sidebar.visible && sidebar.animating());
        assert!(sidebar.next_transition().is_none());

        // Once the panel has settled, its dismissal grace period also sleeps.
        sidebar.progress = 1.;
        let leave = now + Duration::from_secs(2);
        sidebar.hover(true, false, leave);
        assert!(!sidebar.animating());
        assert_eq!(
            sidebar.next_transition(),
            Some(leave + Duration::from_millis(400))
        );
        sidebar.tick(leave + Duration::from_millis(400), true);
        assert!(!sidebar.visible && sidebar.animating());
        assert!(sidebar.next_transition().is_none());
    }
    #[test]
    fn without_the_slide_the_sidebar_shows_and_hides_on_one_frame() {
        let now = Instant::now();
        let mut sidebar = Sidebar::new();
        sidebar.hover(true, true, now);
        sidebar.tick(now + EDGE_DWELL, false);
        assert!(sidebar.visible && !sidebar.animating());
        assert_eq!(sidebar.margin(), 0);
        let leave = now + Duration::from_secs(2);
        sidebar.hover(true, false, leave);
        sidebar.tick(leave + Duration::from_millis(400), false);
        assert!(!sidebar.visible && !sidebar.animating());
        assert!(sidebar.margin() < -(SIDEBAR_WIDTH as i32));
    }
    #[test]
    fn edge_requires_a_full_second_then_leaving_hides_the_sidebar() {
        let now = Instant::now();
        let mut sidebar = Sidebar::new();
        assert!(sidebar.margin() < -(SIDEBAR_WIDTH as i32));
        sidebar.hover(true, true, now);
        sidebar.tick(now + Duration::from_millis(999), true);
        assert!(!sidebar.visible);
        assert_eq!(sidebar.progress, 0.);
        // Repeated motion on the edge must not reset the dwell timer.
        sidebar.hover(true, true, now + Duration::from_millis(999));
        sidebar.tick(now + Duration::from_secs(1), true);
        assert!(sidebar.visible);
        sidebar.hover(false, true, now + Duration::from_millis(1100));
        sidebar.hover(true, false, now + Duration::from_millis(1100));
        sidebar.tick(now + Duration::from_millis(1200), true);
        assert!(sidebar.visible);
        sidebar.hover(false, false, now + Duration::from_millis(1200));
        for step in 1..=60 {
            sidebar.tick(now + Duration::from_millis(1200 + step * 16), true);
        }
        assert!(!sidebar.visible);
        assert!(sidebar.margin() < -(SIDEBAR_WIDTH as i32));
        assert!(!sidebar.animating());
    }
    #[test]
    fn click_only_never_opens_on_hover_and_the_delay_is_the_setting() {
        let now = Instant::now();
        let mut sidebar = Sidebar::new();
        sidebar.dwell = None;
        sidebar.hover(true, true, now);
        sidebar.tick(now + Duration::from_secs(10), true);
        assert!(!sidebar.visible, "click only");
        sidebar.dwell = Some(Duration::from_millis(250));
        sidebar.hover(true, false, now);
        sidebar.hover(true, true, now);
        sidebar.tick(now + Duration::from_millis(249), true);
        assert!(!sidebar.visible);
        sidebar.tick(now + Duration::from_millis(250), true);
        assert!(sidebar.visible);
    }
    #[test]
    fn brief_edge_visits_cancel_and_reentry_starts_a_new_second() {
        let now = Instant::now();
        let mut sidebar = Sidebar::new();
        sidebar.hover(true, true, now);
        sidebar.hover(true, false, now + Duration::from_millis(900));
        sidebar.tick(now + Duration::from_secs(2), true);
        assert!(!sidebar.visible);
        assert_eq!(sidebar.progress, 0.);
        assert!(!sidebar.animating());
        sidebar.hover(true, true, now + Duration::from_secs(3));
        sidebar.tick(now + Duration::from_millis(3999), true);
        assert!(!sidebar.visible);
        sidebar.tick(now + Duration::from_secs(4), true);
        assert!(sidebar.visible);
        sidebar.hide();
        sidebar.tick(now + Duration::from_secs(5), true);
        assert!(!sidebar.visible);
    }
    #[test]
    fn dragging_reorders_without_toggling_and_outside_drop_cancels() {
        let original = vec![Widget::Weather, Widget::Devbox, Widget::Projects];
        let start = Point::new(70., FIRST_ROW + 20.);
        let mut drag = ReorderDrag::new(Widget::Weather, original.clone(), start);
        let mut order = original.clone();
        let end = Point::new(70., FIRST_ROW + ROW_STEP * 2. + 20.);
        drag.preview(end, &mut order);
        assert_eq!(order.last(), Some(&Widget::Weather));
        assert_eq!(drag.finish(end, order.clone()), DragResult::Reorder(order));
        let mut drag = ReorderDrag::new(Widget::Weather, original.clone(), start);
        let mut order = original.clone();
        drag.preview(end, &mut order);
        assert_eq!(
            drag.finish(Point::new(-25., end.y), order),
            DragResult::Cancel(original)
        );
    }
    #[test]
    fn small_pointer_jitter_is_a_click() {
        let start = Point::new(70., FIRST_ROW + 20.);
        let mut order = vec![Widget::Weather, Widget::Devbox, Widget::Projects];
        let mut drag = ReorderDrag::new(Widget::Weather, order.clone(), start);
        let end = Point::new(72., start.y + 2.);
        drag.preview(end, &mut order);
        assert_eq!(drag.finish(end, order), DragResult::Click(Widget::Weather));
    }
    #[test]
    fn a_short_column_shrinks_lists_and_empty_cards_before_content_sized_ones() {
        let card = |widget, wanted, least| ColumnCard {
            widget,
            wanted,
            least,
        };
        let cards = [
            card(Widget::Weather, 180., 100.),
            card(Widget::Devbox, 330., 330.),
            card(Widget::Projects, 300., PROJECTS_LEAST),
        ];
        // Room for everything: nothing shrinks.
        let roomy = fit_column(&cards, 900.);
        assert_eq!(roomy, cards.map(|c| (c.widget, c.wanted)));
        // A little short: the System monitor keeps all of its rows while
        // Weather without a city and the Projects list give the room.
        let short = fit_column(&cards, 672.);
        let height =
            |layout: &[(Widget, f32)], widget| layout.iter().find(|(w, _)| *w == widget).unwrap().1;
        assert_eq!(height(&short, Widget::Devbox), 330.);
        assert!(height(&short, Widget::Weather) < 180.);
        assert!(height(&short, Widget::Projects) < 300.);
        assert!(height(&short, Widget::Weather) >= 100.);
        assert!(height(&short, Widget::Projects) >= PROJECTS_LEAST);
        let total =
            |layout: &[(Widget, f32)]| layout.iter().map(|(_, h)| h).sum::<f32>() + CARD_GAP * 2.;
        assert!((total(&short) - 672.).abs() < 0.01);
        // Far too short: only then does everything shrink, and it still fits.
        let tiny = fit_column(&cards, 400.);
        assert!(height(&tiny, Widget::Devbox) < 330.);
        assert!(total(&tiny) <= 400.01);
    }
    #[test]
    fn all_cards_fit_and_reordering_does_not_change_their_heights() {
        for height in [384., 624., 984., 1344.] {
            let mut order = vec![Widget::Weather, Widget::Devbox, Widget::Projects];
            let before = card_layout(&order, height);
            assert!(before.iter().map(|(_, h)| h).sum::<f32>() + CARD_GAP * 2. <= height + 0.01);
            order.reverse();
            let after = card_layout(&order, height);
            for (widget, h) in before {
                assert_eq!(after.iter().find(|(w, _)| *w == widget).unwrap().1, h);
            }
        }
    }
}
