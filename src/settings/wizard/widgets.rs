//! Bounded onboarding draft. Preview and commit share this placement plan.
use crate::desktop::store::widget::{self, WidgetGroup, WidgetPatch};
use crate::settings::profiles::signature;
use crate::{config::Config, displays::Registry, drawer::Widget, layout_state::Snapshot};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The daily widgets, then [`Widget::MORE`] (a test keeps them together).
pub const CHOICES: [Widget; 23] = [
    Widget::Clock,
    Widget::Weather,
    Widget::Calendar,
    Widget::Devbox,
    Widget::Notes,
    Widget::Focus,
    Widget::Music,
    Widget::Projects,
    Widget::Devices,
    Widget::Messages,
    Widget::Markets,
    Widget::Folder,
    Widget::Tiles,
    Widget::Mixer,
    Widget::Storage,
    Widget::Github,
    Widget::Network,
    Widget::Clipboard,
    Widget::Countdown,
    Widget::Habits,
    Widget::Briefing,
    Widget::QuickLaunch,
    Widget::Scratchpad,
];
const DAILY: [Widget; 3] = [Widget::Clock, Widget::Weather, Widget::Calendar];

/// Shortcuts to ordinary widget choices. No mode or preset is saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Set {
    Today,
    Focus,
    System,
}

impl Set {
    pub const ALL: [Self; 3] = [Self::Today, Self::Focus, Self::System];

    pub fn title(self) -> &'static str {
        match self {
            Self::Today => "Today",
            Self::Focus => "Focus",
            Self::System => "System",
        }
    }

    pub fn widgets(self) -> [Widget; 3] {
        match self {
            Self::Today => DAILY,
            Self::Focus => [Widget::Clock, Widget::Focus, Widget::Notes],
            Self::System => [Widget::Devbox, Widget::Storage, Widget::Network],
        }
    }
}

const VISIBILITY: [&str; 25] = [
    "/widgets_visible",
    "/enabled_widgets",
    "/glance/enabled",
    "/glance/initialized",
    "/glance/show_clock",
    "/glance/show_weather",
    "/glance/show_calendar",
    "/music/enabled",
    "/notes/enabled",
    "/focus/enabled",
    "/devices/enabled",
    "/messages/enabled",
    "/markets/enabled",
    "/folder/enabled",
    "/tiles/enabled",
    "/mixer/enabled",
    "/storage/enabled",
    "/github/enabled",
    "/network/enabled",
    "/clipboard/enabled",
    "/countdown/enabled",
    "/habits/enabled",
    "/briefing/enabled",
    "/quick_launch/enabled",
    "/scratchpad/enabled",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    pub selected: Vec<String>,
    pub grouped: bool,
    pub order: Vec<String>,
    pub setup_order: Vec<String>,
    pub customized: bool,
    pub pending: bool,
    /// An overlay on the manual choices. Removing it restores the exact
    /// selection, grouping and ordering without fetching a new baseline.
    #[serde(default)]
    pub signature: bool,
    /// Derived from the saved look on resume. Keep the original boolean on disk
    /// so old drafts still restore their manual choices when switched off.
    #[serde(skip)]
    cover: Option<&'static str>,
    /// Keep the pictured slots when the user adds or removes a widget.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    placement_theme: Option<String>,
    pub arranged: bool,
    #[serde(default)]
    pub arranged_on: Vec<String>,
    #[serde(skip)]
    pub target: String,
    pub display: Option<String>,
    // Read the old boolean only to migrate saved drafts once on resume.
    #[serde(default, skip_serializing)]
    pub move_here: bool,
    #[serde(default)]
    pub destinations: BTreeMap<String, Option<String>>,
    baseline: Value,
    #[serde(skip)]
    pub focused: Option<String>,
    #[serde(skip)]
    pub dragging: Option<String>,
    #[serde(skip)]
    pub over: Option<String>,
    #[serde(skip)]
    undo: Option<Box<Draft>>,
}

#[derive(Clone)]
pub struct Plan {
    pub config: Config,
    pub snapshot: Snapshot,
    pub visible: Vec<Widget>,
    pub elsewhere: Vec<Widget>,
    pub positions: BTreeMap<String, [f32; 2]>,
    /// Only an explicit theme arrangement requests new widget sizes.
    pub sizes: BTreeMap<String, [f32; 2]>,
    pub error: Option<String>,
}

pub fn raw() -> Result<Value, String> {
    let path = Config::path().ok_or("Configuration directory unavailable")?;
    crate::config::parse_config_text(crate::config::read_config_text(&path)?.as_deref())
}
fn baseline(raw: &Value) -> Value {
    let mut out = serde_json::json!({});
    for field in widget::FIELDS
        .iter()
        .chain(widget::LOCAL_FIELDS)
        .filter(|f| f.group == WidgetGroup::Layout || f.pointer == "/widgets_visible")
    {
        if let Some(value) = widget::get(raw, field.pointer) {
            // The draft never carries notes, providers, folders or any content.
            let _ = widget::put(&mut out, field.pointer, Some(value));
        }
    }
    out
}

/// Keep the normal top-to-bottom order if it fits. A wide clock may need
/// a row of its own, with smaller cards side by side below it. Return the
/// longest prefix on overflow so the caller can name the first missing card.
fn ordered_positions(sizes: &[[f32; 2]], area: [f32; 2]) -> Vec<[f32; 2]> {
    let mut best = Vec::new();
    let minimum_gap = crate::layout::WIDGET_GAP;
    for (along, gap) in [(1, 20.), (0, 20.), (1, minimum_gap), (0, minimum_gap)] {
        let across = 1 - along;
        let mut points = Vec::with_capacity(sizes.len());
        let mut cursor = [0.; 2];
        let mut depth = 0f32;
        for size in sizes {
            if size[along] > area[along] {
                break;
            }
            if cursor[along] + size[along] > area[along] {
                cursor[along] = 0.;
                cursor[across] += depth + gap;
                depth = 0.;
            }
            if cursor[across] + size[across] > area[across] {
                break;
            }
            points.push(cursor);
            cursor[along] += size[along] + gap;
            depth = depth.max(size[across]);
        }
        if points.len() == sizes.len() {
            return points;
        }
        if points.len() > best.len() {
            best = points;
        }
    }
    best
}

/// Existing cards keep their positions. Try the normal anchors first. If
/// they fragment the remaining space, try the corners in two fixed orders.
/// Only newly selected widgets are candidates for moving.
fn added_positions(
    additions: &[(Widget, [f32; 2], [f32; 2])],
    fixed: &[[f32; 4]],
    area: [f32; 2],
) -> BTreeMap<Widget, [f32; 2]> {
    let place = |order: &[(Widget, [f32; 2], [f32; 2])], anchor: Option<[f32; 2]>| {
        let mut occupied = fixed.to_vec();
        let mut result = BTreeMap::new();
        for &(widget, preferred, size) in order {
            let Some(point) = crate::layout::free_spot_in_area(
                anchor.unwrap_or(preferred), size, &occupied, area,
            ) else { break; };
            occupied.push([point[0], point[1], size[0], size[1]]);
            result.insert(widget, point);
        }
        result
    };
    let preferred = place(additions, None);
    if preferred.len() == additions.len() || additions.len() < 2 {
        return preferred;
    }
    let from_corners = |order: &[_]| {
        [[0., 0.], [area[0], 0.], [0., area[1]], area]
            .into_iter()
            .map(|anchor| place(order, Some(anchor)))
            .find(|placed| placed.len() == additions.len())
    };
    let mut order = additions.to_vec();
    order.sort_by(|a, b| b.2[1].total_cmp(&a.2[1]));
    if let Some(placed) = from_corners(&order) {
        return placed;
    }
    // Tall cards can seal off narrow gaps beside existing widgets. Try the
    // preferred rows top to bottom, placing shorter cards in each row first.
    order.sort_by(|a, b| {
        a.1[1]
            .total_cmp(&b.1[1])
            .then_with(|| a.2[1].total_cmp(&b.2[1]))
    });
    from_corners(&order).unwrap_or(preferred)
}

