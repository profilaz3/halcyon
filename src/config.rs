use crate::drawer::Widget;
use cosmic::iced::Color;
use serde::{Deserialize, Serialize};

pub mod edge_menu;
pub(crate) mod living;
pub mod monitors;
mod repair;
pub(crate) mod stacks;
pub(crate) mod time_format;
mod widget_colors;
pub(crate) mod workspaces;

pub use repair::{
    Repair, check_config_change, config_from_value, repair_config_value, repair_note,
};
pub use time_format::{saved_format_24h, saved_format_subscription};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Location {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
    /// Local city metadata. Older preferences remain readable; solar rules
    /// require an explicit city confirmation when its zone is missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    #[serde(skip)]
    pub design_problem: Option<String>,
    /// The problem is the settings file itself: it is there but can't be
    /// read as settings. Settings offers its repair; nothing replaces it.
    #[serde(skip)]
    pub settings_damaged: bool,
    pub theme: String,
    /// Read-only desktop colors, cached outside the saved configuration.
    /// Rendering never reads files or changes COSMIC preferences.
    #[serde(skip)]
    pub desktop_palette: Option<Palette>,
    #[serde(skip)]
    pub theme_cache: std::cell::RefCell<Option<crate::desktop_theme::Cache>>,
    /// A compact, in-memory observation of the active wallpaper.
    #[serde(skip)]
    pub wallpaper_lighting: Option<crate::desktop_theme::Lighting>,
    /// The desktop chose glass but draws no lens behind its cards now: the
    /// wallpaper is still loading, or the computer has no graphics card.
    #[serde(skip)]
    pub lens_missing: bool,
    /// Snapshot shared by the desktop renderers, never stored in a look.
    #[serde(skip)]
    pub local_evening: bool,
    /// Widget choices the saved file holds: the person's own, even where
    /// they equal the defaults. Not saved; filled when a file is read.
    #[serde(skip)]
    pub saved: SavedChoices,
    /// Saved values this version couldn't use as written (unknown choices,
    /// numbers out of range): defaults or the nearest accepted numbers are
    /// used instead, and the file keeps them. Filled when a file is read.
    #[serde(skip)]
    pub repaired: Vec<Repair>,
    pub location: Option<Location>,
    pub enabled_widgets: Vec<String>,
    pub widgets_visible: bool,
    pub widget_order: Vec<String>,
    pub meeting_notice_minutes: i64,
    pub calendar_show_today: bool,
    pub calendar_show_tomorrow: bool,
    pub calendar_private: bool,
    /// The agenda shows the next seven days, today first, with a heading
    /// for each day. Today and Tomorrow are then part of it.
    pub calendar_show_week: bool,
    /// All-day events are listed; off, the agenda shows timed events only.
    pub calendar_all_day: bool,
    /// Today's events that have ended leave the agenda instead of folding
    /// under Earlier.
    pub calendar_hide_finished: bool,
    /// Each event's marker uses its calendar's own color; off, the accent.
    pub calendar_colors: bool,
    /// The event's place is shown under its title where the card has room.
    pub calendar_show_location: bool,
    pub project_roots: Vec<String>,
    pub project_open_command: String,
    /// Git common directory to launcher. An empty command explicitly selects Files.
    pub project_open_commands: std::collections::BTreeMap<String, String>,
    pub project_resume_enabled: bool,
    pub project_resume_editor: String,
    pub refresh_intervals: RefreshIntervals,
    pub appearance: Appearance,
    pub materials: crate::materials::Materials,
    #[serde(default = "yes")]
    pub material_motion: bool,
    #[serde(default, skip_serializing_if = "crate::rain::Preferences::is_default")]
    pub rain: crate::rain::Preferences,
    /// Widget text font family; `None` uses the widget style's own.
    pub widget_font: Option<String>,
    /// The clock's font family; `None` follows `widget_font`, then the style.
    pub clock_font: Option<String>,
    pub clock: ClockPreferences,
    pub moments: crate::moments::Moments,
    pub recipes: crate::recipes::Applied,
    pub weather: WeatherPreferences,
    pub glance: GlancePreferences,
    pub devbox: DevboxPreferences,
    /// Local compositor connection name; None chooses a deterministic fallback.
    pub widget_display: Option<String>,
    pub widget_monitors: std::collections::BTreeMap<String, monitors::WidgetMonitor>,
    pub monitor_layouts: std::collections::BTreeMap<
        String,
        std::collections::BTreeMap<String, monitors::MonitorLayout>,
    >,
    pub widget_positions: std::collections::BTreeMap<String, [f32; 2]>,
    /// The saved places Halcyon found by itself when a widget was switched
    /// on, oldest first. One counts as long as the widget is still there:
    /// whoever moves it need not know about this list.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub found_places: Vec<(String, [f32; 2])>,
    /// Explicit logical-pixel dimensions; absence preserves content-sized layout.
    pub widget_sizes: std::collections::BTreeMap<String, [f32; 2]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub widget_stacks: Vec<stacks::WidgetStack>,
    #[serde(skip_serializing_if = "workspaces::Preferences::empty")]
    pub workspace_identities: workspaces::Preferences,
    #[serde(skip)]
    pub active_workspace: Option<Box<workspaces::Active>>,
    pub placement: PlacementPreferences,
    pub music: MusicPreferences,
    pub notes: NotesPreferences,
    pub focus: FocusPreferences,
    pub devices: DevicesPreferences,
    pub messages: MessagesPreferences,
    pub markets: crate::markets::Preferences,
    pub folder: crate::folder::Preferences,
    pub tiles: crate::tiles::Preferences,
    pub mixer: crate::widgets::mixer::Preferences,
    pub storage: crate::widgets::storage::Preferences,
    pub github: crate::widgets::github::Preferences,
    pub network: crate::widgets::network::Preferences,
    pub clipboard: crate::widgets::clipboard::Preferences,
    pub countdown: crate::widgets::countdown::Preferences,
    pub habits: crate::widgets::habits::Preferences,
    pub briefing: crate::widgets::desk::Briefing,
    pub quick_launch: crate::widgets::desk::QuickLaunch,
    pub scratchpad: crate::widgets::desk::Scratchpad,
    /// The edge sidebar slides in and out; off, it appears and hides at
    /// once (Pop!_OS › Motion).
    pub sidebar_slide: bool,
    /// The menu on the screen edge: its strip, how it opens, what it lists.
    #[serde(default, skip_serializing_if = "edge_menu::EdgeMenu::is_default")]
    pub edge_menu: edge_menu::EdgeMenu,
    pub settings_animations: bool,
    /// Colors, corners and movement of Halcyon's own windows.
    pub window_style: WindowStyle,
    /// Explanations are shown under every setting instead of on its title.
    pub show_explanations: bool,
    pub activity_island: crate::activity_island::preferences::Preferences,
    pub setup_dismissed: bool,
    pub islands_offer_dismissed: bool,
    /// First-run setup was finished, skipped or cancelled.
    pub onboarded: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            design_problem: None,
            settings_damaged: false,
            theme: "lavender".into(),
            desktop_palette: None,
            saved: SavedChoices::default(),
            repaired: Vec::new(),
            theme_cache: Default::default(),
            wallpaper_lighting: None,
            lens_missing: false,
            local_evening: false,
            location: None,
            widgets_visible: true,
            enabled_widgets: Widget::ALL
                .into_iter()
                .filter(|widget| !widget.floating())
                .map(|w| w.key().into())
                .collect(),
            widget_order: ["weather", "devbox", "calendar", "projects"]
                .map(String::from)
                .to_vec(),
            meeting_notice_minutes: 10,
            calendar_show_today: true,
            calendar_show_tomorrow: false,
            calendar_private: false,
            calendar_show_week: false,
            calendar_all_day: true,
            calendar_hide_finished: false,
            calendar_colors: true,
            calendar_show_location: false,
            project_roots: vec![],
            project_open_command: String::new(),
            project_open_commands: Default::default(),
            project_resume_enabled: false,
            project_resume_editor: String::new(),
            refresh_intervals: RefreshIntervals::default(),
            appearance: Appearance::default(),
            materials: Default::default(),
            material_motion: true,
            rain: Default::default(),
            widget_font: None,
            clock_font: None,
            clock: ClockPreferences::default(),
            moments: Default::default(),
            recipes: Default::default(),
            weather: WeatherPreferences::default(),
            glance: GlancePreferences::default(),
            devbox: DevboxPreferences::default(),
            widget_display: None,
            widget_monitors: Default::default(),
            monitor_layouts: Default::default(),
            widget_positions: std::collections::BTreeMap::new(),
            found_places: Vec::new(),
            widget_sizes: Default::default(),
            widget_stacks: Vec::new(),
            workspace_identities: Default::default(),
            active_workspace: None,
            placement: PlacementPreferences::default(),
            music: MusicPreferences::default(),
            notes: NotesPreferences::default(),
            focus: FocusPreferences::default(),
            devices: DevicesPreferences::default(),
            messages: MessagesPreferences::default(),
            markets: crate::markets::Preferences::default(),
            folder: Default::default(),
            tiles: Default::default(),
            mixer: Default::default(),
            storage: Default::default(),
            github: Default::default(),
            network: Default::default(),
            clipboard: Default::default(),
            countdown: Default::default(),
            habits: Default::default(),
            briefing: Default::default(),
            quick_launch: Default::default(),
            scratchpad: Default::default(),
            sidebar_slide: true,
            edge_menu: edge_menu::EdgeMenu::default(),
            settings_animations: true,
            window_style: WindowStyle::default(),
            show_explanations: false,
            activity_island: Default::default(),
            setup_dismissed: false,
            islands_offer_dismissed: false,
            onboarded: false,
        }
    }
}
impl Config {
    /// Personal system widgets reuse the same sampler and only request their parts.
    /// Built-in preferences stay intact for Use built-in and Undo.
    pub fn devbox_sampling(&self) -> std::borrow::Cow<'_, DevboxPreferences> {
        let Some(recipe) = &self.recipes.devbox else {
            return std::borrow::Cow::Borrowed(&self.devbox);
        };
        use crate::recipes::Part;
        let has = |part| recipe.parts.contains(&part);
        std::borrow::Cow::Owned(DevboxPreferences {
            cpu: has(Part::Cpu),
            memory: has(Part::Memory),
            memory_cache: false,
            swap: false,
            disk: has(Part::Disk),
            network: has(Part::Network),
            gpu: has(Part::Gpu),
            uptime: has(Part::Uptime),
            power: has(Part::Power),
            services: false,
            watched: Vec::new(),
            history: Default::default(),
            order: Vec::new(),
        })
    }

    pub fn path() -> Option<std::path::PathBuf> {
        std::env::var_os("DESKTOP_CARDS_CONFIG")
            .map(std::path::PathBuf::from)
            .or_else(|| crate::paths::config_dir().map(|dir| dir.join("config.json")))
    }
    pub fn load() -> Self {
        let problem = crate::design::commands::pending_problem();
        match (Self::try_load(), problem) {
            (Ok(config), None) => config,
            (result, pending) => {
                // A settings file that is there but can't be read is never
                // quietly replaced by defaults: it gets the same repair as a
                // widget design, and setup isn't offered again meanwhile.
                let damaged = pending
                    .is_none()
                    .then(|| Self::path().as_deref().and_then(damaged_file))
                    .flatten();
                let error = pending.or_else(|| result.err());
                let mut config = if damaged.is_some()
                    || crate::design::commands::pending_problem().is_some()
                    || Self::path()
                        .as_deref()
                        .is_some_and(crate::design::storage::managed)
                {
                    Self {
                        settings_damaged: damaged.is_some(),
                        design_problem: damaged.or(error),
                        widgets_visible: false,
                        enabled_widgets: vec![],
                        onboarded: true,
                        ..Self::default()
                    }
                } else {
                    Self::default()
                };
                let _ = config.refresh_cosmic_clock();
                config
            }
        }
    }
    pub fn try_load() -> Result<Self, String> {
        let path = Self::path().ok_or("Configuration directory unavailable")?;
        Self::read_at(&path)
    }
    fn read_at(path: &std::path::Path) -> Result<Self, String> {
        let text = read_config_text(path)?.ok_or("No saved settings")?;
        let mut config = Self::from_bytes(text.as_bytes())?;
        config.validate()?;
        config.normalize_policy();
        let _ = config.refresh_desktop_palette();
        let _ = config.refresh_cosmic_clock();
        Ok(config)
    }
    /// A saved file's contents, remembering which widget choices it holds.
    /// Values this version can't use are set aside one by one
    /// (`repair_config_value`); the rest of the file is kept.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let value: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        Self::from_value_repaired(value)
    }
    fn from_value_repaired(value: serde_json::Value) -> Result<Self, String> {
        let (value, repaired) = repair_config_value(&value)?;
        let saved = SavedChoices::of(&value);
        let mut config: Self = serde_json::from_value(value).map_err(|e| e.to_string())?;
        if config.appearance.evening_warmth {
            config.local_evening = living::local_evening();
        }
        config.saved = saved;
        config.repaired = repaired;
        Ok(config)
    }
    pub(crate) fn from_saved_value(value: serde_json::Value) -> Result<Self, String> {
        let mut config = Self::from_value_repaired(value)?;
        config.normalize_policy();
        let _ = config.refresh_desktop_palette();
        let _ = config.refresh_cosmic_clock();
        Ok(config)
    }
    /// Old files infer the source; explicit policy is authoritative thereafter.
    fn normalize_policy(&mut self) {
        self.markets.normalize();
        if let Some(policy) = self.appearance.color_policy {
            self.appearance.wallpaper_colors = policy == ColorPolicy::Wallpaper;
            if policy == ColorPolicy::Theme {
                self.appearance.accent = None;
            }
        }
    }
    fn validate(&self) -> Result<(), String> {
        self.rain.validate()?;
        self.recipes.validate()?;
        self.validate_monitors()?;
        stacks::validate(&self.widget_stacks)?;
        self.workspace_identities.validate()?;
        crate::widgets::validate(self)?;
        if self
            .widget_display
            .as_deref()
            .is_some_and(|name| !crate::displays::valid_name(name))
        {
            return Err("Choose a valid display connection name".into());
        }
        if !matches!(self.placement.columns, 12 | 16 | 24) {
            return Err("Choose a supported desktop grid size".into());
        }
        if !(1..=60).contains(&self.meeting_notice_minutes) {
            return Err("Meeting highlights must be between 1 and 60 minutes".into());
        }
        if !(MIN_CARD_OPACITY..=100).contains(&self.appearance.opacity) {
            return Err(format!(
                "Card opacity must be between {MIN_CARD_OPACITY} and 100 percent"
            ));
        }
        if self.appearance.corner_radius > 32 {
            return Err("Card corners must be between 0 and 32 pixels".into());
        }
        if self.appearance.border_opacity > 50 {
            return Err("Card outlines must be between 0 and 50 percent".into());
        }
        if self.appearance.widget_tint > 100 {
            return Err("Widget tint must be between 0 and 100 percent".into());
        }
        if self.glance.opacity > 100 {
            return Err("Glance panel opacity must be between 0 and 100 percent".into());
        }
        if !(50..=200).contains(&self.clock.scale) {
            return Err("Clock size must be between 50 and 200 percent".into());
        }
        for position in self.widget_positions.values() {
            if position
                .iter()
                .any(|value| !value.is_finite() || !(0.0..=1.0).contains(value))
            {
                return Err("Widget positions must be within the desktop".into());
            }
        }
        if self
            .widget_sizes
            .iter()
            .any(|(key, size)| Widget::parse(key).is_none() || !crate::layout::valid_size(*size))
        {
            return Err(
                "Widget sizes must contain two finite dimensions between 1 and 32768 pixels".into(),
            );
        }
        self.materials.validate()?;
        self.music.validate()?;
        self.focus.validate()?;
        self.edge_menu.validate()?;
        for widget in Widget::ALL.into_iter().filter(|widget| !widget.is_tool()) {
            let (min, max) = RefreshIntervals::bounds(widget);
            if !(min..=max).contains(&self.refresh_intervals.seconds(widget)) {
                return Err(format!(
                    "{} refresh must be between {min} and {max} seconds",
                    widget.title()
                ));
            }
        }
        Ok(())
    }
    /// Glass keeps a thin fill of its own, because the lens behind the card
    /// carries its text. Without the lens the card keeps its full fill.
    fn glass_palette(&self, mut palette: Palette) -> Palette {
        if !self.lens_missing
            && let Some(glass) = crate::widget_style::selected_glass(self)
            && palette.background.a > 0.
            && !self.appearance.contrast_assist
        {
            palette.background.a = f32::from(glass.opacity) / 100.;
        }
        palette
    }
    pub fn palette(&self) -> Palette {
        if let Some(frame) = crate::widget_style::transition::current(|look| look.card) {
            return self.glass_palette(frame);
        }
        if let Some(roles) = self.theme_roles() {
            return self.glass_palette(roles.card);
        }
        self.living_palette(self.legacy_palette())
    }
    /// Older looks share one palette across cards, wallpaper and popups.
    /// Keep a copy without card-only lighting for the latter two roles.
    pub(crate) fn legacy_palette(&self) -> Palette {
        let mut palette = match self.appearance.color_source {
            ColorSource::Desktop => self
                .desktop_palette
                .unwrap_or_else(|| Palette::named(&self.theme)),
            ColorSource::Custom => self
                .appearance
                .accent
                .map_or_else(|| Palette::named(&self.theme), Palette::from_accent),
        };
        palette.background.a = f32::from(self.appearance.opacity.clamp(MIN_CARD_OPACITY, 100)) / 100.;
        if self.appearance.contrast_assist {
            palette = crate::widget_style::readable(palette);
        }
        self.glass_palette(crate::materials::palette(
            palette,
            self.materials.widgets(),
            self.appearance.contrast_assist,
        ))
    }
    /// Personal recipes own their visible parts; built-in preferences stay intact.
    pub fn music_artwork(&self) -> bool {
        if self.music.visualizer.circle != crate::tools::visualizer::Circle::Off {
            return false;
        }
        self.recipes
            .music
            .as_ref()
            .map_or(self.music.show_artwork, |r| {
                r.parts.contains(&crate::recipes::Part::Artwork)
            })
    }
    /// The actual card containing this item, including a grouped section.
    pub fn widget_host(&self, widget: Widget) -> Widget {
        if self.glance.enabled && matches!(widget, Widget::Clock | Widget::Weather | Widget::Calendar) {
            Widget::Glance
        } else {
            widget
        }
    }
    pub fn widget_visible(&self, widget: Widget) -> bool {
        if !self.widgets_visible || !self.workspace_allows(widget) {
            return false;
        }
        if widget == Widget::Glance || widget.is_tool() {
            return self.widget_enabled(widget);
        }
        if self.glance.enabled
            && matches!(widget, Widget::Clock | Widget::Weather | Widget::Calendar)
        {
            return false;
        }
        self.widget_enabled(widget)
    }
    /// Saved individual visibility is retained while Glance combines its sections.
    pub fn widget_enabled(&self, widget: Widget) -> bool {
        match widget {
            Widget::Glance => return self.glance.enabled,
            Widget::Music => return self.music.enabled,
            Widget::Notes => return self.notes.enabled,
            Widget::Focus => return self.focus.enabled,
            Widget::Devices => return self.devices.enabled,
            Widget::Messages => return self.messages.enabled,
            Widget::Markets => return self.markets.enabled,
            Widget::Folder => return self.folder.enabled,
            Widget::Tiles => return self.tiles.enabled,
            Widget::Mixer => return self.mixer.enabled,
            Widget::Storage => return self.storage.enabled,
            Widget::Github => return self.github.enabled,
            Widget::Network => return self.network.enabled,
            Widget::Clipboard => return self.clipboard.enabled,
            Widget::Countdown => return self.countdown.enabled,
            Widget::Habits => return self.habits.enabled,
            Widget::Briefing => return self.briefing.enabled,
            Widget::QuickLaunch => return self.quick_launch.enabled,
            Widget::Scratchpad => return self.scratchpad.enabled,
            _ => {}
        }
        self.enabled_widgets.iter().any(|key| key == widget.key())
    }
    /// Turning Daily overview off now would leave no clock, weather or calendar
    /// of their own, so the same change brings back the clock and weather.
    pub fn glance_off_restores_time(&self) -> bool {
        self.glance.enabled
            && ![Widget::Clock, Widget::Weather, Widget::Calendar]
                .into_iter()
                .any(|widget| self.widget_enabled(widget))
    }
    /// The saved choice shown in Settings, independent of the master visibility switch.
    /// When Daily overview is enabled, its section choices replace standalone toggles.
    pub fn widget_selected(&self, widget: Widget) -> bool {
        if self.glance.enabled {
            match widget {
                Widget::Clock => return self.glance.show_clock,
                Widget::Weather => return self.glance.show_weather,
                Widget::Calendar => return self.glance.show_calendar,
                _ => {}
            }
        }
        self.widget_enabled(widget)
    }
    pub fn data_visible(&self, widget: Widget) -> bool {
        if !self.widgets_visible
            || (self.glance.enabled
                && !self.workspace_allows(Widget::Glance)
                && matches!(widget, Widget::Clock | Widget::Weather | Widget::Calendar))
        {
            return false;
        }
        if self.glance.enabled {
            match widget {
                Widget::Clock => return self.glance.show_clock,
                Widget::Weather => return self.glance.show_weather,
                Widget::Calendar => return self.glance.show_calendar,
                _ => {}
            }
        }
        self.widget_visible(widget)
    }
    /// Who chose `position`, the saved place of widget `key` on a display.
    pub fn placed(&self, key: &str, position: Option<&[f32; 2]>) -> crate::layout::fit::Placed {
        use crate::layout::fit::Placed;
        let Some(position) = position else {
            return Placed::Automatic;
        };
        self.found_places
            .iter()
            .position(|(widget, at)| widget == key && at == position)
            .map_or(Placed::ByPerson, Placed::Found)
    }
    /// Glance and the tools are placed by their own position in every mode.
    pub fn has_custom_positions(&self) -> bool {
        !self.widget_stacks.is_empty() || self.widget_positions
            .keys()
            .chain(self.widget_sizes.keys())
            .chain(self.monitor_layouts.iter().filter_map(|(key, layouts)| {
                layouts
                    .values()
                    .any(|layout| layout.position.is_some() || layout.size.is_some())
                    .then_some(key)
            }))
            .any(|key| Widget::parse(key).is_none_or(|widget| !widget.floating()))
    }
    pub fn project_command(&self, repository: &str) -> &str {
        self.project_open_commands
            .get(repository)
            .unwrap_or(&self.project_open_command)
    }

    pub fn save_project_command(repository: &str, command: Option<&str>) -> Result<Self, String> {
        let path = Self::path().ok_or("Configuration directory unavailable")?;
        let value = patch_config(&path, |value| {
            let commands = value
                .as_object_mut()
                .ok_or("Invalid configuration")?
                .entry("project_open_commands")
                .or_insert_with(|| serde_json::json!({}))
                .as_object_mut()
                .ok_or("Invalid project launchers")?;
            if let Some(command) = command {
                commands.insert(repository.to_owned(), command.into());
            } else {
                commands.remove(repository);
            }
            Ok(())
        })?;
        Self::from_saved_value(value)
    }

    pub fn save_changes(changes: serde_json::Value) -> Result<Self, String> {
        let path = Self::path().ok_or("Configuration directory unavailable")?;
        Self::save_changes_at(&path, changes)
    }
    pub fn save_rain(
        expected: &crate::rain::Preferences,
        next: &crate::rain::Preferences,
    ) -> Result<Self, String> {
        next.validate()?;
        let path = Self::path().ok_or("Configuration directory unavailable")?;
        let value = patch_config(&path, |value| {
            let current: Self = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
            if &current.rain != expected && &current.rain != next {
                return Err(
                    "Weather effects changed elsewhere. Reopen Weather before trying again."
                        .into(),
                );
            }
            value["rain"] = serde_json::to_value(next).map_err(|e| e.to_string())?;
            Ok(())
        })?;
        Self::from_saved_value(value)
    }
    fn save_changes_at(path: &std::path::Path, changes: serde_json::Value) -> Result<Self, String> {
        let changes = changes.as_object().ok_or("Settings must be an object")?;
        let value = patch_config(path, |value| {
            for (key, change) in changes {
                value[key] = change.clone();
            }
            Ok(())
        })?;
        Self::from_saved_value(value)
    }
    pub fn save_refresh(widget: Widget, seconds: u64) -> Result<Self, String> {
        let path = Self::path().ok_or("Configuration directory unavailable")?;
        Self::save_refresh_at(&path, widget, seconds)
    }
    pub fn save_activity_preferences(changes: serde_json::Value) -> Result<Self, String> {
        let path = Self::path().ok_or("Configuration directory unavailable")?;
        Self::save_section_at(&path, "activity_island", changes)
    }
    pub fn save_appearance(changes: serde_json::Value) -> Result<Self, String> {
        let path = Self::path().ok_or("Configuration directory unavailable")?;
        Self::save_section_at(&path, "appearance", changes)
    }
    /// Legacy direct palette entrypoint. Graphical shared Colors uses the
    /// desktop journal; this local-only writer also clears a picked accent.
    #[allow(dead_code)]
    pub fn save_widget_theme(theme: &str) -> Result<Self, String> {
        let path = Self::path().ok_or("Configuration directory unavailable")?;
        Self::save_widget_theme_at(&path, theme)
    }
    fn save_widget_theme_at(path: &std::path::Path, theme: &str) -> Result<Self, String> {
        if !Palette::CHOICES.iter().any(|(name, _)| *name == theme) {
            return Err("Choose a supported widget palette".into());
        }
        let value = patch_config(path, |value| {
            value["theme"] = theme.into();
            if value.get("appearance").is_none() {
                value["appearance"] = serde_json::json!({});
            }
            value["appearance"]
                .as_object_mut()
                .ok_or("Appearance settings must be an object")?
                .insert(
                    "color_source".into(),
                    serde_json::json!(ColorSource::Custom),
                );
            value["appearance"]
                .as_object_mut()
                .expect("checked")
                .remove("accent");
            Ok(())
        })?;
        Self::from_saved_value(value)
    }
    pub fn save_widget_color_source(source: ColorSource) -> Result<Self, String> {
        Self::save_appearance(serde_json::json!({"color_source": source}))
    }
    pub fn save_clock(changes: serde_json::Value) -> Result<Self, String> {
        let path = Self::path().ok_or("Configuration directory unavailable")?;
        Self::save_section_at(&path, "clock", changes)
    }
    /// The clock's style and its font in one write.
    pub fn save_clock_style(
        clock: serde_json::Value,
        clock_font: serde_json::Value,
    ) -> Result<Self, String> {
        let path = Self::path().ok_or("Configuration directory unavailable")?;
        let clock = clock.as_object().ok_or("Settings must be an object")?;
        let value = patch_config(&path, |value| {
            if value.get("clock").is_none() {
                value["clock"] = serde_json::json!({});
            }
            let settings = value["clock"]
                .as_object_mut()
                .ok_or("clock settings must be an object")?;
            for (key, change) in clock {
                settings.insert(key.clone(), change.clone());
            }
            value["clock_font"] = clock_font;
            Ok(())
        })?;
        Self::from_saved_value(value)
    }
    pub fn save_weather(changes: serde_json::Value) -> Result<Self, String> {
        let path = Self::path().ok_or("Configuration directory unavailable")?;
        Self::save_section_at(&path, "weather", changes)
    }
    pub fn save_glance(changes: serde_json::Value) -> Result<Self, String> {
        let path = Self::path().ok_or("Configuration directory unavailable")?;
        Self::save_glance_at(&path, changes)
    }
    fn save_glance_at(path: &std::path::Path, changes: serde_json::Value) -> Result<Self, String> {
        let changes = changes
            .as_object()
            .ok_or("Glance settings must be an object")?;
        let value = patch_config(path, |value| {
            let latest: Self =
                serde_json::from_value(value.clone()).map_err(|error| error.to_string())?;
            if value.get("glance").is_none() {
                value["glance"] = serde_json::json!({});
            }
            let glance = value["glance"]
                .as_object_mut()
                .ok_or("Glance settings must be an object")?;
            // Editing sections before the first enable must not discard those
            // choices when the user subsequently turns the combined widget on.
            if !latest.glance.initialized
                && ["show_clock", "show_weather", "show_calendar"]
                    .iter()
                    .any(|key| changes.contains_key(*key))
            {
                for (widget, key) in [
                    (Widget::Clock, "show_clock"),
                    (Widget::Weather, "show_weather"),
                    (Widget::Calendar, "show_calendar"),
                ] {
                    glance.insert(key.into(), latest.widget_enabled(widget).into());
                }
                glance.insert("initialized".into(), true.into());
            }
            for (key, change) in changes {
                glance.insert(key.clone(), change.clone());
            }
            Ok(())
        })?;
        Self::from_saved_value(value)
    }
    /// The runtime knows the measured Clock origin; insert its initial Glance
    /// position without overwriting a placement saved concurrently in Settings.
    pub fn seed_glance_position(position: [f32; 2]) -> Result<Self, String> {
        let path = Self::path().ok_or("Configuration directory unavailable")?;
        Self::seed_glance_position_at(&path, position)
    }
    fn seed_glance_position_at(path: &std::path::Path, position: [f32; 2]) -> Result<Self, String> {
        let value = patch_config(path, |value| {
            if value.get("widget_positions").is_none() {
                value["widget_positions"] = serde_json::json!({});
            }
            value["widget_positions"]
                .as_object_mut()
                .ok_or("Widget positions must be an object")?
                .entry("glance")
                .or_insert_with(|| serde_json::json!(position));
            Ok(())
        })?;
        Self::from_saved_value(value)
    }
    pub fn save_devbox_history(key: &str, enabled: bool) -> Result<Self, String> {
        let path = Self::path().ok_or("Configuration directory unavailable")?;
        Self::save_devbox_history_at(&path, key, enabled)
    }
    fn save_devbox_history_at(
        path: &std::path::Path,
        key: &str,
        enabled: bool,
    ) -> Result<Self, String> {
        if !matches!(key, "cpu" | "memory" | "disk" | "network" | "gpu") {
            return Err("Choose a supported history graph".into());
        }
        let value = patch_config(path, |value| {
            if value.get("devbox").is_none() {
                value["devbox"] = serde_json::json!({});
            }
            let devbox = value["devbox"]
                .as_object_mut()
                .ok_or("Devbox settings must be an object")?;
            let history = devbox
                .entry("history")
                .or_insert_with(|| serde_json::json!({}));
            history
                .as_object_mut()
                .ok_or("History settings must be an object")?
                .insert(key.into(), enabled.into());
            Ok(())
        })?;
        Self::from_saved_value(value)
    }
    /// Saves members of a tool's section (`music`, `notes` or `focus`).
    pub fn save_tool(widget: Widget, changes: serde_json::Value) -> Result<Self, String> {
        if !widget.is_tool() {
            return Err("Choose a desktop tool".into());
        }
        let path = Self::path().ok_or("Configuration directory unavailable")?;
        Self::save_section_at(&path, widget.key(), changes)
    }
    pub fn save_devbox(changes: serde_json::Value) -> Result<Self, String> {
        let path = Self::path().ok_or("Configuration directory unavailable")?;
        Self::save_section_at(&path, "devbox", changes)
    }
    #[cfg(test)]
    fn save_layout_draft_at(
        path: &std::path::Path,
        positions: &std::collections::BTreeMap<String, [f32; 2]>,
        baseline_positions: &std::collections::BTreeMap<String, [f32; 2]>,
        sizes: &std::collections::BTreeMap<String, [f32; 2]>,
        baseline_sizes: &std::collections::BTreeMap<String, [f32; 2]>,
        implicit_positions: &std::collections::BTreeMap<String, [f32; 2]>,
        placement: PlacementPreferences,
        baseline_placement: PlacementPreferences,
    ) -> Result<Self, String> {
        Self::save_layout_context_at(
            path,
            &Default::default(),
            positions,
            baseline_positions,
            sizes,
            baseline_sizes,
            implicit_positions,
            placement,
            baseline_placement,
        )
    }
    /// Saves an Arrange gesture: the layout and the widgets shown or hidden
    /// in it, in one change. `shown` lists only the widgets this gesture
    /// showed or hid; one already as asked is left alone, so a side effect
    /// of an earlier one (Daily overview bringing back the clock) is kept.
    pub fn save_arrangement_on_displays(
        workspace: Option<workspaces::Scope>,
        contexts: &monitors::Contexts,
        positions: &std::collections::BTreeMap<String, [f32; 2]>,
        baseline_positions: &std::collections::BTreeMap<String, [f32; 2]>,
        sizes: &std::collections::BTreeMap<String, [f32; 2]>,
        baseline_sizes: &std::collections::BTreeMap<String, [f32; 2]>,
        implicit_positions: &std::collections::BTreeMap<String, [f32; 2]>,
        placement: PlacementPreferences,
        baseline_placement: PlacementPreferences,
        shown: &[(Widget, bool)],
        stacks: (&[stacks::WidgetStack], &[stacks::WidgetStack]),
    ) -> Result<Self, String> {
        let path = Self::path().ok_or("Configuration directory unavailable")?;
        Self::edit_layout_context_at(
            &path,
            workspace,
            contexts,
            positions,
            baseline_positions,
            sizes,
            baseline_sizes,
            implicit_positions,
            placement,
            baseline_placement,
            |value| {
                if workspace.is_some() {
                    workspaces::patch_shown(value, shown)?;
                } else {
                    Self::patch_shown(value, shown)?;
                }
                stacks::patch(value, stacks.0, stacks.1)
            },
        )
    }
    fn patch_shown(value: &mut serde_json::Value, shown: &[(Widget, bool)]) -> Result<(), String> {
        for &(widget, visible) in shown {
            let latest: Self =
                serde_json::from_value(value.clone()).map_err(|error| error.to_string())?;
            if latest.widget_visible(widget) != visible {
                Self::patch_widget_visibility(value, widget, visible)?;
            }
        }
        Ok(())
    }
    #[cfg(test)]
    fn save_layout_context_at(
        path: &std::path::Path,
        contexts: &monitors::Contexts,
        positions: &std::collections::BTreeMap<String, [f32; 2]>,
        baseline_positions: &std::collections::BTreeMap<String, [f32; 2]>,
        sizes: &std::collections::BTreeMap<String, [f32; 2]>,
        baseline_sizes: &std::collections::BTreeMap<String, [f32; 2]>,
        implicit_positions: &std::collections::BTreeMap<String, [f32; 2]>,
        placement: PlacementPreferences,
        baseline_placement: PlacementPreferences,
    ) -> Result<Self, String> {
        Self::edit_layout_context_at(
            path,
            None,
            contexts,
            positions,
            baseline_positions,
            sizes,
            baseline_sizes,
            implicit_positions,
            placement,
            baseline_placement,
            |_| Ok(()),
        )
    }
    pub(crate) fn edit_layout_context_at(
        path: &std::path::Path,
        workspace: Option<workspaces::Scope>,
        contexts: &monitors::Contexts,
        positions: &std::collections::BTreeMap<String, [f32; 2]>,
        baseline_positions: &std::collections::BTreeMap<String, [f32; 2]>,
        sizes: &std::collections::BTreeMap<String, [f32; 2]>,
        baseline_sizes: &std::collections::BTreeMap<String, [f32; 2]>,
        implicit_positions: &std::collections::BTreeMap<String, [f32; 2]>,
        placement: PlacementPreferences,
        baseline_placement: PlacementPreferences,
        extra: impl FnOnce(&mut serde_json::Value) -> Result<(), String>,
    ) -> Result<Self, String> {
        // Apply only edits made in this draft while holding the shared file lock.
        // Another editor may have moved untouched cards or changed the grid.
        let value = patch_config(path, |value| {
            // Workspace geometry follows the widget onto its assigned output.
            // Keep display identities and the default desktop out of this edit.
            let empty = monitors::Contexts::new();
            let (value, contexts) = match workspace {
                Some(scope) => (scope.layout_mut(value)?, &empty),
                None => (value, contexts),
            };
            let original_positions = value.get("widget_positions").cloned();
            let original_sizes = value.get("widget_sizes").cloned();
            let projected = serde_json::from_value::<Config>(value.clone())
                .map_err(|e| e.to_string())?
                .on_displays(contexts);
            // Project only monitor-owned members. Re-serializing unrelated
            // f32 values changes JSON precision and creates false conflicts.
            for key in contexts.keys() {
                for (section, map) in [
                    ("widget_positions", &projected.widget_positions),
                    ("widget_sizes", &projected.widget_sizes),
                ] {
                    if value.get(section).is_none() {
                        value[section] = serde_json::json!({});
                    }
                    let members = value[section]
                        .as_object_mut()
                        .ok_or("Invalid widget layout")?;
                    if let Some(entry) = map.get(key) {
                        members.insert(key.clone(), serde_json::json!(entry));
                    } else {
                        members.remove(key);
                    }
                }
            }
            let sizes_changed = sizes != baseline_sizes;
            if positions != baseline_positions || (sizes_changed && !implicit_positions.is_empty())
            {
                if value.get("widget_positions").is_none() {
                    value["widget_positions"] = serde_json::json!({});
                }
                let latest = value["widget_positions"]
                    .as_object_mut()
                    .ok_or("Widget positions must be an object")?;
                for key in baseline_positions.keys() {
                    if !positions.contains_key(key) {
                        latest.remove(key);
                    }
                }
                for (key, position) in positions {
                    if baseline_positions.get(key) != Some(position) {
                        latest.insert(key.clone(), serde_json::json!(position));
                    }
                }
                // A resized neighbor can change an automatic stack's anchors.
                // Pin the unchanged positions shown in the draft, but only if
                // they were implicit and no other editor has since placed them.
                for (key, position) in implicit_positions {
                    if sizes_changed && positions.get(key) == Some(position) {
                        latest
                            .entry(key.clone())
                            .or_insert_with(|| serde_json::json!(position));
                    }
                }
            }
            if sizes != baseline_sizes {
                if value.get("widget_sizes").is_none() {
                    value["widget_sizes"] = serde_json::json!({});
                }
                let latest = value["widget_sizes"]
                    .as_object_mut()
                    .ok_or("Widget sizes must be an object")?;
                for key in baseline_sizes.keys() {
                    if !sizes.contains_key(key) {
                        latest.remove(key);
                    }
                }
                for (key, size) in sizes {
                    if baseline_sizes.get(key) != Some(size) {
                        latest.insert(key.clone(), serde_json::json!(size));
                    }
                }
            }
            if placement != baseline_placement {
                if value.get("placement").is_none() {
                    value["placement"] = serde_json::json!({});
                }
                let latest = value["placement"]
                    .as_object_mut()
                    .ok_or("Placement settings must be an object")?;
                if placement.snap != baseline_placement.snap {
                    latest.insert("snap".into(), placement.snap.into());
                }
                if placement.columns != baseline_placement.columns {
                    latest.insert("columns".into(), placement.columns.into());
                }
            }
            for (key, display) in contexts {
                let before_position = projected.widget_positions.get(key).copied();
                let before_size = projected.widget_sizes.get(key).copied();
                let position: Option<[f32; 2]> = value["widget_positions"]
                    .get(key)
                    .map(|v| serde_json::from_value(v.clone()))
                    .transpose()
                    .map_err(|e| e.to_string())?;
                let size: Option<[f32; 2]> = value["widget_sizes"]
                    .get(key)
                    .map(|v| serde_json::from_value(v.clone()))
                    .transpose()
                    .map_err(|e| e.to_string())?;
                if position != before_position || size != before_size {
                    if value.get("monitor_layouts").is_none() {
                        value["monitor_layouts"] = serde_json::json!({});
                    }
                    if value["monitor_layouts"].get(key).is_none() {
                        value["monitor_layouts"][key] = serde_json::json!({});
                    }
                    value["monitor_layouts"][key][display] =
                        serde_json::json!(monitors::MonitorLayout { position, size });
                }
                // Temporary placements never overwrite the original/default layout.
                for (section, original) in [
                    ("widget_positions", &original_positions),
                    ("widget_sizes", &original_sizes),
                ] {
                    if let Some(old) = original.as_ref().and_then(|m| m.get(key)) {
                        value[section][key] = old.clone();
                    } else {
                        value[section].as_object_mut().unwrap().remove(key);
                    }
                }
            }
            extra(value)
        })?;
        Self::from_saved_value(value).map(|config| config.for_workspace(workspace))
    }
    fn save_section_at(
        path: &std::path::Path,
        section: &str,
        changes: serde_json::Value,
    ) -> Result<Self, String> {
        let changes = changes.as_object().ok_or("Settings must be an object")?;
        let value = patch_config(path, |value| {
            if value.get(section).is_none() {
                value[section] = serde_json::json!({});
            }
            let settings = value[section]
                .as_object_mut()
                .ok_or_else(|| format!("{section} settings must be an object"))?;
            for (key, change) in changes {
                settings.insert(key.clone(), change.clone());
            }
            Ok(())
        })?;
        Self::from_saved_value(value)
    }
    fn save_refresh_at(
        path: &std::path::Path,
        widget: Widget,
        seconds: u64,
    ) -> Result<Self, String> {
        let value = patch_config(path, |value| {
            if value.get("refresh_intervals").is_none() {
                value["refresh_intervals"] = serde_json::json!({});
            }
            let intervals = value["refresh_intervals"]
                .as_object_mut()
                .ok_or("Refresh intervals must be an object")?;
            let key = if widget == Widget::Glance {
                "clock"
            } else {
                widget.key()
            };
            intervals.insert(key.into(), seconds.into());
            Ok(())
        })?;
        Self::from_saved_value(value)
    }
    pub fn clock_margin(&self) -> i32 {
        if self.widget_visible(Widget::Clock) {
            82
        } else {
            -500
        }
    }
    pub fn calendar_margin(&self) -> i32 {
        if self.widget_visible(Widget::Calendar) {
            42
        } else {
            -368
        }
    }
    pub fn save_widget(&mut self, widget: Widget, visible: bool) -> Result<(), String> {
        let path = Self::path().ok_or("Configuration directory unavailable")?;
        self.save_widget_at(&path, widget, visible)
    }
    pub(crate) fn save_widget_at(
        &mut self,
        path: &std::path::Path,
        widget: Widget,
        visible: bool,
    ) -> Result<(), String> {
        self.write_widget(path, widget, |_| Ok(visible))
    }
    /// Turns `widget` to the other state of what is saved when this runs.
    /// Flipping what this copy holds would make the same change twice for two
    /// quick toggles.
    pub fn toggle_widget(&mut self, widget: Widget) -> Result<(), String> {
        let path = Self::path().ok_or("Configuration directory unavailable")?;
        let workspace = self.workspace_scope();
        self.write_widget(&path, widget, |value| {
            let saved = Self::from_value_repaired(value.clone())?.for_workspace(workspace);
            // While every widget is hidden, flip the saved choice: what the
            // desktop shows is off for all of them.
            Ok(!if saved.widgets_visible {
                saved.data_visible(widget)
            } else {
                saved.widget_selected(widget)
            })
        })
    }
    fn write_widget(
        &mut self,
        path: &std::path::Path,
        widget: Widget,
        choose: impl FnOnce(&serde_json::Value) -> Result<bool, String>,
    ) -> Result<(), String> {
        let workspace = self.workspace_scope();
        let value = patch_config(path, |value| {
            let visible = choose(value)?;
            if let Some(scope) = workspace {
                if visible && !self.workspace_can_add(widget) {
                    return Err(
                        "Enable this widget in Settings and allow widgets on this workspace first."
                            .into(),
                    );
                }
                workspaces::patch_shown(scope.layout_mut(value)?, &[(widget, visible)])
            } else {
                Self::patch_widget_visibility(value, widget, visible)
            }
        })?;
        *self = Self::from_saved_value(value)?.for_workspace(workspace);
        Ok(())
    }
    /// Shows or hides `widget` in a raw configuration, with the same Daily
    /// overview rules as the widget switches. One that appears gets its place
    /// in the same change, so one Undo takes back both.
    fn patch_widget_visibility(
        value: &mut serde_json::Value,
        widget: Widget,
        visible: bool,
    ) -> Result<(), String> {
        let read = |value: &serde_json::Value| -> Result<Self, String> {
            serde_json::from_value(value.clone()).map_err(|error| error.to_string())
        };
        let before = read(value)?;
        Self::patch_widget_switch(value, widget, visible)?;
        let after = read(value)?;
        // Daily overview takes the place of the cards it combines.
        if widget == Widget::Glance
            || before.widget_visible(widget)
            || !after.widget_visible(widget)
        {
            return Ok(());
        }
        let Some(new) = crate::layout_state::place_new(&before, &after, widget) else {
            return Ok(());
        };
        // Forget those that have been moved since.
        let mut found: Vec<_> = after
            .found_places
            .iter()
            .filter(|(key, at)| {
                after.widget_positions.get(key) == Some(at)
                    || after.monitor_layouts.get(key).is_some_and(|displays| {
                        displays.values().any(|layout| layout.position == Some(*at))
                    })
            })
            .cloned()
            .collect();
        for (widget, place) in new.places {
            let key = widget.key();
            if let Some(at) = place {
                let place = (key.to_owned(), at);
                found.retain(|earlier| *earlier != place);
                found.push(place);
            }
            let own = new
                .display
                .as_ref()
                .filter(|display| {
                    after
                        .monitor_layouts
                        .get(key)
                        .is_some_and(|layouts| layouts.contains_key(*display))
                });
            if let Some(display) = own {
                value["monitor_layouts"][key][display]["position"] = serde_json::json!(place);
                continue;
            }
            if value.get("widget_positions").is_none() {
                value["widget_positions"] = serde_json::json!({});
            }
            let positions = value["widget_positions"]
                .as_object_mut()
                .ok_or("Widget positions must be an object")?;
            match place {
                Some(place) => positions.insert(key.into(), serde_json::json!(place)),
                None => positions.remove(key),
            };
        }
        value["found_places"] = serde_json::json!(found);
        Ok(())
    }
    fn patch_widget_switch(
        value: &mut serde_json::Value,
        widget: Widget,
        visible: bool,
    ) -> Result<(), String> {
        if widget.is_tool() {
            // Tools keep their visibility in their own section, so older
            // profiles (which list `enabled_widgets`) leave them alone.
            let key = widget.key();
            if value.get(key).is_none() {
                value[key] = serde_json::json!({});
            }
            value[key]
                .as_object_mut()
                .ok_or_else(|| format!("{} settings must be an object", widget.title()))?
                .insert("enabled".into(), visible.into());
            return Ok(());
        }
        let latest: Self =
            serde_json::from_value(value.clone()).map_err(|error| error.to_string())?;
        let section = match widget {
            Widget::Clock => Some("show_clock"),
            Widget::Weather => Some("show_weather"),
            Widget::Calendar => Some("show_calendar"),
            _ => None,
        };
        if widget == Widget::Glance || (latest.glance.enabled && section.is_some()) {
            if value.get("glance").is_none() {
                value["glance"] = serde_json::json!({});
            }
            let glance = value["glance"]
                .as_object_mut()
                .ok_or("Glance settings must be an object")?;
            if widget == Widget::Glance {
                if visible && !latest.glance.initialized {
                    for (widget, key) in [
                        (Widget::Clock, "show_clock"),
                        (Widget::Weather, "show_weather"),
                        (Widget::Calendar, "show_calendar"),
                    ] {
                        glance.insert(key.into(), latest.widget_enabled(widget).into());
                    }
                    glance.insert("initialized".into(), true.into());
                }
                glance.insert("enabled".into(), visible.into());
                // Never leave the desktop without the time: the separate
                // clock and weather come back where they were saved.
                if !visible && latest.glance_off_restores_time() {
                    let mut widgets = latest.enabled_widgets.clone();
                    widgets.extend(["clock".to_string(), "weather".to_string()]);
                    value["enabled_widgets"] = serde_json::json!(widgets);
                }
            } else if let Some(key) = section {
                glance.insert(key.into(), visible.into());
            }
            return Ok(());
        }
        let mut widgets: Vec<String> = match value.get("enabled_widgets") {
            Some(list) => serde_json::from_value(list.clone()).map_err(|e| e.to_string())?,
            None => Self::default().enabled_widgets,
        };
        widgets.retain(|key| key != widget.key());
        if visible {
            widgets.push(widget.key().into());
        }
        value["enabled_widgets"] = serde_json::json!(widgets);
        Ok(())
    }
    pub fn ordered_cards(&self) -> Vec<Widget> {
        let mut order = Vec::new();
        for widget in self
            .widget_order
            .iter()
            .filter_map(|key| Widget::parse(key))
            .chain(Widget::CARDS)
        {
            if Widget::CARDS.contains(&widget) && !order.contains(&widget) {
                order.push(widget);
            }
        }
        order
    }
    pub fn save_order(&mut self, order: &[Widget]) -> Result<(), String> {
        let path = Self::path().ok_or("Configuration directory unavailable")?;
        self.save_order_at(&path, order)
    }
    pub fn ordered_right_cards(&self) -> Vec<Widget> {
        self.ordered_cards()
            .into_iter()
            .filter(|widget| matches!(widget, Widget::Weather | Widget::Devbox | Widget::Projects))
            .filter(|widget| !self.glance.enabled || *widget != Widget::Weather)
            .collect()
    }
    fn save_order_at(&mut self, path: &std::path::Path, order: &[Widget]) -> Result<(), String> {
        let saved = patch_config(path, |value| {
            let latest: Self =
                serde_json::from_value(value.clone()).map_err(|error| error.to_string())?;
            let keys: Vec<String> = if latest.glance.enabled && !order.contains(&Widget::Weather) {
                // Weather belongs to Glance for now. Reorder only the visible
                // right-column slots, keeping Weather's old slot for restoration.
                let mut moved = order.iter();
                latest
                    .ordered_cards()
                    .into_iter()
                    .filter(|widget| {
                        matches!(widget, Widget::Weather | Widget::Devbox | Widget::Projects)
                    })
                    .map(|widget| {
                        if order.contains(&widget) {
                            *moved.next().unwrap_or(&widget)
                        } else {
                            widget
                        }
                    })
                    .map(|widget| widget.key().into())
                    .collect()
            } else {
                order.iter().map(|widget| widget.key().into()).collect()
            };
            value["widget_order"] = serde_json::json!(keys);
            Ok(())
        })?;
        self.widget_order = serde_json::from_value(saved["widget_order"].clone())
            .map_err(|error| error.to_string())?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PlacementPreferences {
    pub snap: bool,
    /// Retained for configurations written before Fine became the only grid.
    pub columns: u8,
}
impl PlacementPreferences {
    pub const FINE_COLUMNS: u8 = 24;
}
impl Default for PlacementPreferences {
    fn default() -> Self {
        Self {
            snap: true,
            columns: Self::FINE_COLUMNS,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ColorSource {
    /// Existing installations keep their selected palette on upgrade.
    #[default]
    Custom,
    Desktop,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Appearance {
    /// None preserves the pre-Themes rendering exactly.
    pub family: Option<crate::desktop_theme::Family>,
    /// Explicit generation provenance. Legacy equal colors are not ownership.
    pub native_mode_palettes: u8,
    /// Explicit source choice; None adopts the older release's inference once.
    pub color_policy: Option<ColorPolicy>,
    /// Explicit per-property customizations (desktop::actions owns bit names).
    pub overrides: u64,
    pub surface: Option<crate::desktop_theme::Surface>,
    /// Cached wallpaper polarity, resolved off the rendering thread.
    pub wallpaper_light: bool,
    pub opacity: u8,
    pub corner_radius: u16,
    pub border_opacity: u8,
    /// None keeps the selected family’s edge treatment.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub widget_shadow: Option<crate::desktop_theme::Shadow>,
    /// Surface saturation, independent of the accent and window tone.
    #[serde(skip_serializing_if = "default_widget_tint")]
    pub widget_tint: u8,
    /// Opt-in: enough surface opacity for text over any wallpaper.
    pub contrast_assist: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub evening_warmth: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pointer_highlight: bool,
    pub color_source: ColorSource,
    /// The app-owned source color. Widget ink is adjusted for contrast.
    pub accent: Option<[u8; 3]>,
    /// Default scope for an explicit color Apply.
    pub sync_colors: bool,
    /// Explicit opt-in: derive app-owned colors when the wallpaper changes.
    pub wallpaper_colors: bool,
    /// Source version acknowledged by a color Apply, including manual tweaks.
    pub wallpaper_color_stamp: u64,
    /// Legacy command-line palette links. Widget style never applies them.
    pub match_wallpaper: bool,
    #[serde(default)]
    pub match_cosmic_colors: bool,
    /// Choosing a widget style also styles the dock and panel.
    pub style_bars: bool,
    /// Window background lightness per style (Appearance, Window tone).
    /// Left out while every style is at its default, so older files and
    /// saved looks stay as they were.
    #[serde(
        default,
        skip_serializing_if = "crate::desktop_theme::WindowTone::unset"
    )]
    pub window_tone: crate::desktop_theme::WindowTone,
}
fn default_widget_tint(value: &u8) -> bool {
    *value == crate::desktop_theme::DEFAULT_TINT
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            family: None,
            native_mode_palettes: 0,
            color_policy: None,
            overrides: 0,
            surface: None,
            wallpaper_light: false,
            opacity: 92,
            corner_radius: 24,
            border_opacity: 20,
            widget_shadow: None,
            widget_tint: crate::desktop_theme::DEFAULT_TINT,
            contrast_assist: false,
            evening_warmth: false,
            pointer_highlight: false,
            color_source: ColorSource::Custom,
            accent: None,
            sync_colors: true,
            wallpaper_colors: false,
            wallpaper_color_stamp: 0,
            match_wallpaper: true,
            match_cosmic_colors: false,
            style_bars: true,
            window_tone: Default::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ColorPolicy {
    Wallpaper,
    Theme,
    Custom,
}

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WeatherLayout {
    /// Follow the saved widget design, or show Classic when there is none.
    #[default]
    Saved,
    Classic,
    Outlook,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct WeatherPreferences {
    pub layout: WeatherLayout,
    pub outlook_artwork: bool,
    pub outlook_range: bool,
    pub outlook_forecast: bool,
    /// Shared by the standalone weather card and Daily overview.
    pub show_dew_point: bool,
    /// Show °F and mph. Readings are kept in °C and km/h and converted
    /// only for display, so a change needs no new forecast.
    pub fahrenheit: bool,
}
impl Default for WeatherPreferences {
    fn default() -> Self {
        Self {
            layout: WeatherLayout::Saved,
            outlook_artwork: true,
            outlook_range: true,
            outlook_forecast: true,
            show_dew_point: false,
            fahrenheit: fahrenheit_region(),
        }
    }
}
/// The few regions that use Fahrenheit, read from the measurement locale.
fn fahrenheit_region() -> bool {
    if cfg!(test) {
        return false;
    }
    ["LC_ALL", "LC_MEASUREMENT", "LANG"]
        .into_iter()
        .find_map(|key| std::env::var(key).ok().filter(|value| !value.is_empty()))
        .is_some_and(|locale| {
            let region = locale.split(['.', '@']).next().unwrap_or("");
            ["_US", "_LR", "_MM", "_BS", "_BZ", "_KY", "_PW"]
                .iter()
                .any(|suffix| region.ends_with(suffix))
        })
}
impl WeatherPreferences {
    pub fn degrees(self, celsius: f64) -> f64 {
        if self.fahrenheit { celsius * 9. / 5. + 32. } else { celsius }
    }
    pub fn wind(self, kmh: f64) -> String {
        if self.fahrenheit {
            format!("{:.0}\u{a0}mph", kmh / 1.609_344)
        } else {
            format!("{kmh:.0}\u{a0}km/h")
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ClockPreferences {
    /// Let the desktop receive clicks even over the time. Explicit buttons still work.
    pub click_through: bool,
    /// The time format chosen in Halcyon. `None` follows COSMIC, so read
    /// [`is_24h`](Self::is_24h).
    pub format_24h: Option<bool>,
    /// COSMIC's own "24-hour time", never saved with Halcyon's settings.
    #[serde(skip)]
    pub cosmic_24h: bool,
    pub show_date: bool,
    pub alignment: ClockAlignment,
    pub scale: u16,
    pub center_vertically: bool,
    pub face: Option<crate::widget_style::resolver::ClockFace>,
    pub weight: Option<crate::widget_style::resolver::ClockWeight>,
    pub italic: Option<bool>,
    pub surface: Option<crate::widget_style::resolver::ClockSurface>,
    /// Prepared wallpaper occlusion; unsupported contexts keep the plain clock.
    pub depth: bool,
    /// How the scene lights a clock that stands behind the ridge.
    pub lighting: crate::depth::Lighting,
}
impl Default for ClockPreferences {
    fn default() -> Self {
        Self {
            click_through: false,
            format_24h: None,
            cosmic_24h: false,
            show_date: true,
            alignment: ClockAlignment::Left,
            scale: 100,
            center_vertically: false,
            face: None,
            weight: None,
            italic: None,
            surface: None,
            depth: false,
            lighting: Default::default(),
        }
    }
}

/// A time of day as [`ClockPreferences::is_24h`] says: "14:05", or
/// "2:05 PM". Every time Halcyon shows (Calendar, At a
/// glance, the Activity island, saved and refreshed times) uses it, so one
/// event never reads 14:00 on the desktop and 2:00 PM in the panel.
pub fn time_of_day<Tz: chrono::TimeZone>(at: &chrono::DateTime<Tz>, format_24h: bool) -> String
where
    Tz::Offset: std::fmt::Display,
{
    at.format(if format_24h { "%H:%M" } else { "%-I:%M %p" })
        .to_string()
}

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ClockAlignment {
    #[default]
    Left,
    Center,
    Right,
}
impl ClockAlignment {
    pub fn layout(self) -> cosmic::iced::Alignment {
        match self {
            Self::Left => cosmic::iced::Alignment::Start,
            Self::Center => cosmic::iced::Alignment::Center,
            Self::Right => cosmic::iced::Alignment::End,
        }
    }
}

/// How Halcyon's own windows look; see `settings::window_style`.
#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WindowStyle {
    Cosmic,
    #[default]
    Softer,
}
impl WindowStyle {
    pub const ALL: [Self; 2] = [Self::Cosmic, Self::Softer];
    pub fn title(self) -> &'static str {
        match self {
            Self::Cosmic => "COSMIC",
            Self::Softer => "Softer",
        }
    }
}

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GlanceStyle {
    #[default]
    Transparent,
    Panel,
}

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GlanceDensity {
    #[default]
    Compact,
    Comfortable,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct GlancePreferences {
    pub enabled: bool,
    pub initialized: bool,
    pub style: GlanceStyle,
    pub density: GlanceDensity,
    pub show_clock: bool,
    pub show_weather: bool,
    pub show_calendar: bool,
    pub show_tomorrow: bool,
    pub opacity: u8,
    /// With a widget style applied, `style` still decides this widget's
    /// background instead of the style's surface.
    pub own_background: bool,
    /// Font families for this widget only, over the widget fonts.
    pub font: Option<String>,
    pub clock_font: Option<String>,
}
impl GlancePreferences {
    pub fn auto_width(&self, panel: bool) -> f32 {
        match (panel, self.density) {
            (false, GlanceDensity::Compact) => 280.,
            (false, GlanceDensity::Comfortable) => 320.,
            (true, GlanceDensity::Compact) => 312.,
            (true, GlanceDensity::Comfortable) => 360.,
        }
    }
}
impl Default for GlancePreferences {
    fn default() -> Self {
        Self {
            enabled: false,
            initialized: false,
            style: GlanceStyle::Transparent,
            density: GlanceDensity::Compact,
            show_clock: true,
            show_weather: true,
            show_calendar: true,
            show_tomorrow: false,
            opacity: 85,
            own_background: false,
            font: None,
            clock_font: None,
        }
    }
}

/// Which System monitor readings draw a five-minute graph. Memory and Disk
/// always show a bar now: their `memory` and `disk` keys are still read and
/// written so older and newer versions agree, but draw nothing.
#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct DevboxHistoryPreferences {
    pub cpu: bool,
    pub memory: bool,
    pub disk: bool,
    pub network: bool,
    pub gpu: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DevboxSection {
    Cpu,
    Memory,
    Disk,
    Gpu,
    Network,
    Uptime,
    Services,
    Power,
}
impl DevboxSection {
    // Keep the four utilization bars together above the Network and Uptime readings.
    pub const ALL: [Self; 8] = [
        Self::Cpu,
        Self::Memory,
        Self::Disk,
        Self::Gpu,
        Self::Network,
        Self::Uptime,
        Self::Services,
        Self::Power,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::Memory => "memory",
            Self::Disk => "disk",
            Self::Network => "network",
            Self::Gpu => "gpu",
            Self::Uptime => "uptime",
            Self::Power => "power",
            Self::Services => "services",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Cpu => "Processor (CPU)",
            Self::Memory => "Memory",
            Self::Disk => "Disk",
            Self::Network => "Network",
            Self::Gpu => "Graphics (GPU)",
            // The word the card itself shows.
            Self::Uptime => "Uptime",
            Self::Power => "Power",
            Self::Services => "Background services",
        }
    }

    /// Whether this reading is shown and draws its history graph. Only
    /// CPU, Network and GPU have graphs; Memory and Disk keep their bars.
    pub fn graphed(self, preferences: &DevboxPreferences) -> bool {
        self.enabled(preferences)
            && match self {
                Self::Cpu => preferences.history.cpu,
                Self::Network => preferences.history.network,
                Self::Gpu => preferences.history.gpu,
                Self::Memory | Self::Disk | Self::Uptime | Self::Services | Self::Power => false,
            }
    }

    pub fn enabled(self, preferences: &DevboxPreferences) -> bool {
        match self {
            Self::Cpu => preferences.cpu,
            Self::Memory => preferences.memory,
            Self::Disk => preferences.disk,
            Self::Network => preferences.network,
            Self::Gpu => preferences.gpu,
            Self::Uptime => preferences.uptime,
            Self::Power => preferences.power,
            Self::Services => preferences.services,
        }
    }
}

/// The most services the System monitor watches.
pub const MAX_WATCHED: usize = 6;

/// Something the System monitor's Services row watches (ADR 0014).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Watched {
    /// A systemd service of this session, by unit name.
    UserUnit { name: String },
    /// A systemd service of the computer, by unit name.
    SystemUnit { name: String },
    /// A Docker or Podman container, by name.
    Container { name: String },
    /// A TCP port on this computer.
    Port { port: u16 },
}
impl Watched {
    /// Names that can't be mistaken for an option or reach a shell.
    pub fn valid(&self) -> bool {
        let name_ok = |name: &str, extra: &[u8], max: usize| {
            !name.is_empty()
                && name.len() <= max
                && name.as_bytes()[0].is_ascii_alphanumeric()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || extra.contains(&b))
        };
        match self {
            Self::UserUnit { name } | Self::SystemUnit { name } => {
                name_ok(name, b"@._:-\\", 256) && name.contains('.')
            }
            Self::Container { name } => name_ok(name, b"_.-", 128),
            Self::Port { port } => *port > 0,
        }
    }
    /// How the card names it: a unit without `.service`, a port as `:8080`.
    pub fn label(&self) -> String {
        match self {
            Self::UserUnit { name } | Self::SystemUnit { name } => {
                name.strip_suffix(".service").unwrap_or(name).to_string()
            }
            Self::Container { name } => name.clone(),
            Self::Port { port } => format!(":{port}"),
        }
    }
    /// Whether Halcyon may start or restart it: this session's services and
    /// containers; the computer's services need an administrator.
    pub fn controllable(&self) -> bool {
        matches!(self, Self::UserUnit { .. } | Self::Container { .. })
    }
}
/// Saved watched items as `devbox.watched` holds them.
pub fn valid_watched(value: &serde_json::Value) -> bool {
    serde_json::from_value::<Vec<Watched>>(value.clone()).is_ok_and(|list| {
        list.len() <= MAX_WATCHED
            && list.iter().all(Watched::valid)
            && list.iter().collect::<std::collections::HashSet<_>>().len() == list.len()
    })
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(from = "SavedDevboxPreferences")]
pub struct DevboxPreferences {
    pub cpu: bool,
    pub memory: bool,
    pub memory_cache: bool,
    pub swap: bool,
    pub disk: bool,
    pub network: bool,
    pub gpu: bool,
    pub uptime: bool,
    pub power: bool,
    pub services: bool,
    /// What the Services row watches; personal, never exported.
    pub watched: Vec<Watched>,
    pub history: DevboxHistoryPreferences,
    pub order: Vec<String>,
}

/// `DevboxPreferences` as saved. Memory no longer has a history graph; its
/// bar always splits used from cache. Someone who turned the graph on asked
/// for more detail than the bar, so with no cache choice of their own the
/// cache size is shown beside it. A saved `memory_cache` always wins.
#[derive(Deserialize)]
#[serde(default)]
struct SavedDevboxPreferences {
    cpu: bool,
    memory: bool,
    memory_cache: Option<bool>,
    swap: bool,
    disk: bool,
    network: bool,
    gpu: bool,
    uptime: bool,
    power: bool,
    services: bool,
    watched: Option<Vec<Watched>>,
    history: DevboxHistoryPreferences,
    order: Vec<String>,
}
impl Default for SavedDevboxPreferences {
    fn default() -> Self {
        let d = DevboxPreferences::default();
        Self {
            cpu: d.cpu,
            memory: d.memory,
            memory_cache: None,
            swap: d.swap,
            disk: d.disk,
            network: d.network,
            gpu: d.gpu,
            uptime: d.uptime,
            power: d.power,
            services: d.services,
            watched: None,
            history: d.history,
            order: d.order,
        }
    }
}
impl From<SavedDevboxPreferences> for DevboxPreferences {
    fn from(saved: SavedDevboxPreferences) -> Self {
        Self {
            cpu: saved.cpu,
            memory: saved.memory,
            memory_cache: saved.memory_cache.unwrap_or(saved.history.memory),
            swap: saved.swap,
            disk: saved.disk,
            network: saved.network,
            gpu: saved.gpu,
            uptime: saved.uptime,
            power: saved.power,
            services: saved.services,
            // Before the list, Services on showed these two (ADR 0014).
            watched: match saved.watched {
                Some(list) => list
                    .into_iter()
                    .filter(Watched::valid)
                    .take(MAX_WATCHED)
                    .collect(),
                None if saved.services => ["t3code.service", "voxtype.service"]
                    .map(|name| Watched::UserUnit { name: name.into() })
                    .into(),
                None => Vec::new(),
            },
            history: saved.history,
            order: saved.order,
        }
    }
}
impl DevboxPreferences {
    pub fn ordered_sections(&self) -> Vec<DevboxSection> {
        // Keep hidden sections in place so enabling one restores its position.
        let mut sections = Vec::with_capacity(DevboxSection::ALL.len());
        for key in &self.order {
            if let Some(section) = DevboxSection::ALL
                .into_iter()
                .find(|section| section.key() == key)
                && !sections.contains(&section)
            {
                sections.push(section);
            }
        }
        for section in DevboxSection::ALL {
            if !sections.contains(&section) {
                sections.push(section);
            }
        }
        sections
    }

    pub fn needs_sample(&self) -> bool {
        self.cpu
            || self.memory
            || self.disk
            || self.network
            || self.gpu
            || self.uptime
            || self.power
            || self.services
    }
}
impl Default for DevboxPreferences {
    fn default() -> Self {
        Self {
            cpu: true,
            memory: true,
            // Plain memory use by default; cache and swap are opt-in details.
            memory_cache: false,
            swap: false,
            disk: true,
            network: true,
            gpu: true,
            uptime: true,
            power: false,
            services: false,
            watched: Vec::new(),
            history: DevboxHistoryPreferences::default(),
            order: DevboxSection::ALL
                .into_iter()
                .map(|section| section.key().into())
                .collect(),
        }
    }
}

/// Music: which player to follow and what the card shows. Visibility is
/// `enabled`; the player choice is this computer's own and never part of a
/// profile.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct MusicPreferences {
    #[serde(skip_serializing_if = "crate::tools::visualizer::Preferences::is_default")]
    pub visualizer: crate::tools::visualizer::Preferences,
    pub enabled: bool,
    /// The preferred player's bus name without `org.mpris.MediaPlayer2.`,
    /// for example `spotify`; `None` follows whichever player is playing.
    pub player: Option<String>,
    pub show_artwork: bool,
    pub album_light: bool,
    pub show_progress: bool,
}
impl Default for MusicPreferences {
    fn default() -> Self {
        Self {
            visualizer: Default::default(),
            enabled: false,
            player: None,
            show_artwork: true,
            album_light: true,
            show_progress: true,
        }
    }
}
impl MusicPreferences {
    fn validate(&self) -> Result<(), String> {
        self.visualizer.validate()?;
        if let Some(player) = &self.player
            && !valid_player_key(player)
        {
            return Err("Choose a media player by its bus name".into());
        }
        Ok(())
    }
}
/// A bus name element sequence as MPRIS players use after
/// `org.mpris.MediaPlayer2.` (`spotify`, `firefox.instance_1_23`).
pub fn valid_player_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 200
        && key.split('.').all(|part| {
            !part.is_empty()
                && !part.starts_with(|c: char| c.is_ascii_digit())
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        })
}

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NotesSize {
    Small,
    #[default]
    Medium,
    Large,
}
impl NotesSize {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];
    pub fn key(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Small => "Small",
            Self::Medium => "Medium",
            Self::Large => "Large",
        }
    }
    /// The card's logical size on the desktop.
    pub fn card(self) -> [f32; 2] {
        match self {
            Self::Small => [280., 200.],
            Self::Medium => [320., 280.],
            Self::Large => [360., 400.],
        }
    }
}