impl Draft {
    pub fn new(config: &Config, raw: &Value, snapshot: &Snapshot) -> Self {
        let selected = CHOICES
            .into_iter()
            .filter(|w| config.widget_selected(*w))
            .map(|w| w.key().to_owned())
            .collect();
        let mut order: Vec<_> = snapshot
            .widgets
            .iter()
            .filter(|g| Widget::parse(&g.key).is_some_and(|w| config.widget_visible(w)))
            .collect();
        // The current arrangement is the initial order; no automatic move yet.
        order.sort_by(|a, b| {
            a.position[0]
                .total_cmp(&b.position[0])
                .then(a.position[1].total_cmp(&b.position[1]))
        });
        let order: Vec<_> = order.iter().map(|g| g.key.clone()).collect();
        Self {
            selected,
            grouped: config.glance.enabled,
            setup_order: order.clone(),
            order,
            customized: false,
            pending: false,
            signature: false,
            cover: None,
            placement_theme: None,
            arranged: false,
            arranged_on: Vec::new(),
            target: String::new(),
            display: config.widget_display.clone(),
            move_here: false,
            destinations: BTreeMap::new(),
            baseline: baseline(raw),
            focused: None,
            dragging: None,
            over: None,
            undo: None,
        }
    }
    pub fn valid(&self) -> bool {
        let keys = |list: &[String], choices: bool| {
            list.len() <= Widget::ALL.len()
                && list.iter().collect::<BTreeSet<_>>().len() == list.len()
                && list
                    .iter()
                    .all(|s| Widget::parse(s).is_some_and(|w| !choices || CHOICES.contains(&w)))
        };
        keys(&self.selected, true)
            && self.placement_theme.as_deref().is_none_or(|id| {
                self.customized && self.pending && signature::Arrangement::for_theme(id).is_some()
            })
            && keys(&self.order, false)
            && keys(&self.setup_order, false)
            && self
                .display
                .as_deref()
                .is_none_or(crate::displays::valid_name)
            && self.destinations.len() <= Widget::ALL.len()
            && self.destinations.iter().all(|(key, display)| {
                Widget::parse(key).is_some()
                    && display.as_deref().is_none_or(crate::displays::valid_name)
            })
            && self.arranged_on.len() <= 32
            && self
                .arranged_on
                .iter()
                .all(|s| s.is_empty() || crate::displays::valid_name(s))
            && self.baseline.to_string().len() <= 128 * 1024
            && baseline(&self.baseline) == self.baseline
            && widget::FIELDS
                .iter()
                .chain(widget::LOCAL_FIELDS)
                .all(|f| widget::get(&self.baseline, f.pointer).is_none_or(|v| f.accepts(&v)))
    }
    pub fn migrate_move(&mut self) {
        if self.move_here {
            for w in self.active() {
                self.destinations
                    .entry(w.key().into())
                    .or_insert_with(|| self.display.clone());
            }
            self.move_here = false;
        }
    }
    pub(super) fn set_cover(&mut self, theme: Option<&'static str>) {
        self.undo = None;
        self.change_cover(theme);
    }
    pub(super) fn toggle_cover(&mut self, theme: Option<&'static str>) {
        self.remember();
        self.change_cover(theme);
    }
    fn change_cover(&mut self, theme: Option<&'static str>) {
        self.cover = theme.filter(|id| signature::Arrangement::for_theme(id).is_some());
        self.signature = self.cover.is_some();
        self.cancel_drag();
    }
    fn cover_layout(&self) -> Option<signature::Arrangement> {
        self.cover.and_then(signature::Arrangement::for_theme)
    }
    pub(super) fn theme_layout(&self) -> Option<signature::Arrangement> {
        self.cover_layout().or_else(|| {
            self.placement_theme
                .as_deref()
                .and_then(signature::Arrangement::for_theme)
        })
    }
    pub fn grouped(&self) -> bool {
        !self.signature && self.grouped
    }
    fn take_cover(&mut self) {
        if let Some(layout) = self.cover_layout() {
            self.selected = layout
                .widgets()
                .iter()
                .map(|w| w.key().to_owned())
                .collect();
            self.order.clone_from(&self.selected);
            self.setup_order.clone_from(&self.selected);
            self.grouped = false;
            self.arranged = false;
            self.arranged_on.clear();
            self.placement_theme = self.cover.take().map(str::to_owned);
            self.signature = false;
        }
    }
    fn remember(&mut self) {
        // Bound history to the last action, including the transition from
        // an exact match to a personalized copy of that match.
        self.cancel_drag();
        self.undo = None;
        self.undo = Some(Box::new(self.clone()));
    }
    fn begin_edit(&mut self) {
        self.remember();
        self.take_cover();
    }
    pub fn has_changes(&self) -> bool {
        self.pending || self.signature
    }
    pub fn selected(&self, widget: Widget) -> bool {
        if let Some(layout) = self.cover_layout() {
            return layout.widgets().contains(&widget);
        }
        self.selected.iter().any(|k| k == widget.key())
    }
    pub fn active(&self) -> Vec<Widget> {
        if let Some(layout) = self.cover_layout() {
            return layout.widgets().to_vec();
        }
        let mut active: Vec<_> = CHOICES
            .into_iter()
            .filter(|w| self.selected(*w) && !(self.grouped && DAILY.contains(w)))
            .collect();
        if self.grouped && DAILY.into_iter().any(|w| self.selected(w)) {
            active.insert(0, Widget::Glance);
        }
        let mut result: Vec<_> = self
            .order
            .iter()
            .filter_map(|s| Widget::parse(s))
            .filter(|w| active.contains(w))
            .collect();
        for w in active {
            if !result.contains(&w) {
                result.push(w);
            }
        }
        result
    }
    /// The chosen widgets as Review and Done name them, in `order`: one
    /// Daily overview that says what it holds, never its parts again.
    pub fn names(&self, order: impl IntoIterator<Item = Widget>) -> Vec<String> {
        order
            .into_iter()
            .filter(|w| self.signature || !(self.grouped && DAILY.contains(w)))
            .map(|w| {
                if w != Widget::Glance {
                    return w.title().to_owned();
                }
                let parts: Vec<_> = DAILY
                    .into_iter()
                    .filter(|d| self.selected(*d))
                    .map(|d| d.title().to_lowercase())
                    .collect();
                match parts.split_last() {
                    Some((last, [])) => format!("Daily overview ({last})"),
                    Some((last, rest)) => {
                        format!("Daily overview ({} and {last})", rest.join(", "))
                    }
                    None => w.title().to_owned(),
                }
            })
            .collect()
    }
    pub fn toggle(&mut self, w: Widget) {
        if !CHOICES.contains(&w) {
            return;
        }
        self.begin_edit();
        if self.selected(w) {
            self.selected.retain(|s| s != w.key());
        } else {
            self.selected.push(w.key().into());
        }
        self.edit();
    }
    fn edit(&mut self) {
        self.customized = true;
        self.pending = true;
        self.cancel_drag();
    }
    pub fn group(&mut self, on: bool) {
        if self.grouped() != on {
            self.begin_edit();
            self.grouped = on;
            self.edit();
        }
    }
    pub fn clear(&mut self) {
        if !self.active().is_empty() {
            self.begin_edit();
            self.selected.clear();
            self.grouped = false;
            self.edit();
        }
    }
    pub fn matches_set(&self, set: Set) -> bool {
        !self.signature
            && self.selected.len() == set.widgets().len()
            && self.grouped == (set == Set::Today)
            && set.widgets().into_iter().all(|w| self.selected(w))
    }
    pub fn choose_set(&mut self, set: Set) {
        if self.matches_set(set) {
            return;
        }
        self.begin_edit();
        self.selected = set
            .widgets()
            .into_iter()
            .map(|w| w.key().to_owned())
            .collect();
        self.grouped = set == Set::Today;
        self.order = if self.grouped {
            vec![Widget::Glance.key().to_owned()]
        } else {
            self.selected.clone()
        };
        self.setup_order.clone_from(&self.order);
        self.focused = None;
        self.edit();
    }
    pub fn cancel_drag(&mut self) {
        self.dragging = None;
        self.over = None;
    }
    pub fn move_to(&mut self, key: &str, target: &str, visible: &[Widget]) {
        let mut order: Vec<_> = self.active().iter().map(|w| w.key().to_owned()).collect();
        if key == target
            || !visible.iter().any(|w| w.key() == key)
            || !visible.iter().any(|w| w.key() == target)
        {
            return;
        }
        let Some(from) = order.iter().position(|s| s == key) else {
            return;
        };
        let Some(to) = order.iter().position(|s| s == target) else {
            return;
        };
        self.begin_edit();
        let item = order.remove(from);
        order.insert(to, item);
        self.order = order;
        self.focused = Some(key.into());
        self.arrange_target();
        self.edit();
    }
    /// Project a preset, preserving the display the person is previewing.
    /// A fresh draft already has the layout's order. This is a pending
    /// placement, not a manual reorder (which would pin it across looks).
    pub(super) fn use_look(&mut self, current: &Self, includes_layout: bool) {
        self.display = current.display.clone();
        self.target = current.target.clone();
        if includes_layout {
            self.order = self.active().iter().map(|w| w.key().to_owned()).collect();
            self.pending = true;
            self.arrange_target();
        }
    }