/// Notes: the card's visibility and size. The note itself lives in a
/// private file of its own (`tools::notes`), never in this configuration.
#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct NotesPreferences {
    pub enabled: bool,
    pub size: NotesSize,
    /// Each top-level heading starts a page the card shows on its own.
    pub pages: bool,
}

/// The Devices widget: connected devices and their battery. Off until chosen.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct DevicesPreferences {
    pub enabled: bool,
    pub hide_names: bool,
}
/// The Messages widget: the phone's newest conversations through KDE
/// Connect. Off until chosen.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct MessagesPreferences {
    pub enabled: bool,
    /// Each conversation's newest text; off shows only who wrote and when.
    pub show_text: bool,
}
impl Default for MessagesPreferences {
    fn default() -> Self {
        Self {
            enabled: false,
            show_text: true,
        }
    }
}
/// Focus timer durations and behavior. The running session (phase, end
/// time, completed rounds) is runtime state in its own file.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct FocusPreferences {
    pub enabled: bool,
    pub focus_minutes: u16,
    pub break_minutes: u16,
    pub long_break_minutes: u16,
    /// Focus rounds before a long break; 0 means breaks are always short.
    pub long_break_every: u8,
    /// Start the break as soon as a focus round ends.
    pub auto_start_breaks: bool,
    /// A desktop notification when a round ends.
    pub notify: bool,
}
impl Default for FocusPreferences {
    fn default() -> Self {
        Self {
            enabled: false,
            focus_minutes: 25,
            break_minutes: 5,
            long_break_minutes: 15,
            long_break_every: 4,
            auto_start_breaks: false,
            notify: true,
        }
    }
}
impl FocusPreferences {
    pub const FOCUS_CHOICES: [u16; 6] = [15, 25, 30, 45, 50, 90];
    pub const BREAK_CHOICES: [u16; 4] = [3, 5, 10, 15];
    pub const LONG_BREAK_CHOICES: [u16; 4] = [10, 15, 20, 30];
    fn validate(&self) -> Result<(), String> {
        if !(1..=180).contains(&self.focus_minutes) {
            return Err("Focus rounds must be between 1 and 180 minutes".into());
        }
        if !(1..=60).contains(&self.break_minutes) {
            return Err("Breaks must be between 1 and 60 minutes".into());
        }
        if !(1..=90).contains(&self.long_break_minutes) {
            return Err("Long breaks must be between 1 and 90 minutes".into());
        }
        if self.long_break_every > 12 {
            return Err("Long breaks can follow at most 12 focus rounds".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct RefreshIntervals {
    pub devbox: u64,
    pub weather: u64,
    pub calendar: u64,
    pub projects: u64,
    pub clock: u64,
}
impl Default for RefreshIntervals {
    fn default() -> Self {
        Self {
            devbox: 3,
            weather: 900,
            calendar: 300,
            projects: 30,
            clock: 60,
        }
    }
}
impl RefreshIntervals {
    pub fn seconds(&self, widget: Widget) -> u64 {
        match widget {
            Widget::Devbox => self.devbox,
            Widget::Weather => self.weather,
            Widget::Calendar => self.calendar,
            Widget::Projects => self.projects,
            Widget::Clock
            | Widget::Glance
            | Widget::Music
            | Widget::Notes
            | Widget::Focus
            | Widget::Devices
            | Widget::Folder
            | Widget::Markets
            | Widget::Tiles
            | Widget::Mixer
            | Widget::Storage
            | Widget::Github
            | Widget::Network
            | Widget::Clipboard
            | Widget::Countdown
            | Widget::Habits
            | Widget::Briefing
            | Widget::QuickLaunch
            | Widget::Scratchpad
            | Widget::Messages => self.clock,
        }
    }
    pub fn duration(&self, widget: Widget) -> std::time::Duration {
        let (min, max) = Self::bounds(widget);
        std::time::Duration::from_secs(self.seconds(widget).clamp(min, max))
    }
    pub fn bounds(widget: Widget) -> (u64, u64) {
        match widget {
            Widget::Devbox
            | Widget::Clock
            | Widget::Glance
            | Widget::Music
            | Widget::Notes
            | Widget::Focus
            | Widget::Devices
            | Widget::Folder
            | Widget::Markets
            | Widget::Tiles
            | Widget::Mixer
            | Widget::Storage
            | Widget::Github
            | Widget::Network
            | Widget::Clipboard
            | Widget::Countdown
            | Widget::Habits
            | Widget::Briefing
            | Widget::QuickLaunch
            | Widget::Scratchpad
            | Widget::Messages => (1, 60),
            Widget::Weather => (300, 10800),
            Widget::Calendar => (60, 3600),
            Widget::Projects => (10, 600),
        }
    }
    pub fn choices(widget: Widget) -> &'static [u64] {
        match widget {
            Widget::Devbox => &[1, 2, 3, 5, 10, 30, 60],
            Widget::Weather => &[300, 900, 1800, 3600],
            Widget::Calendar => &[60, 120, 300, 600, 1800],
            Widget::Projects => &[10, 30, 60, 120, 300],
            Widget::Clock
            | Widget::Glance
            | Widget::Music
            | Widget::Notes
            | Widget::Focus
            | Widget::Devices
            | Widget::Folder
            | Widget::Markets
            | Widget::Tiles
            | Widget::Mixer
            | Widget::Storage
            | Widget::Github
            | Widget::Network
            | Widget::Clipboard
            | Widget::Countdown
            | Widget::Habits
            | Widget::Briefing
            | Widget::QuickLaunch
            | Widget::Scratchpad
            | Widget::Messages => &[1, 15, 30, 60],
        }
    }
    pub fn label(seconds: u64) -> String {
        if seconds % 3600 == 0 {
            format!("{} h", seconds / 3600)
        } else if seconds % 60 == 0 {
            format!("{} min", seconds / 60)
        } else {
            format!("{seconds} s")
        }
    }
}

/// The largest configuration file the shared writer reads or writes.
pub const MAX_CONFIG_BYTES: usize = 1024 * 1024;
/// The most see-through a widget card may be.
pub const MIN_CARD_OPACITY: u8 = 10;

/// An exclusive hold on `config.json.lock`, released on drop.
pub struct ConfigLock {
    _file: std::fs::File,
}

thread_local! {
    static NONBLOCKING_LOCKS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A synchronous input-owning dispatch must never wait for another settings
/// writer. Nested scopes restore the caller's policy, including on unwind;
/// workers and other threads retain the normal blocking transaction contract.
pub(crate) fn with_nonblocking_locks<T>(run: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            NONBLOCKING_LOCKS.with(|slot| slot.set(self.0));
        }
    }
    let _restore = Restore(NONBLOCKING_LOCKS.with(|slot| slot.replace(true)));
    run()
}

pub(crate) fn settings_lock_operation() -> libc::c_int {
    libc::LOCK_EX | NONBLOCKING_LOCKS.with(|slot| if slot.get() { libc::LOCK_NB } else { 0 })
}

/// Takes the shared configuration lock. The Python controller uses this exact
/// sibling filename and flock contract for all configuration edits, and the
/// lock inode stays stable across atomic renames of the file itself.
pub fn lock_config(path: &std::path::Path) -> Result<ConfigLock, String> {
    use std::os::fd::AsRawFd;
    let mut lock_name = path.as_os_str().to_os_string();
    lock_name.push(".lock");
    let lock = crate::desktop::recovery::open_lock_file(std::path::Path::new(&lock_name))
        .map_err(|e| e.to_string())?;
    loop {
        // SAFETY: lock owns a valid descriptor and remains alive through rename.
        if unsafe { libc::flock(lock.as_raw_fd(), settings_lock_operation()) } == 0 {
            return Ok(ConfigLock { _file: lock });
        }
        let error = std::io::Error::last_os_error();
        if error.kind() == std::io::ErrorKind::WouldBlock {
            return Err("Settings are busy in another process. Try again when it finishes.".into());
        }
        if error.kind() != std::io::ErrorKind::Interrupted {
            return Err(error.to_string());
        }
    }
}

/// Why the settings file at `path` can't be read as settings, when it is
/// there but damaged: not text, not a JSON object, or (before the widget
/// design update) values this version can't take. A missing file, or one
/// that can't be opened right now (busy, no permission), isn't damaged.
pub fn damaged_file(path: &std::path::Path) -> Option<String> {
    let text = match read_raw_config_text(path) {
        Ok(Some(text)) => text,
        Ok(None) => return None,
        // Not a regular file, too large or not UTF-8.
        Err(error) if error.starts_with("Configuration ") => return Some(error),
        Err(_) => return None,
    };
    if let Err(error) = parse_config_text(Some(&text)) {
        return Some(error);
    }
    if crate::design::storage::managed(path) {
        // The widget design holds the widgets; its own checks report it.
        return None;
    }
    Config::from_bytes(text.as_bytes())
        .and_then(|config| config.validate())
        .err()
}

/// The configuration file's text, or `None` when it does not exist.
pub fn read_config_text(path: &std::path::Path) -> Result<Option<String>, String> {
    crate::design::storage::projected_text(path)
}

/// Physical legacy/preferences bytes. Only the transaction participant and
/// migration use this; editors consume `read_config_text`.
pub(crate) fn read_raw_config_text(path: &std::path::Path) -> Result<Option<String>, String> {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = match std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
    {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    let metadata = file.metadata().map_err(|e| e.to_string())?;
    if !metadata.is_file() || metadata.len() > MAX_CONFIG_BYTES as u64 {
        return Err("Configuration is not a bounded regular file".into());
    }
    let mut bytes = Vec::new();
    (&mut file)
        .take(MAX_CONFIG_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > MAX_CONFIG_BYTES {
        return Err("Configuration file is too large".into());
    }
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| "Configuration is not valid UTF-8".into())
}

/// Parses configuration text as a JSON object; a missing file is `{}`.
pub fn parse_config_text(text: Option<&str>) -> Result<serde_json::Value, String> {
    let value = match text {
        Some(text) => serde_json::from_str::<serde_json::Value>(text).map_err(|e| e.to_string())?,
        None => serde_json::json!({}),
    };
    if !value.is_object() {
        return Err("Configuration must be a JSON object".into());
    }
    Ok(value)
}

/// The same validation every configuration write passes.
pub fn check_config_value(value: &serde_json::Value) -> Result<Config, String> {
    let mut config: Config = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
    config.validate()?;
    config.normalize_policy();
    Ok(config)
}

/// The bytes the shared writer stores for `value`.
pub fn config_text(value: &serde_json::Value) -> Result<String, String> {
    serde_json::to_string_pretty(value).map_err(|e| e.to_string())
}

/// Atomically replaces the configuration file (`None` removes it). The
/// caller holds the configuration lock.
pub fn write_config_text(path: &std::path::Path, text: Option<&str>) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;

    let Some(text) = text else {
        return match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error.to_string()),
        };
    };
    if text.len() > MAX_CONFIG_BYTES {
        return Err("Configuration file is too large".into());
    }
    static NEXT_TEMP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let (temporary, mut file) = loop {
        let mut name = path.as_os_str().to_os_string();
        name.push(format!(
            ".{}.{}.tmp",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let temporary = std::path::PathBuf::from(name);
        match std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&temporary)
        {
            Ok(file) => break (temporary, file),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.to_string()),
        }
    };
    let result = (|| {
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&temporary, path)
    })();
    if let Err(error) = result {
        let _ = std::fs::remove_file(&temporary);
        return Err(error.to_string());
    }
    Ok(())
}

/// Whether `value` can be [`Config::found_places`].
pub(crate) fn valid_found_places(value: &serde_json::Value) -> bool {
    serde_json::from_value::<Vec<(String, [f32; 2])>>(value.clone()).is_ok()
}

// Patch the latest file so toggles preserve settings changed by the controller.
pub(crate) fn patch_config(
    path: &std::path::Path,
    change: impl FnOnce(&mut serde_json::Value) -> Result<(), String>,
) -> Result<serde_json::Value, String> {
    if let Some(label) = crate::desktop::actions::current_label() {
        return crate::desktop::actions::preferences(path, &label, change);
    }
    // Once migrated, every edit (including local provider preferences) joins
    // the same journal; there is never a writable legacy widget mirror.
    if crate::design::storage::read(path)?.is_some() {
        return crate::desktop::actions::preferences(path, "Widget settings", change);
    }
    let lock = lock_config(path)?;
    if crate::design::storage::managed(path) {
        drop(lock);
        return crate::desktop::actions::preferences(path, "Widget settings", change);
    }
    let _lock = lock;
    let mut value = parse_config_text(read_config_text(path)?.as_deref())?;
    let before = value.clone();
    change(&mut value)?;
    // Values this version can't use stay as saved (a newer version may);
    // the change itself must be valid.
    check_config_change(&before, &value)?;
    if Config::path().as_deref() == Some(path)
        && crate::desktop::recovery::app_pointers()
            .any(|pointer| before.pointer(pointer) != value.pointer(pointer))
    {
        let store = crate::desktop::DesktopStore::from_env().map_err(|e| e.to_string())?;
        // Alternate app configs without a fixture remain local-only previews.
        if store.writable() {
            store.capture_config_locked().map_err(|e| e.to_string())?;
        }
    }
    write_config_text(path, Some(&config_text(&value)?))?;
    Ok(value)
}
/// Which widget choices a saved configuration holds. Writes save only the
/// keys that changed, so a present key is a choice someone made.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SavedChoices {
    /// The list of widgets on the desktop.
    pub widgets: bool,
    /// Anything about At a glance.
    pub glance: bool,
    /// The system monitor's rows.
    pub devbox: bool,
}