    pub(super) fn restore_start(&mut self, draft: Self) {
        let mut previous = std::mem::replace(self, draft);
        // Selecting a new look also loads its defaults. Only the explicit
        // Reset action in a customized layout should create an undo entry.
        if previous.customized {
            previous.cancel_drag();
            previous.undo = None;
            self.undo = Some(Box::new(previous));
        }
    }

    pub fn reset_order(&mut self, visible: &[Widget]) {
        if self.signature {
            return;
        }
        self.begin_edit();
        // Replace only this display's subsequence, including newly enabled cards.
        let mut order: Vec<_> = self.active().iter().map(|w| w.key().to_owned()).collect();
        let local = |key: &String| visible.iter().any(|w| w.key() == key);
        let mut setup: Vec<_> = self
            .setup_order
            .iter()
            .filter(|key| local(key))
            .cloned()
            .collect();
        for key in order.iter().filter(|key| local(key)) {
            if !setup.contains(key) {
                setup.push(key.clone());
            }
        }
        let mut setup = setup.into_iter();
        for key in &mut order {
            if local(key) {
                *key = setup.next().expect("complete local order");
            }
        }
        self.order = order;
        if self.placement_theme.is_some() {
            // Recover the original anchors on this display only.
            self.arranged_on.retain(|target| *target != self.target);
            self.arranged = !self.arranged_on.is_empty();
        } else {
            self.arrange_target();
        }
        self.edit();
    }
    pub fn undo(&mut self) {
        if let Some(previous) = self.undo.take() {
            *self = *previous;
        }
    }
    fn arrange_target(&mut self) {
        self.arranged = true;
        if !self.arranged_on.contains(&self.target) && self.arranged_on.len() < 32 {
            self.arranged_on.push(self.target.clone());
        }
    }
    pub fn refresh_current(&mut self, config: &Config, raw: &Value, snapshot: &Snapshot) {
        if self.has_changes() {
            return;
        }
        let fresh = Self::new(config, raw, snapshot);
        self.selected = fresh.selected;
        self.grouped = fresh.grouped;
        self.baseline = fresh.baseline;
        if !self.customized {
            self.order = fresh.order;
            self.setup_order = fresh.setup_order;
        }
    }
    pub fn can_undo(&self) -> bool {
        self.undo.is_some()
    }
    pub fn committed(&mut self, raw: &Value) {
        self.baseline = baseline(raw);
        self.take_cover();
        self.placement_theme = None;
        self.pending = false;
        self.arranged = false;
        self.arranged_on.clear();
        self.move_here = false;
        self.destinations.clear();
        self.undo = None;
        self.cancel_drag();
    }
    pub fn choose_display(&mut self, display: Option<String>) {
        self.display = display;
        self.cancel_drag();
        self.undo = None;
    }
    pub fn move_here(&mut self) {
        self.remember();
        // Capture both the set and the actual destination, independently of preview.
        let destination = (!self.target.is_empty()).then(|| self.target.clone());
        for w in self.active() {
            self.destinations
                .insert(w.key().into(), destination.clone());
        }
        self.arrange_target();
        self.edit();
    }
    pub fn config(&self, current: &Config) -> Config {
        let mut config = current.clone();
        if !self.has_changes() {
            return config;
        }
        config.widgets_visible = self.signature || !self.selected.is_empty();
        config.enabled_widgets = if let Some(layout) = self.cover_layout() {
            layout
                .widgets()
                .iter()
                .filter(|w| !w.is_tool())
                .map(|w| w.key().to_owned())
                .collect()
        } else {
            self.selected
                .iter()
                .filter(|s| Widget::parse(s).is_some_and(|w| !w.is_tool()))
                .cloned()
                .collect()
        };
        config.glance.enabled =
            !self.signature && self.grouped && DAILY.into_iter().any(|w| self.selected(w));
        config.glance.initialized = true;
        if !self.signature {
            config.glance.show_clock = self.selected(Widget::Clock);
            config.glance.show_weather = self.selected(Widget::Weather);
            config.glance.show_calendar = self.selected(Widget::Calendar);
        }
        config.music.enabled = self.selected(Widget::Music);
        config.notes.enabled = self.selected(Widget::Notes);
        config.focus.enabled = self.selected(Widget::Focus);
        config.devices.enabled = self.selected(Widget::Devices);
        config.messages.enabled = self.selected(Widget::Messages);
        config.markets.enabled = self.selected(Widget::Markets);
        config.folder.enabled = self.selected(Widget::Folder);
        config.tiles.enabled = self.selected(Widget::Tiles);
        config.mixer.enabled = self.selected(Widget::Mixer);
        config.storage.enabled = self.selected(Widget::Storage);
        config.github.enabled = self.selected(Widget::Github);
        config.network.enabled = self.selected(Widget::Network);
        config.clipboard.enabled = self.selected(Widget::Clipboard);
        config.countdown.enabled = self.selected(Widget::Countdown);
        config.habits.enabled = self.selected(Widget::Habits);
        config.briefing.enabled = self.selected(Widget::Briefing);
        config.quick_launch.enabled = self.selected(Widget::QuickLaunch);
        config.scratchpad.enabled = self.selected(Widget::Scratchpad);
        for (key, destination) in &self.destinations {
            config
                .widget_monitors
                .entry(key.clone())
                .or_default()
                .display = destination.clone();
        }
        config
    }
    fn arranged_here(&self, snapshot: &Snapshot, displays: &Registry) -> bool {
        let output = snapshot.display.as_ref().and_then(|d| d.output.as_deref());
        !self.signature
            && self.arranged
            && self.arranged_on.iter().any(|d| {
                d == output.unwrap_or("")
                    || (!d.is_empty() && displays.same_choice(Some(d), output))
            })
    }