impl SavedChoices {
    pub fn of(value: &serde_json::Value) -> Self {
        let set = |key: &str| {
            value
                .get(key)
                .is_some_and(|member| member.as_object().is_none_or(|object| !object.is_empty()))
        };
        Self {
            widgets: set("enabled_widgets"),
            glance: set("glance"),
            devbox: set("devbox"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub accent: Color,
    pub background: Color,
    pub foreground: Color,
    pub muted: Color,
}
fn rgb(hex: u32) -> Color {
    Color::from_rgb8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}
impl Palette {
    pub const CHOICES: [(&'static str, &'static str); 6] = [
        ("lavender", "Lavender"),
        ("amber", "Amber"),
        ("teal", "Teal"),
        ("ocean", "Ocean blue"),
        ("rose", "Rose"),
        ("graphite", "Graphite"),
    ];

    pub fn named(name: &str) -> Self {
        let (accent, bg, fg, muted) = match name {
            "amber" => (0xe9b887, 0x302822, 0xf5e9de, 0xbaaa9b),
            "teal" => (0x6ee7ce, 0x10272d, 0xdff7f1, 0x8fbbb5),
            "ocean" => (0x88bdff, 0x1b2b40, 0xe8f2ff, 0xa0b5cf),
            "rose" => (0xf2acc0, 0x33232d, 0xfbecf2, 0xc5a5b3),
            "graphite" => (0xc5cdd8, 0x24282e, 0xf0f2f5, 0xa9b2bf),
            _ => (0xb8a2ed, 0x222230, 0xf0edf7, 0xa7a1b8),
        };
        Self {
            accent: rgb(accent),
            background: Color { a: 0.92, ..rgb(bg) },
            foreground: rgb(fg),
            muted: rgb(muted),
        }
    }
}

#[cfg(test)]
mod palette_tests {
    use super::*;

    #[test]
    fn widget_sizes_survive_roundtrip_and_select_individual_surfaces() {
        let config: Config = serde_json::from_value(serde_json::json!({
            "widget_sizes": {"weather": [480., 320.], "music": [400., 280.]}
        }))
        .unwrap();
        let encoded = serde_json::to_value(&config).unwrap();
        assert_eq!(
            encoded["widget_sizes"]["weather"],
            serde_json::json!([480., 320.])
        );
        assert!(config.has_custom_positions());
        assert!(Config::default().validate().is_ok());
    }

    #[test]
    fn every_palette_has_a_distinct_accent_and_readable_card_text() {
        fn luminance(color: Color) -> f32 {
            let linear = |value: f32| {
                if value <= 0.04045 {
                    value / 12.92
                } else {
                    ((value + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
        }
        let mut accents = Vec::new();
        for (name, _) in Palette::CHOICES {
            let palette = Palette::named(name);
            assert!(
                !accents.contains(&palette.accent),
                "{name} must have its own palette"
            );
            accents.push(palette.accent);
            for text in [palette.foreground, palette.muted, palette.accent] {
                let contrast = (luminance(text) + 0.05) / (luminance(palette.background) + 0.05);
                assert!(contrast >= 4.5, "{name} card text contrast is {contrast}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watched_services_are_checked_and_old_settings_keep_their_two() {
        let unit = |name: &str| Watched::UserUnit { name: name.into() };
        assert!(unit("syncthing.service").valid());
        assert!(unit("app@1.service").valid());
        for bad in ["", "-x.service", "no-kind", "a b.service", "x;rm.service"] {
            assert!(!unit(bad).valid(), "{bad}");
        }
        assert!(Watched::Container { name: "postgres-16".into() }.valid());
        assert!(!Watched::Container { name: "--rm".into() }.valid());
        assert!(!Watched::Port { port: 0 }.valid());
        assert_eq!(unit("syncthing.service").label(), "syncthing");
        assert_eq!(Watched::Port { port: 8080 }.label(), ":8080");
        assert!(unit("x.service").controllable());
        assert!(!Watched::SystemUnit { name: "docker.service".into() }.controllable());
        assert!(!Watched::Port { port: 80 }.controllable());
        assert!(valid_watched(&serde_json::json!([{"kind": "port", "port": 8080}])));
        let port = serde_json::json!({"kind": "port", "port": 8080});
        let twice = serde_json::json!([port, port]);
        assert!(!valid_watched(&twice));
        assert!(!valid_watched(&serde_json::json!([{"kind": "command", "name": "sh"}])));
        // Services on before the list: the two it showed come along.
        let saved: DevboxPreferences =
            serde_json::from_value(serde_json::json!({"services": true})).unwrap();
        assert_eq!(saved.watched, [unit("t3code.service"), unit("voxtype.service")]);
        let off: DevboxPreferences = serde_json::from_value(serde_json::json!({})).unwrap();
        assert!(off.watched.is_empty());
        let chosen: DevboxPreferences = serde_json::from_value(serde_json::json!({
            "services": true,
            "watched": [{"kind": "port", "port": 5432}, {"kind": "user_unit", "name": "-bad"}]
        }))
        .unwrap();
        assert_eq!(chosen.watched, [Watched::Port { port: 5432 }], "a bad entry is dropped");
    }

    #[test]
    fn size_draft_merges_per_widget_and_rejects_invalid_dimensions_atomically() {
        use std::collections::BTreeMap;
        let path =
            std::env::temp_dir().join(format!("cards-size-merge-{}.json", std::process::id()));
        std::fs::write(&path, r#"{"widget_sizes":{"weather":[400,300],"notes":[500,500]},"future":42,"placement":{"snap":false}}"#).unwrap();
        let baseline = BTreeMap::from([
            ("weather".into(), [360., 180.]),
            ("notes".into(), [360., 300.]),
        ]);
        let sizes = BTreeMap::from([
            ("weather".into(), [480., 320.]),
            ("notes".into(), [360., 300.]),
        ]);
        let grid = PlacementPreferences::default();
        let saved = Config::save_layout_draft_at(
            &path,
            &BTreeMap::new(),
            &BTreeMap::new(),
            &sizes,
            &baseline,
            &Default::default(),
            grid,
            grid,
        )
        .unwrap();
        assert_eq!(saved.widget_sizes["weather"], [480., 320.]);
        assert_eq!(saved.widget_sizes["notes"], [500., 500.]);
        assert!(!saved.placement.snap);
        let before = std::fs::read(&path).unwrap();
        for size in [[0., 100.], [-10., 100.], [100., 32769.], [100., f32::NAN]] {
            let invalid = BTreeMap::from([("weather".into(), size)]);
            assert!(
                Config::save_layout_draft_at(
                    &path,
                    &BTreeMap::new(),
                    &BTreeMap::new(),
                    &invalid,
                    &sizes,
                    &Default::default(),
                    grid,
                    grid
                )
                .is_err()
            );
            assert_eq!(std::fs::read(&path).unwrap(), before);
        }
        let automatic = BTreeMap::from([("notes".into(), [360., 300.])]);
        let saved = Config::save_layout_draft_at(
            &path,
            &BTreeMap::new(),
            &BTreeMap::new(),
            &automatic,
            &sizes,
            &Default::default(),
            grid,
            grid,
        )
        .unwrap();
        assert!(!saved.widget_sizes.contains_key("weather"));
        assert_eq!(saved.widget_sizes["notes"], [500., 500.]);
        let raw: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(raw["future"], 42);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn devbox_order_ignores_unknown_and_duplicate_keys_then_appends_missing_sections() {
        let preferences: DevboxPreferences = serde_json::from_value(serde_json::json!({
            "services":false,
            "order":["gpu", "future_section", "services", "gpu", "cpu"]
        }))
        .unwrap();
        assert_eq!(
            preferences.ordered_sections(),
            vec![
                DevboxSection::Gpu,
                DevboxSection::Services,
                DevboxSection::Cpu,
                DevboxSection::Memory,
                DevboxSection::Disk,
                DevboxSection::Network,
                DevboxSection::Uptime,
                DevboxSection::Power,
            ]
        );
        let visible: Vec<_> = preferences
            .ordered_sections()
            .into_iter()
            .filter(|section| section.enabled(&preferences))
            .map(DevboxSection::key)
            .collect();
        assert_eq!(
            visible,
            ["gpu", "cpu", "memory", "disk", "network", "uptime"]
        );
    }

    #[test]
    fn devbox_empty_order_falls_back_to_all_sections() {
        let preferences: DevboxPreferences =
            serde_json::from_value(serde_json::json!({"order":[]})).unwrap();
        let keys: Vec<_> = preferences
            .ordered_sections()
            .into_iter()
            .map(DevboxSection::key)
            .collect();
        assert_eq!(
            keys,
            [
                "cpu", "memory", "disk", "gpu", "network", "uptime", "services", "power"
            ]
        );
    }

    #[test]
    fn devbox_memory_detail_flags_do_not_require_sampling_without_memory() {
        let mut preferences: DevboxPreferences = serde_json::from_value(serde_json::json!({
            "cpu":false, "memory":false, "disk":false, "network":false,
            "gpu":false, "uptime":false, "services":false,
            "memory_cache":true, "swap":true
        }))
        .unwrap();
        assert!(!preferences.needs_sample());
        preferences.memory = true;
        preferences.memory_cache = false;
        preferences.swap = false;
        assert!(preferences.needs_sample());
    }

    #[test]
    fn partial_devbox_settings_enable_hardware_but_leave_personal_services_off() {
        for source in [
            serde_json::json!({"theme":"teal"}),
            serde_json::json!({"devbox":{"gpu":false}}),
        ] {
            let config: Config = serde_json::from_value(source.clone()).unwrap();
            let saved = serde_json::to_value(config).unwrap();
            for key in [
                "cpu",
                "memory",
                "memory_cache",
                "swap",
                "disk",
                "network",
                "uptime",
                "power",
                "services",
            ] {
                // Services are personal; cache and swap are opt-in memory details.
                assert_eq!(
                    saved["devbox"][key],
                    !matches!(key, "services" | "memory_cache" | "swap" | "power"),
                    "{key}"
                );
            }
            assert_eq!(
                saved["devbox"]["gpu"],
                source["devbox"].get("gpu").cloned().unwrap_or(true.into())
            );
            assert_eq!(
                saved["devbox"]["order"],
                serde_json::json!([
                    "cpu", "memory", "disk", "gpu", "network", "uptime", "services", "power"
                ])
            );
        }
    }

    #[test]
    fn devbox_detail_changes_preserve_order_hidden_sections_and_future_settings() {
        let file = TestFile::new();
        std::fs::write(
            &file.0,
            serde_json::json!({
                "theme":"amber",
                "devbox": {
                    "cpu":false, "services":false, "future_sensor":42,
                    "order":["gpu", "services", "memory", "cpu"]
                },
                "future_setting":"keep"
            })
            .to_string(),
        )
        .unwrap();
        let updated = Config::save_section_at(
            &file.0,
            "devbox",
            serde_json::json!({"memory_cache":false, "swap":false}),
        )
        .unwrap();
        let serialized = serde_json::to_value(updated).unwrap();
        assert_eq!(serialized["devbox"]["memory_cache"], false);
        assert_eq!(serialized["devbox"]["swap"], false);
        assert_eq!(serialized["devbox"]["cpu"], false);
        assert_eq!(serialized["devbox"]["services"], false);
        assert_eq!(
            serialized["devbox"]["order"],
            serde_json::json!(["gpu", "services", "memory", "cpu"])
        );
        let raw: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file.0).unwrap()).unwrap();
        assert_eq!(raw["devbox"]["future_sensor"], 42);
        assert_eq!(raw["future_setting"], "keep");
    }

    #[test]
    fn devbox_changes_merge_and_reject_invalid_values_before_writing() {
        let file = TestFile::new();
        std::fs::write(
            &file.0,
            serde_json::json!({
                "theme":"amber", "devbox":{"cpu":false, "future_sensor":42},
                "future_setting":"keep"
            })
            .to_string(),
        )
        .unwrap();
        let updated = Config::save_section_at(
            &file.0,
            "devbox",
            serde_json::json!({"network":false, "gpu":true}),
        )
        .unwrap();
        let serialized = serde_json::to_value(updated).unwrap();
        assert_eq!(serialized["devbox"]["cpu"], false);
        assert_eq!(serialized["devbox"]["network"], false);
        assert_eq!(serialized["devbox"]["gpu"], true);
        let saved = std::fs::read(&file.0).unwrap();
        let raw: serde_json::Value = serde_json::from_slice(&saved).unwrap();
        assert_eq!(raw["devbox"]["future_sensor"], 42);
        assert_eq!(raw["future_setting"], "keep");
        assert!(
            Config::save_section_at(&file.0, "devbox", serde_json::json!({"memory":"yes"}),)
                .is_err()
        );
        assert_eq!(std::fs::read(&file.0).unwrap(), saved);
    }

    #[test]
    fn saved_positions_reject_invalid_coordinates_without_losing_existing_preferences() {
        let file = TestFile::new();
        std::fs::write(&file.0, r#"{"theme":"teal","future_setting":42}"#).unwrap();
        let saved = std::fs::read(&file.0).unwrap();
        for point in [
            serde_json::json!([-0.1, 0.5]),
            serde_json::json!([0.5, 1.1]),
        ] {
            assert!(
                Config::save_changes_at(
                    &file.0,
                    serde_json::json!({"widget_positions":{"weather":point}})
                )
                .is_err()
            );
            assert_eq!(std::fs::read(&file.0).unwrap(), saved);
        }
        let config = Config::save_changes_at(
            &file.0,
            serde_json::json!({"widget_positions":{"weather":[0.5,0.4]}}),
        )
        .unwrap();
        assert_eq!(config.widget_positions["weather"], [0.5, 0.4]);
        let raw: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file.0).unwrap()).unwrap();
        assert_eq!(raw["future_setting"], 42);
    }

    #[test]
    fn grid_layout_save_is_atomic_and_preserves_unrelated_nested_preferences() {
        let file = TestFile::new();
        std::fs::write(
            &file.0,
            r#"{"theme":"teal","placement":{"future_option":42},"devbox":{"gpu":false}}"#,
        )
        .unwrap();
        let positions = [("weather".into(), [0.5, 0.4])].into_iter().collect();
        let saved = Config::save_layout_draft_at(
            &file.0,
            &positions,
            &Default::default(),
            &Default::default(),
            &Default::default(),
            &Default::default(),
            PlacementPreferences {
                snap: true,
                columns: 24,
            },
            PlacementPreferences::default(),
        )
        .unwrap();
        assert_eq!(saved.widget_positions, positions);
        assert_eq!(saved.placement.columns, 24);
        assert!(!saved.devbox.gpu);
        let raw: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file.0).unwrap()).unwrap();
        assert_eq!(raw["placement"]["future_option"], 42);
        let before = std::fs::read(&file.0).unwrap();
        assert!(
            Config::save_layout_draft_at(
                &file.0,
                &positions,
                &Default::default(),
                &Default::default(),
                &Default::default(),
                &Default::default(),
                PlacementPreferences {
                    snap: true,
                    columns: 0
                },
                PlacementPreferences::default(),
            )
            .is_err()
        );
        assert_eq!(std::fs::read(&file.0).unwrap(), before);
        let defaults: Config = serde_json::from_str("{}").unwrap();
        assert!(defaults.placement.snap);
        assert_eq!(defaults.placement.columns, 24);
    }

    #[test]
    fn layout_draft_grid_changes_preserve_concurrent_positions_and_grid_preferences() {
        let file = TestFile::new();
        std::fs::write(
            &file.0,
            serde_json::json!({
                "theme":"ocean",
                "widget_positions":{"weather":[0.7,0.8], "projects":[0.8,0.6]},
                "placement":{"snap":true,"columns":24,"future_option":17}
            })
            .to_string(),
        )
        .unwrap();
        let baseline = [
            ("weather".into(), [0.1, 0.2]),
            ("calendar".into(), [0.3, 0.4]),
        ]
        .into_iter()
        .collect();
        let saved = Config::save_layout_draft_at(
            &file.0,
            &baseline,
            &baseline,
            &Default::default(),
            &Default::default(),
            &Default::default(),
            PlacementPreferences {
                snap: false,
                columns: 24,
            },
            PlacementPreferences::default(),
        )
        .unwrap();
        assert_eq!(saved.widget_positions["weather"], [0.7, 0.8]);
        assert_eq!(saved.widget_positions["projects"], [0.8, 0.6]);
        assert!(!saved.widget_positions.contains_key("calendar"));
        assert!(!saved.placement.snap);
        assert_eq!(saved.placement.columns, 24);
        assert_eq!(saved.theme, "ocean");
        let raw: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file.0).unwrap()).unwrap();
        assert_eq!(raw["placement"]["future_option"], 17);
    }

    #[test]
    fn layout_draft_merges_local_moves_and_reset_removals_per_widget() {
        let file = TestFile::new();
        std::fs::write(
            &file.0,
            serde_json::json!({
                "widget_positions":{
                    "weather":[0.9,0.9], "calendar":[0.4,0.5],
                    "clock":[0.5,0.5], "projects":[0.8,0.8]
                },
                "placement":{"snap":false,"columns":12},
                "future_option":42
            })
            .to_string(),
        )
        .unwrap();
        let baseline = [
            ("weather".into(), [0.1, 0.2]),
            ("calendar".into(), [0.3, 0.4]),
            ("clock".into(), [0.2, 0.3]),
        ]
        .into_iter()
        .collect();
        let draft = [
            ("weather".into(), [0.6, 0.6]),
            ("clock".into(), [0.2, 0.3]),
            ("devbox".into(), [0.7, 0.4]),
        ]
        .into_iter()
        .collect();
        let saved = Config::save_layout_draft_at(
            &file.0,
            &draft,
            &baseline,
            &Default::default(),
            &Default::default(),
            &Default::default(),
            PlacementPreferences::default(),
            PlacementPreferences::default(),
        )
        .unwrap();
        assert_eq!(saved.widget_positions["weather"], [0.6, 0.6]);
        assert_eq!(saved.widget_positions["clock"], [0.5, 0.5]);
        assert_eq!(saved.widget_positions["projects"], [0.8, 0.8]);
        assert_eq!(saved.widget_positions["devbox"], [0.7, 0.4]);
        assert!(!saved.widget_positions.contains_key("calendar"));
        assert_eq!(
            saved.placement,
            PlacementPreferences {
                snap: false,
                columns: 12
            }
        );
        let raw: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file.0).unwrap()).unwrap();
        assert_eq!(raw["future_option"], 42);
    }

    #[test]
    fn layout_draft_rejects_invalid_updates_without_writing() {
        let file = TestFile::new();
        std::fs::write(
            &file.0,
            r#"{"widget_positions":{"weather":[0.4,0.5]},"future_option":42}"#,
        )
        .unwrap();
        let before = std::fs::read(&file.0).unwrap();
        let baseline = [("weather".into(), [0.1, 0.2])].into_iter().collect();
        for point in [[-0.1, 0.5], [0.5, 1.1], [f32::NAN, 0.5]] {
            let draft = [("weather".into(), point)].into_iter().collect();
            assert!(
                Config::save_layout_draft_at(
                    &file.0,
                    &draft,
                    &baseline,
                    &Default::default(),
                    &Default::default(),
                    &Default::default(),
                    PlacementPreferences::default(),
                    PlacementPreferences::default(),
                )
                .is_err()
            );
            assert_eq!(std::fs::read(&file.0).unwrap(), before);
        }
        assert!(
            Config::save_layout_draft_at(
                &file.0,
                &baseline,
                &baseline,
                &Default::default(),
                &Default::default(),
                &Default::default(),
                PlacementPreferences {
                    snap: true,
                    columns: 0
                },
                PlacementPreferences::default(),
            )
            .is_err()
        );
        assert_eq!(std::fs::read(&file.0).unwrap(), before);
    }

    struct TestFile(std::path::PathBuf);
    impl TestFile {
        fn new() -> Self {
            let unique = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            Self(std::env::temp_dir().join(format!(
                "desktop-cards-{}-{unique}.json",
                std::process::id()
            )))
        }
    }
    impl Drop for TestFile {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
            let mut lock = self.0.as_os_str().to_os_string();
            lock.push(".lock");
            let _ = std::fs::remove_file(lock);
        }
    }

    #[test]
    fn glance_first_placement_never_overwrites_another_editors_position() {
        let file = TestFile::new();
        std::fs::write(
            &file.0,
            r#"{"widget_positions":{"clock":[0.1,0.2]},"future_setting":42}"#,
        )
        .unwrap();
        Config::seed_glance_position_at(&file.0, [0.15, 0.25]).unwrap();
        let config = Config::seed_glance_position_at(&file.0, [0.8, 0.9]).unwrap();
        assert_eq!(config.widget_positions["glance"], [0.15, 0.25]);
        assert_eq!(config.widget_positions["clock"], [0.1, 0.2]);
        let raw: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file.0).unwrap()).unwrap();
        assert_eq!(raw["future_setting"], 42);
    }

    #[test]
    fn glance_section_edits_before_first_enable_are_kept() {
        let file = TestFile::new();
        std::fs::write(&file.0, r#"{"enabled_widgets":["clock","devbox"]}"#).unwrap();
        let mut config =
            Config::save_glance_at(&file.0, serde_json::json!({"show_calendar":true})).unwrap();
        config
            .save_widget_at(&file.0, Widget::Glance, true)
            .unwrap();
        assert!(config.glance.show_clock && config.glance.show_calendar);
        assert!(!config.glance.show_weather);
    }

    #[test]
    fn glance_restores_original_widgets_and_uses_independent_section_choices() {
        let file = TestFile::new();
        let original = serde_json::json!({
            "enabled_widgets": ["clock", "calendar", "devbox"],
            "widget_positions": {"clock":[0.1,0.2], "calendar":[0.2,0.5]},
            "glance": {"future_style": "kept"},
            "future_setting": 42
        });
        std::fs::write(&file.0, original.to_string()).unwrap();
        // Start with an older in-memory config to exercise the latest-file merge.
        let mut config = Config::default();
        config
            .save_widget_at(&file.0, Widget::Glance, true)
            .unwrap();
        assert!(config.glance.initialized && config.glance.enabled);
        assert!(config.glance.show_clock && config.glance.show_calendar);
        assert!(!config.glance.show_weather);
        assert!(!config.widget_visible(Widget::Clock));
        assert!(config.widget_enabled(Widget::Clock));
        assert!(config.data_visible(Widget::Clock));
        config
            .save_widget_at(&file.0, Widget::Weather, true)
            .unwrap();
        config
            .save_widget_at(&file.0, Widget::Calendar, false)
            .unwrap();
        assert!(config.data_visible(Widget::Weather));
        assert!(!config.data_visible(Widget::Calendar));
        config
            .save_widget_at(&file.0, Widget::Glance, false)
            .unwrap();
        assert!(config.widget_visible(Widget::Clock));
        assert!(config.widget_visible(Widget::Calendar));
        assert!(!config.widget_visible(Widget::Weather));
        config
            .save_widget_at(&file.0, Widget::Glance, true)
            .unwrap();
        assert!(config.glance.show_weather);
        assert!(!config.glance.show_calendar);
        let raw: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file.0).unwrap()).unwrap();
        assert_eq!(raw["enabled_widgets"], original["enabled_widgets"]);
        assert_eq!(raw["widget_positions"], original["widget_positions"]);
        assert_eq!(raw["glance"]["future_style"], "kept");
        assert_eq!(raw["future_setting"], 42);
    }

    #[test]
    fn new_features_are_opt_in_for_existing_settings() {
        let config: Config = serde_json::from_value(serde_json::json!({"theme":"ocean"})).unwrap();
        assert!(!config.glance.enabled);
        assert!(!config.glance.initialized);
        assert_eq!(config.glance.style, GlanceStyle::Transparent);
        assert_eq!(config.glance.density, GlanceDensity::Compact);
        assert_eq!(config.devbox.history, DevboxHistoryPreferences::default());
        assert!(config.widget_visible(Widget::Clock));
        assert!(!config.enabled_widgets.iter().any(|key| key == "glance"));
    }

    #[test]
    fn a_saved_memory_graph_becomes_the_cache_bar_unless_cache_was_chosen() {
        let devbox = |value: serde_json::Value| {
            serde_json::from_value::<Config>(serde_json::json!({ "devbox": value }))
                .unwrap()
                .devbox
        };
        let graphed = devbox(serde_json::json!({"history": {"memory": true}}));
        assert!(graphed.memory_cache, "the graph's extra detail becomes the cache size");
        assert!(graphed.history.memory, "the saved key is kept as it was");
        assert!(!DevboxSection::Memory.graphed(&graphed));
        let chosen =
            devbox(serde_json::json!({"memory_cache": false, "history": {"memory": true}}));
        assert!(!chosen.memory_cache, "an explicit cache choice wins");
        assert!(!devbox(serde_json::json!({})).memory_cache);
        assert!(!devbox(serde_json::json!({"history": {"cpu": true}})).memory_cache);
        // Disk keeps its bar too. CPU, GPU and Network still graph.
        let all = devbox(serde_json::json!({"history": {
            "cpu": true, "memory": true, "disk": true, "network": true, "gpu": true
        }}));
        let graphed: Vec<_> = DevboxSection::ALL
            .into_iter()
            .filter(|section| section.graphed(&all))
            .collect();
        assert_eq!(
            graphed,
            [
                DevboxSection::Cpu,
                DevboxSection::Gpu,
                DevboxSection::Network
            ]
        );
        // Saving writes the cache choice, so the next start reads it as made.
        assert_eq!(serde_json::to_value(&all).unwrap()["memory_cache"], true);
    }

    #[test]
    fn individual_history_toggles_preserve_other_graphs_and_unknown_settings() {
        let file = TestFile::new();
        std::fs::write(&file.0, serde_json::json!({
            "devbox": {"gpu": false, "history": {"memory":true, "future_trace":17}, "order":["memory","cpu"]},
            "future_setting":42
        }).to_string()).unwrap();
        Config::save_devbox_history_at(&file.0, "cpu", true).unwrap();
        let config = Config::save_devbox_history_at(&file.0, "network", true).unwrap();
        assert!(
            config.devbox.history.cpu
                && config.devbox.history.memory
                && config.devbox.history.network
        );
        assert!(!config.devbox.gpu);
        assert_eq!(config.devbox.order, ["memory", "cpu"]);
        let bytes = std::fs::read(&file.0).unwrap();
        let raw: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(raw["devbox"]["history"]["future_trace"], 17);
        assert_eq!(raw["future_setting"], 42);
        assert!(Config::save_devbox_history_at(&file.0, "unknown", true).is_err());
        assert_eq!(std::fs::read(&file.0).unwrap(), bytes);
    }

    #[test]
    fn invalid_glance_preferences_leave_existing_settings_untouched() {
        let file = TestFile::new();
        let original =
            serde_json::json!({"glance":{"density":"comfortable", "show_tomorrow":true}})
                .to_string();
        std::fs::write(&file.0, &original).unwrap();
        for changes in [
            serde_json::json!({"opacity":101}),
            serde_json::json!({"style":"unknown"}),
            serde_json::json!({"show_calendar":"yes"}),
        ] {
            assert!(Config::save_section_at(&file.0, "glance", changes).is_err());
            assert_eq!(std::fs::read_to_string(&file.0).unwrap(), original);
        }
    }

    #[test]
    fn legacy_settings_keep_their_appearance_and_clock_defaults() {
        let config: Config = serde_json::from_value(serde_json::json!({
            "theme":"teal", "enabled_widgets":["calendar", "clock"]
        }))
        .unwrap();
        assert_eq!(config.appearance, Appearance::default());
        assert!(!config.appearance.match_cosmic_colors);
        assert_eq!(config.clock, ClockPreferences::default());
        assert_eq!(
            config.palette().background.a,
            Palette::named("teal").background.a
        );
        let translucent = Config {
            appearance: Appearance {
                opacity: 70,
                ..Appearance::default()
            },
            ..config
        };
        assert_eq!(translucent.palette().background.a, 0.70);
        assert_eq!(Palette::named("teal").background.a, 0.92);
    }

    #[test]
    fn widget_palette_selection_keeps_legacy_links_inert_and_unrelated_members_intact() {
        let file = TestFile::new();
        let original = serde_json::json!({
            "theme": "amber",
            "appearance": {
                "opacity": 84, "color_source": "desktop", "corner_radius": 12,
                "match_wallpaper": true, "match_cosmic_colors": true, "future_tint": 0.4
            },
            "widget_positions": {"calendar": [0.2,0.3]}, "future_setting": 42
        });
        std::fs::write(&file.0, original.to_string()).unwrap();
        // Widget selection calls only the atomic app-config writer. The
        // legacy links remain available to an explicit CLI command.
        let config = Config::save_widget_theme_at(&file.0, "rose").unwrap();
        assert_eq!(config.appearance.color_source, ColorSource::Custom);
        assert_eq!(config.palette().accent, Palette::named("rose").accent);
        assert_eq!(config.appearance.opacity, 84);
        assert!(config.appearance.match_wallpaper && config.appearance.match_cosmic_colors);
        let saved = std::fs::read(&file.0).unwrap();
        let raw: serde_json::Value = serde_json::from_slice(&saved).unwrap();
        assert_eq!(raw["appearance"]["future_tint"], 0.4);
        assert_eq!(raw["widget_positions"], original["widget_positions"]);
        assert_eq!(raw["future_setting"], 42);
        assert!(Config::save_widget_theme_at(&file.0, "unknown").is_err());
        assert_eq!(std::fs::read(&file.0).unwrap(), saved);
        assert!(
            Config::save_section_at(
                &file.0,
                "appearance",
                serde_json::json!({"color_source":"future-mode"})
            )
            .is_err()
        );
        assert_eq!(std::fs::read(&file.0).unwrap(), saved);
    }

    #[test]
    fn reading_an_old_linked_configuration_preserves_its_look_and_file_bytes() {
        let file = TestFile::new();
        let original = r#"{"theme":"ocean","appearance":{"opacity":79,"match_wallpaper":true,"match_cosmic_colors":true}}"#;
        std::fs::write(&file.0, original).unwrap();
        let config = Config::read_at(&file.0).unwrap();
        assert_eq!(config.appearance.color_source, ColorSource::Custom);
        assert_eq!(config.palette().accent, Palette::named("ocean").accent);
        assert_eq!(config.palette().background.a, 0.79);
        assert!(config.desktop_palette.is_none());
        assert_eq!(std::fs::read_to_string(&file.0).unwrap(), original);
    }

    #[test]
    fn nested_appearance_and_clock_edits_preserve_newer_settings_and_validate_before_write() {
        let file = TestFile::new();
        std::fs::write(
            &file.0,
            serde_json::json!({
                "theme":"amber", "project_roots":["/projects/Voice-Agent"],
                "appearance":{"opacity":85, "match_wallpaper":false, "match_cosmic_colors":true, "future_tint":0.4},
                "clock":{"format_24h":false, "future_style":"minimal"},
                "future_setting":42
            })
            .to_string(),
        )
        .unwrap();
        let config = Config::save_section_at(
            &file.0,
            "appearance",
            serde_json::json!({"corner_radius":16, "border_opacity":0}),
        )
        .unwrap();
        assert_eq!(config.appearance.opacity, 85);
        assert_eq!(config.appearance.corner_radius, 16);
        assert!(!config.appearance.match_wallpaper);
        assert!(config.appearance.match_cosmic_colors);
        let config =
            Config::save_section_at(&file.0, "clock", serde_json::json!({"show_date":false}))
                .unwrap();
        assert!(!config.clock.is_24h() && !config.clock.show_date);
        assert_eq!(config.project_roots, ["/projects/Voice-Agent"]);
        let saved = std::fs::read(&file.0).unwrap();
        let raw: serde_json::Value = serde_json::from_slice(&saved).unwrap();
        assert_eq!(raw["appearance"]["future_tint"], 0.4);
        assert_eq!(raw["clock"]["future_style"], "minimal");
        assert_eq!(raw["future_setting"], 42);
        for (section, invalid) in [
            ("appearance", serde_json::json!({"opacity":9})),
            ("appearance", serde_json::json!({"opacity":101})),
            ("appearance", serde_json::json!({"corner_radius":33})),
            ("appearance", serde_json::json!({"border_opacity":51})),
            ("appearance", serde_json::json!({"match_wallpaper":"yes"})),
            (
                "appearance",
                serde_json::json!({"match_cosmic_colors":"yes"}),
            ),
            ("clock", serde_json::json!({"format_24h":"yes"})),
        ] {
            assert!(Config::save_section_at(&file.0, section, invalid).is_err());
            assert_eq!(std::fs::read(&file.0).unwrap(), saved);
        }
    }

    #[test]
    fn an_unknown_or_out_of_range_value_keeps_the_rest_and_saves_still_work() {
        let file = TestFile::new();
        let original = serde_json::json!({
            "theme": "amber",
            "widgets_visible": false,
            "edge_menu": {"style": "carousel", "delay_ms": 5000, "side": "left"},
            "clock": {"format_24h": false, "scale": 900},
            "future_setting": 42
        });
        std::fs::write(&file.0, original.to_string()).unwrap();
        // Login reads everything but those two values.
        let config = Config::read_at(&file.0).unwrap();
        assert_eq!(config.theme, "amber");
        assert!(!config.widgets_visible);
        assert!(!config.clock.is_24h());
        assert_eq!(config.clock.scale, 200);
        assert_eq!(config.edge_menu.side, edge_menu::Side::Left);
        assert_eq!(config.edge_menu.style, edge_menu::Style::List);
        assert_eq!(config.edge_menu.delay_ms, edge_menu::MAX_DELAY_MS);
        let pointers: Vec<_> = config.repaired.iter().map(|r| r.pointer.as_str()).collect();
        assert_eq!(
            pointers,
            ["/edge_menu/style", "/edge_menu/delay_ms", "/clock/scale"]
        );
        assert!(repair_note(&config.repaired).is_some());
        // Saving something else works and keeps the file's other values,
        // including the ones a newer version may understand.
        let saved =
            Config::save_section_at(&file.0, "clock", serde_json::json!({"show_date": false}))
                .unwrap();
        assert!(!saved.clock.show_date);
        assert_eq!(saved.theme, "amber");
        let raw: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file.0).unwrap()).unwrap();
        assert_eq!(raw["edge_menu"]["style"], "carousel");
        assert_eq!(raw["future_setting"], 42);
        // A save can't add a new bad value.
        assert!(
            Config::save_section_at(&file.0, "appearance", serde_json::json!({"opacity": 101}))
                .is_err()
        );
        // Choosing the value again clears it.
        let fixed =
            Config::save_section_at(&file.0, "clock", serde_json::json!({"scale": 120})).unwrap();
        assert_eq!(fixed.clock.scale, 120);
        assert_eq!(fixed.repaired.len(), 2);
        // Not JSON at all is still an error; the caller then uses defaults.
        std::fs::write(&file.0, "{ incomplete").unwrap();
        assert!(Config::read_at(&file.0).is_err());
    }

    #[test]
    fn cosmic_color_matching_is_opt_in_and_preserves_other_appearance_preferences() {
        let file = TestFile::new();
        std::fs::write(
            &file.0,
            r#"{"theme":"amber","appearance":{"opacity":85,"match_wallpaper":false,"future_tint":0.4},"future_setting":42}"#,
        )
        .unwrap();
        assert!(
            !Config::read_at(&file.0)
                .unwrap()
                .appearance
                .match_cosmic_colors
        );
        for enabled in [true, false] {
            let config = Config::save_section_at(
                &file.0,
                "appearance",
                serde_json::json!({"match_cosmic_colors":enabled}),
            )
            .unwrap();
            assert_eq!(config.appearance.match_cosmic_colors, enabled);
            assert_eq!(config.appearance.opacity, 85);
            assert!(!config.appearance.match_wallpaper);
            assert_eq!(config.theme, "amber");
            let raw: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&file.0).unwrap()).unwrap();
            assert_eq!(raw["appearance"]["future_tint"], 0.4);
            assert_eq!(raw["future_setting"], 42);
        }
    }

    #[test]
    fn concurrent_config_writers_preserve_every_update() {
        let file = TestFile::new();
        let barrier = std::sync::Barrier::new(8);
        std::thread::scope(|scope| {
            for i in 0..8 {
                let path = &file.0;
                let barrier = &barrier;
                scope.spawn(move || {
                    barrier.wait();
                    patch_config(path, |value| {
                        let count = value["counter"].as_u64().unwrap_or_default();
                        std::thread::sleep(std::time::Duration::from_millis(2));
                        value["counter"] = (count + 1).into();
                        value[format!("writer_{i}")] = true.into();
                        Ok(())
                    })
                    .unwrap();
                });
            }
        });
        let raw: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file.0).unwrap()).unwrap();
        assert_eq!(raw["counter"], 8);
        for i in 0..8 {
            assert_eq!(raw[format!("writer_{i}")], true);
        }
        Config::read_at(&file.0).unwrap();
    }

    #[test]
    fn refresh_changes_preserve_other_intervals_and_reject_unbounded_polling() {
        let file = TestFile::new();
        std::fs::write(
            &file.0,
            serde_json::json!({
                "theme":"teal", "enabled_widgets":["clock"],
                "refresh_intervals":{"weather":1800, "future_widget":42}
            })
            .to_string(),
        )
        .unwrap();
        let config = Config::save_refresh_at(&file.0, Widget::Devbox, 10).unwrap();
        assert_eq!(config.refresh_intervals.devbox, 10);
        assert_eq!(config.refresh_intervals.weather, 1800);
        assert_eq!(config.refresh_intervals.calendar, 300);
        assert_eq!(config.enabled_widgets, ["clock"]);
        let saved = std::fs::read(&file.0).unwrap();
        let raw: serde_json::Value = serde_json::from_slice(&saved).unwrap();
        assert_eq!(raw["refresh_intervals"]["future_widget"], 42);
        for (widget, seconds) in [
            (Widget::Devbox, 0),
            (Widget::Weather, 1),
            (Widget::Clock, 600),
        ] {
            assert!(Config::save_refresh_at(&file.0, widget, seconds).is_err());
            assert_eq!(std::fs::read(&file.0).unwrap(), saved);
        }
        std::fs::write(&file.0, "{ incomplete").unwrap();
        assert!(Config::read_at(&file.0).is_err());
    }
    #[test]
    fn graphical_settings_patch_preserves_other_fields_and_rejects_bad_values() {
        let file = TestFile::new();
        std::fs::write(
            &file.0,
            serde_json::to_vec(&serde_json::json!({
                "theme": "amber", "enabled_widgets": ["weather", "clock"],
                "project_roots": ["/custom/project"], "future_setting": {"keep": true}
            }))
            .unwrap(),
        )
        .unwrap();
        let initial: Config = serde_json::from_slice(&std::fs::read(&file.0).unwrap()).unwrap();
        assert!(initial.calendar_show_today);
        assert!(!initial.calendar_show_tomorrow);
        let saved = Config::save_changes_at(
            &file.0,
            serde_json::json!({
                "calendar_show_tomorrow": true, "meeting_notice_minutes": 15
            }),
        )
        .unwrap();
        assert!(saved.calendar_show_today && saved.calendar_show_tomorrow);
        assert_eq!(saved.theme, "amber");
        assert_eq!(saved.enabled_widgets, ["weather", "clock"]);
        let bytes = std::fs::read(&file.0).unwrap();
        let raw: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(raw["future_setting"]["keep"], true);
        for invalid in [
            serde_json::json!({"calendar_show_today": "yes"}),
            serde_json::json!({"meeting_notice_minutes": 0}),
            serde_json::json!({"meeting_notice_minutes": 61}),
        ] {
            assert!(Config::save_changes_at(&file.0, invalid).is_err());
            assert_eq!(std::fs::read(&file.0).unwrap(), bytes);
        }
    }
    #[test]
    fn calendar_display_choices_default_round_trip_and_reject_non_booleans() {
        let keys = crate::settings::CALENDAR_OPTIONS;
        let read = |c: &Config| {
            [
                c.calendar_show_week,
                c.calendar_all_day,
                c.calendar_hide_finished,
                c.calendar_colors,
                c.calendar_show_location,
            ]
        };
        let file = TestFile::new();
        // A file from before these choices existed reads as the defaults.
        std::fs::write(&file.0, br#"{"theme":"teal","future_setting":{"keep":1}}"#).unwrap();
        let old = Config::read_at(&file.0).unwrap();
        assert_eq!(read(&old), [false, true, false, true, false]);
        assert_eq!(read(&old), read(&Config::default()));
        let flipped = serde_json::json!({
            "calendar_show_week": true, "calendar_all_day": false,
            "calendar_hide_finished": true, "calendar_colors": false,
            "calendar_show_location": true
        });
        let saved = Config::save_changes_at(&file.0, flipped.clone()).unwrap();
        assert_eq!(read(&saved), [true, false, true, false, true]);
        let reread = Config::read_at(&file.0).unwrap();
        assert_eq!(read(&reread), read(&saved));
        assert_eq!(reread.theme, "teal");
        let raw: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file.0).unwrap()).unwrap();
        assert_eq!(raw["future_setting"]["keep"], 1);
        let written = serde_json::to_value(&reread).unwrap();
        for key in keys {
            assert_eq!(raw[key], flipped[key], "{key}");
            assert_eq!(written[key], flipped[key], "{key}");
            // Writable through the store, with Undo, but never in a profile.
            let field = crate::desktop::store::widget::field(&format!("/{key}")).unwrap();
            assert!(field.accepts(&serde_json::json!(false)));
            assert!(!field.accepts(&serde_json::json!("yes")));
            assert!(
                !crate::desktop::store::widget::FIELDS
                    .iter()
                    .any(|f| f.pointer == field.pointer)
            );
        }
        let again: Config = serde_json::from_value(written).unwrap();
        assert_eq!(read(&again), read(&saved));
        let bytes = std::fs::read(&file.0).unwrap();
        for key in keys {
            assert!(Config::save_changes_at(&file.0, serde_json::json!({ key: "yes" })).is_err());
            assert_eq!(std::fs::read(&file.0).unwrap(), bytes);
        }
    }
    #[test]
    fn widget_selection_survives_reload_and_preserves_newer_settings() {
        let file = TestFile::new();
        let mut config = Config::default();
        // Simulate settings changed by the controller after this Config was loaded.
        let latest = serde_json::json!({
            "theme": "teal", "enabled_widgets": ["calendar", "clock"],
            "project_roots": ["/projects/Voice-Agent"], "future_setting": 42,
        });
        std::fs::write(&file.0, latest.to_string()).unwrap();
        config
            .save_widget_at(&file.0, Widget::Weather, true)
            .unwrap();
        config
            .save_widget_at(&file.0, Widget::Calendar, false)
            .unwrap();
        let bytes = std::fs::read(&file.0).unwrap();
        let reloaded: Config = serde_json::from_slice(&bytes).unwrap();
        assert!(reloaded.widget_visible(Widget::Weather));
        assert!(reloaded.widget_visible(Widget::Clock));
        assert!(!reloaded.widget_visible(Widget::Calendar));
        assert!(!reloaded.widget_visible(Widget::Projects));
        assert_eq!(reloaded.theme, "teal");
        assert_eq!(reloaded.project_roots, ["/projects/Voice-Agent"]);
        let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(value["future_setting"], 42);
    }

    #[test]
    fn invalid_settings_are_not_overwritten_by_a_toggle() {
        let file = TestFile::new();
        let mut config = Config::default();
        for invalid in ["{unfinished", "[]", r#"{"enabled_widgets":"invalid"}"#] {
            std::fs::write(&file.0, invalid).unwrap();
            assert!(
                config
                    .save_widget_at(&file.0, Widget::Clock, false)
                    .is_err()
            );
            assert_eq!(std::fs::read_to_string(&file.0).unwrap(), invalid);
            assert!(config.widget_visible(Widget::Clock));
        }
    }

    #[test]
    fn reordering_survives_reload_without_changing_visibility_or_other_settings() {
        let file = TestFile::new();
        let mut config = Config::default();
        std::fs::write(
            &file.0,
            serde_json::json!({
                "enabled_widgets": ["weather", "calendar"], "theme": "teal",
                "project_roots": ["/projects/Voice-Agent"], "future_setting": 42
            })
            .to_string(),
        )
        .unwrap();
        let order = [
            Widget::Calendar,
            Widget::Projects,
            Widget::Weather,
            Widget::Devbox,
        ];
        config.save_order_at(&file.0, &order).unwrap();
        let bytes = std::fs::read(&file.0).unwrap();
        let reloaded: Config = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(reloaded.ordered_cards(), order);
        assert_eq!(reloaded.enabled_widgets, ["weather", "calendar"]);
        assert_eq!(reloaded.project_roots, ["/projects/Voice-Agent"]);
        assert_eq!(reloaded.theme, "teal");
        let raw: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(raw["future_setting"], 42);
    }

    #[test]
    fn incomplete_or_duplicate_order_still_exposes_every_card_once() {
        let config = Config {
            widget_order: ["clock", "calendar", "calendar", "unknown"]
                .map(String::from)
                .to_vec(),
            ..Config::default()
        };
        assert_eq!(config.ordered_cards(), Widget::CARDS);
    }

    #[test]
    fn automatic_wallpaper_colors_are_opt_in_and_survive_reload() {
        let old: Config = serde_json::from_value(serde_json::json!({
            "appearance": {"sync_colors": true, "match_wallpaper": true}
        }))
        .unwrap();
        let old = serde_json::to_value(old).unwrap();
        assert_eq!(old["appearance"]["wallpaper_colors"], false);
        let enabled: Config = serde_json::from_value(serde_json::json!({
            "appearance": {"wallpaper_colors": true, "wallpaper_color_stamp": 42}
        }))
        .unwrap();
        let saved = serde_json::to_value(enabled).unwrap();
        assert_eq!(saved["appearance"]["wallpaper_colors"], true);
        assert_eq!(saved["appearance"]["wallpaper_color_stamp"], 42);
    }
}