    pub fn plan(
        &self,
        current: &Config,
        mut snapshot: Snapshot,
        displays: &Registry,
        insets: [f32; 4],
    ) -> Plan {
        let config = self.config(current);
        let contexts = if displays.outputs().is_empty() {
            snapshot.widget_displays.clone()
        } else {
            displays.placements(&config)
        };
        let output = snapshot.display.as_ref().and_then(|d| d.output.as_ref());
        let arranged = self.arranged_here(&snapshot, displays);
        let on_display = |w: &Widget| contexts.is_empty() || contexts.get(w.key()) == output;
        let (visible, elsewhere): (Vec<_>, Vec<_>) =
            self.active().into_iter().partition(on_display);
        snapshot.widget_displays = contexts.clone();
        let effective = if displays.outputs().is_empty() {
            config.on_displays(&contexts)
        } else {
            displays.effective_config(&config)
        };
        snapshot = crate::layout_state::project(snapshot, &effective);
        let mut positions = BTreeMap::new();
        let mut sizes = BTreeMap::new();
        let mut error = None;
        // Match and customized previews use the same coordinates. Widgets that
        // remain in their original slots are obstacles for any additions.
        let area = self
            .theme_layout()
            .filter(|_| !visible.is_empty())
            .map(|layout| {
                let area = signature::Area::new(&snapshot, insets);
                snapshot.screen = area.size;
                if let Some(rects) = layout.placements(area.size) {
                    for (widget, point, size) in rects {
                        if !visible.contains(&widget) {
                            continue;
                        }
                        let key = widget.key();
                        if !arranged {
                            positions
                                .insert(key.into(), crate::layout::encode(point, size, area.size));
                        }
                        sizes.insert(key.into(), size);
                        if let Some(g) = snapshot.widgets.iter_mut().find(|g| g.key == key) {
                            g.position = point;
                            g.size = size;
                        }
                    }
                } else if self.signature {
                    error = Some("This layout needs more room.".into());
                }
                area
            });
        if !self.has_changes() || self.signature || visible.is_empty() {
            if let Some(area) = area {
                area.preview(&mut snapshot);
            }
            return Plan {
                config,
                snapshot,
                visible,
                elsewhere,
                positions,
                sizes,
                error,
            };
        }
        let insets = if area.is_some() { [0.; 4] } else { insets };
        // Even with hidden bars, normalized runtime positions reserve these
        // desktop edges. Pack inside the same bounds before encoding positions.
        let [horizontal, vertical] = crate::layout::EDGE_GAPS;
        let [left, top, right, bottom] = [
            insets[0].max(horizontal),
            insets[1].max(vertical),
            insets[2].max(horizontal),
            insets[3].max(vertical),
        ];
        let available = [
            snapshot.screen[0] - left - right,
            snapshot.screen[1] - top - bottom,
        ];
        let mut occupied = Vec::new();
        // Only additions to a manual layout need the old visibility and bounds.
        let prior: Option<Config> = (!arranged && area.is_none())
            .then(|| serde_json::from_value(self.baseline.clone()).unwrap_or_default());
        let fixed = |w: Widget| {
            (!arranged && sizes.contains_key(w.key()))
                || prior
                    .as_ref()
                    .is_some_and(|config| config.widget_visible(w))
        };
        if !arranged {
            for g in &snapshot.widgets {
                if Widget::parse(&g.key).is_some_and(|w| visible.contains(&w) && fixed(w)) {
                    occupied.push([
                        g.position[0] - left,
                        g.position[1] - top,
                        g.size[0],
                        g.size[1],
                    ]);
                }
            }
        }
        let footprint = |widget, size: [f32; 2]| {
            let minimum = crate::layout::minimum_size(widget);
            [size[0].max(minimum[0]), size[1].max(minimum[1])]
        };
        let additions: Vec<_> = visible.iter().copied().filter(|&w| !fixed(w)).map(|w| {
            let g = snapshot.widgets.iter().find(|g| g.key == w.key()).expect("complete geometry");
            (w, [g.position[0] - left, g.position[1] - top], footprint(w, g.size))
        }).collect();
        let points = if arranged {
            let sizes: Vec<_> = additions.iter().map(|(_,_,size)| *size).collect();
            additions.iter().map(|(w,_,_)| *w).zip(ordered_positions(&sizes,available)).collect()
        } else {
            added_positions(&additions, &occupied, available)
        };
        for (w,_,_) in additions {
            let Some(point) = points.get(&w) else {
                error = Some(format!("{} needs more room.", w.title()));
                break;
            };
            let g = snapshot.widgets.iter_mut().find(|g| g.key == w.key()).expect("complete geometry");
            g.position = [point[0] + left, point[1] + top];
            // Use the desktop's effective dimensions without changing saved sizes.
            positions.insert(w.key().into(), crate::layout_state::encode_position(
                w, g.position, g.size, snapshot.screen,
            ));
        }
        if let Some(area) = area {
            area.preview(&mut snapshot);
        }
        Plan {
            config,
            snapshot,
            visible,
            elsewhere,
            positions,
            sizes,
            error,
        }
    }
    pub fn patch(&self, plan: &Plan, displays: &Registry) -> Result<WidgetPatch, String> {
        if let Some(error) = &plan.error {
            return Err(error.clone());
        }
        let mut patch = WidgetPatch::new();
        if !self.has_changes() {
            return Ok(patch);
        }
        let desired = serde_json::to_value(&plan.config).map_err(|e| e.to_string())?;
        let defaults = serde_json::to_value(
            serde_json::from_value::<Config>(self.baseline.clone()).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        let mut set = |pointer: &str, value: Option<Value>| -> Result<(), String> {
            let before = widget::get(&self.baseline, pointer);
            let value = if widget::get(&defaults, pointer) == value {
                before.clone()
            } else {
                value
            };
            patch.set(pointer, before, value)
        };
        for pointer in VISIBILITY {
            set(pointer, widget::get(&desired, pointer))?;
        }
        let contexts = if displays.outputs().is_empty() {
            plan.snapshot.widget_displays.clone()
        } else {
            displays.contexts(&plan.config)
        };
        for (key, position) in &plan.positions {
            if let Some(display) = contexts.get(key) {
                let pointer = format!("/monitor_layouts/{key}");
                let mut layouts =
                    widget::get(&self.baseline, &pointer).unwrap_or_else(|| serde_json::json!({}));
                let effective = if displays.outputs().is_empty() {
                    plan.config.on_displays(&contexts)
                } else {
                    displays.effective_config(&plan.config)
                };
                let map = layouts
                    .as_object_mut()
                    .ok_or("Invalid saved monitor layouts")?;
                let layout = map
                    .entry(display.clone())
                    .or_insert_with(|| serde_json::json!({"size":effective.widget_sizes.get(key)}));
                let layout = layout
                    .as_object_mut()
                    .ok_or("Invalid saved monitor layout")?;
                layout.insert("position".into(), serde_json::json!(position));
                if let Some(size) = plan.sizes.get(key) {
                    layout.insert("size".into(), serde_json::json!(size));
                }
                set(&pointer, Some(layouts))?;
            } else {
                if let Some(size) = plan.sizes.get(key) {
                    set(
                        &format!("/widget_sizes/{key}"),
                        Some(serde_json::json!(size)),
                    )?;
                }
                set(
                    &format!("/widget_positions/{key}"),
                    Some(serde_json::json!(position)),
                )?;
            }
        }
        for (key, destination) in &self.destinations {
            set(
                &format!("/widget_monitors/{key}/display"),
                Some(serde_json::json!(destination)),
            )?;
        }
        // Geometry and placement policy are dependencies, even when we only write positions.
        for pointer in ["/widget_display".to_owned()].into_iter().chain(
            Widget::ALL
                .iter()
                .filter(|w| plan.visible.contains(w) || plan.positions.contains_key(w.key()))
                .flat_map(|w| {
                    [
                        format!("/widget_sizes/{}", w.key()),
                        format!("/widget_positions/{}", w.key()),
                        format!("/monitor_layouts/{}", w.key()),
                        format!("/widget_monitors/{}/display", w.key()),
                        format!("/widget_monitors/{}/hide_disconnected", w.key()),
                    ]
                }),
        ) {
            if !patch.iter().any(|(p, _)| p == pointer) {
                let before = widget::get(&self.baseline, &pointer);
                patch.set(&pointer, before.clone(), before)?;
            }
        }
        Ok(patch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn polish050_hidden_widgets_keep_saved_section_choices_without_running_providers() {
        let raw = serde_json::json!({
            "widgets_visible": false, "enabled_widgets": ["clock", "calendar", "projects"],
            "glance": {"enabled": true, "show_clock": true, "show_weather": true, "show_calendar": false},
            "notes": {"enabled": true}
        });
        let config: Config = serde_json::from_value(raw.clone()).unwrap();
        assert!(config.widget_selected(Widget::Glance));
        assert!(config.widget_selected(Widget::Weather));
        assert!(!config.widget_selected(Widget::Calendar));
        assert!(config.widget_selected(Widget::Notes));
        assert!(Widget::ALL.into_iter().all(|w| !config.data_visible(w)));
        let (_, _, snapshot, _) = fixture();
        let mut draft = Draft::new(&config, &raw, &snapshot);
        assert!(draft.selected(Widget::Clock) && draft.selected(Widget::Weather));
        assert!(!draft.selected(Widget::Calendar));
        assert!(!draft.pending && !draft.config(&config).widgets_visible);
        draft.group(false);
        assert!(draft.selected(Widget::Weather));
        assert!(!draft.selected(Widget::Calendar));
        assert!(draft.active().contains(&Widget::Weather));
        draft.group(true);
        assert!(draft.active().contains(&Widget::Glance));
        assert!(!draft.active().contains(&Widget::Weather));
        assert_eq!(draft.config(&config).notes.enabled, config.notes.enabled);
    }

    #[test]
    fn a_combined_card_is_named_once_with_what_it_holds() {
        let raw = serde_json::json!({
            "enabled_widgets": ["clock", "weather", "notes"],
            "glance": {"enabled": true, "show_clock": true, "show_weather": true, "show_calendar": false},
            "notes": {"enabled": true}
        });
        let config: Config = serde_json::from_value(raw.clone()).unwrap();
        let (_, _, snapshot, _) = fixture();
        let mut draft = Draft::new(&config, &raw, &snapshot);
        let projected = draft.config(&config);
        let everything = || {
            Widget::ALL
                .into_iter()
                .filter(|w| projected.widget_selected(*w))
        };
        // Clock and weather also stay selected underneath the combined card.
        assert!(everything().count() > 2);
        assert_eq!(
            draft.names(everything()),
            ["Daily overview (clock and weather)", "Notes"]
        );
        assert_eq!(
            draft.names(draft.active()),
            ["Daily overview (clock and weather)", "Notes"]
        );
        draft.toggle(Widget::Calendar);
        assert_eq!(
            draft.names(draft.active())[0],
            "Daily overview (clock, weather and calendar)"
        );
        // Separate again, each is named on its own, in the chosen order.
        draft.group(false);
        let mut names = draft.names(draft.active());
        names.sort();
        assert_eq!(names, ["Calendar", "Clock", "Notes", "Weather"]);
    }

    #[test]
    fn ordered_widgets_wrap_below_a_wide_clock_on_short_displays() {
        let raw = serde_json::json!({
            "enabled_widgets": ["clock", "weather"], "glance": {"enabled": false},
            "music": {"enabled": true},
            "widget_sizes": {"clock": [490.,200.], "music": [360.,140.], "weather": [360.,180.]}
        });
        let config: Config = serde_json::from_value(raw.clone()).unwrap();
        let (_, _, mut snapshot, _) = fixture();
        let mut draft = Draft::new(&config, &raw, &snapshot);
        draft.order = ["clock", "music", "weather"].map(str::to_owned).into();
        draft.arrange_target();
        draft.pending = true;
        let displays = Registry::default();
        let insets = [24., 80., 24., 80.];
        let positions = |plan: &Plan| {
            ["clock", "music", "weather"].map(|key| {
                let g = plan.snapshot.widgets.iter().find(|g| g.key == key).unwrap();
                assert_eq!(g.size, config.widget_sizes[key]);
                let decoded = crate::layout_state::decode_position(
                    Widget::parse(key).unwrap(),
                    plan.positions[key],
                    g.size,
                    plan.snapshot.screen,
                );
                assert!((0..2).all(|axis| (decoded[axis] - g.position[axis]).abs() < 0.01));
                g.position
            })
        };
        // Keep the normal single column whenever it fits.
        let wide = draft.plan(&config, snapshot.clone(), &displays, insets);
        assert_eq!(positions(&wide), [[24., 80.], [24., 300.], [24., 460.]]);
        snapshot.screen = [820., 600.];
        let small = draft.plan(&config, snapshot.clone(), &displays, insets);
        assert!(small.error.is_none(), "{:?}", small.error);
        assert_eq!(positions(&small), [[24., 80.], [24., 300.], [404., 300.]]);
        assert_eq!(
            small.visible,
            [Widget::Clock, Widget::Music, Widget::Weather]
        );
        let patch = draft.patch(&small, &displays).unwrap();
        assert!(
            !patch
                .changes()
                .any(|(key, _)| key == "/widget_sizes" || key.starts_with("/widget_sizes/"))
        );
        // Still block a layout that really is too large.
        snapshot.screen = [720., 600.];
        let crowded = draft.plan(&config, snapshot, &displays, insets);
        assert!(crowded.error.is_some());
        assert!(draft.patch(&crowded, &displays).is_err());
    }

    #[test]
    fn onboarding_small_display_uses_space_between_reserved_edges() {
        let raw = serde_json::json!({
            "enabled_widgets":["clock"], "glance":{"enabled":false},
            "widget_sizes":{"clock":[360.,200.],"weather":[360.,200.]},
            "widget_positions":{"clock":[0.,32. / 304.]}
        });
        let config: Config = serde_json::from_value(raw.clone()).unwrap();
        let (_, _, mut snapshot, _) = fixture();
        snapshot.screen = [800., 600.];
        let mut draft = Draft::new(&config, &raw, &snapshot);
        draft.toggle(Widget::Weather);
        let plan = draft.plan(
            &config,
            snapshot,
            &Registry::default(),
            [24., 80., 24., 80.],
        );
        assert!(
            plan.error.is_none(),
            "There is room beside or below Clock: {:?}",
            plan.error
        );
        let clock = plan
            .snapshot
            .widgets
            .iter()
            .find(|g| g.key == "clock")
            .unwrap();
        let weather = plan
            .snapshot
            .widgets
            .iter()
            .find(|g| g.key == "weather")
            .unwrap();
        assert_eq!(clock.position, [24., 80.]);
        assert!(weather.position[0] >= 24. && weather.position[0] + weather.size[0] <= 776.);
        assert!(weather.position[1] >= 80. && weather.position[1] + weather.size[1] <= 520.);
        assert!((0..2).any(|axis| clock.position[axis]
            + clock.size[axis]
            + crate::layout::WIDGET_GAP
            <= weather.position[axis]
            || weather.position[axis] + weather.size[axis] + crate::layout::WIDGET_GAP
                <= clock.position[axis]));
    }
    fn fixture() -> (Config, Value, Snapshot, Draft) {
        let raw = serde_json::json!({"enabled_widgets":["clock","weather"],"glance":{"enabled":false},"notes":{"enabled":true},"widget_positions":{"notes":[0.8,0.7]},"project_roots":["/keep"],"location":{"name":"Zagreb","latitude":45.8,"longitude":16.0},"unknown":{"keep":true}});
        let c: Config = serde_json::from_value(raw.clone()).unwrap();
        let s = Snapshot {
            estimated: false,
            screen: [1920., 1080.],
            monitors: Default::default(),
            widget_displays: Default::default(),
            display: None,
            widgets: Widget::ALL
                .into_iter()
                .map(|w| crate::layout_state::WidgetGeometry {
                    presence: None,
                    key: w.key().into(),
                    size: [320., 180.],
                    natural_size: Some([320., 180.]),
                    natural_height: None,
                    position: [50., 50.],
                    placed: Default::default(),
                })
                .collect(),
            output: None,
        };
        let d = Draft::new(&c, &raw, &s);
        (c, raw, s, d)
    }
    #[test]
    fn every_theme_keeps_its_slots_while_editing_and_resuming() {
        let displays = Registry::default();
        for id in crate::desktop::profiles::STARTER_THEMES {
            let (config, raw, snapshot, mut draft) = fixture();
            let plan = |d: &Draft| d.plan(&config, snapshot.clone(), &displays, [0., 32., 0., 48.]);
            let own = draft.active();
            draft.set_cover(Some(id));
            let original = plan(&draft);
            assert!(original.error.is_none(), "{id}");
            draft.toggle(Widget::QuickLaunch);
            let edited = plan(&draft);
            assert!(edited.error.is_none(), "{id}: {:?}", edited.error);
            assert!(edited.visible.contains(&Widget::QuickLaunch));
            assert_eq!(edited.sizes, original.sizes);
            for (key, point) in &original.positions {
                assert_eq!(edited.positions[key], *point, "{id} {key}");
            }
            let geometry = |w: Widget| {
                edited
                    .snapshot
                    .widgets
                    .iter()
                    .find(|g| g.key == w.key())
                    .unwrap()
            };
            let extra = geometry(Widget::QuickLaunch);
            for &w in &original.visible {
                let fixed = geometry(w);
                assert!(
                    (0..2).any(|i| {
                        fixed.position[i] + fixed.size[i] <= extra.position[i]
                            || extra.position[i] + extra.size[i] <= fixed.position[i]
                    }),
                    "{id} {w:?} overlaps Quick launch"
                );
            }
            let saved = serde_json::to_value(&draft).unwrap();
            assert_eq!(saved["placement_theme"], id);
            assert!(saved.get("undo").is_none());
            let mut restored: Draft = serde_json::from_value(saved).unwrap();
            assert!(restored.valid());
            assert_eq!(plan(&restored).positions, edited.positions);
            let removed = original.visible[0];
            restored.toggle(removed);
            let reduced = plan(&restored);
            assert!(!reduced.visible.contains(&removed));
            assert!(!reduced.sizes.contains_key(removed.key()));
            assert!(!reduced.positions.contains_key(removed.key()));
            let patch = restored.patch(&reduced, &displays).unwrap();
            let mut applied = raw;
            for (pointer, entry) in patch.changes() {
                widget::put(&mut applied, pointer, entry.desired.clone()).unwrap();
            }
            let actual: Config = serde_json::from_value(applied).unwrap();
            assert!(actual.widget_visible(Widget::QuickLaunch));
            assert!(!actual.widget_visible(removed));
            draft.undo();
            assert!(draft.signature && !draft.can_undo());
            assert_eq!(draft.active(), original.visible);
            draft.set_cover(None);
            assert_eq!(draft.active(), own);
        }
    }

    #[test]
    fn editing_a_pictured_order_and_grouping_can_be_undone() {
        let (c, _, s, mut draft) = fixture();
        let plan = |d: &Draft| d.plan(&c, s.clone(), &Registry::default(), [0.; 4]);
        draft.set_cover(Some("sunwake"));
        let before = plan(&draft);
        draft.move_to("clock", "calendar", &before.visible);
        assert_eq!(draft.active(), [Widget::Calendar, Widget::Clock]);
        assert_eq!(plan(&draft).sizes, before.sizes);
        assert_ne!(plan(&draft).positions, before.positions);
        draft.reset_order(&before.visible);
        assert_eq!(plan(&draft).positions, before.positions);
        draft.undo();
        assert_eq!(draft.active(), [Widget::Calendar, Widget::Clock]);
        draft.reset_order(&before.visible);
        assert_eq!(plan(&draft).positions, before.positions);
        draft.group(true);
        assert_eq!(draft.active(), [Widget::Glance]);
        let overview = plan(&draft);
        assert_eq!(overview.positions.len(), 1);
        assert!(overview.positions.contains_key("glance"));
        assert!(overview.config.glance.show_clock && overview.config.glance.show_calendar);
        assert!(!overview.config.glance.show_weather);
        let mut saved = serde_json::to_value(&draft).unwrap();
        saved["placement_theme"] = serde_json::json!("unrecognized");
        assert!(!serde_json::from_value::<Draft>(saved).unwrap().valid());
        draft.undo();
        assert_eq!(plan(&draft).positions, before.positions);
        draft.clear();
        assert!(draft.active().is_empty() && !draft.config(&c).widgets_visible);
        assert!(plan(&draft).positions.is_empty());
    }

    #[test]
    fn grouped_sections_and_every_tool_preserve_content() {
        let (c, raw, s, mut d) = fixture();
        let fixed = d.active();
        for w in CHOICES {
            if !d.selected(w) {
                d.toggle(w);
            }
        }
        d.group(true);
        assert_eq!(d.active().len(), CHOICES.len() - DAILY.len() + 1);
        assert!(!d.active().contains(&Widget::Clock));
        let projected = d.config(&c);
        assert!(
            projected.glance.show_clock
                && projected.glance.show_weather
                && projected.glance.show_calendar
        );
        assert_eq!(projected.project_roots, c.project_roots);
        assert_eq!(projected.location, c.location);
        d.group(false);
        assert_eq!(d.active().len(), CHOICES.len());
        let p = d.plan(&c, s, &Registry::default(), [24.; 4]);
        assert!(p.error.is_none(), "{:?}", p.error);
        assert_eq!(p.visible.len(), CHOICES.len());
        assert_eq!(p.positions.len(), CHOICES.len() - fixed.len());
        for widget in fixed {
            assert!(!p.positions.contains_key(widget.key()));
        }
        for added in &p.snapshot.widgets {
            let Some(encoded) = p.positions.get(&added.key) else { continue };
            let widget = Widget::parse(&added.key).unwrap();
            let at = crate::layout_state::decode_position(
                widget, *encoded, added.size, p.snapshot.screen,
            );
            for axis in 0..2 {
                let inset = crate::layout::EDGE_GAPS[axis];
                assert!(at[axis] >= inset - 0.01);
                assert!(at[axis] + added.size[axis] <= p.snapshot.screen[axis] - inset + 0.01);
                assert!((at[axis] - added.position[axis]).abs() < 0.01);
            }
            for other in &p.snapshot.widgets {
                if added.key == other.key || !p.visible.contains(&Widget::parse(&other.key).unwrap()) {
                    continue;
                }
                let gap = crate::layout::WIDGET_GAP - 0.01;
                assert!((0..2).any(|axis|
                    at[axis] + added.size[axis] + gap <= other.position[axis]
                        || other.position[axis] + other.size[axis] + gap <= at[axis]),
                    "{} is too close to {}", added.key, other.key);
            }
        }
        let patch = d.patch(&p, &Registry::default()).unwrap();
        let mut applied = raw.clone();
        for (ptr, e) in patch.changes() {
            widget::put(&mut applied, ptr, e.desired.clone()).unwrap();
        }
        assert_eq!(applied["unknown"], raw["unknown"]);
        assert_eq!(applied["location"], raw["location"]);
        assert!(!d.baseline.to_string().contains("Zagreb"));
        assert!(!d.baseline.to_string().contains("/keep"));
    }
    #[test]
    fn setup_offers_the_daily_widgets_and_every_other_widget() {
        let mut offered: Vec<_> = DAILY.into_iter().chain(Widget::MORE).collect();
        let mut choices = CHOICES.to_vec();
        offered.sort_by_key(|w| w.key());
        choices.sort_by_key(|w| w.key());
        assert_eq!(choices, offered);
        // Devices, like the other tools, keeps its switch in its own section.
        let (c, raw, s, mut d) = fixture();
        assert!(!d.selected(Widget::Devices));
        d.toggle(Widget::Devices);
        assert!(d.config(&c).devices.enabled);
        let p = d.plan(&c, s, &Registry::default(), [24.; 4]);
        assert!(p.error.is_none(), "{:?}", p.error);
        let patch = d.patch(&p, &Registry::default()).unwrap();
        let mut applied = raw.clone();
        for (ptr, e) in patch.changes() {
            widget::put(&mut applied, ptr, e.desired.clone()).unwrap();
        }
        assert_eq!(applied["devices"]["enabled"], true);
    }
    #[test]
    fn each_setup_switch_round_trips_through_the_saved_layout() {
        let displays = Registry::default();
        for widget in CHOICES {
            let (_, mut raw, snapshot, _) = fixture();
            for _ in 0..2 {
                let before: Config = serde_json::from_value(raw.clone()).unwrap();
                let mut draft = Draft::new(&before, &raw, &snapshot);
                draft.toggle(widget);
                let plan = draft.plan(&before, snapshot.clone(), &displays, [24.; 4]);
                let patch = draft.patch(&plan, &displays).unwrap();
                for (pointer, entry) in patch.changes() {
                    widget::put(&mut raw, pointer, entry.desired.clone()).unwrap();
                }
                let saved: Config = serde_json::from_value(raw.clone()).unwrap();
                assert_ne!(
                    saved.widget_selected(widget),
                    before.widget_selected(widget),
                    "{widget:?}"
                );
                for other in CHOICES {
                    assert_eq!(
                        saved.widget_selected(other),
                        draft.selected(other),
                        "{widget:?} → {other:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn reorder_projects_the_same_normalized_positions_that_are_written() {
        let (c, _, s, mut d) = fixture();
        let before = d.active();
        d.move_to("notes", before[0].key(), &before);
        let plan = d.plan(&c, s.clone(), &Registry::default(), [24., 80., 24., 80.]);
        assert!(plan.error.is_none());
        assert_eq!(plan.visible[0], Widget::Notes);
        let patch = d.patch(&plan, &Registry::default()).unwrap();
        for w in &plan.visible {
            let g = plan
                .snapshot
                .widgets
                .iter()
                .find(|g| g.key == w.key())
                .unwrap();
            let ptr = format!("/widget_positions/{}", w.key());
            let saved: [f32; 2] = serde_json::from_value(
                patch
                    .iter()
                    .find(|(p, _)| *p == ptr)
                    .unwrap()
                    .1
                    .desired
                    .clone()
                    .unwrap(),
            )
            .unwrap();
            let actual = crate::layout_state::decode_position(*w, saved, g.size, s.screen);
            assert!(
                (actual[0] - g.position[0]).abs() < 0.01
                    && (actual[1] - g.position[1]).abs() < 0.01
            );
        }
        d.undo();
        assert_eq!(d.active(), before);
        assert!(!d.pending);
    }
    #[test]
    fn selecting_a_new_widget_keeps_existing_manual_positions_and_hidden_sizes() {
        let (mut c, _, s, mut d) = fixture();
        c.widget_sizes.insert("focus".into(), [360., 240.]);
        d.toggle(Widget::Music);
        let plan = d.plan(&c, s, &Registry::default(), [24.; 4]);
        assert!(plan.error.is_none());
        assert_eq!(plan.positions.keys().collect::<Vec<_>>(), vec!["music"]);
        assert_eq!(plan.config.widget_positions, c.widget_positions);
        assert_eq!(plan.config.widget_sizes, c.widget_sizes);
    }
    #[test]
    fn overflow_blocks_transaction_without_omitting_selected_widgets() {
        let (c, _, mut s, mut d) = fixture();
        s.screen = [400., 300.];
        d.reset_order(&d.active());
        let p = d.plan(&c, s, &Registry::default(), [24.; 4]);
        assert!(p.error.is_some());
        assert_eq!(p.visible.len(), 3);
        assert!(d.patch(&p, &Registry::default()).is_err());
    }
    #[test]
    fn empty_selection_is_valid_and_skips_placement() {
        let (c, _, s, mut d) = fixture();
        for w in CHOICES {
            if d.selected(w) {
                d.toggle(w);
            }
        }
        let p = d.plan(&c, s, &Registry::default(), [24.; 4]);
        assert!(p.visible.is_empty());
        assert!(p.positions.is_empty());
        assert!(p.error.is_none());
        assert!(!p.config.widgets_visible);
        assert!(!p.config.glance.enabled);
        assert!(!d.patch(&p, &Registry::default()).unwrap().is_empty());
    }
    #[test]
    fn persistent_draft_is_bounded_and_has_no_content_or_drag_state() {
        let (_, _, _, mut d) = fixture();
        d.dragging = Some("clock".into());
        d.focused = Some("clock".into());
        let serialized = serde_json::to_value(&d).unwrap();
        assert!(serialized.get("dragging").is_none());
        let restored: Draft = serde_json::from_value(serialized.clone()).unwrap();
        assert!(restored.valid());
        assert!(restored.dragging.is_none());
        let mut bad = serialized;
        bad["selected"] = serde_json::json!(["clock", "clock"]);
        assert!(!serde_json::from_value::<Draft>(bad).unwrap().valid());
        d.baseline["project_roots"] = serde_json::json!(["/private"]);
        assert!(!d.valid());
    }
    #[test]
    fn monitor_layout_keeps_other_displays_and_other_widgets() {
        let (_, mut raw, mut s, mut d) = fixture();
        raw["monitor_layouts"] = serde_json::json!({"clock":{"A":{"position":[0.5,0.5],"size":[320.,180.]},"B":{"position":[0.2,0.3]}}});
        let c = serde_json::from_value(raw.clone()).unwrap();
        d.baseline = baseline(&raw);
        s.monitors.insert("A".into(), s.screen);
        s.monitors.insert("B".into(), s.screen);
        s.display = Some(crate::layout_state::DisplayState {
            output: Some("A".into()),
            ready: true,
            epoch: 1,
        });
        for w in Widget::ALL {
            s.widget_displays.insert(
                w.key().into(),
                if w == Widget::Notes { "B" } else { "A" }.into(),
            );
        }
        d.target = "A".into();
        d.reset_order(&d.active());
        let p = d.plan(&c, s, &Registry::default(), [24.; 4]);
        assert_eq!(p.elsewhere, vec![Widget::Notes]);
        assert!(!p.positions.contains_key("notes"));
        let patch = d.patch(&p, &Registry::default()).unwrap();
        let value = patch
            .iter()
            .find(|(p, _)| *p == "/monitor_layouts/clock")
            .unwrap()
            .1
            .desired
            .as_ref()
            .unwrap();
        assert_eq!(value["B"], raw["monitor_layouts"]["clock"]["B"]);
        assert_eq!(
            value["A"]["size"],
            raw["monitor_layouts"]["clock"]["A"]["size"]
        );
    }
    #[test]
    fn auditfix_ob01_preview_does_not_retarget_captured_moves_or_new_selections() {
        let (c, raw, snapshot, mut draft) = fixture();
        draft.target = "B".into();
        draft.choose_display(Some("B".into()));
        draft.move_here();
        draft.choose_display(Some("A".into()));
        draft.target = "A".into();
        draft.toggle(Widget::Focus);
        let serialized = serde_json::to_value(&draft).unwrap();
        let draft: Draft = serde_json::from_value(serialized).unwrap();
        assert!(draft.valid());
        let plan = draft.plan(&c, snapshot, &Registry::default(), [24.; 4]);
        let patch = draft.patch(&plan, &Registry::default()).unwrap();
        let mut applied = raw;
        for (pointer, entry) in patch.changes() {
            widget::put(&mut applied, pointer, entry.desired.clone()).unwrap();
        }
        for key in ["clock", "weather", "notes"] {
            assert_eq!(
                plan.config.widget_monitors[key].display.as_deref(),
                Some("B")
            );
            assert_eq!(applied["widget_monitors"][key]["display"], "B");
        }
        assert!(!draft.destinations.contains_key("focus"));
        assert_eq!(draft.display.as_deref(), Some("A"));
    }

    #[test]
    fn auditfix_ob02_setup_order_preserves_other_display_and_local_undo() {
        let (c, _, snapshot, mut draft) = fixture();
        draft.toggle(Widget::Focus);
        draft.setup_order = ["clock", "weather", "notes", "focus"]
            .map(String::from)
            .to_vec();
        draft.order = draft.setup_order.clone();
        draft.target = "A".into();
        draft.move_to("weather", "clock", &[Widget::Clock, Widget::Weather]);
        draft.target = "B".into();
        draft.move_to("focus", "notes", &[Widget::Notes, Widget::Focus]);
        let before = draft.order.clone();
        let mut a = snapshot.clone();
        a.display = Some(crate::layout_state::DisplayState {
            output: Some("A".into()),
            ready: true,
            epoch: 1,
        });
        for w in [Widget::Clock, Widget::Weather, Widget::Notes, Widget::Focus] {
            a.widget_displays.insert(
                w.key().into(),
                if matches!(w, Widget::Clock | Widget::Weather) {
                    "A"
                } else {
                    "B"
                }
                .into(),
            );
        }
        let before_plan = draft.plan(&c, a.clone(), &Registry::default(), [24.; 4]);
        draft.reset_order(&[Widget::Notes, Widget::Focus]);
        assert_eq!(draft.order, ["weather", "clock", "notes", "focus"]);
        assert_eq!(draft.arranged_on, ["A", "B"]);
        let after_plan = draft.plan(&c, a, &Registry::default(), [24.; 4]);
        assert_eq!(before_plan.positions, after_plan.positions);
        draft.undo();
        assert_eq!(draft.order, before);
    }

    #[test]
    fn auditfix_ob03_pack_uses_and_preserves_saved_viewports() {
        let (_, mut raw, mut snapshot, _) = fixture();
        raw["enabled_widgets"] = serde_json::json!(["devbox"]);
        raw["widget_sizes"] = serde_json::json!({"devbox":[360,180],"notes":[360,180]});
        let config: Config = serde_json::from_value(raw.clone()).unwrap();
        let system = snapshot
            .widgets
            .iter_mut()
            .find(|g| g.key == "devbox")
            .unwrap();
        system.size = [360., 226.];
        system.natural_size = Some([360., 226.]);
        system.natural_height = Some(226.);
        let mut draft = Draft::new(&config, &raw, &snapshot);
        draft.setup_order = vec!["devbox".into(), "notes".into()];
        draft.reset_order(&draft.active());
        let plan = draft.plan(
            &config,
            snapshot.clone(),
            &Registry::default(),
            [24., 88., 24., 88.],
        );
        assert!(plan.error.is_none(), "{:?}", plan.error);
        let geometry = |key| plan.snapshot.widgets.iter().find(|g| g.key == key).unwrap();
        assert_eq!(geometry("devbox").size, [360., 180.]);
        assert_eq!(geometry("devbox").position, [24., 88.]);
        assert_eq!(geometry("notes").position, [24., 288.]);
        let mut applied = raw.clone();
        for (pointer, entry) in draft.patch(&plan, &Registry::default()).unwrap().changes() {
            widget::put(&mut applied, pointer, entry.desired.clone()).unwrap();
        }
        assert_eq!(applied["widget_sizes"], raw["widget_sizes"]);
        for widget in [Widget::Devbox, Widget::Notes] {
            let size = crate::layout::sized(widget, [360., 180.], snapshot.screen);
            let actual = crate::layout_state::decode_position(
                widget,
                plan.positions[widget.key()],
                size,
                snapshot.screen,
            );
            assert!((actual[1] - geometry(widget.key()).position[1]).abs() < 0.01);
        }
        snapshot.screen = [420., 420.];
        assert!(
            draft
                .plan(&config, snapshot, &Registry::default(), [24.; 4])
                .error
                .is_some()
        );
    }
}