#[cfg(test)]
mod material_migration_tests {
    #[test]
    fn material_preferences_round_trip_without_changing_legacy_appearance() {
        let original = serde_json::json!({"appearance":{"opacity":83,"family":"paper"},"materials":{"shared":{"kind":"liquid","opacity":null,"tint":35},"widgets":null,"dock":null,"panel":null}});
        let config: super::Config = serde_json::from_value(original.clone()).unwrap();
        let saved = serde_json::to_value(config).unwrap();
        assert_eq!(saved["materials"], original["materials"]);
        assert_eq!(saved["appearance"]["opacity"], 83);
    }
}

fn yes() -> bool {
    true
}

#[cfg(test)]
mod auditfix_tests {
    use super::*;

    #[test]
    fn auditfix_w02_global_visibility_gates_grouped_providers_without_erasing_choices() {
        let mut config = Config::default();
        config.glance.enabled = true;
        config.glance.show_clock = true;
        config.glance.show_weather = true;
        config.glance.show_calendar = true;
        for widget in [Widget::Clock, Widget::Weather, Widget::Calendar] {
            assert!(config.data_visible(widget));
        }
        config.widgets_visible = false;
        assert!(
            Widget::ALL
                .into_iter()
                .all(|widget| !config.data_visible(widget))
        );
        assert!(
            config.glance.enabled
                && config.glance.show_clock
                && config.glance.show_weather
                && config.glance.show_calendar
        );
        config.widgets_visible = true;
        config.glance.show_weather = false;
        assert!(config.data_visible(Widget::Clock) && config.data_visible(Widget::Calendar));
        assert!(!config.data_visible(Widget::Weather));
    }
}
