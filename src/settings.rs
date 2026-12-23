use crate::config::{
    ClockAlignment, Config, DevboxSection, GlanceDensity, GlanceStyle, Location, RefreshIntervals,
};
use crate::desktop::store::message::plain_failure;
use crate::drawer::Widget;
use cosmic::app::{Core, Task};
use cosmic::iced::{Length, Size, Subscription, window};
use cosmic::{Application, ApplicationExt, Element};
use serde::Deserialize;
use serde_json::json;
use std::path::PathBuf;
use std::time::{Duration, Instant};

mod automation;
mod calendar;
mod canvas;
mod city_search;
mod clock_scale;
mod clock_stage;
mod color_well;
mod colors;
mod corners;
mod depth;
mod design;
mod desktop;
mod desktop_icons;
mod direct;
#[cfg(test)]
mod display_tests;
mod drafts;
mod edge_menu;
mod escape;
mod home_edit;
mod legacy;
mod icon_packs;
mod moments;
mod monitors;
mod motion;
mod native_jobs;
mod navigation;
mod placement;
mod preference_undo;
mod privacy;
mod project_apps;
#[cfg(test)]
mod privacy_tests;
mod profiles;
mod rain;
mod assisted;
mod recipes;
mod recovery;
mod release_notes;
mod reorder;
pub(crate) mod session_drafts;
pub(crate) mod sharing;
mod shortcuts;
mod support;
mod system_appearance;
mod tools;
mod updates;
mod view;
mod visual;
mod wallpaper;
mod window_rules;
mod windows;
mod wizard;
mod workspace_launch;
mod window_style;
mod workspaces;

#[cfg(test)]
pub(crate) use wizard::widgets::Draft as TestWidgetDraft;

use city_search::CitySearch;
use reorder::Reorder;
use view::AppSettingsPage;

const FONT_PAGE_SIZE: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// The page Settings opens on: the whole desktop in one picture, with
    /// starter looks and direct access to visible parts.
    Home,
    AppearanceMenu,
    DesktopMenu,
    Overview,
    WidgetLayout,
    PendingChanges,
    Appearance,
    Widgets,
    Glance,
    Calendar,
    Weather,
    Devbox,
    Clock,
    Projects,
    /// Desktop tools; one navigation entry ("Tools") with a tab each.
    Music,
    Notes,
    Focus,
    Devices,
    Messages,
    Markets,
    Folder,
    /// Data tiles: values read from JSON files.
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
    General,
    Desktop,
    /// Dock and panel side by side: one picture and one table for both.
    Bars,
    /// Everything about the dock. The panel's page is the same one on the
    /// other bar.
    DesktopDock,
    /// The top panel's editor: the dock's page, showing the panel.
    DesktopPanel,
    /// The Activity island's options, from the panel's applet.
    ActivityIsland,
    /// Colors & typography: interface and fixed-width fonts and the icon
    /// theme, a root of its own right after Appearance.
    DesktopAppearance,
    /// Backgrounds, slideshows and colors, a subpage of Pop!_OS.
    DesktopWallpaper,
    /// Rain, snow, fog, clouds and Match the weather: a root of its own.
    /// The effects play over the wallpaper, so they share its editor,
    /// preview and Apply.
    WeatherEffects,
    /// Desktop icon size and what the desktop shows, a subpage of Pop!_OS.
    DesktopIcons,
    /// Saved and built-in desktop looks, a subpage of Pop!_OS.
    DesktopProfiles,
    Themes,
    /// Tiling, window gaps, controls and focus, a subpage of Pop!_OS.
    DesktopWindows,
    /// Workspace layout and navigation, a subpage of Pop!_OS.
    DesktopWorkspaces,
    /// Accessibility: app animations and readability, a root of its own.
    DesktopMotion,
    /// Apps that open floating while tiling, a subpage of Pop!_OS (also
    /// linked from Windows).
    DesktopWindowRules,
    /// Custom shortcuts and built-in bindings, a subpage of Pop!_OS.
    DesktopShortcuts,
    /// Profile schedules and display rules, a subpage of Pop!_OS.
    DesktopAutomation,
    Moments,
    AdaptiveLooks,
    Builder,
    /// Every recorded change, pinned at the bottom of the sidebar.
    Changes,
    /// The edge menu's strip and items, also reachable from Widgets.
    EdgeMenu,
}
impl Page {
    /// Settings destinations shown in both the sidebar and compact rail.
    const SIDEBAR: [(Option<&'static str>, &'static [Self]); 2] = [
        (None, &[Self::Home]),
        (
            None,
            &[
                Self::Overview,
                Self::AppearanceMenu,
                Self::DesktopMenu,
                Self::General,
            ],
        ),
    ];
    /// Pinned below the roots, at the bottom of the sidebar.
    const PINNED: Self = Self::Changes;
    const ALL: [Self; 55] = [
        Self::Home,
        Self::AppearanceMenu,
        Self::DesktopMenu,
        Self::Overview,
        Self::WidgetLayout,
        Self::PendingChanges,
        Self::Appearance,
        Self::Widgets,
        Self::Glance,
        Self::Calendar,
        Self::Weather,
        Self::Devbox,
        Self::Clock,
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
        Self::General,
        Self::Desktop,
        Self::Bars,
        Self::DesktopDock,
        Self::DesktopPanel,
        Self::ActivityIsland,
        Self::DesktopAppearance,
        Self::DesktopWallpaper,
        Self::WeatherEffects,
        Self::DesktopIcons,
        Self::DesktopProfiles,
        Self::Themes,
        Self::DesktopWindows,
        Self::DesktopWorkspaces,
        Self::DesktopMotion,
        Self::DesktopWindowRules,
        Self::DesktopShortcuts,
        Self::DesktopAutomation,
        Self::Moments,
        Self::AdaptiveLooks,
        Self::Builder,
        Self::Changes,
        Self::EdgeMenu,
    ];
    /// The flat destination a page is reached through; used for search context.
    fn nav(self) -> Self {
        match self {
            Self::Themes | Self::Appearance | Self::DesktopAppearance => self,
            Self::DesktopWindows
            | Self::DesktopWorkspaces
            | Self::DesktopWindowRules
            | Self::DesktopShortcuts => Self::DesktopWindows,
            Self::DesktopProfiles => Self::DesktopProfiles,
            Self::DesktopAutomation | Self::Moments | Self::AdaptiveLooks => {
                Self::DesktopAutomation
            }
            Self::General => Self::General,
            Self::DesktopMotion => Self::DesktopMotion,
            Self::Changes | Self::PendingChanges => Self::Changes,
            Self::Widgets | Self::Overview | Self::WidgetLayout | Self::Desktop => Self::Overview,
            page => page,
        }
    }
    /// Pages where a style, color or look applies as soon as it is chosen.
    fn edits_style(self) -> bool {
        matches!(self, Self::Home | Self::Themes)
    }
    fn look_editor(self) -> bool {
        matches!(self, Self::AppearanceMenu | Self::DesktopProfiles)
    }
    /// The navigation destination highlighted while an editor is open.
    fn menu(self) -> Self {
        let mut page = self.canonical();
        while let Some(parent) = page.parent() {
            page = parent;
        }
        page
    }
    /// The editing area. Preview ownership and Undo stay scoped to a part
    /// of the desktop even when several parts share a menu.
    fn sidebar(self) -> Self {
        match self.canonical() {
            Self::AppearanceMenu | Self::DesktopMenu => self,
            Self::Home => Self::Home,
            // Looks left the sidebar. Their pages stay, under Appearance,
            // which links to Time of day.
            Self::Themes
            | Self::Appearance
            | Self::DesktopProfiles
            | Self::DesktopAutomation
            | Self::AdaptiveLooks => Self::Themes,
            Self::DesktopWallpaper | Self::DesktopIcons => Self::DesktopWallpaper,
            Self::WeatherEffects => Self::WeatherEffects,
            Self::DesktopAppearance => Self::DesktopAppearance,
            Self::Bars => Self::Bars,
            Self::DesktopDock => Self::DesktopDock,
            Self::DesktopPanel => Self::DesktopPanel,
            Self::ActivityIsland => Self::ActivityIsland,
            Self::DesktopWindows | Self::DesktopWindowRules | Self::DesktopShortcuts => {
                Self::DesktopWindows
            }
            Self::DesktopMotion => Self::DesktopMotion,
            Self::General => Self::General,
            Self::Changes | Self::PendingChanges => Self::Changes,
            _ => Self::Overview,
        }
    }
    /// Whether a preview on this page may act on a part that `part`'s page
    /// edits: only when both sit under the same sidebar root. A preview is
    /// for the page's own thing; parts of other menus are drawn but inert.
    fn owns(self, part: Self) -> bool {
        self.sidebar() == part.sidebar()
    }
    /// Who undoes whose changes: the root as it was before Looks left
    /// the sidebar, the bars split and Colors & typography got its own root,
    /// since one record covers each.
    fn undo_group(self) -> Self {
        match self.canonical() {
            Self::DesktopProfiles | Self::DesktopAutomation | Self::AdaptiveLooks => {
                Self::DesktopProfiles
            }
            Self::Bars | Self::DesktopDock | Self::DesktopPanel | Self::ActivityIsland => {
                Self::DesktopDock
            }
            // Fonts, icons, density and colors are one system appearance
            // draft, recorded under Appearance.
            Self::DesktopAppearance => Self::Themes,
            _ => self.sidebar(),
        }
    }
    fn root_title(self) -> &'static str {
        self.sidebar().nav_title()
    }
    /// Flat tabs at the top of a root. A switch here adds no Back history.
    fn destinations(self) -> &'static [Self] {
        match self.sidebar() {
            // One Appearance page; its detail editors are subpages, not tabs.
            Self::Themes => &[],
            _ => &[],
        }
    }
    fn has_submenu(self) -> bool {
        matches!(self, Self::Overview | Self::AppearanceMenu | Self::DesktopMenu | Self::General)
    }

    /// The short sidebar name.
    fn nav_title(self) -> &'static str {
        match self {
            Self::DesktopAutomation => "Time of day",
            Self::Overview => "Widgets",
            Self::Widgets => "Widgets",
            Self::WidgetLayout => "Layout",
            Self::Appearance => "Materials",
            Self::DesktopAppearance => "Colors & type",
            Self::DesktopWallpaper => "Wallpaper",
            Self::WeatherEffects => "Weather effects",
            Self::Themes => "Themes",
            Self::DesktopProfiles => "Looks",
            Self::DesktopWindows => "Windows",
            Self::DesktopIcons => "Desktop icons",
            Self::DesktopMotion => "Accessibility",
            Self::General => "App settings",
            page => page.title(),
        }
    }
    /// The name in the narrow rail, short enough for one line.
    fn rail_title(self) -> &'static str {
        match self.sidebar() {
            Self::General => "Settings",
            Self::ActivityIsland => "Island",
            Self::DesktopAppearance => "Colors",
            Self::WeatherEffects => "Effects",
            page => page.nav_title(),
        }
    }
    fn nav_icon(self) -> &'static str {
        match self {
            Self::Home => "go-home-symbolic",
            Self::AppearanceMenu => "preferences-color-symbolic",
            Self::DesktopMenu => "preferences-desktop-display-symbolic",
            Self::Overview => "view-grid-symbolic",
            Self::Widgets => "view-grid-symbolic",
            Self::Appearance => "applications-graphics-symbolic",
            Self::DesktopAppearance => "font-symbolic",
            Self::DesktopWallpaper => "preferences-desktop-wallpaper-symbolic",
            Self::WeatherEffects => "weather-showers-symbolic",
            Self::Themes => "preferences-color-symbolic",
            Self::Bars => "preferences-dock-symbolic",
            Self::DesktopDock => "view-app-grid-symbolic",
            Self::DesktopPanel => "view-continuous-symbolic",
            Self::ActivityIsland => "notification-symbolic",
            Self::DesktopWindows => "preferences-window-management-symbolic",
            Self::DesktopIcons => "user-desktop-symbolic",
            Self::DesktopShortcuts => "input-keyboard-symbolic",
            Self::DesktopMotion => "preferences-desktop-accessibility-symbolic",
            // Present in both COSMIC and Adwaita, so it is never a color fallback.
            Self::DesktopProfiles => "applications-graphics-symbolic",
            Self::DesktopAutomation => "alarm-symbolic",
            Self::General => "emblem-system-symbolic",
            Self::Changes => "document-open-recent-symbolic",
            page => page.icon(),
        }
    }
    /// The tool a tools page edits.
    fn tool(self) -> Option<Widget> {
        match self {
            Self::Music => Some(Widget::Music),
            Self::Notes => Some(Widget::Notes),
            Self::Focus => Some(Widget::Focus),
            Self::Devices => Some(Widget::Devices),
            Self::Messages => Some(Widget::Messages),
            Self::Markets => Some(Widget::Markets),
            Self::Folder => Some(Widget::Folder),
            Self::Tiles => Some(Widget::Tiles),
            Self::Mixer => Some(Widget::Mixer),
            Self::Storage => Some(Widget::Storage),
            Self::Github => Some(Widget::Github),
            Self::Network => Some(Widget::Network),
            Self::Clipboard => Some(Widget::Clipboard),
            Self::Countdown => Some(Widget::Countdown),
            Self::Habits => Some(Widget::Habits),
            Self::Briefing => Some(Widget::Briefing),
            Self::QuickLaunch => Some(Widget::QuickLaunch),
            Self::Scratchpad => Some(Widget::Scratchpad),
            _ => None,
        }
    }
    fn key(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::AppearanceMenu => "appearance-menu",
            Self::DesktopMenu => "desktop-controls",
            Self::Overview => "overview",
            Self::WidgetLayout => "layout",
            Self::PendingChanges => "pending",
            Self::Appearance => "appearance",
            Self::Widgets => "widgets",
            Self::Glance => "glance",
            Self::Calendar => "calendar",
            Self::Weather => "weather",
            Self::Devbox => "devbox",
            Self::Clock => "clock",
            Self::Projects => "projects",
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
            Self::General => "general",
            Self::Desktop => "desktop",
            Self::Bars => "dock-and-panel",
            Self::DesktopDock => "desktop-dock",
            Self::DesktopPanel => "desktop-panel",
            Self::ActivityIsland => "activity-island",
            Self::DesktopAppearance => "desktop-appearance",
            Self::DesktopWallpaper => "desktop-wallpaper",
            Self::WeatherEffects => "weather-effects",
            Self::DesktopIcons => "desktop-icons",
            Self::DesktopProfiles => "desktop-profiles",
            Self::Themes => "themes",
            Self::DesktopWindows => "desktop-windows",
            Self::DesktopWorkspaces => "desktop-workspaces",
            Self::DesktopMotion => "desktop-motion",
            Self::DesktopWindowRules => "desktop-window-rules",
            Self::DesktopShortcuts => "desktop-shortcuts",
            Self::DesktopAutomation => "desktop-automation",
            Self::Moments => "moments",
            Self::AdaptiveLooks => "adaptive",
            Self::Builder => "builder",
            Self::Changes => "changes",
            Self::EdgeMenu => "edge-menu",
        }
    }
    fn title(self) -> &'static str {
        match self {
            Self::Home => "Looks",
            Self::AppearanceMenu => "Appearance",
            Self::DesktopMenu => "Desktop",
            Self::Overview => "Widgets",
            Self::WidgetLayout => "Arrange widgets",
            Self::PendingChanges => "Recover unfinished work",
            Self::Appearance => "Materials",
            Self::Widgets => "Widgets",
            Self::Glance => "Daily overview",
            Self::Calendar => "Calendar",
            Self::Weather => "Weather",
            Self::Devbox => "System monitor",
            Self::Clock => "Clock",
            Self::Projects => "Projects",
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
            Self::General => "App settings",
            Self::Desktop => "Desktop",
            Self::Bars => "Dock and panel",
            Self::DesktopDock => "Dock",
            Self::DesktopPanel => "Panel",
            Self::ActivityIsland => "Activity Island",
            Self::DesktopAppearance => "Colors & typography",
            Self::DesktopWallpaper => "Wallpaper",
            Self::WeatherEffects => "Weather effects",
            Self::DesktopIcons => "Desktop icons",
            Self::DesktopProfiles => "Looks",
            Self::Themes => "Themes",
            Self::DesktopWindows => "Windows",
            Self::DesktopWorkspaces => "Workspaces",
            Self::DesktopMotion => "Accessibility",
            Self::DesktopWindowRules => "Apps that don’t tile",
            Self::DesktopShortcuts => "Shortcuts",
            Self::DesktopAutomation => "Time of day",
            Self::Moments => "Time of day",
            Self::AdaptiveLooks => "Adaptive looks",
            Self::Builder => "Widget builder",
            Self::Changes => "Changes",
            Self::EdgeMenu => "Edge menu",
        }
    }
    fn parse(value: &str) -> Self {
        // Stable command keys and descriptive aliases all reach the same editors.
        let value = match value {
            "widgets" | "desktop" => "overview",
            // Looks left the sidebar but keeps its page, which leads back
            // to Appearance.
            "setups" | "looks" | "presets" => "desktop-profiles",
            "dock" => "desktop-dock",
            "panel" | "top-panel" => "desktop-panel",
            "island" | "activity" | "activity-pill" => "activity-island",
            "wallpaper" => "desktop-wallpaper",
            "effects" | "wallpaper-effects" | "rain" => "weather-effects",
            "settings" | "halcyon" => "general",
            "accessibility" => "desktop-motion",
            "shortcuts" => "desktop-shortcuts",
            "windows" => "desktop-windows",
            "look" => "themes",
            "widget-style" => "appearance",
            "system-monitor" => "devbox",
            "daily-overview" => "glance",
            "focus-timer" => "focus",
            "app-settings" => "general",
            "schedules" => "desktop-automation",
            "edge" | "drawer" | "sidebar" | "edge-panel" => "edge-menu",
            "history" | "recent" | "recent-changes" | "restore" => "changes",
            _ => value,
        };
        let page = Self::ALL
            .into_iter()
            .find(|page| page.key() == value)
            .unwrap_or(Self::Home);
        // Day and night style opens Time of day ready for widget styles;
        // opening the page canonicalizes it.
        if page == Self::Moments { page } else { page.canonical() }
    }
    /// Keep legacy layout links and recovered drafts, but use one editor.
    fn canonical(self) -> Self {
        match self {
            Self::WidgetLayout | Self::Widgets | Self::Desktop => Self::Overview,
            // Workspaces is a section of Windows.
            Self::DesktopWorkspaces => Self::DesktopWindows,
            // Shifting looks and day and night widget styles are both
            // chosen on the one Time of day page.
            Self::AdaptiveLooks | Self::Moments => Self::DesktopAutomation,
            other => other,
        }
    }
    /// The key a visit is counted under. Weather effects were part of
    /// Wallpaper until they got a page, and the report collector only
    /// accepts the keys it knows, so they keep counting there.
    /// The new pages count under the key of the page that held them, and
    /// Home under the retired Desktop key, which nothing else counts.
    pub(super) fn usage_key(self) -> &'static str {
        match self {
            Self::WeatherEffects => Self::DesktopWallpaper.key(),
            Self::Home => Self::Desktop.key(),
            Self::Bars | Self::DesktopPanel | Self::ActivityIsland => Self::DesktopDock.key(),
            // Preserve the historical usage key for the edge menu.
            Self::EdgeMenu => Self::Widgets.key(),
            page => page.key(),
        }
    }
    /// Wallpaper and Weather edit one draft: its preview, Apply and Undo
    /// work on either page.
    fn edits_wallpaper(self) -> bool {
        matches!(self, Self::DesktopWallpaper | Self::WeatherEffects)
    }
    /// The bar a bar editor shows. Panel and Dock are one editor.
    pub(super) fn bar(self) -> Option<crate::desktop::panels::PanelKind> {
        match self {
            Self::DesktopDock => Some(crate::desktop::panels::PanelKind::Dock),
            Self::DesktopPanel => Some(crate::desktop::panels::PanelKind::Panel),
            _ => None,
        }
    }
    /// The page that edits `kind`.
    pub(super) const fn of_bar(kind: crate::desktop::panels::PanelKind) -> Self {
        match kind {
            crate::desktop::panels::PanelKind::Dock => Self::DesktopDock,
            crate::desktop::panels::PanelKind::Panel => Self::DesktopPanel,
        }
    }
    fn shows_bindings(self) -> bool {
        matches!(self, Self::General | Self::EdgeMenu) || navigation::widget_of(self).is_some()
    }
    /// Pages that work on the dock and panel drafts.
    pub(super) fn edits_bars(self) -> bool {
        matches!(
            self,
            Self::Bars | Self::DesktopDock | Self::DesktopPanel | Self::ActivityIsland
        )
    }
    /// Pages with a picture of the desktop, which follows the wallpaper and
    /// the bars wherever they are changed.
    pub(super) fn shows_desktop(self) -> bool {
        matches!(
            self,
            Self::Home
                | Self::Overview
                | Self::Builder
                | Self::AppearanceMenu
                | Self::DesktopProfiles
                | Self::Themes
                | Self::AdaptiveLooks
                | Self::Appearance
                | Self::Bars
                | Self::DesktopDock
                | Self::DesktopPanel
                | Self::ActivityIsland
                | Self::EdgeMenu
                | Self::DesktopIcons
                | Self::DesktopWindows
                | Self::DesktopAppearance
                | Self::DesktopWallpaper
                | Self::WeatherEffects
        ) || navigation::widget_of(self).is_some()
    }
    /// Pages whose picture of the dock and panel stays put while the
    /// settings scroll.
    pub(super) fn pins_bars(self) -> bool {
        self == Self::Bars || self.bar().is_some()
    }
    /// Pages with Undo beside the title. Their picture shows a change
    /// arrive, so the footer stays quiet.
    pub(super) fn undo_on_top(self) -> bool {
        matches!(self, Self::Home | Self::Bars)
    }
    fn icon(self) -> &'static str {
        match self {
            Self::Home => "go-home-symbolic",
            Self::AppearanceMenu => "preferences-color-symbolic",
            Self::DesktopMenu => "preferences-desktop-display-symbolic",
            Self::Overview => "preferences-desktop-display-symbolic",
            Self::WidgetLayout => "object-move-symbolic",
            Self::PendingChanges => "document-save-symbolic",
            Self::Changes => "document-open-recent-symbolic",
            Self::Appearance => "preferences-desktop-wallpaper-symbolic",
            Self::Widgets => "view-grid-symbolic",
            Self::Glance => "preferences-system-time-symbolic",
            Self::Calendar => "x-office-calendar-symbolic",
            Self::Weather => "weather-few-clouds-symbolic",
            Self::Devbox => "utilities-system-monitor-symbolic",
            Self::Clock => "preferences-system-time-symbolic",
            Self::Projects => "folder-symbolic",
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
            Self::Briefing => "view-calendar-day-symbolic",
            Self::QuickLaunch => "view-app-grid-symbolic",
            Self::Scratchpad => "edit-paste-symbolic",
            Self::General => "preferences-system-symbolic",
            Self::DesktopWallpaper => "preferences-desktop-wallpaper-symbolic",
            Self::WeatherEffects => "weather-showers-symbolic",
            Self::EdgeMenu => "view-list-symbolic",
            Self::Desktop
            | Self::Bars
            | Self::DesktopDock
            | Self::DesktopPanel
            | Self::ActivityIsland
            | Self::DesktopAppearance
            | Self::DesktopIcons
            | Self::DesktopProfiles
            | Self::Themes
            | Self::DesktopWindows
            | Self::DesktopWorkspaces
            | Self::DesktopMotion
            | Self::DesktopWindowRules
            | Self::DesktopShortcuts
            | Self::DesktopAutomation
            | Self::Moments
            | Self::AdaptiveLooks
            | Self::Builder => "preferences-desktop-symbolic",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct City {
    name: String,
    latitude: f64,
    longitude: f64,
    #[serde(default)]
    timezone: Option<String>,
    #[serde(default)]
    admin1: String,
    #[serde(default)]
    country: String,
}
impl City {
    fn location(&self) -> Location {
        Location {
            name: self.name.clone(),
            latitude: self.latitude,
            longitude: self.longitude,
            timezone: self
                .timezone
                .clone()
                .filter(|zone| zone.parse::<chrono_tz::Tz>().is_ok()),
        }
    }
    fn region(&self) -> String {
        [self.admin1.as_str(), self.country.as_str()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// Where Stop using Halcyon is: asking first, working, then done with the
/// command that removes the package.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum StopUsing {
    #[default]
    Closed,
    Confirm,
    Working,
    Done {
        restored: bool,
    },
}

/// The command that removes the package, from the packaging docs: the one
/// for this installation, or both when it isn't known.
fn removal_command(channel: Option<updates::UpdateChannel>) -> &'static str {
    use updates::UpdateChannel;
    match channel {
        Some(UpdateChannel::Apt | UpdateChannel::ManualDeb) => "sudo apt remove cosmic-ext-halcyon",
        Some(UpdateChannel::Dnf | UpdateChannel::ManualRpm) => "sudo dnf remove cosmic-ext-halcyon",
        _ => {
            "sudo apt remove cosmic-ext-halcyon   # Pop!_OS\nsudo dnf remove cosmic-ext-halcyon   # Fedora"
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ServiceState {
    running: bool,
    startup: bool,
    /// A manually launched desktop can accept commands while the unit is off.
    standalone: bool,
}

impl ServiceState {
    fn observed(running: bool, startup: bool) -> Self {
        Self {
            running,
            startup,
            standalone: !running && crate::instance::widgets_running(),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppearanceControl {
    Opacity,
    Tint,
    Corners,
    Border,
}
/// Title bar actions; Settings draws the bar itself (see `view`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowControl {
    Drag,
    Menu,
    Maximize,
    Minimize,
    Close,
}
/// Which widget font a list chooses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontTarget {
    Text,
    Clock,
    /// At a glance's own fonts, over the widget fonts.
    GlanceText,
    GlanceClock,
}
#[derive(Debug, Clone, Copy)]
pub enum WeatherOutlookPart {
    Artwork,
    Range,
    Forecast,
}

impl WeatherOutlookPart {
    fn key(self) -> &'static str {
        match self {
            Self::Artwork => "outlook_artwork",
            Self::Range => "outlook_range",
            Self::Forecast => "outlook_forecast",
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    AppSettingsPage(AppSettingsPage),
    Sharing(crate::screen_sharing::Action),
    OpenWidgetStyle,
    ToggleScene,
    ToggleSceneObjects,
    ToggleSampleWindows,
    Inspect(view::inspect::Action),
    /// Open the editor for the selected part of the Home picture.
    HomePart(Page),
    HomeEdit(home_edit::Input),
    EndComparison,
    ContentScrolled(f32),
    GalleryVisible(&'static str),
    Updates(updates::Message),
    Support(support::Message),
    KeyboardFocus(bool),
    RevealFocus,
    Fullscreen,
    ShareUsage(bool),
    UsageSaved(Result<bool, String>),
    OpenPrivacy,
    WidgetDisplay(Option<String>),
    WidgetMonitor(Widget, Option<String>),
    WidgetMonitorHide(Widget, bool),
    MonitorPreview(String),
    IdentifyDisplays,
    ClearDisplayLabels(Vec<window::Id>),
    DisplayIdentities(u64, std::collections::BTreeMap<String, String>),
    DisplayOutput(crate::displays::OutputEvent, crate::displays::WlOutput),
    Wizard(wizard::Message),
    /// Starts first-run setup again (App settings).
    OpenWizard,
    /// The shared color control: suggestions and COSMIC's color picker.
    ColorWell(color_well::Message),
    /// Opens (or, again, closes) a widget font list.
    FontMenu(Option<FontTarget>),
    FontSearch(String),
    FontPage(usize),
    FontCatalogReady(crate::desktop::appearance::catalog::FontCatalog),
    /// A widget font family; `None` returns to the default.
    WidgetFont(FontTarget, Option<String>),
    /// At a glance uses the widget style's surface again.
    GlanceMatchWidgets,
    /// Read-only sample cards never perform desktop actions.
    Preview,
    Tick,
    RefreshService,
    Page(Page),
    /// A flat tab: same place, no Back history.
    FlatPage(Page),
    /// Browse or Saved of the Setups root; both are one list.
    SetupsTab(bool),
    /// Leaves a setup review for its library without discarding the preview.
    BrowseSetups,
    /// Content, Design or Position of the object on screen.
    ObjectTab(navigation::ObjectTab),
    /// Returns to a retained preview.
    ResumeKept(navigation::KeptTarget),
    /// Shows or hides the technical text behind the footer's error.
    ToggleErrorDetails,
    /// Does again what the footer's error says failed.
    FooterRetry,
    /// Undoes one step of the preview on this screen, and nothing else.
    UndoPreviewStep,
    /// Reveals the unresolved values inside the page's preview review.
    ReviewPreviewConflicts,
    NavSelected(cosmic::widget::nav_bar::Id),
    /// Open a root landing without expanding its submenu.
    OpenRoot(Page),
    ExpandSidebarMenu(Page),
    CloseSidebarMenu,
    FocusSidebarItem(cosmic::widget::Id),
    SidebarPage(Page),
    SidebarSection(AppSettingsPage),
    SearchSettings(String),
    SearchFirst,
    SearchResult(navigation::SearchHit),
    RevealSearch(navigation::SearchHit),
    FocusFirstCity,
    FocusSearch,
    /// Closes the innermost open panel, list, explanation or search.
    Escape,
    /// Returns to the named history destination (Alt+Left).
    Back,
    /// Home: preview a built-in look on the Presets page. Nothing applies.
    TryPreset(&'static str),
    /// Check the installed wallpaper files and refresh any waiting review.
    CheckPictures,
    /// Home: open Dock and panel with this bar selected.
    OpenBar(crate::desktop::panels::PanelKind),
    OpenWidgetFinish,
    ToggleAdvanced(Page),
    ToggleHelp(&'static str),
    ToggleSection(&'static str),
    UndoDesktop,
    KeyboardUndo(bool),
    UndoDesktopShown(Option<String>),
    /// Puts back what one older change replaced, from Changes.
    PutBackChange(String),
    ResolveUndoShown(crate::desktop::store::UndoReview, bool),
    /// Closes the review of an Undo that hit newer changes; the Undo stays.
    UndoReviewLater,
    /// Shows or hides a waiting change's values for editing.
    RecoveryEdit(usize, bool),
    RecoveryOpen(usize),
    RecoveryDiscard(usize),
    RecoveryApplyOne(usize),
    RecoveryText(usize, usize, String),
    UndoPreferences,
    Placement(placement::Message),
    PlacementFrame,
    Canvas(canvas::Message),
    EditWidgetLayout(Widget),
    StackWith(Widget, Widget),
    DesktopEditor(desktop::Message),
    BarItemsDue(Instant),
    SystemAppearance(system_appearance::Message),
    /// Icon themes, the pack browser, app icon shape and accent folders.
    IconPacks(icon_packs::Message),
    Profiles(profiles::Message),
    LaunchWorkspace(workspace_launch::Edit),
    Windows(windows::Message),
    Workspaces(workspaces::Message),
    WorkspaceFrame(crate::workspace_feed::Frame),
    SelectIdentity(crate::config::workspaces::Role),
    Identity(crate::config::workspaces::Edit),
    ArrangeIdentity(crate::config::workspaces::Role),
    Motion(motion::Message),
    /// The edge sidebar slides (`true`) or appears at once.
    SidebarSlide(bool),
    SettingsAnimations(bool),
    WindowStyle(crate::config::WindowStyle),
    ShowExplanations(bool),
    /// Shows or hides one explanation under its title.
    Explain(u64),
    ActivityPreference(&'static str, bool),
    ActivityProfile(crate::activity_island::playground::Profile),
    ActivitySample(crate::activity_island::playground::Input),
    ActivityLead(usize),
    /// The island's look: follow the theme, or always dark.
    ActivityStyle(usize),
    /// Sets, or with `None` removes, the island's rule for one listed app.
    ActivityAppRule(usize, Option<crate::activity_island::preferences::AppRule>),
    ReadSystemMotion,
    /// The system's “enable animations”; `None` when it can't be read.
    SystemMotion(u64, Option<bool>),
    WindowRules(window_rules::Message),
    /// The Edge menu page.
    EdgeMenu(edge_menu::Edit),
    Shortcuts(shortcuts::Message),
    Wallpaper(wallpaper::Message),
    Rain(rain::Edit),
    ActionShortcut(shortcuts::Action),
    ChooseWidgetFolder,
    WidgetFolderChosen(Result<Option<std::path::PathBuf>, String>),
    DesktopIcons(desktop_icons::Message),
    Tools(tools::Message),
    Automation(automation::Message),
    AdaptivePreview(
        crate::desktop::profiles::adaptive::Look,
        crate::desktop::profiles::adaptive::Phase,
    ),
    AdaptiveSource(crate::automation::solar::Source),
    Resized(Size),
    Widget(Widget, bool),
    LibrarySearch(String),
    LibraryOnDesktop(bool),
    RefreshInterval(Widget, u64),
    Move(Widget, i32),
    DragStart(Widget),
    DragOver(Widget),
    DragLeave(Widget),
    DragDrop,
    DragCancel,
    Devbox(&'static str, bool),
    DevboxHistory(&'static str, bool),
    DevboxDetails(DevboxSection),
    DevboxReorder(bool),
    /// The kind of the next watched service: unit, system unit, container
    /// or port (0 to 3).
    WatchKind(u8),
    /// Typing the next watched service's name or port.
    WatchName(String),
    WatchAdd,
    WatchRemove(usize),
    GlanceSection(&'static str, bool),
    GlanceTomorrow(bool),
    GlanceStyle(GlanceStyle),
    GlanceDensity(GlanceDensity),
    GlanceOpacity(u8),
    DevboxMove(DevboxSection, i32),
    DevboxDragStart(DevboxSection),
    DevboxDragOver(DevboxSection),
    DevboxDragLeave(DevboxSection),
    ArrangeDesktop,
    /// Home's and search's Arrange widgets: the editor on the desktop
    /// itself, or the one in Settings when the desktop can't open it.
    ArrangeWidgets,
    /// The desktop couldn't open its editor: arrange in Settings instead.
    ArrangeHere(String),
    /// A widget page's Move or resize: the editor on the desktop with this
    /// widget picked, or this page's own when the desktop can't open it.
    ArrangeWidget(Widget),
    /// Highlight only a card the desktop is currently showing.
    LocateWidget(Widget),
    /// The desktop couldn't open its editor for this widget: move it here.
    ArrangeWidgetHere(Widget, String),
    OpenDesktop(&'static str),
    CalendarPrivacy(bool),
    Today(bool),
    Tomorrow(bool),
    /// One of the Calendar display switches, by its configuration key.
    CalendarOption(&'static str, bool),
    /// Which days the Calendar widget lists, by its place in `CALENDAR_DAY_LABELS`.
    CalendarDays(usize),
    Notice(u16),
    SaveNotice,
    Theme(String),
    WidgetColorSource(crate::config::ColorSource),
    DesktopPaletteChanged,
    /// The wallpaper, the bars or the panel's clock changed on disk.
    DesktopChanged,
    /// Time for the System monitor page's next reading, and that reading.
    MonitorDue,
    MonitorRead(Option<Box<crate::app::MonitorReading>>),
    /// The devices connected now, while their page is open.
    Devices(Vec<crate::devices::Device>),
    AppearanceValue(AppearanceControl, u16),
    CompareStyle(Option<profiles::trial::Trial>),
    AppearancePreview(Widget),
    MaterialTarget(crate::materials::Target),
    MaterialChoose(Option<crate::materials::Kind>),
    MaterialAdjust(bool),
    MaterialValue(bool, u8),
    MaterialSave,
    /// Window tone while the slider is held: view state only, drawn in the
    /// preview. Release applies it (see `WindowToneSave`).
    WindowTone(i8),
    WindowToneSave,
    /// Widget corner radius, chosen on Appearance; applies directly.
    WidgetCorners(u16),
    /// One Corners step for windows, widgets and both bars.
    Corners(corners::Step),
    MaterialMotion(bool),
    ContrastAssist(bool),
    LivingTheme(crate::config::living::Effect, bool),
    WidgetSurface(Option<crate::desktop_theme::Surface>),
    ResetThemeSurface(crate::desktop::profiles::Domain),
    SaveAppearance,
    CommitEdits(u64),
    FlushEdits,
    /// The title bar's own buttons and gestures, handled by libcosmic.
    Window(WindowControl),
    AppearancePreset(u8, u16, u8),
    MatchWallpaper(bool),
    // Legacy preference route retained for compatibility regression coverage.
    #[cfg_attr(not(test), allow(dead_code))]
    MatchCosmicColors(bool),
    ClockFormat(bool),
    ClockDate(bool),
    ClockClickThrough(bool),
    ClockAlignment(ClockAlignment),
    ClockScale(u16),
    /// The size drag or arrow keys ended: save the size once.
    ClockScaleCommit,
    /// Back to 100%, saved at once.
    ClockScaleReset,
    ClockScaleSaved(Box<Result<Config, String>>),
    ClockVertical(bool),
    DepthPreviewReady(u64, Option<crate::desktop::wallpaper::media::Pixels>),
    /// The Clock page's stage: the clock on its screen, dragged to move it.
    ClockStage(clock_stage::Edit),
    ClockDepth(bool),
    /// How the scene lights a clock behind the ridge.
    ClockLighting(crate::depth::Lighting),
    /// Opens Wallpaper with Ridge chosen, so the hills can cover the clock.
    UseRidgeWallpaper,
    /// Opens Wallpaper and its picture chooser, for a picture the scene can use.
    ChooseScenePicture,
    /// The scene model and the analysis of your own pictures.
    SceneModel(depth::Scene),
    Moment(moments::Message),
    Recipe(recipes::Message),
    Assisted(assisted::Action),
    Visual(visual::Action),
    OpenRecipe(crate::recipes::Kind),
    Design(design::Message),
    ClockFace(Option<crate::widget_style::resolver::ClockFace>),
    ClockWeight(Option<crate::widget_style::resolver::ClockWeight>),
    ClockItalic(Option<bool>),
    ClockSurface(Option<crate::widget_style::resolver::ClockSurface>),
    /// `true` drops the clock's own font, weight, letter style, type and
    /// background so it follows the look; `false` shows those controls.
    ClockFollowStyle(bool),
    /// The same for Daily overview: its own background and fonts.
    GlanceFollowStyle(bool),
    WeatherDewPoint(bool),
    WeatherFahrenheit(bool),
    WeatherLayout(crate::config::WeatherLayout),
    WeatherOutlookPart(WeatherOutlookPart, bool),
    CityInput(String),
    /// Weather takes the city already chosen for time of day.
    UseScheduleCity,
    EditCity(bool),
    SearchCity,
    SearchCityAfter(u64),
    ClearCitySearch,
    Cities(u64, Result<Vec<City>, String>),
    ChooseCity(usize),
    ScheduleCityInput(String),
    EditScheduleCity(bool),
    SearchScheduleCity,
    SearchScheduleCityAfter(u64),
    ScheduleCities(u64, Result<Vec<City>, String>),
    ChooseScheduleCity(usize),
    FolderInput(String),
    BrowseProjectApps,
    ProjectAppsFound(Instant, Result<Vec<crate::data::ProjectIdentity>, String>),
    FilterProjectApps(String),
    EditProjectApp(String),
    ProjectAppsBack,
    ResetProjectApp,
    ProjectCommandInput(String),
    ChooseProjectLauncher(Option<crate::project_command::Launcher>),
    CancelProjectCommand,
    SaveProjectCommand,
    ProjectResumeEnabled(bool),
    ProjectResumeEditor(String),
    AddFolder,
    BrowseFolder,
    FolderChosen(Result<Option<PathBuf>, String>),
    RemoveFolder(String),
    Desktop(bool),
    Background(bool),
    Startup(bool),
    Service(Result<ServiceState, String>),
    RetrySetupService(u64),
    SetupServiceDone(
        wizard::service::Request,
        Result<(), wizard::service::Failure>,
    ),
    CommandDone(String, Result<(), String>),
    OpenCalendar,
    Calendar(calendar::Message),
    /// Hides the card that offers setup on Home and Widgets.
    SetupDismissed(bool),
    KeepStandardPanel,
    /// Hides the Home card about an update without opening its notes.
    NotesSeen,
    /// Opens a web page a release note names.
    OpenNoteLink(&'static str),
    /// Close the finished setup and open a page for a follow-up task.
    FinishSetupTo(Page),
    /// Opens (true) or closes the Stop using Halcyon steps.
    StopUsing(bool),
    /// Puts the desktop back as it was before Halcyon, then stops the
    /// widgets, now and at sign-in.
    StopUsingConfirm,
    /// The desktop is back (`true`), or there was nothing to put back.
    StopUsingRestored(Result<bool, String>),
    /// Copies the command that removes the package.
    CopyRemoval,
    OpenWeatherSource,
    UndoDesktopRestore(String),
    DesktopRestorePreview,
    DesktopRestorePlanned(Result<crate::desktop::recovery::RestorePlan, String>),
    DesktopRestoreConfirm(bool),
    DesktopRestoreDone(Result<(), String>),
    ExportRecovery,
    RecoveryExported(Result<Option<PathBuf>, String>),
    OpenIslandsGuide,
    CopyIslandsDiagnostics,
    /// COSMIC's own log-out prompt, with its countdown and Cancel.
    SignOut,
    NativeDone(native_jobs::Delivery),
    InstallationChecked(
        u64,
        crate::desktop::islands::Installation,
        desktop::islands::RuntimeStatus,
    ),
    RefreshInstallation,
    RecheckInstallation,
    InstallationPresence(u64, crate::desktop::islands::Installation),
    InstallationReady(u64, crate::desktop::islands::Installation),
    ShowControls,
    Restore(bool),
    Capture,
    Captured(Page, window::Screenshot),
    /// Capture mode only: the last pointer position, so validation tools can
    /// locate the window before sending real pointer input.
    CaptureCursor(cosmic::iced::Point),
}

pub struct Settings {
    sharing: crate::screen_sharing::Mode,
    /// Built-in specimens that have approached the Appearance viewport.
    gallery_visible: std::collections::BTreeSet<&'static str>,
    /// A scroll moves the existing specimen trees without rebuilding them.
    gallery_revision: u64,
    depth_preview: depth::Cache,
    clock_stage: clock_stage::Stage,
    scenes: depth::Scenes,
    rain: rain::State,
    design: design::State,
    moment_preview: crate::moments::Phase,
    adaptive_look: crate::desktop::profiles::adaptive::Look,
    adaptive_phase: crate::desktop::profiles::adaptive::Phase,
    adaptive_source: crate::automation::solar::Source,
    recipe_editor: recipes::Editor,
    assisted: assisted::Panel,
    visual: visual::State,
    moment_base_clock: bool,
    /// The clock's own style controls are open although nothing is set yet.
    clock_custom: bool,
    clock_scale: clock_scale::ScaleEdit,
    /// The same for Daily overview's own background and fonts.
    glance_custom: bool,
    updates: updates::Updates,
    support: support::Support,
    usage_enabled: bool,
    usage_busy: bool,
    usage_error: Option<String>,
    displays: crate::displays::Registry,
    identified_displays: Vec<(window::Id, String)>,
    core: Core,
    page: Page,
    app_settings_page: AppSettingsPage,
    /// Where Back goes: real history, newest last.
    history: Vec<navigation::Route>,
    object_tab: navigation::ObjectTab,
    /// The landing shows the arrangement editor instead of its picture.
    arranging: bool,
    /// The rail's Search shows the search screen before anything is typed.
    search_open: bool,
    /// Set while Back restores a route, or a flat tab changes.
    quiet_navigation: bool,
    /// This page was opened from the sidebar rather than from a link.
    from_sidebar: bool,
    /// What leaving just kept, and how to return to it.
    kept_note: Option<(String, navigation::KeptTarget)>,
    /// The technical text shown under the footer's error; a new error
    /// starts hidden.
    error_details: Option<String>,
    /// What stands behind the footer's own error (`failed`): its technical
    /// text and, where trying again can work, the retry.
    footer_failure: Option<FooterFailure>,
    /// Setup choices wait to be resumed from Recovery.
    setup_kept: bool,
    /// The release notes last seen when Settings opened: What’s new lists
    /// every version after it, even once this visit records the new one.
    notes_seen: Option<String>,
    /// The release notes recorded as seen now; Home's update card reads it.
    notes_recorded: Option<String>,
    collapsed_scenes: Vec<Page>,
    scene_objects_open: bool,
    /// Session-only, shared by Home and the desktop theme review.
    sample_windows: bool,
    library_order: Vec<Widget>,
    library_query: String,
    library_on_desktop: bool,
    /// The part chosen on Home, if any.
    home_part: Option<Page>,
    home_edit: home_edit::State,
    activity_demo: Option<Box<crate::activity_island::playground::Demo>>,
    page_scroll: std::collections::BTreeMap<String, f32>,
    /// First-run setup, shown instead of the pages while it runs.
    wizard: Option<wizard::Wizard>,
    /// A read-only view of an existing draft, never a second draft.
    inspection: Option<view::inspect::Inspection>,
    search_query: String,
    search_selected: Option<navigation::SearchHit>,
    /// The explanation opened with its "?", on the page it belongs to.
    explained: Option<(Page, u64)>,
    advanced_pages: Vec<Page>,
    help_open: Option<&'static str>,
    sidebar_menu: Option<Page>,
    open_sections: std::collections::BTreeSet<&'static str>,
    last_desktop_change: Option<(crate::desktop::Owner, String, String)>,
    /// `last_desktop_change` as Changes lists it: its page and its words.
    last_desktop_summary: Option<crate::desktop::store::activity::Summary>,
    /// The latest change when this window opened; the Undo bar offers only
    /// changes made since, so an old change doesn't follow you around.
    undo_baseline: Option<String>,
    /// The latest change, when Ctrl+Z was pressed on a page that didn't
    /// make it: the footer says where it was instead of doing nothing.
    undo_elsewhere: Option<String>,
    /// The change that kept an unfinished layout on reopening, so the
    /// footer can say so beside its Undo.
    layout_kept: Option<String>,
    /// The color picker that is open, if any; one at a time.
    color_well: Option<color_well::Well>,
    /// The widget font list that is open, and its search.
    font_menu: Option<FontTarget>,
    font_search: String,
    font_page: usize,
    font_loading: bool,
    /// A style or color choice on Appearance waits to be applied: it is
    /// committed as soon as its plan is ready (instant apply, Undo after).
    theme_instant: bool,
    /// The window style on screen, to notice a change from any source.
    shown_window_style: crate::config::WindowStyle,
    style_trial: Option<profiles::trial::Trial>,
    /// A wallpaper choice waiting to apply itself, like `theme_instant`.
    wallpaper_instant: bool,
    /// Families the renderer can draw, read when a font list first opens.
    font_catalog: Option<crate::desktop::appearance::catalog::FontCatalog>,
    #[cfg(test)]
    preference_undo: Option<navigation::PreferenceUndo>,
    gesture_config: Option<serde_json::Value>,
    undo_review: Option<crate::desktop::store::UndoReview>,
    native_property: u64,
    session_drafts: session_drafts::SessionDrafts,
    recovery_sheet: legacy::Recovery,
    desktop_recovery: recovery::DesktopRecovery,
    installation_generation: u64,
    installation_busy: bool,
    installation_retry: bool,
    installation_deadline: Option<std::time::Instant>,
    native_busy: bool,
    native_deferred: std::collections::VecDeque<Message>,
    native_tasks: Vec<Task<Message>>,
    config: Config,
    samples: crate::app::SettingsSamples,
    /// The desktop's latest weather for the chosen city, which the Weather
    /// and Daily overview previews show in place of their sample.
    weather_reading: WeatherReading,
    /// When the calendar previews last read the desktop's saved events, and
    /// for which page, day and account.
    calendar_reading: Option<(CalendarKey, std::time::Instant)>,
    /// This computer's readings for the System monitor preview. `None` in an
    /// isolated run, which shows the sample.
    monitor: Option<crate::app::LiveMonitor>,
    devices: Vec<crate::devices::Device>,
    notice: u16,
    notice_editing: bool,
    material_target: crate::materials::Target,
    material_adjust: bool,
    material_draft: Option<crate::materials::Finish>,
    /// The Window tone the slider is held at, before it applies.
    window_tone_drag: Option<i8>,
    /// The Corners step every surface reads as; `None` when they differ.
    corner_step: Option<corners::Step>,
    material_baseline: Option<crate::materials::Materials>,
    material_native: bool,
    appearance_draft: crate::config::Appearance,
    appearance_preview: Widget,
    appearance_editing: bool,
    appearance_pending: Vec<AppearanceControl>,
    edit_generation: u64,
    save_at: Option<Instant>,
    /// The desktop was asked to hold back its own shortcuts while keys are
    /// recorded (Wayland keyboard-shortcuts-inhibit).
    shortcuts_inhibit: bool,
    city_search: CitySearch,
    schedule_city_search: CitySearch,
    schedule_city_editing: bool,
    schedule_cities: Vec<City>,
    city_editing: bool,
    // A cold “Choose your city” launch must wait for a mapped viewport.
    focus_first_city: bool,
    cities: Vec<City>,
    reorder: Reorder<Widget>,
    devbox_reorder: Reorder<DevboxSection>,
    devbox_reordering: bool,
    /// The watched service being added: its kind (`Message::WatchKind`) and
    /// what was typed, and why the last one wasn't added.
    watch_draft: (u8, String),
    watch_error: Option<String>,
    devbox_details: Vec<DevboxSection>,
    placement: placement::PlacementEditor,
    placement_motion: crate::transition::Movement,
    canvas: Option<canvas::Draft>,
    desktop: desktop::DesktopEditor,
    system_appearance: system_appearance::AppearanceEditor,
    icon_packs: icon_packs::IconPacks,
    profiles: profiles::ProfilesEditor,
    workspace_launch: workspace_launch::State,
    windows: windows::WindowsEditor,
    workspaces: workspaces::WorkspacesEditor,
    workspace_frame: crate::workspace_feed::Frame,
    workspace_role: crate::config::workspaces::Role,
    motion: motion::MotionEditor,
    system_animations: bool,
    /// The system says not to animate (Accessibility › Reduce motion is
    /// on), as read; not just unknown.
    system_reduce_motion: bool,
    motion_generation: u64,
    window_rules: window_rules::WindowRulesEditor,
    edge_menu: edge_menu::EdgeMenuPage,
    shortcuts: shortcuts::ShortcutsEditor,
    wallpaper: wallpaper::WallpaperEditor,
    desktop_icons: desktop_icons::DesktopIconsEditor,
    tools: tools::ToolsEditor,
    automation: automation::AutomationEditor,
    calendar: calendar::Editor,
    folder_input: String,
    project_apps: Option<project_apps::Browser>,
    project_command_input: Option<String>,
    project_launchers: std::cell::OnceCell<Vec<crate::project_command::Launcher>>,
    folder_pending: bool,
    /// The folder chooser failed, so a typed path is offered instead.
    folder_typing: bool,
    service: ServiceState,
    service_known: bool,
    service_unavailable: bool,
    busy: bool,
    status: String,
    error: bool,
    restore_confirm: bool,
    /// Halcyon › Running and startup › Stop using Halcyon, step by step.
    stop_using: StopUsing,
    capture_key: String,
    nav_model: cosmic::widget::nav_bar::Model,
    window: Size,
}

/// The narrowest Settings window. Every page fits it without running past
/// the right edge (`every_page_fits_the_narrowest_window`).
const MIN_WIDTH: f32 = 640.;

fn initial_size() -> Size {
    capture_dir()
        .and_then(|_| std::env::var("DESKTOP_CARDS_SETTINGS_SIZE").ok())
        .and_then(|value| {
            value.split_once('x').and_then(|(w, h)| {
                Some(Size::new(
                    w.parse::<f32>().ok()?.clamp(MIN_WIDTH, 3840.),
                    h.parse::<f32>().ok()?.clamp(600., 2160.),
                ))
            })
        })
        .or_else(|| {
            let view = crate::settings_lifecycle::RestartView::for_current_process()?;
            (!view.maximized).then(|| {
                Size::new(
                    (view.size[0] as f32).clamp(MIN_WIDTH, 7680.),
                    (view.size[1] as f32).clamp(480., 4320.),
                )
            })
        })
        .unwrap_or(Size::new(1020., 800.))
}

/// Set by `run` for the `styles` destination, read once by `init`.
static OPEN_STYLES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Set by `run` for the `help` destination (Halcyon › Help, where help and
/// diagnostics live), read once by `init`.
static OPEN_HELP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// First-run setup, starting from the dock and panel as they are now, or
/// resuming setup left unfinished (with its changes, for Cancel).
fn open_wizard() -> wizard::Wizard {
    crate::usage::counts::setup("opened");
    let store = crate::desktop::DesktopStore::from_env().ok();
    let islands = store
        .as_ref()
        .is_some_and(crate::desktop::profiles::islands_available);
    let bars = store
        .as_ref()
        .map(|store| wizard::Bars::current(store, islands))
        .unwrap_or_else(|| wizard::Bars::starter(islands));
    // A first run starts the cards at sign-in; running setup again starts
    // from how it is now.
    let startup = !Config::load().onboarded || preview() || startup_enabled();
    store
        .as_ref()
        .and_then(|store| wizard::Wizard::resume(store, islands, bars, startup))
        .unwrap_or_else(|| wizard::Wizard::new(islands, bars, startup))
}
/// The desktop's saved weather, as last read for a page and city.
#[derive(Default)]
struct WeatherReading {
    key: Option<(Page, Option<crate::config::Location>)>,
    at: Option<std::time::Instant>,
    snapshot: Option<crate::data::WeatherSnapshot>,
}

type CalendarKey = (Page, chrono::NaiveDate, crate::calendar::Connection);

/// Whether the cards start at sign-in (the user service is enabled).
fn startup_enabled() -> bool {
    std::process::Command::new("/usr/bin/systemctl")
        .args(["--user", "is-enabled", "--quiet", crate::paths::SERVICE])
        .status()
        .is_ok_and(|status| status.success())
}
/// The destination for help and diagnostics, for `--settings`.
pub const HELP_PAGE: &str = "help";
/// Set by `run` for first-run setup (`setup`), read once by `init`.
static OPEN_WIZARD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Home is the normal destination. Only introduce setup on the first
/// visit, or when someone closed the window with a setup in progress.
fn open_setup_at_launch() -> bool {
    let config = Config::load();
    if config.onboarded {
        return false;
    }
    if let Ok(store) = crate::desktop::DesktopStore::from_env() {
        if wizard::Wizard::pending(&store) {
            return true;
        }
        if store.state_dir().join("settings-destination").is_file() {
            return false;
        }
    }
    !config.setup_dismissed && config.appearance.family.is_none()
}

fn remember_settings_page(page: Page) {
    if capture_dir().is_some() && !preview() {
        return;
    }
    if let Ok(store) = crate::desktop::DesktopStore::from_env()
        && let Ok(path) = store.state_file("settings-destination")
        && std::fs::create_dir_all(store.state_dir()).is_ok()
    {
        let _ = crate::config::write_config_text(&path, Some(page.key()));
    }
}

/// A starter theme's cover, compiled in.
pub(crate) fn starter_cover(id: &str) -> Option<cosmic::widget::image::Handle> {
    view::profiles::starter_cover(id)
}
/// A bundled wallpaper by palette name, compiled in at gallery size.
pub(crate) fn bundled_cover(name: &str) -> Option<cosmic::widget::image::Handle> {
    view::profiles::bundled_handle(name)
}

pub fn run(page: &str) -> cosmic::iced::Result {
    let page = if page == "setup" || (page.is_empty() && open_setup_at_launch()) {
        OPEN_WIZARD.store(true, std::sync::atomic::Ordering::Relaxed);
        "home"
    } else {
        page
    };
    // `styles` opens Appearance with every style shown.
    let page = if page == "styles" {
        OPEN_STYLES.store(true, std::sync::atomic::Ordering::Relaxed);
        "themes"
    } else {
        page
    };
    // `help` opens Halcyon on its Help section.
    let page = if page == HELP_PAGE {
        OPEN_HELP.store(true, std::sync::atomic::Ordering::Relaxed);
        "general"
    } else {
        page
    };
    let size = initial_size();
    let limits = if capture_commands() && std::env::var_os("DESKTOP_CARDS_SETTINGS_SIZE").is_some()
    {
        // Native capture fixtures need an exact logical size even when the
        // compositor remembers a previous window geometry.
        cosmic::iced::Limits::NONE
            .min_width(size.width)
            .max_width(size.width)
            .min_height(size.height)
            .max_height(size.height)
    } else {
        cosmic::iced::Limits::NONE
            .min_width(MIN_WIDTH)
            .min_height(480.)
    };
    let settings = cosmic::app::Settings::default()
        .size(size)
        .size_limits(limits)
        .theme(window_style::current(&Config::load()))
        .transparent(false)
        .exit_on_close(true);
    cosmic::app::run::<Settings>(settings, Page::parse(page))
}

impl cosmic::Application for Settings {
    type Executor = cosmic::executor::Default;
    type Flags = Page;
    type Message = Message;
    const APP_ID: &'static str = "io.github.profilaz3.Halcyon";
    fn core(&self) -> &Core {
        &self.core
    }
    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }
    fn init(mut core: Core, page: Page) -> (Self, Task<Message>) {
        core.set_keyboard_nav(false);
        let _native = crate::desktop::islands::Installation::native_view(Default::default());
        // Styles name their fonts; learn which are installed before drawing.
        crate::desktop_theme::load_installed_fonts();
        // The old Day and night style page opens Time of day for widgets.
        let widget_style = page == Page::Moments;
        let mut page = page.canonical();
        // Settings › Restore became Changes; whoever left Settings there
        // comes back to Changes.
        if page == Page::General && navigation::left_in_restore() {
            page = Page::Changes;
            navigation::remember_app_destination(AppSettingsPage::Home);
        }
        let (config, design) = design::State::initialize();
        let shown_window_style = config.window_style;
        let wizard = OPEN_WIZARD
            .swap(false, std::sync::atomic::Ordering::Relaxed)
            .then_some(())
            .filter(|_| config.design_problem.is_none())
            .map(|_| open_wizard());
        crate::usage::start_status();
        crate::usage::counts::page(page.usage_key());
        let usage = crate::usage::preference();
        let mut app = Self {
            depth_preview: Default::default(),
            clock_stage: Default::default(),
            scenes: Default::default(),
            rain: Default::default(),
            design,
            moment_preview: crate::moments::Phase::Day,
            adaptive_look: Default::default(),
            adaptive_phase: Default::default(),
            adaptive_source: Default::default(),
            recipe_editor: recipes::Editor::loaded(),
            assisted: assisted::Panel::default(),
            visual: visual::State::default(),
            sharing: crate::screen_sharing::Mode::current(),
            moment_base_clock: false,
            clock_custom: false,
            clock_scale: Default::default(),
            glance_custom: false,
            updates: updates::Updates::default(),
            support: support::Support::default(),
            usage_enabled: usage.as_ref().copied().unwrap_or(false),
            usage_error: usage.err(),
            usage_busy: false,
            displays: Default::default(),
            identified_displays: Vec::new(),
            core,
            page,
            wizard,
            inspection: None,
            search_query: String::new(),
            search_selected: None,
            explained: None,
            advanced_pages: Vec::new(),
            help_open: None,
            sidebar_menu: None,
            // `--settings styles` opens Appearance with every style shown.
            open_sections: if page == Page::Themes
                && OPEN_STYLES.swap(false, std::sync::atomic::Ordering::Relaxed)
            {
                ["appearance-all-styles"].into()
            } else {
                Default::default()
            },
            last_desktop_change: None,
            last_desktop_summary: None,
            undo_baseline: navigation::latest_desktop_change().map(|(_, _, id)| id),
            undo_elsewhere: None,
            layout_kept: None,
            color_well: None,
            font_menu: None,
            font_search: String::new(),
            font_page: 0,
            font_loading: false,
            theme_instant: false,
            shown_window_style,
            style_trial: None,
            wallpaper_instant: false,
            font_catalog: None,
            #[cfg(test)]
            preference_undo: None,
            gesture_config: None,
            undo_review: None,
            native_property: 0,
            session_drafts: session_drafts::SessionDrafts::default(),
            recovery_sheet: legacy::Recovery::load(),
            desktop_recovery: recovery::DesktopRecovery::default(),
            installation_generation: 0,
            installation_busy: false,
            installation_retry: false,
            installation_deadline: None,
            native_busy: false,
            native_deferred: Default::default(),
            native_tasks: Vec::new(),
            notice: config.meeting_notice_minutes.clamp(1, 60) as u16,
            material_target: Default::default(),
            material_adjust: false,
            material_draft: None,
            window_tone_drag: None,
            corner_step: None,
            material_baseline: None,
            material_native: false,
            appearance_draft: config.appearance.clone(),
            appearance_preview: Widget::Weather,
            app_settings_page: if page == Page::General
                && OPEN_HELP.swap(false, std::sync::atomic::Ordering::Relaxed)
            {
                AppSettingsPage::Help
            } else {
                navigation::app_destination()
            },
            history: Vec::new(),
            object_tab: Default::default(),
            arranging: false,
            search_open: false,
            quiet_navigation: false,
            from_sidebar: true,
            kept_note: None,
            error_details: None,
            footer_failure: None,
            setup_kept: false,
            notes_seen: release_notes::seen(),
            notes_recorded: release_notes::seen(),
            collapsed_scenes: Vec::new(),
            gallery_visible: Default::default(),
            gallery_revision: 0,
            scene_objects_open: false,
            sample_windows: false,
            library_order: Vec::new(),
            library_query: String::new(),
            library_on_desktop: false,
            home_part: None,
            home_edit: home_edit::State::default(),
            activity_demo: None,
            page_scroll: Default::default(),
            nav_model: navigation::model(page),
            appearance_editing: false,
            appearance_pending: Vec::new(),
            edit_generation: 0,
            save_at: None,
            shortcuts_inhibit: false,
            city_search: CitySearch::default(),
            schedule_city_search: CitySearch::default(),
            schedule_city_editing: false,
            schedule_cities: Vec::new(),
            city_editing: false,
            focus_first_city: page == Page::Weather && config.location.is_none(),
            placement: placement::PlacementEditor::new(&config),
            placement_motion: Default::default(),
            canvas: None,
            desktop: desktop::DesktopEditor::default(),
            system_appearance: system_appearance::AppearanceEditor::default(),
            icon_packs: icon_packs::IconPacks::default(),
            profiles: profiles::ProfilesEditor::default(),
            workspace_launch: Default::default(),
            windows: windows::WindowsEditor::default(),
            workspaces: workspaces::WorkspacesEditor::default(),
            workspace_frame: Default::default(),
            workspace_role: crate::config::workspaces::Role::Work,
            motion: motion::MotionEditor::default(),
            system_animations: false,
            system_reduce_motion: false,
            motion_generation: 0,
            window_rules: window_rules::WindowRulesEditor::default(),
            edge_menu: edge_menu::EdgeMenuPage::default(),
            shortcuts: shortcuts::ShortcutsEditor::default(),
            wallpaper: wallpaper::WallpaperEditor::default(),
            desktop_icons: desktop_icons::DesktopIconsEditor::default(),
            tools: tools::ToolsEditor::default(),
            automation: automation::AutomationEditor::default(),
            samples: crate::app::SettingsSamples::new(&config),
            weather_reading: WeatherReading::default(),
            calendar_reading: None,
            monitor: (!crate::tools::preview()).then(Default::default),
            devices: Vec::new(),
            config,
            notice_editing: false,
            cities: Vec::new(),
            reorder: Reorder::new(),
            devbox_reorder: Reorder::new(),
            devbox_reordering: false,
            watch_draft: (0, String::new()),
            watch_error: None,
            devbox_details: Vec::new(),
            calendar: calendar::Editor::default(),
            folder_input: String::new(),
            project_apps: None,
            project_command_input: None,
            project_launchers: Default::default(),
            folder_pending: false,
            folder_typing: false,
            service: ServiceState::default(),
            service_known: false,
            service_unavailable: false,
            busy: false,
            status: page.save_hint().into(),
            error: false,
            restore_confirm: false,
            stop_using: StopUsing::Closed,
            capture_key: String::new(),
            window: initial_size(),
        };
        app.refresh_latest_change();
        app.automation.widget_mode = widget_style.then_some(true);
        app.set_header_title("Halcyon".into());
        // With frosted windows, libcosmic's title bar has no color of its own:
        // the compositor's blur shows through it, unlike the opaque pages, and
        // flickers as the desktop underneath redraws. Settings draws the bar
        // on its own opaque surface instead, and needs no window blur.
        app.core.window.show_headerbar = false;
        app.core.window.content_container = false;
        app.core
            // Settings and its popups do not request native backdrop effects.
            .set_auto_blur(Default::default());
        let title = app
            .core
            .main_window_id()
            .map(|id| app.set_window_title("Halcyon".into(), id))
            .unwrap_or_else(Task::none);
        let service = if observes_widgets(page) {
            service_task()
        } else {
            Task::none()
        };
        // Setup draws the dock and panel as they are, with their applets.
        if app.wizard.is_some() {
            app.desktop.read_for_preview();
        }
        if page == Page::Appearance && !app.native_worker_needed() {
            app.material_native = crate::desktop::actions::history_store()
                .is_ok_and(|s| crate::desktop::materials::native_support(&s));
        }
        // Windows shows window corners and outline from the same draft;
        // Home and the island's page draw that window too.
        if matches!(
            page,
            Page::DesktopAppearance | Page::DesktopWindows | Page::Home | Page::ActivityIsland
        ) {
            app.system_appearance.open();
        }
        if matches!(
            page,
            Page::AppearanceMenu | Page::DesktopProfiles | Page::Themes | Page::AdaptiveLooks
        ) {
            app.profiles.open();
        }
        if matches!(
            page,
            Page::DesktopAutomation
                | Page::Desktop
                | Page::DesktopProfiles
                | Page::AdaptiveLooks
                | Page::Moments
        ) {
            app.automation.open();
        }
        if page == Page::Themes {
            app.wallpaper.open();
            app.system_appearance.open();
        }
        if page.edits_wallpaper() {
            app.rain.refresh_weather(&app.config);
        }
        if page == Page::AdaptiveLooks {
            app.adaptive_source = if app.automation.solar.weather_enabled {
                crate::automation::solar::Source::Weather
            } else {
                crate::automation::solar::Source::Manual
            };
            app.profiles
                .update(profiles::Message::Select(profiles::Selection::Preset(
                    app.adaptive_look.id(app.adaptive_phase),
                )));
        }
        app.setup_kept = app.wizard.is_none()
            && crate::desktop::DesktopStore::from_env()
                .is_ok_and(|store| wizard::Wizard::pending(&store));
        app.restore_session_drafts();
        if let Some(kind) = navigation::preview_kind(page) {
            let _ = app.profiles.enter(kind);
        }
        app.order_library();
        app.arranging = app.canvas.is_some() && page == Page::Overview;
        let page_editor = app.open_page_editor(page);
        app.sync_activity_demo();
        app.sync_home_picture(page, true);
        let media = app.media_tasks();
        let icons = if page == Page::DesktopAppearance {
            app.open_icon_packs()
        } else {
            Task::none()
        };
        let tools = page
            .tool()
            .map(|tool| app.tools.open(tool, &app.config))
            .unwrap_or_else(Task::none);
        let calendar = if page == Page::Calendar {
            app.calendar.check(false)
        } else {
            Task::none()
        };
        let motion = app.handle(Message::ReadSystemMotion);
        app.desktop_recovery.refresh();
        let installation = app.handle(Message::RefreshInstallation);
        // The sidebar's Changes entry shows today's count from the start.
        let support = app.load_support();
        app.updates.restart.view = crate::settings_lifecycle::RestartView::for_current_process();
        (
            app,
            Task::batch([
                title,
                service,
                page_editor,
                media,
                icons,
                tools,
                calendar,
                motion,
                installation,
                support,
            ]),
        )
    }
    fn subscription(&self) -> Subscription<Message> {
        let paths = Config::path()
            .into_iter()
            .chain(Config::path().map(|p| crate::design::storage::path(&p)))
            .chain(settings_command_path())
            .chain(crate::usage::path())
            .chain(crate::layout_state::path())
            .chain(crate::tools::notes::path())
            .chain(crate::calendar::account_path())
            .chain(crate::calendar::client_path())
            .chain(crate::tools::focus::Session::path())
            // A new weather reading updates Match the weather's state.
            .chain(crate::data::WeatherSnapshot::path())
            .collect();
        let mut subscriptions = vec![
            cosmic::iced::event::listen_with(|event, _, _| match event {
                cosmic::iced::Event::PlatformSpecific(
                    cosmic::iced::event::PlatformSpecific::Wayland(
                        cosmic::iced::event::wayland::Event::Output(event, handle),
                    ),
                ) => Some(Message::DisplayOutput(event, handle)),
                _ => None,
            }),
            crate::screen_sharing::subscription()
                .map(|_| Message::Sharing(crate::screen_sharing::Action::Refresh)),
            crate::watch::files(paths).map(|_| Message::Tick),
            window::resize_events().map(|(_, size)| Message::Resized(size)),
            self.config
                .color_subscription()
                .map(|_| Message::DesktopPaletteChanged),
            self.restart_subscription(),
        ];
        if self.page.edits_wallpaper()
            && (self
                .wallpaper
                .effect()
                .unwrap_or(&self.config.rain)
                .wanted()
                || self.rain.preview)
        {
            subscriptions.push(
                crate::rain::lifecycle::watch().map(|s| Message::Rain(rain::Edit::Lifecycle(s))),
            );
        }
        if !self.sharing.enabled
            && self
                .wizard
                .as_ref()
                .is_some_and(|w| w.step == wizard::Step::Arrange)
        {
            subscriptions.push(cosmic::iced::event::listen_with(|event, status, _| {
                wizard::widget_input(event, status).map(Message::Wizard)
            }));
        }
        if let Some(dir) = dirs::config_dir() {
            subscriptions.push(
                crate::watch::read_only_files(vec![
                    dir.join("dconf/user"),
                    dir.join("dconf/cosmic"),
                ])
                .map(|_| Message::ReadSystemMotion),
            );
        }
        if self.page == Page::DesktopShortcuts && self.shortcuts.recording() {
            // Whether the desktop holds its own shortcuts back for the recorder.
            subscriptions.push(cosmic::iced::event::listen_with(|event, _, _| {
                use cosmic::iced::event::{PlatformSpecific, wayland};
                match event {
                    cosmic::iced::Event::PlatformSpecific(PlatformSpecific::Wayland(
                        wayland::Event::ShortcutsInhibited(on),
                    )) => Some(Message::Shortcuts(shortcuts::Message::Inhibited(on))),
                    _ => None,
                }
            }));
        }
        if !(self.page == Page::DesktopShortcuts && self.shortcuts.recording()) {
            if self.escape_closes() == Some(escape::Closes::Search) && self.inspection.is_none() {
                subscriptions.push(cosmic::iced::event::listen_with(
                    escape::captured_search_key,
                ));
            }
            subscriptions.push(cosmic::iced::event::listen_with(|event, status, _| {
                use cosmic::iced::{Event, keyboard};
                match event {
                    Event::Keyboard(keyboard::Event::KeyPressed {
                        key: keyboard::Key::Character(key),
                        modifiers,
                        repeat: false,
                        ..
                    }) if modifiers == (keyboard::Modifiers::CTRL | keyboard::Modifiers::SHIFT)
                        && key.eq_ignore_ascii_case("s") =>
                    {
                        Some(Message::Sharing(crate::screen_sharing::Action::Toggle))
                    }
                    Event::Window(window::Event::Focused) => Some(Message::RefreshInstallation),
                    Event::Window(window::Event::Unfocused) => Some(Message::Visual(visual::Action::CancelGesture)),
                    Event::A11y(..) if status == cosmic::iced::event::Status::Captured => {
                        Some(Message::RevealFocus)
                    }
                    Event::Keyboard(keyboard::Event::KeyPressed {
                        key: keyboard::Key::Named(keyboard::key::Named::Tab),
                        modifiers,
                        ..
                    }) if !modifiers.control()
                        && status == cosmic::iced::event::Status::Ignored =>
                    {
                        Some(Message::KeyboardFocus(modifiers.shift()))
                    }
                    Event::Keyboard(keyboard::Event::KeyPressed {
                        key: keyboard::Key::Named(keyboard::key::Named::F11),
                        ..
                    }) if status == cosmic::iced::event::Status::Ignored => {
                        Some(Message::Fullscreen)
                    }
                    Event::Keyboard(keyboard::Event::KeyPressed {
                        key: keyboard::Key::Character(ref key),
                        modifiers,
                        ..
                    }) if modifiers.control()
                        && key.eq_ignore_ascii_case("z")
                        && status == cosmic::iced::event::Status::Ignored =>
                    {
                        Some(Message::KeyboardUndo(modifiers.shift()))
                    }
                    Event::Keyboard(keyboard::Event::KeyPressed {
                        key: keyboard::Key::Character(key),
                        modifiers,
                        ..
                    }) if modifiers.control() && key.eq_ignore_ascii_case("f") => {
                        Some(Message::FocusSearch)
                    }
                    Event::Keyboard(keyboard::Event::KeyPressed {
                        key: keyboard::Key::Named(keyboard::key::Named::ArrowLeft),
                        modifiers,
                        ..
                    }) if modifiers.alt() => Some(Message::Back),
                    Event::Keyboard(keyboard::Event::KeyPressed {
                        key: keyboard::Key::Named(keyboard::key::Named::Escape),
                        repeat: false,
                        ..
                    }) if status == cosmic::iced::event::Status::Ignored => Some(Message::Escape),
                    _ => None,
                }
            }));
        }
        if let Some(due) = self
            .desktop
            .items_due
            .filter(|_| !self.desktop.drag.active())
        {
            // Held Dock or Panel item edits apply together after a pause.
            subscriptions.push(
                crate::schedule::wake_at(due)
                    .with(due)
                    .map(|(due, _)| Message::BarItemsDue(due)),
            );
        }
        if let Some(deadline) = self.save_at {
            let generation = self.edit_generation;
            subscriptions.push(
                crate::schedule::wake_at(deadline)
                    .with(generation)
                    .map(|(generation, _)| Message::CommitEdits(generation)),
            );
        }
        if let Some(deadline) = self.city_search.deadline {
            subscriptions.push(
                crate::schedule::wake_at(deadline)
                    .with(self.city_search.generation)
                    .map(|(generation, _)| Message::SearchCityAfter(generation)),
            );
        }
        if let Some(deadline) = self.schedule_city_search.deadline {
            subscriptions.push(
                crate::schedule::wake_at(deadline)
                    .with(("schedule-city", self.schedule_city_search.generation))
                    .map(|((_, generation), _)| Message::SearchScheduleCityAfter(generation)),
            );
        }
        if self.edge_menu.reorder.source.is_some() {
            subscriptions.push(cosmic::iced::event::listen_with(
                |event, _, _| match event {
                    cosmic::iced::Event::Mouse(cosmic::iced::mouse::Event::ButtonReleased(
                        cosmic::iced::mouse::Button::Left,
                    )) => Some(Message::EdgeMenu(edge_menu::Edit::DragDrop)),
                    cosmic::iced::Event::Mouse(cosmic::iced::mouse::Event::CursorLeft)
                    | cosmic::iced::Event::Window(window::Event::Unfocused)
                    | cosmic::iced::Event::Keyboard(cosmic::iced::keyboard::Event::KeyPressed {
                        key:
                            cosmic::iced::keyboard::Key::Named(
                                cosmic::iced::keyboard::key::Named::Escape,
                            ),
                        ..
                    }) => Some(Message::EdgeMenu(edge_menu::Edit::DragCancel)),
                    _ => None,
                },
            ));
        }
        if self.reorder.source.is_some() || self.devbox_reorder.source.is_some() {
            subscriptions.push(cosmic::iced::event::listen_with(
                |event, _, _| match event {
                    cosmic::iced::Event::Mouse(cosmic::iced::mouse::Event::ButtonReleased(
                        cosmic::iced::mouse::Button::Left,
                    )) => Some(Message::DragDrop),
                    cosmic::iced::Event::Mouse(cosmic::iced::mouse::Event::CursorLeft)
                    | cosmic::iced::Event::Window(window::Event::Unfocused)
                    | cosmic::iced::Event::Keyboard(cosmic::iced::keyboard::Event::KeyPressed {
                        key:
                            cosmic::iced::keyboard::Key::Named(
                                cosmic::iced::keyboard::key::Named::Escape,
                            ),
                        ..
                    }) => Some(Message::DragCancel),
                    _ => None,
                },
            ));
        }
        if self.visual.compare {
            // Release may be captured by another control after a pointer
            // leaves the button, or by the compositor during a touch drag.
            subscriptions.push(cosmic::iced::event::listen_with(|event, _, _| {
                use cosmic::iced::{Event, mouse, touch};
                match event {
                    Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left) | mouse::Event::CursorLeft)
                    | Event::Touch(touch::Event::FingerLifted { .. } | touch::Event::FingerLost { .. })
                    | Event::Window(window::Event::Unfocused) => Some(Message::EndComparison),
                    _ => None,
                }
            }));
        }
        if self.home_edit.grab.is_some() {
            subscriptions.push(cosmic::iced::event::listen_with(|event, status, _| {
                use cosmic::iced::{Event, mouse};
                match event {
                    Event::Mouse(mouse::Event::CursorLeft) | Event::Window(window::Event::Unfocused) =>
                        Some(Message::HomeEdit(home_edit::Input::Cancel)),
                    Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                        if status == cosmic::iced::event::Status::Ignored =>
                        Some(Message::HomeEdit(home_edit::Input::Cancel)),
                    _ => None,
                }
            }));
        }
        if !self.sharing.enabled && self.placement_active() {
            subscriptions.push(cosmic::iced::event::listen_with(|event, status, _| {
                placement::input(event, status).map(Message::Placement)
            }));
        }
        if !self.sharing.enabled && self.clock_stage_open() {
            subscriptions.push(cosmic::iced::event::listen_with(|event, status, _| {
                clock_stage::arrow_input(event, status).map(Message::ClockStage)
            }));
        }
        if self.clock_stage.dragging() {
            subscriptions.push(cosmic::iced::event::listen_with(|event, status, _| {
                clock_stage::drag_input(event, status).map(Message::ClockStage)
            }));
            subscriptions.push(
                cosmic::iced::time::every(Duration::from_millis(100))
                    .map(|_| Message::ClockStage(clock_stage::Edit::Settle)),
            );
        }

        if !self.sharing.enabled && self.desktop.arranging() {
            // Only an active edit lease reads transient native drag results.
            subscriptions.push(
                cosmic::iced::time::every(std::time::Duration::from_millis(200)).map(|_| {
                    Message::DesktopEditor(desktop::Message::Islands(desktop::islands::Edit::Sync))
                }),
            );
            subscriptions.push(cosmic::iced::event::listen_with(|event, _, _| {
                if matches!(
                    event,
                    cosmic::iced::Event::Keyboard(cosmic::iced::keyboard::Event::KeyPressed {
                        key: cosmic::iced::keyboard::Key::Named(
                            cosmic::iced::keyboard::key::Named::Escape
                        ),
                        ..
                    })
                ) {
                    Some(Message::DesktopEditor(desktop::Message::Islands(
                        desktop::islands::Edit::Cancel,
                    )))
                } else {
                    None
                }
            }));
        }
        if self.page.shows_desktop() {
            let mut paths = self.desktop.watch_paths();
            paths.extend_from_slice(self.profiles.home_files());
            if !paths.is_empty() {
                subscriptions.push(
                    crate::watch::read_only_files(paths).map(|_| Message::DesktopChanged),
                );
            }
        }
        if self.page.edits_bars() {
            // The picture's clock keeps time with the panel's.
            let every = if self.desktop.catalog.clock.seconds { 1 } else { 10 };
            subscriptions.push(
                cosmic::iced::time::every(Duration::from_secs(every)).map(|_| Message::Preview),
            );
            if self.desktop.drag.active() {
                subscriptions.push(cosmic::iced::event::listen_with(|event, _, _| {
                    use cosmic::iced::{Event, keyboard, mouse};
                    let message = match event {
                        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                            // Visible zones handle valid releases themselves.
                            // Scrollables can suppress mouse-area exits when the
                            // pointer leaves their viewport; hover is not proof
                            // of a valid drop location.
                            desktop::Message::DragCancel
                        }
                        Event::Mouse(mouse::Event::CursorLeft)
                        | Event::Window(window::Event::Unfocused)
                        | Event::Keyboard(keyboard::Event::KeyPressed {
                            key: keyboard::Key::Named(keyboard::key::Named::Escape),
                            ..
                        }) => desktop::Message::DragCancel,
                        _ => return None,
                    };
                    Some(Message::DesktopEditor(message))
                }));
            }
        }
        if self.page == Page::DesktopAppearance {
            let paths = self.system_appearance.watch_paths();
            if !paths.is_empty() {
                subscriptions.push(
                    crate::watch::files(paths)
                        .map(|_| Message::SystemAppearance(system_appearance::Message::Refresh)),
                );
            }
        }
        if self.page == Page::DesktopWindows {
            let paths = self.windows.watch_paths();
            if !paths.is_empty() {
                subscriptions.push(
                    crate::watch::files(paths).map(|_| Message::Windows(windows::Message::Refresh)),
                );
            }
        }
        // Workspaces is edited on the Windows page.
        if matches!(self.page, Page::DesktopWindows | Page::DesktopWorkspaces) {
            if self.config.workspace_identities.enabled {
                subscriptions.push(crate::workspace_feed::watch().map(Message::WorkspaceFrame));
            }
            let paths = self.workspaces.watch_paths();
            if !paths.is_empty() {
                subscriptions.push(
                    crate::watch::files(paths)
                        .map(|_| Message::Workspaces(workspaces::Message::Refresh)),
                );
            }
        }
        if self.page == Page::DesktopWindowRules {
            let paths = self.window_rules.watch_paths();
            if !paths.is_empty() {
                subscriptions.push(
                    crate::watch::files(paths)
                        .map(|_| Message::WindowRules(window_rules::Message::Refresh)),
                );
            }
        }
        if self.page.edits_wallpaper() {
            let paths = self.wallpaper.watch_paths();
            if !paths.is_empty() {
                subscriptions.push(
                    crate::watch::read_only_files(paths)
                        .map(|_| Message::Wallpaper(wallpaper::Message::Refresh)),
                );
            }
        }
        if self.page == Page::DesktopIcons {
            let paths = self.desktop_icons.watch_paths();
            if !paths.is_empty() {
                subscriptions.push(
                    crate::watch::files(paths)
                        .map(|_| Message::DesktopIcons(desktop_icons::Message::Refresh)),
                );
            }
        }
        // Always watched: the sidebar's Changes entry counts today's changes.
        if let Some(store) = self
                .support
                .local
                .store
                .as_ref()
                .or_else(|| self.desktop.store())
        {
            subscriptions.push(
                crate::watch::read_only_files(vec![
                    store.recent_change_path(),
                    crate::automation::path(store, crate::automation::FILE),
                    crate::automation::path(store, crate::automation::STATE_FILE),
                ])
                .map(|_| Message::Support(support::Message::Changed)),
            );
        }
        if matches!(
            self.page,
            Page::DesktopAutomation | Page::AdaptiveLooks | Page::Moments
        ) {
            let paths = self.automation.watch_paths();
            if !paths.is_empty() {
                subscriptions.push(
                    crate::watch::files(paths)
                        .map(|_| Message::Automation(automation::Message::Refresh)),
                );
            }
            // Displays come and go, and "today"/"tomorrow" move on.
            subscriptions.push(
                cosmic::iced::time::every(Duration::from_secs(15))
                    .map(|_| Message::Automation(automation::Message::Refresh)),
            );
        }
        if self.page == Page::DesktopShortcuts || self.page.shows_bindings() {
            let paths = self.shortcuts.watch_paths();
            if !paths.is_empty() {
                subscriptions.push(
                    crate::watch::files(paths)
                        .map(|_| Message::Shortcuts(shortcuts::Message::Refresh)),
                );
            }
        }
        if let Some(every) = self.service_refresh() {
            subscriptions.push(cosmic::iced::time::every(every).map(|_| Message::RefreshService));
        }
        // The preview uses the same seek notifications as the desktop card.
        if self.page == Page::Music {
            subscriptions.push(crate::tools::music::watch().map(|feed| {
                Message::Tools(tools::Message::Players(match feed {
                    crate::tools::music::Feed::Players(players) => Ok(players),
                    crate::tools::music::Feed::Unavailable(error) => Err(error),
                }))
            }));
        }
        if self.page == Page::Devices {
            subscriptions.push(crate::devices::subscription().map(Message::Devices));
        }
        if self.page == Page::Devbox && self.monitor.is_some() {
            subscriptions.push(
                cosmic::iced::time::every(Duration::from_secs(2)).map(|_| Message::MonitorDue),
            );
        }
        // The preview reads the tiles' files again while their page is open.
        if self.page == Page::Tiles && !self.config.tiles.tiles.is_empty() {
            subscriptions.push(cosmic::iced::time::every(Duration::from_secs(10)).map(|_| {
                Message::Tools(tools::Message::Tile(tools::tile_editor::Message::Refresh))
            }));
        }
        // A live preview redraws once a second while it counts.
        if (self.page == Page::Focus && self.tools.focus.running())
            || (self.page == Page::Music
                && self.config.music.show_progress
                && self.config.music.visualizer.circle == crate::tools::visualizer::Circle::Off
                && self.tools.playing(&self.config))
        {
            subscriptions.push(
                cosmic::iced::time::every(Duration::from_secs(1))
                    .map(|_| Message::Tools(tools::Message::Redraw)),
            );
        }
        // Typing saves itself when it pauses, also after leaving Notes.
        if self.tools.autosave_pending() {
            subscriptions.push(
                cosmic::iced::time::every(Duration::from_millis(500))
                    .map(|_| Message::Tools(tools::Message::NoteAutosave)),
            );
        }
        if capture_dir().is_some() {
            subscriptions
                .push(cosmic::iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick));
            subscriptions.push(cosmic::iced::event::listen_with(
                |event, _, _| match event {
                    cosmic::iced::Event::Mouse(cosmic::iced::mouse::Event::CursorMoved {
                        position,
                    }) => Some(Message::CaptureCursor(position)),
                    _ => None,
                },
            ));
        }
        if self.placement_motion.active() {
            subscriptions.push(cosmic::iced::time::every(Duration::from_millis(16))
                .map(|_| Message::PlacementFrame));
        }
        // On a cold launch a focus operation in init can reach the renderer
        // before the window exists. Listen only until the first frame.
        if self.focus_first_city {
            subscriptions.push(window::frames().map(|_| Message::FocusFirstCity));
        }
        Subscription::batch(subscriptions)
    }
    fn view_window(&self, id: window::Id) -> Element<'_, Message> {
        if self.sharing.enabled {
            return cosmic::widget::space().into();
        }
        if let Some((_, label)) = self
            .identified_displays
            .iter()
            .find(|(known, _)| *known == id)
        {
            return cosmic::widget::container(cosmic::widget::text::title3(label.clone()))
                .padding(20)
                .class(cosmic::theme::Container::Card)
                .into();
        }
        cosmic::widget::text::body("").into()
    }
    fn view(&self) -> Element<'_, Message> {
        use cosmic::Apply;
        let core = &self.core;
        let focused = core
            .focus_chain()
            .iter()
            .any(|id| Some(*id) == core.main_window_id());
        let maximized = core.window.is_maximized;
        let sharp = core.window.sharp_corners;
        let control = Message::Window;
        let mut header = cosmic::widget::header_bar()
            .title(core.window.header_title.as_str())
            .focused(focused)
            .maximized(maximized)
            .sharp_corners(sharp)
            .on_drag(control(WindowControl::Drag))
            .on_right_click(control(WindowControl::Menu))
            .on_double_click(control(WindowControl::Maximize));
        // The stock titlebar buttons have icons but no accessible names.
        // Keep COSMIC's order, sizing, styling and visibility preferences.
        let action = |icon: &'static str, name: &'static str, command| {
            cosmic::widget::button::icon(cosmic::widget::icon::from_name(icon))
                .name(name)
                .padding(8)
                .class(cosmic::theme::Button::HeaderBar)
                .selected(focused)
                .icon_size(16)
                .on_press(control(command))
        };
        if !self.sharing.enabled {
            let shield = cosmic::widget::button::icon(cosmic::widget::icon::from_name(
                "security-high-symbolic",
            ))
            .name("Start screen sharing mode")
            .id("sharing-shield".into())
            .padding(8)
            .icon_size(16)
            .class(cosmic::theme::Button::HeaderBar)
            .on_press(Message::Sharing(crate::screen_sharing::Action::Set(true)));
            header = header.start(crate::tip::tip(
                shield,
                "Hide private Halcyon content · Ctrl+Shift+S",
            ));
        }
        if cosmic::config::show_minimize() {
            header = header.end(action(
                "window-minimize-symbolic",
                "Minimize",
                WindowControl::Minimize,
            ));
        }
        if cosmic::config::show_maximize() {
            let (icon, name) = if maximized {
                ("window-restore-symbolic", "Restore window")
            } else {
                ("window-maximize-symbolic", "Maximize")
            };
            header = header.end(action(icon, name, WindowControl::Maximize));
        }
        let header = header.end(action(
            "window-close-symbolic",
            "Close window",
            WindowControl::Close,
        ));
        let page = shortcuts::recording_view(
            self.settings_view(),
            !self.sharing.enabled
                && self.page == Page::DesktopShortcuts
                && self.shortcuts.recording(),
        );
        cosmic::widget::column::with_children(vec![header.into(), page])
            .apply(cosmic::widget::container)
            .width(Length::Fill)
            .height(Length::Fill)
            .class(cosmic::theme::Container::custom(
                move |theme: &cosmic::Theme| {
                    let cosmic = theme.cosmic();
                    let base: cosmic::iced::Color =
                        cosmic.background(theme.transparent).base.into();
                    // Inside libcosmic's 1px window border, with its corners.
                    // Square ones mean the compositor cuts the window itself.
                    let radius = if sharp {
                        0.
                    } else {
                        let r = cosmic.radius_s()[0];
                        (if r < 4. { r } else { r + 4. } - 1.).max(0.)
                    };
                    cosmic::iced::widget::container::Style {
                        background: Some(cosmic::iced::Background::Color(cosmic::iced::Color {
                            a: 1.,
                            ..base
                        })),
                        text_color: Some(cosmic.background(theme.transparent).on.into()),
                        border: cosmic::iced::Border {
                            radius: radius.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                },
            ))
            .into()
    }
    fn system_theme_update(
        &mut self,
        _keys: &[&'static str],
        theme: &cosmic::cosmic_theme::Theme,
    ) -> Task<Message> {
        // libcosmic follows COSMIC by itself only while its own theme shows.
        match self.config.window_style {
            crate::config::WindowStyle::Cosmic => Task::none(),
            crate::config::WindowStyle::Softer => {
                self.show_window_theme(window_style::softer(theme))
            }
        }
    }
    fn on_app_exit(&mut self) -> Option<Message> {
        self.updates.cancel();
        // Held item edits apply first; Close applies them, then closes.
        if self.native_busy
            || self.tools.saving()
            || (self.desktop.items_held() && self.page.edits_bars())
        {
            return Some(Message::Window(WindowControl::Close));
        }
        self.flush_edits();
        if self.native_busy {
            // libcosmic dispatches this message instead of closing. The worker
            // drains queued Close only after its durable write completes.
            return Some(Message::Window(WindowControl::Close));
        }
        self.finish_setup_on_close();
        self.checkpoint_session_drafts();
        self.automation.release_hold();
        None
    }
    fn on_close_requested(&self, _: window::Id) -> Option<Message> {
        Some(Message::FlushEdits)
    }
    fn update(&mut self, message: Message) -> Task<Message> {
        // Privacy must also work during a save, setup, a magnified preview
        // or an open recorder. Never queue it behind an unrelated worker.
        if let Message::Sharing(action) = message {
            if self.sharing.update(action) && self.sharing.enabled {
                self.updates.restart.interacted();
                self.shortcuts.cancel_recording();
                self.desktop.drag.cancel();
                self.visual.cancel_gesture();
                self.reorder.cancel();
                self.devbox_reorder.cancel();
                self.edge_menu.reorder.cancel();
                self.cancel_home_grab();
                if let Some(wizard) = &mut self.wizard {
                    wizard.widgets.cancel_drag();
                }
                // A release on the shield can never commit a hidden drag.
                let cancel = if self.clock_stage.dragging() {
                    self.update_clock_stage(clock_stage::Edit::Cancel)
                } else if self.placement.dragging() {
                    self.update_placement(placement::Message::CancelDrag)
                } else {
                    Task::none()
                };
                return Task::batch([cancel, self.shortcuts_inhibit_sync()]);
            }
            if self.sharing.error {
                self.failed(
                    "Screen sharing mode couldn’t change. Check your session runtime directory."
                        .into(),
                );
            }
            return Task::none();
        }
        if self.sharing.enabled
            && matches!(
                message,
                Message::Inspect(_)
                    | Message::KeyboardUndo(_)
                    | Message::FocusSearch
                    | Message::Back
                    | Message::Escape
                    | Message::DragCancel
                    | Message::ActivitySample(_)
                    | Message::ActionShortcut(_)
                    | Message::Placement(_)
                    | Message::HomeEdit(_)
                    | Message::ClockStage(clock_stage::Edit::Arrow(..))
                    | Message::Wizard(
                        wizard::Message::MoveSelected(_) | wizard::Message::DropWidget
                    )
            )
        {
            return Task::none();
        }
        // A queued timer from the last release must not interrupt a new
        // drag or shorten the pause after a second move.
        if let Message::BarItemsDue(due) = message {
            if !self.desktop.drag.active() && self.desktop.items_due == Some(due) {
                return self.update(Message::DesktopEditor(desktop::Message::Apply));
            }
            return Task::none();
        }
        if matches!(
            message,
            Message::DesktopEditor(desktop::Message::Islands(
                desktop::islands::Edit::GapFinished
            ))
        ) && self.desktop.hold_gap_completion()
        {
            return Task::none();
        }
        // The viewer owns navigation and undo keys. A shortcut must never
        // change the draft or reach through to the desktop behind it.
        if let Message::Inspect(action) = message {
            return self.inspect(action);
        }
        if self.inspection.is_some() {
            if !self.inspection_active() {
                self.inspection = None;
            } else {
                match message {
                    Message::Escape | Message::Back => {
                        return self.inspect(view::inspect::Action::Close);
                    }
                    Message::KeyboardUndo(_) | Message::FocusSearch => return Task::none(),
                    _ => {}
                }
            }
        }
        if matches!(message, Message::PlacementFrame) {
            self.placement_motion.advance(Instant::now());
            return Task::none();
        }
        if let Message::WorkspaceFrame(frame) = message {
            self.workspace_frame = frame;
            return Task::none();
        }
        if let Message::ActivitySample(input) = message {
            if let Some(demo) = &mut self.activity_demo {
                demo.update(input);
            }
            return Task::none();
        }
        if let Message::HomeEdit(input @ (home_edit::Input::Motion(_) | home_edit::Input::Hover(_) |
            home_edit::Input::Point(_) | home_edit::Input::Cancel)) = message {
            return self.update_home(input);
        }
        if let Message::GalleryVisible(id) = message {
            self.gallery_visible.insert(id);
            return Task::none();
        }
        if self.page == Page::Themes && !matches!(message, Message::ContentScrolled(_)) {
            self.gallery_revision = self.gallery_revision.wrapping_add(1);
        }
        if self
            .wizard
            .as_ref()
            .is_some_and(|wizard| wizard.step == wizard::Step::Done && !wizard.undone)
        {
            match message {
                Message::Updates(action @ updates::Message::Islands(updates::islands::Message::Enable))
                    if self.panel_host() == view::Host::Switch =>
                {
                    let stage = self.update_updates(action);
                    let finish = self.update(Message::FinishSetupTo(Page::Home));
                    return Task::batch([stage, finish]);
                }
                Message::AppSettingsPage(AppSettingsPage::Updates) => {
                    let finish = self.update(Message::FinishSetupTo(Page::General));
                    return Task::batch([finish, self.handle(message)]);
                }
                _ => {}
            }
        }
        if let Message::FinishSetupTo(page) = message {
            let finish = self.update(Message::Wizard(wizard::Message::Finish));
            // Workspaces is embedded near the bottom of Windows. Use the
            // same reveal as a search result to take setup users to the switch.
            let open = if page == Page::DesktopWorkspaces {
                self.update(Message::SearchResult(navigation::WORKSPACE_IDENTITIES))
            } else {
                self.update(Message::Page(page))
            };
            return Task::batch([finish, open]);
        }
        if self.page == Page::Overview
            && !self.canvas_visible()
            && matches!(&message, Message::Placement(edit) if !matches!(edit,
                placement::Message::Select(_) | placement::Message::ClearSelection
                | placement::Message::Cancel | placement::Message::Undo | placement::Message::Escape
                | placement::Message::CancelDrag | placement::Message::Leave | placement::Message::Guides(_)))
        {
            // Landing previews never commit gestures, including delayed input
            // from a canvas that was just applied or cancelled.
            return Task::none();
        }
        if self.config.design_problem.is_some() {
            match &message {
                Message::Design(_)
                | Message::Tools(tools::Message::NoteSaved(..))
                | Message::NativeDone(_)
                | Message::Window(_)
                | Message::Resized(_)
                | Message::FlushEdits
                // Getting around, and the pages that only change COSMIC's
                // own settings, keep working.
                | Message::Page(_)
                | Message::FlatPage(_)
                | Message::CloseSidebarMenu
                | Message::FocusSidebarItem(_)
                | Message::SidebarPage(_)
                | Message::SidebarSection(_)
                | Message::ExpandSidebarMenu(_)
                | Message::OpenRoot(_)
                | Message::NavSelected(_)
                | Message::Back
                | Message::Escape
                | Message::ContentScrolled(_)
                | Message::SearchSettings(_)
                | Message::SearchFirst
                | Message::SearchResult(_)
                | Message::RevealSearch(_)
                | Message::FocusSearch
                | Message::KeyboardFocus(_)
                | Message::RevealFocus
                | Message::ToggleHelp(_)
                | Message::ToggleSection(_)
                | Message::Explain(_)
                | Message::DisplayOutput(..)
                | Message::Windows(_)
                | Message::Workspaces(_)
                | Message::WindowRules(_)
                | Message::Shortcuts(_) => {}
                Message::Tick => return self.update_design(design::Message::Recheck),
                _ => return Task::none(),
            }
        }
        let message = match message {
            // Copy the current finishes and per-effect settings only on a
            // click. Carry the normal Set action through dispatch and Undo.
            Message::Rain(rain::Edit::ChooseEffect(effect)) => {
                let mut p = self.wallpaper.effect().unwrap_or(&self.config.rain).clone();
                p.enabled = effect.is_some();
                if let Some(effect) = effect {
                    p.effect = effect;
                }
                Message::Rain(rain::Edit::Set(p))
            }
            Message::HomeEdit(
                input @ (home_edit::Input::Finish(_)
                | home_edit::Input::Opacity(_)
                | home_edit::Input::Tint(_)),
            ) => self.look_surface(input),
            other => other,
        };
        let message = if self.page.edits_style() {
            direct::theme_preview(&message)
                .map(Message::Profiles)
                .unwrap_or(message)
        } else {
            message
        };
        if self.page.edits_style()
            && matches!(&message, Message::Profiles(edit) if instant_theme_edit(edit))
        {
            self.theme_instant = true;
        }
        if self.page.edits_wallpaper() && instant_wallpaper_edit(&message) {
            self.wallpaper_instant = true;
        }
        if matches!(message, Message::Window(WindowControl::Close)) {
            self.updates.cancel();
            if self.tools.saving() {
                self.tools.close_after_save = true;
                return Task::none();
            }
        }
        // Held Dock or Panel item edits apply before the window closes, so
        // none is lost.
        if matches!(
            message,
            Message::Window(WindowControl::Close) | Message::FlushEdits
        ) && !self.native_busy
            && self.desktop.items_held()
            && self.page.edits_bars()
        {
            let held = self.update(Message::DesktopEditor(desktop::Message::Apply));
            return Task::batch([held, self.update(message)]);
        }
        if let Message::Support(message) = message {
            return self.update_support(message);
        }
        if let Message::Updates(message) = message {
            return self.update_updates(message);
        }
        if let Message::KeyboardUndo(redo) = message {
            // A setup sheet owns its edits. Never let Ctrl+Z undo a change
            // on the Settings page behind it, even with empty local history.
            if let Some(setup) = self.wizard.as_ref() {
                return if !redo
                    && matches!(setup.step, wizard::Step::Widgets | wizard::Step::Arrange)
                    && setup.widgets.can_undo()
                {
                    self.update(Message::Wizard(
                        setup.rendered(wizard::Message::UndoWidgetChange),
                    ))
                } else {
                    Task::none()
                };
            }
            return match (self.undo_target(), redo) {
                (navigation::UndoTarget::Note, true) => self.update_tools(tools::Message::NoteRedo),
                (navigation::UndoTarget::Note, false) => {
                    self.update_tools(tools::Message::NoteUndo)
                }
                (navigation::UndoTarget::Preview(_), true)
                    if self.page.look_editor() && self.profiles.studio.is_some() =>
                {
                    self.update_profiles(profiles::Message::Studio(profiles::studio::Edit::Redo))
                }
                (_, true) => Task::none(),
                (navigation::UndoTarget::Preview(_), false) => self.undo_preview_step(),
                // Like the footer's Undo: only the page that made the latest
                // change undoes it. Elsewhere it stays, for Changes to undo.
                // It says where that change was, with a way to undo it.
                (navigation::UndoTarget::Desktop(..), false) if !self.owns_latest_change() => {
                    self.undo_elsewhere = self
                        .last_desktop_change
                        .as_ref()
                        .map(|(_, _, id)| id.clone());
                    Task::none()
                }
                (_, false) => self.update(Message::UndoDesktop),
            };
        }
        // Ctrl+Z and the visible Undo agree: the note's text on the Notes
        // screen, then this screen's preview, and only then the desktop. An
        // empty local history stops there.
        if matches!(message, Message::UndoDesktop) {
            match self.undo_target() {
                navigation::UndoTarget::Note => return self.update_tools(tools::Message::NoteUndo),
                navigation::UndoTarget::Preview(_) => return self.undo_preview_step(),
                _ => {}
            }
        }
        if matches!(message, Message::UndoPreviewStep) {
            return self.undo_preview_step();
        }
        // Both Check again controls use the generation-ordered observation
        // pipeline. A desktop worker completion keeps the display snapshot and
        // must not be used to deliver a newly discovered installation status.
        let message = match message {
            Message::UndoDesktop
                if self
                    .wizard
                    .as_ref()
                    .is_some_and(|w| w.step == wizard::Step::Arrange) =>
            {
                Message::Wizard(wizard::Message::UndoWidgetChange)
            }
            Message::DesktopEditor(desktop::Message::Islands(desktop::islands::Edit::Check)) => {
                Message::RecheckInstallation
            }
            other => other,
        };
        // Bind legacy/programmatic primary actions at initial admission too.
        // A deferred message is already bound and must never be reinterpreted.
        let message = match message {
            Message::Wizard(
                edit @ (wizard::Message::Next
                | wizard::Message::Skip
                | wizard::Message::Start
                | wizard::Message::Finish
                | wizard::Message::Look(_)),
            ) => Message::Wizard(
                self.wizard
                    .as_ref()
                    .map_or(edit.clone(), |w| w.rendered(edit)),
            ),
            other => other,
        };
        if !self.native_busy
            && matches!(&message, Message::Wizard(edit) if matches!(edit.action(),
                wizard::Message::Next | wizard::Message::Start | wizard::Message::Look(_)))
        {
            if let Some(wizard) = self.wizard.as_mut() {
                wizard.refresh_widgets(&self.config, &self.displays);
            }
        }
        let _native = crate::desktop::islands::Installation::native_view(
            self.desktop.islands.installation.clone(),
        );
        if let Some(task) = self.dispatch_native(&message) {
            return Task::batch(
                std::iter::once(task).chain(std::mem::take(&mut self.native_tasks)),
            );
        }
        let revision = crate::desktop::store::revision();
        let checkpoint = checkpoint_message(&message);
        let scopes = self.preference_scope(&message);
        #[cfg(test)]
        let before = (!scopes.is_empty())
            .then(Config::try_load)
            .and_then(Result::ok);
        let refresh_undo =
            desktop_write_message(&message) || matches!(message, Message::Tick | Message::Page(_));
        let completion = direct::completion(&message)
            .filter(|completion| {
                self.canvas.is_none() || !matches!(completion, Message::Placement(_))
            })
            .filter(|completion| {
                // A color choice made inside a wallpaper preview belongs to its
                // single Use action, including asynchronous color analysis.
                !matches!(
                    completion,
                    Message::Wallpaper(wallpaper::Message::ApplyColors)
                ) || (!self.wallpaper.background_dirty()
                    && (!matches!(
                        message,
                        Message::Wallpaper(wallpaper::Message::AccentSubmit)
                    ) || self.wallpaper.valid_accent_input()))
            });
        if let Message::DesktopEditor(edit) = &message {
            self.native_property |= direct::bar_property(self.desktop.selected, edit);
        }
        let native_writable = match &message {
            Message::DesktopEditor(_) => self.desktop.writable(),
            Message::SystemAppearance(_) => self.system_appearance.writable(),
            _ => true,
        };
        let property = direct::property(self, &message);
        let native_property_action = matches!(
            message,
            Message::DesktopEditor(_) | Message::SystemAppearance(_)
        );
        let prior_action = (property != 0)
            .then(|| {
                crate::desktop::actions::history_store()
                    .ok()
                    .and_then(|s| s.latest_change().ok())
                    .flatten()
                    .map(|v| v.id)
            })
            .flatten();
        let label = if scopes.len() == 1 {
            crate::desktop::store::widget::label(&scopes[0])
        } else {
            direct::label(&message)
        };
        let starts_gesture = matches!(
            &message,
            Message::Rain(rain::Edit::Draft(_))
                | Message::HomeEdit(home_edit::Input::Grab(..))
                | Message::AppearanceValue(..)
                | Message::Notice(_)
                | Message::Placement(
                    placement::Message::Press(_) | placement::Message::ResizePress(_)
                )
                | Message::ClockStage(clock_stage::Edit::Press | clock_stage::Edit::ResizePress)
        );
        if starts_gesture && self.gesture_config.is_none() {
            self.gesture_config = Config::path()
                .and_then(|p| crate::config::read_config_text(&p).ok())
                .and_then(|t| crate::config::parse_config_text(t.as_deref()).ok());
        }
        let finishes_gesture = matches!(
            &message,
            Message::Rain(rain::Edit::Commit | rain::Edit::Set(_))
                | Message::SaveAppearance
                | Message::SaveNotice
                | Message::FlushEdits
                | Message::Page(_)
                | Message::HomeEdit(home_edit::Input::Release(_))
                | Message::Placement(placement::Message::Release | placement::Message::Save)
                | Message::ClockStage(
                    clock_stage::Edit::Release
                        | clock_stage::Edit::Nudge(..)
                        | clock_stage::Edit::Step(..)
                        | clock_stage::Edit::Reset
                        | clock_stage::Edit::Suggested
                )
        );
        let baseline = finishes_gesture
            .then(|| self.gesture_config.clone())
            .flatten();
        let placement = self.before_placement_change(&message);
        let task = crate::desktop::actions::in_action(&label, || {
            crate::desktop::actions::property(property, || {
                crate::desktop::actions::guarded(baseline.as_ref(), || {
                    let task = self.handle(message);
                    let completed = self.completed_control(completion);
                    Task::batch([task, completed])
                })
            })
        });
        self.after_placement_change(placement);
        // Choosing a monitor, unplugging it or returning from setup can
        // change which output the canvas represents without a page change.
        let task = if self.sync_home_picture(self.page, false) {
            Task::batch([task, self.media_tasks()])
        } else {
            task
        };
        if property != 0 {
            let failed = !native_writable
                || self.error
                || (native_property_action
                    && (matches!(self.desktop.notice, Some(desktop::Notice::Error(_)))
                        || matches!(
                            self.system_appearance.notice,
                            Some(desktop::Notice::Error(_))
                        )));
            let current_action = crate::desktop::actions::history_store()
                .ok()
                .and_then(|s| s.latest_change().ok())
                .flatten()
                .map(|v| v.id);
            if !failed && current_action == prior_action {
                if let Err(error) = crate::desktop::actions::complete_property(property, &label) {
                    self.failed(error);
                }
            }
            self.native_property = 0;
        }
        if finishes_gesture {
            self.gesture_config = None;
        }
        let task = if crate::desktop::store::revision() != revision {
            Task::batch([task, self.after_desktop_change()])
        } else {
            task
        };

        if matches!(self.page, Page::Weather | Page::Glance) {
            self.refresh_weather_reading();
        }
        if matches!(self.page, Page::Calendar | Page::Glance) {
            self.refresh_calendar_reading();
        }
        if matches!(self.page, Page::Calendar | Page::Projects | Page::Glance) {
            self.samples.update(&self.config);
        }
        self.sync_activity_demo();
        let edge_scan = if self.page == Page::EdgeMenu {
            let scan = self.edge_menu.refresh(&self.config);
            self.samples.update_edge(
                &self.config,
                self.edge_menu.available.clone(),
                self.edge_menu.checking.clone(),
            );
            scan
        } else {
            Task::none()
        };
        #[cfg(test)]
        if let Some(before) = before
            && !self.error
        {
            if let Ok(after) = Config::try_load()
                && let Some(undo) =
                    navigation::PreferenceUndo::between_scoped(&before, &after, &scopes)
            {
                self.preference_undo = Some(undo);
            }
        }
        if refresh_undo || crate::desktop::store::revision() != revision {
            self.refresh_latest_change();
        }
        if checkpoint {
            self.checkpoint_session_drafts();
        }
        // Only actual overlapping gestures can defer scheduled switches.
        if self.automation.hold_matters() {
            // Only in-flight pointer gestures hold automation. Local previews,
            // incomplete fields and recovered forms have no runtime meaning.
            let parts = if self.placement.dragging() {
                [crate::desktop::profiles::Domain::WidgetLayout]
                    .into_iter()
                    .collect()
            } else {
                Default::default()
            };
            self.automation.sync_hold(parts);
        }
        let depth = self.depth_preview_sync();
        let stage = self.clock_stage_sync();
        let instant = self.instant_theme_apply();
        let wallpaper = self.instant_wallpaper_apply();
        let style = self.window_style_sync();
        let inhibit = self.shortcuts_inhibit_sync();
        Task::batch(
            [task, depth, stage, instant, wallpaper, style, inhibit, edge_scan]
                .into_iter()
                .chain(std::mem::take(&mut self.native_tasks)),
        )
    }
}

/// Choices on Appearance that apply immediately. A custom color applies when
/// its editor is closed, not on every step of the picker.
/// Wallpaper choices made by clicking, which apply without a button.
fn instant_wallpaper_edit(message: &Message) -> bool {
    use wallpaper::Message as Edit;
    matches!(
        message,
        Message::Wallpaper(
            Edit::Select(_)
                | Edit::Fit(_)
                | Edit::Same(_)
                | Edit::Every(_)
                | Edit::Order(_)
                | Edit::Stops(_)
                | Edit::Direction(_)
                | Edit::Picked(..)
        ) | Message::Rain(rain::Edit::Set(_) | rain::Edit::Commit)
    )
}
fn instant_theme_edit(edit: &profiles::Message) -> bool {
    use profiles::Message as Edit;
    matches!(
        edit,
        Edit::Select(_)
            | Edit::UseTrial(_)
            | Edit::ThemeColors(_)
            | Edit::ThemeAccent(_)
            | Edit::ThemeCustom(None)
            | Edit::Color(_)
            | Edit::ThemeScope(_)
            | Edit::ThemeWallpaper(_)
            | Edit::WindowTone(_)
            | Edit::UseStyleBars(_)
            | Edit::RepairThemeMatching
            // Settling the last conflict lets the waiting choice apply;
            // there is no Apply button on Appearance to finish it.
            | Edit::ResolveConflict(..)
            | Edit::ResolveValueConflict(..)
    )
}

impl Settings {
    /// Appearance applies a style or color choice as soon as its plan is
    /// ready: the change is one recoverable desktop transaction, and the
    /// footer offers its Undo. Waits for wallpaper colors and a busy worker;
    /// a conflict or problem keeps the choice visible instead.
    fn instant_theme_apply(&mut self) -> Task<Message> {
        if !self.theme_instant {
            return Task::none();
        }
        if !self.page.edits_style() {
            self.theme_instant = false;
            return Task::none();
        }
        if self.native_busy || self.profiles.theme_loading() {
            return Task::none();
        }
        self.theme_instant = false;
        if !self.profiles.review_open() {
            return Task::none();
        }
        let style = self.profiles.profile().is_some_and(|p| p.appearance_only);
        if self.profiles.can_apply() && (style || self.page == Page::Home) {
            return Task::done(cosmic::Action::App(Message::Profiles(profiles::Message::Apply)));
        }
        // A whole look that can't apply as it is opens where its parts, and
        // what holds them back, can be reviewed.
        if let (Page::Home, false, profiles::Selection::Preset(id)) =
            (self.page, style, self.profiles.selection().clone())
        {
            let blocked = self.profiles.blocked();
            self.profiles.update(profiles::Message::Discard);
            if blocked {
                return Task::done(cosmic::Action::App(Message::TryPreset(id)));
            }
        }
        Task::none()
    }

    /// Applies held Dock or Panel item edits now, as one change (BAR-09).
    fn apply_held_items(&mut self) -> Task<Message> {
        if !self.desktop.items_held() || !self.page.edits_bars() {
            return Task::none();
        }
        let label = direct::label(&Message::DesktopEditor(desktop::Message::Apply));
        crate::desktop::actions::in_action(&label, || {
            self.handle(Message::DesktopEditor(desktop::Message::Apply))
        })
    }

    /// While keys are recorded for a shortcut, asks the desktop to hold back
    /// its own shortcuts for this window, so Super+T is recorded instead of
    /// opening a terminal (BAR-11). COSMIC grants it through Wayland's
    /// keyboard-shortcuts-inhibit; the recorder says when it is granted.
    /// Asked again to stop as soon as recording ends or the page changes.
    fn shortcuts_inhibit_sync(&mut self) -> Task<Message> {
        let want = self.page == Page::DesktopShortcuts && self.shortcuts.recording();
        if want == self.shortcuts_inhibit {
            return Task::none();
        }
        self.shortcuts_inhibit = want;
        cosmic::iced::platform_specific::shell::commands::keyboard_shortcuts_inhibit::inhibit_shortcuts(want)
            .discard()
    }

    /// Restyles the open window after the setting changed, here or by Undo.
    fn window_style_sync(&mut self) -> Task<Message> {
        if self.shown_window_style == self.config.window_style {
            return Task::none();
        }
        self.shown_window_style = self.config.window_style;
        self.show_window_theme(window_style::current(&self.config))
    }

    /// The compositor clips the window to its own corners, which libcosmic
    /// sends again only for a system theme.
    fn show_window_theme(&self, theme: cosmic::Theme) -> Task<Message> {
        use cosmic::iced::platform_specific::shell::commands::corner_radius::corner_radius;
        let corners = self
            .core
            .corners(&theme, !self.core.window.sharp_corners);
        let window = self
            .core
            .main_window_id()
            .unwrap_or(cosmic::iced::window::Id::RESERVED);
        Task::batch([
            cosmic::command::set_theme(theme),
            corner_radius(window, corners).discard(),
        ])
    }

    /// Applies a wallpaper choice once it can be: one recoverable change,
    /// undone from the footer. Typed values wait for the Apply button.
    fn instant_wallpaper_apply(&mut self) -> Task<Message> {
        if !self.wallpaper_instant {
            return Task::none();
        }
        if !self.page.edits_wallpaper() {
            self.wallpaper_instant = false;
            return Task::none();
        }
        if self.native_busy || !self.wallpaper.colors_ready() {
            return Task::none();
        }
        self.wallpaper_instant = false;
        if self.wallpaper.can_apply() {
            Task::done(cosmic::Action::App(Message::Wallpaper(wallpaper::Message::Apply)))
        } else {
            Task::none()
        }
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        if let Some(task) = self.dispatch_native(&message) {
            return task;
        }
        match message {
            Message::Inspect(action) => return self.inspect(action),
            Message::KeyboardUndo(redo) => return self.update(Message::KeyboardUndo(redo)),
            Message::FinishSetupTo(page) => return self.update(Message::FinishSetupTo(page)),
            Message::Updates(message) => return self.update_updates(message),
            Message::Support(message) => return self.update_support(message),
            Message::RevealFocus => {
                return cosmic::iced::runtime::task::effect(cosmic::iced::runtime::Action::widget(
                    navigation::FocusReveal::default(),
                ));
            }
            Message::KeyboardFocus(backwards) => {
                let focus = navigation::keyboard_focus(backwards);
                // The stage clock shows its resize handle while it has focus.
                return if self.clock_stage_open() {
                    focus.chain(clock_stage::focus_check())
                } else {
                    focus
                };
            }
            Message::Fullscreen => return self.core.toggle_maximize(None),
            Message::ShareUsage(enabled) => return self.change_usage(enabled),
            Message::Sharing(action) => return self.update(Message::Sharing(action)),
            Message::UsageSaved(result) => {
                self.usage_busy = false;
                self.usage_error = result.err();
                self.refresh_usage();
            }
            Message::OpenPrivacy => {
                return run_command(
                    "/usr/bin/xdg-open".into(),
                    vec!["https://github.com/profilaz3/halcyon/blob/main/docs/PRIVACY.md".into()],
                    "Privacy details opened",
                );
            }
            Message::DisplayOutput(event, handle) => {
                if !self.displays.update(event, handle) {
                    return Task::none();
                }
                if let Some(wizard) = self.wizard.as_mut() {
                    wizard.refresh_widgets(&self.config, &self.displays);
                }
                self.placement.update_displays(&self.config, &self.displays);
                self.refresh_canvas();
                if std::env::var_os("DESKTOP_CARDS_DESKTOP_ROOT").is_none() {
                    let generation = self.displays.generation;
                    return cosmic::task::future(async move {
                        let ids = tokio::task::spawn_blocking(crate::displays::physical_identities)
                            .await
                            .unwrap_or_default();
                        Message::DisplayIdentities(generation, ids)
                    });
                }
            }
            Message::DisplayIdentities(generation, ids) => {
                if self.displays.accept_identities(generation, ids) {
                    if let Some(wizard) = self.wizard.as_mut() {
                        wizard.refresh_widgets(&self.config, &self.displays);
                    }
                    self.placement.update_displays(&self.config, &self.displays);
                    self.refresh_canvas();
                }
            }
            Message::MonitorPreview(display) => self.select_monitor_preview(display),
            Message::IdentifyDisplays => return self.identify_displays(),
            Message::ClearDisplayLabels(ids) => {
                self.identified_displays.retain(|(id, _)| !ids.contains(id));
                return Task::batch(ids.into_iter().map(cosmic::iced::platform_specific::shell::commands::layer_surface::destroy_layer_surface));
            }
            Message::WidgetMonitor(widget, display) => {
                if display
                    .as_deref()
                    .is_some_and(|d| self.displays.unique(d).is_none())
                {
                    self.failed("That display is no longer connected.".into());
                } else {
                    self.save_widget_monitor(widget, "display", serde_json::json!(display));
                }
            }
            Message::WidgetMonitorHide(widget, hide) => {
                self.save_widget_monitor(widget, "hide_disconnected", hide.into())
            }
            Message::WidgetDisplay(name) => {
                if name != self.config.widget_display
                    && name
                        .as_deref()
                        .is_some_and(|name| self.displays.unique(name).is_none())
                {
                    self.failed(
                        "That display is no longer available with a unique connection name.".into(),
                    );
                } else {
                    self.placement.leave();
                    if self.placement.dirty() {
                        let _ = self.update_placement(placement::Message::Save);
                    }
                    if !self.placement.dirty() {
                        self.save(serde_json::json!({"widget_display": name}));
                        self.placement.refresh(&self.config);
                        self.refresh_canvas();
                    }
                }
            }
            Message::Preview => return Task::none(),
            Message::NativeDone(done) => return self.finish_native(done),
            Message::InstallationChecked(generation, mut state, runtime) => {
                if generation != self.installation_generation {
                    return Task::none();
                }
                if matches!(state, crate::desktop::islands::Installation::Pending)
                    && self.desktop.islands.installation.installed()
                {
                    state = self.desktop.islands.installation.checking();
                }
                self.installation_busy = false;
                self.installation_retry = state.needs_recheck();
                let _ = self.handle(Message::InstallationReady(generation, state));
                self.material_native = runtime.material;
                self.desktop.accept_runtime(runtime);
            }
            Message::Calendar(message) => return self.update_calendar(message),
            Message::Wizard(message) => return self.update_wizard(message),
            Message::OpenWizard => {
                let mut wizard = open_wizard();
                // An existing Settings window may never receive another output
                // event. Validate the first click against the menu's displays.
                wizard.refresh_widgets(&self.config, &self.displays);
                let resume_review = self.setup_kept && wizard.undone;
                self.setup_kept = false;
                self.wizard = Some(wizard);
                self.desktop.read_for_preview();
                if resume_review {
                    // Resume edits the draft. The user already closed the Undo receipt.
                    return self.update_wizard(wizard::Message::Show(wizard::Step::Ready));
                }
            }
            Message::KeepStandardPanel => {
                self.save(json!({"islands_offer_dismissed": true}));
            }
            Message::SetupDismissed(on) => {
                self.save(json!({"setup_dismissed": on}));
                // Setup is the first visit: there is nothing new to tell yet.
                if on {
                    self.record_notes_seen();
                    // Return to Home when the setup reminder is dismissed.
                    return self.handle(Message::Page(Page::Home));
                }
            }
            Message::NotesSeen => self.record_notes_seen(),
            Message::OpenNoteLink(url) => {
                return run_command(
                    "/usr/bin/xdg-open".into(),
                    vec![url.into()],
                    "Page opened",
                );
            }
            Message::SearchSettings(query) => {
                if !query.trim().is_empty() {
                    self.placement.leave();
                    self.reorder.cancel();
                    self.devbox_reorder.cancel();
                    self.desktop.drag.cancel();
                }
                self.search_query = query;
                self.search_selected = None;
            }
            Message::SearchFirst => {
                if let Some(hit) = navigation::search(&self.search_query).first().cloned() {
                    return self.handle(Message::SearchResult(hit));
                }
            }
            Message::SearchResult(hit) => {
                self.remember_route();
                self.quiet_navigation = true;
                let navigation = self.handle(Message::Page(hit.target()));
                self.quiet_navigation = false;
                // A result or a link to one leads back where it was picked.
                self.from_sidebar = false;
                self.object_tab = hit.object_tab();
                if let Some(bar) = hit.bar {
                    let _ = self.desktop.update(desktop::Message::Select(bar));
                }
                if hit.page == Page::General {
                    self.app_settings_page = hit.app_destination();
                    navigation::remember_app_destination(self.app_settings_page);
                }
                if hit.page == Page::WeatherEffects {
                    self.rain.glass_editor = hit.open == navigation::SearchOpen::WidgetGlass;
                    if self.rain.glass_editor {
                        self.rain.current_finish = rain::FinishTarget::Shared;
                        self.rain.finish_widget = None;
                        self.rain.library_open = false;
                        self.rain.confirm_remove = false;
                        self.rain.finish_name.clear();
                    }
                }
                if matches!(
                    hit.anchor(),
                    "island-row-battery"
                        | "island-row-bluetooth"
                        | "island-row-camera"
                        | "island-row-device_banners"
                        | "island-row-low_battery"
                        | "island-row-microphone"
                        | "island-row-network"
                        | "island-row-updates"
                        | "island-row-sound"
                ) {
                    self.open_sections.insert("island-system-sources");
                }
                if hit.open == navigation::SearchOpen::City {
                    self.city_editing = true;
                }
                if hit.open == navigation::SearchOpen::Styles {
                    self.open_sections.insert("appearance-all-styles");
                }
                if let navigation::SearchOpen::Metric(metric) = hit.open {
                    if !self.devbox_details.contains(&metric) {
                        self.devbox_details.push(metric);
                    }
                }
                if hit.advanced && !self.advanced_pages.contains(&hit.page) {
                    self.advanced_pages.push(hit.page);
                }
                if hit.advanced {
                    match hit.page {
                        Page::DesktopWindows if hit.open == navigation::SearchOpen::Effects => {
                            self.system_appearance.effects = true;
                            self.open_sections.insert("appearance-window-details");
                        }
                        Page::DesktopAppearance => self.system_appearance.advanced_colors = true,
                        Page::DesktopDock | Page::DesktopPanel => self.desktop.advanced = true,
                        _ => {}
                    }
                }
                self.prepare_search_control(hit);
                self.search_selected = Some(hit);
                let support = if (hit.page == Page::General
                    && self.app_settings_page == AppSettingsPage::Help)
                    || hit.page == Page::Changes
                {
                    self.support.report = None;
                    self.load_support()
                } else {
                    Task::none()
                };
                // Arrange widgets opens the editor on the desktop, as the
                // button on Widgets does.
                let arrange = if hit.open == navigation::SearchOpen::Arrange {
                    self.update(Message::ArrangeWidgets)
                } else {
                    Task::none()
                };
                return Task::batch([
                    navigation,
                    support,
                    arrange,
                    cosmic::task::future(async move {
                        tokio::time::sleep(Duration::from_millis(40)).await;
                        Message::RevealSearch(hit)
                    }),
                ]);
            }
            Message::FocusFirstCity => {
                if std::mem::take(&mut self.focus_first_city)
                    && self.page == Page::Weather
                    && self.config.location.is_none()
                    && self.search_query.is_empty()
                    && !self.search_open
                    && self.wizard.is_none()
                {
                    return navigation::focus_city();
                }
            }
            Message::RevealSearch(hit) => {
                if self.search_selected == Some(hit) && self.search_query.trim().is_empty() {
                    if let navigation::SearchOpen::StarterLook(id) = hit.open {
                        return Self::focus_button(format!("appearance-look-{id}"));
                    }
                    if hit.anchor() == "guided-setup"
                        && self.page == Page::Overview
                        && self.wizard.is_none()
                        && !self.search_open
                    {
                        // The card becomes a single link once setup has been
                        // dismissed. Enter should work on whichever is there.
                        return Self::focus_button(if self.setup_kept {
                            "setup-resume"
                        } else if self.needs_setup() {
                            "setup-open"
                        } else {
                            "widgets-setup"
                        });
                    }
                    // The city search is typed into at once.
                    if hit.open == navigation::SearchOpen::City && self.page == Page::Weather {
                        return navigation::focus_city();
                    }
                    return navigation::reveal(hit.anchor());
                }
            }
            Message::Escape => return self.escape(),
            Message::FocusSearch => {
                self.search_open = self.collapsed_rail();
                return cosmic::widget::text_input::focus(navigation::search_id());
            }
            Message::NavSelected(id) => {
                if let Some(page) = self.nav_model.data::<Page>(id).copied() {
                    if self.sidebar_menu == Some(page) {
                        return self.handle(Message::CloseSidebarMenu);
                    }
                    let task = self.open_root(page);
                    self.sidebar_menu = page.has_submenu().then_some(page);
                    return task.chain(Self::focus_button(format!("nav-{}", page.key())));
                }
            }
            Message::ExpandSidebarMenu(page) => {
                if page.has_submenu() {
                    self.sidebar_menu = Some(page);
                    self.search_open = false;
                }
            }
            Message::CloseSidebarMenu => {
                if let Some(page) = self.sidebar_menu.take() {
                    self.search_open =
                        self.collapsed_rail() && !self.search_query.trim().is_empty();
                    return Self::focus_button(format!("nav-{}", page.key()));
                }
            }
            Message::FocusSidebarItem(id) => return Self::focus_button(id),
            Message::SidebarPage(page) => {
                return self.open_sidebar_item(Message::Page(page), page.key());
            }
            Message::SidebarSection(section) => {
                return self.open_sidebar_item(Message::AppSettingsPage(section), section.key());
            }
            Message::OpenRoot(page) => return self.open_root(page),
            Message::Back => {
                if self.wizard.is_some() {
                    return self.update_wizard(wizard::Message::Back);
                }
                if !self.search_query.trim().is_empty() || self.search_open {
                    self.search_open = false;
                    return self.handle(Message::SearchSettings(String::new()));
                }
                if self.history.is_empty()
                    && self.page == Page::General
                    && self.support.report.is_some()
                {
                    return self.update_support(support::Message::Preview(false));
                }
                if self.history.is_empty()
                    && self.page == Page::DesktopProfiles
                    && self.profiles.package.is_some()
                {
                    return self.handle(Message::Profiles(profiles::Message::Package(
                        profiles::packages::Edit::Close,
                    )));
                }
                if self.page.look_editor()
                    && let Some(draft) = &self.profiles.studio
                    && (draft.picking.is_some() || draft.reviewing)
                {
                    // Back closes a studio picker or the review first.
                    let edit = if draft.picking.is_some() {
                        profiles::studio::Edit::Open(None)
                    } else {
                        profiles::studio::Edit::Review(false)
                    };
                    return self.handle(Message::Profiles(profiles::Message::Studio(edit)));
                }
                if self.page == Page::DesktopProfiles && self.visual.open {
                    return self.update_visual(visual::Action::Close);
                }
                if self.history.is_empty()
                    && self.page == Page::DesktopProfiles
                    && (self.profiles.mix.is_some()
                        || self.profiles.studio.is_some()
                        || self.profiles.profile().is_some()
                        || self.profiles.selection() != &profiles::Selection::Current)
                {
                    // Leaving a review keeps it if it was changed.
                    return self.leave_review_to_browse();
                }
                return self.go_back();
            }
            Message::TryPreset(id) => {
                let navigate = self.handle(Message::Page(Page::DesktopProfiles));
                if *self.profiles.selection() == profiles::Selection::Preset(id) {
                    return navigate;
                }
                let select = self.handle(Message::Profiles(profiles::Message::Select(
                    profiles::Selection::Preset(id),
                )));
                return Task::batch([navigate, select]);
            }
            Message::OpenBar(kind) => {
                // Panel and Dock each have a page; it selects its bar.
                return self.handle(Message::Page(Page::of_bar(kind)));
            }
            Message::CheckPictures => return self.check_pictures(),
            Message::ToggleAdvanced(page) => {
                if self.advanced_pages.contains(&page) {
                    self.advanced_pages.retain(|p| *p != page);
                } else {
                    self.advanced_pages.push(page);
                }
            }
            Message::UndoDesktop if self.canvas_visible() => {
                return self.update_canvas(canvas::Message::Undo);
            }
            Message::PlacementFrame => return Task::none(),
            Message::Canvas(event) => return self.update_canvas(event),
            Message::UndoDesktop => {
                let id = self
                    .last_desktop_change
                    .as_ref()
                    .map(|(_, _, id)| id.clone());
                let task = self.undo_desktop_change();
                if !self.native_busy && !self.error {
                    self.wizard_undo_completed(id);
                }
                return task;
            }
            Message::UndoDesktopShown(shown) => {
                // A rendered historical action must not skip an unfinished
                // gesture or flush it and silently retarget its captured ID.
                if !self.appearance_pending.is_empty() || self.notice_editing {
                    self.failed("Finish the current edit before undoing a previous change.".into());
                    return Task::none();
                }
                if self.last_desktop_change.as_ref().map(|(_, _, id)| id) != shown.as_ref() {
                    self.failed("The last settings action changed. Try Undo again.".into());
                    return Task::none();
                }
                let task = self.undo_shown_change(shown.clone());
                if !self.native_busy && !self.error {
                    self.wizard_undo_completed(shown);
                }
                return task;
            }
            Message::PutBackChange(id) => {
                if !self.appearance_pending.is_empty() || self.notice_editing {
                    self.failed("Finish the current edit before undoing a change.".into());
                    return Task::none();
                }
                return self.put_back_change(id);
            }
            Message::UndoDesktopRestore(expected) => {
                if self
                    .last_desktop_change
                    .as_ref()
                    .is_none_or(|(_, _, id)| *id != expected)
                {
                    self.failed("The last settings action changed. Try Undo again.".into());
                    return Task::none();
                }
                let task = self.undo_shown_change(Some(expected.clone()));
                if !self.native_busy && !self.error {
                    self.wizard_undo_completed(Some(expected));
                }
                return task;
            }
            Message::ResolveUndoShown(review, restore) => {
                return self.resolve_undo_review(review, restore);
            }
            Message::UndoReviewLater => {
                self.undo_review = None;
            }
            Message::RecoveryText(index, field, text) => {
                if let Some(row) = self.recovery_sheet.rows.get_mut(index) {
                    if let Err(error) = row.set_text(field, text) {
                        self.failed(error);
                    }
                }
            }
            Message::RecoveryEdit(index, open) => {
                if let Some(row) = self.recovery_sheet.rows.get_mut(index) {
                    row.editing = open;
                }
            }
            Message::RecoveryDiscard(index) => {
                if let Err(error) = self.recovery_sheet.discard(index) {
                    self.failed(error);
                }
            }
            Message::RecoveryApplyOne(index) => {
                self.recovery_sheet.allow_replacing(index);
                match self.recovery_sheet.apply_one(index) {
                    Ok(()) => {
                        self.error = false;
                        self.status.clear();
                        return self.after_desktop_change();
                    }
                    Err(error) => self.failed(error),
                }
            }
            Message::RecoveryOpen(index) => return self.open_recovered_form(index),
            Message::UndoPreferences => {
                self.explained = None;
                let id = self
                    .last_desktop_change
                    .as_ref()
                    .map(|(_, _, id)| id.clone());
                self.undo_preferences();
                if !self.native_busy && !self.error {
                    self.wizard_undo_completed(id);
                }
            }
            Message::StackWith(widget, target) => {
                if self.page != navigation::widget_page(widget)
                    || self.canvas_visible()
                    || !self.placement.can_join(widget, target)
                {
                    return Task::none();
                }
                let start = self.open_position(widget);
                if !self.canvas_visible() || self.placement.selected() != Some(widget) {
                    return start;
                }
                let join = self.update_placement(placement::Message::Stack(
                    placement::stacks::Action::Join(target),
                ));
                return Task::batch([start, join]);
            }
            Message::EditWidgetLayout(widget) => {
                // Position is a tab of the object's own editor. Combined widgets
                // move as the Daily overview card.
                let selected = if self.config.glance.enabled
                    && matches!(widget, Widget::Clock | Widget::Weather | Widget::Calendar)
                {
                    Widget::Glance
                } else {
                    widget
                };
                let navigation = self.handle(Message::Page(navigation::widget_page(widget)));
                let editor = self.open_position(selected);
                return Task::batch([navigation, editor]);
            }
            Message::FlatPage(page) => {
                self.quiet_navigation = true;
                let task = self.handle(Message::Page(page));
                self.quiet_navigation = false;
                return task;
            }
            Message::SetupsTab(saved) => {
                self.quiet_navigation = true;
                let task = self.handle(Message::Page(Page::DesktopProfiles));
                self.quiet_navigation = false;
                // A review or mix on screen waits for the list.
                let leave = self.leave_review_to_browse();
                self.profiles.update(profiles::Message::Collection(saved));
                return Task::batch([task, leave]);
            }
            Message::BrowseSetups => return self.leave_review_to_browse(),
            Message::ObjectTab(tab) => return self.select_object_tab(tab),
            Message::ResumeKept(target) => return self.resume_kept(target),
            Message::FooterRetry => {
                if let Some(retry) = self.footer_failure().and_then(|f| f.retry.clone()) {
                    return self.update(*retry);
                }
            }
            Message::ToggleErrorDetails => {
                // Setup shows its own error, with its own Details.
                let shown = match self.wizard.as_ref().and_then(|w| w.error_details()) {
                    Some(details) => Some(details.to_owned()),
                    None => self.page_error_details().map(str::to_owned),
                };
                self.error_details = match shown {
                    Some(details) if self.error_details.as_ref() != Some(&details) => {
                        Some(details)
                    }
                    _ => None,
                };
            }
            Message::UndoPreviewStep => return self.undo_preview_step(),
            Message::ReviewPreviewConflicts => return navigation::reveal("preview-conflicts"),
            Message::Placement(message) => {
                // The widget list and the miniature share one pointer; a
                // column reorder in progress owns it until drop or cancel.
                if self.reorder.source.is_some()
                    || self.devbox_reorder.source.is_some()
                    || !self.placement_active()
                {
                    return Task::none();
                }
                return self.update_placement(message);
            }
            Message::DesktopEditor(message) => {
                // Choosing the other bar on a bar page opens that bar's page.
                if let desktop::Message::Select(kind) = message
                    && self.page.bar().is_some_and(|shown| shown != kind)
                {
                    return self.handle(Message::Page(Page::of_bar(kind)));
                }
                let bar = matches!(message, desktop::Message::Select(_));
                if (self.page.edits_bars() || bar)
                    && let Some(id) = self.desktop.update(message)
                {
                    // Keyboard focus follows the moved applet.
                    return cosmic::widget::button::focus(id);
                }
            }
            Message::Windows(message) => {
                // "Turn on tiling" on the floating-apps page edits Windows too.
                if self.page == Page::DesktopWindows
                    || (self.page == Page::DesktopWindowRules
                        && matches!(message, windows::Message::Autotile(true)))
                {
                    self.update_windows(message);
                }
            }
            Message::Workspaces(message) => {
                if matches!(self.page, Page::DesktopWindows | Page::DesktopWorkspaces) {
                    self.workspaces.update(message);
                }
            }
            Message::WorkspaceFrame(_) => {} // Display state never enters the change journal.
            Message::SelectIdentity(role) => self.workspace_role = role,
            Message::Identity(edit) => {
                if !matches!(self.page, Page::DesktopWindows | Page::DesktopWorkspaces) {
                    return Task::none();
                }
                let outputs = if self.displays.outputs().is_empty() {
                    self.placement.preview_snapshot().widget_displays.clone()
                } else {
                    self.displays.placements(&self.config)
                };
                match self.config.save_workspace_edit(edit, &outputs) {
                    Ok(config) => {
                        if !config.workspace_identities.enabled {
                            self.workspace_frame = Default::default();
                        }
                        self.config = config;
                        self.saved();
                    }
                    Err(error) => self.failed(error),
                }
            }
            Message::ArrangeIdentity(role) => {
                let active = self
                    .workspace_frame
                    .current(&self.config, &self.displays)
                    .and_then(|n| self.config.workspace_identities.scope(n));
                if let Some(scope) = active.filter(|scope| scope.role == role)
                    && !self.busy
                    && self.canvas.is_none()
                {
                    self.working("Opening workspace arrangement…");
                    return desktop_request(
                        "arrange-workspace",
                        "Arrange the widgets for this workspace",
                        self.config.widget_display.clone(),
                        false,
                        None,
                        Some(scope),
                    );
                }
            }
            Message::Motion(message) => return self.update_motion(message),
            Message::SidebarSlide(on) => self.save(json!({"sidebar_slide": on})),
            Message::ActivitySample(_) => {} // Handled before entering a settings action.
            Message::ActivityProfile(profile) => {
                let p = &self.config.activity_island;
                if !profile.matches(p) {
                    self.save_activity(profile.changes(p));
                }
            }
            Message::ActivityPreference(key, on) => self.save_activity(json!({key:on})),
            Message::ActivityLead(index) => {
                self.save_activity(json!({"lead_minutes":([5,10,15][index.min(2)])}))
            }
            Message::ActivityStyle(index) => {
                use crate::activity_island::preferences::IslandStyle;
                let style = IslandStyle::ALL[index.min(IslandStyle::ALL.len() - 1)];
                self.save_activity(json!({ "style": style.key() }))
            }
            Message::ActivityAppRule(index, rule) => {
                let mut rules = self.config.activity_island.app_rules.clone();
                match (rules.get_mut(index), rule) {
                    (Some(entry), Some(rule)) => entry.rule = rule,
                    (Some(_), None) => {
                        rules.remove(index);
                    }
                    (None, _) => return Task::none(),
                }
                self.save_activity(json!({ "app_rules": rules }));
            }
            Message::SettingsAnimations(on) => self.save(json!({"settings_animations": on})),
            Message::WindowStyle(style) => self.save(json!({"window_style": style})),
            Message::ShowExplanations(on) => {
                self.explained = None;
                self.save(json!({"show_explanations": on}))
            }
            Message::Explain(key) => {
                self.explained = (self.explained != Some((self.page, key)))
                    .then_some((self.page, key));
            }
            Message::ReadSystemMotion => {
                self.motion_generation = self.motion_generation.wrapping_add(1);
                let generation = self.motion_generation;
                return cosmic::task::future(async move {
                    let on = tokio::task::spawn_blocking(|| {
                        crate::desktop::DesktopStore::from_env()
                            .ok()
                            .and_then(|store| {
                                crate::desktop::motion::AppAnimations::for_store(&store)
                                    .read()
                                    .ok()
                            })
                    })
                    .await
                    .ok()
                    .flatten();
                    Message::SystemMotion(generation, on)
                });
            }
            Message::SystemMotion(generation, on) => {
                if generation == self.motion_generation {
                    self.system_animations = on.unwrap_or(false);
                    self.system_reduce_motion = on == Some(false);
                }
            }
            Message::WindowRules(message) => {
                if self.page == Page::DesktopWindowRules {
                    self.window_rules.update(message);
                }
            }
            Message::Shortcuts(message) => {
                if self.page == Page::DesktopShortcuts
                    || (self.page.shows_bindings()
                        && matches!(message, shortcuts::Message::Refresh))
                {
                    self.shortcuts.update(message);
                }
            }
            Message::Wallpaper(message) => return self.update_wallpaper(message),
            Message::ColorWell(message) => return self.update_color_well(message),
            Message::FontMenu(target) => {
                // Choosing a font of its own means not following the look.
                match target {
                    Some(FontTarget::Clock) => self.clock_custom = true,
                    Some(FontTarget::GlanceText | FontTarget::GlanceClock) => self.glance_custom = true,
                    _ => {}
                }
                self.font_menu = if self.font_menu == target {
                    None
                } else {
                    target
                };
                self.font_search.clear();
                self.font_page = 0;
                if self.font_menu.is_some() {
                    self.profiles.open_home();
                    let media = self.media_tasks();
                    if self.font_catalog.is_none() && !self.font_loading {
                        self.font_loading = true;
                        let fonts = cosmic::task::future(async {
                            Message::FontCatalogReady(
                                tokio::task::spawn_blocking(
                                    crate::desktop::appearance::catalog::FontCatalog::installed,
                                )
                                .await
                                .unwrap_or_default(),
                            )
                        });
                        return Task::batch([media, fonts]);
                    }
                    return media;
                }
            }
            Message::FontSearch(text) => {
                self.font_search = text;
                self.font_page = 0;
            }
            Message::FontPage(page) => {
                let total = self.widget_font_families().len();
                self.font_page = page.min(total.saturating_sub(1) / FONT_PAGE_SIZE);
            }
            Message::FontCatalogReady(catalog) => {
                self.font_loading = false;
                self.font_catalog = Some(catalog);
                self.font_page = 0;
            }
            Message::Window(control) => return native_jobs::window_action(control),
            Message::WidgetFont(target, family)
                if self.canvas.is_some()
                    && self.page == Page::Overview
                    && matches!(target, FontTarget::Text | FontTarget::Clock) =>
            {
                self.font_menu = None;
                let pointer = if target == FontTarget::Clock {
                    "/clock_font"
                } else {
                    "/widget_font"
                };
                return self.update_canvas(canvas::Message::Style(pointer, json!(family)));
            }
            Message::WidgetFont(target, family) => {
                self.font_menu = None;
                self.font_search.clear();
                match target {
                    FontTarget::Text => self.save(json!({ "widget_font": family })),
                    FontTarget::Clock => self.save(json!({ "clock_font": family })),
                    FontTarget::GlanceText => self.save_glance(json!({ "font": family })),
                    FontTarget::GlanceClock => self.save_glance(json!({ "clock_font": family })),
                }
            }
            Message::DesktopIcons(message) => {
                if self.page == Page::DesktopIcons {
                    self.desktop_icons.update(message);
                }
            }
            Message::SystemAppearance(message) => {
                // Windows draws window corners, outline and effects from it too.
                if matches!(
                    self.page,
                    Page::DesktopAppearance | Page::Themes | Page::DesktopWindows
                ) && let Some(id) = self.system_appearance.update(message)
                {
                    // A picker opened: focus its search and bring it into view.
                    return Task::batch([
                        cosmic::widget::text_input::focus(id),
                        system_appearance::reveal_picker(cosmic::widget::Id::new(
                            "settings-content",
                        )),
                    ]);
                }
            }
            Message::IconPacks(message) => return self.update_icon_packs(message),
            Message::CompareStyle(trial) => {
                if self.page == Page::Themes {
                    self.style_trial = trial;
                }
                return Task::none();
            }
            Message::Profiles(message) => return self.update_profiles(message),
            Message::LaunchWorkspace(edit) => return self.workspace_edit(edit),
            // The note card's "Write a note" puts the cursor in the editor
            // below it.
            Message::Tools(tools::Message::Card(crate::tools::cards::Action::NoteEdit)) => {
                return cosmic::widget::text_input::focus(cosmic::widget::Id::new(
                    "note-editor-text",
                ));
            }
            Message::Tools(message) => return self.update_tools(message),
            Message::EdgeMenu(edit) => return self.edge_menu_update(edit),
            Message::AdaptivePreview(look, phase) => {
                if self.page != Page::AdaptiveLooks {
                    return Task::none();
                }
                self.adaptive_look = look;
                self.adaptive_phase = phase;
                return self.update_profiles(profiles::Message::Select(
                    profiles::Selection::Preset(look.id(phase)),
                ));
            }
            Message::AdaptiveSource(source) => {
                self.adaptive_source = source;
            }
            Message::Automation(message) => return self.update_automation(message),
            Message::AppSettingsPage(page) => {
                if self.rail() { self.sidebar_menu = None; }
                if self.app_settings_page != page {
                    self.explained = None;
                }
                // Opening a Settings section is a real step: Back returns here.
                if self.page == Page::General && self.app_settings_page != page {
                    self.remember_route();
                }
                let navigate = if self.page != Page::General {
                    self.handle(Message::Page(Page::General))
                } else {
                    Task::none()
                };
                self.app_settings_page = page;
                self.support.report = None;
                if page == AppSettingsPage::WhatsNew {
                    self.record_notes_seen();
                }
                let support = if page == AppSettingsPage::Help {
                    self.load_support()
                } else {
                    Task::none()
                };
                self.search_selected = None;
                navigation::remember_app_destination(page);
                return Task::batch([
                    navigate,
                    support,
                    cosmic::iced::widget::scrollable::snap_to(
                        cosmic::widget::Id::new("settings-content"),
                        cosmic::iced::widget::scrollable::RelativeOffset {
                            x: None,
                            y: Some(0.),
                        },
                    ),
                ]);
            }
            Message::ToggleScene => {
                if self.collapsed_scenes.contains(&self.page) {
                    self.collapsed_scenes.retain(|page| *page != self.page);
                } else {
                    self.collapsed_scenes.push(self.page);
                }
            }
            Message::ToggleSampleWindows => {
                self.sample_windows = !self.sample_windows;
            }
            Message::ToggleSceneObjects => {
                self.scene_objects_open = !self.scene_objects_open;
            }
            Message::HomePart(part) => {
                if self.page == Page::Home && self.home_edit.look.is_none() {
                    return self.handle(Message::Page(part));
                }
            }
            Message::EndComparison => {
                self.visual.compare = false;
                return Task::none();
            }
            Message::HomeEdit(input) => return self.update_home(input),
            Message::GalleryVisible(_) => return Task::none(),
            Message::ContentScrolled(y) => {
                if self.search_query.is_empty() {
                    self.page_scroll.insert(self.page.key().into(), y);
                }
                return Task::none();
            }
            Message::Resized(size) => {
                self.cancel_home_grab();
                let was_rail = self.collapsed_rail();
                self.window = size;
                let rail = self.collapsed_rail();
                let has_query = !self.search_query.trim().is_empty();
                self.search_open = rail && (self.search_open || has_query);
                if rail != was_rail && has_query {
                    return cosmic::widget::text_input::focus(navigation::search_id());
                }
            }
            Message::Tick => {
                self.refresh_usage();
                self.calendar.refresh();
                match Config::try_load() {
                    Ok(config) => {
                        self.tools.sync_markets(&config.markets);
                        self.config = config;
                    }
                    Err(error)
                        if Config::path()
                            .as_deref()
                            .is_some_and(crate::design::storage::managed) =>
                    {
                        self.config.design_problem = Some(error);
                        self.design = design::State::load();
                        return Task::none();
                    }
                    // A file that became damaged: its repair, not defaults.
                    Err(_) => {
                        if let Some(damage) = Config::path()
                            .as_deref()
                            .and_then(crate::config::damaged_file)
                        {
                            self.config.design_problem = Some(damage);
                            self.config.settings_damaged = true;
                            self.design = design::State::load();
                            return Task::none();
                        }
                    }
                }
                self.placement.refresh(&self.config);
                self.refresh_canvas();
                if self.page.edits_wallpaper() {
                    self.rain.refresh_weather(&self.config);
                }
                if let Some(wizard) = self.wizard.as_mut() {
                    wizard.refresh_widgets(&self.config, &self.displays);
                }
                if self.config.has_custom_positions() || self.placement.dirty() {
                    self.reorder.cancel();
                }
                if !self.appearance_editing {
                    self.appearance_draft = self.config.appearance.clone();
                }
                if !self.notice_editing {
                    self.notice = self.config.meeting_notice_minutes.clamp(1, 60) as u16;
                }
                self.tools.refresh();
                let mut tasks = vec![self.sync_icon_packs()];
                if let Some(path) = settings_command_path() {
                    if let Ok(bytes) = std::fs::read(&path) {
                        let _ = std::fs::remove_file(path);
                        if let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                            if let Some(page) = value["page"].as_str() {
                                tasks.push(self.update(if page == "panel" {
                                    Message::OpenBar(crate::desktop::panels::PanelKind::Panel)
                                } else if page == HELP_PAGE {
                                    Message::AppSettingsPage(AppSettingsPage::Help)
                                } else if page == "weather" && self.config.location.is_none() {
                                    // The same shortcut when Settings is already running.
                                    Message::SearchResult(navigation::city_hit())
                                } else {
                                    Message::Page(Page::parse(page))
                                }));
                            }
                            // Capture audits drive the editor through its own
                            // messages instead of synthesizing desktop pointer input.
                            let commands = capture_commands();
                            if commands {
                                if let Some(state) = value["updates_fixture"].as_str() {
                                    self.updates.capture_fixture(state);
                                }
                                if let Some(action) = value["support"].as_str() {
                                    let action = match action {
                                        "report" => Some(Message::Support(support::Message::Preview(true))),
                                        "recent" => Some(Message::Page(Page::Changes)),
                                        "refresh" => Some(Message::Support(support::Message::Refresh)),
                                        _ => None,
                                    };
                                    if let Some(action) = action {
                                        tasks.push(self.update(action));
                                    }
                                }
                                if value["recent_details"] == true
                                    && let Some(entry) = self.support.local.recent.entries.last()
                                {
                                    tasks.push(self.update(Message::Support(
                                        support::Message::Details(Some(entry.id.clone())),
                                    )));
                                }
                                if value["toggle_scene"] == true {
                                    tasks.push(self.update(Message::ToggleScene));
                                }
                                if value["app_settings"] == "restore" {
                                    tasks.push(self.update(Message::Page(Page::Changes)));
                                }
                                if let Some(page) = value["app_settings"].as_str().and_then(|key| {
                                    AppSettingsPage::ALL.into_iter().find(|p| p.key() == key)
                                }) {
                                    tasks.push(self.update(Message::AppSettingsPage(page)));
                                }
                                // The same shortcuts used by Home and the
                                // keyboard, confined to isolated capture mode.
                                if value["back"] == true {
                                    tasks.push(self.update(Message::Back));
                                }
                                // Walks the setup wizard step by step for audits.
                                if let Some(action) = value["wizard"].as_str() {
                                    let message = match action {
                                        "open" => Some(Message::OpenWizard),
                                        "start" => Some(Message::Wizard(wizard::Message::Start)),
                                        "next" => Some(Message::Wizard(wizard::Message::Next)),
                                        "back" => Some(Message::Wizard(wizard::Message::Back)),
                                        "bars" => Some(Message::Wizard(wizard::Message::Show(
                                            wizard::Step::Bars,
                                        ))),
                                        "change" => {
                                            Some(Message::Wizard(wizard::Message::KeepBars(false)))
                                        }
                                        "order" => Some(Message::Wizard(wizard::Message::Show(
                                            wizard::Step::Arrange,
                                        ))),
                                        _ => None,
                                    };
                                    if let Some(message) = message {
                                        tasks.push(self.update(message));
                                    }
                                }
                                if let Some(preset) = value["try_preset"]
                                    .as_str()
                                    .and_then(crate::desktop::profiles::preset)
                                {
                                    tasks.push(self.update(Message::TryPreset(preset.id)));
                                }
                                if let Some(kind) = value["open_bar"].as_str().and_then(|name| {
                                    use crate::desktop::panels::PanelKind;
                                    match name {
                                        "dock" => Some(PanelKind::Dock),
                                        "panel" => Some(PanelKind::Panel),
                                        _ => None,
                                    }
                                }) {
                                    tasks.push(self.update(Message::OpenBar(kind)));
                                }
                                if let Some([widget, on]) =
                                    value["widget"].as_array().map(Vec::as_slice)
                                    && let (Some(widget), Some(on)) =
                                        (widget.as_str().and_then(Widget::parse), on.as_bool())
                                {
                                    tasks.push(self.update(Message::Widget(widget, on)));
                                }
                                if let Some(query) = value["search"].as_str() {
                                    tasks.push(self.update(Message::SearchSettings(query.into())));
                                }
                                if value["search_first"] == true {
                                    tasks.push(self.update(Message::SearchFirst));
                                }
                                if value["undo_preferences"] == true {
                                    tasks.push(self.update(Message::UndoPreferences));
                                }
                                if let Some(theme) = value["widget_theme"].as_str() {
                                    tasks.push(self.update(Message::Theme(theme.into())));
                                }
                                if let Some(source) = value["widget_colors"].as_str() {
                                    if let Some(source) = match source {
                                        "desktop" => Some(crate::config::ColorSource::Desktop),
                                        "custom" => Some(crate::config::ColorSource::Custom),
                                        _ => None,
                                    } {
                                        tasks.push(self.update(Message::WidgetColorSource(source)));
                                    }
                                }
                                for event in value["glance"].as_array().into_iter().flatten() {
                                    if let Some(message) = capture_glance(event) {
                                        tasks.push(self.update(message));
                                    }
                                }
                                if let Some(edit) = recipes::capture(&value["recipe"]) {
                                    tasks.push(self.update(Message::Recipe(edit)));
                                }
                                if let Some(edit) = moments::capture(&value["moment"]) {
                                    tasks.push(self.update(Message::Moment(edit)));
                                }
                                if let Some(command) = value["canvas"].as_str() {
                                    let edit = match command {
                                        "start" => Some(canvas::Message::Start),
                                        "cancel" => Some(canvas::Message::Cancel),
                                        "undo" => Some(canvas::Message::Undo),
                                        "apply" => self
                                            .canvas
                                            .as_ref()
                                            .map(|draft| canvas::Message::Apply(draft.id)),
                                        _ => None,
                                    };
                                    if let Some(edit) = edit {
                                        tasks.push(self.update(Message::Canvas(edit)));
                                    }
                                }
                                if let Some(edit) = canvas::capture_style(&value["canvas_style"]) {
                                    tasks.push(self.update(Message::Canvas(edit)));
                                }
                                for event in value["placement"].as_array().into_iter().flatten() {
                                    if let Some(message) = capture_placement(event) {
                                        if let placement::Message::Press(key) = &message {
                                            self.placement.select(key);
                                            continue;
                                        }
                                        tasks.push(self.update(Message::Placement(message)));
                                    }
                                }
                                if self.page.edits_bars() {
                                    let fixture = self
                                        .desktop
                                        .store()
                                        .and_then(crate::desktop::DesktopStore::fixture_root)
                                        .is_some_and(std::path::Path::is_dir);
                                    for event in value["desktop"].as_array().into_iter().flatten() {
                                        if let Some(message) =
                                            capture_desktop(event).filter(|message| {
                                                capture_allows(message.writes(), fixture)
                                            })
                                        {
                                            tasks
                                                .push(self.update(Message::DesktopEditor(message)));
                                        }
                                    }
                                }
                                if self.page == Page::DesktopAppearance {
                                    let fixture = self
                                        .system_appearance
                                        .store()
                                        .and_then(crate::desktop::DesktopStore::fixture_root)
                                        .is_some_and(std::path::Path::is_dir);
                                    for event in
                                        value["appearance"].as_array().into_iter().flatten()
                                    {
                                        if let Some(message) =
                                            capture_appearance(event).filter(|message| {
                                                capture_allows(message.writes(), fixture)
                                            })
                                        {
                                            tasks.push(
                                                self.update(Message::SystemAppearance(message)),
                                            );
                                        }
                                    }
                                }
                                if matches!(self.page, Page::DesktopProfiles | Page::Themes) {
                                    for event in value["profiles"].as_array().into_iter().flatten()
                                    {
                                        tasks.extend(self.capture_profiles(event));
                                    }
                                }
                                if self.page == Page::DesktopWindows {
                                    let fixture = self
                                        .windows
                                        .store()
                                        .and_then(crate::desktop::DesktopStore::fixture_root)
                                        .is_some_and(std::path::Path::is_dir);
                                    for event in value["windows"].as_array().into_iter().flatten() {
                                        if let Some(message) =
                                            capture_windows(event).filter(|message| {
                                                capture_allows(message.writes(), fixture)
                                            })
                                        {
                                            tasks.push(self.update(Message::Windows(message)));
                                        }
                                    }
                                }
                                if matches!(
                                    self.page,
                                    Page::DesktopWindows | Page::DesktopWorkspaces
                                ) {
                                    let fixture = self
                                        .workspaces
                                        .store()
                                        .and_then(crate::desktop::DesktopStore::fixture_root)
                                        .is_some_and(std::path::Path::is_dir);
                                    for event in
                                        value["workspaces"].as_array().into_iter().flatten()
                                    {
                                        if let Some(message) =
                                            capture_workspaces(event).filter(|message| {
                                                capture_allows(message.writes(), fixture)
                                            })
                                        {
                                            tasks.push(self.update(Message::Workspaces(message)));
                                        }
                                    }
                                }
                                if self.page == Page::DesktopMotion {
                                    let fixture = crate::desktop::DesktopStore::from_env()
                                        .ok()
                                        .and_then(|store| {
                                            store.fixture_root().map(|root| root.is_dir())
                                        })
                                        .unwrap_or(false);
                                    for event in value["motion"].as_array().into_iter().flatten() {
                                        if let Some((message, writes)) = capture_motion(event)
                                            && capture_allows(writes, fixture)
                                        {
                                            tasks.push(self.update(message));
                                        }
                                    }
                                }
                                if self.page == Page::DesktopWindowRules {
                                    let fixture = self
                                        .window_rules
                                        .store()
                                        .and_then(crate::desktop::DesktopStore::fixture_root)
                                        .is_some_and(std::path::Path::is_dir);
                                    for event in
                                        value["window_rules"].as_array().into_iter().flatten()
                                    {
                                        if let Some(message) =
                                            capture_window_rules(event).filter(|message| {
                                                capture_allows(message.writes(), fixture)
                                            })
                                        {
                                            tasks.push(self.update(Message::WindowRules(message)));
                                        }
                                    }
                                }
                                if self.page.edits_wallpaper() {
                                    let fixture = self
                                        .wallpaper
                                        .store()
                                        .and_then(crate::desktop::DesktopStore::fixture_root)
                                        .is_some_and(std::path::Path::is_dir);
                                    for event in value["wallpaper"].as_array().into_iter().flatten()
                                    {
                                        if let Some(message) =
                                            capture_wallpaper(event).filter(|message| {
                                                capture_allows(message.writes(), fixture)
                                            })
                                        {
                                            tasks.push(self.update(Message::Wallpaper(message)));
                                        }
                                    }
                                }
                                if self.page == Page::DesktopIcons {
                                    let fixture = self
                                        .desktop_icons
                                        .store()
                                        .and_then(crate::desktop::DesktopStore::fixture_root)
                                        .is_some_and(std::path::Path::is_dir);
                                    for event in
                                        value["desktop_icons"].as_array().into_iter().flatten()
                                    {
                                        if let Some(message) =
                                            capture_desktop_icons(event).filter(|message| {
                                                capture_allows(message.writes(), fixture)
                                            })
                                        {
                                            tasks.push(self.update(Message::DesktopIcons(message)));
                                        }
                                    }
                                }
                                if self.page == Page::DesktopShortcuts {
                                    let fixture = self
                                        .shortcuts
                                        .store()
                                        .and_then(crate::desktop::DesktopStore::fixture_root)
                                        .is_some_and(std::path::Path::is_dir);
                                    for event in value["shortcuts"].as_array().into_iter().flatten()
                                    {
                                        if let Some(message) =
                                            capture_shortcuts(event).filter(|message| {
                                                capture_allows(message.writes(), fixture)
                                            })
                                        {
                                            tasks.push(self.update(Message::Shortcuts(message)));
                                        }
                                    }
                                }
                                if self.page == Page::DesktopAutomation {
                                    let fixture = self
                                        .automation
                                        .store()
                                        .and_then(crate::desktop::DesktopStore::fixture_root)
                                        .is_some_and(std::path::Path::is_dir);
                                    for event in
                                        value["automation"].as_array().into_iter().flatten()
                                    {
                                        if let Some(message) =
                                            capture_automation(event).filter(|message| {
                                                capture_allows(message.writes(), fixture)
                                            })
                                        {
                                            tasks.push(self.update(Message::Automation(message)));
                                        }
                                    }
                                }
                                if self.page == Page::Devbox {
                                    for event in value["devbox"].as_array().into_iter().flatten() {
                                        if let Some(message) = capture_devbox(event) {
                                            tasks.push(self.update(message));
                                        }
                                    }
                                }
                            }
                            if let Some(id) = self.core.main_window_id() {
                                if commands && let Some(offset) = value["scroll"].as_f64() {
                                    tasks.push(cosmic::iced::widget::scrollable::snap_to(
                                        cosmic::widget::Id::new("settings-content"),
                                        cosmic::iced::widget::scrollable::RelativeOffset {
                                            x: None,
                                            y: Some(offset.clamp(0., 1.) as f32),
                                        },
                                    ));
                                }
                                // Screenshots only read the window into the capture folder.
                                if capture_dir().is_some() {
                                    tasks.push(cosmic::task::future(async {
                                        tokio::time::sleep(Duration::from_millis(500)).await;
                                        Message::Capture
                                    }));
                                }
                                if commands && value["close"].as_bool() == Some(true) {
                                    self.flush_edits();
                                    tasks.push(window::close(id));
                                } else {
                                    tasks.push(window::gain_focus(id));
                                }
                            }
                        }
                    }
                }
                if capture_dir().is_some() {
                    let key = format!(
                        "{}:{}:{:?}:{:?}:{:?}:{:?}:{}:{}:{}:{}:{}:{}:{:?}:{}:{}:{}:{}:{}:{:?}:{:?}",
                        format!("{}{}", self.automation.state_key(), self.motion.state_key()),
                        self.tools.state_key(),
                        self.page,
                        self.desktop.state_key(),
                        self.system_appearance.state_key(),
                        self.profiles.state_key(),
                        self.windows.state_key(),
                        self.workspaces.state_key(),
                        self.window_rules.state_key(),
                        self.shortcuts.state_key(),
                        self.wallpaper.state_key(),
                        self.desktop_icons.state_key(),
                        self.config,
                        self.status,
                        self.cities.len(),
                        self.city_search.searching,
                        self.restore_confirm,
                        self.folder_input,
                        self.devbox_reorder.source,
                        self.devbox_reorder.target
                    );
                    let key = format!(
                        "{key}:{}:{:?}:{:?}:{:?}",
                        self.search_query,
                        self.search_selected,
                        self.advanced_pages,
                        self.collapsed_scenes
                    );
                    let key = format!("{key}:{:?}:{:?}", self.recipe_editor, self.profiles.package);
                    if self.capture_key != key {
                        self.capture_key = key;
                        tasks.push(cosmic::task::future(async {
                            tokio::time::sleep(Duration::from_millis(300)).await;
                            Message::Capture
                        }));
                    }
                }
                return Task::batch(tasks);
            }
            Message::OpenWidgetStyle => {
                // A shared-style shortcut opens the picker even after a previous
                // visit to the font or color controls farther down the page.
                self.page_scroll.remove(Page::Themes.key());
                return self.handle(Message::Page(Page::Themes));
            }
            Message::Page(page) => {
                self.style_trial = None;
                self.focus_first_city = false;
                let reveal_widgets = page == Page::Widgets;
                // The old Day and night style page opens Time of day ready
                // for widget styles.
                if page == Page::Moments {
                    self.automation.widget_mode = Some(true);
                }
                let legacy_layout = page == Page::WidgetLayout;
                let page = page.canonical();
                if self.sidebar_menu != Some(page.menu()) || self.rail() {
                    self.sidebar_menu = None;
                }
                let from = self.page;
                // Held Dock or Panel item edits apply before the page goes.
                let held = if self.page != page {
                    self.apply_held_items()
                } else {
                    Task::none()
                };
                if self.page != page {
                    crate::usage::counts::page(page.usage_key());
                    // A previous page's change stays available in Recent
                    // changes and keyboard Undo, not as this task's footer.
                    self.undo_baseline = navigation::latest_desktop_change().map(|(_, _, id)| id);
                    self.undo_elsewhere = None;
                    if !self.quiet_navigation {
                        self.remember_route();
                        // Opened from a link; the sidebar sets this back.
                        self.from_sidebar = false;
                    }
                    self.object_tab = Default::default();
                    self.arranging = false;
                    self.note_leaving(page);
                    self.cancel_home_grab();
                    self.home_edit.look = None;
                }
                self.rain.glass_editor = false;
                if self.page != page && self.page.edits_wallpaper() {
                    // Keep values and transaction baselines; only stop rendering.
                    self.rain.preview = false;
                    self.rain.adjust = None;
                    self.rain.release_image();
                }
                self.devbox_reordering = false;
                self.devbox_reorder.cancel();
                self.help_open = None;
                self.color_well = None;
                self.shortcuts.cancel_recording();
                self.flush_edits();
                // An unsaved layout draft survives a visit to a widget's own
                // page; only an in-progress drag is abandoned.
                self.placement.leave();
                self.placement.refresh(&self.config);
                self.refresh_canvas();
                self.close_project_apps();
                if page == Page::Projects {
                    self.project_launchers.take();
                }
                if self.page == Page::Builder && page != Page::Builder {
                    self.assisted.close();
                }
                if page != self.page {
                    self.visual = visual::State::default();
                }
                self.page = page;
                if page.edits_wallpaper() {
                    self.rain.refresh_weather(&self.config);
                }
                self.search_open = false;
                remember_settings_page(page);
                navigation::select(&mut self.nav_model, page);
                self.search_query.clear();
                self.search_selected = None;
                self.refresh_latest_change();
                if page == Page::Themes {
                    self.refresh_corners();
                }
                self.desktop.drag.cancel();
                // The builder asks about the one-time widget update only
                // when Apply design needs it; that question stays with it.
                if from == Page::Builder && page != Page::Builder && self.design.apply_after {
                    self.design.review = false;
                    self.design.apply_after = false;
                }
                if matches!(
                    page,
                    Page::DesktopAppearance
                        | Page::DesktopWindows
                        | Page::Home
                        | Page::ActivityIsland
                ) {
                    self.system_appearance.open();
                }
                let mut resumed = false;
                if let Some(kind) = navigation::preview_kind(page) {
                    self.profiles.open();
                    if self.profiles.owner() != kind || !self.profiles.review_open() {
                        resumed = self.profiles.enter(kind);
                    }
                    // An Appearance choice left before it could apply (the
                    // worker was busy) has no Apply button; finish it now.
                    if resumed && page.edits_style() {
                        self.theme_instant = true;
                    }
                }
                self.sync_home_picture(page, true);
                if matches!(
                    page,
                    Page::DesktopAutomation
                        | Page::Moments
                        | Page::Desktop
                        | Page::DesktopProfiles
                        | Page::AdaptiveLooks
                ) {
                    self.automation.open();
                }
                if page.edits_style() {
                    self.wallpaper.open();
                    self.system_appearance.open();
                    // Appearance's surface controls edit the shared material.
                    self.save_material_draft();
                    self.material_target = crate::materials::Target::Shared;
                }
                if page == Page::AdaptiveLooks {
                    self.adaptive_source = if self.automation.solar.weather_enabled {
                        crate::automation::solar::Source::Weather
                    } else {
                        crate::automation::solar::Source::Manual
                    };
                    if !resumed {
                        self.profiles.update(profiles::Message::Select(
                            profiles::Selection::Preset(self.adaptive_look.id(self.adaptive_phase)),
                        ));
                    }
                }
                if from == Page::EdgeMenu && page != Page::EdgeMenu {
                    self.edge_menu.leave();
                }
                let page_editor = self.open_page_editor(page);
                if !self.error {
                    self.status = if matches!(page, Page::Overview | Page::WidgetLayout)
                        && self.placement.dirty()
                    {
                        "Layout draft · Save layout to apply"
                    } else {
                        page.save_hint()
                    }
                    .into();
                }
                let tools = page
                    .tool()
                    .map(|tool| self.tools.open(tool, &self.config))
                    .unwrap_or_else(Task::none);
                self.reorder.cancel();
                self.devbox_reorder.cancel();
                self.restore_confirm = false;
                if self.stop_using != StopUsing::Working {
                    self.stop_using = StopUsing::Closed;
                }
                let scroll = cosmic::iced::widget::scrollable::scroll_to(
                    cosmic::widget::Id::new("settings-content"),
                    cosmic::iced::widget::scrollable::AbsoluteOffset {
                        x: None,
                        y: Some(self.page_scroll.get(page.key()).copied().unwrap_or(0.)),
                    },
                );
                if legacy_layout {
                    self.arranging = self.canvas.is_some();
                }
                let reveal = if reveal_widgets {
                    navigation::reveal("desktop-widgets")
                } else {
                    Task::none()
                };
                let changes = if page == Page::Changes {
                    // Back returns to the list as it was left.
                    if !self.quiet_navigation
                        && !matches!(from, Page::Changes | Page::PendingChanges)
                    {
                        // Arriving fresh shows everything, not a filter left on.
                        self.support.filter = support::Filter::All;
                    }
                    self.load_support()
                } else {
                    Task::none()
                };
                return Task::batch([
                    held,
                    page_editor,
                    scroll,
                    reveal,
                    navigation::reveal_in_sidebar(page),
                    changes,
                    if checks_service_on_entry(page)
                        || (navigation::widget_of(page).is_some() && !self.service_known)
                    {
                        service_task()
                    } else {
                        Task::none()
                    },
                    self.media_tasks(),
                    if page == Page::DesktopAppearance {
                        self.open_icon_packs()
                    } else {
                        Task::none()
                    },
                    tools,
                    if page == Page::Calendar {
                        self.calendar.check(false)
                    } else {
                        Task::none()
                    },
                ]);
            }
            Message::RefreshService => {
                if !self.busy {
                    return service_task();
                }
            }
            Message::LibrarySearch(query) => {
                self.library_query = query;
            }
            Message::LibraryOnDesktop(selected) => {
                self.library_on_desktop = selected;
            }
            Message::Widget(widget, visible) => {
                let mut config = Config::load();
                match config.save_widget(widget, visible) {
                    Ok(()) => {
                        self.config = config;
                        self.placement.refresh(&self.config);
                        self.refresh_canvas();
                        self.saved();
                    }
                    Err(error) => self.failed(error),
                }
            }
            Message::RefreshInterval(widget, seconds) => {
                match Config::save_refresh(widget, seconds) {
                    Ok(config) => {
                        self.config = config;
                        self.saved();
                    }
                    Err(error) => self.failed(error),
                }
            }
            Message::Move(widget, direction) => {
                let mut config = Config::load();
                if config.has_custom_positions() || self.placement.dirty() {
                    return Task::none();
                }
                let mut order = config.ordered_right_cards();
                if let Some(index) = order.iter().position(|item| *item == widget) {
                    let target = index as i32 + direction;
                    if (0..order.len() as i32).contains(&target) {
                        order.swap(index, target as usize);
                        match config.save_order(&order) {
                            Ok(()) => {
                                self.config = config;
                                self.saved();
                            }
                            Err(error) => self.failed(error),
                        }
                    }
                }
            }
            Message::DragStart(widget) => {
                if self.page == Page::Overview
                    && self.devbox_reorder.source.is_none()
                    && !self.config.has_custom_positions()
                    && !self.placement.dirty()
                    && !self.placement.dragging()
                    && self.config.ordered_right_cards().contains(&widget)
                {
                    self.reorder.start(widget);
                }
            }
            Message::DragOver(widget) => self.reorder.over(widget),
            Message::DragLeave(widget) => self.reorder.leave(widget),
            Message::DragCancel => {
                self.reorder.cancel();
                self.devbox_reorder.cancel();
            }
            Message::DragDrop => {
                if self.devbox_reorder.source.is_some() {
                    let config = match Config::try_load() {
                        Ok(config) => config,
                        Err(error) => {
                            self.devbox_reorder.cancel();
                            self.failed(error);
                            return Task::none();
                        }
                    };
                    let mut order = config.devbox.ordered_sections();
                    self.config = config;
                    if self.devbox_reorder.finish(&mut order) {
                        self.save_devbox_order(&order);
                    }
                    return Task::none();
                }
                let mut config = Config::load();
                if config.has_custom_positions() || self.placement.dirty() {
                    self.reorder.cancel();
                    return Task::none();
                }
                let mut order = config.ordered_right_cards();
                if self.reorder.finish(&mut order) {
                    match config.save_order(&order) {
                        Ok(()) => {
                            self.config = config;
                            self.saved();
                        }
                        Err(error) => self.failed(error),
                    }
                }
            }
            Message::Devbox(key, value) => match Config::save_devbox(json!({key: value})) {
                Ok(config) => {
                    self.config = config;
                    self.saved();
                }
                Err(error) => self.failed(error),
            },
            Message::DevboxHistory(key, value) => match Config::save_devbox_history(key, value) {
                Ok(config) => {
                    self.config = config;
                    self.saved();
                }
                Err(error) => self.failed(error),
            },
            Message::DevboxReorder(on) => {
                self.devbox_reordering = on;
                self.devbox_reorder.cancel();
            }
            Message::WatchKind(kind) => {
                self.watch_draft.0 = kind.min(3);
                self.watch_error = None;
            }
            Message::WatchName(text) => {
                self.watch_draft.1 = text.chars().take(256).collect();
                self.watch_error = None;
            }
            Message::WatchAdd => {
                use crate::config::Watched;
                let text = self.watch_draft.1.trim().to_string();
                // A unit typed without its kind is a service.
                let unit = |name: &str| {
                    if name.contains('.') {
                        name.to_string()
                    } else {
                        format!("{name}.service")
                    }
                };
                let watched = match self.watch_draft.0 {
                    0 => Some(Watched::UserUnit { name: unit(&text) }),
                    1 => Some(Watched::SystemUnit { name: unit(&text) }),
                    2 => Some(Watched::Container { name: text.clone() }),
                    _ => text.parse().ok().map(|port| Watched::Port { port }),
                }
                .filter(Watched::valid);
                let mut list = self.config.devbox.watched.clone();
                self.watch_error = match watched {
                    None => Some(
                        "Use a service or container name (letters, digits, . _ -) or a port \
                         from 1 to 65535."
                            .into(),
                    ),
                    Some(_) if list.len() >= crate::config::MAX_WATCHED => Some(
                        "The System monitor watches six at most. Remove one to add another."
                            .into(),
                    ),
                    Some(watched) if list.contains(&watched) => Some("Already watched.".into()),
                    Some(watched) => {
                        list.push(watched);
                        match Config::save_devbox(json!({"watched": list})) {
                            Ok(config) => {
                                self.config = config;
                                self.watch_draft.1.clear();
                                self.saved();
                                None
                            }
                            Err(error) => Some(error),
                        }
                    }
                };
            }
            Message::WatchRemove(index) => {
                let mut list = self.config.devbox.watched.clone();
                if index < list.len() {
                    list.remove(index);
                    match Config::save_devbox(json!({"watched": list})) {
                        Ok(config) => {
                            self.config = config;
                            self.saved();
                        }
                        Err(error) => self.failed(error),
                    }
                }
            }
            Message::DevboxDetails(section) => {
                if self.devbox_details.contains(&section) {
                    self.devbox_details.retain(|item| *item != section);
                } else {
                    self.devbox_details.push(section);
                }
            }
            Message::GlanceSection(key, value) => self.save_glance(json!({key: value})),
            Message::GlanceTomorrow(value) => self.save_glance(json!({"show_tomorrow": value})),
            Message::ToggleSection(key) => {
                if !self.open_sections.remove(key) {
                    self.open_sections.insert(key);
                    if key == "weather-compare" {
                        return navigation::reveal("weather-layout");
                    }
                }
            }
            Message::ToggleHelp(key) => {
                self.help_open = (self.help_open != Some(key)).then_some(key);
            }
            // With a widget style applied, choosing a background here keeps
            // this widget's own instead of the style's surface.
            Message::GlanceStyle(value) => self.save_glance(json!({
                "style": value,
                "own_background": self.config.appearance.family.is_some(),
            })),
            Message::GlanceMatchWidgets => self.save_glance(json!({"own_background": false})),
            // Following puts back what the last applied look chose (or the
            // plain widget style), never just clearing the look's choices.
            Message::GlanceFollowStyle(follow) => {
                self.glance_custom = !follow;
                if follow {
                    self.font_menu = None;
                    let target = self.profiles.applied_style();
                    if profiles::LookStyle::of(&self.config).glance != target.glance {
                        self.save_glance(target.glance);
                    }
                }
            }
            Message::ClockFollowStyle(follow) => {
                self.clock_custom = !follow;
                if follow {
                    self.font_menu = None;
                    let target = self.profiles.applied_style();
                    let now = profiles::LookStyle::of(&self.config);
                    if now.clock != target.clock || now.clock_font != target.clock_font {
                        // One write, so one Undo puts the whole clock back.
                        match Config::save_clock_style(target.clock, target.clock_font) {
                            Ok(config) => {
                                self.config = config;
                                self.saved();
                            }
                            Err(error) => self.failed(error),
                        }
                    }
                }
            }
            Message::GlanceDensity(value) => self.save_glance(json!({"density": value})),
            Message::GlanceOpacity(value) => self.save_glance(json!({"opacity": value})),

            Message::DevboxMove(section, direction) => {
                if self.page != Page::Devbox
                    || self.devbox_reorder.source.is_some()
                    || self.reorder.source.is_some()
                    || self.placement.dragging()
                {
                    return Task::none();
                }
                let config = match Config::try_load() {
                    Ok(config) => config,
                    Err(error) => {
                        self.failed(error);
                        return Task::none();
                    }
                };
                let mut order = config.devbox.ordered_sections();
                self.config = config;
                if let Some(index) = order.iter().position(|item| *item == section) {
                    let target = index as i32 + direction.signum();
                    if target != index as i32 && (0..order.len() as i32).contains(&target) {
                        order.swap(index, target as usize);
                        self.save_devbox_order(&order);
                    }
                }
            }
            Message::DevboxDragStart(section) => {
                if self.page == Page::Devbox
                    && self.reorder.source.is_none()
                    && !self.placement.dragging()
                {
                    self.devbox_reorder.start(section);
                }
            }
            Message::DevboxDragOver(section) => self.devbox_reorder.over(section),
            Message::DevboxDragLeave(section) => self.devbox_reorder.leave(section),
            Message::ArrangeDesktop => {
                if self.busy {
                    return Task::none();
                }
                self.working("Opening desktop arrangement…");
                return desktop_command_on_display(
                    "arrange",
                    "Drag widgets, then save your layout",
                    self.placement.display.clone(),
                );
            }
            Message::ArrangeWidgets => {
                if self.busy || self.canvas.is_some() {
                    return Task::none();
                }
                if self.widgets_stopped() || !desktop_arrange_available(&self.config) {
                    return self.update(Message::Canvas(canvas::Message::Start));
                }
                self.working("Opening desktop arrangement…");
                return desktop_command(
                    "arrange",
                    "Drag widgets, then save your layout",
                    self.placement.display.clone(),
                    true,
                );
            }
            Message::LocateWidget(widget) => {
                if self.busy || self.canvas.is_some() || self.widgets_stopped()
                    || !self.config.data_visible(widget)
                {
                    return Task::none();
                }
                self.working("Finding widget…");
                return desktop_request("locate", "Highlight requested on the desktop", None, false, Some(widget), None);
            }
            Message::ArrangeWidget(widget) => {
                if self.busy || self.canvas.is_some() {
                    return Task::none();
                }
                // Combined widgets move as the Daily overview card.
                let picked = self.config.widget_host(widget);
                // Only a widget the desktop shows can be picked there.
                if self.widgets_stopped()
                    || !desktop_arrange_available(&self.config)
                    || !self.config.widget_visible(picked)
                {
                    return self.update(Message::EditWidgetLayout(widget));
                }
                self.working("Opening desktop arrangement…");
                return desktop_request(
                    "arrange",
                    "Drag widgets, then save your layout",
                    self.placement.display.clone(),
                    true,
                    Some(picked),
                    None,
                );
            }
            Message::ArrangeWidgetHere(widget, error) => {
                self.busy = false;
                eprintln!("Arrange on desktop: {error}");
                let task = self.update(Message::EditWidgetLayout(widget));
                if self.canvas.is_some() {
                    self.status =
                        "The desktop couldn’t open its editor, so you can move it here".into();
                    self.error = false;
                } else if !self.error {
                    self.failed(error);
                }
                return task;
            }
            Message::ArrangeHere(error) => {
                self.busy = false;
                eprintln!("Arrange on desktop: {error}");
                let task = self.update(Message::Canvas(canvas::Message::Start));
                if self.canvas.is_some() {
                    self.status = "The desktop couldn’t open its editor, so you can arrange here".into();
                    self.error = false;
                } else if !self.error {
                    self.failed(error);
                }
                return task;
            }
            Message::OpenDesktop(page) => {
                return run_command(
                    "/usr/bin/cosmic-settings".into(),
                    vec![page.into()],
                    "System settings opened",
                );
            }
            Message::CalendarPrivacy(value) => self.save(json!({"calendar_private": value})),
            Message::Today(value) => self.save(json!({"calendar_show_today": value})),
            Message::Tomorrow(value) => self.save(json!({"calendar_show_tomorrow": value})),
            Message::CalendarOption(key, value) => {
                if CALENDAR_OPTIONS.contains(&key) {
                    self.save(json!({ key: value }));
                }
            }
            Message::CalendarDays(index) => {
                if let Some(&(today, tomorrow, week)) = CALENDAR_DAYS.get(index) {
                    self.save(json!({
                        "calendar_show_today": today,
                        "calendar_show_tomorrow": tomorrow,
                        "calendar_show_week": week,
                    }));
                }
            }
            Message::WeatherLayout(layout) => self.save_weather(json!({"layout": layout})),
            Message::WeatherOutlookPart(part, on) => self.save_weather(json!({(part.key()): on})),
            Message::WeatherFahrenheit(on) => self.save_weather(json!({"fahrenheit": on})),
            Message::WeatherDewPoint(on) => self.save_weather(json!({"show_dew_point": on})),
            Message::Notice(value) => {
                self.notice = value;
                self.notice_editing = true;
                // Gesture completion commits; idle time is not completion.
            }
            Message::SaveNotice | Message::SaveAppearance | Message::FlushEdits => {
                self.flush_edits()
            }
            Message::CommitEdits(_) | Message::BarItemsDue(_) => {}
            Message::MaterialTarget(target) => {
                self.save_material_draft();
                if self.native_busy {
                    self.native_deferred
                        .push_back(Message::MaterialTarget(target));
                    return Task::none();
                }
                self.material_target = target;
            }
            Message::OpenWidgetFinish => {
                self.material_target = crate::materials::Target::Widgets;
                return self.handle(Message::Page(Page::Appearance));
            }
            Message::MaterialChoose(kind) => {
                self.flush_edits();
                if self.native_busy {
                    self.native_deferred
                        .push_back(Message::MaterialChoose(kind));
                    return Task::none();
                }
                self.material_draft = None;
                self.material_baseline = None;
                let current = self.config.materials.effective(self.material_target);
                self.apply_material(kind.map(|kind| {
                    current
                        .filter(|f| f.kind == kind)
                        .unwrap_or_else(|| crate::materials::Finish::new(kind))
                }));
            }
            Message::MaterialAdjust(open) => self.material_adjust = open,
            Message::MaterialValue(opacity, value) => {
                if self.material_draft.is_none() {
                    self.material_baseline = Some(self.config.materials);
                }
                if let Some(mut finish) = self
                    .material_draft
                    .or(self.config.materials.effective(self.material_target))
                {
                    if opacity {
                        finish.opacity = Some(value);
                    } else {
                        finish.tint = value;
                    }
                    self.material_draft = Some(finish);
                }
            }
            Message::MaterialSave => self.save_material_draft(),
            Message::WindowTone(tone) => self.window_tone_drag = Some(tone),
            // One applied change per gesture, undone from the footer.
            Message::WindowToneSave => {
                if let Some(tone) = self.window_tone_drag {
                    return Task::done(cosmic::Action::App(Message::Profiles(
                        profiles::Message::WindowTone(tone),
                    )));
                }
            }
            Message::WidgetCorners(radius) => {
                self.flush_edits();
                self.save_appearance(json!({"corner_radius": radius}));
                self.refresh_corners();
            }
            Message::Corners(step) => {
                self.flush_edits();
                if self.error {
                    return Task::none();
                }
                let result = crate::desktop::actions::history_store()
                    .map_err(|error| error.to_string())
                    .and_then(|store| corners::apply(&store, step));
                // A write advances the store revision, which refreshes every
                // page and the Undo target once this message is done.
                match result {
                    Ok(_) => self.saved(),
                    Err(error) => self.failed(error),
                }
            }
            Message::ActionShortcut(action) => {
                let navigation = self.handle(Message::Page(Page::DesktopShortcuts));
                // A form parked in Shortcuts belongs to its author. Reopen
                // that page intact until the existing edit is resolved.
                if self.page != Page::DesktopShortcuts || self.shortcuts.busy() {
                    return navigation;
                }
                if let Some(row) = self.shortcuts.action_row(action) {
                    let form =
                        self.handle(Message::Shortcuts(shortcuts::Message::Edit(row.target())));
                    return Task::batch([navigation, form]);
                }
                let form = self.handle(Message::Shortcuts(shortcuts::Message::Add));
                let name = self.handle(Message::Shortcuts(shortcuts::Message::Name(action.name())));
                let command = self.handle(Message::Shortcuts(shortcuts::Message::Command(
                    action.command(),
                )));
                return Task::batch([navigation, form, name, command]);
            }
            Message::ChooseWidgetFolder => {
                if self.edge_menu.folder_pending {
                    return Task::none();
                }
                self.edge_menu.folder_pending = true;
                return cosmic::task::future(async {
                    use cosmic::dialog::file_chooser::{self, open::Dialog};
                    Message::WidgetFolderChosen(
                        match Dialog::new()
                            .title("Choose a folder for this widget")
                            .open_folder()
                            .await
                        {
                            Ok(response) => response
                                .url()
                                .to_file_path()
                                .map(Some)
                                .map_err(|_| "Choose a local folder".into()),
                            Err(file_chooser::Error::Cancelled) => Ok(None),
                            Err(error) => Err(format!("Could not choose folder: {error}")),
                        },
                    )
                });
            }
            Message::WidgetFolderChosen(result) => {
                self.edge_menu.folder_pending = false;
                match result {
                    Ok(Some(path)) => {
                        return self.update(Message::Tools(tools::Message::Option(
                            Widget::Folder,
                            "path",
                            json!(path),
                        )));
                    }
                    Err(error) => self.failed(error),
                    Ok(None) => {}
                }
            }
            Message::Rain(edit) => match edit {
                rain::Edit::OpenGlass => {
                    let task = self.handle(Message::SearchResult(navigation::WIDGET_GLASS));
                    self.search_selected = None;
                    return task;
                }
                rain::Edit::Library => {
                    self.rain.library_open = !self.rain.library_open;
                    self.rain.confirm_remove = false;
                }
                rain::Edit::OpenWidgetFinish(widget) => {
                    let task = self.update(Message::SearchResult(navigation::WIDGET_GLASS));
                    self.search_selected = None;
                    self.rain.library_open = true;
                    self.rain.finish_widget = Some(widget);
                    self.rain.current_finish = rain::FinishTarget::Individual(widget);
                    self.rain.finish_name.clear();
                    return task;
                }
                rain::Edit::SelectFinish(target) => {
                    let base = self.wallpaper.effect().unwrap_or(&self.config.rain);
                    if target.saved().is_some_and(|id| !base.finishes.entries.contains_key(&id))
                        || target.individual().is_some_and(|w| Some(w) != self.rain.finish_widget)
                    {
                        return Task::none();
                    }
                    self.rain.current_finish = target;
                    self.rain.finish_name = target.saved()
                        .and_then(|id| base.finishes.entries.get(&id))
                        .map(|f| f.name.clone())
                        .unwrap_or_default();
                    self.rain.confirm_remove = false;
                    self.color_well = None;
                }
                rain::Edit::FinishName(name) => {
                    self.rain.finish_name = name;
                    self.rain.confirm_remove = false;
                }
                rain::Edit::StoreFinish { copy } => {
                    let mut p = self.wallpaper.effect().unwrap_or(&self.config.rain).clone();
                    let id = self.rain.current_finish.saved();
                    let name = self.rain.finish_name.trim();
                    if copy {
                        let from = self.rain.current_finish.read(&p);
                        let suggested = id
                            .filter(|id| p.finishes.entries.get(id).is_some_and(|f| f.name == name))
                            .and_then(|id| p.finishes.copy_name(id));
                        let title = suggested.as_deref().unwrap_or(name);
                        let Some(id) = p.finishes.insert(title, from.glass, from.refraction) else {
                            return Task::none();
                        };
                        self.rain.finish_name = title.to_owned();
                        self.rain.current_finish = rain::FinishTarget::Saved(id);
                    } else if let Some(id) = id
                        && p.finishes.valid_name(name, Some(id))
                        && let Some(f) = p.finishes.entries.get_mut(&id)
                    {
                        f.name = name.to_owned();
                    } else {
                        return Task::none();
                    }
                    self.rain.confirm_remove = false;
                    return Task::done(cosmic::Action::App(Message::Rain(rain::Edit::Set(p))));
                }
                rain::Edit::RemoveFinish => {
                    if self.rain.confirm_remove
                        && let Some(id) = self.rain.current_finish.saved()
                    {
                        self.rain.current_finish = self.rain.finish_widget
                            .map_or(rain::FinishTarget::Shared, rain::FinishTarget::Individual);
                        let mut p = self.wallpaper.effect().unwrap_or(&self.config.rain).clone();
                        p.finishes.remove(id);
                        self.rain.finish_name.clear();
                        self.rain.confirm_remove = false;
                        return Task::done(cosmic::Action::App(Message::Rain(rain::Edit::Set(p))));
                    }
                    self.rain.confirm_remove = true;
                }
                rain::Edit::LinkFinish(w, id) => {
                    let mut p = self.wallpaper.effect().unwrap_or(&self.config.rain).clone();
                    p.finishes.set_individual(w, None);
                    match id {
                        Some(id) if p.finishes.entries.contains_key(&id) => {
                            p.finishes.links.insert(w, id);
                            p.enabled = true;
                            p.effect = crate::rain::Effect::Lens;
                        }
                        None => {
                            p.finishes.links.remove(&w);
                        }
                        _ => return Task::none(),
                    }
                    return Task::done(cosmic::Action::App(Message::Rain(rain::Edit::Set(p))));
                }
                rain::Edit::GlassExample(widget) => {
                    self.rain.glass_example = Some(widget);
                }
                rain::Edit::GlassTab(tab) => {
                    self.rain.glass_tab = tab;
                    self.color_well = None;
                }
                rain::Edit::Lifecycle(state) => self.rain.lifecycle = state,
                rain::Edit::Draft(p) if self.page.edits_wallpaper() => {
                    self.wallpaper.begin_gesture();
                    if let Err(error) = self.wallpaper.stage_effect(p) {
                        self.failed(error);
                    }
                }
                rain::Edit::Set(p) if self.page.edits_wallpaper() => {
                    self.set_effect(p);
                }
                // Only which controls show; nothing is staged or saved.
                rain::Edit::Adjust(effect) => self.rain.adjust = Some(effect),
                rain::Edit::Preview(on) => self.rain.preview = on,
                // Finishes a preview gesture; Apply owns the write.
                rain::Edit::Commit => self.wallpaper.finish_gesture(),
                _ => {}
            },
            Message::MaterialMotion(on) => self.save(json!({"material_motion":on})),
            Message::AppearancePreview(widget) => self.appearance_preview = widget,
            Message::WidgetSurface(value) => self.save_appearance(json!({"surface":value})),
            Message::ResetThemeSurface(domain) => {
                self.profiles.open();
                self.profiles
                    .update(profiles::Message::ResetSurface(domain));
                self.profiles.update(profiles::Message::Apply);
                return self.after_desktop_change();
            }
            Message::LivingTheme(effect, on) => {
                self.flush_edits();
                self.save_appearance(json!({(effect.key()):on}));
            }
            Message::ContrastAssist(on) => {
                self.flush_edits();
                self.save_appearance(json!({"contrast_assist":on}));
            }
            Message::AppearanceValue(AppearanceControl::Opacity, value)
                if self.config.materials.widgets().is_some() =>
            {
                self.material_target = crate::materials::Target::Widgets;
                if self.material_draft.is_none() {
                    self.material_baseline = Some(self.config.materials);
                }
                let mut f = self.config.materials.widgets().unwrap();
                f.opacity = Some(value as u8);
                self.material_draft = Some(f);
            }
            Message::AppearanceValue(control, value) => {
                self.appearance_editing = true;
                if !self.appearance_pending.contains(&control) {
                    self.appearance_pending.push(control);
                }
                match control {
                    AppearanceControl::Opacity => self.appearance_draft.opacity = value as u8,
                    AppearanceControl::Tint => {
                        self.appearance_draft.widget_tint = value.min(100) as u8
                    }
                    AppearanceControl::Corners => self.appearance_draft.corner_radius = value,
                    AppearanceControl::Border => self.appearance_draft.border_opacity = value as u8,
                }
                // Gesture completion commits; idle time is not completion.
            }
            Message::AppearancePreset(opacity, corners, border) => {
                self.flush_edits();
                self.save_appearance(
                    json!({"opacity": opacity, "corner_radius": corners, "border_opacity": border}),
                );
            }
            Message::MatchWallpaper(value) => {
                if self.busy {
                    return Task::none();
                }
                self.flush_edits();
                self.save_appearance(json!({"match_wallpaper": value}));
                if !self.error && value && !preview() {
                    self.working("Applying the matching wallpaper…");
                    return controller(
                        vec!["theme".into(), self.config.theme.clone()],
                        "Palette and wallpaper matched",
                    );
                }
            }
            Message::MatchCosmicColors(value) => {
                if self.busy {
                    return Task::none();
                }
                let had_edits = !self.appearance_pending.is_empty() || self.notice_editing;
                self.flush_edits();
                if had_edits && self.error {
                    return Task::none();
                }
                if preview() {
                    self.save_appearance(json!({"match_cosmic_colors": value}));
                } else {
                    self.working(if value {
                        "Matching COSMIC colors…"
                    } else {
                        "Stopping COSMIC color matching…"
                    });
                    return controller(
                        vec![
                            "cosmic-colors".into(),
                            if value { "on" } else { "off" }.into(),
                        ],
                        if value {
                            "COSMIC colors matched"
                        } else {
                            "COSMIC color matching off"
                        },
                    );
                }
            }
            Message::ClockFormat(value) => self.save_clock(json!({"format_24h": value})),
            Message::ClockDate(value) => self.save_clock(json!({"show_date": value})),
            Message::ClockClickThrough(value) => self.save_clock(json!({"click_through": value})),
            Message::ClockAlignment(value) => self.save_clock(json!({"alignment": value})),
            Message::ClockScale(value) => self.clock_scale_step(value),
            Message::ClockScaleCommit => return self.clock_scale_commit(),
            Message::ClockScaleReset => {
                self.clock_scale_step(100);
                return self.clock_scale_commit();
            }
            Message::ClockScaleSaved(result) => return self.clock_scale_saved(*result),

            Message::ClockVertical(value) => self.save_clock(json!({"center_vertically": value})),
            Message::DepthPreviewReady(id, pixels) => self.depth_preview.ready(id, pixels),
            Message::ClockStage(edit) => return self.update_clock_stage(edit),
            Message::Moment(edit) => self.update_moment(edit),
            Message::OpenRecipe(kind) => {
                let task = self.update(Message::Page(Page::Builder));
                if self.recipe_editor.dirty() {
                    if self.recipe_editor.draft.kind != kind {
                        self.recipe_editor.notice = Some(format!(
                            "Your {} preview is kept. Apply or discard it before opening {}.",
                            self.recipe_editor.draft.kind.title(),
                            kind.title(),
                        ));
                        self.recipe_editor.error = false;
                    }
                    return task;
                }
                if let Some(recipe) = self.config.recipes.get(kind).cloned() {
                    self.recipe_editor.expected =
                        self.recipe_editor.library.entries.get(&recipe.id).cloned();
                    self.recipe_editor.draft = recipe;
                    self.recipe_editor.notice = None;
                    self.recipe_editor.error = false;
                } else {
                    self.recipe_editor.update(recipes::Message::New(kind));
                }
                return task;
            }
            Message::Assisted(action) => return self.update_assisted(action),
            Message::Visual(action) => return self.update_visual(action),
            Message::Recipe(edit) => self.update_recipe(edit),
            Message::Design(edit) => return self.update_design(edit),
            Message::ClockDepth(value) => {
                self.scenes.resume = false;
                self.save_clock(json!({"depth": value}));
            }
            Message::SceneModel(event) => return self.update_scene(event),
            Message::ClockLighting(value) => self.save_clock(json!({"lighting": value})),
            Message::UseRidgeWallpaper => {
                // Applied on Wallpaper, where the change shows and its Undo lives.
                let page = self.update(Message::Page(Page::DesktopWallpaper));
                let select = self.update(Message::Wallpaper(wallpaper::Message::Select(
                    wallpaper::Pick::Bundled("halcyon-ridge".into()),
                )));
                return Task::batch([page, select]);
            }
            Message::ChooseScenePicture => {
                let page = self.update(Message::Page(Page::DesktopWallpaper));
                let choose = self.update(Message::Wallpaper(wallpaper::Message::AddPicture));
                return Task::batch([page, choose]);
            }
            edit @ (Message::ClockFace(_)
            | Message::ClockWeight(_)
            | Message::ClockItalic(_)
            | Message::ClockSurface(_)) => {
                let (key, value) = moments::clock_style_edit(&edit).unwrap();
                self.save_clock(json!({key: value}));
            }
            Message::Theme(theme) => {
                if self.busy {
                    return Task::none();
                }
                return self.update_wallpaper(wallpaper::Message::Palette(theme));
            }
            Message::WidgetColorSource(source) => {
                self.flush_edits();
                match Config::save_widget_color_source(source) {
                    Ok(config) => {
                        self.config = config;
                        self.appearance_draft = self.config.appearance.clone();
                        self.saved();
                    }
                    Err(error) => self.failed(error),
                }
            }
            Message::DesktopPaletteChanged => {
                if let Err(error) = self.config.refresh_desktop_palette() {
                    self.failed(error);
                }
            }
            Message::DesktopChanged => {
                if self.desktop.opened() {
                    self.desktop.refresh();
                }
                self.sync_home_picture(self.page, true);
                return self.media_tasks();
            }
            Message::MonitorDue => return self.read_monitor(),
            Message::MonitorRead(reading) => {
                if let Some(monitor) = &mut self.monitor {
                    monitor.finish(reading, &self.config);
                }
            }
            Message::Devices(devices) => self.devices = devices,
            Message::EditScheduleCity(open) => {
                self.schedule_city_editing = open;
                self.schedule_city_search.select(String::new());
                self.schedule_cities.clear();
            }
            Message::ScheduleCityInput(value) => {
                self.schedule_city_search.edit(value, Instant::now());
                self.schedule_cities.clear();
            }
            Message::SearchScheduleCity => {
                return self.begin_schedule_city_search(self.schedule_city_search.generation);
            }
            Message::SearchScheduleCityAfter(generation) => {
                return self.begin_schedule_city_search(generation);
            }
            Message::ScheduleCities(id, result) => {
                let error = result.as_ref().err().cloned();
                if !self.schedule_city_search.finish(id, error) {
                    return Task::none();
                }
                if let Ok(cities) = result {
                    self.schedule_cities = cities;
                }
            }
            Message::ChooseScheduleCity(index) => {
                if let Some(city) = self.schedule_cities.get(index) {
                    let location = city.location();
                    if let Err(reason) = crate::automation::solar::validate_city(&location) {
                        self.failed(reason);
                    } else {
                        self.schedule_city_editing = false;
                        self.schedule_city_search.select(city.name.clone());
                        self.schedule_cities.clear();
                        // One place for "where you are": Weather picks it up too
                        // when it has no city yet.
                        if self.config.location.is_none() {
                            self.save(json!({"location": location.clone()}));
                        }
                        return self.update(Message::Automation(automation::Message::ManualCity(
                            location,
                        )));
                    }
                }
            }
            Message::UseScheduleCity => {
                if let Ok(city) = self
                    .automation
                    .solar
                    .city(crate::automation::solar::Source::Manual)
                {
                    let city = city.clone();
                    self.save(json!({"location": city}));
                    if !self.error {
                        self.city_editing = false;
                    }
                }
            }
            Message::CityInput(value) => {
                self.city_editing = true;
                self.city_search.edit(value, Instant::now());
                self.cities.clear();
            }
            Message::EditCity(open) => {
                self.city_editing = open;
                self.city_search.select(String::new());
                self.cities.clear();
                if open {
                    if self
                        .wizard
                        .as_ref()
                        .is_some_and(wizard::Wizard::shows_city_search)
                    {
                        return cosmic::widget::text_input::focus(cosmic::widget::Id::new(
                            "wizard-city",
                        ))
                        .chain(navigation::reveal("wizard-city"));
                    }
                    return navigation::focus_city();
                }
            }
            Message::ClearCitySearch => {
                self.city_search.select(String::new());
                self.cities.clear();
            }
            Message::SearchCity => return self.begin_city_search(self.city_search.generation),
            Message::SearchCityAfter(generation) => return self.begin_city_search(generation),
            Message::Cities(id, result) => {
                let error = result.as_ref().err().cloned();
                if !self.city_search.finish(id, error) {
                    return Task::none();
                }
                if let Ok(cities) = result {
                    self.cities = cities;
                }
            }
            Message::ChooseCity(index) => {
                if let Some(city) = self.cities.get(index) {
                    let location = city.location();
                    let name = city.name.clone();
                    // Setup stages its city with its other choices.
                    if let Some(wizard) = self.wizard.as_mut() {
                        if !wizard.shows_city_search() {
                            return Task::none();
                        }
                        self.city_editing = false;
                        wizard.city = Some(location);
                        self.city_search.select(name);
                        self.cities.clear();
                        if let Ok(store) = crate::desktop::DesktopStore::from_env() {
                            wizard.remember(&store);
                        }
                        return Task::none();
                    }
                    self.save(json!({"location": location}));
                    if !self.error {
                        self.city_search.select(name);
                        self.cities.clear();
                        self.city_editing = false;
                    }
                }
            }
            Message::BrowseProjectApps => return self.browse_project_apps(),
            Message::ProjectAppsFound(request, result) => return self.project_apps_found(request, result),
            Message::FilterProjectApps(value) => {
                if let Some(list) = &mut self.project_apps {
                    list.filter = value;
                }
            }
            Message::EditProjectApp(key) => {
                if let Some(list) = &mut self.project_apps {
                    list.selected = Some(key);
                    self.project_command_input = None;
                    return navigation::reveal("project-open-with");
                }
            }
            Message::ProjectAppsBack => {
                if let Some(list) = &mut self.project_apps {
                    if list.selected.take().is_none() {
                        self.project_apps = None;
                    }
                    self.project_command_input = None;
                    return navigation::reveal("project-open-with");
                }
            }
            Message::ResetProjectApp => self.set_project_command(None),
            Message::ChooseProjectLauncher(Some(launcher)) => {
                self.set_project_command(Some(launcher.command));
            }
            Message::ChooseProjectLauncher(None) => {
                if self.project_command_input.is_none() {
                    self.project_command_input = Some(self.selected_project_command().to_owned());
                }
                return cosmic::widget::text_input::focus(cosmic::widget::Id::new("project-open-command"));
            }
            Message::CancelProjectCommand => {
                self.project_command_input = None;
                return cosmic::widget::button::focus(cosmic::widget::Id::new("project-choice-Custom command"));
            }
            Message::ProjectCommandInput(value) => self.project_command_input = Some(value),
            Message::ProjectResumeEnabled(enabled) => self.save(json!({"project_resume_enabled": enabled})),
            Message::ProjectResumeEditor(editor) => self.save(json!({"project_resume_editor": editor})),
            Message::SaveProjectCommand => {
                if let Some(draft) = &self.project_command_input {
                    let value = draft.trim().to_owned();
                    if !value.is_empty() && crate::project_command::arguments(&value, "{path}").is_ok() {
                        self.set_project_command(Some(&value));
                    }
                }
            }
            Message::FolderInput(value) => self.folder_input = value,
            Message::AddFolder => return self.add_folder(self.folder_input.clone()),
            Message::BrowseFolder => {
                if self.folder_pending {
                    return Task::none();
                }
                self.folder_pending = true;
                return cosmic::task::future(async {
                    use cosmic::dialog::file_chooser::{self, open::Dialog};
                    let result = match Dialog::new()
                        .title("Choose a project folder")
                        .open_folder()
                        .await
                    {
                        Ok(response) => response
                            .url()
                            .to_file_path()
                            .map(Some)
                            .map_err(|_| "Choose a local folder".into()),
                        Err(file_chooser::Error::Cancelled) => Ok(None),
                        Err(error) => Err(format!("Could not open the folder chooser: {error}")),
                    };
                    Message::FolderChosen(result)
                });
            }
            Message::FolderChosen(result) => {
                self.folder_pending = false;
                match result {
                    Ok(Some(path)) => return self.add_folder(path.to_string_lossy().into_owned()),
                    Ok(None) => (),
                    Err(error) => {
                        self.folder_typing = true;
                        self.failed(error);
                    }
                }
            }
            Message::RemoveFolder(path) => {
                self.close_project_apps();
                let mut roots = Config::load().project_roots;
                roots.retain(|root| *root != path);
                self.save(json!({"project_roots": roots}));
            }
            Message::Desktop(visible) => self.save(json!({"widgets_visible": visible})),
            Message::Background(running) => {
                if self.busy || preview() {
                    return Task::none();
                }
                self.working(if running {
                    "Starting widgets…"
                } else {
                    "Stopping widgets…"
                });
                return systemctl(
                    vec![if running { "start" } else { "stop" }],
                    if running {
                        WIDGETS_STARTED
                    } else {
                        WIDGETS_STOPPED
                    },
                );
            }
            Message::Startup(enabled) => {
                if self.busy || preview() {
                    return Task::none();
                }
                self.working("Updating startup preference…");
                return systemctl(
                    vec![if enabled { "enable" } else { "disable" }],
                    "Startup preference saved",
                );
            }
            Message::Service(result) => match result {
                Ok(service) => {
                    // Running setup again starts from the real sign-in state.
                    if let Some(wizard) = self.wizard.as_mut()
                        && self.config.onboarded
                        && wizard.step != wizard::Step::Done
                        && !wizard.startup_touched
                    {
                        wizard.startup = service.startup;
                    }
                    self.service = service;
                    self.service_known = true;
                    self.service_unavailable = false;
                }
                Err(error) => {
                    self.service_known = false;
                    self.service_unavailable = true;
                    self.failed_with(
                        "Halcyon couldn’t check whether the widgets are running.".into(),
                        error,
                        None,
                    );
                }
            },
            Message::RetrySetupService(id) => {
                use wizard::service::{Change, Goal};
                if let Some(wizard) = self.wizard.as_mut()
                    && wizard.step == wizard::Step::Done
                    && let Change::Failed(request, _) = &wizard.service_change
                    && request.id == id
                    && match request.goal {
                        Goal::Start(_) => !wizard.undone && wizard.applied.is_some(),
                        Goal::Restore(_) => wizard.undone,
                    }
                    && !preview()
                {
                    self.error_details = None;
                    return wizard.service_change.begin(request.goal);
                }
            }
            Message::SetupServiceDone(request, result) => {
                use wizard::service::Change;
                let Some(wizard) = self.wizard.as_mut() else {
                    // Done can close setup while systemd finishes.
                    if let Err(error) = result {
                        self.failed_with(error.shown.into(), error.details, None);
                    }
                    return service_task();
                };
                if !matches!(wizard.service_change, Change::Pending(current) if current == request)
                {
                    return Task::none();
                }
                match result {
                    Ok(()) => {
                        let target = request.goal.target();
                        wizard.service_change = Change::Idle;
                        self.service = ServiceState::observed(target.running, target.startup);
                        self.service_known = true;
                        self.service_unavailable = false;
                    }
                    Err(failure) => {
                        wizard.service_change = Change::Failed(request, failure);
                        if wizard.step == wizard::Step::Done
                            && !wizard.leaving
                            && !self.inspection_active()
                        {
                            return Task::batch([service_task(), wizard::service::focus_retry()]);
                        }
                        return service_task();
                    }
                }
            }
            Message::CommandDone(status, result) => {
                self.busy = false;
                // A start or stop is read back on any page, so the "Widgets
                // aren't running" banner follows at once.
                let service = observes_widgets(self.page)
                    || status == WIDGETS_STARTED
                    || status == WIDGETS_STOPPED;
                if let Ok(config) = Config::try_load() {
                    self.config = config;
                }
                // Reinstalled pictures or a matched background: the page
                // rereads its tiles, and the media work that starts runs
                // whatever page shows. A look that waited for its picture
                // is planned with it.
                if self.wallpaper.opened() {
                    self.wallpaper.refresh();
                }
                if status == PICTURES_CHECKED {
                    self.profiles.refit(&self.config);
                }
                let media = self.media_tasks();
                match result {
                    Ok(()) => {
                        self.status = status;
                        self.error = false;
                    }
                    Err(error) => {
                        let (shown, retry) = command_failure(&status, &error);
                        // Setup has no footer: say it on its own card.
                        if let Some(wizard) = self.wizard.as_mut() {
                            wizard.fail_with(shown.clone(), error.clone());
                        }
                        self.failed_with(shown, error, retry)
                    }
                }
                if service {
                    return Task::batch([service_task(), media]);
                }
                return media;
            }
            Message::OpenCalendar => {
                if self.calendar.connection.web_url().is_empty() {
                    return Task::none();
                }
                return run_command(
                    "/usr/bin/xdg-open".into(),
                    vec![self.calendar.connection.web_url()],
                    "Calendar opened",
                );
            }
            Message::StopUsing(open) => {
                if self.stop_using == StopUsing::Working {
                    return Task::none();
                }
                self.stop_using = if open {
                    StopUsing::Confirm
                } else {
                    StopUsing::Closed
                };
                if open {
                    // Whether there is a desktop to put back, and which
                    // package command to show at the end.
                    self.desktop_recovery.refresh();
                    if self.updates.identity.is_none() {
                        return self.update_updates(updates::Message::Inspect);
                    }
                }
            }
            Message::StopUsingConfirm => {
                if self.stop_using != StopUsing::Confirm || self.busy || self.desktop_recovery.busy
                {
                    return Task::none();
                }
                self.stop_using = StopUsing::Working;
                let restore = self.desktop_recovery.info.is_some();
                // The same restore as Changes › Desktop from before Halcyon.
                return cosmic::task::future(async move {
                    let result = tokio::task::spawn_blocking(move || {
                        if !restore {
                            return Ok(false);
                        }
                        let store =
                            crate::desktop::DesktopStore::from_env().map_err(|e| e.to_string())?;
                        crate::desktop::recovery::restore_everything(&store)
                            .map(|_| true)
                            .map_err(|e| e.to_string())
                    })
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|v| v);
                    Message::StopUsingRestored(result)
                });
            }
            Message::StopUsingRestored(result) => {
                self.desktop_recovery.refresh();
                match result {
                    Ok(restored) => {
                        self.stop_using = StopUsing::Done { restored };
                        let refresh = if restored {
                            self.config = Config::load();
                            self.after_desktop_change()
                        } else {
                            Task::none()
                        };
                        // The same steps as Stop and Start when you sign in.
                        let stop = if preview() {
                            Task::none()
                        } else {
                            self.working("Stopping widgets…");
                            systemctl_steps(vec![
                                (vec!["disable"], "Startup preference saved"),
                                (vec!["stop"], WIDGETS_STOPPED),
                            ])
                        };
                        return Task::batch([refresh, stop]);
                    }
                    Err(error) => {
                        // Nothing was stopped: the choice is still open.
                        self.stop_using = StopUsing::Confirm;
                        self.failed(error);
                    }
                }
            }
            Message::CopyRemoval => {
                self.status = "Command copied".into();
                self.error = false;
                return cosmic::iced::clipboard::write(
                    removal_command(self.updates.identity.as_ref().map(|i| i.channel)).into(),
                );
            }
            Message::DesktopRestorePreview => {
                if self.desktop_recovery.busy {
                    return Task::none();
                }
                self.desktop_recovery.busy = true;
                return cosmic::task::future(async {
                    let result = tokio::task::spawn_blocking(|| {
                        let store =
                            crate::desktop::DesktopStore::from_env().map_err(|e| e.to_string())?;
                        crate::desktop::recovery::plan_restore(
                            &store,
                            &crate::desktop::recovery::every_domain(),
                        )
                        .map_err(|e| e.to_string())
                    })
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|v| v);
                    Message::DesktopRestorePlanned(result)
                });
            }
            Message::DesktopRestorePlanned(result) => {
                self.desktop_recovery.busy = false;
                match result {
                    Ok(plan) => self.desktop_recovery.plan = Some(plan),
                    Err(error) => self.failed(error),
                }
            }
            Message::DesktopRestoreConfirm(confirmed) => {
                let Some(plan) = self.desktop_recovery.plan.take() else {
                    return Task::none();
                };
                if !confirmed {
                    return Task::none();
                }
                self.desktop_recovery.busy = true;
                return cosmic::task::future(async move {
                    let result = tokio::task::spawn_blocking(move || {
                        let store =
                            crate::desktop::DesktopStore::from_env().map_err(|e| e.to_string())?;
                        crate::desktop::recovery::apply_restore(&store, &plan)
                            .map(|_| ())
                            .map_err(|e| e.to_string())
                    })
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|v| v);
                    Message::DesktopRestoreDone(result)
                });
            }
            Message::DesktopRestoreDone(result) => {
                self.desktop_recovery.busy = false;
                self.desktop_recovery.refresh();
                match result {
                    Ok(()) => {
                        self.config = Config::load();
                        self.saved();
                        self.status = "Desktop restored · Undo is available".into();
                        return self.after_desktop_change();
                    }
                    Err(error) => self.failed(error),
                }
            }
            Message::ExportRecovery => return recovery::export_task(),
            Message::RecoveryExported(result) => match result {
                Ok(Some(_)) => {
                    self.status = "Desktop recovery exported".into();
                    self.error = false;
                }
                Ok(None) => {}
                Err(error) => self.failed(error),
            },
            Message::RecheckInstallation => {
                self.installation_retry = false;
                return self.handle(Message::RefreshInstallation);
            }
            Message::RefreshInstallation => {
                // A switch probes the result and refreshes both views when it
                // finishes. Don't race it with the previous registration.
                if self.updates.islands.busy() {
                    return Task::none();
                }
                let updates = self.update_updates(updates::Message::Inspect);
                if self.installation_busy || self.installation_retry {
                    return updates;
                }
                self.desktop_recovery.refresh();
                self.installation_busy = true;
                self.installation_generation += 1;
                let generation = self.installation_generation;
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(6);
                self.installation_deadline = Some(deadline);
                self.desktop.islands.installation = self.desktop.islands.installation.checking();
                return Task::batch([
                    updates,
                    cosmic::task::future(async move {
                        let state = tokio::task::spawn_blocking(move || {
                            crate::desktop::DesktopStore::from_env()
                                .map(|store| {
                                    crate::desktop::islands::Installation::discover_presence_until(
                                        &store, deadline,
                                    )
                                })
                                .unwrap_or_default()
                        })
                        .await
                        .unwrap_or_default();
                        Message::InstallationPresence(generation, state)
                    }),
                ]);
            }
            Message::InstallationPresence(generation, state) => {
                if generation != self.installation_generation {
                    return Task::none();
                }
                if !matches!(state, crate::desktop::islands::Installation::Pending) {
                    let _ = self.handle(Message::InstallationReady(generation, state));
                }
                let panel = self.desktop.selected;
                let output = self.desktop.requested_island_output();
                let deadline = self
                    .installation_deadline
                    .unwrap_or_else(std::time::Instant::now);
                return cosmic::task::future(async move {
                    let (state, runtime) = tokio::task::spawn_blocking(move || {
                        let Ok(store) = crate::desktop::DesktopStore::from_env() else {
                            return (Default::default(), Default::default());
                        };
                        let state =
                            crate::desktop::islands::Installation::discover_until(&store, deadline);
                        let runtime = desktop::islands::RuntimeStatus::read(
                            &store, &state, panel, output, deadline,
                        );
                        (state, runtime)
                    })
                    .await
                    .unwrap_or_default();
                    Message::InstallationChecked(generation, state, runtime)
                });
            }
            Message::InstallationReady(generation, state) => {
                if generation != self.installation_generation {
                    return Task::none();
                }
                let _native = crate::desktop::islands::Installation::native_view(state.clone());
                self.desktop.islands.installation = state;
                if self.page == Page::Appearance && self.desktop.islands.installation.installed() {
                    self.desktop.read_for_preview();
                }
                self.desktop.check_islands();
                // A direct launch into Looks can fit the catalogue while
                // the package check is still pending. Refit once the answer
                // changes, keeping the selection and any edits under review.
                if self.profiles.islands() != self.desktop.islands.installation.installed()
                    && !matches!(
                        self.desktop.islands.installation,
                        crate::desktop::islands::Installation::Pending
                    )
                {
                    self.profiles.refit(&self.config);
                }
                self.profiles.refresh();
                if !self.desktop.islands.installation.installed()
                    && self.config.materials.get(self.material_target).is_none()
                    && self.material_draft.is_none()
                    && matches!(
                        self.material_target,
                        crate::materials::Target::Dock | crate::materials::Target::Panel
                    )
                {
                    self.material_target = crate::materials::Target::Widgets;
                    self.material_draft = None;
                    self.material_adjust = false;
                }
                if let Some(wizard) = &mut self.wizard {
                    wizard.installation_changed(self.desktop.islands.installation.installed());
                }
            }
            Message::CopyIslandsDiagnostics => {
                if let Some(diagnostics) = self.desktop.islands.installation.diagnostics() {
                    return cosmic::iced::clipboard::write(diagnostics.to_owned());
                }
            }
            Message::SignOut => {
                return run_command(
                    "/usr/bin/cosmic-osd".into(),
                    vec!["log-out".into()],
                    "Signing out",
                );
            }
            Message::OpenIslandsGuide => {
                return run_command(
                    "/usr/bin/xdg-open".into(),
                    vec!["https://github.com/profilaz3/halcyon/blob/main/packaging/islands/README.md".into()],
                    "Islands guide opened",
                );
            }
            Message::OpenWeatherSource => {
                return run_command(
                    "/usr/bin/xdg-open".into(),
                    vec!["https://open-meteo.com/".into()],
                    "Weather source opened",
                );
            }
            Message::ShowControls => {
                return controller(vec!["panel".into()], "Edge controls opened");
            }
            Message::Restore(confirm) => {
                if !confirm {
                    self.restore_confirm = !self.restore_confirm;
                } else if !self.busy && !preview() {
                    self.restore_confirm = false;
                    self.working("Restoring your previous wallpaper…");
                    return controller(
                        vec!["restore-wallpaper".into()],
                        "Previous wallpaper restored",
                    );
                }
            }
            Message::Capture => {
                if let Some(id) = self.core.main_window_id() {
                    let page = self.page;
                    // Let the frame after this message draw first: a text
                    // editor's glyphs belong to the frame that laid it out,
                    // and a screenshot re-presents the previous one.
                    return cosmic::iced::Task::future(tokio::time::sleep(Duration::from_millis(
                        120,
                    )))
                    .discard()
                    .chain(
                        window::screenshot(id)
                            .map(move |shot| cosmic::Action::App(Message::Captured(page, shot))),
                    );
                }
            }
            Message::CaptureCursor(position) => {
                if let Some(path) = capture_dir() {
                    let _ = std::fs::create_dir_all(&path);
                    let _ = std::fs::write(
                        path.join("cursor.json"),
                        format!("[{},{}]", position.x, position.y),
                    );
                }
            }
            Message::Captured(page, shot) => {
                if let Some(path) = capture_dir() {
                    let _ = std::fs::create_dir_all(&path);
                    let _ = std::fs::write(
                        path.join(format!("settings-{}.rgba", page.key())),
                        shot.rgba,
                    );
                    let _ = std::fs::write(
                        path.join(format!("settings-{}.json", page.key())),
                        format!("[{},{}]", shot.size.width, shot.size.height),
                    );
                }
            }
        }
        Task::none()
    }
}

/// The Calendar widget's day ranges, as the Days shown menu names them.
pub(crate) const CALENDAR_DAY_LABELS: [&str; 4] =
    ["Today", "Tomorrow", "Today and tomorrow", "Next 7 days"];
/// The today, tomorrow and week settings each range writes together.
pub(crate) const CALENDAR_DAYS: [(bool, bool, bool); 4] = [
    (true, false, false),
    (false, true, false),
    (true, true, false),
    (true, true, true),
];

/// Where the saved settings sit in `CALENDAR_DAYS`.
pub(crate) fn calendar_days_index(config: &Config) -> usize {
    match (
        config.calendar_show_week,
        config.calendar_show_today,
        config.calendar_show_tomorrow,
    ) {
        (true, _, _) => 3,
        (false, true, true) => 2,
        (false, false, true) => 1,
        _ => 0,
    }
}

/// The Calendar display switches `Message::CalendarOption` may write.
pub(crate) const CALENDAR_OPTIONS: [&str; 4] = [
    "calendar_all_day",
    "calendar_hide_finished",
    "calendar_colors",
    "calendar_show_location",
];

fn desktop_write_message(message: &Message) -> bool {
    match message {
        Message::Rain(rain::Edit::Set(_) | rain::Edit::Commit) => true,
        Message::DesktopEditor(message) => message.writes(),
        Message::SystemAppearance(message) => message.writes(),
        Message::Profiles(message) => message.writes(),
        Message::Windows(message) => message.writes(),
        Message::Workspaces(message) => message.writes(),
        Message::Identity(_) => true,
        Message::Wallpaper(message) => message.writes(),
        Message::DesktopIcons(message) => message.writes(),
        Message::WindowRules(message) => message.writes(),
        Message::Shortcuts(message) => message.writes(),
        Message::Canvas(canvas::Message::Apply(_))
        | Message::CommandDone(..)
        | Message::Corners(_)
        | Message::UndoDesktop
        | Message::UndoDesktopShown(..)
        | Message::ResolveUndoShown(..)
        | Message::UndoDesktopRestore(..)
        | Message::DesktopRestoreDone(..) => true,
        _ => false,
    }
}

impl Settings {
    /// One staged Wallpaper effect change, a step for Undo.
    fn set_effect(&mut self, p: crate::rain::Preferences) {
        let staged = self.wallpaper.effect().unwrap_or(&self.config.rain);
        if staged.weather != p.weather {
            // Turning Match the weather on or off starts from what plays.
            self.rain.adjust = None;
        }
        let before = self.wallpaper.snapshot();
        if let Err(error) = self.wallpaper.stage_effect(p) {
            self.failed(error);
        }
        self.wallpaper.record_step(before);
    }
}

fn checkpoint_message(message: &Message) -> bool {
    !matches!(
        message,
        Message::Tick
            | Message::Rain(rain::Edit::Draft(_) | rain::Edit::Lifecycle(_))
            | Message::Support(..)
            | Message::KeyboardFocus(..)
            | Message::RevealFocus
            | Message::Fullscreen
            | Message::AppSettingsPage(..)
            | Message::ToggleScene
            | Message::ToggleHelp(..)
            | Message::ToggleSection(..)
            | Message::ToggleSceneObjects
            | Message::ToggleSampleWindows
            | Message::Inspect(_)
            | Message::EndComparison
            | Message::HomeEdit(..)
            | Message::HomePart(..)
            | Message::Profiles(
                profiles::Message::Collection(..)
                    | profiles::Message::Compare(..)
                    | profiles::Message::Highlight(..)
                    | profiles::Message::Hold(..)
            )
            | Message::ContentScrolled(..)
            | Message::Preview
            | Message::ClockStage(
                clock_stage::Edit::Pointer(..)
                    | clock_stage::Edit::Settle
                    | clock_stage::Edit::Arrow(..)
                    | clock_stage::Edit::Grow(..)
                    | clock_stage::Edit::Hover(..)
                    | clock_stage::Edit::CheckFocus
                    | clock_stage::Edit::Focus(..)
                    | clock_stage::Edit::Backdrop(..)
                    | clock_stage::Edit::Rendered(..)
            )
            | Message::SceneModel(..)
            | Message::EditCity(..)
            | Message::DevboxDetails(..)
            | Message::Capture
            | Message::Captured(..)
            | Message::CaptureCursor(..)
            | Message::Resized(..)
            | Message::DragOver(..)
            | Message::DragLeave(..)
            | Message::DevboxDragOver(..)
            | Message::DevboxDragLeave(..)
            | Message::DesktopEditor(desktop::Message::Islands(desktop::islands::Edit::Sync))
            | Message::Placement(placement::Message::Pointer(..))
            | Message::SearchSettings(..)
            | Message::FocusSearch
            | Message::Escape
            | Message::RevealSearch(..)
            | Message::FocusFirstCity
            | Message::ReviewPreviewConflicts
            | Message::RefreshService
            | Message::Service(..)
            | Message::DesktopPaletteChanged
            | Message::DesktopChanged
            | Message::MonitorDue
            | Message::MonitorRead(..)
            | Message::Devices(..)
    )
}

impl Settings {
    #[cfg(test)]
    fn profile_waits(&self) -> Vec<(Page, bool, bool)> {
        Vec::new()
    }
    #[cfg(test)]
    fn theme_waits(&self, _: Page) -> Option<(Page, bool, bool)> {
        None
    }
    /// The miniature editor lives on the Widgets page; pointer and arrow-key
    /// listeners run only while it is on screen.
    fn placement_active(&self) -> bool {
        self.canvas_visible() && self.search_query.trim().is_empty()
    }
    /// The Motion page: the app-animation toggle writes off the UI thread
    /// and reports in the status line.
    fn update_motion(&mut self, message: motion::Message) -> Task<Message> {
        match message {
            motion::Message::Animations(on) => {
                if self.page != Page::DesktopMotion {
                    return Task::none();
                }
                if let Some(job) = self.motion.toggle(on) {
                    self.working("Changing app animations…");
                    return cosmic::task::future(async move {
                        let message = tokio::task::spawn_blocking(move || job.run())
                            .await
                            .unwrap_or_else(|error| {
                                motion::Message::Written(on, Err(error.to_string()))
                            });
                        Message::Motion(message)
                    });
                }
            }
            motion::Message::Written(_, result) => {
                self.busy = false;
                self.motion_generation = self.motion_generation.wrapping_add(1);
                self.system_animations = result.clone().unwrap_or(false);
                self.system_reduce_motion = result == Ok(false);
                match self.motion.written(result) {
                    Ok(status) => {
                        self.status = status;
                        self.error = false;
                    }
                    Err(error) => self.failed(error),
                }
            }
            motion::Message::Refresh => self.motion.refresh(),
        }
        Task::none()
    }
    fn update_profiles(&mut self, message: profiles::Message) -> Task<Message> {
        use profiles::Message as Edit;
        use profiles::studio::Edit as Studio;
        if self.visual.open || self.page == Page::AppearanceMenu {
            match message {
                Edit::Studio(Studio::Close | Studio::Delete(true))
                | Edit::Apply
                | Edit::MixStart => self.visual = visual::State::default(),
                Edit::Studio(Studio::Start(_)) if self.page != Page::AppearanceMenu => {
                    self.visual = visual::State::default()
                }
                Edit::Studio(
                    Studio::Undo
                    | Studio::Redo
                    | Studio::Review(_)
                    | Studio::Discard
                    | Studio::Open(_),
                ) => self.visual.cancel_gesture(),
                _ => {}
            }
        }
        if let Edit::UseTrial(trial) = &message {
            if self.page != Page::Themes || self.style_trial != Some(*trial) {
                self.theme_instant = false;
                return Task::none();
            }
            self.style_trial = None;
        }
        if matches!(message, Edit::WindowTone(_)) {
            self.window_tone_drag = None;
        }
        // A dialog result returns to the request that started it, whatever
        // page is showing; everything else belongs to the page.
        let result = matches!(
            message,
            Edit::Imported(..)
                | Edit::Exported(..)
                | Edit::Backdrop(..)
                | Edit::ThemeReady(..)
                | Edit::ShareReady(..)
        );
        // Keep a look in its own history. A waiting draft takes precedence
        // over a stale Create click, including while a dialog is returning.
        if self.page == Page::Themes
            && matches!(
                message,
                Edit::Studio(profiles::studio::Edit::Start(
                    profiles::studio::Start::Desktop
                ))
            )
        {
            let navigate = self.handle(Message::Page(Page::DesktopProfiles));
            if self.page != Page::DesktopProfiles
                || self.profiles.review_open()
                || self.profiles.package.is_some()
                || self.profiles.name.is_some()
                || self.profiles.busy()
                || self.native_busy
            {
                return navigate;
            }
            return Task::batch([navigate, self.update_profiles(message)]);
        }
        // Mix is a tab of Setups, wherever in Setups it was chosen.
        if matches!(message, Edit::MixStart) && self.page != Page::DesktopProfiles {
            self.quiet_navigation = true;
            let navigate = self.handle(Message::Page(Page::DesktopProfiles));
            self.quiet_navigation = false;
            return Task::batch([navigate, self.update_profiles(message)]);
        }
        if !result
            && !matches!(
                self.page,
                Page::Home
                    | Page::AppearanceMenu
                    | Page::DesktopProfiles
                    | Page::Themes
                    | Page::AdaptiveLooks
            )
        {
            return Task::none();
        }
        if self.page == Page::Themes
            && matches!(message, Edit::Apply)
            && self.profiles.profile().is_some_and(|p| !p.appearance_only)
        {
            self.profiles.notice = Some(desktop::Notice::Error(
                "Review this look in Looks.".into(),
            ));
            return Task::none();
        }
        if matches!(message, Edit::Apply | Edit::Undo) {
            // Complete any gesture before the local chooser is committed.
            // Only their own failure stops it; another page's error doesn't.
            let had_edits = !self.appearance_pending.is_empty() || self.notice_editing;
            self.flush_edits();
            if had_edits && self.error {
                self.profiles.notice = Some(desktop::Notice::Error(self.status.clone()));
                return Task::none();
            }
        }
        let mix_transition = matches!(
            message,
            Edit::MixStart
                | Edit::RemixSelected
                | Edit::MixPart(_)
                | Edit::MixClosePicker
                | Edit::MixPick(..)
                | Edit::Package(profiles::packages::Edit::Open | profiles::packages::Edit::Close)
                | Edit::Studio(
                    profiles::studio::Edit::Start(_)
                        | profiles::studio::Edit::Open(_)
                        | profiles::studio::Edit::Close
                        | profiles::studio::Edit::Review(_)
                        | profiles::studio::Edit::Delete(true)
                )
        );
        let before = self.profiles.selection().clone();
        let outcome = self.profiles.update(message);
        let reveal = if mix_transition && self.page == Page::DesktopProfiles {
            self.page_scroll.insert(self.page.key().into(), 0.);
            Task::batch(
                [
                    "settings-content",
                    "mix-scroll",
                    "studio-scroll",
                    "setup-scroll",
                    "package-scroll",
                ]
                .into_iter()
                .map(|id| {
                    cosmic::iced::widget::scrollable::snap_to(
                        cosmic::widget::Id::new(id),
                        cosmic::iced::widget::scrollable::RelativeOffset {
                            x: None,
                            y: Some(0.),
                        },
                    )
                }),
            )
        } else {
            self.reveal_setup_selection(&before)
        };
        Task::batch([self.profile_outcome(outcome), reveal])
    }
    fn reveal_setup_selection(&mut self, before: &profiles::Selection) -> Task<Message> {
        if self.page == Page::DesktopProfiles && before != self.profiles.selection() {
            self.page_scroll.insert(self.page.key().into(), 0.);
            cosmic::iced::widget::scrollable::snap_to(
                cosmic::widget::Id::new("settings-content"),
                cosmic::iced::widget::scrollable::RelativeOffset {
                    x: None,
                    y: Some(0.),
                },
            )
        } else {
            Task::none()
        }
    }
    fn profile_outcome(&mut self, outcome: profiles::Outcome) -> Task<Message> {
        use profiles::Outcome;
        let media = match outcome {
            Outcome::None => self.media_tasks(),
            Outcome::Changed => self.after_desktop_change(),
            Outcome::FocusName => {
                return Task::batch([
                    self.media_tasks(),
                    cosmic::widget::text_input::focus(profiles::name_id()),
                ]);
            }
            Outcome::Dialog(request) => {
                return Task::batch([self.media_tasks(), profile_dialog(request)]);
            }
            Outcome::Copy(text) => {
                return Task::batch([self.media_tasks(), cosmic::iced::clipboard::write(text)]);
            }
        };
        media
    }
    fn wizard_undo_completed(&mut self, id: Option<String>) {
        if let (Some(id), Ok(store)) = (id, crate::desktop::DesktopStore::from_env()) {
            if let Some(wizard) = self.wizard.as_mut() {
                wizard.forget_undone(&id, &store);
            } else if let Err(error) = wizard::Wizard::forget_saved_undone(&id, &store) {
                self.failed(format!(
                    "Undo succeeded, but could not save setup progress: {error}"
                ));
            }
        }
    }
    fn update_wizard(&mut self, message: wizard::Message) -> Task<Message> {
        let Some(message) = self.wizard.as_ref().and_then(|w| w.admitted(message)) else {
            return Task::none();
        };
        if let wizard::Message::MoveSelected(delta) = message {
            return cosmic::iced::runtime::task::widget(wizard::FocusedWidget::default()).map(
                move |key| {
                    cosmic::Action::App(Message::Wizard(wizard::Message::MoveWidget(key, delta)))
                },
            );
        }
        let focus_after = matches!(
            message,
            wizard::Message::MoveWidget(..)
                | wizard::Message::UndoWidgetChange
                | wizard::Message::DropWidget
        );
        let Some(wizard) = self.wizard.as_mut() else {
            return Task::none();
        };
        let store = crate::desktop::DesktopStore::from_env().ok();
        let edit_city = matches!(message, wizard::Message::Show(wizard::Step::Weather));
        let city_visible = wizard.shows_city_search();
        let step = wizard.step;
        let outcome = wizard.update(message, store.as_ref(), &self.config);
        // Returning to Review should show the updated desktop preview.
        if step != wizard.step {
            self.help_open = None;
        }
        let show_city = wizard.shows_city_search();
        let focus = (focus_after && wizard.step == wizard::Step::Arrange)
            .then(|| wizard.widgets.focused.clone())
            .flatten();
        let outcome = self.wizard_outcome(outcome);
        if edit_city && show_city {
            return outcome.chain(self.update(Message::EditCity(true)));
        }
        if city_visible && !show_city {
            self.city_editing = false;
            self.city_search.select(String::new());
            self.cities.clear();
        }
        if let Some(key) = focus {
            Task::batch([
                outcome,
                cosmic::widget::button::focus(cosmic::widget::Id::new(format!(
                    "wizard-order-{key}"
                )))
                .chain(cosmic::iced::runtime::task::effect(
                    cosmic::iced::runtime::Action::widget(navigation::FocusReveal::default()),
                )),
            ])
        } else {
            outcome
        }
    }
    fn wizard_outcome(&mut self, outcome: wizard::Outcome) -> Task<Message> {
        let store = crate::desktop::DesktopStore::from_env().ok();
        match outcome {
            wizard::Outcome::None => Task::none(),
            wizard::Outcome::Changed => self.after_desktop_change(),
            wizard::Outcome::Left => {
                // The draft resumes from Recovery. Leave the desktop alone.
                self.wizard = None;
                self.setup_kept = true;
                self.acknowledge_setup();
                self.kept_note = Some((
                    "Setup choices kept. Your desktop stays as it is.".into(),
                    navigation::KeptTarget::SetupChoices,
                ));
                Task::none()
            }
            wizard::Outcome::BrowseWidgets => {
                // Only acknowledge setup. Do not plan or apply a Look, switch
                // bar hosts, change startup, or turn on widgets implicitly.
                self.end_setup();
                self.library_on_desktop = false;
                self.library_query.clear();
                self.order_library();
                self.handle(Message::Page(Page::Overview))
            }
            wizard::Outcome::Skipped => {
                // The welcome sheet closes on the current page without a
                // navigation event. Remember this visit, but keep Home’s
                // reminder available until setup is finished or dismissed.
                remember_settings_page(self.page);
                self.setup_kept = false;
                self.wizard = None;
                if let Some(store) = &store {
                    wizard::Wizard::forget(store);
                }
                Task::none()
            }
            wizard::Outcome::Applied { changed, startup } => {
                let refresh = if changed {
                    self.after_desktop_change()
                } else {
                    Task::none()
                };
                // Remember how the widgets ran, so Undo setup can put that
                // back too.
                let before = self.service_known.then_some(wizard::Service {
                    running: self.service.running,
                    startup: self.service.startup,
                });
                if let Some(wizard) = self.wizard.as_mut() {
                    if let Some(applied) = wizard.applied.as_mut() {
                        applied.service_before = before;
                    }
                    if let Some(store) = &store {
                        wizard.remember(store);
                    }
                }
                // Starting the service is independent of saving the layout.
                let any_widgets = Widget::ALL
                    .into_iter()
                    .any(|w| self.config.widget_visible(w));
                let start = if any_widgets
                    && !preview()
                    && let Some(wizard) = &mut self.wizard
                {
                    wizard
                        .service_change
                        .begin(wizard::service::Goal::Start(startup))
                } else {
                    Task::none()
                };
                Task::batch([refresh, start])
            }
            wizard::Outcome::Undone { changed, service } => {
                let refresh = if changed {
                    self.after_desktop_change()
                } else {
                    Task::none()
                };
                let restore = if let (Some(before), Some(wizard)) = (service, &mut self.wizard)
                    && !preview()
                {
                    wizard
                        .service_change
                        .begin(wizard::service::Goal::Restore(before))
                } else {
                    Task::none()
                };
                Task::batch([refresh, restore])
            }
            wizard::Outcome::Done { service } => {
                self.end_setup();
                let refresh = self.after_desktop_change();
                Task::batch([refresh, self.restore_service(service)])
            }
        }
    }
    /// Setup is over: it isn't offered or resumed again.
    fn end_setup(&mut self) {
        self.setup_kept = false;
        self.wizard = None;
        if let Ok(store) = crate::desktop::DesktopStore::from_env() {
            wizard::Wizard::forget(&store);
        }
        self.acknowledge_setup();
    }
    fn acknowledge_setup(&mut self) {
        match crate::desktop::actions::history_store()
            .map_err(|error| error.to_string())
            .and_then(|store| store.acknowledge_setup())
            .and_then(|()| Config::try_load())
        {
            Ok(config) => self.config = config,
            Err(error) => self.failed(error),
        }
        self.record_notes_seen();
    }
    /// Closing the window on setup's ending is the same as Done: Apply
    /// already started the widgets, so nothing is left to do.
    fn finish_setup_on_close(&mut self) {
        if self
            .wizard
            .as_ref()
            .is_some_and(|wizard| wizard.step == wizard::Step::Done && !wizard.undone)
        {
            self.end_setup();
        }
    }
    /// Puts the widgets back to how they ran before setup's Apply.
    fn restore_service(&self, service: Option<wizard::Service>) -> Task<Message> {
        match service {
            Some(before) if !preview() => systemctl_steps(setup_restore_steps(before)),
            _ => Task::none(),
        }
    }
    /// After a profile change, Undo or recovery: re-read the widget
    /// preferences and the other editors' current values. Their drafts stay.
    /// Returns the Wallpaper page's media work the refresh started.
    fn after_desktop_change(&mut self) -> Task<Message> {
        if let Ok(config) = Config::try_load() {
            self.tools.sync_markets(&config.markets);
            self.config = config;
        }
        self.refresh_corners();
        // Match style on the dock or panel can turn styles restyling the
        // bars back on.
        self.profiles
            .set_style_bars(self.config.appearance.style_bars);
        if !self.appearance_editing {
            self.appearance_draft = self.config.appearance.clone();
        }
        self.placement.refresh(&self.config);
        self.refresh_canvas();
        if let Some(wizard) = self.wizard.as_mut() {
            wizard.refresh_widgets(&self.config, &self.displays);
        }
        if self.desktop.opened() {
            self.desktop.refresh();
        }
        if self.system_appearance.opened() {
            self.system_appearance.refresh();
        }
        if self.windows.opened() {
            self.windows.refresh();
        }
        if self.workspaces.opened() {
            self.workspaces.refresh();
        }
        if self.motion.opened() {
            self.motion.refresh();
        }
        if self.window_rules.opened() {
            self.window_rules.refresh();
        }
        if self.shortcuts.opened() {
            self.shortcuts.refresh();
        }
        if self.wallpaper.opened() {
            self.wallpaper.refresh();
        }
        if self.desktop_icons.opened() {
            self.desktop_icons.refresh();
        }
        self.profiles.refresh();
        self.sync_home_picture(self.page, true);
        self.media_tasks()
    }
    /// A chosen color reaches its editor as the text its field received.
    fn update_color_well(&mut self, message: color_well::Message) -> Task<Message> {
        use color_well::{Outcome, Target};
        let Outcome::Chosen(target, rgb) = color_well::update(&mut self.color_well, message) else {
            return Task::none();
        };
        let text = color_well::text(target, rgb);
        let messages = match target {
            Target::GlassTint => {
                let base = self.wallpaper.effect().unwrap_or(&self.config.rain);
                let target = self.rain.current_finish;
                let mut p = target.read(base);
                if let Some(g) = &mut p.glass {
                    g.color = Some(rgb.map(|c| (c * 255.).round() as u8));
                    if g.tint == 0 {
                        g.tint = 20;
                    }
                }
                vec![Message::Rain(rain::Edit::Set(target.store(base, p)))]
            }
            Target::Accent => vec![
                Message::Wallpaper(wallpaper::Message::AccentText(text)),
                Message::Wallpaper(wallpaper::Message::AccentSubmit),
            ],
            Target::ThemeCustom => vec![Message::Profiles(profiles::Message::ThemeCustom(Some(
                text,
            )))],
            Target::Role(role, _) => vec![
                Message::SystemAppearance(system_appearance::Message::HexInput(role, text)),
                Message::SystemAppearance(system_appearance::Message::HexSubmit(role)),
            ],
            Target::Stop(index) => vec![Message::Wallpaper(wallpaper::Message::Stop(index, text))],
            Target::Fit => vec![Message::Wallpaper(wallpaper::Message::FitColor(text))],
        };
        Task::batch(
            messages
                .into_iter()
                .map(|message| cosmic::Application::update(self, message)),
        )
    }
    /// Setup, Home and the individual editors all use this wallpaper.
    /// Current data is read after an apply or Undo, even on the same page.
    fn sync_home_picture(&mut self, page: Page, reload: bool) -> bool {
        if self.wizard.is_none() && !page.shows_desktop() {
            return false;
        }
        let output = self
            .wizard
            .as_ref()
            .map(|wizard| wizard.widgets.target.as_str())
            .filter(|output| !output.is_empty())
            .or_else(|| {
                self.placement
                    .preview_snapshot()
                    .display
                    .as_ref()?
                    .output
                    .as_deref()
            });
        self.profiles.show_home_output(output, reload)
    }

    fn open_page_editor(&mut self, page: Page) -> Task<Message> {
        if page.shows_bindings() {
            self.shortcuts.core.open();
        }
        if page == Page::Appearance && !self.native_worker_needed() {
            self.material_native = crate::desktop::actions::history_store()
                .is_ok_and(|s| crate::desktop::materials::native_support(&s));
        }
        match page {
            // Home names the state of every part, and draws the bars.
            Page::Home => {
                self.wallpaper.open();
                self.windows.open();
                self.motion.open();
                self.desktop.open();
            }
            // Going directly to a look should use the same local pins as Home.
            Page::AppearanceMenu | Page::DesktopProfiles | Page::Themes | Page::AdaptiveLooks => {
                if let Some(store) = self.profiles.store() {
                    self.desktop.preview_icons(store);
                }
            }
            // Each bar page shows its own bar; the island lives on the panel.
            Page::DesktopDock | Page::DesktopPanel | Page::ActivityIsland => {
                let kind = page.bar().unwrap_or(crate::desktop::panels::PanelKind::Panel);
                if self.desktop.selected != kind {
                    let _ = self.desktop.update(desktop::Message::Select(kind));
                }
                self.desktop.open();
                // The island's small picture of the desktop.
                if page == Page::ActivityIsland {
                    self.wallpaper.open();
                }
            }
            Page::Bars => self.desktop.open(),
            // Its small picture of the desktop needs the wallpaper and bars.
            Page::DesktopWindows => {
                self.windows.open();
                self.workspaces.open();
                self.wallpaper.open();
                self.desktop.open();
            }
            Page::DesktopWorkspaces => self.workspaces.open(),
            Page::DesktopMotion => self.motion.open(),
            Page::DesktopWindowRules => self.window_rules.open(),
            Page::EdgeMenu => {
                let scan = self.edge_menu.open(&self.config);
                self.samples.update_edge(
                    &self.config,
                    self.edge_menu.available.clone(),
                    self.edge_menu.checking.clone(),
                );
                return scan;
            }
            Page::DesktopShortcuts => self.shortcuts.open(),
            // Clock reads it too: the hills and its stage need the picture.
            Page::DesktopWallpaper | Page::WeatherEffects => self.wallpaper.open(),
            Page::Appearance => {
                self.wallpaper.open();
                if self.desktop.islands.installation.installed() {
                    self.desktop.read_for_preview();
                }
            }
            Page::Clock => {
                self.wallpaper.open();
                self.scenes.refresh();
            }
            Page::DesktopIcons => self.desktop_icons.open(),
            Page::Devbox => return self.read_monitor(),
            // Whether anything from before Halcyon can be put back.
            Page::Changes => self.desktop_recovery.refresh(),
            _ => {}
        }
        Task::none()
    }
    /// Windows uses the same completion path as the other inspectors.
    fn update_windows(&mut self, message: windows::Message) {
        let resolves = matches!(
            message,
            windows::Message::Recover | windows::Message::KeepRecovery
        );
        self.windows.update(message);
        // Workspaces shares this page and the same interrupted change.
        if resolves {
            self.workspaces.refresh();
        }
    }
    /// Capture mode drives the Profiles page through its own messages. An
    /// import reads only a file inside the fixture root, without a dialog;
    /// exports are never written from here.
    fn capture_profiles(&mut self, event: &serde_json::Value) -> Vec<Task<Message>> {
        use crate::desktop::profiles::Domain;
        use profiles::{Message as Edit, NameAction, Outcome, Selection};
        let fixture = self
            .profiles
            .store()
            .and_then(crate::desktop::DesktopStore::fixture_root)
            .filter(|root| root.is_dir())
            .map(std::path::Path::to_path_buf);
        let mut messages = Vec::new();
        match event {
            serde_json::Value::String(action) => messages.push(match action.as_str() {
                "apply" => Edit::Apply,
                "undo" => Edit::Undo,
                "discard" => Edit::Discard,
                "details" => Edit::Details(true),
                "replan" => Edit::Replan,
                "recover" => Edit::Recover,
                "keep" => Edit::KeepRecovery,
                "remix" => Edit::RemixSelected,
                _ => return Vec::new(),
            }),
            serde_json::Value::Object(map) => {
                if let Some(query) = map.get("discover").and_then(serde_json::Value::as_str) {
                    messages.push(Edit::DiscoveryQuery(query.chars().take(80).collect()));
                }
                if let Some(action) = map.get("package").and_then(serde_json::Value::as_object) {
                    use profiles::packages::Edit as Package;
                    let value = action
                        .get("value")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default();
                    let edit = match action.get("action").and_then(serde_json::Value::as_str) {
                        Some("open") => Some(Package::Open),
                        Some("close") => Some(Package::Close),
                        Some("picture") => action
                            .get("value")
                            .and_then(serde_json::Value::as_bool)
                            .map(Package::Picture),
                        Some("author") => Some(Package::Author(value.chars().take(80).collect())),
                        Some("license") => {
                            Some(Package::License(value.chars().take(120).collect()))
                        }
                        _ => None,
                    };
                    messages.extend(edit.map(Edit::Package));
                }
                if let Some(name) = map.get("select").and_then(serde_json::Value::as_str) {
                    let saved = || {
                        self.profiles.library().ok()?.iter().find_map(|entry| {
                            (entry.profile.as_ref().ok()?.name == name).then(|| entry.id.clone())
                        })
                    };
                    let selection = match crate::desktop::profiles::preset(name) {
                        _ if name == "current" => Some(Selection::Current),
                        Some(preset) => Some(Selection::Preset(preset.id)),
                        None => crate::desktop_theme::Family::parse(name)
                            .map(|f| Selection::Preset(f.preset()))
                            .or_else(|| saved().map(Selection::Saved)),
                    };
                    messages.extend(selection.map(Edit::Select));
                }
                if map.get("mix_start").and_then(serde_json::Value::as_bool) == Some(true) {
                    messages.push(Edit::MixStart);
                }
                if let Some(parts) = map.get("mix_pick").and_then(serde_json::Value::as_array)
                    && let [part, source] = parts.as_slice()
                    && let (Some(part), Some(source)) = (part.as_str(), source.as_str())
                {
                    use crate::desktop::profiles::mix::Component;
                    let part = match part {
                        "picture" => Some(Component::Picture),
                        "style" => Some(Component::Style),
                        "layout" => Some(Component::Layout),
                        _ => None,
                    };
                    let source = if source == "current" {
                        Some(Selection::Current)
                    } else {
                        crate::desktop::profiles::preset(source).map(|p| Selection::Preset(p.id))
                    };
                    if let (Some(part), Some(source)) = (part, source) {
                        messages.push(Edit::MixPick(part, source));
                    }
                }
                if let Some(on) = map
                    .get("compare_current")
                    .and_then(serde_json::Value::as_bool)
                {
                    messages.push(Edit::Compare(on));
                }
                if let Some(on) = map
                    .get("saved_collection")
                    .and_then(serde_json::Value::as_bool)
                {
                    messages.push(Edit::Collection(on));
                }
                if let Some([domain, on]) = map
                    .get("include")
                    .and_then(serde_json::Value::as_array)
                    .map(Vec::as_slice)
                    && let (Some(domain), Some(on)) =
                        (domain.as_str().and_then(Domain::parse), on.as_bool())
                {
                    messages.push(Edit::Include(domain, on));
                }
                for (key, action) in [
                    (
                        "capture",
                        if self.page == Page::Themes {
                            NameAction::CaptureTheme
                        } else {
                            NameAction::Capture
                        },
                    ),
                    ("duplicate", NameAction::Duplicate),
                    ("save_mix", NameAction::SaveMix),
                ] {
                    if let Some(name) = map.get(key).and_then(serde_json::Value::as_str) {
                        messages.push(Edit::Name(Some(action)));
                        messages.push(Edit::NameInput(name.into()));
                        messages.push(Edit::NameSubmit);
                    }
                }
                if let Some(on) = map
                    .get("wallpaper_colors")
                    .and_then(serde_json::Value::as_bool)
                {
                    messages.push(Edit::ThemeColors(on));
                }
                if let Some(rgb) = map
                    .get("accent")
                    .and_then(serde_json::Value::as_str)
                    .and_then(wallpaper::parse_rgb)
                {
                    messages.push(Edit::ThemeAccent(rgb.map(|v| (v * 255.).round() as u8)));
                }
                if let Some(on) = map
                    .get("matching_wallpaper")
                    .and_then(serde_json::Value::as_bool)
                {
                    messages.push(Edit::ThemeWallpaper(on));
                }
                if let Some(domain) = map
                    .get("reset")
                    .and_then(serde_json::Value::as_str)
                    .and_then(Domain::parse)
                {
                    messages.push(Edit::ResetSurface(domain));
                }
                if let Some(path) = map.get("import").and_then(serde_json::Value::as_str) {
                    let inside = fixture.as_ref().and_then(|root| {
                        let root = root.canonicalize().ok()?;
                        let file = root.join(path).canonicalize().ok()?;
                        file.starts_with(&root).then_some(file)
                    });
                    if let Some(file) = inside
                        && let Outcome::Dialog(profiles::Request::Import { id }) =
                            self.profiles.update(Edit::Import)
                    {
                        messages.push(Edit::Imported(id, profiles::read_import(&file).map(Some)));
                    }
                }
            }
            _ => {}
        }
        messages
            .into_iter()
            .filter(|message| capture_allows(message.writes(), fixture.is_some()))
            .map(|message| self.update_profiles(message))
            .collect()
    }
    fn begin_schedule_city_search(&mut self, generation: u64) -> Task<Message> {
        let Some((query, registration)) = self.schedule_city_search.begin(generation) else {
            return Task::none();
        };
        let id = self.schedule_city_search.generation;
        self.schedule_cities.clear();
        cosmic::task::future(async move {
            Message::ScheduleCities(id, city_search::search(query, registration).await)
        })
    }
    fn begin_city_search(&mut self, generation: u64) -> Task<Message> {
        let Some((query, registration)) = self.city_search.begin(generation) else {
            return Task::none();
        };
        let id = self.city_search.generation;
        self.cities.clear();
        cosmic::task::future(async move {
            Message::Cities(id, city_search::search(query, registration).await)
        })
    }
    fn flush_edits(&mut self) {
        self.save_material_draft();
        self.save_at = None;
        self.edit_generation = self.edit_generation.wrapping_add(1);
        let pending = std::mem::take(&mut self.appearance_pending);
        self.appearance_editing = false;
        let mut error = None;
        if !pending.is_empty() {
            let mut changes = serde_json::Map::new();
            for control in pending {
                let (key, value) = match control {
                    AppearanceControl::Opacity => ("opacity", json!(self.appearance_draft.opacity)),
                    AppearanceControl::Tint => {
                        ("widget_tint", json!(self.appearance_draft.widget_tint))
                    }
                    AppearanceControl::Corners => {
                        ("corner_radius", json!(self.appearance_draft.corner_radius))
                    }
                    AppearanceControl::Border => (
                        "border_opacity",
                        json!(self.appearance_draft.border_opacity),
                    ),
                };
                changes.insert(key.into(), value);
            }
            self.save_appearance(changes.into());
            if self.error {
                error = Some(self.status.clone());
            }
        }
        if self.notice_editing {
            self.notice_editing = false;
            self.save(json!({"meeting_notice_minutes": self.notice}));
            self.notice = self.config.meeting_notice_minutes as u16;
        }
        // An unsaved note outlives the window as a draft; only Save puts it
        // on the desktop.
        if let Err(problem) = self.tools.keep_draft() {
            error.get_or_insert(format!("Could not keep the unsaved note: {problem}"));
        }
        if let Some(error) = error {
            self.failed(error);
        }
    }
    fn save_appearance(&mut self, changes: serde_json::Value) {
        match Config::save_appearance(changes) {
            Ok(config) => {
                self.appearance_draft = config.appearance.clone();
                self.config = config;
                self.saved();
            }
            Err(error) => {
                self.appearance_draft = self.config.appearance.clone();
                self.failed(error);
            }
        }
    }
    fn save_clock(&mut self, changes: serde_json::Value) {
        match Config::save_clock(changes) {
            Ok(config) => {
                self.config = config;
                self.saved();
            }
            Err(error) => self.failed(error),
        }
    }
    fn save_devbox_order(&mut self, order: &[DevboxSection]) {
        let keys: Vec<_> = order.iter().map(|section| section.key()).collect();
        match Config::save_devbox(json!({"order": keys})) {
            Ok(config) => {
                self.config = config;
                self.saved();
            }
            Err(error) => self.failed(error),
        }
    }
    fn update_automation(&mut self, message: automation::Message) -> Task<Message> {
        use automation::Message as Edit;
        if matches!(message, Edit::Schedule(_)) && self.page != Page::DesktopAutomation {
            let navigation = self.handle(Message::Page(Page::DesktopAutomation));
            let editor = self.update_automation(message);
            return Task::batch([navigation, editor]);
        }
        if !matches!(self.page, Page::DesktopAutomation | Page::AdaptiveLooks)
            && message != Edit::Refresh
        {
            return Task::none();
        }
        let focus = matches!(
            message,
            Edit::New(automation::Kind::Schedule) | Edit::Schedule(_) | Edit::Edit(_)
        );
        self.automation
            .update(message, self.config.clock.format_24h);
        if focus
            && self
                .automation
                .draft
                .as_ref()
                .is_some_and(|draft| draft.kind == automation::Kind::Schedule)
        {
            return cosmic::widget::text_input::focus(view::automation_time_id());
        }
        Task::none()
    }
    fn update_tools(&mut self, message: tools::Message) -> Task<Message> {
        let adding_market = matches!(message, tools::Message::MarketAdd);
        let (task, saved) = self.tools.update(message, &self.config);
        let close = if matches!(&saved, Some(tools::Saved::Note(_))) {
            let requested = std::mem::take(&mut self.tools.close_after_save);
            requested
                && matches!(&saved, Some(tools::Saved::Note(Ok(()))))
                && self.tools.conflict.is_none()
        } else {
            false
        };
        match saved {
            Some(tools::Saved::Shortcut(from, to)) => {
                match Config::path()
                    .ok_or_else(|| "Configuration directory unavailable".to_owned())
                    .and_then(|path| crate::widgets::desk::move_shortcut_at(&path, &from, &to))
                {
                    Ok(config) => {
                        self.config = config;
                        self.saved();
                    }
                    Err(why) => self.failed(why),
                }
            }
            Some(tools::Saved::Tool(widget, key, value)) => {
                match Config::save_tool(widget, json!({ key: value })) {
                    Ok(config) => {
                        self.tools.personal.committed(widget, key);
                        if widget == Widget::Markets {
                            self.tools.sync_markets(&config.markets);
                            if adding_market {
                                self.tools.market_symbols.clear();
                            }
                        }
                        self.config = config;
                        self.placement.refresh(&self.config);
                        self.refresh_canvas();
                        self.saved();
                        if widget == Widget::Tiles {
                            return Task::batch([task, self.tools.tiles.refresh(&self.config)]);
                        }
                    }
                    Err(error) => self.failed(error),
                }
            }
            Some(tools::Saved::Note(Ok(()))) if self.tools.conflict.is_none() => {
                self.status = if self.tools.dirty() {
                    "Changes saved · new edits pending"
                } else {
                    "Note saved"
                }
                .into();
                self.error = false;
            }
            Some(tools::Saved::Note(Ok(()))) => {}
            Some(tools::Saved::Note(Err(error))) => self.failed(error),
            None => {}
        }
        if close {
            Task::batch([
                task,
                Task::done(cosmic::Action::App(Message::Window(WindowControl::Close))),
            ])
        } else {
            task
        }
    }

    fn save_glance(&mut self, changes: serde_json::Value) {
        match Config::save_glance(changes) {
            Ok(config) => {
                self.config = config;
                self.placement.refresh(&self.config);
                self.refresh_canvas();
                self.saved();
            }
            Err(error) => self.failed(error),
        }
    }
    fn save_activity(&mut self, changes: serde_json::Value) {
        match Config::save_activity_preferences(changes) {
            Ok(config) => {
                self.config = config;
                self.saved();
            }
            Err(error) => self.failed(error),
        }
    }
    fn save_weather(&mut self, changes: serde_json::Value) {
        match Config::save_weather(changes) {
            Ok(config) => {
                self.config = config;
                self.saved();
            }
            Err(error) => self.failed(error),
        }
    }
    fn save(&mut self, changes: serde_json::Value) {
        match Config::save_changes(changes) {
            Ok(config) => {
                self.config = config;
                self.saved();
            }
            Err(error) => self.failed(error),
        }
    }
    /// Reads the desktop's saved weather for the chosen city again when the
    /// page or the city changed, or a minute has passed. Settings never
    /// fetches weather itself; without a recent reading, previews stay
    /// samples.
    fn refresh_weather_reading(&mut self) {
        let key = (self.page, self.config.location.clone());
        let reading = &self.weather_reading;
        if reading.key.as_ref() == Some(&key)
            && reading
                .at
                .is_some_and(|at| at.elapsed() < std::time::Duration::from_secs(60))
        {
            return;
        }
        let snapshot = self
            .config
            .location
            .as_ref()
            .and_then(crate::data::WeatherSnapshot::cached)
            .filter(|snapshot| {
                chrono::DateTime::parse_from_rfc3339(&snapshot.updated_at).is_ok_and(|at| {
                    let age = chrono::Utc::now().signed_duration_since(at);
                    age >= chrono::Duration::zero() && age < chrono::Duration::days(1)
                })
            });
        self.samples.set_weather(snapshot.clone());
        self.weather_reading = WeatherReading {
            key: Some(key),
            at: Some(std::time::Instant::now()),
            snapshot,
        };
    }
    /// Reads the desktop's saved events again, as for the weather. Nothing
    /// is fetched. Without an event today or tomorrow, previews stay samples.
    fn refresh_calendar_reading(&mut self) {
        let today = chrono::Local::now().date_naive();
        let key = (self.page, today, self.calendar.connection.clone());
        if self.calendar_reading.as_ref().is_some_and(|(known, at)| {
            *known == key && at.elapsed() < std::time::Duration::from_secs(60)
        }) {
            return;
        }
        let tomorrow = today + chrono::Days::new(1);
        let months: std::collections::BTreeSet<_> = [today, tomorrow]
            .map(|day| day.format("%Y-%m").to_string())
            .into();
        let own: Vec<_> = months
            .iter()
            .filter_map(|month| crate::calendar::store_cached(&self.calendar.connection, month))
            .collect();
        let any = own
            .iter()
            .flat_map(|month| &month.events)
            .any(|event| event.on_date(today) || event.on_date(tomorrow));
        self.samples.set_events(if any { own } else { Vec::new() });
        self.calendar_reading = Some((key, std::time::Instant::now()));
    }
    fn read_monitor(&mut self) -> Task<Message> {
        self.monitor
            .as_mut()
            .and_then(|monitor| monitor.read(&self.config))
            .map_or_else(Task::none, |reading| {
                cosmic::task::future(async move { Message::MonitorRead(reading.await) })
            })
    }
    /// Re-reads the step the Corners row shows. Reads only.
    fn refresh_corners(&mut self) {
        self.corner_step = crate::desktop::DesktopStore::from_env()
            .ok()
            .and_then(|store| corners::current(&store, self.config.appearance.corner_radius));
    }
    /// This version's notes were shown or set aside. Kept with Settings'
    /// own state, not as a setting: reading notes is nothing to undo and
    /// must not take Undo from the last real change.
    fn record_notes_seen(&mut self) {
        let running = env!("CARGO_PKG_VERSION");
        if self.notes_recorded.as_deref() == Some(running) {
            return;
        }
        // Unrecorded, the card simply returns next time.
        if release_notes::record_seen().is_ok() {
            self.notes_recorded = Some(running.into());
        }
    }
    fn saved(&mut self) {
        self.status = "Saved".into();
        self.error = false;
    }
    /// The footer says `error` as a plain sentence; the technical text
    /// stays for its Details.
    fn failed(&mut self, error: String) {
        self.failed_with(plain_failure(&error), error, None);
    }
    /// The footer says `shown`, with `details` under Details and, where
    /// trying again can work, a Try again that sends `retry`.
    fn failed_with(&mut self, shown: String, details: String, retry: Option<Message>) {
        self.footer_failure = Some(FooterFailure {
            shown: shown.clone(),
            details: (details != shown && !details.is_empty()).then_some(details),
            retry: retry.map(Box::new),
        });
        self.status = shown;
        self.error = true;
    }
    /// The footer's own error as it shows now. Any later status replaces
    /// the text, and the failure no longer matches it.
    pub(super) fn footer_failure(&self) -> Option<&FooterFailure> {
        self.footer_failure
            .as_ref()
            .filter(|failure| self.error && failure.shown == self.status)
    }
    /// How often the widgets service is read again: on General, and soon
    /// while a "Widgets aren't running" banner shows.
    fn service_refresh(&self) -> Option<Duration> {
        if self.widgets_stopped()
            && (matches!(
                self.page,
                Page::Home
                    | Page::Overview
                    | Page::AppearanceMenu
                    | Page::DesktopProfiles
                    | Page::EdgeMenu
            ) || self.viewing_activity_on_top()
                || navigation::widget_of(self.page).is_some())
        {
            Some(Duration::from_secs(5))
        } else if matches!(self.page, Page::Home | Page::General | Page::EdgeMenu) {
            Some(Duration::from_secs(30))
        } else {
            None
        }
    }
    fn working(&mut self, status: &str) {
        self.status = status.into();
        self.busy = true;
        self.error = false;
    }
    fn add_folder(&mut self, input: String) -> Task<Message> {
        match normalize_folder(&input) {
            Ok(path) => {
                let mut roots = Config::load().project_roots;
                if !roots
                    .iter()
                    .any(|root| normalize_folder(root).ok().as_ref() == Some(&path))
                {
                    roots.push(path);
                    self.save(json!({"project_roots": roots}));
                } else {
                    self.status = "That folder is already included".into();
                    self.error = false;
                }
                if !self.error {
                    self.folder_input.clear();
                    if self.project_apps.is_some() && self.selected_project().is_none() {
                        return self.browse_project_apps();
                    }
                }
            }
            Err(error) => self.failed(error),
        }
        Task::none()
    }
}

impl Settings {
    /// Legacy aggregate used by desktop editor regression cases.
    #[cfg(test)]
    fn desktop_pending(&self) -> bool {
        self.automation.dirty()
            || self.desktop.dirty()
            || self.system_appearance.dirty()
            || self.wallpaper.dirty()
            || self.desktop_icons.dirty()
            || self.windows.dirty()
            || self.workspaces.dirty()
            || self.window_rules.dirty()
            || self.shortcuts.dirty()
    }
    /// Background media work the Wallpaper page (thumbnails, scans,
    /// analysis) and the Profiles page (its backdrop) asked for.
    fn media_tasks(&mut self) -> Task<Message> {
        let depth = self.depth_preview_sync();
        let stage = self.clock_stage_sync();
        let wallpaper = self
            .wallpaper
            .take_jobs()
            .into_iter()
            .map(|job| wallpaper::task(job, Message::Wallpaper));
        let profiles = self
            .profiles
            .take_jobs()
            .into_iter()
            .map(|job| profiles::backdrop_task(job, Message::Profiles));
        let themes = self
            .profiles
            .take_theme_jobs()
            .into_iter()
            .map(|job| profiles::theme_task(job, Message::Profiles));
        let shares = self.profiles.take_share_jobs().into_iter().map(|job| {
            cosmic::task::future(async move {
                let id = job.id;
                Message::Profiles(profiles::Message::ShareReady(id, job.run().await))
            })
        });
        let icon_art = self
            .profiles
            .take_icon_art_jobs()
            .into_iter()
            .map(|job| profiles::icon_art_task(job, Message::Profiles));
        Task::batch(
            wallpaper
                .chain(profiles)
                .chain(themes)
                .chain(shares)
                .chain(icon_art)
                .chain([depth, stage])
                .collect::<Vec<_>>(),
        )
    }
    /// Wallpaper routing: background results and dialog answers reach the
    /// editor whatever page shows (stale ones are dropped there); edits
    /// only on the page. Stop matching is the existing preference path.
    fn update_wallpaper(&mut self, message: wallpaper::Message) -> Task<Message> {
        use wallpaper::{Message as Edit, Outcome};
        let result = matches!(
            message,
            Edit::Thumb(..)
                | Edit::Animated(..)
                | Edit::Bundled(_)
                | Edit::Scanned(..)
                | Edit::Rechecked(..)
                | Edit::Analysed(..)
                | Edit::AutoAnalysed(..)
                | Edit::Picked(..)
        );
        let color_control = matches!(self.page, Page::Appearance | Page::Themes)
            && matches!(
                message,
                Edit::ThemeColor
                    | Edit::Palette(_)
                    | Edit::SyncColors(_)
                    | Edit::AutomaticColors(_)
                    | Edit::Accent(_)
                    | Edit::SuggestAccent
                    | Edit::LinkOutline(_)
                    | Edit::KeepColors
                    | Edit::AccentText(_)
                    | Edit::AccentSubmit
                    | Edit::PaletteChoices(_)
                    | Edit::ApplyColors
                    | Edit::ClearAccent
                    | Edit::Undo
                    | Edit::Refresh
                    | Edit::UseCurrent
                    | Edit::KeepMine
                    | Edit::Recover
                    | Edit::KeepRecovery
            );
        if !result && !self.page.edits_wallpaper() && !color_control {
            return Task::none();
        }
        if matches!(message, Edit::StopMatching) {
            return cosmic::Application::update(self, Message::MatchWallpaper(false));
        }
        if matches!(message, Edit::ResolveThemeAccent) {
            self.system_appearance.clear_pending_accent();
            return Task::none();
        }
        let refresh_theme = matches!(
            message,
            Edit::Apply | Edit::ApplyColors | Edit::Undo | Edit::Recover | Edit::KeepRecovery
        );
        if matches!(message, Edit::Discard) {
            self.rain.clear();
        }
        // Each choice is one local step; analysis results and refreshes are not.
        let before = (self.page.edits_wallpaper()
            && matches!(
                message,
                Edit::Select(_)
                    | Edit::Fit(_)
                    | Edit::FitColor(_)
                    | Edit::Same(_)
                    | Edit::Display(_)
                    | Edit::Every(_)
                    | Edit::Order(_)
                    | Edit::UseShared
                    | Edit::Stop(..)
                    | Edit::Stops(_)
                    | Edit::Direction(_)
                    | Edit::Accent(_)
                    | Edit::ClearAccent
                    | Edit::Palette(_)
                    | Edit::SyncColors(_)
                    | Edit::AutomaticColors(_)
                    | Edit::ThemeColor
                    | Edit::LinkOutline(_)
                    | Edit::AccentSubmit
                    | Edit::SuggestAccent
                    | Edit::ResolveEffect(_)
                    | Edit::UseCurrent
                    | Edit::KeepMine
            ))
        .then(|| self.wallpaper.snapshot());
        let outcome = self.wallpaper.update(message);
        if let Some(before) = before {
            self.wallpaper.record_step(before);
        }
        let mut tasks = vec![self.media_tasks()];
        match outcome {
            Outcome::None => {}
            Outcome::Dialog(request) => {
                tasks.push(wallpaper::dialog(request, Message::Wallpaper));
            }
            Outcome::Controller(args) => {
                debug_assert_eq!(args, ["wallpapers-install"]);
                tasks.push(self.check_pictures());
            }
        }
        if refresh_theme {
            if let Ok(config) = Config::try_load() {
                self.config = config;
                if !self.appearance_editing {
                    self.appearance_draft = self.config.appearance.clone();
                }
            }
            if self.system_appearance.opened() {
                self.system_appearance.refresh();
            }
            if self.windows.opened() {
                self.windows.refresh();
            }
            let _ = self.config.refresh_desktop_palette();
        }

        Task::batch(tasks)
    }
}

/// Runs a Profiles file dialog. The result carries the request's ID, so it
/// can only complete the request that started it. Cancelling does nothing.
fn profile_dialog(request: profiles::Request) -> Task<Message> {
    use cosmic::dialog::ashpd::desktop::ResponseError;
    use cosmic::dialog::file_chooser::{self, FileFilter};
    let filter = || {
        FileFilter::new("Halcyon look")
            .glob("*.json")
            .glob("*.halcyon")
    };
    let cancelled = |error: &file_chooser::Error| {
        matches!(
            error,
            file_chooser::Error::Cancelled
                | file_chooser::Error::Save(cosmic::dialog::ashpd::Error::Response(
                    ResponseError::Cancelled
                ))
        )
    };
    match request {
        profiles::Request::Import { id } => cosmic::task::future(async move {
            let result = match file_chooser::open::Dialog::new()
                .title("Import a look")
                .filter(filter())
                .open_file()
                .await
            {
                Ok(response) => match response.url().to_file_path() {
                    Ok(path) => profiles::read_import(&path).map(Some),
                    Err(()) => Err("Choose a local file.".into()),
                },
                Err(error) if cancelled(&error) => Ok(None),
                Err(error) => Err(format!("Could not open the file chooser: {error}")),
            };
            Message::Profiles(profiles::Message::Imported(id, result))
        }),
        profiles::Request::Export {
            id,
            file_name,
            bytes,
            confine,
        } => cosmic::task::future(async move {
            let result = match file_chooser::save::Dialog::new()
                .title("Export look".to_string())
                .file_name(file_name)
                .filter(filter())
                .save_file()
                .await
            {
                Ok(response) => match response.url().map(|url| url.to_file_path()) {
                    Some(Ok(path)) => profiles::write_export(&path, &bytes, confine.as_deref())
                        .map(|()| Some(path)),
                    Some(Err(())) => Err("Choose a local file.".into()),
                    None => Ok(None),
                },
                Err(error) if cancelled(&error) => Ok(None),
                Err(error) => Err(format!("Could not open the file chooser: {error}")),
            };
            Message::Profiles(profiles::Message::Exported(id, result))
        }),
        profiles::Request::ExportImage {
            id,
            file_name,
            bytes,
            confine,
        } => cosmic::task::future(async move {
            let result = match file_chooser::save::Dialog::new()
                .title("Save preview image".to_string())
                .file_name(file_name)
                .filter(FileFilter::new("PNG image").glob("*.png"))
                .save_file()
                .await
            {
                Ok(response) => match response.url().map(|url| url.to_file_path()) {
                    Some(Ok(path)) => profiles::write_export(&path, &bytes, confine.as_deref())
                        .map(|()| Some(path)),
                    Some(Err(())) => Err("Choose a local file.".into()),
                    None => Ok(None),
                },
                Err(error) if cancelled(&error) => Ok(None),
                Err(error) => Err(format!("Could not open the file chooser: {error}")),
            };
            Message::Profiles(profiles::Message::Exported(id, result))
        }),
    }
}


fn capture_placement(event: &serde_json::Value) -> Option<placement::Message> {
    use placement::Message as Edit;
    Some(match event.as_str() {
        Some("save") => Edit::Save,
        Some("cancel") => Edit::Cancel,
        Some("reset") => Edit::Reset,
        Some("automatic") => Edit::Automatic,
        Some("undo") => Edit::Undo,
        Some("center_x") => Edit::Center(0),
        Some("center_y") => Edit::Center(1),
        Some(_) => return None,
        None => {
            if let Some(key) = event["select"].as_str() {
                Edit::Press(key.into())
            } else if let Some(columns) = event["columns"].as_u64() {
                Edit::Columns(u8::try_from(columns).ok()?)
            } else if let Some(snap) = event["snap"].as_bool() {
                Edit::Snap(snap)
            } else {
                let resizing = event.get("resize").is_some();
                let step = event[if resizing { "resize" } else { "nudge" }].as_array()?;
                let axis = |index: usize| step.get(index)?.as_i64()?.clamp(-1, 1).try_into().ok();
                if resizing {
                    Edit::Resize([axis(0)?, axis(1)?], event["large"].as_bool() == Some(true))
                } else {
                    Edit::Nudge([axis(0)?, axis(1)?], event["large"].as_bool() == Some(true))
                }
            }
        }
    })
}
/// Capture-mode driver for the Dock & Panel editor, using its own messages.
fn capture_desktop(event: &serde_json::Value) -> Option<desktop::Message> {
    use crate::desktop::panels::{Region, Slot, Timing};
    use desktop::Message as Edit;
    let slot = |value: &serde_json::Value| {
        Some(Slot {
            region: Region::parse(value.get(0)?.as_str()?)?,
            index: usize::try_from(value.get(1)?.as_u64()?).ok()?,
        })
    };
    let number = |key: &str| {
        event[key]
            .as_u64()
            .and_then(|value| u32::try_from(value).ok())
    };
    fn parse<T: serde::de::DeserializeOwned>(event: &serde_json::Value, key: &str) -> Option<T> {
        serde_json::from_value(event.get(key)?.clone()).ok()
    }
    if let Some(name) = event.as_str() {
        return Some(match name {
            "apply" => Edit::Apply,
            "discard" => Edit::Discard,
            "undo" => Edit::Undo,
            "arrange" => Edit::Islands(desktop::islands::Edit::Arrange),
            "arrange_done" => Edit::Islands(desktop::islands::Edit::Done),
            "arrange_cancel" => Edit::Islands(desktop::islands::Edit::Cancel),
            "islands_check" => Edit::Islands(desktop::islands::Edit::Check),
            "starter" => Edit::Starter(true),
            "use_starter" => Edit::UseStarter,
            "drop" => Edit::Drop,
            "cancel" => Edit::DragCancel,
            "refresh" => Edit::Refresh,
            "use_current" => Edit::UseCurrent,
            "keep_mine" => Edit::KeepMine,
            "recover" => Edit::Recover,
            "keep" => Edit::KeepRecovery,
            _ => return None,
        });
    }
    Some(if let Some(kind) = event["select"].as_str() {
        Edit::Select(match kind {
            "dock" => crate::desktop::panels::PanelKind::Dock,
            "panel" => crate::desktop::panels::PanelKind::Panel,
            _ => return None,
        })
    } else if let Some(value) = event.get("select_applet") {
        Edit::SelectApplet(slot(value))
    } else if let Some(value) = event.get("move_to") {
        Edit::MoveTo(slot(value)?, Region::parse(value.get(2)?.as_str()?)?)
    } else if let Some(value) = event["panel_style"].as_str() {
        Edit::PanelStyle(match value {
            "compact" => desktop::PanelStyle::Compact,
            "full_width" => desktop::PanelStyle::FullWidth,
            "islands" => desktop::PanelStyle::Islands,
            _ => return None,
        })
    } else if let Some(value) = event["applet_group"].as_str() {
        Edit::AppletGroup(
            crate::desktop::applets::AppletGroup::ALL
                .into_iter()
                .find(|g| g.title().eq_ignore_ascii_case(value))?,
        )
    } else if let Some(enabled) = event["islands"].as_bool() {
        Edit::Islands(desktop::islands::Edit::Enabled(enabled))
    } else if let Some(mode) = parse(event, "island_placement") {
        Edit::Islands(desktop::islands::Edit::Placement(mode))
    } else if let Some(gap) = number("island_gap") {
        Edit::Islands(desktop::islands::Edit::Gap(u16::try_from(gap).ok()?))
    } else if let Some(anchor) = parse(event, "anchor") {
        Edit::Anchor(anchor)
    } else if let Some(size) = parse(event, "size") {
        Edit::Size(size)
    } else if let Some(mode) = parse(event, "autohide") {
        Edit::AutoHide(mode)
    } else if let Some(value) = event["floating"].as_bool() {
        Edit::Floating(value)
    } else if let Some(value) = event["extend"].as_bool() {
        Edit::Extend(value)
    } else if let Some(value) = event["advanced"].as_bool() {
        Edit::Advanced(value)
    } else if let Some(value) = number("opacity") {
        Edit::Opacity(u8::try_from(value).ok()?)
    } else if let Some(value) = number("radius") {
        Edit::Radius(value)
    } else if let Some(value) = number("spacing") {
        Edit::Spacing(value)
    } else if let Some(value) = number("padding") {
        Edit::Padding(value)
    } else if let Some(value) = number("margin") {
        Edit::Margin(u16::try_from(value).ok()?)
    } else if let Some(output) = parse(event, "output") {
        Edit::Output(output)
    } else if let Some(value) = event.get("picker") {
        Edit::Picker(value.as_str().and_then(Region::parse))
    } else if let Some(value) = event["applet_search"].as_str() {
        Edit::Search(value.to_string())
    } else if let Some(open) = event["installed"].as_bool() {
        Edit::Overview(open)
    } else if let Some(id) = event["add_to_bar"].as_str() {
        Edit::AddToBar(id.to_string())
    } else if let Some(add) = event.get("add") {
        Edit::Add(
            Region::parse(add.get(0)?.as_str()?)?,
            add.get(1)?.as_str()?.to_string(),
        )
    } else if let Some(value) = event.get("remove") {
        Edit::Remove(slot(value)?)
    } else if let Some(value) = event.get("step") {
        Edit::Step(slot(value)?, value.get(2)?.as_i64()?.signum() as i32)
    } else if let Some(value) = event.get("drag_start") {
        Edit::DragStart(slot(value)?)
    } else if let Some(value) = event.get("drag_over") {
        Edit::DragOver(slot(value)?)
    } else if let Some(value) = event.get("timing") {
        let timing = match value.get(0)?.as_str()? {
            "wait" => Timing::Wait,
            "transition" => Timing::Transition,
            "handle" => Timing::Handle,
            "unhide" => Timing::Unhide,
            _ => return None,
        };
        Edit::Timing(timing, u32::try_from(value.get(1)?.as_u64()?).ok()?)
    } else {
        return None;
    })
}
/// Capture-mode driver for the System appearance editor, using its messages.
fn capture_appearance(event: &serde_json::Value) -> Option<system_appearance::Message> {
    use crate::desktop::appearance::{ColorRole, FontRole, Surface, SystemMode, ThemeVariant};
    use system_appearance::{Message as Edit, Picker};
    if let Some(name) = event.as_str() {
        return Some(match name {
            "apply" => Edit::Apply,
            "discard" => Edit::Discard,
            "undo" => Edit::Undo,
            "refresh" => Edit::Refresh,
            "use_current" => Edit::UseCurrent,
            "keep_mine" => Edit::KeepMine,
            "recover" => Edit::Recover,
            "keep" => Edit::KeepRecovery,
            _ => return None,
        });
    }
    let text = |key: &str| event[key].as_str();
    let number = |key: &str| event[key].as_u64();
    let font_role = |value: &str| match value {
        "interface" => Some(FontRole::Interface),
        "monospace" => Some(FontRole::Monospace),
        _ => None,
    };
    Some(if let Some(variant) = text("variant") {
        Edit::Variant(match variant {
            "light" => ThemeVariant::Light,
            "dark" => ThemeVariant::Dark,
            _ => return None,
        })
    } else if let Some(mode) = text("mode") {
        Edit::Mode(match mode {
            "light" => SystemMode::Light,
            "dark" => SystemMode::Dark,
            "automatic" => SystemMode::Automatic,
            _ => return None,
        })
    } else if let Some(color) = event.get("color") {
        let role = ColorRole::parse(color.get(0)?.as_str()?)?;
        match color.get(1)?.as_str()? {
            "auto" => Edit::Color(role, None),
            hex => Edit::Color(
                role,
                Some(crate::desktop::appearance::parse_hex(hex, role.alpha())?),
            ),
        }
    } else if let Some(hex) = event.get("hex") {
        Edit::HexInput(
            ColorRole::parse(hex.get(0)?.as_str()?)?,
            hex.get(1)?.as_str()?.to_string(),
        )
    } else if let Some(role) = text("submit") {
        Edit::HexSubmit(ColorRole::parse(role)?)
    } else if let Some(width) = number("outline") {
        Edit::OutlineWidth(u32::try_from(width).ok()?)
    } else if let Some(value) = event.get("roundness") {
        Edit::Roundness(serde_json::from_value(value.clone()).ok()?)
    } else if let Some(value) = event.get("density") {
        Edit::Density(serde_json::from_value(value.clone()).ok()?)
    } else if let Some(value) = event.get("frosted") {
        Edit::Frosted(
            Surface::parse(value.get(0)?.as_str()?)?,
            value.get(1)?.as_bool()?,
        )
    } else if let Some(step) = number("blur") {
        Edit::Blur(u8::try_from(step).ok()?)
    } else if let Some(percent) = number("glass") {
        Edit::Glass(u8::try_from(percent.min(100)).ok()?)
    } else if let Some(open) = event["effects"].as_bool() {
        Edit::Effects(open)
    } else if let Some(value) = event.get("window") {
        Edit::Window(
            crate::desktop::appearance::WindowEffect::parse(value.get(0)?.as_str()?)?,
            value.get(1)?.as_bool()?,
        )
    } else if let Some(value) = event.get("picker") {
        Edit::Picker(match value.as_str() {
            None => None,
            Some("icons") => Some(Picker::Icons),
            Some(role) => Some(Picker::Font(font_role(role)?)),
        })
    } else if let Some(query) = text("search") {
        Edit::Search(query.to_string())
    } else if let Some(value) = event.get("font") {
        Edit::FontFamily(
            font_role(value.get(0)?.as_str()?)?,
            value.get(1)?.as_str()?.to_string(),
        )
    } else if let Some(id) = text("icons") {
        Edit::IconTheme(id.to_string())
    } else {
        return None;
    })
}
fn capture_devbox(event: &serde_json::Value) -> Option<Message> {
    let section = |key: &str| {
        DevboxSection::ALL
            .into_iter()
            .find(|section| section.key() == key)
    };
    Some(match event.as_str() {
        Some("drop") => Message::DragDrop,
        Some("cancel") => Message::DragCancel,
        Some(_) => return None,
        None => {
            if let Some(key) = event["history"].as_str() {
                let section = section(key)?;
                if matches!(section, DevboxSection::Uptime | DevboxSection::Services) {
                    return None;
                }
                Message::DevboxHistory(section.key(), event["value"].as_bool()?)
            } else if let Some(key) = event["toggle"].as_str() {
                let key = match key {
                    "memory_cache" => "memory_cache",
                    "swap" => "swap",
                    _ => section(key)?.key(),
                };
                Message::Devbox(key, event["value"].as_bool()?)
            } else if let Some(key) = event["move"].as_str() {
                Message::DevboxMove(section(key)?, event["direction"].as_i64()?.signum() as i32)
            } else if let Some(key) = event["drag_start"].as_str() {
                Message::DevboxDragStart(section(key)?)
            } else if let Some(key) = event["drag_over"].as_str() {
                Message::DevboxDragOver(section(key)?)
            } else {
                Message::DevboxDragLeave(section(event["drag_leave"].as_str()?)?)
            }
        }
    })
}
fn capture_glance(event: &serde_json::Value) -> Option<Message> {
    if let Some(enabled) = event["enabled"].as_bool() {
        return Some(Message::Widget(Widget::Glance, enabled));
    }
    if let Some(style) = event.get("style") {
        return Some(Message::GlanceStyle(
            serde_json::from_value(style.clone()).ok()?,
        ));
    }
    if let Some(density) = event.get("density") {
        return Some(Message::GlanceDensity(
            serde_json::from_value(density.clone()).ok()?,
        ));
    }
    if let Some(opacity) = event["opacity"].as_u64().filter(|value| *value <= 100) {
        return Some(Message::GlanceOpacity(opacity as u8));
    }
    let key = match event["section"].as_str()? {
        "show_clock" => "show_clock",
        "show_weather" => "show_weather",
        "show_calendar" => "show_calendar",
        "show_tomorrow" => "show_tomorrow",
        _ => return None,
    };
    Some(Message::GlanceSection(key, event["value"].as_bool()?))
}
#[cfg(test)]
thread_local! {
    /// Draws the service as a real one would, for captures. Tests never press
    /// its controls, so nothing reaches systemctl.
    static DRAW_REAL_SERVICE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
fn preview() -> bool {
    #[cfg(test)]
    if DRAW_REAL_SERVICE.with(std::cell::Cell::get) {
        return false;
    }
    std::env::var_os("DESKTOP_CARDS_CONFIG").is_some()
}
fn capture_dir() -> Option<PathBuf> {
    std::env::var_os("DESKTOP_CARDS_SETTINGS_CAPTURE_DIR").map(PathBuf::from)
}
/// Capture commands (editor events, scroll, close) need both an alternate
/// app config and a capture folder; either alone leaves only page links.
fn capture_commands() -> bool {
    capture_gate(preview(), capture_dir().is_some())
}
fn capture_gate(alternate_config: bool, capture_dir: bool) -> bool {
    alternate_config && capture_dir
}
/// A capture command may write desktop settings or the change journal only
/// through an explicit, existing fixture root; previews still edit drafts.
/// Capture-mode driver for the Windows editor, using its messages.
fn capture_windows(event: &serde_json::Value) -> Option<windows::Message> {
    use crate::desktop::appearance::ThemeVariant;
    use crate::desktop::windows::{Behavior, Gap, TileBehavior};
    use windows::Message as Edit;
    if let Some(name) = event.as_str() {
        return Some(match name {
            "apply" => Edit::Apply,
            // "apply_scope" is the earlier name of the first tiling step.
            "apply_first" | "apply_scope" => Edit::ApplyFirst,
            "discard" => Edit::Discard,
            "undo" => Edit::Undo,
            "refresh" => Edit::Refresh,
            "use_current" => Edit::UseCurrent,
            "keep_mine" => Edit::KeepMine,
            "recover" => Edit::Recover,
            "keep" => Edit::KeepRecovery,
            _ => return None,
        });
    }
    let text = |key: &str| event[key].as_str();
    let flag = |key: &str| event[key].as_bool();
    Some(if let Some(on) = flag("autotile") {
        Edit::Autotile(on)
    } else if let Some(scope) = text("scope") {
        Edit::Scope(match scope {
            "global" => TileBehavior::Global,
            "per_workspace" => TileBehavior::PerWorkspace,
            _ => return None,
        })
    } else if let Some(variant) = text("variant") {
        Edit::Variant(match variant {
            "light" => ThemeVariant::Light,
            "dark" => ThemeVariant::Dark,
            _ => return None,
        })
    } else if let Some(gap) = event.get("gap") {
        let side = match gap.get(0)?.as_str()? {
            "outer" => Gap::Outer,
            "inner" => Gap::Inner,
            _ => return None,
        };
        Edit::Gap(side, u32::try_from(gap.get(1)?.as_u64()?).ok()?)
    } else if let Some(pair) = event.get("flag") {
        let name = pair.get(0)?.as_str()?;
        let behavior = Behavior::ALL.into_iter().find(|b| b.name() == name)?;
        Edit::Flag(behavior, pair.get(1)?.as_bool()?)
    } else if let Some(delay) = text("delay") {
        Edit::DelayInput(delay.into())
    } else if let Some(on) = flag("edge_snap") {
        Edit::EdgeSnap(on)
    } else if let Some(distance) = text("snap") {
        Edit::SnapInput(distance.into())
    } else if let Some(open) = flag("advanced") {
        Edit::Advanced(open)
    } else {
        return None;
    })
}

/// Capture-mode driver for the Workspaces editor, using its messages.
fn capture_workspaces(event: &serde_json::Value) -> Option<workspaces::Message> {
    use crate::desktop::workspaces::{TypingAction, WorkspaceLayout, WorkspaceMode};
    use workspaces::Message as Edit;
    if let Some(name) = event.as_str() {
        return Some(match name {
            "apply" => Edit::Apply,
            "discard" => Edit::Discard,
            "undo" => Edit::Undo,
            "refresh" => Edit::Refresh,
            "use_current" => Edit::UseCurrent,
            "keep_mine" => Edit::KeepMine,
            "recover" => Edit::Recover,
            "keep" => Edit::KeepRecovery,
            _ => return None,
        });
    }
    let text = |key: &str| event[key].as_str();
    Some(if let Some(mode) = text("mode") {
        Edit::Mode(match mode {
            "output_bound" => WorkspaceMode::OutputBound,
            "global" => WorkspaceMode::Global,
            _ => return None,
        })
    } else if let Some(layout) = text("layout") {
        Edit::Layout(match layout {
            "vertical" => WorkspaceLayout::Vertical,
            "horizontal" => WorkspaceLayout::Horizontal,
            _ => return None,
        })
    } else if let Some(typing) = text("typing") {
        Edit::Typing(match typing {
            "none" => TypingAction::None,
            "open_launcher" => TypingAction::OpenLauncher,
            "open_applications" => TypingAction::OpenApplications,
            _ => return None,
        })
    } else if let Some(on) = event["wraparound"].as_bool() {
        Edit::Wraparound(on)
    } else {
        return None;
    })
}

/// Capture-mode driver for the Floating apps editor, using its messages.
fn capture_window_rules(event: &serde_json::Value) -> Option<window_rules::Message> {
    use window_rules::Message as Edit;
    if let Some(name) = event.as_str() {
        return Some(match name {
            "add" => Edit::Add,
            "save" => Edit::Save,
            "cancel" => Edit::Cancel,
            "apply" => Edit::Apply,
            "discard" => Edit::Discard,
            "undo" => Edit::Undo,
            "refresh" => Edit::Refresh,
            "use_current" => Edit::UseCurrent,
            "keep_mine" => Edit::KeepMine,
            "recover" => Edit::Recover,
            "keep" => Edit::KeepRecovery,
            _ => return None,
        });
    }
    let text = |key: &str| event[key].as_str().map(str::to_owned);
    let pair = |key: &str| -> Option<(String, String)> {
        let value = event.get(key)?;
        Some((
            value.get(0)?.as_str()?.into(),
            value.get(1)?.as_str()?.into(),
        ))
    };
    Some(if let Some(value) = text("search") {
        Edit::Search(value)
    } else if let Some((appid, title)) = pair("edit") {
        Edit::Edit(appid, title)
    } else if let Some(value) = text("app_id") {
        Edit::AppId(value)
    } else if let Some(value) = text("title") {
        Edit::Title(value)
    } else if let Some(on) = event["advanced"].as_bool() {
        Edit::Advanced(on)
    } else if let Some(value) = text("app_pattern") {
        Edit::AppPattern(value)
    } else if let Some(value) = text("title_pattern") {
        Edit::TitlePattern(value)
    } else if let Some(open) = event["picker"].as_bool() {
        Edit::Picker(open)
    } else if let Some(value) = text("pick") {
        Edit::Pick(value)
    } else if let Some(toggle) = event.get("toggle") {
        Edit::Toggle(
            toggle.get(0)?.as_str()?.into(),
            toggle.get(1)?.as_str()?.into(),
            toggle.get(2)?.as_bool()?,
        )
    } else if let Some((appid, title)) = pair("remove") {
        Edit::Remove(appid, title)
    } else if let Some((appid, title)) = pair("expand") {
        Edit::Expand(Some((appid, title)))
    } else {
        return None;
    })
}

/// Capture-mode driver for the Shortcuts editor, using its messages.
/// Combinations are given as text (`"Super+Shift+K"`).
fn capture_shortcuts(event: &serde_json::Value) -> Option<shortcuts::Message> {
    use crate::desktop::shortcuts::{Binding, Target};
    use shortcuts::{Answer, Filter, Message as Edit};
    if let Some(name) = event.as_str() {
        return Some(match name {
            "add" => Edit::Add,
            "save" => Edit::Save,
            "cancel" => Edit::Cancel,
            "replace" => Edit::Answer(Answer::Replace),
            "turn_back_on" => Edit::Answer(Answer::TurnBackOn),
            "keep_off" => Edit::Answer(Answer::KeepOff),
            "cancel_question" => Edit::Answer(Answer::Cancel),
            "apply" => Edit::Apply,
            "discard" => Edit::Discard,
            "undo" => Edit::Undo,
            "refresh" => Edit::Refresh,
            "use_current" => Edit::UseCurrent,
            "keep_mine" => Edit::KeepMine,
            "recover" => Edit::Recover,
            "keep" => Edit::KeepRecovery,
            _ => return None,
        });
    }
    let text = |key: &str| event[key].as_str().map(str::to_owned);
    let ident = |key: &str| {
        Binding::parse_partial(event[key].as_str()?)
            .ok()
            .map(|b| b.ident())
    };
    Some(if let Some(value) = text("search") {
        Edit::Search(value)
    } else if let Some(filter) = text("filter") {
        Edit::Filter(match filter.as_str() {
            "all" => Filter::All,
            "custom" => Filter::Custom,
            "builtin" => Filter::Builtin,
            _ => return None,
        })
    } else if let Some(at) = ident("edit") {
        Edit::Edit(Target::Entry(at))
    } else if let Some(at) = ident("edit_paused") {
        Edit::Edit(Target::Paused(at))
    } else if let Some(value) = text("name") {
        Edit::Name(value)
    } else if let Some(value) = text("combo") {
        Edit::Combo(value)
    } else if let Some(value) = text("command") {
        Edit::Command(value)
    } else if let Some(pair) = event.get("running") {
        let at = Binding::parse_partial(pair.get(0)?.as_str()?).ok()?.ident();
        Edit::Running(at, pair.get(1)?.as_bool()?)
    } else if let Some(pair) = event.get("default") {
        let at = Binding::parse_partial(pair.get(0)?.as_str()?).ok()?.ident();
        Edit::Default(at, pair.get(1)?.as_bool()?)
    } else if let Some(at) = ident("remove") {
        Edit::Remove(Target::Entry(at))
    } else if let Some(at) = ident("remove_paused") {
        Edit::Remove(Target::Paused(at))
    } else if let Some(at) = ident("restore") {
        Edit::Restore(at)
    } else if let Some(at) = ident("expand") {
        Edit::Expand(Some(at))
    } else {
        return None;
    })
}

/// Capture-mode driver for the Wallpaper editor, using its messages.
fn capture_wallpaper(event: &serde_json::Value) -> Option<wallpaper::Message> {
    use crate::desktop::wallpaper::{BgColor, BgGradient, SamplingMethod, Target, srgb_to_linear};
    use wallpaper::{FitChoice, Message as Edit, Pick, Tab, parse_rgb};
    if let Some(name) = event.as_str() {
        return Some(match name {
            "use_shared" => Edit::UseShared,
            "suggest_accent" => Edit::SuggestAccent,
            "clear_accent" => Edit::ClearAccent,
            "resolve_theme_accent" => Edit::ResolveThemeAccent,
            "keep_colors" => Edit::KeepColors,
            "apply" => Edit::Apply,
            "discard" => Edit::Discard,
            "undo" => Edit::Undo,
            "refresh" => Edit::Refresh,
            "use_current" => Edit::UseCurrent,
            "keep_mine" => Edit::KeepMine,
            "recover" => Edit::Recover,
            "keep" => Edit::KeepRecovery,
            _ => return None,
        });
    }
    let text = |key: &str| event[key].as_str();
    Some(if let Some(enabled) = event["automatic_colors"].as_bool() {
        Edit::AutomaticColors(enabled)
    } else if let Some(text) = text("accent_text") {
        Edit::AccentText(text.into())
    } else if let Some(sync) = event["sync_colors"].as_bool() {
        Edit::SyncColors(sync)
    } else if let Some(color) = text("accent") {
        Edit::Accent(parse_rgb(color)?.map(|channel| (channel * 255.).round() as u8))
    } else if let Some(page) = event["page"].as_u64() {
        // Gallery page (zero-based; clamped by the editor). Reads only.
        Edit::Page(usize::try_from(page).ok()?)
    } else if let Some(tab) = text("tab") {
        Edit::Tab(match tab {
            "desktop_cards" => Tab::Bundled,
            "cosmic" => Tab::Cosmic,
            "yours" => Tab::Yours,
            "colors" => Tab::Colors,
            _ => return None,
        })
    } else if let Some(select) = event.get("select") {
        Edit::Select(if let Some(name) = select["bundled"].as_str() {
            Pick::Bundled(name.into())
        } else if let Some(color) = select["color"].as_str() {
            Pick::Color(BgColor::Single(parse_rgb(color)?))
        } else if let Some(stops) = select["gradient"].as_array() {
            let colors = stops
                .iter()
                .map(|stop| Some(parse_rgb(stop.as_str()?)?.map(srgb_to_linear)))
                .collect::<Option<Vec<_>>>()?;
            if !(2..=8).contains(&colors.len()) {
                return None;
            }
            Pick::Color(BgColor::Gradient(BgGradient {
                colors,
                radius: select["angle"].as_f64().unwrap_or(180.).clamp(0., 360.) as f32,
            }))
        } else {
            return None;
        })
    } else if let Some(fit) = text("fit") {
        Edit::Fit(match fit {
            "fill" => FitChoice::Fill,
            "fit" => FitChoice::Fit,
            "stretch" => FitChoice::Stretch,
            _ => return None,
        })
    } else if let Some(color) = text("fit_color") {
        Edit::FitColor(color.into())
    } else if let Some(same) = event["same"].as_bool() {
        Edit::Same(same)
    } else if let Some(display) = text("display") {
        Edit::Display(match display {
            "shared" => Target::Shared,
            name if crate::desktop::wallpaper::valid_output_name(name) => {
                Target::Output(name.into())
            }
            _ => return None,
        })
    } else if let Some(seconds) = event["every"].as_u64() {
        Edit::Every(seconds)
    } else if let Some(order) = text("order") {
        Edit::Order(match order {
            "in_order" => SamplingMethod::Alphanumeric,
            "shuffle" => SamplingMethod::Random,
            _ => return None,
        })
    } else {
        return None;
    })
}

/// Capture-mode driver for the Desktop icons editor, using its messages.
fn capture_desktop_icons(event: &serde_json::Value) -> Option<desktop_icons::Message> {
    use crate::desktop::desktop_icons::Show;
    use desktop_icons::Message as Edit;
    if let Some(name) = event.as_str() {
        return Some(match name {
            "apply" => Edit::Apply,
            "discard" => Edit::Discard,
            "undo" => Edit::Undo,
            "refresh" => Edit::Refresh,
            "use_current" => Edit::UseCurrent,
            "keep_mine" => Edit::KeepMine,
            "recover" => Edit::Recover,
            "keep" => Edit::KeepRecovery,
            _ => return None,
        });
    }
    let percent = |key: &str| {
        event[key]
            .as_u64()
            .and_then(|value| u16::try_from(value).ok())
    };
    Some(if let Some(size) = percent("size") {
        Edit::Size(size)
    } else if let Some(spacing) = percent("spacing") {
        Edit::Spacing(spacing)
    } else if let Some(show) = event["show"].as_array() {
        let what = match show.first()?.as_str()? {
            "folder" => Show::Folder,
            "drives" => Show::Drives,
            "trash" => Show::Trash,
            _ => return None,
        };
        Edit::Show(what, show.get(1)?.as_bool()?)
    } else {
        return None;
    })
}

fn capture_automation(event: &serde_json::Value) -> Option<automation::Message> {
    use crate::automation::{Change, ProfileRef};
    use automation::{DraftEdit, Kind, Message as Edit, PauseFor};
    if let Some(name) = event.as_str() {
        return Some(match name {
            "save" => Edit::Save,
            "cancel" => Edit::Cancel,
            "resume" => Edit::Resume,
            "refresh" => Edit::Refresh,
            "start_over" => Edit::StartOver,
            _ => return None,
        });
    }
    let text = |key: &str| event[key].as_str().map(String::from);
    Some(if let Some(kind) = text("new") {
        Edit::New(if kind == "display" {
            Kind::Display
        } else if kind == "solar" {
            Kind::Solar
        } else {
            Kind::Schedule
        })
    } else if let Some(event) = event.get("sun_event") {
        Edit::Draft(DraftEdit::Event(
            serde_json::from_value(event.clone()).ok()?,
        ))
    } else if let Some(source) = event.get("city_source") {
        Edit::Draft(DraftEdit::Source(
            serde_json::from_value(source.clone()).ok()?,
        ))
    } else if let Some(city) = event.get("schedule_city") {
        Edit::ManualCity(serde_json::from_value(city.clone()).ok()?)
    } else if let Some(id) = text("edit") {
        Edit::Edit(id)
    } else if let Some(time) = text("time") {
        Edit::Draft(DraftEdit::Time(time))
    } else if let Some(day) = event["day"].as_u64() {
        Edit::Draft(DraftEdit::Day(day.min(6) as usize))
    } else if let Some(change) = text("change") {
        Edit::Draft(DraftEdit::Change(if change == "disconnect" {
            Change::Disconnect
        } else {
            Change::Connect
        }))
    } else if let Some(display) = event.get("display") {
        Edit::Draft(DraftEdit::Display(display.as_str().map(String::from)))
    } else if let Some(preset) = text("preset") {
        Edit::Draft(DraftEdit::Profile(ProfileRef::Preset(preset)))
    } else if let Some(saved) = text("saved") {
        Edit::Draft(DraftEdit::Profile(ProfileRef::Saved(saved)))
    } else if let Some(on) = event["enable"].as_bool() {
        Edit::Enable(on)
    } else if let Some(id) = text("delete") {
        Edit::Delete(id, event["confirm"].as_bool().unwrap_or(false))
    } else if let Some(pause) = text("pause") {
        Edit::Pause(match pause.as_str() {
            "next" => PauseFor::Next,
            "hour" => PauseFor::Hour,
            "today" => PauseFor::Today,
            _ => PauseFor::Resume,
        })
    } else {
        return None;
    })
}
/// A `"motion"` capture action and whether it writes desktop settings
/// (the sidebar slide is a Halcyon preference, saved like the rest).
fn capture_motion(event: &serde_json::Value) -> Option<(Message, bool)> {
    if let Some(on) = event["animations"].as_bool() {
        let message = motion::Message::Animations(on);
        let writes = message.writes();
        return Some((Message::Motion(message), writes));
    }
    if let Some(on) = event["slide"].as_bool() {
        return Some((Message::SidebarSlide(on), false));
    }
    (event.as_str() == Some("refresh"))
        .then_some((Message::Motion(motion::Message::Refresh), false))
}
fn capture_allows(writes: bool, fixture: bool) -> bool {
    fixture || !writes
}
fn settings_command_path() -> Option<PathBuf> {
    Config::path().map(|path| path.with_file_name("settings-command.json"))
}
fn desktop_command_path() -> Option<PathBuf> {
    if preview() {
        Config::path().map(|path| path.with_file_name("desktop-command.json"))
    } else {
        crate::paths::runtime_dir().map(|dir| dir.join("command.json"))
    }
}
/// Whether the desktop can take Arrange widgets: somewhere to send the
/// request and a widget on the desktop to arrange.
fn desktop_arrange_available(config: &Config) -> bool {
    desktop_command_path().is_some()
        && crate::drawer::Widget::ALL
            .iter()
            .any(|widget| config.widget_visible(*widget))
}
fn desktop_command_on_display(
    action: &'static str,
    status: &'static str,
    display: Option<String>,
) -> Task<Message> {
    desktop_command(action, status, display, false)
}
/// Asks the desktop to `action`. With `arrange_here`, a desktop that can't
/// take it opens the editor in Settings instead of only reporting it.
fn desktop_command(
    action: &'static str,
    status: &'static str,
    display: Option<String>,
    arrange_here: bool,
) -> Task<Message> {
    desktop_request(action, status, display, arrange_here, None, None)
}
/// [`desktop_command`], naming the widget Arrange opens with picked. Where
/// the desktop can't take it, that widget is moved in Settings instead.
fn desktop_request(
    action: &'static str,
    status: &'static str,
    display: Option<String>,
    arrange_here: bool,
    pick: Option<crate::drawer::Widget>,
    workspace: Option<crate::config::workspaces::Scope>,
) -> Task<Message> {
    let path = desktop_command_path();
    let isolated = preview();
    cosmic::task::future(async move {
        let result = tokio::task::spawn_blocking(move || {
            if !isolated && !crate::instance::widgets_running() {
                let output = std::process::Command::new("/usr/bin/systemctl")
                    .args([
                        "--user",
                        if action == "locate" { "is-active" } else { "start" },
                        crate::paths::SERVICE,
                    ])
                    .output()
                    .map_err(|error| format!("Could not show desktop widgets: {error}"))?;
                if !output.status.success() {
                    return Err(if action == "locate" {
                        "Widgets are stopped. Start widgets to locate this card."
                    } else {
                        "Could not show desktop widgets. Check the Halcyon service."
                    }.into());
                }
            }
            let path = path.ok_or_else(|| "Desktop session unavailable".to_string())?;
            let parent = path
                .parent()
                .ok_or_else(|| "Desktop command directory unavailable".to_string())?;
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            let temp = path.with_extension("tmp");
            let mut command = json!({"action": action, "display": display});
            if let Some(widget) = pick {
                command["widget"] = widget.key().into();
            }
            if let Some(scope) = workspace {
                command["workspace"] = json!(scope);
            }
            std::fs::write(&temp, command.to_string()).map_err(|error| error.to_string())?;
            std::fs::rename(temp, path).map_err(|error| error.to_string())
        })
        .await
        .unwrap_or_else(|error| Err(error.to_string()));
        match (result, pick) {
            (Err(error), Some(widget)) if arrange_here => Message::ArrangeWidgetHere(widget, error),
            (Err(error), None) if arrange_here => Message::ArrangeHere(error),
            (result, _) => Message::CommandDone(status.into(), result),
        }
    })
}
fn normalize_folder(input: &str) -> Result<String, String> {
    let input = input.trim();
    if input.is_empty() {
        return Err("Choose a folder or enter its path".into());
    }
    let path = if input == "~" {
        dirs::home_dir().ok_or("Home directory unavailable")?
    } else if let Some(tail) = input.strip_prefix("~/") {
        dirs::home_dir()
            .ok_or("Home directory unavailable")?
            .join(tail)
    } else {
        PathBuf::from(input)
    };
    let path = path
        .canonicalize()
        .map_err(|_| "That folder does not exist".to_string())?;
    if !path.is_dir() {
        return Err("Choose a folder rather than a file".into());
    }
    Ok(path.to_string_lossy().into_owned())
}
fn run_command(command: PathBuf, args: Vec<String>, status: &'static str) -> Task<Message> {
    cosmic::task::future(async move {
        let result = tokio::task::spawn_blocking(move || {
            let output = std::process::Command::new(command)
                .args(args)
                .output()
                .map_err(|e| e.to_string())?;
            if output.status.success() {
                Ok(())
            } else {
                let error = String::from_utf8_lossy(&output.stderr).trim().to_string();
                Err(if error.is_empty() {
                    format!("Action failed ({})", output.status)
                } else {
                    error
                })
            }
        })
        .await
        .unwrap_or_else(|error| Err(error.to_string()));
        Message::CommandDone(status.into(), result)
    })
}
fn controller(args: Vec<String>, status: &'static str) -> Task<Message> {
    run_command(crate::paths::controller(), args, status)
}
impl Settings {
    /// Both the wallpaper picker and the look review check package files offline.
    fn check_pictures(&mut self) -> Task<Message> {
        if preview() {
            self.failed("Checking installed pictures is off in preview mode".into());
            Task::none()
        } else if self.busy {
            Task::none()
        } else {
            self.working("Checking built-in pictures…");
            controller(vec!["wallpapers-install".into()], PICTURES_CHECKED)
        }
    }
}
/// What stands behind a failure the footer says in a plain sentence.
#[derive(Debug, Clone)]
pub(crate) struct FooterFailure {
    shown: String,
    pub details: Option<String>,
    pub retry: Option<Box<Message>>,
}
/// The footer's plain sentence for a command that failed: what `status`
/// (the words for its success) says didn't happen, or the error itself
/// when it already reads plainly. Where trying again can work, the retry.
fn command_failure(status: &str, error: &str) -> (String, Option<Message>) {
    match status {
        WIDGETS_STARTED => (
            "The widgets couldn’t start. Try again, or see Help for what went wrong.".into(),
            Some(Message::Background(true)),
        ),
        WIDGETS_STOPPED => (
            "The widgets couldn’t stop. Try again.".into(),
            Some(Message::Background(false)),
        ),
        "Startup preference saved" => (
            "Halcyon couldn’t change whether it starts at sign-in. Try again.".into(),
            None,
        ),
        "Signing out" => (
            "Couldn’t sign out. Sign out from the system menu instead.".into(),
            None,
        ),
        "System settings opened" => ("Couldn’t open COSMIC Settings. Try again.".into(), None),
        "Edge controls opened" => ("Couldn’t open the edge menu. Try again.".into(), None),
        "Previous wallpaper restored" => (
            "Couldn’t put your previous wallpaper back. Try again.".into(),
            None,
        ),
        PICTURES_CHECKED => (
            "Check failed. Reinstall Halcyon if pictures are missing.".into(),
            None,
        ),
        "Palette and wallpaper matched" | "COSMIC colors matched" => {
            ("Couldn’t match the colors. Try again.".into(), None)
        }
        _ => match status.strip_suffix(" opened") {
            // Links and guides a browser opens.
            Some(thing) => (
                format!(
                    "Couldn’t open the {}. Check that you have a default web browser, then try again.",
                    thing.to_lowercase()
                ),
                None,
            ),
            None => (plain_failure(error), None),
        },
    }
}
const PICTURES_CHECKED: &str = "Built-in pictures checked";
/// What the footer says once Start or Stop for the widgets is done.
const WIDGETS_STARTED: &str = "Widgets started";
const WIDGETS_STOPPED: &str = "Widgets stopped";
fn systemctl(args: Vec<&'static str>, status: &'static str) -> Task<Message> {
    let mut command = vec!["--user".into()];
    command.extend(args.into_iter().map(String::from));
    command.push(crate::paths::SERVICE.into());
    run_command("/usr/bin/systemctl".into(), command, status)
}
/// What setup's Apply runs: the widgets start now, and at sign-in only
/// when `startup`. The last step is read back like Start on the Halcyon page.
fn setup_start_steps(startup: bool) -> Vec<(Vec<&'static str>, &'static str)> {
    if startup {
        vec![(vec!["enable", "--now"], WIDGETS_STARTED)]
    } else {
        vec![
            (vec!["disable"], "Halcyon won't start at sign-in"),
            (vec!["start"], WIDGETS_STARTED),
        ]
    }
}
/// What Undo setup runs to put the widgets back to how they ran before.
fn setup_restore_steps(before: wizard::Service) -> Vec<(Vec<&'static str>, &'static str)> {
    let mut steps = vec![(
        vec![if before.startup { "enable" } else { "disable" }],
        "Startup preference saved",
    )];
    if before.running {
        steps.push((vec!["start"], WIDGETS_STARTED));
    } else {
        steps.push((vec!["stop"], WIDGETS_STOPPED));
    }
    steps
}
/// Runs systemctl steps one after another.
fn systemctl_steps(steps: Vec<(Vec<&'static str>, &'static str)>) -> Task<Message> {
    steps
        .into_iter()
        .map(|(args, status)| systemctl(args, status))
        .reduce(Task::chain)
        .unwrap_or_else(Task::none)
}
fn checks_service_on_entry(page: Page) -> bool {
    matches!(
        page,
        Page::General
            | Page::Overview
            | Page::Home
            | Page::AppearanceMenu
            | Page::DesktopProfiles
            | Page::ActivityIsland
            | Page::EdgeMenu
    )
}

fn observes_widgets(page: Page) -> bool {
    checks_service_on_entry(page) || navigation::widget_of(page).is_some()
}

fn service_task() -> Task<Message> {
    cosmic::task::future(async {
        let result = tokio::task::spawn_blocking(|| {
            let check = |verb| {
                std::process::Command::new("/usr/bin/systemctl")
                    .args(["--user", verb, crate::paths::SERVICE])
                    .output()
                    .map(|out| out.status.success())
                    .map_err(|e| e.to_string())
            };
            Ok(ServiceState::observed(check("is-active")?, check("is-enabled")?))
        })
        .await
        .unwrap_or_else(|error| Err(error.to_string()));
        Message::Service(result)
    })
}

#[cfg(test)]
mod feedback_tests;
#[cfg(test)]
mod future_builder_probe;
#[cfg(test)]
mod onboarding_tests;
#[cfg(test)]
mod theme_journey_tests;
#[cfg(test)]
mod keyboard_tests;
#[cfg(test)]
mod personal_tests;
#[cfg(test)]
mod ux_tests;
#[cfg(test)]
mod wizard_tests;
#[cfg(test)]
mod wording_tests;
#[cfg(test)]
mod widgets_ux_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use cosmic::Application;
    use cosmic::iced::advanced::widget::Tree;
    include!("settings/redesign_tests.rs");
    include!("settings/home_tests.rs");
    include!("settings/looks_page_tests.rs");
    include!("settings/bars_page_tests.rs");
    include!("settings/live_pictures_tests.rs");
    include!("settings/widget_recovery_tests.rs");
    include!("settings/finish_scope_tests.rs");
    include!("settings/wallpaper_accent_tests.rs");
    include!("settings/product_tests.rs");
    include!("settings/solar_tests.rs");
    include!("settings/adaptive_tests.rs");
    include!("settings/polish_tests.rs");
    include!("settings/structure_tests.rs");
    include!("settings/search_label_tests.rs");
    include!("settings/corners_tests.rs");
    include!("settings/clock_stage_tests.rs");
    include!("settings/clock_gallery_tests.rs");
    include!("settings/devices_tests.rs");
    include!("settings/messages_tests.rs");
    include!("settings/markets_tests.rs");
    include!("settings/icon_packs_tests.rs");
    include!("settings/glance_off_tests.rs");
    include!("settings/looks_tests.rs");
    include!("settings/visual_choice_tests.rs");
    include!("settings/edge_menu_tests.rs");
    include!("settings/comfort_tests.rs");
    include!("settings/dock_glass_tests.rs");
    include!("settings/names_tests.rs");
    include!("settings/bars_ux_tests.rs");

    /// What Wallpaper & colors recommends for a solid color background.
    fn recommended_color(rgb: [f32; 3]) -> [u8; 3] {
        crate::desktop::wallpaper::automatic::recommended(
            &crate::desktop::wallpaper::palette::from_color(
                &crate::desktop::wallpaper::BgColor::Single(rgb),
            ),
        )
        .unwrap()
    }

    fn devbox_test_child(name: &str) -> bool {
        if std::env::var("DESKTOP_CARDS_DEVBOX_SETTINGS_TEST").as_deref() == Ok(name) {
            return false;
        }
        let dir = std::env::temp_dir().join(format!("cards-devbox-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        std::fs::write(
            &path,
            r#"{"theme":"teal","widget_order":["weather","devbox","projects"],"widget_positions":{"weather":[0.5,0.4]},"devbox":{"services":false,"memory_cache":true,"swap":true,"order":["cpu","memory","disk","network","gpu","uptime","services"],"future_metric":17},"future_field":42}"#,
        )
        .unwrap();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &format!("settings::tests::{name}")])
            .env("DESKTOP_CARDS_DEVBOX_SETTINGS_TEST", name)
            .env("DESKTOP_CARDS_CONFIG", &path)
            .env("DESKTOP_CARDS_SETTINGS_CAPTURE_DIR", dir.join("captures"))
            .status()
            .unwrap();
        let _ = std::fs::remove_dir_all(dir);
        assert!(status.success());
        true
    }

    fn devbox_command(app: &mut Settings, events: serde_json::Value) {
        std::fs::write(
            settings_command_path().unwrap(),
            serde_json::to_vec(&json!({"devbox": events})).unwrap(),
        )
        .unwrap();
        let _ = app.update(Message::Tick);
    }

    fn raw_preferences() -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(Config::path().unwrap()).unwrap()).unwrap()
    }

    /// Which inputs an isolated desktop settings child receives.
    #[derive(Clone, Copy, Default)]
    struct DesktopEnv {
        /// `DESKTOP_CARDS_CONFIG` names an alternate app config.
        app_config: bool,
        /// `DESKTOP_CARDS_SETTINGS_CAPTURE_DIR` is set.
        capture: bool,
        /// `DESKTOP_CARDS_DESKTOP_ROOT` names a fixture root.
        fixture: bool,
        /// Whether the installed icon themes are readable.
        icons: Icons,
    }

    /// The child's data dir hides the installed icon themes, so every icon
    /// draws as an empty slot. Linking them in (read-only, and only when
    /// `/usr/share/icons` exists) makes layout captures look like the app.
    #[derive(Clone, Copy, Default, PartialEq)]
    enum Icons {
        /// Linked while `DESKTOP_CARDS_LAYOUT_EVIDENCE` collects captures,
        /// if a fixture supplies the app's icon theme list. Without one the
        /// app would list the linked themes as installed.
        #[default]
        Evidence,
        /// Always linked.
        Shown,
        /// Never linked: the test is about icon theme discovery.
        Hidden,
    }

    const TEST_ROOT: &str = "DESKTOP_CARDS_TEST_ROOT";

    /// `namespace` may carry its version (`…Builder/v2`); v1 otherwise.
    fn seed(root: &std::path::Path, values: &[(&str, &str, &str)]) {
        for (namespace, key, value) in values {
            let folder = if namespace.contains('/') {
                root.join(namespace)
            } else {
                root.join(namespace).join("v1")
            };
            let path = folder.join(key);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, value).unwrap();
        }
    }

    /// Runs `name` in a child process. Every case gets its own HOME and XDG
    /// directories seeded like a live COSMIC desktop, and inherited fixture
    /// and capture inputs are scrubbed, so no case can reach the user's real
    /// configuration or state even if a guard regresses.
    fn desktop_test_child(name: &str, env: DesktopEnv) -> bool {
        if std::env::var("DESKTOP_CARDS_DESKTOP_SETTINGS_TEST").as_deref() == Ok(name) {
            return false;
        }
        let dir = std::env::temp_dir().join(format!("cards-desktop-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let home = dir.join("home");
        let defaults = [
            (
                "com.system76.CosmicPanel",
                "entries",
                "[\"Panel\",\"Dock\"]",
            ),
            ("com.system76.CosmicPanel.Dock", "anchor", "Bottom"),
            ("com.system76.CosmicPanel.Dock", "size", "L"),
            (
                "com.system76.CosmicPanel.Dock",
                "plugins_center",
                "Some([\"a\"])",
            ),
            ("com.system76.CosmicPanel.Panel", "anchor", "Top"),
            ("com.system76.CosmicTheme.Mode", "is_dark", "true"),
            ("com.system76.CosmicTk", "interface_density", "Standard"),
            (
                "com.system76.CosmicTheme.Dark.Builder/v2",
                "active_hint",
                "3",
            ),
            (
                "com.system76.CosmicTheme.Light.Builder/v2",
                "accent",
                "Some(\"#3584E4FF\")",
            ),
        ];
        // The fake live desktop: system defaults plus user overrides.
        seed(&dir.join("data/cosmic"), &defaults);
        seed(
            &home.join(".config/cosmic"),
            &[
                ("com.system76.CosmicPanel.Dock", "anchor", "Right"),
                (
                    "com.system76.CosmicTheme.Light.Builder/v2",
                    "accent",
                    "Some(\"#E5A50AFF\")",
                ),
            ],
        );
        std::fs::create_dir_all(home.join(".local/share")).unwrap();
        let preferences = r#"{"theme":"teal","future_field":42}"#;
        let config = dir.join("app/config.json");
        std::fs::create_dir_all(config.parent().unwrap()).unwrap();
        std::fs::write(&config, preferences).unwrap();
        // Without an alternate config the app uses its default path in HOME.
        let default_config = home.join(".config/halcyon/config.json");
        std::fs::create_dir_all(default_config.parent().unwrap()).unwrap();
        std::fs::write(&default_config, preferences).unwrap();
        let root = dir.join("cosmic-root");
        seed(&root.join("system/cosmic"), &defaults);
        // Fixture discovery: a font manifest and two icon themes.
        std::fs::write(
            root.join("fonts"),
            "interface\tOpen Sans\t400,600,700\titalic\ninterface\tFira Sans\t400\nmonospace\tNoto Sans Mono\t400,700\n",
        )
        .unwrap();
        for (id, name) in [("Cosmic", "COSMIC"), ("Pop", "Pop")] {
            let theme = root.join("icons").join(id);
            std::fs::create_dir_all(&theme).unwrap();
            std::fs::write(
                theme.join("index.theme"),
                format!("[Icon Theme]\nName={name}\nDirectories=scalable\n"),
            )
            .unwrap();
        }
        let icons = match env.icons {
            Icons::Evidence => {
                env.fixture && std::env::var_os("DESKTOP_CARDS_LAYOUT_EVIDENCE").is_some()
            }
            Icons::Shown => true,
            Icons::Hidden => false,
        };
        let system_icons = std::path::Path::new("/usr/share/icons");
        if icons && system_icons.is_dir() {
            // Only the icon themes, read-only; desktop settings stay isolated.
            std::fs::create_dir_all(dir.join("data")).unwrap();
            std::os::unix::fs::symlink(system_icons, dir.join("data/icons")).unwrap();
        }
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", &format!("settings::tests::{name}")])
            .env("DESKTOP_CARDS_DESKTOP_SETTINGS_TEST", name)
            .env(TEST_ROOT, &dir)
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .env("XDG_DATA_HOME", home.join(".local/share"))
            .env("XDG_DATA_DIRS", dir.join("data"))
            .env("XDG_STATE_HOME", home.join(".local/state"))
            .env("XDG_CACHE_HOME", home.join(".cache"))
            .env("XDG_RUNTIME_DIR", dir.join("runtime"))
            .env_remove("DESKTOP_CARDS_CONFIG")
            .env_remove("DESKTOP_CARDS_SETTINGS_CAPTURE_DIR")
            .env_remove("DESKTOP_CARDS_SETTINGS_SIZE")
            .env_remove(crate::desktop::store::FIXTURE_ENV);
        if env.app_config {
            command.env("DESKTOP_CARDS_CONFIG", &config);
        }
        if env.capture {
            command.env("DESKTOP_CARDS_SETTINGS_CAPTURE_DIR", dir.join("captures"));
        }
        if env.fixture {
            command.env(crate::desktop::store::FIXTURE_ENV, &root);
        }
        if matches!(
            name,
            "rain_native_settings_preview_commit_undo_and_clipping"
                | "widget_glass_editor_previews_saves_and_undoes_a_finish"
                | "customization_native_finish_links_and_workspace_editor"
                | "appearance_navigation_preserves_valid_widget_state"
                | "weather_scenes_native_toggle_apply_undo_and_status"
                | "weather_strength_and_adjust_native_controls"
                | "weather_effects_open_from_wallpaper_and_lead_back"
        ) && std::env::var_os("VK_DRIVER_FILES").is_none()
            && std::env::var_os("VK_ICD_FILENAMES").is_none()
        {
            // XDG_DATA_DIRS above deliberately isolates desktop settings, but
            // Vulkan also uses it to find drivers. Keep the actual installed
            // drivers available without exposing the user's desktop config.
            let drivers: Vec<_> = ["/etc/vulkan/icd.d", "/usr/share/vulkan/icd.d"]
                .into_iter()
                .filter_map(|path| std::fs::read_dir(path).ok())
                .flatten()
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
                .collect();
            if !drivers.is_empty() {
                command.env("VK_DRIVER_FILES", std::env::join_paths(drivers).unwrap());
            }
        }
        let status = command.status().unwrap();
        let _ = std::fs::remove_dir_all(dir);
        assert!(status.success());
        true
    }

    /// The child's temporary root. Refuses to continue unless HOME, the XDG
    /// directories and every desktop store path point inside it.
    fn isolated_root() -> PathBuf {
        let root = PathBuf::from(std::env::var_os(TEST_ROOT).expect("isolated child"));
        assert!(root.starts_with(std::env::temp_dir()));
        for name in ["HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_DATA_DIRS"] {
            let value = PathBuf::from(std::env::var_os(name).unwrap());
            assert!(value.starts_with(&root), "{name} escapes the test root");
        }
        assert!(Config::path().unwrap().starts_with(&root));
        root
    }

    /// The fake live desktop: user config, data and system defaults, with
    /// file contents. libcosmic's own theme and toolkit watchers create their
    /// empty `com.system76.CosmicTheme.*` and `com.system76.CosmicTk`
    /// directories when the app starts and renders; those directories are
    /// left out, any file in them is still compared.
    fn live_tree(root: &std::path::Path) -> std::collections::BTreeMap<PathBuf, Option<Vec<u8>>> {
        const LIBCOSMIC: [&str; 2] = ["com.system76.CosmicTheme.", "com.system76.CosmicTk"];
        let mut tree = crate::desktop::store::tests::tree(&root.join("home"));
        // The linked icon themes (`Icons`) are system files, not desktop state.
        for entry in std::fs::read_dir(root.join("data")).unwrap() {
            let path = entry.unwrap().path();
            if path.is_symlink() {
                continue;
            } else if path.is_dir() {
                tree.insert(path.clone(), None);
                tree.extend(crate::desktop::store::tests::tree(&path));
            } else {
                tree.insert(path.clone(), Some(std::fs::read(&path).unwrap()));
            }
        }
        let cosmic = root.join("home/.config/cosmic");
        tree.retain(|path, contents| {
            let libcosmic = contents.is_none()
                && path.strip_prefix(&cosmic).is_ok_and(|rest| {
                    let rest = rest.to_string_lossy();
                    LIBCOSMIC.iter().any(|prefix| rest.starts_with(prefix))
                });
            let navigation_dir = root.join("home/.local/share/halcyon");
            let navigation = path == &navigation_dir.join("settings-destination")
                || path == &navigation_dir.join("settings-app-destination")
                || (contents.is_none() && path == &navigation_dir);
            !libcosmic && !navigation && !path.ends_with("settings-command.json")
        });
        tree
    }

    fn destination_independent_state(
        state: &std::path::Path,
    ) -> std::collections::BTreeMap<PathBuf, Option<Vec<u8>>> {
        if !state.exists() {
            return Default::default();
        }
        let mut tree = crate::desktop::store::tests::tree(state);
        tree.retain(|path, _| {
            path != &state.join("settings-destination")
                && path != &state.join("settings-app-destination")
        });
        tree
    }

    fn dock_key(name: &str) -> crate::desktop::ConfigKey {
        crate::desktop::ConfigKey::new("com.system76.CosmicPanel.Dock", 1, name).unwrap()
    }

    /// Opens the editor and checks that its store reads and writes only
    /// below the test root before anything else happens.
    fn open_isolated_editor(root: &std::path::Path) -> Settings {
        let (mut app, task) = Settings::init(Core::default(), Page::DesktopDock);
        settle_settings(&mut app, task);
        let store = app.desktop.store().expect("desktop store");
        assert!(store.user_path(&dock_key("anchor")).starts_with(root));
        app
    }

    /// Applied files in the fixture root, without empty locks or the
    /// private recovery records that legitimately track unapplied edits.
    fn fixture_files(root: &std::path::Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
        crate::desktop::store::tests::tree(root)
            .into_iter()
            .filter_map(|(path, bytes)| Some((path, bytes?)))
            .filter(|(path, bytes)| {
                !(bytes.is_empty() && path.extension().is_some_and(|ext| ext == "lock"))
                    && !(path.parent() == Some(root.join("state").as_path())
                        && path.file_name().is_some_and(|name| {
                            name.to_string_lossy().starts_with("settings-")
                                || name == "desktop-undo.json"
                        }))
            })
            .collect()
    }

    #[test]
    fn clock_native_controls_and_center_actions_fit_small_settings_windows() {
        if desktop_test_child(
            "clock_native_controls_and_center_actions_fit_small_settings_windows",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::native_test::Native;
        use cosmic::iced::{Event, mouse};
        fn click(app: &mut Settings, native: &mut Native, id: &str) {
            let bounds = native_reveal(app, native, id);
            assert!(
                bounds.y >= 0. && bounds.y + bounds.height <= native.size.height,
                "Control must be visible: {id} {bounds:?}"
            );
            assert!(
                bounds.x + bounds.width <= native.size.width,
                "Control must fit horizontally: {id}"
            );
            let point = bounds.center();
            for input in [
                mouse::Event::CursorMoved { position: point },
                mouse::Event::ButtonPressed(mouse::Button::Left),
                mouse::Event::ButtonReleased(mouse::Button::Left),
            ] {
                for message in native
                    .event(app.settings_view(), Event::Mouse(input), point)
                    .0
                {
                    let _ = app.update(message);
                }
            }
        }
        for size in [Size::new(820., 600.), Size::new(1024., 720.)] {
            for combined in [false, true] {
                Config::save_changes(json!({"enabled_widgets":["clock","weather"],
                    "clock":{"scale":100,"alignment":"center","center_vertically":true},
                    "glance":{"enabled":combined,"initialized":true}, "widget_sizes":{"clock":[320,140]},
                    "widget_positions":{}})).unwrap();
                let (mut app, _) = Settings::init(Core::default(), Page::Clock);
                let _ = app.update(Message::Resized(size));
                let mut native = Native::new(size);
                let _ = app.update(Message::ObjectTab(navigation::ObjectTab::Design));
                // Size is a slider now: one keyboard step up from 100%.
                {
                    use cosmic::iced::keyboard::{self, key};
                    let bounds = native_reveal(&app, &mut native, "clock-scale");
                    assert!(
                        bounds.y >= 0. && bounds.y + bounds.height <= native.size.height,
                        "Control must be visible: clock-scale {bounds:?}"
                    );
                    let point = bounds.center();
                    let _ = native.event(
                        app.settings_view(),
                        Event::Mouse(mouse::Event::CursorMoved { position: point }),
                        point,
                    );
                    let up = keyboard::Key::Named(key::Named::ArrowUp);
                    let code = key::Physical::Code(key::Code::ArrowUp);
                    // The step saves when the key comes up.
                    for event in [
                        keyboard::Event::KeyPressed {
                            key: up.clone(),
                            modified_key: up.clone(),
                            physical_key: code,
                            location: keyboard::Location::Standard,
                            modifiers: keyboard::Modifiers::empty(),
                            text: None,
                            repeat: false,
                        },
                        keyboard::Event::KeyReleased {
                            key: up.clone(),
                            modified_key: up.clone(),
                            physical_key: code,
                            location: keyboard::Location::Standard,
                            modifiers: keyboard::Modifiers::empty(),
                        },
                    ] {
                        for message in native
                            .event(app.settings_view(), Event::Keyboard(event), point)
                            .0
                        {
                            send_settings(&mut app, message);
                        }
                    }
                }
                assert_eq!(Config::load().clock.scale, 110);
                native.capture(
                    app.settings_view(),
                    &window_style::current(&app.config),
                    &format!("clock-settings-{}-{combined}", size.width),
                );
                let saved_layout = raw_preferences();
                // A combined clock moves as the Daily overview card, reached
                // from its own page. A clock on its own has the Clock stage
                // and, like every widget page, Move or resize. Move or resize
                // asks the desktop's editor first; where the desktop can't
                // open it, this page's own arranging canvas opens instead.
                let (page, widget) = if combined {
                    click(&mut app, &mut native, "clock-open-glance");
                    assert_eq!(app.page, Page::Glance);
                    click(&mut app, &mut native, "glance-arrange");
                    (Page::Glance, Widget::Glance)
                } else {
                    assert!(
                        native
                            .try_bounds(app.settings_view(), "clock-stage")
                            .is_some()
                    );
                    click(&mut app, &mut native, "clock-arrange");
                    (Page::Clock, Widget::Clock)
                };
                assert!(app.busy && app.canvas.is_none(), "{}", app.status);
                send_settings(
                    &mut app,
                    Message::ArrangeWidgetHere(widget, "no desktop".into()),
                );
                assert_eq!(app.page, page);
                assert!(
                    app.canvas_visible(),
                    "Move or resize shows the arranging canvas"
                );
                assert_eq!(
                    app.placement.selected(),
                    Some(if combined {
                        Widget::Glance
                    } else {
                        Widget::Clock
                    })
                );
                click(&mut app, &mut native, "layout-center-x");
                click(&mut app, &mut native, "layout-center-y");
                assert!(app.canvas.is_some());
                assert_eq!(
                    raw_preferences(),
                    saved_layout,
                    "alignment remains a local preview, including an already-centered no-op"
                );
                let key = if combined { "glance" } else { "clock" };
                let card = native.bounds(app.settings_view(), &format!("placement-card-{key}"));
                let desktop = native.bounds(app.settings_view(), "placement-canvas");
                assert!((card.center_x() - desktop.center_x()).abs() < 1.);
                assert!((card.center_y() - desktop.center_y()).abs() < 1.);
                native.capture(
                    app.settings_view(),
                    &window_style::current(&app.config),
                    &format!("center-controls-{}-{combined}", size.width),
                );
                if app.canvas_dirty() {
                    let id = app.canvas.as_ref().unwrap().id;
                    send_settings(&mut app, Message::Canvas(canvas::Message::Apply(id)));
                } else {
                    send_settings(&mut app, Message::Canvas(canvas::Message::Cancel));
                }
                assert!(!app.error, "{}", app.status);
                assert!(!app.placement.dirty());
            }
        }
    }

    #[test]
    fn home_native_drag_resize_keyboard_save_cancel_and_undo() {
        if desktop_test_child(
            "home_native_drag_resize_keyboard_save_cancel_and_undo",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::native_test::Native;
        use cosmic::iced::{Event, Point, keyboard, mouse};
        fn drive(app: &mut Settings, native: &mut Native, event: Event, point: Point) {
            let (messages, status) = native.event(app.settings_view(), event.clone(), point);
            for message in messages {
                let _ = app.update(message);
            }
            if let Some(message) = placement::input(event, status) {
                let _ = app.update(Message::Placement(message));
            }
        }
        fn pointer(app: &mut Settings, native: &mut Native, point: Point, press: Option<bool>) {
            let event = match press {
                Some(true) => mouse::Event::ButtonPressed(mouse::Button::Left),
                Some(false) => mouse::Event::ButtonReleased(mouse::Button::Left),
                None => mouse::Event::CursorMoved { position: point },
            };
            drive(app, native, Event::Mouse(event), point);
        }
        let mut evidence = Vec::new();
        for size in [Size::new(1024., 720.), Size::new(820., 600.)] {
            Config::save_changes(json!({"setup_dismissed":true, "enabled_widgets":["clock","weather"], "music":{"enabled":true}, "focus":{"enabled":true}, "placement":{"snap":false}, "widget_sizes":{}, "widget_positions":{"clock":[0.,0.],"weather":[0.25,0.4],"music":[0.7,0.2],"focus":[0.7,0.7]}})).unwrap();
            let before = raw_preferences();
            let (mut app, _) = Settings::init(Core::default(), Page::Overview);
            let _ = app.update(Message::Resized(size));
            send_settings(&mut app, Message::Canvas(canvas::Message::Start));
            let mut native = Native::new(size);
            let theme = window_style::current(&app.config);
            native.capture(
                app.settings_view(),
                &theme,
                &format!("home-{}x{}", size.width, size.height),
            );
            let original = native.bounds(app.settings_view(), "placement-card-weather");
            let grab = original.center();
            pointer(&mut app, &mut native, grab, None);
            pointer(&mut app, &mut native, grab, Some(true));
            assert_eq!(app.placement.selected(), Some(Widget::Weather));
            assert_eq!(app.page, Page::Overview);
            let moved = Point::new(grab.x + 24., grab.y - 18.);
            pointer(&mut app, &mut native, moved, None);
            pointer(&mut app, &mut native, moved, Some(false));
            let after_move = native.bounds(app.settings_view(), "placement-card-weather");
            assert!(
                (after_move.x - original.x - 24.).abs() < 1.,
                "pointer move {original:?} → {after_move:?}"
            );
            assert!(
                (after_move.y - original.y + 18.).abs() < 1.,
                "canvas must stay fixed while dragging: {original:?} → {after_move:?}"
            );
            let corner = Point::new(
                after_move.x + after_move.width - 4.,
                after_move.y + after_move.height - 4.,
            );
            pointer(&mut app, &mut native, corner, None);
            pointer(&mut app, &mut native, corner, Some(true));
            assert!(
                app.placement.dragging(),
                "resize grip starts a native gesture"
            );
            let bigger = Point::new(corner.x + 30., corner.y + 26.);
            pointer(&mut app, &mut native, bigger, None);
            pointer(&mut app, &mut native, bigger, Some(false));
            let resized = native.bounds(app.settings_view(), "placement-card-weather");
            assert!(
                (resized.width - after_move.width - 30.).abs() < 1.,
                "{after_move:?} → {resized:?}"
            );
            assert!((resized.height - after_move.height - 26.).abs() < 1.);
            assert_eq!(
                raw_preferences(),
                before,
                "gestures remain local until Apply"
            );
            assert!(app.canvas_dirty());
            let after_gestures = raw_preferences();
            let canvas = native.bounds(app.settings_view(), "placement-canvas");
            let cards: Vec<_> = Widget::ALL
                .into_iter()
                .filter(|widget| app.config.widget_visible(*widget))
                .filter_map(|widget| {
                    native.try_bounds(
                        app.settings_view(),
                        &format!("placement-card-{}", widget.key()),
                    )
                })
                .collect();
            let blank = (1..20)
                .flat_map(|y| (1..20).map(move |x| (x, y)))
                .map(|(x, y)| {
                    Point::new(
                        canvas.x + canvas.width * x as f32 / 20.,
                        canvas.y + canvas.height * y as f32 / 20.,
                    )
                })
                .find(|point| {
                    point.y < size.height - 160. && !cards.iter().any(|card| card.contains(*point))
                })
                .expect("the visible canvas has empty wallpaper outside every widget");
            pointer(&mut app, &mut native, blank, None);
            pointer(&mut app, &mut native, blank, Some(true));
            pointer(&mut app, &mut native, blank, Some(false));
            assert_eq!(
                app.page,
                Page::Overview,
                "empty wallpaper must not navigate away"
            );
            assert_eq!(
                app.placement.selected(),
                None,
                "empty canvas clears selection"
            );
            assert!(app.placement.dirty(), "deselecting retains draft gestures");
            assert_eq!(
                raw_preferences(),
                after_gestures,
                "deselecting does not change saved gestures"
            );
            let _ = app.update(Message::Placement(placement::Message::Select(
                "weather".into(),
            )));
            native.capture(
                app.settings_view(),
                &theme,
                &format!("home-resized-{}x{}", size.width, size.height),
            );
            let id = app.canvas.as_ref().unwrap().id;
            send_settings(&mut app, Message::Canvas(canvas::Message::Apply(id)));
            assert!(!app.error, "{}", app.status);
            assert_ne!(raw_preferences(), before);
            send_settings(&mut app, Message::Canvas(canvas::Message::Start));
            send_settings(
                &mut app,
                Message::Placement(placement::Message::Select("weather".into())),
            );
            let _ = app.update(Message::Placement(placement::Message::ResizeMode(true)));
            let old = app.placement.display_size("weather").unwrap();
            drive(
                &mut app,
                &mut native,
                Event::Keyboard(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(keyboard::key::Named::ArrowDown),
                    modified_key: keyboard::Key::Named(keyboard::key::Named::ArrowDown),
                    physical_key: keyboard::key::Physical::Code(keyboard::key::Code::ArrowDown),
                    location: keyboard::Location::Standard,
                    modifiers: keyboard::Modifiers::empty(),
                    text: None,
                    repeat: false,
                }),
                bigger,
            );
            assert_eq!(
                app.placement.display_size("weather").unwrap()[1],
                old[1] + 8.
            );
            let desired = app.placement.display_size("weather").unwrap();
            let _ = app.update(Message::Page(Page::Weather));
            let _ = app.update(Message::Page(Page::WidgetLayout));
            assert_eq!(app.placement.display_size("weather"), Some(desired));
            let _ = app.update(Message::Page(Page::Overview));
            let save = native.bounds(app.settings_view(), "canvas-apply").center();
            assert!(save.y < size.height, "Save remains visible");
            pointer(&mut app, &mut native, save, None);
            pointer(&mut app, &mut native, save, Some(true));
            pointer(&mut app, &mut native, save, Some(false));
            assert_eq!(Config::load().widget_sizes["weather"], desired);
            assert!(!app.placement.dirty());
            Config::save_changes(json!({"theme":"amber"})).unwrap();
            let _ = app.update(Message::UndoPreferences);
            assert_eq!(Config::load().widget_sizes["weather"], old);
            assert_eq!(Config::load().theme, "amber");
            send_settings(&mut app, Message::Canvas(canvas::Message::Start));
            let _ = app.update(Message::Placement(placement::Message::Select(
                "music".into(),
            )));
            let _ = app.update(Message::Placement(placement::Message::Resize([0, 1], true)));
            assert!(app.canvas_dirty());
            send_settings(&mut app, Message::Canvas(canvas::Message::Cancel));
            assert_eq!(Config::load().widget_sizes["weather"], old);
            assert!(!app.placement.dirty());
            evidence.push(json!({"window":[size.width,size.height],"move_pixels":[after_move.x-original.x,after_move.y-original.y],"resize_pixels":[resized.width-after_move.width,resized.height-after_move.height],"saved_dimensions":desired,"saved_then_undone":true,"cancelled_tool_resize":true}));
        }
        if let Some(dir) = std::env::var_os("DESKTOP_CARDS_LAYOUT_EVIDENCE") {
            std::fs::write(
                PathBuf::from(dir).join("home-interaction.json"),
                serde_json::to_vec_pretty(&evidence).unwrap(),
            )
            .unwrap();
        }
    }

    #[test]
    fn search_opens_owned_controls_without_editing_a_hidden_layout() {
        if desktop_test_child(
            "search_opens_owned_controls_without_editing_a_hidden_layout",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let root = isolated_root();
        let before = live_tree(&root);
        let preferences = raw_preferences();
        let (mut app, _) = Settings::init(Core::default(), Page::WidgetLayout);
        assert!(!app.placement_active());
        send_settings(&mut app, Message::Canvas(canvas::Message::Start));
        assert!(app.placement_active());
        let _ = app.update(Message::SearchSettings("gpu".into()));
        assert!(!app.placement_active());
        let _ = app.update(Message::Placement(placement::Message::Snap(false)));
        assert!(
            !app.placement.dirty(),
            "hidden layout ignores keyboard/edit actions"
        );
        let _ = app.update(Message::SearchFirst);
        assert_eq!(app.page, Page::Devbox);
        assert_eq!(app.search_selected.unwrap().anchor(), "devbox-gpu");
        assert!(app.search_query.is_empty());
        for (query, page, anchor) in [
            ("weather update", Page::Weather, "settings-advanced"),
            // Window corners, outline and shadows now live on Windows.
            ("window corners", Page::DesktopWindows, "window-corners"),
            (
                "desktop effects",
                Page::DesktopWindows,
                "appearance-effects",
            ),
            ("dock timing", Page::DesktopDock, "dock-timing"),
        ] {
            let _ = app.update(Message::SearchSettings(query.into()));
            let _ = app.update(Message::SearchFirst);
            assert_eq!(app.page, page);
            assert_eq!(app.search_selected.unwrap().anchor(), anchor);
            assert!(app.advanced_open(page));
        }
        assert!(app.system_appearance.effects);
        assert!(app.desktop.advanced);
        assert!(app.pending_pages().is_empty());
        assert_eq!(raw_preferences(), preferences);
        assert_eq!(live_tree(&root), before);
    }

    #[test]
    fn menu_back_keeps_drafts_and_clears_search_before_leaving() {
        if desktop_test_child(
            "menu_back_keeps_drafts_and_clears_search_before_leaving",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let root = isolated_root();
        let live = live_tree(&root);
        let preferences = raw_preferences();
        let (mut app, _) = Settings::init(Core::default(), Page::WidgetLayout);
        send_settings(&mut app, Message::Canvas(canvas::Message::Start));
        let _ = app.update(Message::Placement(placement::Message::Snap(false)));
        assert!(app.placement.dirty());
        let _ = app.update(Message::SearchSettings("gpu".into()));
        let _ = app.update(Message::Back);
        assert!(app.search_query.is_empty());
        assert_eq!(
            app.page,
            Page::Overview,
            "legacy layout links open Home; first Back dismisses search"
        );
        let _ = app.update(Message::Back);
        assert_eq!(
            app.page,
            Page::Overview,
            "the Desktop root has nothing behind it"
        );
        assert!(app.placement.dirty(), "navigation never cancels the layout");
        let _ = app.update(Message::Page(Page::Weather));
        let _ = app.update(Message::Back);
        assert_eq!(app.page, Page::Overview);
        // Back is history; the breadcrumb names the parent.
        let _ = app.update(Message::Page(Page::DesktopWindowRules));
        assert_eq!(app.page.parent(), Some(Page::DesktopWindows));
        let _ = app.update(Message::Back);
        assert_eq!(app.page, Page::Overview);
        assert!(app.canvas_dirty());
        assert_eq!(
            raw_preferences(),
            preferences,
            "navigation preserves local edits without committing"
        );
        assert!(Config::load().placement.snap);
        send_settings(&mut app, Message::Page(Page::Overview));
        let id = app.canvas.as_ref().unwrap().id;
        send_settings(&mut app, Message::Canvas(canvas::Message::Apply(id)));
        assert!(!app.error, "{}", app.status);
        assert!(!Config::load().placement.snap);
        assert_eq!(live_tree(&root), live);
    }

    #[test]
    fn menu_preset_shortcut_preserves_exclusions_and_recovered_review() {
        if desktop_test_child(
            "menu_preset_shortcut_preserves_exclusions_and_recovered_review",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::profiles::Domain;
        use profiles::{Message as Edit, Selection};
        let root = isolated_root();
        let applied = fixture_files(&root.join("cosmic-root"));
        let preferences = raw_preferences();
        let (mut app, _) = Settings::init(Core::default(), Page::Overview);
        send_settings(&mut app, Message::TryPreset("glass"));
        assert_eq!(app.page, Page::DesktopProfiles);
        send_settings(
            &mut app,
            Message::Profiles(Edit::Include(Domain::Dock, false)),
        );
        assert!(!app.profiles.included(Domain::Dock));
        send_settings(&mut app, Message::Page(Page::Overview));
        assert_eq!(app.profiles.selection(), &Selection::Current);
        assert_eq!(
            app.kept_previews().len(),
            1,
            "a changed review stays listed"
        );
        send_settings(&mut app, Message::TryPreset("glass"));
        assert!(
            !app.profiles.included(Domain::Dock),
            "returning restores the kept review"
        );
        send_settings(&mut app, Message::Profiles(Edit::Discard));
        assert!(app.kept_previews().is_empty());
        send_settings(&mut app, Message::TryPreset("glass"));
        assert!(
            app.profiles.included(Domain::Dock),
            "a new chooser starts with its declared categories"
        );
        assert_eq!(raw_preferences(), preferences);
        assert_eq!(fixture_files(&root.join("cosmic-root")), applied);
        app.on_app_exit();
        drop(app);
        let (reopened, _) = Settings::init(Core::default(), Page::DesktopProfiles);
        assert_eq!(reopened.profiles.selection(), &Selection::Current);
        assert!(reopened.recovery_sheet.rows.is_empty());
        assert_eq!(raw_preferences(), preferences);
    }

    #[test]
    fn menu_bar_shortcuts_select_the_hit_bar_without_losing_either_draft() {
        if desktop_test_child(
            "menu_bar_shortcuts_select_the_hit_bar_without_losing_either_draft",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::panels::{Anchor, PanelKind};
        let root = isolated_root();
        let applied = fixture_files(&root.join("cosmic-root"));
        let (mut app, _) = Settings::init(Core::default(), Page::Overview);
        for (kind, anchor) in [
            (PanelKind::Dock, Anchor::Left),
            (PanelKind::Panel, Anchor::Right),
        ] {
            let _ = app.update(Message::OpenBar(kind));
            // Each bar has its own page.
            let page = match kind {
                PanelKind::Dock => Page::DesktopDock,
                PanelKind::Panel => Page::DesktopPanel,
            };
            assert_eq!(app.page, page);
            assert_eq!(app.desktop.current().unwrap().kind(), kind);
            let _ = app.update(Message::DesktopEditor(desktop::Message::Anchor(anchor)));
            let _ = app.update(Message::Page(Page::Overview));
        }
        let _ = app.update(Message::OpenBar(PanelKind::Dock));
        assert_eq!(
            app.desktop.current().unwrap().anchor().known(),
            Some(&Anchor::Left)
        );
        assert_eq!(
            app.desktop
                .draft(PanelKind::Panel)
                .unwrap()
                .anchor()
                .known(),
            Some(&Anchor::Right)
        );
        let _ = app.update(Message::Page(Page::Overview));
        assert_ne!(fixture_files(&root.join("cosmic-root")), applied);
    }

    #[test]
    fn menu_shortcuts_keep_undo_for_the_autosave_they_flush() {
        if desktop_test_child(
            "menu_shortcuts_keep_undo_for_the_autosave_they_flush",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let root = isolated_root();
        std::fs::create_dir_all(root.join("cosmic-root/config/cosmic")).unwrap();
        let applied = fixture_files(&root.join("cosmic-root/config/cosmic"));
        let (mut app, _) = Settings::init(Core::default(), Page::Appearance);
        for shortcut in [
            Message::Back,
            Message::TryPreset("glass"),
            Message::OpenBar(crate::desktop::panels::PanelKind::Panel),
        ] {
            let _ = app.update(Message::Page(Page::Appearance));
            let original = app.config.appearance.opacity;
            let _ = app.update(Message::AppearanceValue(AppearanceControl::Opacity, 70));
            assert!(app.save_at.is_none());
            let _ = app.update(shortcut);
            assert_eq!(Config::load().appearance.opacity, 70);
            assert!(
                app.last_desktop_change.is_some(),
                "shortcut flush must be undoable"
            );
            let _ = app.update(Message::UndoPreferences);
            assert_eq!(Config::load().appearance.opacity, original);
            assert_eq!(raw_preferences()["future_field"], 42);
        }
        assert_eq!(
            fixture_files(&root.join("cosmic-root/config/cosmic")),
            applied
        );
    }

    #[test]
    fn menu_home_switch_has_a_clickable_undo_at_both_window_sizes() {
        if desktop_test_child(
            "menu_home_switch_has_a_clickable_undo_at_both_window_sizes",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use cosmic::iced::advanced::{clipboard, renderer::Headless, widget::Operation};
        use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
        use cosmic::iced::{Event, Rectangle, mouse};
        struct UndoTarget(Option<Rectangle>);
        impl Operation for UndoTarget {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }
            fn focusable(
                &mut self,
                id: Option<&cosmic::widget::Id>,
                bounds: Rectangle,
                _: &mut dyn cosmic::iced::advanced::widget::operation::Focusable,
            ) {
                if id == Some(&cosmic::widget::Id::new("settings-undo")) {
                    self.0 = Some(bounds);
                }
            }
        }
        let _root = isolated_root();
        let mut renderer =
            cosmic::iced::futures::executor::block_on(<cosmic::Renderer as Headless>::new(
                cosmic::font::default(),
                cosmic::iced::Pixels(14.),
                Some("tiny-skia"),
            ))
            .expect("headless renderer");
        let (mut app, _) = Settings::init(Core::default(), Page::Overview);
        for size in [Size::new(1024., 720.), Size::new(820., 600.)] {
            let original = app.config.data_visible(Widget::Clock);
            let _ = app.update(Message::Resized(size));
            let _ = app.update(Message::Widget(Widget::Clock, !original));
            assert_eq!(Config::load().data_visible(Widget::Clock), !original);
            let mut ui =
                UserInterface::build(app.settings_view(), size, Cache::default(), &mut renderer);
            let mut target = UndoTarget(None);
            ui.operate(&renderer, &mut target);
            let bounds = target.0.expect("Home exposes the switch's Undo action");
            assert!(
                bounds.x >= 0.
                    && bounds.y >= 0.
                    && bounds.x + bounds.width <= size.width
                    && bounds.y + bounds.height <= size.height
            );
            let point = bounds.center();
            let mut messages = Vec::new();
            ui.update(
                &[
                    Event::Mouse(mouse::Event::CursorMoved { position: point }),
                    Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                    Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
                ],
                mouse::Cursor::Available(point),
                &mut renderer,
                &mut clipboard::Null,
                &mut messages,
            );
            drop(ui);
            assert_eq!(messages.len(), 1);
            assert!(matches!(messages[0], Message::UndoDesktopShown(Some(_))));
            let _ = app.update(messages.pop().unwrap());
            assert_eq!(app.page, Page::Overview);
            assert_eq!(Config::load().data_visible(Widget::Clock), original);
            assert_eq!(raw_preferences()["future_field"], 42);
        }
    }

    #[test]
    fn menu_keyboard_focus_is_visible_and_enter_opens_the_focused_editor() {
        if desktop_test_child(
            "menu_keyboard_focus_is_visible_and_enter_opens_the_focused_editor",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use cosmic::iced::advanced::{
            clipboard,
            renderer::{Headless, Style},
            widget::{
                Operation,
                operation::{Focusable, Outcome, focusable},
            },
        };
        use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
        use cosmic::iced::{Event, Point, Rectangle, keyboard, mouse};

        #[derive(Default)]
        struct Focused {
            target: Option<(cosmic::widget::Id, Rectangle, Option<Rectangle>)>,
            offset: cosmic::iced::Vector,
            clip: Option<Rectangle>,
            pending_scroll: Option<(Rectangle, cosmic::iced::Vector)>,
        }
        impl Operation for Focused {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                let previous = (self.offset, self.clip);
                if let Some((viewport, translation)) = self.pending_scroll.take() {
                    self.clip = Some(viewport - self.offset);
                    self.offset += translation;
                }
                operate(self);
                (self.offset, self.clip) = previous;
            }
            fn scrollable(
                &mut self,
                _: Option<&cosmic::widget::Id>,
                viewport: Rectangle,
                _: Rectangle,
                translation: cosmic::iced::Vector,
                _: &mut dyn cosmic::iced::advanced::widget::operation::Scrollable,
            ) {
                self.pending_scroll = Some((viewport, translation));
            }
            fn focusable(
                &mut self,
                id: Option<&cosmic::widget::Id>,
                bounds: Rectangle,
                state: &mut dyn Focusable,
            ) {
                if state.is_focused() {
                    self.target = id.cloned().map(|id| (id, bounds - self.offset, self.clip));
                }
            }
        }
        let root = isolated_root();
        let applied = fixture_files(&root.join("cosmic-root"));
        let preferences = raw_preferences();
        let mut renderer =
            cosmic::iced::futures::executor::block_on(<cosmic::Renderer as Headless>::new(
                cosmic::font::default(),
                cosmic::iced::Pixels(14.),
                Some("tiny-skia"),
            ))
            .expect("headless renderer");
        let enter = Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::Enter),
            modified_key: keyboard::Key::Named(keyboard::key::Named::Enter),
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Enter),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
            text: None,
            repeat: false,
        });
        // A real pointer away from the content must not supply the missing cue.
        let away = mouse::Cursor::Available(Point::new(2., 2.));
        let mut failures = Vec::new();
        let mut evidence = Vec::new();
        for size in [Size::new(1024., 720.), Size::new(820., 600.)] {
            let pixels = Size::new(size.width as u32, size.height as u32);
            for (name, page, expected) in [
                ("gallery-hidden", Page::Widgets, Message::Page(Page::Glance)),
                ("gallery-shown", Page::Widgets, Message::Page(Page::Clock)),
                (
                    "home-editor",
                    Page::Overview,
                    Message::Canvas(canvas::Message::Start),
                ),
            ] {
                let (mut app, _) = Settings::init(Core::default(), page);
                let _ = app.update(Message::Resized(size));
                let theme = window_style::current(&app.config);
                let background = theme.cosmic().background(theme.transparent).base.into();
                let mut ui = UserInterface::build(
                    app.settings_view(),
                    size,
                    Cache::default(),
                    &mut renderer,
                );
                // Execute the production Tab task, including its ordered reveal.
                // Probe Enter's actual widget message to identify each target,
                // without applying any unrelated action along the way.
                let mut activated = None;
                for _ in 0..100 {
                    cosmic::iced::futures::executor::block_on(async {
                        use cosmic::iced::futures::StreamExt;
                        let mut stream = cosmic::iced::runtime::task::into_stream(
                            navigation::keyboard_focus(false),
                        )
                        .expect("Tab emits focus and reveal operations");
                        while let Some(action) = stream.next().await {
                            if let cosmic::iced::runtime::Action::Widget(mut operation) = action {
                                loop {
                                    ui.operate(&renderer, operation.as_mut());
                                    match operation.finish() {
                                        Outcome::Chain(next) => operation = next,
                                        _ => break,
                                    }
                                }
                            }
                        }
                    });
                    let mut messages = Vec::new();
                    ui.update(
                        &[enter.clone()],
                        away,
                        &mut renderer,
                        &mut clipboard::Null,
                        &mut messages,
                    );
                    if messages.len() == 1
                        && match (&messages[0], &expected) {
                            (Message::Page(actual), Message::Page(expected)) => actual == expected,
                            (
                                Message::Canvas(canvas::Message::Start),
                                Message::Canvas(canvas::Message::Start),
                            ) => true,
                            (
                                Message::Placement(placement::Message::Select(actual)),
                                Message::Placement(placement::Message::Select(expected)),
                            ) => actual == expected,
                            (Message::OpenBar(actual), Message::OpenBar(expected)) => {
                                actual == expected
                            }
                            _ => false,
                        }
                    {
                        let mut focused = Focused::default();
                        ui.operate(&renderer, &mut focused);
                        let (id, bounds, viewport) = focused.target.expect("focused button");
                        // Desktop sidebar links can share the same destination.
                        if bounds.x >= app.sidebar_width() {
                            activated = Some((messages.pop().unwrap(), id, bounds, viewport));
                            break;
                        }
                    }
                }
                let (message, id, bounds, viewport) = activated
                    .unwrap_or_else(|| panic!("{name} at {size:?}: editor reachable by keyboard"));
                assert!(
                    bounds.x >= 0.
                        && bounds.y >= 0.
                        && bounds.x + bounds.width <= size.width
                        && bounds.y + bounds.height <= size.height,
                    "{name} {size:?}: {bounds:?}"
                );
                if let Some(viewport) = viewport {
                    assert!(
                        bounds.y >= viewport.y - 0.5
                            && bounds.y + bounds.height <= viewport.y + viewport.height + 0.5,
                        "{name} {size:?}: Tab must reveal {bounds:?} in {viewport:?}"
                    );
                }
                for (state, cursor, event) in [
                    ("active", away, Event::Mouse(mouse::Event::CursorLeft)),
                    (
                        "hovered",
                        mouse::Cursor::Available(bounds.center()),
                        Event::Mouse(mouse::Event::CursorLeft),
                    ),
                    (
                        "pressed",
                        mouse::Cursor::Available(bounds.center()),
                        enter.clone(),
                    ),
                ] {
                    ui.update(
                        &[event],
                        cursor,
                        &mut renderer,
                        &mut clipboard::Null,
                        &mut Vec::new(),
                    );
                    // Settle the real tooltip overlay before comparing frames.
                    ui.operate(&renderer, &mut Focused::default());
                    ui.draw(&mut renderer, &theme, &Style::default(), cursor);
                    let focused = renderer.screenshot(pixels, 1., background);
                    ui.operate(&renderer, &mut focusable::unfocus());
                    ui.draw(&mut renderer, &theme, &Style::default(), cursor);
                    let unfocused = renderer.screenshot(pixels, 1., background);
                    ui.operate(&renderer, &mut focusable::focus(id.clone()));
                    if state == "active" {
                        if let Some(dir) = std::env::var_os("DESKTOP_CARDS_FOCUS_EVIDENCE") {
                            let dir = PathBuf::from(dir);
                            std::fs::create_dir_all(&dir).unwrap();
                            for (suffix, pixels) in
                                [("focused", &focused), ("unfocused", &unfocused)]
                            {
                                image::save_buffer(
                                    dir.join(format!(
                                        "{name}-{}x{}-{suffix}.png",
                                        size.width, size.height
                                    )),
                                    pixels,
                                    size.width as u32,
                                    size.height as u32,
                                    image::ColorType::Rgba8,
                                )
                                .unwrap();
                            }
                        }
                    }
                    let changed = focused
                        .chunks_exact(4)
                        .zip(unfocused.chunks_exact(4))
                        .enumerate()
                        .filter(|(index, (a, b))| {
                            let x = (index % pixels.width as usize) as f32;
                            let y = (index / pixels.width as usize) as f32;
                            // Count visible changes along this button's edge,
                            // not text, another control or a tooltip elsewhere.
                            x >= bounds.x - 5.
                                && x <= bounds.x + bounds.width + 5.
                                && y >= bounds.y - 5.
                                && y <= bounds.y + bounds.height + 5.
                                && (x < bounds.x + 6.
                                    || x > bounds.x + bounds.width - 6.
                                    || y < bounds.y + 6.
                                    || y > bounds.y + bounds.height - 6.)
                                && a.iter().zip(b.iter()).any(|(a, b)| a.abs_diff(*b) > 24)
                        })
                        .count();
                    evidence.push(json!({
                        "control": name, "size": [size.width, size.height], "state": state,
                        "bounds": [bounds.x, bounds.y, bounds.width, bounds.height],
                        "changed_pixels": changed,
                    }));
                    if changed <= 50 {
                        failures.push(format!(
                            "{name} {size:?} {state}: focus must visibly change the rendered button ({changed} pixels)"
                        ));
                    }
                }
                drop(ui);
                let _ = app.update(message);
                match expected {
                    Message::Placement(placement::Message::Select(ref key)) => {
                        assert_eq!(app.page, Page::Overview);
                        assert_eq!(
                            app.placement.selected().map(Widget::key),
                            Some(key.as_str())
                        );
                    }
                    Message::Canvas(canvas::Message::Start) => {
                        assert_eq!(app.page, Page::Overview);
                        assert!(app.canvas.is_some());
                    }
                    Message::Page(page) => assert_eq!(app.page, page),
                    Message::OpenBar(kind) => {
                        assert_eq!(app.page, Page::DesktopDock);
                        assert_eq!(app.desktop.selected, kind);
                    }
                    _ => unreachable!(),
                }
            }
        }
        assert_eq!(raw_preferences(), preferences);
        assert_eq!(fixture_files(&root.join("cosmic-root")), applied);
        if let Some(dir) = std::env::var_os("DESKTOP_CARDS_FOCUS_EVIDENCE") {
            std::fs::write(
                PathBuf::from(dir).join("results.json"),
                serde_json::to_vec_pretty(&evidence).unwrap(),
            )
            .unwrap();
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    #[test]
    fn profile_changes_wait_for_overlapping_drafts_and_keep_every_other_draft() {
        if desktop_test_child(
            "profile_changes_wait_for_overlapping_drafts_and_keep_every_other_draft",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use profiles::{Message as Look, Selection};
        let root = isolated_root();
        let live = live_tree(&root);
        let (mut app, _) = Settings::init(Core::default(), Page::Appearance);
        let _ = app.update(Message::AppearanceValue(AppearanceControl::Opacity, 95));
        let generation = app.edit_generation;
        let _ = app.update(Message::SaveAppearance);
        let _ = app.update(Message::Page(Page::DesktopDock));
        let _ = app.update(Message::DesktopEditor(desktop::Message::Anchor(
            crate::desktop::panels::Anchor::Left,
        )));
        assert!(!app.desktop.dirty());
        let _ = app.update(Message::Page(Page::DesktopProfiles));
        let _ = app.update(Message::Profiles(Look::Select(Selection::Preset("focus"))));
        let _ = app.update(Message::Profiles(Look::Include(
            crate::desktop::profiles::Domain::Dock,
            false,
        )));
        assert!(app.profile_waits().is_empty());
        let _ = app.update(Message::Profiles(Look::Apply));
        assert!(app.profiles.can_undo(), "{:?}", app.profiles.notice);
        assert_eq!(
            Config::load().appearance.opacity,
            crate::desktop_theme::Family::Bare.geometry().0
        );
        let _ = app.update(Message::CommitEdits(generation));
        assert_eq!(
            Config::load().appearance.opacity,
            crate::desktop_theme::Family::Bare.geometry().0
        );
        let _ = app.update(Message::Page(Page::Weather));
        let _ = app.update(Message::UndoDesktop);
        assert!(!app.error, "{}", app.status);
        assert_eq!(Config::load().appearance.opacity, 95);
        assert_eq!(live_tree(&root), live);
    }

    #[test]
    fn profile_changes_ignore_other_pages_errors_but_not_a_failed_autosave() {
        if desktop_test_child(
            "profile_changes_ignore_other_pages_errors_but_not_a_failed_autosave",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::profiles::Domain;
        use profiles::{Message as Look, Selection};
        let root = isolated_root();
        let fixture = root.join("cosmic-root");
        let live = live_tree(&root);
        let (mut app, _) = Settings::init(Core::default(), Page::Projects);
        // A folder that isn't there leaves its error showing.
        let _ = app.update(Message::FolderInput(
            root.join("missing").display().to_string(),
        ));
        let _ = app.update(Message::AddFolder);
        assert!(app.error);
        let _ = app.update(Message::Page(Page::DesktopProfiles));
        assert!(app.error, "the Projects error is still showing");
        let _ = app.update(Message::Profiles(Look::Select(Selection::Preset(
            "evening",
        ))));
        let _ = app.update(Message::Profiles(Look::Apply));
        assert!(app.profiles.can_undo(), "{:?}", app.profiles.notice);
        assert_eq!(Config::load().theme, "lavender");
        // Nor does a failed service query hold back Undo.
        let _ = app.update(Message::Service(Err("Service status unavailable".into())));
        assert!(app.error);
        let _ = app.update(Message::Profiles(Look::Undo));
        assert!(
            !matches!(app.profiles.notice, Some(desktop::Notice::Error(_))),
            "{:?}",
            app.profiles.notice
        );
        assert_eq!(Config::load().theme, "teal");
        // A pending card edit that can't be saved stops the profile, and
        // nothing is written for it.
        let _ = app.update(Message::Profiles(Look::Select(Selection::Current)));
        let _ = app.update(Message::Profiles(Look::Select(Selection::Preset(
            "evening",
        ))));
        let _ = app.update(Message::Profiles(Look::Include(Domain::WidgetStyle, false)));
        assert!(!app.profiles.apply_domains().is_empty());
        let _ = app.update(Message::AppearanceValue(AppearanceControl::Opacity, 90));
        std::fs::write(Config::path().unwrap(), "{").unwrap();
        let files = fixture_files(&fixture);
        let _ = app.update(Message::Profiles(Look::Apply));
        assert!(app.error);
        assert!(
            matches!(app.profiles.notice, Some(desktop::Notice::Error(_))),
            "{:?}",
            app.profiles.notice
        );
        assert_eq!(fixture_files(&fixture), files);
        assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), b"{");
        assert_eq!(live_tree(&root), live, "the fake live desktop is untouched");
    }

    #[test]
    fn a_held_back_profile_undo_names_the_page_whatever_is_selected() {
        if desktop_test_child(
            "a_held_back_profile_undo_names_the_page_whatever_is_selected",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use profiles::{Message as Look, Selection};
        let (mut app, _) = Settings::init(Core::default(), Page::DesktopProfiles);
        let _ = app.update(Message::Profiles(Look::Select(Selection::Preset(
            "evening",
        ))));
        let _ = app.update(Message::Profiles(Look::Apply));
        let _ = app.update(Message::Page(Page::DesktopDock));
        let _ = app.update(Message::DesktopEditor(desktop::Message::Anchor(
            crate::desktop::panels::Anchor::Left,
        )));
        assert!(!app.desktop.dirty());
        assert_eq!(app.last_desktop_change.as_ref().unwrap().1, "Dock position");
        let _ = app.update(Message::Page(Page::DesktopProfiles));
        let _ = app.update(Message::Profiles(Look::Select(Selection::Preset("focus"))));
        assert!(app.profile_waits().is_empty());
        // An open review owns Undo; closing it returns Undo to the desktop.
        let _ = app.update(Message::UndoDesktop);
        assert!(app.last_desktop_change.is_some(), "nothing was undone");
        let _ = app.update(Message::Profiles(Look::Discard));
        let _ = app.update(Message::UndoDesktop);
        assert!(!app.error, "{}", app.status);
        assert_eq!(Config::load().theme, "lavender");
        let _ = app.update(Message::UndoDesktop);
        assert!(!app.error, "{}", app.status);
        assert_eq!(Config::load().theme, "teal");
    }

    #[test]
    fn profile_capture_commands_write_only_inside_the_fixture() {
        if desktop_test_child(
            "profile_capture_commands_write_only_inside_the_fixture",
            DesktopEnv {
                app_config: true,
                capture: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let root = isolated_root();
        let fixture = root.join("cosmic-root");
        let live = live_tree(&root);
        let (mut app, _) = Settings::init(Core::default(), Page::Desktop);
        send_command(
            &mut app,
            json!({"page":"desktop-profiles","profiles":[{"select":"evening"},{"include":["dock",false]},"apply"]}),
        );
        assert_eq!(app.page, Page::DesktopProfiles);
        assert!(app.profiles.can_undo(), "{:?}", app.profiles.notice);
        assert_eq!(app.config.theme, "lavender");
        assert!(
            app.profiles.library().unwrap().is_empty(),
            "applying stores no profile"
        );
        // Imports read only files inside the fixture root.
        let record = crate::desktop::profiles::export(
            &crate::desktop::profiles::preset("workbench")
                .unwrap()
                .profile,
        )
        .unwrap()
        .bytes;
        std::fs::write(root.join("escape.json"), &record).unwrap();
        std::fs::write(fixture.join("inside.json"), &record).unwrap();
        send_command(&mut app, json!({"profiles":[{"import":"../escape.json"}]}));
        assert!(app.profiles.library().unwrap().is_empty());
        send_command(&mut app, json!({"profiles":[{"import":"inside.json"}]}));
        assert_eq!(app.profiles.library().unwrap().len(), 1);
        assert!(matches!(
            app.profiles.selection(),
            profiles::Selection::Saved(_)
        ));
        assert_eq!(app.config.theme, "lavender", "importing applies nothing");
        send_command(&mut app, json!({"profiles":["undo"]}));
        assert_eq!(app.config.theme, "teal");
        assert_eq!(live_tree(&root), live, "the fake live desktop is untouched");
    }

    fn send_command(app: &mut Settings, command: serde_json::Value) {
        std::fs::write(
            settings_command_path().unwrap(),
            serde_json::to_vec(&command).unwrap(),
        )
        .unwrap();
        send_settings(app, Message::Tick);
    }

    #[test]
    fn dock_panel_drafts_survive_navigation_and_apply_only_to_the_fixture() {
        if desktop_test_child(
            "dock_panel_drafts_survive_navigation_and_apply_only_to_the_fixture",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::panels::{Anchor, PanelKind};
        assert_eq!(Page::parse("desktop"), Page::Overview);
        assert_eq!(Page::parse("desktop-dock"), Page::DesktopDock);
        let root = isolated_root();
        let live = live_tree(&root);
        let fixture = root.join("cosmic-root");
        let anchor = fixture.join("config/cosmic/com.system76.CosmicPanel.Dock/v1/anchor");
        crate::test_env::native_worker(&fixture, true);
        let (mut app, initial) = Settings::init(Core::default(), Page::DesktopDock);
        settle_settings(&mut app, initial);
        assert!(app.native_worker_needed());
        assert!(!anchor.exists());
        send_settings(
            &mut app,
            Message::DesktopEditor(desktop::Message::Opacity(73)),
        );
        assert!(
            app.desktop.dirty(),
            "an in-flight slider has no completed value"
        );
        send_settings(&mut app, Message::DesktopEditor(desktop::Message::Apply));
        assert!(!app.desktop.dirty());
        send_settings(
            &mut app,
            Message::DesktopEditor(desktop::Message::Anchor(Anchor::Left)),
        );
        assert_eq!(std::fs::read_to_string(&anchor).unwrap(), "Left");
        send_settings(&mut app, Message::Page(Page::Glance));
        send_settings(&mut app, Message::Page(Page::DesktopDock));
        for kind in PanelKind::ALL {
            send_settings(
                &mut app,
                Message::DesktopEditor(desktop::Message::Select(kind)),
            );
            send_settings(
                &mut app,
                Message::DesktopEditor(desktop::Message::Advanced(true)),
            );
            let mut tree = Tree::new(app.settings_view().as_widget());
            tree.diff(app.settings_view().as_widget_mut());
        }
        drop(app);
        let (mut app, initial) = Settings::init(Core::default(), Page::Weather);
        settle_settings(&mut app, initial);
        send_settings(&mut app, Message::UndoDesktop);
        assert!(!app.error, "{}", app.status);
        assert!(!anchor.exists());
        assert_eq!(live_tree(&root), live);
    }

    #[test]
    fn dock_panel_preview_without_fixture_reads_isolated_live_tree_but_cannot_apply() {
        if desktop_test_child(
            "dock_panel_preview_without_fixture_reads_isolated_live_tree_but_cannot_apply",
            DesktopEnv {
                app_config: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::panels::{Anchor, PanelSize, Setting};
        let root = isolated_root();
        let live = live_tree(&root);
        let mut app = open_isolated_editor(&root);
        assert!(app.desktop.opened());
        assert!(!app.desktop.writable());
        // Both layers of the fake live tree resolve.
        let dock = app.desktop.current().expect("the seeded Dock resolves");
        assert_eq!(dock.anchor(), Setting::Known(Anchor::Right));
        assert_eq!(dock.size(), Setting::Known(PanelSize::L));
        send_settings(
            &mut app,
            Message::DesktopEditor(desktop::Message::Opacity(37)),
        );
        assert!(!app.desktop.can_apply());
        send_settings(&mut app, Message::DesktopEditor(desktop::Message::Apply));
        assert!(app.desktop.dirty(), "a refused Apply keeps the draft");
        assert!(matches!(
            &app.desktop.notice,
            Some(desktop::Notice::Error(text)) if text.starts_with("Preview mode")
        ));
        send_settings(&mut app, Message::DesktopEditor(desktop::Message::Recover));
        send_settings(
            &mut app,
            Message::DesktopEditor(desktop::Message::KeepRecovery),
        );
        let mut tree = Tree::new(app.settings_view().as_widget());
        tree.diff(app.settings_view().as_widget_mut());
        assert!(!app.native_busy && app.native_deferred.is_empty());
        // Byte-identical, and no lock or journal appeared.
        assert_eq!(live_tree(&root), live);
        assert!(!root.join("home/.local/share/cosmic-desktop-cards").exists());
    }

    /// Builds and lays out the real settings view after each message, the way
    /// the runtime does. libcosmic keys widget state by custom id, so named
    /// applet controls must survive rows changing shape during drags and moves.
    #[test]
    fn applet_rows_lay_out_through_drags_and_keyboard_moves() {
        if desktop_test_child(
            "applet_rows_lay_out_through_drags_and_keyboard_moves",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::panels::{Region, Slot};
        use cosmic::iced::advanced::renderer::Headless;
        use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
        use desktop::Message as Edit;
        let root = isolated_root();
        let wings = root.join("cosmic-root/config/cosmic/com.system76.CosmicPanel.Dock/v1");
        std::fs::create_dir_all(&wings).unwrap();
        std::fs::write(
            wings.join("plugins_wings"),
            r#"Some((["s", "t"], ["s", "u"]))"#,
        )
        .unwrap();
        // Installed applets: known rows carry no "Not installed" pill, so a
        // drag adds one in front of their controls.
        let applications = root.join("cosmic-root/applications");
        std::fs::create_dir_all(&applications).unwrap();
        for id in ["s", "t", "u"] {
            std::fs::write(
                applications.join(format!("{id}.desktop")),
                format!("[Desktop Entry]\nName=Applet {id}\nX-CosmicApplet=true\n"),
            )
            .unwrap();
        }
        let mut app = open_isolated_editor(&root);
        assert!(app.desktop.catalog.known("s"));
        let mut renderer =
            cosmic::iced::futures::executor::block_on(<cosmic::Renderer as Headless>::new(
                cosmic::font::default(),
                cosmic::iced::Pixels(14.),
                Some("tiny-skia"),
            ))
            .expect("headless renderer");
        let size = Size::new(820., 600.);
        let ui = UserInterface::build(app.settings_view(), size, Cache::default(), &mut renderer);
        let mut cache = ui.into_cache();
        let slot = |region, index| Slot { region, index };
        for message in [
            Edit::DragStart(slot(Region::Start, 1)),
            Edit::DragOver(slot(Region::End, 0)),
            Edit::DragOver(slot(Region::Center, 0)),
            Edit::DragCancel,
            Edit::Step(slot(Region::End, 0), -1),
            Edit::Step(slot(Region::Center, 1), -1),
            Edit::DragStart(slot(Region::Start, 0)),
            Edit::DragOver(slot(Region::End, 1)),
            Edit::Drop,
            Edit::Remove(slot(Region::End, 0)),
            Edit::Picker(Some(Region::Center)),
        ] {
            let _ = app.update(Message::DesktopEditor(message));
            cache =
                UserInterface::build(app.settings_view(), size, cache, &mut renderer).into_cache();
        }
        // The pinned header changes the page structure around the named
        // scrollable; switching pages and bars must lay out too.
        for message in [
            Message::Page(Page::Glance),
            Message::Page(Page::DesktopDock),
            Message::DesktopEditor(Edit::Select(crate::desktop::panels::PanelKind::Panel)),
            Message::Page(Page::Widgets),
            Message::Page(Page::DesktopDock),
            Message::DesktopEditor(Edit::Select(crate::desktop::panels::PanelKind::Dock)),
        ] {
            let _ = app.update(message);
            cache =
                UserInterface::build(app.settings_view(), size, cache, &mut renderer).into_cache();
        }
        assert!(!app.desktop.dirty());
        let _ = app.update(Message::DesktopEditor(Edit::Select(
            crate::desktop::panels::PanelKind::Panel,
        )));
        for size in [Size::new(820., 600.), Size::new(656., 480.)] {
            for message in [
                Edit::Add(Region::Start, "s".into()),
                Edit::Add(Region::Start, "s".into()),
                Edit::Add(Region::End, "unknown".into()),
                Edit::SelectApplet(Some(slot(Region::Start, 1))),
                Edit::MoveTo(slot(Region::Start, 1), Region::Center),
                Edit::Step(slot(Region::Center, 0), 1),
                Edit::DragStart(slot(Region::End, 0)),
                Edit::DragOver(slot(Region::Start, 0)),
                Edit::Drop,
                Edit::Picker(Some(Region::Center)),
                Edit::AppletGroup(crate::desktop::applets::AppletGroup::Media),
                Edit::Picker(None),
                Edit::Starter(true),
                Edit::Starter(false),
                Edit::PanelStyle(desktop::PanelStyle::Islands),
                Edit::PanelStyle(desktop::PanelStyle::FullWidth),
            ] {
                let _ = app.update(Message::DesktopEditor(message));
                cache = UserInterface::build(app.settings_view(), size, cache, &mut renderer)
                    .into_cache();
            }
        }
    }

    #[test]
    fn installed_applets_are_discovered_searched_and_added_without_writing() {
        if desktop_test_child(
            "installed_applets_are_discovered_searched_and_added_without_writing",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::panels::{PanelKind, Region};
        use cosmic::iced::advanced::renderer::Headless;
        use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
        use desktop::Message as Edit;
        let root = isolated_root();
        let dock = root.join("cosmic-root/config/cosmic/com.system76.CosmicPanel.Dock/v1");
        std::fs::create_dir_all(&dock).unwrap();
        std::fs::write(dock.join("plugins_center"), r#"Some(["clock"])"#).unwrap();
        let panel = root.join("cosmic-root/config/cosmic/com.system76.CosmicPanel.Panel/v1");
        std::fs::create_dir_all(&panel).unwrap();
        std::fs::write(
            panel.join("plugins_wings"),
            r#"Some((["clock"], ["sound"]))"#,
        )
        .unwrap();
        let applications = root.join("cosmic-root/applications");
        std::fs::create_dir_all(&applications).unwrap();
        let applet = |id: &str, name: &str, comment: &str| {
            std::fs::write(
                applications.join(format!("{id}.desktop")),
                format!("[Desktop Entry]\nName={name}\nComment={comment}\nX-CosmicApplet=true\n"),
            )
            .unwrap();
        };
        applet("clock", "Time", "Date and time");
        applet("sound", "Sound", "Volume and devices");
        let mut app = open_isolated_editor(&root);
        let before = crate::desktop::store::tests::tree(&root.join("cosmic-root/config"));
        // Where each applet is used, across both bars.
        assert_eq!(
            app.desktop.placements("clock"),
            [
                (PanelKind::Dock, Region::Center, true),
                (PanelKind::Panel, Region::Start, true)
            ]
        );
        // An applet installed while Settings is open appears on the next visit.
        applet("battery", "Battery", "Power and charging");
        assert!(!app.desktop.catalog.known("battery"));
        let _ = app.update(Message::Page(Page::Widgets));
        let _ = app.update(Message::Page(Page::DesktopDock));
        assert!(app.desktop.catalog.known("battery"));
        let _ = app.update(Message::DesktopEditor(Edit::Overview(true)));
        let _ = app.update(Message::DesktopEditor(Edit::Search("POWER".into())));
        let shown: Vec<_> = app
            .desktop
            .catalog
            .sorted()
            .into_iter()
            .filter(|info| app.desktop.matches(info))
            .map(|info| info.id.clone())
            .collect();
        assert_eq!(shown, ["battery"]);
        assert_eq!(
            crate::desktop::store::tests::tree(&root.join("cosmic-root/config")),
            before,
            "discovery and search are read-only"
        );
        // Add goes in the Dock's middle, and saves after a short pause.
        let _ = app.update(Message::DesktopEditor(Edit::AddToBar("battery".into())));
        assert_eq!(
            app.desktop.placements("battery"),
            [(PanelKind::Dock, Region::Center, true)]
        );
        assert!(app.desktop.items_held());
        pause_items(&mut app);
        assert!(!app.desktop.dirty());
        assert_ne!(
            crate::desktop::store::tests::tree(&root.join("cosmic-root/config")),
            before,
            "adding an applet saves directly"
        );
        // The list, its search and the picker lay out in a small window.
        let mut renderer =
            cosmic::iced::futures::executor::block_on(<cosmic::Renderer as Headless>::new(
                cosmic::font::default(),
                cosmic::iced::Pixels(14.),
                Some("tiny-skia"),
            ))
            .expect("headless renderer");
        let size = Size::new(820., 600.);
        let mut cache = Cache::default();
        for message in [
            Edit::Search(String::new()),
            Edit::Select(PanelKind::Panel),
            Edit::Picker(Some(Region::End)),
            Edit::Overview(false),
        ] {
            let _ = app.update(Message::DesktopEditor(message));
            cache =
                UserInterface::build(app.settings_view(), size, cache, &mut renderer).into_cache();
        }
        assert_eq!(app.desktop.picker, Some(Region::End));
    }

    #[test]
    fn tools_pages_save_options_and_the_note_explicitly_and_lay_out_small() {
        if devbox_test_child("tools_pages_save_options_and_the_note_explicitly_and_lay_out_small") {
            return;
        }
        use cosmic::iced::advanced::renderer::Headless;
        use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
        use cosmic::widget::text_editor;
        use tools::Message as Edit;
        let (mut app, _) = Settings::init(Core::default(), Page::parse("focus"));
        assert_eq!(app.page, Page::Focus);
        assert_eq!(
            app.page.sidebar(),
            Page::Overview,
            "all tools belong to Desktop"
        );
        // Options save into the tool's own section; everything else stays.
        let _ = app.update(Message::Widget(Widget::Focus, true));
        let _ = app.update(Message::Tools(Edit::Option(
            Widget::Focus,
            "focus_minutes",
            json!(50),
        )));
        let _ = app.update(Message::Tools(Edit::Option(
            Widget::Notes,
            "size",
            json!("large"),
        )));
        let _ = app.update(Message::Tools(Edit::Player(Some("spotify".into()))));
        let raw = raw_preferences();
        assert_eq!(raw["focus"], json!({"enabled": true, "focus_minutes": 50}));
        assert_eq!(raw["notes"]["size"], "large");
        assert_eq!(raw["music"]["player"], "spotify");
        assert_eq!(raw["future_field"], 42);
        assert!(app.config.widget_visible(Widget::Focus));
        // An invalid value is refused and reported, never saved.
        let _ = app.update(Message::Tools(Edit::Option(
            Widget::Focus,
            "focus_minutes",
            json!(0),
        )));
        assert!(app.error);
        assert_eq!(raw_preferences()["focus"]["focus_minutes"], 50);
        // The note saves only on Save.
        let _ = app.update(Message::Page(Page::Notes));
        for c in "[ ] Call Sam".chars() {
            let _ = app.update(Message::Tools(Edit::Note(text_editor::Action::Edit(
                text_editor::Edit::Insert(c),
            ))));
        }
        assert!(app.tools.dirty());
        assert_eq!(crate::tools::notes::load().unwrap().text, "");
        send_settings(&mut app, Message::Tools(Edit::NoteSave));
        assert!(!app.tools.dirty());
        assert_eq!(crate::tools::notes::load().unwrap().text, "[ ] Call Sam");
        assert!(
            !std::fs::read_to_string(Config::path().unwrap())
                .unwrap()
                .contains("Sam")
        );
        // The desktop ticks the item while this page has unsaved edits: the
        // edit is kept, Save explains, and the user chooses.
        let _ = app.update(Message::Tools(Edit::Note(text_editor::Action::Edit(
            text_editor::Edit::Insert('!'),
        ))));
        crate::tools::notes::save("[ ] Call Sam", "[x] Call Sam").unwrap();
        let _ = app.update(Message::Tick);
        assert!(app.tools.dirty() && app.tools.conflict.is_some());
        send_settings(&mut app, Message::Tools(Edit::NoteSave));
        assert_eq!(crate::tools::notes::load().unwrap().text, "[x] Call Sam");
        send_settings(&mut app, Message::Tools(Edit::NoteKeepMine));
        assert_eq!(crate::tools::notes::load().unwrap().text, "[ ] Call Sam!");
        assert!(app.tools.conflict.is_none() && !app.tools.dirty());
        // Saved explicit dimensions also reflow in each tool's detail preview.
        app.config = Config::save_changes(json!({"widget_sizes":{
            "music":[480,300],"notes":[480,320],"focus":[440,320]
        }}))
        .unwrap();
        // Each tab and the Widgets page lay out in the smallest window.
        let mut renderer =
            cosmic::iced::futures::executor::block_on(<cosmic::Renderer as Headless>::new(
                cosmic::font::default(),
                cosmic::iced::Pixels(14.),
                Some("tiny-skia"),
            ))
            .expect("headless renderer");
        let size = Size::new(820., 600.);
        let mut cache = Cache::default();
        for page in [Page::Music, Page::Notes, Page::Focus, Page::Widgets] {
            let _ = app.update(Message::Page(page));
            cache =
                UserInterface::build(app.settings_view(), size, cache, &mut renderer).into_cache();
        }
        let _ = app.update(Message::Tools(Edit::Players(Err("no bus".into()))));
        let _ = app.update(Message::Page(Page::Music));
        let _ = UserInterface::build(app.settings_view(), size, cache, &mut renderer);
    }

    #[test]
    fn notes_saves_are_async_bounded_and_keep_later_edits() {
        if crate::displays::test_support::isolated(
            "settings::tests::notes_saves_are_async_bounded_and_keep_later_edits",
        ) {
            return;
        }
        use crate::tools::notes;
        use cosmic::widget::text_editor;
        use tools::Message as Edit;
        notes::save("", "original").unwrap();
        let (mut app, _) = Settings::init(Core::default(), Page::Notes);
        app.tools.content = text_editor::Content::with_text("submitted");
        let (acquired, ready) = std::sync::mpsc::channel();
        let (release, released) = std::sync::mpsc::channel();
        let holder = std::thread::spawn(move || {
            let _lock = crate::config::lock_config(&notes::path().unwrap()).unwrap();
            acquired.send(()).unwrap();
            // Bound a regression's failure instead of hanging the whole suite.
            let _ = released.recv_timeout(std::time::Duration::from_secs(5));
        });
        ready
            .recv_timeout(std::time::Duration::from_secs(2))
            .unwrap();
        let before = std::time::Instant::now();
        let task = app.update(Message::Tools(Edit::NoteSave));
        assert!(before.elapsed() < std::time::Duration::from_secs(1));
        assert!(app.tools.saving());
        send_settings(&mut app, Message::Tools(Edit::NoteSave));
        assert!(
            app.tools.saving(),
            "a duplicate must not own another save completion"
        );
        settle_settings(&mut app, task);
        assert!(!app.tools.saving() && app.tools.problem.is_some());
        assert_eq!(notes::load().unwrap().text, "original");
        release.send(()).unwrap();
        holder.join().unwrap();

        let task = app.update(Message::Tools(Edit::NoteSave));
        let _ = app.update(Message::Tools(Edit::Note(text_editor::Action::Edit(
            text_editor::Edit::Insert('!'),
        ))));
        let later = app.tools.content.text();
        settle_settings(&mut app, task);
        assert_eq!(notes::load().unwrap().text, "submitted");
        assert_eq!(app.tools.base, "submitted");
        assert_eq!(app.tools.content.text(), later);
        assert!(app.tools.dirty() && app.tools.conflict.is_none());

        let task = app.update(Message::Tools(Edit::NoteSave));
        notes::save("submitted", "external").unwrap();
        settle_settings(&mut app, task);
        assert!(app.tools.conflict.is_some() && app.tools.dirty());
        assert_eq!(notes::load().unwrap().text, "external");
        send_settings(&mut app, Message::Tools(Edit::NoteKeepMine));
        assert!(app.tools.conflict.is_none() && !app.tools.dirty());

        let current = notes::load().unwrap().text;
        notes::save(&current, "[ ] task").unwrap();
        app.tools.refresh();
        let task = app.update(Message::Tools(Edit::Card(
            crate::tools::cards::Action::NoteToggle(0),
        )));
        assert!(app.tools.saving());
        send_settings(
            &mut app,
            Message::Tools(Edit::Card(crate::tools::cards::Action::NoteToggle(0))),
        );
        assert!(app.tools.saving());
        assert!(matches!(
            app.on_app_exit(),
            Some(Message::Window(WindowControl::Close))
        ));
        let _ = app.update(Message::Window(WindowControl::Close));
        assert!(app.tools.close_after_save);
        settle_settings(&mut app, task);
        assert_eq!(notes::load().unwrap().text, "[x] task");
        assert!(!app.tools.saving() && !app.tools.close_after_save);
    }

    #[test]
    fn clean_note_is_read_on_first_visit_and_restored_drafts_are_available_on_home() {
        let name = "clean_note_is_read_on_first_visit_and_restored_drafts_are_available_on_home";
        if devbox_test_child(name) {
            return;
        }
        use crate::tools::notes;
        notes::save("", "a saved note").unwrap();
        let (mut app, _) = Settings::init(Core::default(), Page::Home);
        assert_eq!(app.tools.content.text().trim_end(), "");
        send_settings(&mut app, Message::Page(Page::Notes));
        assert_eq!(app.tools.content.text().trim_end(), "a saved note");
        notes::keep_draft(Some(&notes::Draft {
            text: "unsaved text".into(),
            base: "a saved note".into(),
        }))
        .unwrap();
        let (app, _) = Settings::init(Core::default(), Page::Home);
        assert!(app.tools.dirty());
        assert_eq!(app.tools.content.text().trim_end(), "unsaved text");
    }

    #[test]
    fn an_unsaved_note_outlives_the_window_and_never_overwrites_a_newer_one() {
        if devbox_test_child("an_unsaved_note_outlives_the_window_and_never_overwrites_a_newer_one")
        {
            return;
        }
        use crate::tools::notes;
        use cosmic::widget::text_editor;
        use tools::Message as Edit;
        let type_text = |app: &mut Settings, text: &str| {
            for c in text.chars() {
                let _ = app.update(Message::Tools(Edit::Note(text_editor::Action::Edit(
                    text_editor::Edit::Insert(c),
                ))));
            }
        };
        notes::save("", "Buy milk").unwrap();
        // Typing, then closing the window: the note itself is untouched (only
        // Save writes it), and the edits are kept privately beside it.
        let (mut app, _) = Settings::init(Core::default(), Page::parse("notes"));
        assert!(!app.tools.restored);
        let _ = app.update(Message::Tools(Edit::Note(text_editor::Action::Move(
            text_editor::Motion::DocumentEnd,
        ))));
        type_text(&mut app, " and tea");
        let _ = app.update(Message::FlushEdits);
        app.on_app_exit();
        drop(app);
        assert_eq!(notes::load().unwrap().text, "Buy milk");
        let draft = notes::load_draft().unwrap();
        assert_eq!(
            (draft.text.as_str(), draft.base.as_str()),
            ("Buy milk and tea", "Buy milk")
        );
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(notes::draft_path().unwrap())
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        // Opening again brings them back, still unsaved and explained.
        let (mut app, _) = Settings::init(Core::default(), Page::parse("notes"));
        assert!(app.tools.dirty() && app.tools.restored && app.tools.conflict.is_none());
        assert_eq!(app.tools.content.text().trim_end(), "Buy milk and tea");
        // Revert is still a deliberate choice, and forgets the draft.
        let _ = app.update(Message::Tools(Edit::NoteRevert));
        assert!(!app.tools.dirty() && !app.tools.restored);
        assert_eq!(notes::load_draft(), None);
        assert_eq!(notes::load().unwrap().text, "Buy milk");
        // Unsaved edits, then the desktop saves a different note before the
        // window closes: both texts survive and the user chooses.
        type_text(&mut app, "Oat ");
        notes::save("Buy milk", "Buy milk\n[ ] Call Sam").unwrap();
        app.on_app_exit();
        drop(app);
        assert_eq!(notes::load().unwrap().text, "Buy milk\n[ ] Call Sam");
        let (mut app, _) = Settings::init(Core::default(), Page::parse("notes"));
        assert!(app.tools.dirty() && app.tools.restored);
        assert_eq!(app.tools.content.text().trim_end(), "Oat Buy milk");
        assert_eq!(
            app.tools.conflict.as_ref().map(|note| note.text.as_str()),
            Some("Buy milk\n[ ] Call Sam")
        );
        // Save explains instead of replacing; Keep mine is the explicit choice.
        send_settings(&mut app, Message::Tools(Edit::NoteSave));
        assert_eq!(notes::load().unwrap().text, "Buy milk\n[ ] Call Sam");
        // Revert during the conflict shows the note as saved now, not the
        // older text these edits started from.
        let mut reverted = Settings::init(Core::default(), Page::parse("notes")).0;
        let _ = reverted.update(Message::Tools(Edit::NoteRevert));
        assert_eq!(
            reverted.tools.content.text().trim_end(),
            "Buy milk\n[ ] Call Sam"
        );
        assert!(!reverted.tools.dirty() && reverted.tools.conflict.is_none());
        drop(reverted);
        notes::keep_draft(Some(&notes::Draft {
            text: "Oat Buy milk".into(),
            base: "Buy milk".into(),
        }))
        .unwrap();
        send_settings(&mut app, Message::Tools(Edit::NoteKeepMine));
        assert_eq!(notes::load().unwrap().text, "Oat Buy milk");
        assert!(!app.tools.dirty() && app.tools.conflict.is_none());
        assert_eq!(notes::load_draft(), None);
        // The same text saved elsewhere settles cleanly: no false conflict.
        type_text(&mut app, "x");
        notes::save("Oat Buy milk", "xOat Buy milk").unwrap();
        let _ = app.update(Message::Tick);
        assert!(!app.tools.dirty() && app.tools.conflict.is_none());
        type_text(&mut app, "y");
        send_settings(&mut app, Message::Tools(Edit::NoteSave));
        assert_eq!(notes::load().unwrap().text, "xyOat Buy milk");
        assert!(app.tools.conflict.is_none() && !app.tools.dirty());
        // An unsaved note is marked in the navigation and the Notes tab.
        type_text(&mut app, "z");
        let _ = app.update(Message::Page(Page::Music));
        assert_eq!(notes::load_draft().unwrap().text, "xyzOat Buy milk");
        let _ = app.update(Message::Tools(Edit::NoteRevert));
        app.on_app_exit();
        assert_eq!(notes::load_draft(), None);
        // A kept draft whose text was saved meanwhile is simply settled.
        notes::keep_draft(Some(&notes::Draft {
            text: "xyOat Buy milk".into(),
            base: "stale".into(),
        }))
        .unwrap();
        let (app, _) = Settings::init(Core::default(), Page::parse("notes"));
        assert!(!app.tools.dirty() && !app.tools.restored && app.tools.conflict.is_none());
        assert_eq!(notes::load_draft(), None);
        // None of it is configuration.
        assert!(
            !std::fs::read_to_string(Config::path().unwrap())
                .unwrap()
                .contains("milk")
        );
    }

    #[test]
    fn capture_gates_are_strict() {
        use desktop::Message as Edit;
        assert!(capture_gate(true, true));
        assert!(!capture_gate(true, false));
        assert!(!capture_gate(false, true));
        for message in [Edit::Apply, Edit::Undo, Edit::Recover, Edit::KeepRecovery] {
            assert!(!capture_allows(message.writes(), false), "{message:?}");
            assert!(capture_allows(message.writes(), true), "{message:?}");
        }
        for message in [
            Edit::Opacity(37),
            Edit::Refresh,
            Edit::Discard,
            Edit::UseCurrent,
        ] {
            assert!(capture_allows(message.writes(), false), "{message:?}");
        }
        use system_appearance::Message as Look;
        for message in [Look::Apply, Look::Undo, Look::Recover, Look::KeepRecovery] {
            assert!(!capture_allows(message.writes(), false), "{message:?}");
        }
        for event in [
            json!("apply"),
            json!("undo"),
            json!("recover"),
            json!("keep"),
        ] {
            assert!(capture_appearance(&event).unwrap().writes(), "{event}");
        }
        for event in [
            json!({"variant":"light"}),
            json!({"color":["accent","#E66100"]}),
            json!({"color":["background","auto"]}),
            json!({"outline":4}),
            json!({"roundness":"Square"}),
            json!({"density":"Spacious"}),
            json!({"frosted":["panel",true]}),
            json!({"window":["shadow_tiled",true]}),
            json!({"picker":"interface"}),
            json!({"font":["monospace","Fira Mono"]}),
            json!({"icons":"Pop"}),
            json!("use_current"),
        ] {
            let message = capture_appearance(&event).unwrap_or_else(|| panic!("{event}"));
            assert!(!message.writes(), "{event}");
        }
        assert!(capture_appearance(&json!({"color":["accent","#12"]})).is_none());
    }

    /// Sends page links plus Dock & Panel and System appearance capture
    /// events, including writes, and returns to the Dock & Panel page.
    fn capture_edit_and_apply(app: &mut Settings) {
        send_command(
            app,
            json!({"page":"desktop-appearance","appearance":[{"color":["accent","#E66100"]},{"window":["shadow_tiled",true]},"apply","recover","keep"]}),
        );
        assert_eq!(app.page, Page::DesktopAppearance, "page links still work");
        send_command(
            app,
            json!({"page":"desktop-windows","windows":[{"autotile":true},{"gap":["outer",20]},"apply","undo","recover","keep"]}),
        );
        assert_eq!(app.page, Page::DesktopWindows, "page links still work");
        send_command(
            app,
            json!({"page":"desktop-workspaces","workspaces":[{"layout":"horizontal"},"apply","undo","recover","keep"]}),
        );
        // Workspaces is a section of the Windows page.
        assert_eq!(app.page, Page::DesktopWindows, "page links still work");
        send_command(
            app,
            json!({"page":"desktop-window-rules","window_rules":["add",{"app_id":"org.example.Sentinel"},"save","apply","undo","recover","keep"]}),
        );
        assert_eq!(app.page, Page::DesktopWindowRules, "page links still work");
        send_command(
            app,
            json!({"page":"desktop-shortcuts","shortcuts":["add",{"name":"Sentinel"},{"combo":"Super+Shift+F9"},{"command":"sentinel-command"},"save",{"running":["Super+Shift+F9",false]},"apply","undo","recover","keep"]}),
        );
        assert_eq!(app.page, Page::DesktopShortcuts, "page links still work");
        send_command(
            app,
            json!({"page":"desktop-dock","desktop":[{"opacity":37},"apply","recover","keep"]}),
        );
        assert_eq!(app.page, Page::DesktopDock, "page links still work");
    }

    #[test]
    fn capture_folder_alone_ignores_desktop_commands() {
        if desktop_test_child(
            "capture_folder_alone_ignores_desktop_commands",
            DesktopEnv {
                capture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let root = isolated_root();
        let live = live_tree(&root);
        let (mut app, _) = Settings::init(Core::default(), Page::Desktop);
        capture_edit_and_apply(&mut app);
        // The editor opened on the (fake) writable live tree; nothing reached it.
        assert!(app.desktop.writable());
        assert!(!app.desktop.dirty());
        assert_eq!(app.desktop.notice, None);
        assert!(app.system_appearance.writable());
        assert!(!app.system_appearance.dirty());
        assert_eq!(app.system_appearance.notice, None);
        assert_eq!(live_tree(&root), live);
    }

    #[test]
    fn alternate_config_alone_ignores_desktop_commands() {
        if desktop_test_child(
            "alternate_config_alone_ignores_desktop_commands",
            DesktopEnv {
                app_config: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let root = isolated_root();
        let live = live_tree(&root);
        let (mut app, _) = Settings::init(Core::default(), Page::Desktop);
        capture_edit_and_apply(&mut app);
        assert!(!app.desktop.dirty());
        assert_eq!(app.desktop.notice, None);
        assert!(!app.system_appearance.dirty());
        assert_eq!(app.system_appearance.notice, None);
        assert_eq!(live_tree(&root), live);
    }

    #[test]
    fn capture_without_fixture_previews_edits_but_ignores_writes() {
        if desktop_test_child(
            "capture_without_fixture_previews_edits_but_ignores_writes",
            DesktopEnv {
                app_config: true,
                capture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let root = isolated_root();
        let live = live_tree(&root);
        let mut app = open_isolated_editor(&root);
        capture_edit_and_apply(&mut app);
        assert!(app.desktop.dirty(), "draft edits still preview");
        assert!(
            app.system_appearance.dirty(),
            "appearance drafts preview too"
        );
        assert!(!app.system_appearance.writable());
        assert!(
            app.window_rules.dirty() && app.shortcuts.dirty(),
            "new pages preview too"
        );
        assert!(!app.window_rules.writable() && !app.shortcuts.writable());
        assert_eq!(app.window_rules.notice(), None);
        assert_eq!(app.shortcuts.notice(), None);
        // Ignored before reaching the store: no read-only refusal either.
        assert_eq!(app.desktop.notice, None);
        assert_eq!(app.system_appearance.notice, None);
        assert!(!app.native_busy && app.native_deferred.is_empty());
        assert_eq!(live_tree(&root), live);
        assert!(!root.join("home/.local/share/cosmic-desktop-cards").exists());
    }

    #[test]
    fn capture_with_fixture_applies_and_undoes_in_the_fixture_only() {
        if desktop_test_child(
            "capture_with_fixture_applies_and_undoes_in_the_fixture_only",
            DesktopEnv {
                app_config: true,
                capture: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let root = isolated_root();
        let live = live_tree(&root);
        let fixture = root.join("cosmic-root");
        let opacity = fixture.join("config/cosmic/com.system76.CosmicPanel.Dock/v1/opacity");
        let mut app = open_isolated_editor(&root);
        assert_eq!(
            app.desktop.store().unwrap().fixture_root(),
            Some(fixture.as_path())
        );
        send_command(&mut app, json!({"desktop":[{"opacity":37},"apply"]}));
        assert_eq!(std::fs::read_to_string(&opacity).unwrap(), "0.37");
        assert!(!app.desktop.dirty());
        send_command(&mut app, json!({"desktop":["undo"]}));
        assert!(!opacity.exists());
        let effects = fixture.join("config/cosmic/com.system76.CosmicComp/v1/appearance_settings");
        send_command(
            &mut app,
            json!({"page":"desktop-appearance","appearance":[{"window":["shadow_tiled",true]},"apply"]}),
        );
        assert!(
            std::fs::read_to_string(&effects)
                .unwrap()
                .contains("shadow_tiled_windows: true")
        );
        assert!(!app.system_appearance.dirty());
        send_command(&mut app, json!({"appearance":["undo"]}));
        assert!(!effects.exists());
        assert_eq!(live_tree(&root), live);
    }

    #[test]
    fn system_appearance_drafts_survive_navigation_and_apply_only_to_the_fixture() {
        if desktop_test_child(
            "system_appearance_drafts_survive_navigation_and_apply_only_to_the_fixture",
            DesktopEnv {
                app_config: true,
                fixture: true,
                // Counts the fixture's icon themes.
                icons: Icons::Hidden,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::appearance::{ColorRole, ThemeVariant, WindowEffect};
        use system_appearance::Message as Look;
        let root = isolated_root();
        let live = live_tree(&root);
        let accent =
            root.join("cosmic-root/config/cosmic/com.system76.CosmicTheme.Light.Builder/v2/accent");
        let (mut app, _) = Settings::init(Core::default(), Page::DesktopAppearance);
        assert_eq!(app.system_appearance.icons.themes.len(), 2);
        assert_eq!(app.system_appearance.fonts.interface.len(), 2);
        let _ = app.update(Message::SystemAppearance(Look::Variant(
            ThemeVariant::Light,
        )));
        let _ = app.update(Message::SystemAppearance(Look::HexInput(
            ColorRole::Accent,
            "#E66100".into(),
        )));
        assert!(!accent.exists(), "text is local until submitted");
        let _ = app.update(Message::SystemAppearance(Look::Window(
            WindowEffect::ShadowTiled,
            true,
        )));
        assert!(!accent.exists(), "another control never submits text");
        let _ = app.update(Message::SystemAppearance(Look::HexSubmit(
            ColorRole::Accent,
        )));
        assert!(accent.exists());
        let _ = app.update(Message::Page(Page::Weather));
        drop(app);
        let (mut app, _) = Settings::init(Core::default(), Page::General);
        let _ = app.update(Message::UndoDesktop);
        assert!(!app.error, "{}", app.status);
        assert!(!accent.exists());
        assert_eq!(live_tree(&root), live);
    }

    #[test]
    fn system_appearance_preview_without_fixture_reads_isolated_live_tree_but_cannot_apply() {
        if desktop_test_child(
            "system_appearance_preview_without_fixture_reads_isolated_live_tree_but_cannot_apply",
            DesktopEnv {
                app_config: true,
                // Without a fixture the app lists the installed icon themes.
                icons: Icons::Hidden,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::appearance::{ColorRole, ThemeVariant, parse_hex};
        use crate::desktop::panels::Setting;
        use system_appearance::Message as Look;
        let root = isolated_root();
        let live = live_tree(&root);
        let (mut app, _) = Settings::init(Core::default(), Page::DesktopAppearance);
        let store = app.system_appearance.store().expect("store");
        assert!(store.user_root().starts_with(&root));
        assert!(!app.system_appearance.writable());
        let draft = app.system_appearance.draft().unwrap();
        // The user override wins over the system default.
        assert_eq!(
            draft.color(ThemeVariant::Light, ColorRole::Accent),
            Setting::Known(parse_hex("#E5A50A", false))
        );
        let _ = app.update(Message::SystemAppearance(Look::Color(
            ColorRole::Background,
            parse_hex("#101010", true),
        )));
        assert!(app.system_appearance.dirty());
        assert!(!app.system_appearance.can_apply());
        let _ = app.update(Message::SystemAppearance(Look::Apply));
        let _ = app.update(Message::SystemAppearance(Look::Recover));
        let _ = app.update(Message::SystemAppearance(Look::KeepRecovery));
        let mut tree = Tree::new(app.settings_view().as_widget());
        tree.diff(app.settings_view().as_widget_mut());
        assert_eq!(live_tree(&root), live);
        assert!(!root.join("home/.local/share/cosmic-desktop-cards").exists());
    }

    /// Lays out the real System appearance view through pickers, the effects
    /// disclosure, variant switches and page changes at the minimum size.
    #[test]
    fn system_appearance_lays_out_through_pickers_effects_and_navigation() {
        if desktop_test_child(
            "system_appearance_lays_out_through_pickers_effects_and_navigation",
            DesktopEnv {
                app_config: true,
                fixture: true,
                // The selected icon theme is missing.
                icons: Icons::Hidden,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::appearance::{ColorRole, FontRole, ThemeVariant};
        use cosmic::iced::advanced::renderer::Headless;
        use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
        use system_appearance::{Message as Look, Picker};
        let root = isolated_root();
        let fixture = root.join("cosmic-root");
        // A missing selected font and icon theme are shown, not replaced.
        seed(
            &fixture.join("config/cosmic"),
            &[
                ("com.system76.CosmicTk", "icon_theme", "\"Gone-Theme\""),
                (
                    "com.system76.CosmicTk",
                    "interface_font",
                    "(family: \"A Very Long Missing Font Family Name Indeed\", weight: Normal, stretch: Normal, style: Normal)",
                ),
            ],
        );
        let (mut app, _) = Settings::init(Core::default(), Page::DesktopAppearance);
        let mut renderer =
            cosmic::iced::futures::executor::block_on(<cosmic::Renderer as Headless>::new(
                cosmic::font::default(),
                cosmic::iced::Pixels(14.),
                Some("tiny-skia"),
            ))
            .expect("headless renderer");
        let size = Size::new(820., 600.);
        let mut cache =
            UserInterface::build(app.settings_view(), size, Cache::default(), &mut renderer)
                .into_cache();
        for message in [
            Message::SystemAppearance(Look::Picker(Some(Picker::Font(FontRole::Interface)))),
            Message::SystemAppearance(Look::Search("sans".into())),
            Message::SystemAppearance(Look::FontFamily(FontRole::Interface, "Open Sans".into())),
            Message::SystemAppearance(Look::Picker(Some(Picker::Icons))),
            Message::SystemAppearance(Look::Search("zzz".into())),
            Message::SystemAppearance(Look::Picker(None)),
            Message::SystemAppearance(Look::Effects(true)),
            Message::SystemAppearance(Look::Variant(ThemeVariant::Light)),
            Message::SystemAppearance(Look::HexInput(ColorRole::Primary, "#12".into())),
            Message::SystemAppearance(Look::HexSubmit(ColorRole::Primary)),
            Message::Page(Page::DesktopDock),
            Message::Page(Page::DesktopAppearance),
            Message::SystemAppearance(Look::Effects(false)),
            Message::Page(Page::Desktop),
            Message::Page(Page::Appearance),
            Message::Page(Page::DesktopAppearance),
        ] {
            let _ = app.update(message);
            cache =
                UserInterface::build(app.settings_view(), size, cache, &mut renderer).into_cache();
        }
        // A short (125%-scaled) viewport moves the header into the scroll.
        app.window = Size::new(656., 480.);
        assert!(!app.appearance_pinned());
        let small = Size::new(656., 480.);
        for message in [
            Message::SystemAppearance(Look::Effects(true)),
            Message::Page(Page::DesktopDock),
            Message::Page(Page::DesktopAppearance),
        ] {
            let _ = app.update(message);
            cache =
                UserInterface::build(app.settings_view(), small, cache, &mut renderer).into_cache();
        }
        let draft = app.system_appearance.draft().unwrap();
        assert!(!draft.edited(crate::desktop::appearance::Control::Font(
            FontRole::Interface
        )));
        assert_eq!(
            draft.icon_theme(),
            crate::desktop::panels::Setting::Known("Gone-Theme".into())
        );
        assert!(app.system_appearance.hex_error(ColorRole::Primary));
    }

    #[test]
    fn glance_position_keeps_default_column_reordering_available() {
        if devbox_test_child("glance_position_keeps_default_column_reordering_available") {
            return;
        }
        Config::save_changes(json!({"widget_positions":{"glance":[0.1,0.2]}, "widget_order":["devbox","weather","projects"]})).unwrap();
        let (mut app, _) = Settings::init(Core::default(), Page::WidgetLayout);
        assert!(!app.config.has_custom_positions());
        let _ = app.update(Message::Widget(Widget::Glance, true));
        assert_eq!(
            app.config.ordered_right_cards(),
            [Widget::Devbox, Widget::Projects]
        );
        let _ = app.update(Message::Move(Widget::Projects, -1));
        assert_eq!(
            app.config.ordered_right_cards(),
            [Widget::Projects, Widget::Devbox]
        );
        assert_eq!(
            raw_preferences()["widget_order"],
            json!(["projects", "weather", "devbox"])
        );
        let _ = app.update(Message::Widget(Widget::Glance, false));
        assert_eq!(
            app.config.ordered_right_cards(),
            [Widget::Projects, Widget::Weather, Widget::Devbox]
        );
        let _ = app.update(Message::DragStart(Widget::Weather));
        assert_eq!(app.reorder.source, Some(Widget::Weather));
        assert_eq!(
            raw_preferences()["widget_positions"],
            json!({"glance":[0.1,0.2]})
        );
    }

    #[test]
    fn glance_keeps_its_own_background_and_fonts_under_a_widget_style() {
        if devbox_test_child("glance_keeps_its_own_background_and_fonts_under_a_widget_style") {
            return;
        }
        let (mut app, _) = Settings::init(Core::default(), Page::Glance);
        app.config.appearance.family = Some(crate::desktop_theme::Family::Paper);
        assert!(app.config.glance_panel());
        let _ = app.update(Message::GlanceStyle(GlanceStyle::Transparent));
        assert!(app.config.glance.own_background, "{}", app.status);
        assert_eq!(app.config.glance.style, GlanceStyle::Transparent);
        let _ = app.update(Message::WidgetFont(
            FontTarget::GlanceText,
            Some("Hack".into()),
        ));
        let _ = app.update(Message::WidgetFont(
            FontTarget::GlanceClock,
            Some("Lora".into()),
        ));
        let saved = Config::try_load().unwrap();
        assert!(saved.glance.own_background);
        assert_eq!(saved.glance.font.as_deref(), Some("Hack"));
        assert_eq!(saved.glance.clock_font.as_deref(), Some("Lora"));
        // The widget fonts are untouched.
        assert_eq!(saved.widget_font, None);
        let _ = app.update(Message::GlanceMatchWidgets);
        assert!(!Config::try_load().unwrap().glance.own_background);
        let _ = app.update(Message::WidgetFont(FontTarget::GlanceText, None));
        assert_eq!(Config::try_load().unwrap().glance.font, None);
    }

    #[test]
    fn glance_and_history_settings_keep_the_placement_draft_and_original_widgets() {
        if devbox_test_child(
            "glance_and_history_settings_keep_the_placement_draft_and_original_widgets",
        ) {
            return;
        }
        let (mut app, _) = Settings::init(Core::default(), Page::WidgetLayout);
        let before = raw_preferences();
        let original = app.config.enabled_widgets.clone();
        send_settings(&mut app, Message::Canvas(canvas::Message::Start));
        let _ = app.update(Message::Placement(placement::Message::Snap(false)));
        let _ = app.update(Message::Widget(Widget::Glance, true));
        let _ = app.update(Message::Page(Page::Glance));
        let _ = app.update(Message::GlanceStyle(GlanceStyle::Panel));
        let _ = app.update(Message::GlanceDensity(GlanceDensity::Comfortable));
        let _ = app.update(Message::GlanceSection("show_tomorrow", true));
        let _ = app.update(Message::GlanceSection("show_weather", false));
        let _ = app.update(Message::DevboxHistory("cpu", true));
        assert!(app.placement.dirty());
        assert!(app.config.devbox.history.cpu);
        assert_eq!(app.config.glance.density, GlanceDensity::Comfortable);
        assert!(app.config.glance.show_tomorrow);
        assert!(!app.config.data_visible(Widget::Weather));
        let _ = app.update(Message::GlanceDensity(GlanceDensity::Compact));
        // Density does not change the selected days or the standalone
        // calendar's independent overview preferences.
        assert!(app.config.glance.show_tomorrow);
        let _ = app.update(Message::Widget(Widget::Glance, false));
        assert_eq!(app.config.enabled_widgets, original);
        assert!(app.config.widget_visible(Widget::Weather));
        let raw = raw_preferences();
        assert_eq!(raw["widget_positions"], before["widget_positions"]);
        assert_eq!(raw["future_field"], 42);
        assert_eq!(raw["devbox"]["future_metric"], 17);
        assert!(
            raw.get("placement").is_none(),
            "the layout draft remains local"
        );
        assert!(app.canvas_dirty());
        assert!(app.placement.dirty());
    }

    #[test]
    fn devbox_moves_and_details_preserve_hidden_metrics_and_other_preferences() {
        if devbox_test_child(
            "devbox_moves_and_details_preserve_hidden_metrics_and_other_preferences",
        ) {
            return;
        }
        let (mut app, _) = Settings::init(Core::default(), Page::WidgetLayout);
        send_settings(&mut app, Message::Canvas(canvas::Message::Start));
        let _ = app.update(Message::Placement(placement::Message::Snap(false)));
        let _ = app.update(Message::Page(Page::Devbox));
        assert!(app.placement.dirty());
        devbox_command(
            &mut app,
            json!([
                {"move":"services","direction":-1},
                {"toggle":"memory_cache","value":false},
                {"toggle":"swap","value":false}
            ]),
        );
        let raw = raw_preferences();
        assert_eq!(
            raw["devbox"]["order"],
            json!([
                "cpu", "memory", "disk", "network", "gpu", "services", "uptime", "power"
            ])
        );
        assert_eq!(raw["devbox"]["services"], false);
        assert_eq!(raw["devbox"]["memory_cache"], false);
        assert_eq!(raw["devbox"]["swap"], false);
        assert_eq!(raw["devbox"]["future_metric"], 17);
        assert_eq!(raw["theme"], "teal");
        assert_eq!(raw["future_field"], 42);
        assert_eq!(
            raw["widget_order"],
            json!(["weather", "devbox", "projects"])
        );
        assert_eq!(raw["widget_positions"], json!({"weather":[0.5,0.4]}));
        devbox_command(
            &mut app,
            json!([
                {"toggle":"services","value":true},
                {"toggle":"memory_cache","value":true},
                {"move":"cpu","direction":-1},
                {"move":"power","direction":1}
            ]),
        );
        let latest = raw_preferences();
        assert_eq!(latest["devbox"]["services"], true);
        assert_eq!(latest["devbox"]["memory_cache"], true);
        assert_eq!(latest["devbox"]["swap"], false);
        assert_eq!(latest["devbox"]["order"], raw["devbox"]["order"]);
        assert!(
            app.placement.dirty(),
            "A Devbox change must preserve the layout draft"
        );
        assert_eq!(
            latest["placement"]["snap"],
            serde_json::Value::Null,
            "unapplied layout preferences stay local"
        );
        assert!(!app.busy, "Visibility must not run a service command");
    }

    #[test]
    fn devbox_drag_uses_latest_order_and_does_not_save_cancelled_changes() {
        if devbox_test_child("devbox_drag_uses_latest_order_and_does_not_save_cancelled_changes") {
            return;
        }
        let path = Config::path().unwrap();
        let (mut app, _) = Settings::init(Core::default(), Page::Devbox);
        let original = std::fs::read(&path).unwrap();
        for finish in [
            json!(["cancel", "drop"]),
            json!([{"drag_leave":"services"}, "drop"]),
        ] {
            devbox_command(
                &mut app,
                json!([{"drag_start":"memory"}, {"drag_over":"services"}]),
            );
            assert_eq!(std::fs::read(&path).unwrap(), original);
            devbox_command(&mut app, finish);
            assert_eq!(std::fs::read(&path).unwrap(), original);
        }
        devbox_command(
            &mut app,
            json!([{"drag_start":"memory"}, {"drag_over":"services"}]),
        );
        let _ = app.update(Message::Page(Page::Clock));
        devbox_command(&mut app, json!(["drop"]));
        assert_eq!(std::fs::read(&path).unwrap(), original);
        let _ = app.update(Message::Page(Page::Devbox));
        devbox_command(
            &mut app,
            json!([{"drag_start":"memory"}, {"drag_over":"cpu"}]),
        );
        Config::save_devbox(json!({
            "order":["disk", "cpu", "memory", "network", "gpu", "uptime", "services"],
            "network":false,
            "future_metric":29
        }))
        .unwrap();
        let _ = app.update(Message::DragDrop);
        let raw = raw_preferences();
        assert_eq!(
            raw["devbox"]["order"],
            json!([
                "disk", "memory", "cpu", "network", "gpu", "uptime", "services", "power"
            ])
        );
        assert_eq!(raw["devbox"]["network"], false);
        assert_eq!(raw["devbox"]["services"], false);
        assert_eq!(raw["devbox"]["future_metric"], 29);
        assert_eq!(raw["widget_positions"], json!({"weather":[0.5,0.4]}));
        assert_eq!(raw["future_field"], 42);
    }

    #[test]
    fn dragging_cards_saves_only_on_drop_and_cancel_preserves_preferences() {
        if std::env::var_os("DESKTOP_CARDS_REORDER_TEST").is_none() {
            let dir =
                std::env::temp_dir().join(format!("cards-reorder-test-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("config.json");
            std::fs::write(&path, r#"{"theme":"teal","widget_order":["weather","devbox","projects"],"enabled_widgets":["clock","weather"],"future_field":42}"#).unwrap();
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "settings::tests::dragging_cards_saves_only_on_drop_and_cancel_preserves_preferences"])
                .env("DESKTOP_CARDS_REORDER_TEST", "1").env("DESKTOP_CARDS_CONFIG", &path)
                .status().unwrap();
            let _ = std::fs::remove_dir_all(dir);
            assert!(status.success());
            return;
        }
        let (mut app, _) = Settings::init(Core::default(), Page::WidgetLayout);
        let original = vec![Widget::Weather, Widget::Devbox, Widget::Projects];
        let _ = app.update(Message::DragStart(Widget::Weather));
        let _ = app.update(Message::DragOver(Widget::Projects));
        assert_eq!(Config::load().ordered_right_cards(), original);
        let _ = app.update(Message::DragCancel);
        let _ = app.update(Message::DragDrop);
        assert_eq!(Config::load().ordered_right_cards(), original);
        let _ = app.update(Message::DragStart(Widget::Weather));
        let _ = app.update(Message::DragOver(Widget::Projects));
        let _ = app.update(Message::DragLeave(Widget::Projects));
        let _ = app.update(Message::DragDrop);
        assert_eq!(Config::load().ordered_right_cards(), original);
        let _ = app.update(Message::DragStart(Widget::Weather));
        let _ = app.update(Message::DragOver(Widget::Projects));
        let _ = app.update(Message::DragLeave(Widget::Weather));
        let _ = app.update(Message::DragDrop);
        let config = Config::try_load().unwrap();
        assert_eq!(
            config.ordered_right_cards(),
            vec![Widget::Devbox, Widget::Projects, Widget::Weather]
        );
        assert_eq!(config.theme, "teal");
        assert!(config.widget_visible(Widget::Weather));
        assert!(!config.widget_visible(Widget::Devbox));
        assert!(app.reorder.source.is_none() && app.reorder.target.is_none());
        let raw: serde_json::Value =
            serde_json::from_slice(&std::fs::read(Config::path().unwrap()).unwrap()).unwrap();
        assert_eq!(raw["future_field"], 42);
        Config::save_changes(json!({"widget_positions":{"weather":[0.5,0.4]}})).unwrap();
        let _ = app.update(Message::Tick);
        let _ = app.update(Message::DragStart(Widget::Weather));
        assert!(app.reorder.source.is_none());
        let _ = app.update(Message::Move(Widget::Weather, -1));
        assert_eq!(
            Config::load().ordered_right_cards(),
            vec![Widget::Devbox, Widget::Projects, Widget::Weather]
        );
    }
    #[test]
    fn slider_edits_save_without_mouse_release_and_preserve_other_preferences() {
        // Isolate the actual update/save path in a child, never changing this
        // process's environment or the user's preferences in parallel tests.
        if std::env::var_os("DESKTOP_CARDS_SLIDER_TEST").is_none() {
            let dir =
                std::env::temp_dir().join(format!("cards-slider-test-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("config.json");
            std::fs::write(
                &path,
                r#"{"theme":"teal","appearance":{"match_wallpaper":false},"future_field":42}"#,
            )
            .unwrap();
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "settings::tests::slider_edits_save_without_mouse_release_and_preserve_other_preferences"])
                .env("DESKTOP_CARDS_SLIDER_TEST", "1").env("DESKTOP_CARDS_CONFIG", &path)
                .status().unwrap();
            let _ = std::fs::remove_dir_all(dir);
            assert!(status.success());
            return;
        }
        let (mut app, _) = Settings::init(Core::default(), Page::Appearance);
        let _ = app.update(Message::AppearanceValue(AppearanceControl::Opacity, 85));
        let stale_generation = app.edit_generation;
        assert!(app.save_at.is_none());
        let _ = app.update(Message::AppearanceValue(AppearanceControl::Corners, 12));
        let _ = app.update(Message::CommitEdits(stale_generation));
        assert_eq!(Config::load().appearance.opacity, 92);
        Config::save_appearance(json!({"border_opacity":35})).unwrap();
        let _ = app.update(Message::SaveAppearance);
        let config = Config::try_load().unwrap();
        assert_eq!(
            (
                config.appearance.opacity,
                config.appearance.corner_radius,
                config.appearance.border_opacity
            ),
            (85, 12, 35)
        );
        assert!(!config.appearance.match_wallpaper);
        assert!(!app.appearance_editing && app.save_at.is_none());
        let _ = app.update(Message::Notice(25));
        let _ = app.update(Message::SaveNotice);
        assert_eq!(Config::load().meeting_notice_minutes, 25);
        let _ = app.update(Message::AppearanceValue(AppearanceControl::Opacity, 90));
        let _ = app.update(Message::Page(Page::Clock));
        assert_eq!(Config::load().appearance.opacity, 90);
        let _ = app.update(Message::Notice(30));
        app.on_app_exit();
        assert_eq!(Config::load().meeting_notice_minutes, 30);
        let raw: serde_json::Value =
            serde_json::from_slice(&std::fs::read(Config::path().unwrap()).unwrap()).unwrap();
        assert_eq!(raw["future_field"], 42);
    }
    #[test]
    fn cosmic_color_matching_preview_only_saves_preferences_and_flushes_drafts() {
        if std::env::var_os("DESKTOP_CARDS_COSMIC_COLORS_TEST").is_none() {
            let dir = std::env::temp_dir()
                .join(format!("cards-cosmic-colors-test-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("config.json");
            std::fs::write(
                &path,
                r#"{"theme":"teal","appearance":{"match_wallpaper":false,"future_tint":0.4},"future_field":42}"#,
            )
            .unwrap();
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "settings::tests::cosmic_color_matching_preview_only_saves_preferences_and_flushes_drafts"])
                .env("DESKTOP_CARDS_COSMIC_COLORS_TEST", "1")
                .env("DESKTOP_CARDS_CONFIG", &path)
                .status()
                .unwrap();
            let _ = std::fs::remove_dir_all(dir);
            assert!(status.success());
            return;
        }
        // Appearance now schedules read-only wallpaper thumbnails. Inspect
        // their actual completion rather than equating any Task with an OS write.
        fn assert_only_backdrop(task: Task<Message>) {
            use cosmic::iced::futures::StreamExt;
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async {
                if let Some(mut stream) = cosmic::iced::runtime::task::into_stream(task) {
                    while let Some(action) = stream.next().await {
                        assert!(
                            matches!(
                                action,
                                cosmic::iced::runtime::Action::Output(cosmic::Action::App(
                                    Message::Profiles(profiles::Message::Backdrop(_, _))
                                ))
                            ),
                            "Preview must only schedule read-only backdrop work"
                        );
                    }
                }
            });
        }
        let path = Config::path().unwrap();
        let (mut app, _) = Settings::init(Core::default(), Page::Appearance);
        assert!(!app.config.appearance.match_cosmic_colors);
        let _ = app.update(Message::AppearanceValue(AppearanceControl::Opacity, 85));
        let task = app.update(Message::MatchCosmicColors(true));
        assert_only_backdrop(task);
        assert!(!app.busy && !app.error);
        assert!(app.config.appearance.match_cosmic_colors);
        assert_eq!(app.config.appearance.opacity, 85);
        assert!(!app.appearance_editing && app.save_at.is_none());
        let _ = app.update(Message::AppearanceValue(AppearanceControl::Corners, 12));
        let task = app.update(Message::MatchCosmicColors(false));
        assert_only_backdrop(task);
        let config = Config::try_load().unwrap();
        assert!(!config.appearance.match_cosmic_colors);
        assert!(!config.appearance.match_wallpaper);
        assert_eq!(config.appearance.opacity, 85);
        assert_eq!(config.appearance.corner_radius, 12);
        assert_eq!(config.theme, "teal");
        let saved = std::fs::read(&path).unwrap();
        let raw: serde_json::Value = serde_json::from_slice(&saved).unwrap();
        assert_eq!(raw["appearance"]["future_tint"], 0.4);
        assert_eq!(raw["future_field"], 42);
        app.busy = true;
        assert_eq!(app.update(Message::MatchCosmicColors(true)).units(), 0);
        assert_eq!(std::fs::read(&path).unwrap(), saved);
        app.busy = false;
        let _ = app.update(Message::AppearanceValue(AppearanceControl::Opacity, 88));
        std::fs::write(&path, "{").unwrap();
        assert_eq!(app.update(Message::MatchCosmicColors(true)).units(), 0);
        assert!(app.error);
        assert!(!app.busy);
        assert!(!app.config.appearance.match_cosmic_colors);
    }

    #[test]
    fn graphical_pages_reconcile_with_settings_and_search_changes() {
        let (mut app, _) = Settings::init(Core::default(), Page::Appearance);
        let mut tree = Tree::new(app.settings_view().as_widget());
        for theme in ["lavender", "amber", "teal"] {
            app.config.theme = theme.into();
            for page in Page::ALL {
                app.page = page;
                for (today, tomorrow) in
                    [(true, false), (true, true), (false, true), (false, false)]
                {
                    app.config.calendar_show_today = today;
                    app.config.calendar_show_tomorrow = tomorrow;
                    tree.diff(app.settings_view().as_widget_mut());
                }
            }
        }
        app.page = Page::Weather;
        app.cities = vec![City {
            name: "Example city".into(),
            admin1: "Region".into(),
            country: "Country".into(),
            latitude: 1.,
            longitude: 2.,
            timezone: None,
        }];
        tree.diff(app.settings_view().as_widget_mut());
        app.cities.clear();
        app.city_search.searched = true;
        tree.diff(app.settings_view().as_widget_mut());
        app.page = Page::General;
        app.restore_confirm = true;
        tree.diff(app.settings_view().as_widget_mut());
        app.page = Page::Projects;
        app.config.project_roots.clear();
        tree.diff(app.settings_view().as_widget_mut());
    }
    #[test]
    fn stale_city_results_do_not_replace_a_new_query() {
        let (mut app, _) = Settings::init(Core::default(), Page::Weather);
        app.city_search.generation = 4;
        app.city_search.searching = true;
        let _ = app.update(Message::SearchCity);
        assert_eq!(
            app.city_search.generation, 4,
            "Enter must not start a duplicate search"
        );
        let _ = app.update(Message::Cities(
            3,
            Ok(vec![City {
                name: "Wrong city".into(),
                admin1: String::new(),
                country: String::new(),
                latitude: 0.,
                longitude: 0.,
                timezone: None,
            }]),
        ));
        assert!(app.cities.is_empty());
        assert!(app.city_search.searching);
        let _ = app.update(Message::Cities(4, Ok(Vec::new())));
        assert!(!app.city_search.searching);
        assert!(app.city_search.searched);
    }

    #[test]
    fn compact_city_cancel_ignores_late_results_and_preview_does_not_write() {
        if desktop_test_child(
            "compact_city_cancel_ignores_late_results_and_preview_does_not_write",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let before = raw_preferences();
        let (mut app, _) = Settings::init(Core::default(), Page::Weather);
        let _ = app.update(Message::EditCity(true));
        let _ = app.update(Message::CityInput("Zagreb".into()));
        assert!(app.city_editing);
        let _ = app.city_search.begin(app.city_search.generation);
        let request = app.city_search.generation;
        let _ = app.update(Message::EditCity(false));
        let _ = app.update(Message::Cities(
            request,
            Ok(vec![City {
                name: "Zagreb".into(),
                admin1: String::new(),
                country: "Croatia".into(),
                latitude: 45.8,
                longitude: 15.9,
                timezone: None,
            }]),
        ));
        assert!(!app.city_editing && !app.city_search.searching);
        assert!(app.cities.is_empty() && app.city_search.deadline.is_none());
        assert_eq!(app.update(Message::Preview).units(), 0);
        assert_eq!(raw_preferences(), before);
    }

    #[test]
    fn combined_tomorrow_preserves_density_and_separate_days_through_save_and_undo() {
        if desktop_test_child(
            "combined_tomorrow_preserves_density_and_separate_days_through_save_and_undo",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let (mut app, _) = Settings::init(Core::default(), Page::Calendar);
        let _ = app.update(Message::Widget(Widget::Glance, true));
        let before = app.config.clone();
        let _ = app.update(Message::GlanceTomorrow(true));
        assert_eq!(app.config.glance.density, GlanceDensity::Compact);
        assert!(app.config.glance.show_tomorrow);
        let saved = Config::try_load().unwrap();
        assert_eq!(saved.glance.density, GlanceDensity::Compact);
        assert!(saved.glance.show_tomorrow);
        assert_eq!(app.config.calendar_show_today, before.calendar_show_today);
        assert_eq!(
            app.config.calendar_show_tomorrow,
            before.calendar_show_tomorrow
        );
        let _ = app.update(Message::UndoPreferences);
        assert_eq!(app.config.glance, before.glance);
        assert_eq!(Config::try_load().unwrap().glance, before.glance);
        let _ = app.update(Message::GlanceTomorrow(true));
        Config::save_glance(json!({"density":"comfortable"})).unwrap();
        let _ = app.update(Message::UndoPreferences);
        let saved = Config::try_load().unwrap();
        assert!(!saved.glance.show_tomorrow);
        assert_eq!(
            saved.glance.density,
            GlanceDensity::Comfortable,
            "Undo of Tomorrow does not own a later density change"
        );
        let _ = app.update(Message::Widget(Widget::Glance, false));
        assert_eq!(app.config.calendar_show_today, before.calendar_show_today);
        assert_eq!(
            app.config.calendar_show_tomorrow,
            before.calendar_show_tomorrow
        );
    }
    #[test]
    fn calendar_display_switches_show_save_and_undo_one_at_a_time() {
        if desktop_test_child(
            "calendar_display_switches_show_save_and_undo_one_at_a_time",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let (mut app, _) = Settings::init(Core::default(), Page::Calendar);
        // Tall enough to show both groups in the capture.
        let size = Size::new(1024., 1500.);
        let _ = app.update(Message::Resized(size));
        app.calendar.connection.backend = crate::calendar::Backend::Google;
        app.calendar.connection.account = "demo@example.com".into();
        app.calendar.loading = false;
        let mut native = crate::native_test::Native::new(size);
        let shown = native.all_text(app.settings_view());
        for title in [
            "What to show",
            "Days shown",
            "All-day events",
            "Hide finished events",
            "Show event location",
            "Hide event details",
            "How it looks",
            "Calendar colors",
            "Highlight meetings",
        ] {
            assert!(
                shown.iter().any(|t| t == title),
                "{title} on the Calendar page"
            );
        }
        native.capture(
            app.settings_view(),
            &window_style::current(&app.config),
            "calendar-display-settings",
        );
        let value = |c: &Config, key: &str| -> bool {
            serde_json::to_value(c).unwrap()[key].as_bool().unwrap()
        };
        for (n, key) in CALENDAR_OPTIONS.into_iter().enumerate() {
            let before = value(&Config::try_load().unwrap(), key);
            let _ = app.update(Message::CalendarOption(key, !before));
            assert!(!app.error, "{key}: {}", app.status);
            assert_eq!(value(&app.config, key), !before, "{key}");
            assert_eq!(value(&Config::try_load().unwrap(), key), !before, "{key}");
            // A later change elsewhere is not this switch's to undo.
            let notice = 20 + n as i64;
            Config::save_changes(json!({ "meeting_notice_minutes": notice })).unwrap();
            let _ = app.update(Message::UndoPreferences);
            assert!(!app.error, "{key}: {}", app.status);
            let saved = Config::try_load().unwrap();
            assert_eq!(value(&saved, key), before, "Undo restores {key}");
            assert_eq!(saved.meeting_notice_minutes, notice, "{key}");
        }
        // Only the Calendar display switches are written this way.
        let bytes = std::fs::read(Config::path().unwrap()).unwrap();
        let _ = app.update(Message::CalendarOption("onboarded", true));
        assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), bytes);
        // One Days shown choice writes all three range settings, and one
        // Undo puts all three back.
        for (index, label) in CALENDAR_DAY_LABELS.into_iter().enumerate() {
            let before = Config::try_load().unwrap();
            let _ = app.update(Message::CalendarDays(index));
            assert!(!app.error, "{label}: {}", app.status);
            let saved = Config::try_load().unwrap();
            assert_eq!(calendar_days_index(&saved), index, "{label}");
            assert_eq!(
                (saved.calendar_show_today, saved.calendar_show_tomorrow, saved.calendar_show_week),
                CALENDAR_DAYS[index],
                "{label}"
            );
            if calendar_days_index(&before) != index {
                let _ = app.update(Message::UndoPreferences);
                let undone = Config::try_load().unwrap();
                assert_eq!(
                    (undone.calendar_show_today, undone.calendar_show_tomorrow, undone.calendar_show_week),
                    (before.calendar_show_today, before.calendar_show_tomorrow, before.calendar_show_week),
                    "Undo restores the range before {label}"
                );
                let _ = app.update(Message::CalendarDays(index));
            }
        }
        // Neither day on reads as Today, which the menu can then fix.
        let mut neither = Config::default();
        neither.calendar_show_today = false;
        neither.calendar_show_tomorrow = false;
        assert_eq!(calendar_days_index(&neither), 0);
        let bytes = std::fs::read(Config::path().unwrap()).unwrap();
        let _ = app.update(Message::CalendarDays(CALENDAR_DAYS.len()));
        assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), bytes);
    }
    #[test]
    fn compact_tomorrow_native_controls_persist_from_both_settings_pages() {
        if desktop_test_child(
            "compact_tomorrow_native_controls_persist_from_both_settings_pages",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::native_test::Native;
        use cosmic::iced::{Event, mouse};
        fn click(app: &mut Settings, native: &mut Native, id: &str) {
            let bounds = native_reveal(app, native, id);
            assert!(
                bounds.x >= 184.
                    && bounds.y >= 0.
                    && bounds.x + bounds.width <= native.size.width
                    && bounds.y + bounds.height <= native.size.height - 1.,
                "{id} must fit: {bounds:?} in {:?}",
                native.size
            );
            for input in [
                mouse::Event::CursorMoved {
                    position: bounds.center(),
                },
                mouse::Event::ButtonPressed(mouse::Button::Left),
                mouse::Event::ButtonReleased(mouse::Button::Left),
            ] {
                for message in native
                    .event(app.settings_view(), Event::Mouse(input), bounds.center())
                    .0
                {
                    let _ = app.update(message);
                }
            }
        }
        for size in [Size::new(820., 600.), Size::new(1024., 720.)] {
            for page in [Page::Glance, Page::Calendar] {
                Config::save_changes(json!({
                    "glance":{"enabled":true,"initialized":true,"density":"compact","show_calendar":true,"show_tomorrow":false},
                    "calendar_show_today":false,"calendar_show_tomorrow":true,
                    "setup_dismissed":true
                })).unwrap();
                let (mut app, _) = Settings::init(Core::default(), page);
                let _ = app.update(Message::Resized(size));
                app.calendar.connection.backend = crate::calendar::Backend::Google;
                app.calendar.connection.account = "demo@example.com".into();
                app.calendar.connection.calendar_name = "Work".into();
                app.calendar.loading = false;
                let mut native = Native::new(size);
                click(&mut app, &mut native, "glance-tomorrow");
                let saved = Config::try_load().unwrap();
                assert!(saved.glance.show_tomorrow);
                assert_eq!(saved.glance.density, GlanceDensity::Compact);
                assert!(!saved.calendar_show_today && saved.calendar_show_tomorrow);
                native.capture(
                    app.settings_view(),
                    &window_style::current(&app.config),
                    &format!("refined-{}-tomorrow-{}", page.key(), size.width),
                );
                click(&mut app, &mut native, "settings-undo");
                assert!(!Config::try_load().unwrap().glance.show_tomorrow);
                assert_eq!(app.config.glance.density, GlanceDensity::Compact);
            }
        }
    }

    #[test]
    fn refined_settings_native_help_and_pages_preserve_preferences() {
        if desktop_test_child(
            "refined_settings_native_help_and_pages_preserve_preferences",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::native_test::Native;
        use cosmic::iced::{Event, mouse};
        Config::save_changes(json!({
            "location":{"name":"Zagreb","latitude":45.8,"longitude":15.9},
            "setup_dismissed":true,
            "glance":{"enabled":true,"initialized":true,"density":"compact","show_tomorrow":true},
            "clock":{"alignment":"left"}
        }))
        .unwrap();
        let preferences = raw_preferences();
        for size in [Size::new(820., 600.), Size::new(1024., 720.)] {
            for page in [
                Page::Overview,
                Page::Widgets,
                Page::Glance,
                Page::Calendar,
                Page::Clock,
                Page::Weather,
                Page::Devbox,
                Page::Appearance,
                Page::General,
                Page::DesktopAppearance,
                Page::DesktopWindows,
                Page::DesktopWorkspaces,
                Page::DesktopMotion,
                Page::DesktopDock,
                Page::DesktopProfiles,
                Page::DesktopShortcuts,
                Page::DesktopAutomation,
            ] {
                let (mut app, _) = Settings::init(Core::default(), page);
                let _ = app.update(Message::Resized(size));
                app.calendar.connection.backend = crate::calendar::Backend::Google;
                app.calendar.connection.account = "demo@example.com".into();
                app.calendar.connection.calendar_name = "Work".into();
                app.calendar.loading = false;
                app.service_known = true;
                app.service.running = true;
                let mut native = Native::new(size);
                native.capture(
                    app.settings_view(),
                    &window_style::current(&app.config),
                    &format!("refined-{}-{}", page.key(), size.width),
                );
                if page == Page::Devbox {
                    let bounds = native_reveal(&app, &mut native, "devbox-details-memory");
                    for input in [
                        mouse::Event::CursorMoved {
                            position: bounds.center(),
                        },
                        mouse::Event::ButtonPressed(mouse::Button::Left),
                        mouse::Event::ButtonReleased(mouse::Button::Left),
                    ] {
                        for message in native
                            .event(app.settings_view(), Event::Mouse(input), bounds.center())
                            .0
                        {
                            let _ = app.update(message);
                        }
                    }
                    assert!(app.devbox_details.contains(&DevboxSection::Memory));
                    native.capture(
                        app.settings_view(),
                        &window_style::current(&app.config),
                        &format!("refined-devbox-details-{}", size.width),
                    );
                }
                if page == Page::Glance {
                    // Hover help tips were removed in the redesign; the open
                    // explanation (calendar account) still closes on leaving.
                    let _ = app.update(Message::ToggleHelp("calendar-account"));
                    assert!(app.help_open.is_some());
                    let _ = app.update(Message::Page(Page::Widgets));
                    assert!(app.help_open.is_none(), "Help closes when leaving its page");
                }
                assert_eq!(
                    raw_preferences(),
                    preferences,
                    "Inspecting {page:?} must not save"
                );
            }
        }
    }

    #[test]
    fn project_folder_validation_rejects_files_and_accepts_existing_directories() {
        assert!(normalize_folder("").is_err());
        assert!(normalize_folder("/this-folder-does-not-exist-desktop-cards").is_err());
        assert!(normalize_folder(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).is_err());
        assert_eq!(
            normalize_folder(env!("CARGO_MANIFEST_DIR")).unwrap(),
            env!("CARGO_MANIFEST_DIR")
        );
    }

    fn fixture_user(root: &std::path::Path, namespace: &str, key: &str) -> Option<String> {
        std::fs::read_to_string(
            root.join("cosmic-root/config/cosmic")
                .join(namespace)
                .join(if namespace.contains("CosmicTheme") {
                    "v2"
                } else {
                    "v1"
                })
                .join(key),
        )
        .ok()
    }

    /// Windows and Workspaces through Settings messages: drafts survive
    /// navigation; an outside change conflicts without losing the other
    /// edits or the earlier Undo; Undo routes to the page that owns the
    /// latest change; a pending recovery holds every page.
    #[test]
    fn workflow_conflict_keeps_draft_and_prior_undo() {
        if desktop_test_child(
            "workflow_conflict_keeps_draft_and_prior_undo",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use desktop::Message as Dock;
        let (mut app, _) = Settings::init(Core::default(), Page::DesktopDock);
        let _ = app.update(Message::DesktopEditor(Dock::Anchor(
            crate::desktop::panels::Anchor::Left,
        )));
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let prior = store.latest_change().unwrap().unwrap();
        let key =
            crate::desktop::ConfigKey::new("com.system76.CosmicPanel.Dock", 1, "opacity").unwrap();
        let _ = app.update(Message::DesktopEditor(Dock::Opacity(75)));
        let path = store.user_path(&key);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "0.81").unwrap();
        let _ = app.update(Message::DesktopEditor(Dock::Apply));
        assert!(matches!(
            app.desktop.notice,
            Some(desktop::Notice::Error(_))
        ));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "0.81");
        assert_eq!(store.latest_change().unwrap().unwrap().id, prior.id);
        let _ = app.update(Message::DesktopEditor(Dock::UseCurrent));
        let _ = app.update(Message::DesktopEditor(Dock::Opacity(72)));
        let _ = app.update(Message::DesktopEditor(Dock::Apply));
        assert!(!app.desktop.dirty());
        assert_ne!(store.latest_change().unwrap().unwrap().id, prior.id);
        let _ = app.update(Message::Page(Page::Overview));
        let _ = app.update(Message::UndoDesktop);
        assert_eq!(std::fs::read_to_string(path).unwrap(), "0.81");
        assert_eq!(raw_preferences()["future_field"], 42);
    }

    /// Floating apps and Shortcuts through Settings messages: opening writes
    /// nothing; forms and drafts survive navigation; each page owns its
    /// Undo, also after reopening, and links to the other's; a pending
    /// recovery holds both; unrelated drafts stay.
    #[test]
    fn floating_apps_and_shortcuts_own_undo_and_keep_drafts() {
        if desktop_test_child(
            "floating_apps_and_shortcuts_own_undo_and_keep_drafts",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::shortcuts::NAMESPACE as KEYS;
        use crate::desktop::window_rules::NAMESPACE as RULES;
        use shortcuts::Message as Keys;
        use window_rules::Message as Rules;
        let root = isolated_root();
        let fixture = root.join("cosmic-root");
        let live = live_tree(&root);
        std::fs::create_dir_all(fixture.join("applications")).unwrap();
        std::fs::write(
            fixture.join("applications/org.example.Notes.desktop"),
            "[Desktop Entry]\nType=Application\nName=Notes\nExec=sentinel-never-run\n",
        )
        .unwrap();
        seed(
            &fixture.join("system/cosmic"),
            &[(
                KEYS,
                "defaults",
                r#"{(modifiers: [Super], key: "t"): System(Terminal)}"#,
            )],
        );
        let (mut app, _) = Settings::init(Core::default(), Page::Desktop);
        let files = fixture_files(&fixture);
        let _ = app.update(Message::Page(Page::DesktopWindowRules));
        let _ = app.update(Message::Page(Page::DesktopShortcuts));
        assert_eq!(
            fixture_files(&fixture),
            files,
            "opening pages writes nothing"
        );
        assert_eq!(
            Page::parse("desktop-window-rules"),
            Page::DesktopWindowRules
        );
        assert_eq!(Page::parse("desktop-shortcuts"), Page::DesktopShortcuts);
        // Shortcuts is reached through Windows.
        assert_eq!(Page::DesktopShortcuts.nav(), Page::DesktopWindows);

        // An unrelated Workspaces draft stays through everything below.
        let _ = app.update(Message::Page(Page::DesktopWorkspaces));
        let _ = app.update(Message::Workspaces(workspaces::Message::Wraparound(false)));

        // A half-typed form survives a visit elsewhere and holds Apply back.
        let _ = app.update(Message::Page(Page::DesktopWindowRules));
        let _ = app.update(Message::WindowRules(Rules::Add));
        let _ = app.update(Message::WindowRules(Rules::Picker(true)));
        let _ = app.update(Message::WindowRules(Rules::Pick(
            "org.example.Notes".into(),
        )));
        let _ = app.update(Message::Page(Page::DesktopShortcuts));
        let _ = app.update(Message::Page(Page::DesktopWindowRules));
        let form = app.window_rules.form.clone().expect("form kept");
        assert_eq!(form.app_id, "org.example.Notes");
        assert!(!app.window_rules.can_apply());
        let _ = app.update(Message::WindowRules(Rules::Save));
        let _ = app.update(Message::Page(Page::DesktopWorkspaces));
        let _ = app.update(Message::Page(Page::DesktopWindowRules));
        assert!(!app.window_rules.dirty(), "draft kept across pages");
        let _ = app.update(Message::WindowRules(Rules::Apply));
        assert!(
            fixture_user(&root, RULES, "tiling_exception_custom")
                .unwrap()
                .contains("Notes")
        );
        assert!(
            !app.workspaces.dirty(),
            "the unrelated Workspaces draft stays"
        );

        // Reopened after a restart, Floating apps still owns the Undo.
        let (mut app, _) = Settings::init(Core::default(), Page::DesktopWindowRules);
        assert!(
            app.window_rules.can_undo(),
            "{:?}",
            app.window_rules.notice()
        );
        let _ = app.update(Message::WindowRules(Rules::Undo));
        assert_eq!(fixture_user(&root, RULES, "tiling_exception_custom"), None);

        // Shortcuts makes the next change; Floating apps links there.
        let _ = app.update(Message::Page(Page::DesktopShortcuts));
        let _ = app.update(Message::Shortcuts(Keys::Add));
        let _ = app.update(Message::Shortcuts(Keys::Name("Notes".into())));
        let _ = app.update(Message::Shortcuts(Keys::Combo("Super+Alt+N".into())));
        let _ = app.update(Message::Shortcuts(Keys::Command("sentinel-notes".into())));
        let _ = app.update(Message::Page(Page::DesktopWindowRules));
        let _ = app.update(Message::Page(Page::DesktopShortcuts));
        assert!(app.shortcuts.form.is_some(), "form kept");
        let _ = app.update(Message::Shortcuts(Keys::Save));
        let _ = app.update(Message::Shortcuts(Keys::Apply));
        assert!(app.shortcuts.can_undo(), "{:?}", app.shortcuts.notice());
        let _ = app.update(Message::Page(Page::DesktopWindowRules));
        assert!(!app.window_rules.can_undo());
        let (owner, _) = app.window_rules.elsewhere().unwrap().clone();
        assert_eq!(recovery::owner_page(owner), Page::DesktopShortcuts);
        let (mut app, _) = Settings::init(Core::default(), Page::DesktopShortcuts);
        assert!(app.shortcuts.can_undo(), "Undo after reopening");

        // A pending recovery holds both pages.
        std::fs::write(
            fixture.join("state/desktop-journal.json"),
            r#"{"format":"desktop-cards-journal","version":1,"id":"x","operation":"apply","created":"","entries":[]}"#,
        )
        .unwrap();
        let _ = app.update(Message::Shortcuts(Keys::Refresh));
        assert!(app.shortcuts.recovery().is_some() && !app.shortcuts.can_undo());
        let _ = app.update(Message::Page(Page::DesktopWindowRules));
        let _ = app.update(Message::WindowRules(Rules::Add));
        let _ = app.update(Message::WindowRules(Rules::AppId("x.y".into())));
        let _ = app.update(Message::WindowRules(Rules::Save));
        assert!(!app.window_rules.dirty() && !app.window_rules.can_apply());
        let _ = app.update(Message::WindowRules(Rules::KeepRecovery));
        let _ = app.update(Message::Page(Page::DesktopShortcuts));
        let _ = app.update(Message::Shortcuts(Keys::Undo));
        assert_eq!(
            fixture_user(&root, KEYS, "custom"),
            None,
            "absence restored"
        );
        assert!(!root.join("sentinel-notes").exists());
        assert_eq!(live_tree(&root), live, "the live desktop is never touched");
    }

    /// Non-overlapping drafts survive other pages' Apply; Window gaps and
    /// System appearance edits of the same theme hold back each other's
    /// Apply and Undo with a way to the other page; Profiles count gap
    /// drafts as Appearance and wait for Windows and Workspaces drafts,
    /// including Undo with no profile selected.
    #[test]
    fn drafts_survive_or_explain_overlap() {
        if desktop_test_child(
            "drafts_survive_or_explain_overlap",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::appearance::{ColorRole, ThemeVariant};
        use system_appearance::Message as Look;
        let (mut app, _) = Settings::init(Core::default(), Page::DesktopAppearance);
        send_settings(
            &mut app,
            Message::SystemAppearance(Look::HexInput(ColorRole::Accent, "#123456".into())),
        );
        send_settings(&mut app, Message::Page(Page::DesktopWindows));
        send_settings(
            &mut app,
            Message::Windows(windows::Message::Flag(
                crate::desktop::windows::Behavior::FocusFollowsCursor,
                true,
            )),
        );
        assert!(!app.windows.dirty());
        send_settings(&mut app, Message::Page(Page::DesktopAppearance));
        assert_eq!(
            app.system_appearance.hex_text(ColorRole::Accent),
            Some("#123456")
        );
        send_settings(
            &mut app,
            Message::SystemAppearance(Look::HexSubmit(ColorRole::Accent)),
        );
        assert!(!app.system_appearance.dirty());
        let color = app
            .system_appearance
            .draft()
            .unwrap()
            .color(ThemeVariant::Dark, ColorRole::Accent);
        send_settings(&mut app, Message::Page(Page::DesktopDock));
        send_settings(
            &mut app,
            Message::DesktopEditor(desktop::Message::Opacity(78)),
        );
        send_settings(&mut app, Message::DesktopEditor(desktop::Message::Apply));
        send_settings(&mut app, Message::Page(Page::Themes));
        send_settings(
            &mut app,
            Message::Profiles(profiles::Message::Select(profiles::Selection::Preset(
                "theme-outline",
            ))),
        );
        for job in app.profiles.take_theme_jobs() {
            send_settings(&mut app, Message::Profiles(job.run()));
        }
        assert!(app.profile_waits().is_empty());
        send_settings(&mut app, Message::Profiles(profiles::Message::Apply));
        assert!(matches!(
            app.profiles.selection(),
            profiles::Selection::Current
        ));
        assert_eq!(
            app.system_appearance
                .draft()
                .unwrap()
                .color(ThemeVariant::Dark, ColorRole::Accent),
            color,
            "explicit native accent survives a theme"
        );
        assert_eq!(raw_preferences()["future_field"], 42);
    }

    #[test]
    fn customization_native_finish_links_and_workspace_editor() {
        if desktop_test_child(
            "customization_native_finish_links_and_workspace_editor",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let (mut app, initial) = Settings::init(Core::default(), Page::Music);
        settle_settings(&mut app, initial);
        send_settings(
            &mut app,
            Message::Rain(rain::Edit::OpenWidgetFinish(Widget::Music)),
        );
        drive_wallpaper(&mut app);
        let mut prefs = Config::load().rain;
        prefs.enabled = true;
        prefs.effect = crate::rain::Effect::Lens;
        prefs.glass = Some(crate::rain::Glass::default().preset(crate::rain::GlassMode::Frosted));
        send_settings(&mut app, Message::Rain(rain::Edit::Set(prefs)));
        drive_wallpaper(&mut app);
        send_settings(
            &mut app,
            Message::Rain(rain::Edit::FinishName("Evening frost".into())),
        );
        send_settings(
            &mut app,
            Message::Rain(rain::Edit::StoreFinish { copy: true }),
        );
        drive_wallpaper(&mut app);
        let id = *Config::load()
            .rain
            .finishes
            .entries
            .keys()
            .next()
            .expect("saved finish");
        send_settings(
            &mut app,
            Message::Rain(rain::Edit::LinkFinish(Widget::Music, Some(id))),
        );
        drive_wallpaper(&mut app);
        assert_eq!(Config::load().rain.finishes.links[&Widget::Music], id);
        let size = Size::new(1000., 930.);
        send_settings(&mut app, Message::Resized(size));
        if std::env::var_os("DESKTOP_CARDS_LAYOUT_EVIDENCE").is_some() {
            let mut native = crate::native_test::Native::with_backend(size, "wgpu");
            native.capture(
                app.settings_view(),
                &window_style::current(&app.config),
                "glass-library",
            );
        }
        send_settings(&mut app, Message::Rain(rain::Edit::RemoveFinish));
        assert!(Config::load().rain.finishes.entries.contains_key(&id));
        send_settings(&mut app, Message::Rain(rain::Edit::RemoveFinish));
        drive_wallpaper(&mut app);
        assert!(Config::load().rain.finishes.links.is_empty());
        send_settings(&mut app, Message::UndoDesktop);
        drive_wallpaper(&mut app);
        assert_eq!(
            Config::load().rain.finishes.links.get(&Widget::Music),
            Some(&id)
        );

        use crate::desktop::profiles::{Profile, ProfileLibrary};
        use workspace_launch::Edit as W;
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let appdir = store.fixture_root().unwrap().join("applications");
        std::fs::create_dir_all(&appdir).unwrap();
        for (id, name, icon) in [
            (
                "org.example.Editor",
                "Text Editor",
                "accessories-text-editor",
            ),
            ("org.example.Files", "Files", "system-file-manager"),
        ] {
            std::fs::write(
                appdir.join(format!("{id}.desktop")),
                format!("[Desktop Entry]\nType=Application\nName={name}\nIcon={icon}\nExec=true\n"),
            )
            .unwrap();
        }
        let mut profile = Profile::new("Writing").unwrap();
        profile.widget_style = Some(json!({"appearance":{"opacity":65}}));
        let lib = ProfileLibrary::new(&store);
        let id = lib.create(&profile).unwrap();
        send_settings(&mut app, Message::Page(Page::DesktopProfiles));
        send_settings(
            &mut app,
            Message::Profiles(profiles::Message::Select(profiles::Selection::Saved(
                id.clone(),
            ))),
        );
        send_settings(&mut app, Message::LaunchWorkspace(W::Manage(id.clone())));
        send_settings(
            &mut app,
            Message::LaunchWorkspace(W::Toggle("org.example.Editor".into())),
        );
        send_settings(
            &mut app,
            Message::LaunchWorkspace(W::Toggle("org.example.Files".into())),
        );
        if std::env::var_os("DESKTOP_CARDS_LAYOUT_EVIDENCE").is_some() {
            let mut native = crate::native_test::Native::new(Size::new(570., 350.));
            native.capture(
                app.workspace_apps(&id, &profile),
                &window_style::current(&app.config),
                "workspace-apps",
            );
        }
        send_settings(&mut app, Message::LaunchWorkspace(W::Save));
        assert_eq!(
            lib.load(&id).unwrap().workspace_apps,
            ["org.example.Editor", "org.example.Files"]
        );
    }

    #[test]
    fn widget_glass_editor_previews_saves_and_undoes_a_finish() {
        if desktop_test_child(
            "widget_glass_editor_previews_saves_and_undoes_a_finish",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::rain::GlassMode;
        let (mut app, initial) = Settings::init(Core::default(), Page::Appearance);
        settle_settings(&mut app, initial);
        let before = Config::load().rain;
        send_settings(&mut app, Message::SearchResult(navigation::WIDGET_GLASS));
        drive_wallpaper(&mut app);
        assert!(app.rain.glass_editor);
        assert_eq!(Config::load().rain, before);
        let size = Size::new(980., 810.);
        send_settings(&mut app, Message::Resized(size));
        let mut native = crate::native_test::Native::with_backend(size, "wgpu");
        native_click(&mut app, &mut native, "widget-glass-frosted");
        drive_wallpaper(&mut app);
        let saved = Config::load().rain;
        let recent = crate::desktop::DesktopStore::from_env()
            .unwrap()
            .recent_changes()
            .unwrap();
        let entry = recent
            .entries
            .iter()
            .find(|entry| Some(&entry.id) == recent.undo_id.as_ref())
            .unwrap();
        assert!(entry.is_widget_glass(), "{entry:?}");
        assert_eq!(support::change_page(entry), Page::WeatherEffects);
        let glass = saved.active_glass().expect("picked Frosted");
        assert_eq!(glass.mode, GlassMode::Frosted);
        assert!(glass.color.is_none() && glass.tint > 0);
        assert!(glass.blur > 0);
        native.scroll(app.settings_view(), "settings-content", -10000.);
        native.capture(
            app.settings_view(),
            &window_style::current(&app.config),
            "widget-glass-editor",
        );
        native_click(&mut app, &mut native, "customize-widget-glass");
        native_click(&mut app, &mut native, "widget-glass-tab-tint");
        native_click(&mut app, &mut native, "glass-tint-color");
        send_settings(
            &mut app,
            Message::ColorWell(color_well::Message::Pick([0.8, 0.2, 0.6])),
        );
        drive_wallpaper(&mut app);
        let dyed = Config::load().rain.active_glass().unwrap();
        assert_eq!(dyed.color, Some([204, 51, 153]));
        assert!(dyed.tint > 0);
        native.capture(
            app.settings_view(),
            &window_style::current(&app.config),
            "widget-glass-tint",
        );
        native_click(&mut app, &mut native, "glass-tint-theme");
        drive_wallpaper(&mut app);
        assert_eq!(Config::load().rain, saved);
        send_settings(&mut app, Message::UndoDesktop);
        assert_eq!(Config::load().rain.active_glass(), Some(dyed));
        send_settings(&mut app, Message::UndoDesktop);
        assert_eq!(Config::load().rain, saved);
        native_click(&mut app, &mut native, "widget-glass-tab-shape");
        let mut custom = saved.clone();
        let g = custom.glass.as_mut().unwrap();
        g.radius = Some(0);
        g.blur = 29;
        send_settings(&mut app, Message::Rain(rain::Edit::Draft(custom.clone())));
        assert_eq!(Config::load().rain, saved);
        send_settings(&mut app, Message::Rain(rain::Edit::Commit));
        drive_wallpaper(&mut app);
        assert_eq!(Config::load().rain, custom);
        assert_eq!(crate::widget_style::corner_radius(&Config::load()), 0.);
        send_settings(&mut app, Message::UndoDesktop);
        assert_eq!(Config::load().rain, saved);
        send_settings(&mut app, Message::UndoDesktop);
        assert_eq!(Config::load().rain, before);
    }

    #[test]
    fn rain_native_settings_preview_commit_undo_and_clipping() {
        if desktop_test_child(
            "rain_native_settings_preview_commit_undo_and_clipping",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::wallpaper::{BgEntry, BgSource, WallpaperDraft, shared_key};
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let path = store.user_path(&shared_key());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            path,
            ron::to_string(&BgEntry::new(
                "all",
                BgSource::Path(
                    concat!(
                        env!("CARGO_MANIFEST_DIR"),
                        "/assets/looks/evening-wallpaper.jpg"
                    )
                    .into(),
                ),
            ))
            .unwrap(),
        )
        .unwrap();
        let paper_before = store.load(&WallpaperDraft::keys()).unwrap();
        let raw_before = raw_preferences();
        for size in [Size::new(820., 600.), Size::new(1280., 800.)] {
            let (mut app, initial) = Settings::init(Core::default(), Page::WeatherEffects);
            settle_settings(&mut app, initial);
            drive_wallpaper(&mut app);
            send_settings(&mut app, Message::Resized(size));
            app.rain.lifecycle = crate::rain::lifecycle::State {
                ready: true,
                ..Default::default()
            };
            let mut native = crate::native_test::Native::with_backend(size, "wgpu");
            // There is no separate Try button: choosing an effect applies it
            // as one recoverable wallpaper change.
            assert!(!Config::load().rain.enabled);
            native_reveal(&mut app, &mut native, "rain-controls");
            let mut p = app.config.rain.clone();
            p.enabled = true;
            p.mode = crate::rain::Mode::Hybrid;
            send_settings(&mut app, Message::Rain(rain::Edit::Set(p.clone())));
            drive_wallpaper(&mut app);
            assert_eq!(Config::load().rain, p);
            native.scroll(app.settings_view(), "settings-content", -10000.);
            native.capture(
                app.settings_view(),
                &window_style::current(&app.config),
                &format!("rain-settings-{}", size.width),
            );
            // Scrolling the preview partly offscreen must keep GPU viewport/UVs valid.
            native.scroll(app.settings_view(), "settings-content", 170.);
            native.capture(
                app.settings_view(),
                &window_style::current(&app.config),
                &format!("rain-scrolled-{}", size.width),
            );
            native_reveal(&mut app, &mut native, "rain-trails");
            native.capture(
                app.settings_view(),
                &window_style::current(&app.config),
                &format!("rain-trails-{}", size.width),
            );
            native_click(&mut app, &mut native, "rain-adjust");
            native_reveal(&mut app, &mut native, "rain-size");
            native.capture(
                app.settings_view(),
                &window_style::current(&app.config),
                &format!("rain-adjust-{}", size.width),
            );
            p.intensity = 82;
            p.trails = 0;
            send_settings(&mut app, Message::Rain(rain::Edit::Draft(p.clone())));
            // A slider in motion is not saved; finishing it applies.
            assert_ne!(Config::load().rain.intensity, 82);
            assert_ne!(Config::load().rain.trails, 0);
            send_settings(&mut app, Message::Rain(rain::Edit::Commit));
            drive_wallpaper(&mut app);
            assert_eq!(Config::load().rain.intensity, 82);
            assert_eq!(Config::load().rain.trails, 0);
            send_settings(&mut app, Message::UndoDesktop);
            assert_ne!(Config::load().rain.intensity, 82);
            assert_eq!(Config::load().rain.trails, 35);
            send_settings(&mut app, Message::UndoDesktop);
            assert!(!Config::load().rain.enabled);
            assert_eq!(
                raw_preferences().get("future_field"),
                raw_before.get("future_field")
            );
            assert_eq!(
                store.load(&WallpaperDraft::keys()).unwrap(),
                paper_before,
                "rain never replaces native wallpaper ownership"
            );
            for effect in [
                crate::rain::Effect::Snow,
                crate::rain::Effect::Fog,
                crate::rain::Effect::Clouds,
            ] {
                let before = Config::load().rain;
                let mut next = before.clone();
                next.enabled = true;
                next.effect = effect;
                send_settings(&mut app, Message::Rain(rain::Edit::Set(next.clone())));
                drive_wallpaper(&mut app);
                // Choosing an effect applies it at once.
                assert_eq!(Config::load().rain, next);
                app.rain.lifecycle = crate::rain::lifecycle::State {
                    ready: true,
                    ..Default::default()
                };
                native_reveal(
                    &mut app,
                    &mut native,
                    if effect == crate::rain::Effect::Fog {
                        "rain-opacity"
                    } else {
                        "rain-intensity"
                    },
                );
                native.capture(
                    app.settings_view(),
                    &window_style::current(&app.config),
                    &format!("effect-{effect:?}-settings-{}", size.width),
                );
                native_click(
                    &mut app,
                    &mut native,
                    if effect != crate::rain::Effect::Snow {
                        "rain-opacity"
                    } else {
                        "rain-size"
                    },
                );
                drive_wallpaper(&mut app);
                // Each finished slider is one applied step, undone one at a time.
                assert_ne!(Config::load().rain, next);
                assert_eq!(
                    Config::load().rain.intensity,
                    before.intensity,
                    "snow does not overwrite rain settings"
                );
                send_settings(&mut app, Message::UndoDesktop);
                assert_eq!(Config::load().rain, next);
                send_settings(&mut app, Message::UndoDesktop);
                assert_eq!(Config::load().rain, before);
            }
            send_settings(&mut app, Message::Page(Page::Themes));
            assert!(!app.rain.preview);
        }
    }

    /// Runs the Wallpaper page's background work synchronously and hands
    /// the results to the editor, like the app's task runner does (`update`
    /// turns pending work into tasks a test can't run).
    /// The Weather widget's cached reading for the fixture city.
    fn weather_reading(code: u32, at: chrono::DateTime<chrono::Local>) {
        let path = crate::data::WeatherSnapshot::path().unwrap();
        assert!(path.starts_with(isolated_root()));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            path,
            serde_json::to_vec(&json!({
                "location": weather_city(),
                "updated_at": at.to_rfc3339(),
                "weather": {
                    "current": {
                        "temperature_2m": -1.0, "apparent_temperature": -4.0,
                        "weather_code": code, "wind_speed_10m": 9.0,
                        "relative_humidity_2m": 85.0, "dew_point_2m": null, "is_day": 1
                    },
                    "daily": {
                        "time": [at.format("%Y-%m-%d").to_string()],
                        "temperature_2m_max": [1.0], "temperature_2m_min": [-4.0],
                        "weather_code": [code], "precipitation_probability_max": [80.0]
                    }
                }
            }))
            .unwrap(),
        )
        .unwrap();
    }
    fn weather_city() -> serde_json::Value {
        json!({"name": "Weather scene fixture", "latitude": 45.0, "longitude": 16.0})
    }

    /// A wallpaper, the Weather widget on for the fixture city, and moderate
    /// snow observed just now. Nothing is fetched by Settings.
    fn weather_fixture() {
        use crate::desktop::wallpaper::{BgEntry, BgSource, shared_key};
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let path = store.user_path(&shared_key());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            path,
            ron::to_string(&BgEntry::new(
                "all",
                BgSource::Path(
                    concat!(
                        env!("CARGO_MANIFEST_DIR"),
                        "/assets/looks/evening-wallpaper.jpg"
                    )
                    .into(),
                ),
            ))
            .unwrap(),
        )
        .unwrap();
        Config::save_changes(json!({
            "location": weather_city(),
            "enabled_widgets": ["weather"]
        }))
        .unwrap();
        weather_reading(73, chrono::Local::now());
    }

    #[test]
    fn weather_effects_open_from_wallpaper_and_lead_back() {
        if desktop_test_child(
            "weather_effects_open_from_wallpaper_and_lead_back",
            DesktopEnv {
                app_config: true,
                fixture: true,
                icons: Icons::Shown,
                ..Default::default()
            },
        ) {
            return;
        }
        weather_fixture();
        for size in [Size::new(820., 600.), Size::new(1280., 800.)] {
            let (mut app, initial) = Settings::init(Core::default(), Page::DesktopWallpaper);
            settle_settings(&mut app, initial);
            drive_wallpaper(&mut app);
            send_settings(&mut app, Message::Resized(size));
            app.rain.lifecycle = crate::rain::lifecycle::State {
                ready: true,
                ..Default::default()
            };
            let mut native = crate::native_test::Native::with_backend(size, "wgpu");
            // Wallpaper keeps one row for the effects, not their controls.
            assert!(
                native
                    .try_bounds(app.settings_view(), "rain-controls")
                    .is_none()
            );
            native.capture(
                app.settings_view(),
                &window_style::current(&app.config),
                &format!("wallpaper-weather-link-{}", size.width),
            );
            native_click(&mut app, &mut native, "wallpaper-open-weather");
            assert_eq!(app.page, Page::WeatherEffects);
            assert_eq!(
                app.nav_model.active_data::<Page>(),
                Some(&Page::AppearanceMenu)
            );
            native_reveal(&app, &mut native, "rain-controls");
            native.capture(
                app.settings_view(),
                &window_style::current(&app.config),
                &format!("weather-page-{}", size.width),
            );
            // Choosing an effect here applies it, and Undo stays here.
            let before = Config::load().rain;
            let mut effect = before.clone();
            effect.enabled = true;
            send_settings(&mut app, Message::Rain(rain::Edit::Set(effect.clone())));
            drive_wallpaper(&mut app);
            assert_eq!(Config::load().rain, effect);
            assert!(app.owns_latest_change());
            native.scroll(app.settings_view(), "settings-content", -10000.);
            native.capture(
                app.settings_view(),
                &window_style::current(&app.config),
                &format!("weather-page-on-{}", size.width),
            );
            send_settings(&mut app, Message::UndoDesktop);
            assert_eq!(Config::load().rain, before);
            native_click(&mut app, &mut native, "weather-open-wallpaper");
            assert_eq!(app.page, Page::DesktopWallpaper);
        }
    }

    #[test]
    fn weather_scenes_native_toggle_apply_undo_and_status() {
        if desktop_test_child(
            "weather_scenes_native_toggle_apply_undo_and_status",
            DesktopEnv {
                app_config: true,
                fixture: true,
                icons: Icons::Shown,
                ..Default::default()
            },
        ) {
            return;
        }
        weather_fixture();
        let raw_before = raw_preferences();
        let snowing = format!(
            "{}: snow at 70% of your density",
            crate::data::weather_description(73)
        );
        for size in [Size::new(820., 600.), Size::new(1280., 800.)] {
            let (mut app, initial) = Settings::init(Core::default(), Page::WeatherEffects);
            settle_settings(&mut app, initial);
            drive_wallpaper(&mut app);
            send_settings(&mut app, Message::Resized(size));
            app.rain.lifecycle = crate::rain::lifecycle::State {
                ready: true,
                ..Default::default()
            };
            let mut native = crate::native_test::Native::with_backend(size, "wgpu");
            let before = Config::load().rain;
            assert!(!before.weather && !before.enabled, "off by default");
            native_reveal(&app, &mut native, "rain-weather");
            native.text_bounds(
                app.settings_view(),
                "Rain, snow, fog and cloud shadows follow the Weather widget",
            );
            native.capture(
                app.settings_view(),
                &window_style::current(&app.config),
                &format!("weather-off-{}", size.width),
            );
            // Turning it on is one applied wallpaper change.
            native_click(&mut app, &mut native, "rain-weather");
            drive_wallpaper(&mut app);
            let on = Config::load().rain;
            assert!(on.weather);
            assert_eq!(
                on,
                crate::rain::Preferences {
                    weather: true,
                    ..before.clone()
                },
                "Moving effect is kept as it was"
            );
            app.rain.lifecycle = crate::rain::lifecycle::State {
                ready: true,
                ..Default::default()
            };
            // The state says what plays, and the controls adjust snow.
            native_reveal(&app, &mut native, "rain-weather");
            native.text_bounds(app.settings_view(), &snowing);
            native.text_bounds(app.settings_view(), "Flake size");
            native.bounds(app.settings_view(), "rain-intensity");
            assert!(native.duplicate_ids(app.settings_view()).is_empty());
            assert!(
                native.overflowing_text(app.settings_view()).is_empty(),
                "{:?}",
                native.overflowing_text(app.settings_view())
            );
            for (theme, mode) in [
                (cosmic::Theme::light(), "light"),
                (cosmic::Theme::dark(), "dark"),
            ] {
                native.capture(
                    app.settings_view(),
                    &theme,
                    &format!("weather-on-{}-{mode}", size.width),
                );
            }
            // Adjusting snow while it snows keeps Moving effect as it was.
            let mut denser = on.clone();
            denser.snow.density = 80;
            send_settings(&mut app, Message::Rain(rain::Edit::Set(denser.clone())));
            drive_wallpaper(&mut app);
            assert_eq!(Config::load().rain, denser);
            assert!(!denser.enabled && denser.effect == before.effect);
            send_settings(&mut app, Message::UndoDesktop);
            assert_eq!(Config::load().rain, on);
            // An old reading hands back to Moving effect, and says so. With
            // Moving effect off, it says no effect shows.
            weather_reading(73, chrono::Local::now() - chrono::Duration::hours(5));
            send_settings(&mut app, Message::Tick);
            native_reveal(&app, &mut native, "rain-weather");
            native.text_bounds(
                app.settings_view(),
                "Weather is out of date. No effect shows until it updates.",
            );
            native.capture(
                app.settings_view(),
                &window_style::current(&app.config),
                &format!("weather-stale-{}", size.width),
            );
            weather_reading(73, chrono::Local::now());
            // Liquid motion off still pauses a weather scene, and the line
            // names the switch that did it.
            Config::save_changes(json!({"material_motion": false})).unwrap();
            send_settings(&mut app, Message::Tick);
            // The pause line sits under the controls' last row.
            native_reveal(&app, &mut native, "rain-adjust");
            native.text_bounds(app.settings_view(), "Paused because Liquid motion is off");
            Config::save_changes(json!({"material_motion": true})).unwrap();
            send_settings(&mut app, Message::Tick);
            let paused = |app: &Settings, native: &mut crate::native_test::Native| {
                [
                    "Paused because Liquid motion is off",
                    "Paused while Reduce motion is on",
                ]
                .iter()
                .map(|line| native.text_all(app.settings_view(), line).len())
                .collect::<Vec<_>>()
            };
            assert_eq!(paused(&app, &mut native), [0, 0]);
            // Accessibility › Reduce motion pauses it too, and says so.
            let generation = app.motion_generation;
            send_settings(&mut app, Message::SystemMotion(generation, Some(false)));
            assert_eq!(paused(&app, &mut native), [0, 1]);
            // A setting that can't be read is not Reduce motion.
            send_settings(&mut app, Message::SystemMotion(generation, None));
            assert_eq!(paused(&app, &mut native), [0, 0]);
            // Undo turns it off again, leaving everything else as it was.
            send_settings(&mut app, Message::UndoDesktop);
            assert_eq!(Config::load().rain, before);
            assert_eq!(
                raw_preferences().get("future_field"),
                raw_before.get("future_field")
            );
        }
    }

    /// Match the weather with no city says the Weather widget needs one,
    /// and Choose a city opens the Weather page's city search, focused.
    #[test]
    fn match_the_weather_without_a_city_leads_to_the_city_search() {
        if desktop_test_child(
            "match_the_weather_without_a_city_leads_to_the_city_search",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use cosmic::iced::{Event, mouse};
        weather_fixture();
        Config::save_changes(json!({ "location": null })).unwrap();
        let size = Size::new(820., 600.);
        let (mut app, initial) = Settings::init(Core::default(), Page::WeatherEffects);
        settle_settings(&mut app, initial);
        drive_wallpaper(&mut app);
        send_settings(&mut app, Message::Resized(size));
        assert!(app.config.location.is_none());
        let mut native = crate::native_test::Native::new(size);
        assert!(
            native
                .try_bounds(app.settings_view(), "rain-weather-city")
                .is_none(),
            "only while Match the weather is on"
        );
        native_click(&mut app, &mut native, "rain-weather");
        drive_wallpaper(&mut app);
        assert!(Config::load().rain.weather);
        native_reveal(&app, &mut native, "rain-weather");
        native.text_bounds(app.settings_view(), "The Weather widget needs a city first");
        // Choose a city is the Weather page's city search result.
        let button = native_reveal(&app, &mut native, "rain-weather-city").center();
        let mut sent = Vec::new();
        for event in [
            mouse::Event::CursorMoved { position: button },
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            sent.extend(
                native
                    .event(app.settings_view(), Event::Mouse(event), button)
                    .0,
            );
        }
        let hit = navigation::city_hit();
        assert!(
            matches!(&sent[..], [Message::SearchResult(found)] if *found == hit),
            "{sent:?}"
        );
        native_send(&mut app, &mut native, Message::SearchResult(hit));
        assert_eq!(app.page, Page::Weather);
        // The search field is in view and has the keyboard.
        let field = native.bounds(app.settings_view(), "weather-city");
        let viewport = native.bounds(app.settings_view(), "settings-viewport");
        assert!(
            field.y >= viewport.y && field.y + field.height <= viewport.y + viewport.height,
            "{field:?} in {viewport:?}"
        );
        assert!(
            native
                .focused(app.settings_view())
                .is_some_and(|focus| focus.intersects(&field)),
            "{:?}",
            native.focused(app.settings_view())
        );
        // Back returns to the effects.
        send_settings(&mut app, Message::Back);
        assert_eq!(app.page, Page::WeatherEffects);
    }

    #[test]
    fn weather_strength_and_adjust_native_controls() {
        if desktop_test_child(
            "weather_strength_and_adjust_native_controls",
            DesktopEnv {
                app_config: true,
                fixture: true,
                icons: Icons::Shown,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::rain::Effect;
        use crate::rain::weather::Strength;
        weather_fixture();
        let sky = crate::data::weather_description;
        let ready = crate::rain::lifecycle::State {
            ready: true,
            ..Default::default()
        };
        for size in [Size::new(820., 600.), Size::new(1280., 800.)] {
            let (mut app, initial) = Settings::init(Core::default(), Page::WeatherEffects);
            settle_settings(&mut app, initial);
            drive_wallpaper(&mut app);
            send_settings(&mut app, Message::Resized(size));
            app.rain.lifecycle = ready;
            let mut native = crate::native_test::Native::with_backend(size, "wgpu");
            weather_reading(73, chrono::Local::now());
            let off = Config::load().rain;
            assert!(!off.weather);
            // Off: neither Weather strength nor Adjust shows.
            native_reveal(&app, &mut native, "rain-weather");
            for id in ["rain-weather-strength", "rain-adjusting-snow"] {
                assert!(native.try_bounds(app.settings_view(), id).is_none(), "{id}");
            }
            assert!(
                native
                    .text_all(app.settings_view(), "Weather strength")
                    .is_empty()
            );
            native_click(&mut app, &mut native, "rain-weather");
            drive_wallpaper(&mut app);
            app.rain.lifecycle = ready;
            let on = Config::load().rain;
            assert!(on.weather && on.weather_strength == Strength::Natural);
            assert!(!raw_preferences().to_string().contains("weather_strength"));
            native_reveal(&app, &mut native, "rain-weather-strength");
            native.text_bounds(app.settings_view(), "Weather strength");
            native.text_bounds(app.settings_view(), "Adjust");
            // Each choice is one applied change, worded in the status line.
            for (title, strength, percent) in [
                ("Subtle", Strength::Subtle, 50),
                ("Strong", Strength::Strong, 85),
            ] {
                native_reveal(&app, &mut native, "rain-weather-strength");
                native_click_text(&mut app, &mut native, title);
                drive_wallpaper(&mut app);
                assert_eq!(Config::load().rain.weather_strength, strength);
                assert_eq!(
                    Config::load().rain,
                    crate::rain::Preferences {
                        weather_strength: strength,
                        ..on.clone()
                    }
                );
                native.text_bounds(
                    app.settings_view(),
                    &format!("{}: snow at {percent}% of your density", sky(73)),
                );
            }
            assert_eq!(
                raw_preferences()["rain"]["weather_strength"],
                json!("strong")
            );
            // Undo steps back through them.
            send_settings(&mut app, Message::UndoDesktop);
            assert_eq!(Config::load().rain.weather_strength, Strength::Subtle);
            send_settings(&mut app, Message::UndoDesktop);
            assert_eq!(Config::load().rain, on);
            // The status line names each effect's own slider.
            for (code, line) in [
                (61, format!("{}: rain at 40% of your density", sky(61))),
                (45, format!("{}: fog at 70% of your opacity", sky(45))),
                (
                    2,
                    format!("{}: cloud shadows at 70% of your coverage", sky(2)),
                ),
                (75, format!("{}: snow at your full density", sky(75))),
                (0, format!("{}: no effect", sky(0))),
            ] {
                weather_reading(code, chrono::Local::now());
                send_settings(&mut app, Message::Tick);
                native_reveal(&app, &mut native, "rain-weather");
                native.text_bounds(app.settings_view(), &line);
            }
            weather_reading(73, chrono::Local::now());
            send_settings(&mut app, Message::Tick);
            // Adjust starts on the effect the weather plays.
            native_reveal(&app, &mut native, "rain-adjusting-snow");
            native.text_bounds(app.settings_view(), "Flake size");
            assert_eq!(app.previewed().effect, Effect::Snow);
            // The desktop's own snow: 70% of the density, rounded up.
            assert_eq!(
                u16::from(app.previewed().snow.density),
                (u16::from(on.snow.density) * 70).div_ceil(100)
            );
            for (theme, mode) in [
                (cosmic::Theme::light(), "light"),
                (cosmic::Theme::dark(), "dark"),
            ] {
                native_reveal(&app, &mut native, "rain-weather");
                native.capture(
                    app.settings_view(),
                    &theme,
                    &format!("weather-strength-{}-{mode}", size.width),
                );
            }
            // Picking fog shows fog's controls and preview, and changes
            // nothing that plays or is saved.
            native_click(&mut app, &mut native, "rain-adjusting-fog");
            drive_wallpaper(&mut app);
            assert_eq!(Config::load().rain, on);
            assert_eq!(app.wallpaper.effect().unwrap_or(&app.config.rain), &on);
            assert_eq!(
                app.effect_scene(&app.config.rain).preferences.effect,
                Effect::Snow,
                "the desktop still shows snow"
            );
            assert!(
                !on.enabled && on.effect == Effect::Rain,
                "Moving effect is None"
            );
            native_reveal(&app, &mut native, "rain-height");
            native.text_bounds(app.settings_view(), "Height");
            assert!(
                native
                    .text_all(app.settings_view(), "Flake size")
                    .is_empty()
            );
            let preview = app.previewed();
            assert!(preview.enabled && preview.effect == Effect::Fog);
            assert_eq!(preview.fog, on.fog, "at the fog settings themselves");
            assert!(native.duplicate_ids(app.settings_view()).is_empty());
            assert!(
                native.overflowing_text(app.settings_view()).is_empty(),
                "{:?}",
                native.overflowing_text(app.settings_view())
            );
            for (theme, mode) in [
                (cosmic::Theme::light(), "light"),
                (cosmic::Theme::dark(), "dark"),
            ] {
                native_reveal(&app, &mut native, "rain-adjusting-fog");
                native.capture(
                    app.settings_view(),
                    &theme,
                    &format!("weather-adjust-fog-{}-{mode}", size.width),
                );
            }
            // A fog slider while it snows saves fog only.
            native_click(&mut app, &mut native, "rain-opacity");
            drive_wallpaper(&mut app);
            let tuned = Config::load().rain;
            assert_ne!(tuned.fog, on.fog);
            assert_eq!(
                tuned,
                crate::rain::Preferences {
                    fog: tuned.fog.clone(),
                    ..on.clone()
                }
            );
            assert_eq!(app.rain.adjust, Some(Effect::Fog), "the pick stays");
            send_settings(&mut app, Message::UndoDesktop);
            assert_eq!(Config::load().rain, on);
            // Off and on again starts from what plays; leaving the page forgets it.
            native_click(&mut app, &mut native, "rain-weather");
            drive_wallpaper(&mut app);
            assert_eq!(Config::load().rain, off);
            assert_eq!(app.rain.adjust, None);
            native_reveal(&app, &mut native, "rain-weather");
            assert!(
                native
                    .try_bounds(app.settings_view(), "rain-adjusting-fog")
                    .is_none()
            );
            send_settings(&mut app, Message::Rain(rain::Edit::Adjust(Effect::Clouds)));
            send_settings(&mut app, Message::Page(Page::Themes));
            assert_eq!(app.rain.adjust, None);
        }
    }

    /// The hills switch says why it can't work and offers the one fix; once
    /// nothing blocks it, Scene lighting appears under it.
    #[test]
    fn scene_lighting_row_reasons_and_fix_buttons() {
        if desktop_test_child(
            "scene_lighting_row_reasons_and_fix_buttons",
            DesktopEnv {
                app_config: true,
                fixture: true,
                icons: Icons::Shown,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::depth::Lighting;
        use crate::desktop::wallpaper::{BgEntry, BgSource, bundled_dir, bundled_path};
        use crate::native_test::Native;
        use crate::widget_style::resolver::{ClockFace, ClockSurface};
        use cosmic::iced::{Event, mouse};
        let root = isolated_root();
        let fixture = root.join("cosmic-root");
        let (probe, _) = Settings::init(Core::default(), Page::DesktopWallpaper);
        let bundled = bundled_dir(probe.wallpaper.store().unwrap());
        drop(probe);
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/wallpapers");
        let teal = bundled_path(&bundled, "teal");
        let ridge = bundled_path(&bundled, "halcyon-ridge");
        std::fs::create_dir_all(&bundled).unwrap();
        std::fs::copy(assets.join("teal.jpg"), &teal).unwrap();
        std::fs::copy(assets.join("halcyon-ridge.png"), &ridge).unwrap();
        seed(
            &fixture.join("config/cosmic"),
            &[(
                "com.system76.CosmicBackground",
                "all",
                &ron::to_string(&BgEntry::new("all", BgSource::Path(teal.clone()))).unwrap(),
            )],
        );
        Config::save_clock(json!({"depth": true, "face": "digital", "surface": "none"})).unwrap();
        let (mut app, initial) = Settings::init(Core::default(), Page::Clock);
        settle_settings(&mut app, initial);
        drive_wallpaper(&mut app);
        let size = Size::new(820., 600.);
        send_settings(&mut app, Message::Resized(size));
        let mut native = Native::new(size);
        let lighting = |app: &Settings, native: &mut Native| {
            native.try_bounds(app.settings_view(), "clock-lighting").is_some()
        };
        let reason = |app: &Settings, native: &mut Native, text: &str| {
            native.text_all(app.settings_view(), text).len() == 1
        };

        // Your own picture without the scene model: the reason, the model's
        // own row to download it, no lighting choice.
        assert!(reason(&app, &mut native, "Download the scene model to use this on your own pictures"));
        assert!(native.try_bounds(app.settings_view(), "clock-depth-fix").is_none());
        native_reveal(&app, &mut native, "clock-scene-model");
        assert!(!lighting(&app, &mut native));
        send_settings(&mut app, Message::UseRidgeWallpaper);
        drive_wallpaper(&mut app);
        // Any later update applies the picture once its colors are ready.
        send_settings(&mut app, Message::Resized(size));
        assert_eq!(app.page, Page::DesktopWallpaper);
        assert!(!app.error, "{}", app.status);
        assert_eq!(app.wallpaper.shown().image.as_deref(), Some(ridge.as_path()));
        assert!(!app.wallpaper.dirty());
        assert!(app.ridge_wallpaper());
        send_settings(&mut app, Message::Page(Page::Clock));

        // Nothing blocks it: no reason line, and the choice is Soft.
        assert!(app.depth_block().is_none());
        assert!(native.try_bounds(app.settings_view(), "clock-depth-fix").is_none());
        assert!(lighting(&app, &mut native));
        assert_eq!(Config::load().clock.lighting, Lighting::Soft);
        native_reveal(&app, &mut native, "clock-lighting");
        let rich = native.text_bounds(app.settings_view(), "Rich").center();
        for event in [
            mouse::Event::CursorMoved { position: rich },
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            for message in native.event(app.settings_view(), Event::Mouse(event), rich).0 {
                send_settings(&mut app, message);
            }
        }
        assert_eq!(Config::load().clock.lighting, Lighting::Rich);
        let others = Config::load();
        assert!(others.clock.depth && !others.glance.enabled && !others.appearance.contrast_assist);
        for (theme, name) in [(cosmic::Theme::light(), "light"), (cosmic::Theme::dark(), "dark")] {
            for size in [Size::new(820., 600.), Size::new(1280., 800.)] {
                send_settings(&mut app, Message::Resized(size));
                let mut native = Native::new(size);
                native_reveal(&app, &mut native, "clock-lighting");
                assert!(native.overflowing_text(app.settings_view()).is_empty());
                assert!(native.duplicate_ids(app.settings_view()).is_empty());
                native.capture(
                    app.settings_view(),
                    &theme,
                    &format!("scene-lighting-{name}-{}", size.width),
                );
            }
        }
        send_settings(&mut app, Message::Resized(size));

        // Every face stands behind the scene: none blocks it.
        for face in ClockFace::ALL {
            send_settings(&mut app, Message::ClockFace(Some(face)));
            assert!(!app.error, "{}", app.status);
            assert!(app.depth_block().is_none(), "{face:?}");
            assert!(lighting(&app, &mut Native::new(size)), "{face:?}");
        }
        send_settings(&mut app, Message::ClockFace(Some(ClockFace::Digital)));

        // Each block names itself; its button removes exactly that block.
        let cases: [(Message, &str, fn(&Config) -> bool); 3] = [
            (
                Message::Widget(Widget::Glance, true),
                "Daily overview shows the time instead",
                |c| !c.glance.enabled,
            ),
            (
                Message::ClockSurface(Some(ClockSurface::Panel)),
                "Needs no background card",
                |c| c.clock.surface == Some(ClockSurface::None),
            ),
            (
                Message::ContrastAssist(true),
                "Off while Easier to read is on",
                |c| !c.appearance.contrast_assist,
            ),
        ];
        for (block, text, fixed) in cases {
            send_settings(&mut app, block);
            assert!(!app.error, "{}", app.status);
            let mut native = Native::new(size);
            assert!(reason(&app, &mut native, text), "{text}: {:?}", app.depth_block().map(|b| b.reason));
            assert!(!lighting(&app, &mut native), "{text}");
            if text == "Needs no background card" {
                for (theme, name) in [(cosmic::Theme::light(), "light"), (cosmic::Theme::dark(), "dark")] {
                    for size in [Size::new(820., 600.), Size::new(1280., 800.)] {
                        send_settings(&mut app, Message::Resized(size));
                        let mut native = Native::new(size);
                        native_reveal(&app, &mut native, "clock-depth-fix");
                        assert!(native.overflowing_text(app.settings_view()).is_empty());
                        native.capture(
                            app.settings_view(),
                            &theme,
                            &format!("scene-lighting-blocked-{name}-{}", size.width),
                        );
                    }
                }
                send_settings(&mut app, Message::Resized(size));
            }
            native_click(&mut app, &mut native, "clock-depth-fix");
            assert!(!app.error, "{}", app.status);
            let config = Config::load();
            assert!(fixed(&config), "{text}");
            assert!(config.clock.depth && config.clock.lighting == Lighting::Rich, "{text}");
            assert!(app.depth_block().is_none(), "{text}");
            assert!(lighting(&app, &mut Native::new(size)), "{text}");
        }

        // Your own design: the fix opens it rather than throwing it away.
        app.config.recipes.clock = Some(crate::recipes::Recipe::starter(crate::recipes::Kind::Clock));
        let mut native = Native::new(size);
        assert!(reason(&app, &mut native, "Your own design replaces this clock"));
        native_click(&mut app, &mut native, "clock-depth-fix");
        assert_eq!(app.page, Page::Builder);
        assert!(Config::load().recipes.clock.is_none());
    }

    fn drive_wallpaper(app: &mut Settings) {
        for _ in 0..32 {
            let jobs = app.wallpaper.take_jobs();
            if jobs.is_empty() {
                return;
            }
            for job in jobs {
                app.wallpaper.update(job.run());
            }
        }
    }

    #[test]
    fn automatic_colors_native_switch_hex_recommended_apply_and_undo_fit() {
        if desktop_test_child(
            "automatic_colors_native_switch_hex_recommended_apply_and_undo_fit",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::wallpaper::{BgColor, BgEntry, BgSource, WallpaperDraft, shared_key};
        use crate::native_test::Native;
        use wallpaper::{Message as Paper, Pick};
        let original = raw_preferences();
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let path = store.user_path(&shared_key());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        for size in [Size::new(820., 600.), Size::new(1024., 720.)] {
            std::fs::write(Config::path().unwrap(), original.to_string()).unwrap();
            std::fs::write(
                &path,
                ron::to_string(&BgEntry::new(
                    "all",
                    BgSource::Color(BgColor::Single([0.2, 0.4, 0.6])),
                ))
                .unwrap(),
            )
            .unwrap();
            // Colors live on Colors & theme; the wallpaper preview on Wallpaper.
            let (mut app, initial) = Settings::init(Core::default(), Page::Themes);
            settle_settings(&mut app, initial);
            let _ = app.update(Message::Resized(size));
            let mut native = Native::new(size);
            // Colors apply as soon as they are chosen, one undoable change each.
            native_click(&mut app, &mut native, "theme-color-wallpaper");
            assert!(Config::load().appearance.wallpaper_colors);
            assert_eq!(
                Config::load().appearance.accent,
                Some(recommended_color([0.2, 0.4, 0.6]))
            );
            let applied = raw_preferences();
            native_hex(&mut app, &mut native, "#D34762", false);
            assert_eq!(
                raw_preferences(),
                applied,
                "typing complete prefixes is local"
            );
            native_hex(&mut app, &mut native, "#D34762", true);
            assert_eq!(
                raw_preferences(),
                applied,
                "Use color updates only the preview"
            );
            // A custom color applies when its editor is closed with Done.
            send_settings(
                &mut app,
                Message::Profiles(profiles::Message::ThemeCustom(None)),
            );
            assert_eq!(Config::load().appearance.accent, Some([211, 71, 98]));
            assert!(!Config::load().appearance.wallpaper_colors);
            send_settings(&mut app, Message::Wallpaper(Paper::SuggestAccent));
            assert_eq!(
                Config::load().appearance.accent,
                Some(recommended_color([0.2, 0.4, 0.6]))
            );
            native_click(&mut app, &mut native, "theme-color-wallpaper");
            assert!(Config::load().appearance.wallpaper_colors);
            let before = raw_preferences();
            let background = store.load(&WallpaperDraft::keys()).unwrap();
            send_settings(&mut app, Message::Page(Page::DesktopWallpaper));
            // Choosing a wallpaper applies it; its colors follow.
            send_settings(
                &mut app,
                Message::Wallpaper(Paper::Select(Pick::Color(BgColor::Single([0.1, 0.7, 0.4])))),
            );
            drive_wallpaper(&mut app);
            {
                let window = app.window;
                send_settings(&mut app, Message::Resized(window));
            }
            drive_wallpaper(&mut app);
            native.capture(
                app.settings_view(),
                &window_style::current(&app.config),
                &format!("automatic-preview-{}", size.width),
            );
            assert_eq!(
                Config::load().appearance.accent,
                Some(recommended_color([0.1, 0.7, 0.4]))
            );
            assert_ne!(store.load(&WallpaperDraft::keys()).unwrap(), background);
            native_click(&mut app, &mut native, "settings-undo");
            assert_eq!(raw_preferences(), before);
            assert_eq!(store.load(&WallpaperDraft::keys()).unwrap(), background);
        }
    }

    #[test]
    fn unified_colors_native_links_apply_undo_and_recovered_wallpaper() {
        if desktop_test_child(
            "unified_colors_native_links_apply_undo_and_recovered_wallpaper",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::native_test::Native;
        let root = isolated_root();
        let original = raw_preferences();
        for size in [Size::new(820., 600.), Size::new(1024., 720.)] {
            std::fs::write(Config::path().unwrap(), original.to_string()).unwrap();
            let (mut app, initial) = Settings::init(Core::default(), Page::Appearance);
            settle_settings(&mut app, initial);
            let _ = app.update(Message::Resized(size));
            // Open Colors & theme, then scroll to each real color control.
            send_settings(&mut app, Message::Page(Page::Themes));
            let mut native = Native::new(size);
            let wallpaper = fixture_user(
                &root.join("cosmic-root"),
                "com.system76.CosmicBackground",
                "all",
            );
            // The palette list is gone from Appearance; a palette (kept for
            // older links) applies at once, like every color choice there.
            native_reveal(&app, &mut native, "theme-color-style");
            send_settings(&mut app, Message::Theme("rose".into()));
            assert_eq!(Config::load().theme, "rose");
            assert!(!app.wallpaper.dirty());
            assert!(app.profile_waits().is_empty());
            assert_eq!(
                fixture_user(
                    &root.join("cosmic-root"),
                    "com.system76.CosmicBackground",
                    "all"
                ),
                wallpaper
            );
            native.capture(
                app.settings_view(),
                &window_style::current(&app.config),
                &format!("colors-direct-{}", size.width),
            );
            native_click(&mut app, &mut native, "settings-undo");
            assert_eq!(raw_preferences(), original);
            send_settings(&mut app, Message::Page(Page::Themes));
            native = Native::new(size);
            app.on_app_exit();
            drop(app);
            let (mut app, initial) = Settings::init(Core::default(), Page::DesktopWallpaper);
            settle_settings(&mut app, initial);
            assert!(!crate::desktop::wallpaper::automatic::paused(
                &crate::desktop::DesktopStore::from_env().unwrap()
            ));
            assert_eq!(raw_preferences(), original);
            send_settings(
                &mut app,
                Message::Wallpaper(wallpaper::Message::ClearAccent),
            );
        }
    }

    #[test]
    fn wallpaper_page_applies_backgrounds_without_color_controls() {
        if desktop_test_child(
            "wallpaper_page_applies_backgrounds_without_color_controls",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::wallpaper::{BgColor, BgGradient, srgb_to_linear};
        use crate::native_test::Native;
        use cosmic::iced::{Event, mouse};
        use wallpaper::{Message as Paper, Pick};
        fn click(app: &mut Settings, native: &mut Native, id: &str) {
            let bounds = native_reveal(app, native, id);
            assert!(
                bounds.x >= 0.
                    && bounds.y >= 0.
                    && bounds.x + bounds.width <= native.size.width
                    && bounds.y + bounds.height <= native.size.height,
                "visible control {id}: {bounds:?} in {:?}",
                native.size
            );
            for event in [
                mouse::Event::CursorMoved {
                    position: bounds.center(),
                },
                mouse::Event::ButtonPressed(mouse::Button::Left),
                mouse::Event::ButtonReleased(mouse::Button::Left),
            ] {
                for message in native
                    .event(app.settings_view(), Event::Mouse(event), bounds.center())
                    .0
                {
                    let _ = app.update(message);
                }
            }
        }
        let root = isolated_root();
        let fixture = root.join("cosmic-root");
        for size in [Size::new(820., 600.), Size::new(1024., 720.)] {
            let (mut app, _) = Settings::init(Core::default(), Page::DesktopWallpaper);
            let _ = app.update(Message::Resized(size));
            let before = fixture_files(&fixture);
            app.wallpaper
                .update(Paper::Select(Pick::Color(BgColor::Gradient(BgGradient {
                    colors: ["#336699", "#EE9933"]
                        .map(|text| wallpaper::parse_rgb(text).unwrap().map(srgb_to_linear))
                        .to_vec(),
                    radius: 90.,
                }))));
            drive_wallpaper(&mut app);
            let mut native = Native::new(size);
            let choose = native.bounds(app.settings_view(), "wallpaper-choose-picture");
            assert!(
                choose.y + choose.height <= size.height && choose.x + choose.width <= size.width,
                "picture chooser is visible at {size:?}"
            );
            assert!(
                native
                    .try_bounds(app.settings_view(), "colors-palettes")
                    .is_none(),
                "colors live on Colors and theme, not beside the wallpapers"
            );
            native.capture(
                app.settings_view(),
                &window_style::current(&app.config),
                &format!("wallpaper-page-{}", size.width),
            );
            click(&mut app, &mut native, "wallpaper-apply");
            assert!(!app.wallpaper.dirty());
            let applied = fixture_files(&fixture);
            assert_ne!(applied, before, "the wallpaper applies on its own");
            // Its Undo is offered right here, on the page that made the change.
            let baseline = fixture.join("state/desktop-recovery/original/manifest.json");
            let captured = std::fs::read(&baseline).unwrap();
            click(&mut app, &mut native, "settings-undo");
            assert_eq!(
                std::fs::read(&baseline).unwrap(),
                captured,
                "Undo never rotates the immutable baseline"
            );
            let ledger = fixture.join("state/desktop-recovery/created-native-keys.json");
            let created: Vec<crate::desktop::ConfigKey> =
                serde_json::from_slice(&std::fs::read(&ledger).unwrap()).unwrap();
            assert_eq!(
                created,
                vec![
                    crate::desktop::ConfigKey::new(crate::desktop::wallpaper::NAMESPACE, 1, "all")
                        .unwrap()
                ]
            );
            assert_eq!(
                std::fs::read(&ledger).unwrap(),
                applied[&ledger],
                "Undo retains exact creation evidence"
            );
            let mut restored = fixture_files(&fixture);
            if !before.contains_key(&ledger) {
                restored.remove(&ledger);
            }
            if !before.contains_key(&baseline) {
                restored.remove(&baseline);
            }
            assert_eq!(
                restored, before,
                "Undo restores the wallpaper and retains first-write evidence"
            );
            // Colors are chosen on Colors & theme; that flow is covered by
            // unified_colors_native_links_apply_undo_and_recovered_wallpaper.
        }
    }

    #[test]
    fn wallpaper_and_outline_apply_independently() {
        if desktop_test_child(
            "wallpaper_and_outline_apply_independently",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::appearance::{AppearanceDraft, ColorRole, ThemeVariant, parse_hex};
        use crate::desktop::wallpaper::{BgColor, WallpaperDraft};
        use system_appearance::Message as Look;
        use wallpaper::{Message as Paper, Pick};
        let (mut app, initial) = Settings::init(Core::default(), Page::DesktopAppearance);
        settle_settings(&mut app, initial);
        let orange = parse_hex("#FFAD00", false);
        send_settings(
            &mut app,
            Message::SystemAppearance(Look::Color(ColorRole::Outline, orange)),
        );
        send_settings(&mut app, Message::Page(Page::DesktopWallpaper));
        send_settings(
            &mut app,
            Message::Wallpaper(Paper::Select(Pick::Color(BgColor::Single([0.3, 0.4, 0.6])))),
        );
        send_settings(&mut app, Message::Wallpaper(Paper::AutomaticColors(true)));
        send_settings(&mut app, Message::Wallpaper(Paper::Apply));
        assert!(!app.wallpaper.dirty(), "{:?}", app.wallpaper.notice());
        assert!(app.config.appearance.wallpaper_colors);
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        assert_eq!(
            AppearanceDraft::load(&store)
                .unwrap()
                .color(ThemeVariant::Dark, ColorRole::Outline)
                .known(),
            Some(&orange)
        );
        let applied = store.load(&WallpaperDraft::keys()).unwrap();
        // Choosing another wallpaper applies it at once; nothing is left
        // pending when leaving.
        send_settings(
            &mut app,
            Message::Wallpaper(Paper::Select(Pick::Color(BgColor::Single([0.6, 0.3, 0.5])))),
        );
        drive_wallpaper(&mut app);
        {
            let window = app.window;
            send_settings(&mut app, Message::Resized(window));
        }
        let first = applied;
        let applied = store.load(&WallpaperDraft::keys()).unwrap();
        assert_ne!(applied, first);
        send_settings(&mut app, Message::Page(Page::DesktopAppearance));
        assert!(!app.wallpaper.background_dirty());
        let green = parse_hex("#12AB88", false);
        send_settings(
            &mut app,
            Message::SystemAppearance(Look::Color(ColorRole::Outline, green)),
        );
        send_settings(
            &mut app,
            Message::SystemAppearance(Look::HexInput(ColorRole::Accent, "#12".into())),
        );
        send_settings(&mut app, Message::Page(Page::DesktopWallpaper));
        assert_eq!(store.load(&WallpaperDraft::keys()).unwrap(), applied);
        send_settings(&mut app, Message::UndoDesktop);
        assert!(!app.error, "{}", app.status);
        assert_eq!(
            AppearanceDraft::load(&store)
                .unwrap()
                .color(ThemeVariant::Dark, ColorRole::Outline)
                .known(),
            Some(&orange)
        );
        assert_eq!(
            app.system_appearance.hex_text(ColorRole::Accent),
            Some("#12")
        );
        assert_eq!(store.load(&WallpaperDraft::keys()).unwrap(), applied);
    }

    #[test]
    fn automatic_colors_keep_independent_saved_edits_and_protect_accent_input() {
        if desktop_test_child(
            "automatic_colors_keep_independent_saved_edits_and_protect_accent_input",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::appearance::{ColorRole, parse_hex};
        use crate::desktop::wallpaper::{BgColor, BgEntry, BgSource, automatic, shared_key};
        use system_appearance::Message as Look;
        use wallpaper::Message as Paper;
        let (mut app, _) = Settings::init(Core::default(), Page::DesktopWallpaper);
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let path = store.user_path(&shared_key());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            ron::to_string(&BgEntry::new(
                "all",
                BgSource::Color(BgColor::Single([0.2, 0.4, 0.6])),
            ))
            .unwrap(),
        )
        .unwrap();
        send_settings(&mut app, Message::Wallpaper(Paper::Refresh));
        send_settings(&mut app, Message::Wallpaper(Paper::AutomaticColors(true)));
        drive_wallpaper(&mut app);
        assert!(Config::load().appearance.wallpaper_colors);
        send_settings(&mut app, Message::Page(Page::DesktopAppearance));
        send_settings(
            &mut app,
            Message::SystemAppearance(Look::Color(ColorRole::Outline, parse_hex("#FFAD00", false))),
        );
        send_settings(
            &mut app,
            Message::SystemAppearance(Look::HexInput(ColorRole::Accent, "#12".into())),
        );
        app.on_app_exit();
        assert!(!automatic::paused(&store));
        std::fs::write(
            store.state_file("settings-draft-appearance.json").unwrap(),
            "legacy malformed record",
        )
        .unwrap();
        std::fs::write(
            &path,
            ron::to_string(&BgEntry::new(
                "all",
                BgSource::Color(BgColor::Single([0.3, 0.7, 0.4])),
            ))
            .unwrap(),
        )
        .unwrap();
        let action = store.latest_change().unwrap().unwrap();
        automatic::commit(&store, automatic::prepare(&store).unwrap().unwrap()).unwrap();
        assert_eq!(store.latest_change().unwrap().unwrap().id, action.id);
        send_settings(&mut app, Message::SystemAppearance(Look::Refresh));
        assert_eq!(
            app.system_appearance.hex_text(ColorRole::Accent),
            Some("#12")
        );
        assert!(!automatic::paused(&store));
        assert_eq!(raw_preferences()["future_field"], 42);
    }

    #[test]
    fn wallpaper_accent_waits_for_theme_drafts_and_blocks_overlapping_profiles() {
        if desktop_test_child(
            "wallpaper_accent_waits_for_theme_drafts_and_blocks_overlapping_profiles",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::appearance::{ColorRole, parse_hex};
        use system_appearance::Message as Look;
        use wallpaper::{Message as Paper, Pick};
        let (mut app, _) = Settings::init(Core::default(), Page::DesktopAppearance);
        let _ = app.update(Message::SystemAppearance(Look::HexInput(
            ColorRole::Accent,
            "#12".into(),
        )));
        let _ = app.update(Message::SystemAppearance(Look::Color(
            ColorRole::Background,
            parse_hex("#222222", true),
        )));
        let _ = app.update(Message::Page(Page::DesktopWallpaper));
        drive_wallpaper(&mut app);
        app.wallpaper.update(Paper::Select(Pick::Color(
            crate::desktop::wallpaper::BgColor::Single([0.2, 0.4, 0.6]),
        )));
        drive_wallpaper(&mut app);
        let _ = app.update(Message::Wallpaper(Paper::Apply));
        assert!(!app.wallpaper.dirty(), "{:?}", app.wallpaper.notice());
        assert_eq!(
            app.system_appearance.hex_text(ColorRole::Accent),
            Some("#12")
        );
        assert!(app.theme_waits(Page::DesktopWallpaper).is_none());
        assert!(app.profile_waits().is_empty());
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        assert!(!crate::desktop::wallpaper::automatic::paused(&store));
    }

    /// The two new subpages route by key, keep their drafts through
    /// navigation and mark the overview and the navigation as pending;
    /// Accent selection stays on Wallpaper with both changes drafted.
    #[test]
    fn subpages_route_and_mark_pending_on_overview() {
        if desktop_test_child(
            "subpages_route_and_mark_pending_on_overview",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use wallpaper::{Message as Paper, Pick};
        assert_eq!(Page::DesktopWallpaper.nav(), Page::DesktopWallpaper);
        assert_eq!(Page::DesktopIcons.nav(), Page::DesktopIcons);
        let (mut app, _) = Settings::init(Core::default(), Page::DesktopWallpaper);
        drive_wallpaper(&mut app);
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let before = store
            .load(&crate::desktop::wallpaper::WallpaperDraft::keys())
            .unwrap();
        app.wallpaper.update(Paper::Select(Pick::Color(
            crate::desktop::wallpaper::BgColor::Single([0.2, 0.4, 0.6]),
        )));
        drive_wallpaper(&mut app);
        assert!(app.wallpaper.dirty());
        let _ = app.update(Message::Page(Page::DesktopIcons));
        assert!(app.wallpaper.dirty(), "leaving keeps the local preview");
        let _ = app.update(Message::Page(Page::DesktopWallpaper));
        let _ = app.update(Message::Wallpaper(wallpaper::Message::Discard));
        let _ = app.update(Message::Page(Page::DesktopIcons));
        assert_eq!(
            store
                .load(&crate::desktop::wallpaper::WallpaperDraft::keys())
                .unwrap(),
            before
        );
        let _ = app.update(Message::DesktopIcons(desktop_icons::Message::Size(150)));
        let _ = app.update(Message::DesktopIcons(desktop_icons::Message::Apply));
        assert!(!app.desktop_icons.dirty());
        let _ = app.update(Message::Page(Page::Overview));
        let _ = app.update(Message::UndoDesktop);
        assert!(!app.error, "{}", app.status);
    }

    /// A Wallpaper or Desktop icons draft holds back a profile Apply or Undo
    /// touching that part, also unfinished colour text that is not a
    /// native edit yet; other parts stay usable and no draft is lost.
    #[test]
    fn profile_waits_for_dirty_wallpaper_and_icons_drafts() {
        if desktop_test_child(
            "profile_waits_for_dirty_wallpaper_and_icons_drafts",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::profiles::{
            BackgroundLook, DesktopIconsLook, Profile, ProfileLibrary, Rgb, SourceLook,
            WallpaperLook,
        };
        use profiles::{Message as Look, Selection};
        use wallpaper::Message as Paper;
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let mut profile = Profile::new("Blue desk").unwrap();
        profile.wallpaper = Some(WallpaperLook {
            background: Some(BackgroundLook {
                source: Some(SourceLook::Color(Rgb::Hex("#336699".into()))),
                ..Default::default()
            }),
            ..Default::default()
        });
        profile.desktop_icons = Some(DesktopIconsLook {
            show_trash: Some(true),
            ..Default::default()
        });
        let id = ProfileLibrary::new(&store).create(&profile).unwrap();
        let (mut app, initial) = Settings::init(Core::default(), Page::DesktopWallpaper);
        settle_settings(&mut app, initial);
        send_settings(
            &mut app,
            Message::Wallpaper(Paper::AccentText("#12".into())),
        );
        send_settings(&mut app, Message::Page(Page::DesktopIcons));
        send_settings(
            &mut app,
            Message::DesktopIcons(desktop_icons::Message::Size(150)),
        );
        send_settings(
            &mut app,
            Message::DesktopIcons(desktop_icons::Message::Apply),
        );
        assert!(!app.desktop_icons.dirty());
        send_settings(&mut app, Message::Page(Page::DesktopProfiles));
        send_settings(
            &mut app,
            Message::Profiles(Look::Select(Selection::Saved(id))),
        );
        assert!(app.profile_waits().is_empty());
        send_settings(&mut app, Message::Profiles(Look::Apply));
        assert!(matches!(app.profiles.selection(), Selection::Current));
        assert_eq!(app.wallpaper.color_text(&app.config), "#12");
        assert!(!crate::desktop::wallpaper::automatic::paused(&store));
        send_settings(&mut app, Message::UndoDesktop);
        assert!(!app.error, "{}", app.status);
        assert_eq!(app.wallpaper.color_text(&app.config), "#12");
        assert_eq!(raw_preferences()["future_field"], 42);
    }

    /// With matching on, the page's note offers Stop matching, which saves
    /// the existing preference and never runs the controller.
    #[test]
    fn matching_note_and_stop_matching_use_existing_preference_path() {
        if desktop_test_child(
            "matching_note_and_stop_matching_use_existing_preference_path",
            DesktopEnv {
                app_config: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let root = isolated_root();
        let live = live_tree(&root);
        let (mut app, _) = Settings::init(Core::default(), Page::DesktopWallpaper);
        assert!(app.config.appearance.match_wallpaper, "the note shows");
        let _ = app.update(Message::Wallpaper(wallpaper::Message::StopMatching));
        assert!(!app.busy, "no controller run");
        assert!(!app.error, "{}", app.status);
        assert!(!app.config.appearance.match_wallpaper);
        let saved = raw_preferences();
        assert_eq!(saved["appearance"]["match_wallpaper"], json!(false));
        assert_eq!(saved["future_field"], json!(42), "other preferences kept");
        assert_eq!(live_tree(&root), live, "no desktop setting changed");
    }

    /// Capture commands for the two pages edit drafts in preview, but every
    /// writing action is ignored without a fixture.
    #[test]
    fn capture_actions_cannot_write_without_fixture() {
        for (message, writes) in [
            (wallpaper::Message::Apply, true),
            (wallpaper::Message::Undo, true),
            (wallpaper::Message::Recover, true),
            (wallpaper::Message::KeepRecovery, true),
            (wallpaper::Message::CheckPictures, true),
            (wallpaper::Message::Remove(PathBuf::from("/a.png")), true),
            (wallpaper::Message::Tab(wallpaper::Tab::Colors), false),
            (wallpaper::Message::SuggestAccent, false),
            (wallpaper::Message::UseShared, false),
        ] {
            assert_eq!(message.writes(), writes, "{message:?}");
            assert_eq!(capture_allows(message.writes(), false), !writes);
        }
        for name in ["apply", "undo", "recover", "keep"] {
            assert!(capture_wallpaper(&json!(name)).unwrap().writes());
            assert!(capture_desktop_icons(&json!(name)).unwrap().writes());
        }
        if desktop_test_child(
            "capture_actions_cannot_write_without_fixture",
            DesktopEnv {
                app_config: true,
                capture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let root = isolated_root();
        let live = live_tree(&root);
        let mut app = open_isolated_editor(&root);
        send_command(
            &mut app,
            json!({"page":"desktop-wallpaper","wallpaper":[{"tab":"colors"},{"select":{"color":"#336699"}},{"same":false},{"display":"DP-1"},{"select":{"gradient":["#FF8800","#3366CC"],"angle":90}},"apply","undo","recover","keep"]}),
        );
        assert_eq!(app.page, Page::DesktopWallpaper);
        assert!(app.wallpaper.dirty(), "draft edits still preview");
        assert!(!app.wallpaper.writable());
        assert_eq!(app.wallpaper.notice(), None, "ignored before the store");
        send_command(
            &mut app,
            json!({"page":"desktop-icons","desktop_icons":[{"size":150},{"show":["trash",true]},"apply","undo","recover","keep"]}),
        );
        assert_eq!(app.page, Page::DesktopIcons);
        assert_eq!(app.desktop_icons.dirty(), app.desktop_icons.available());
        assert_eq!(app.desktop_icons.notice(), None);
        assert_eq!(live_tree(&root), live);
        assert!(!root.join("home/.local/share/cosmic-desktop-cards").exists());
    }

    /// After checking the pictures, the Wallpaper page rereads
    /// its tiles and the media work the refresh started is handed to the
    /// runtime, not left waiting for the next Wallpaper message.
    #[test]
    fn command_done_refreshes_wallpaper_tiles_and_dispatches_media() {
        if desktop_test_child(
            "command_done_refreshes_wallpaper_tiles_and_dispatches_media",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let root = isolated_root();
        let fixture = root.join("cosmic-root");
        std::fs::write(fixture.join("outputs"), "DP-1\n").unwrap();
        let png = |path: &std::path::Path| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            image::RgbImage::from_pixel(8, 8, image::Rgb([30, 90, 160]))
                .save(path)
                .unwrap();
        };
        let (mut app, _) = Settings::init(Core::default(), Page::Desktop);
        let _ = app.update(Message::Page(Page::DesktopWallpaper));
        drive_wallpaper(&mut app);
        let later = fixture.join("home/later.png");
        let shared = app
            .wallpaper
            .store()
            .unwrap()
            .user_path(&crate::desktop::wallpaper::shared_key());
        std::fs::create_dir_all(shared.parent().unwrap()).unwrap();
        std::fs::write(
            &shared,
            format!(
                "(output: \"all\", source: Path(\"{}\"), filter_by_theme: false, rotation_frequency: 900)",
                later.display()
            ),
        )
        .unwrap();
        let _ = app.update(Message::Wallpaper(wallpaper::Message::Refresh));
        drive_wallpaper(&mut app);
        assert!(app.wallpaper.tiles().iter().all(|tile| tile.missing));
        // After a reinstall the controller finds the missing pictures.
        let bundled = crate::desktop::wallpaper::bundled_dir(app.wallpaper.store().unwrap());
        for (name, _) in crate::desktop::wallpaper::BUNDLED {
            png(&crate::desktop::wallpaper::bundled_path(&bundled, name));
        }
        png(&later);
        let _ = app.update(Message::CommandDone(
            "Built-in pictures checked".into(),
            Ok(()),
        ));
        assert!(
            app.wallpaper.tiles().iter().all(|tile| !tile.missing),
            "no stale Missing pills or banner"
        );
        assert!(app.wallpaper.take_jobs().is_empty(), "work dispatched");
        assert!(app.wallpaper.in_flight() > 0, "the new picture decodes");
        // A profile change (or Undo) elsewhere takes the same path.
        drive_wallpaper(&mut app);
        let second = fixture.join("home/second.png");
        png(&second);
        std::fs::write(
            &shared,
            format!(
                "(output: \"all\", source: Path(\"{}\"), filter_by_theme: false, rotation_frequency: 900)",
                second.display()
            ),
        )
        .unwrap();
        let _ = app.after_desktop_change();
        assert_eq!(
            app.wallpaper.shown().image.as_deref(),
            Some(second.as_path())
        );
        assert!(app.wallpaper.take_jobs().is_empty());
        assert!(app.wallpaper.in_flight() > 0);
    }

    #[test]
    fn motion_page_reads_only_until_toggled_and_lays_out_unavailable_and_on() {
        if desktop_test_child(
            "motion_page_reads_only_until_toggled_and_lays_out_unavailable_and_on",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::motion::{KEY, SCHEMA};
        use cosmic::iced::advanced::renderer::Headless;
        use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
        assert_eq!(Page::parse("desktop-motion"), Page::DesktopMotion);
        assert_eq!(Page::DesktopMotion.sidebar(), Page::DesktopMotion);
        let _isolated = isolated_root();
        let root = PathBuf::from(std::env::var_os(crate::desktop::store::FIXTURE_ENV).unwrap());
        let mut renderer =
            cosmic::iced::futures::executor::block_on(<cosmic::Renderer as Headless>::new(
                cosmic::font::default(),
                cosmic::iced::Pixels(14.),
                Some("tiny-skia"),
            ))
            .expect("headless renderer");
        let size = Size::new(820., 600.);
        let (mut app, _) = Settings::init(Core::default(), Page::Desktop);
        let mut cache =
            UserInterface::build(app.settings_view(), size, Cache::default(), &mut renderer)
                .into_cache();
        // Not installed in this fixture: unavailable, and the toggle does nothing.
        let _ = app.update(Message::Page(Page::DesktopMotion));
        assert!(matches!(app.motion.current(), Some(Err(_))));
        assert_eq!(
            app.update(Message::Motion(motion::Message::Animations(false)))
                .units(),
            0
        );
        cache = UserInterface::build(app.settings_view(), size, cache, &mut renderer).into_cache();
        // Installed: reading creates nothing; the toggle starts one write.
        let dir = root.join("gsettings").join(SCHEMA);
        std::fs::create_dir_all(&dir).unwrap();
        let _ = app.update(Message::Page(Page::Desktop));
        let _ = app.update(Message::Page(Page::DesktopMotion));
        assert_eq!(app.motion.current(), Some(&Ok(true)));
        assert!(!dir.join(KEY).exists());
        cache = UserInterface::build(app.settings_view(), size, cache, &mut renderer).into_cache();
        assert!(
            app.update(Message::Motion(motion::Message::Animations(false)))
                .units()
                > 0
        );
        assert_eq!(app.motion.shown(), Some(false));
        // The finished write reports; elsewhere, the toggle is ignored.
        let _ = app.update(Message::Motion(motion::Message::Written(false, Ok(false))));
        assert_eq!(app.status, "Apps now reduce motion");
        let _ = app.update(Message::Page(Page::Glance));
        assert_eq!(
            app.update(Message::Motion(motion::Message::Animations(true)))
                .units(),
            0
        );
        // The sidebar slide is an ordinary preference; others are kept.
        let _ = app.update(Message::Page(Page::DesktopMotion));
        assert!(app.config.sidebar_slide);
        let _ = app.update(Message::SidebarSlide(false));
        let saved: serde_json::Value =
            serde_json::from_slice(&std::fs::read(Config::path().unwrap()).unwrap()).unwrap();
        assert_eq!(saved["sidebar_slide"], false);
        assert_eq!(saved["future_field"], 42);
        let _ = UserInterface::build(app.settings_view(), size, cache, &mut renderer);
        // Capture actions that write need the fixture; the slide never does.
        assert!(matches!(
            capture_motion(&json!({"animations": false})),
            Some((_, true))
        ));
        assert!(matches!(
            capture_motion(&json!({"slide": true})),
            Some((_, false))
        ));
        assert!(!capture_allows(true, false));
    }

    #[test]
    fn automation_page_edits_rules_lays_out_and_holds_only_real_drafts() {
        if desktop_test_child(
            "automation_page_edits_rules_lays_out_and_holds_only_real_drafts",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::automation::{self as auto, ProfileRef};
        use automation::{DraftEdit, Kind, Message as Edit};
        use cosmic::iced::advanced::renderer::Headless;
        use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
        assert_eq!(Page::parse("desktop-automation"), Page::DesktopAutomation);
        // Time of day lives under Appearance now that Looks left the sidebar.
        assert_eq!(Page::DesktopAutomation.sidebar(), Page::Themes);
        let isolated = isolated_root();
        let live = live_tree(&isolated);
        let root = PathBuf::from(std::env::var_os(crate::desktop::store::FIXTURE_ENV).unwrap());
        std::fs::write(root.join("outputs"), "eDP-1\nDP-2\n").unwrap();
        std::fs::write(root.join("output-names"), "DP-2=Dell U2720Q\n").unwrap();
        let (mut app, _) = Settings::init(Core::default(), Page::Desktop);
        // Navigation may remember its destination; no applied state is written.
        let _ = app.update(Message::Page(Page::DesktopAutomation));
        assert!(app.automation.opened() && app.automation.writable());
        assert!(destination_independent_state(&root.join("state")).is_empty());
        let mut renderer =
            cosmic::iced::futures::executor::block_on(<cosmic::Renderer as Headless>::new(
                cosmic::font::default(),
                cosmic::iced::Pixels(14.),
                Some("tiny-skia"),
            ))
            .expect("headless renderer");
        let size = Size::new(820., 600.);
        let mut cache =
            UserInterface::build(app.settings_view(), size, Cache::default(), &mut renderer)
                .into_cache();
        // A schedule through the editor; the draft marks the navigation.
        let _ = app.update(Message::Automation(Edit::New(Kind::Schedule)));
        assert!(app.desktop_pending());
        let _ = app.update(Message::Automation(Edit::Draft(DraftEdit::Time(
            "21:30".into(),
        ))));
        let _ = app.update(Message::Automation(Edit::Draft(DraftEdit::Profile(
            ProfileRef::Preset("presentation".into()),
        ))));
        cache = UserInterface::build(app.settings_view(), size, cache, &mut renderer).into_cache();
        // Drafts survive a visit elsewhere; editor messages there are ignored.
        let _ = app.update(Message::Page(Page::Glance));
        let _ = app.update(Message::Automation(Edit::Save));
        let _ = app.update(Message::Page(Page::DesktopAutomation));
        assert!(app.automation.dirty());
        let _ = app.update(Message::Automation(Edit::Save));
        let settings = auto::load(app.automation.store().unwrap()).unwrap();
        assert!(settings.enabled && settings.rules.len() == 1);
        // A display rule editor and the populated list both fit.
        let _ = app.update(Message::Automation(Edit::New(Kind::Display)));
        cache = UserInterface::build(app.settings_view(), size, cache, &mut renderer).into_cache();
        let _ = app.update(Message::Automation(Edit::Cancel));
        // Completed direct choices leave no runtime hold.
        let _ = app.update(Message::Page(Page::DesktopDock));
        let _ = app.update(Message::DesktopEditor(desktop::Message::Anchor(
            crate::desktop::panels::Anchor::Left,
        )));
        let store = crate::desktop::DesktopStore::fixture(&root).unwrap();
        assert!(auto::read_hold(&store).is_empty());
        let _ = app.update(Message::DesktopEditor(desktop::Message::Discard));
        assert!(auto::read_hold(&store).is_empty());
        let _ = app.update(Message::DesktopEditor(desktop::Message::Anchor(
            crate::desktop::panels::Anchor::Left,
        )));
        assert!(auto::read_hold(&store).is_empty());
        app.on_app_exit();
        assert!(auto::read_hold(&store).is_empty());
        // Status and history from the desktop's state lay out too.
        let _ = app.update(Message::Page(Page::DesktopAutomation));
        let _ = app.update(Message::Automation(Edit::Pause(automation::PauseFor::Hour)));
        let _ = UserInterface::build(app.settings_view(), size, cache, &mut renderer);
        let _ = app.update(Message::Page(Page::Desktop));
        let _ = UserInterface::build(app.settings_view(), size, Cache::default(), &mut renderer);
        // Only the fixture's state was written; the live desktop is untouched.
        assert_eq!(live_tree(&isolated), live);
        assert!(
            root.join("config/cosmic").exists(),
            "the dock action was committed in the fixture"
        );
    }

    /// The redesigned Wallpaper & colors and Calendar pages, in COSMIC light
    /// and dark at compact and wide sizes: a real bundled wallpaper, the
    /// sample calendar account, and primary controls reachable through the
    /// compact stacked and wide paired layouts.
    #[test]
    fn settings_redesign_wallpaper_and_calendar_layout_in_light_and_dark() {
        if desktop_test_child(
            "settings_redesign_wallpaper_and_calendar_layout_in_light_and_dark",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::wallpaper::{BgEntry, BgSource, bundled_dir, bundled_path};
        use crate::native_test::Native;
        use cosmic::iced::Rectangle;
        use cosmic::iced::futures::StreamExt;
        fn settle(app: &mut Settings, task: Task<Message>) {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_time()
                .build()
                .unwrap();
            runtime.block_on(async {
                let mut tasks = std::collections::VecDeque::from([task]);
                while let Some(task) = tasks.pop_front() {
                    if let Some(mut stream) = cosmic::iced::runtime::task::into_stream(task) {
                        while let Some(action) = stream.next().await {
                            if let cosmic::iced::runtime::Action::Output(cosmic::Action::App(
                                message,
                            )) = action
                            {
                                tasks.push_back(app.update(message));
                            }
                        }
                    }
                }
            });
        }
        let root = isolated_root();
        let fixture = root.join("cosmic-root");
        let preferences = raw_preferences();
        let (probe, _) = Settings::init(Core::default(), Page::DesktopWallpaper);
        let bundled = bundled_dir(probe.wallpaper.store().unwrap());
        drop(probe);
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/wallpapers");
        for (name, _) in crate::config::Palette::CHOICES {
            let target = bundled_path(&bundled, name);
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::copy(assets.join(format!("{name}.jpg")), &target).unwrap();
        }
        let teal = bundled_path(&bundled, "teal");
        seed(
            &fixture.join("config/cosmic"),
            &[(
                "com.system76.CosmicBackground",
                "all",
                &ron::to_string(&BgEntry::new("all", BgSource::Path(teal.clone()))).unwrap(),
            )],
        );
        let before = fixture_files(&fixture);
        let visible = |rect: Rectangle, size: Size, id: &str| {
            assert!(
                rect.x >= 0.
                    && rect.y >= 0.
                    && rect.x + rect.width <= size.width
                    && rect.y + rect.height <= size.height - 48.,
                "{id} is visible after navigation: {rect:?} in {size:?}"
            );
        };
        let themes = [
            ("dark", cosmic::Theme::dark()),
            ("light", cosmic::Theme::light()),
        ];
        for size in [
            Size::new(820., 600.),
            Size::new(1024., 720.),
            Size::new(1120., 800.),
            Size::new(1280., 900.),
        ] {
            let (mut app, initial) = Settings::init(Core::default(), Page::DesktopWallpaper);
            let _ = app.update(Message::Resized(size));
            settle(&mut app, initial);
            drive_wallpaper(&mut app);
            assert_eq!(app.wallpaper.shown().image.as_deref(), Some(teal.as_path()));
            assert!(
                app.wallpaper.picture(app.wallpaper_screen()).is_some(),
                "the preview shows the selected picture"
            );
            let mut native = Native::new(size);
            let preview = native.bounds(app.settings_view(), "wallpaper-preview");
            let choose = native.bounds(app.settings_view(), "wallpaper-choose-picture");
            assert!(
                choose.x > preview.x + preview.width || choose.y > preview.y + preview.height,
                "the picture chooser sits beside or below the preview: {preview:?} {choose:?}"
            );
            assert!(
                (preview.width / preview.height - 16. / 9.).abs() < 0.05,
                "{preview:?}"
            );
            // The redesign keeps the preview compact (40% of the content,
            // at least 220 px) so the gallery stays in view.
            assert!(
                preview.width >= 220.,
                "readable wallpaper preview at {size:?}"
            );
            for id in [
                "wallpaper-choose-picture",
                "wallpaper-preview",
                "nav-general",
            ] {
                visible(native_reveal(&app, &mut native, id), size, id);
            }
            for (name, theme) in &themes {
                native.capture(
                    app.settings_view(),
                    theme,
                    &format!("redesign-wallpaper-{name}-{}", size.width),
                );
            }
            // Choosing a wallpaper shows and applies it at once; Undo puts
            // the previous one back, so the fixture ends unchanged.
            let task = app.update(Message::Wallpaper(wallpaper::Message::Select(
                wallpaper::Pick::Bundled("ocean".into()),
            )));
            settle(&mut app, task);
            drive_wallpaper(&mut app);
            assert_eq!(
                app.wallpaper.shown().image.as_deref(),
                Some(bundled_path(&bundled, "ocean").as_path())
            );
            for (name, theme) in &themes {
                native.capture(
                    app.settings_view(),
                    theme,
                    &format!("redesign-wallpaper-draft-{name}-{}", size.width),
                );
            }
            assert!(!app.wallpaper.dirty());
            send_settings(&mut app, Message::UndoDesktop);
            drive_wallpaper(&mut app);
            assert!(!app.error, "{}", app.status);
            assert_eq!(app.wallpaper.shown().image.as_deref(), Some(teal.as_path()));
            assert!(!app.wallpaper.dirty());

            // Calendar with the sample account; no private data.
            let _ = app.update(Message::Page(Page::Calendar));
            app.calendar.connection.backend = crate::calendar::Backend::Google;
            app.calendar.connection.account = "demo@example.com".into();
            app.calendar.connection.calendar_name = "Work".into();
            app.calendar.loading = false;
            let mut native = Native::new(size);
            native.scroll(app.settings_view(), "settings-content", 0.);
            let stage = native.bounds(app.settings_view(), "widget-preview-stage");
            let account = native.bounds(app.settings_view(), "calendar-account-options");
            assert!(
                stage.x + stage.width <= account.x
                    || account.x + account.width <= stage.x
                    || stage.y + stage.height <= account.y
                    || account.y + account.height <= stage.y,
                "preview and primary account action never overlap: {stage:?} {account:?}"
            );
            visible(account, size, "calendar-account-options");
            for id in ["calendar-account-options", "settings-back"] {
                visible(native_reveal(&app, &mut native, id), size, id);
            }
            for (name, theme) in &themes {
                native.capture(
                    app.settings_view(),
                    theme,
                    &format!("redesign-calendar-{name}-{}", size.width),
                );
            }
        }
        assert_eq!(raw_preferences(), preferences, "rendering saves nothing");
        // The applied and undone wallpaper records the one-time recovery
        // baseline; every desktop file itself is back as it was.
        let mut after = fixture_files(&fixture);
        after.retain(|path, _| !path.starts_with(fixture.join("state/desktop-recovery")));
        assert_eq!(after, before, "no desktop file changed");
    }
    pub(super) fn settle_settings(app: &mut Settings, task: Task<Message>) {
        use cosmic::iced::futures::StreamExt;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let mut tasks = std::collections::VecDeque::from([task]);
            while let Some(task) = tasks.pop_front() {
                if let Some(mut stream) = cosmic::iced::runtime::task::into_stream(task) {
                    while let Some(action) = stream.next().await {
                        if let cosmic::iced::runtime::Action::Output(cosmic::Action::App(message)) =
                            action
                        {
                            tasks.push_back(app.update(message));
                        }
                    }
                }
            }
        });
    }
    pub(super) fn send_settings(app: &mut Settings, message: Message) {
        let task = app.update(message);
        settle_settings(app, task);
    }
    /// The pause held Dock and Panel item edits wait for is over: sends
    /// what its timer sends (BAR-09).
    pub(super) fn pause_items(app: &mut Settings) {
        if app.desktop.items_held() {
            send_settings(app, Message::DesktopEditor(desktop::Message::Apply));
        }
    }
    /// Reveal a real control through the page scrollable before asserting its
    /// reachability. Scrolling never changes application configuration.
    pub(super) fn native_reveal(
        app: &Settings,
        native: &mut crate::native_test::Native,
        id: &str,
    ) -> cosmic::iced::Rectangle {
        let sidebar_entry = id.starts_with("nav-");
        let fixed = sidebar_entry
            // The dock and panel pages pin their picture.
            || (app.page.pins_bars()
                && (id == "desktop-scene"
                    || id.starts_with("bar-applet-")
                    || id.starts_with("bar-shift-")))
            || id.starts_with("rail-")
            || id.starts_with("canvas-")
            || matches!(
                id,
                "settings-search"
                    | "settings-back"
                    | "settings-undo"
                    | "undo-not-now"
                    | "undo-keep-current"
                    | "undo-reviewed"
                    | "undo-elsewhere"
                    | "undo-elsewhere-changes"
                    | "wallpaper-apply"
                    | "review-preview-conflicts"
                    | "profiles-confirm"
                    | "saved-islands-setup"
                    | "profiles-discard"
                    | "preview-undo"
                    | "studio-redo"
                    | "studio-close"
                    | "studio-review"
                    | "mix-save"
                    | "recipe-apply"
                    | "recipe-update"
                    | "recipe-not-now"
                    | "recipe-save"
                    | "recipe-discard"
                    | "wallpaper-discard"
                    | "setups-saved"
                    | "setups-explore"
                    | "mix-start"
                    | "destination-desktop-automation"
            );
        let viewport = if fixed {
            cosmic::iced::Rectangle::with_size(native.size)
        } else {
            native.bounds(app.settings_view(), "settings-viewport")
        };
        if sidebar_entry || !fixed {
            native.operate(
                app.settings_view(),
                Box::new(navigation::Reveal::target(id)),
            );
        }
        let bounds = native.bounds(app.settings_view(), id);
        assert!(
            bounds.x >= 0.
                && bounds.x + bounds.width <= native.size.width
                && bounds.y >= viewport.y
                && bounds.y + bounds.height <= viewport.y + viewport.height,
            "{id} must be visible after scrolling: {bounds:?} in {viewport:?}"
        );
        bounds
    }

    /// Clicks the on-screen text `text`, such as a segmented choice.
    fn native_click_text(app: &mut Settings, native: &mut crate::native_test::Native, text: &str) {
        use cosmic::iced::{Event, mouse};
        let at = native.text_bounds(app.settings_view(), text).center();
        for event in [
            mouse::Event::CursorMoved { position: at },
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            for message in native.event(app.settings_view(), Event::Mouse(event), at).0 {
                send_settings(app, message);
            }
        }
    }
    pub(super) fn native_click(
        app: &mut Settings,
        native: &mut crate::native_test::Native,
        id: &str,
    ) {
        use cosmic::iced::{Event, mouse};
        let rect = native_reveal(app, native, id);
        assert!(
            rect.x >= 0.
                && rect.y >= 0.
                && rect.x + rect.width <= native.size.width
                && rect.y + rect.height <= native.size.height,
            "{id}: {rect:?} in {:?}",
            native.size
        );
        for event in [
            mouse::Event::CursorMoved {
                position: rect.center(),
            },
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            for message in native
                .event(app.settings_view(), Event::Mouse(event), rect.center())
                .0
            {
                send_settings(app, message);
            }
        }
    }
    /// Types `text` into the accent's color picker, opening it from its
    /// control; `submit` presses "Use color".
    fn native_hex(
        app: &mut Settings,
        native: &mut crate::native_test::Native,
        text: &str,
        submit: bool,
    ) {
        use cosmic::widget::color_picker::ColorPickerUpdate;
        let target = if app.page == Page::Themes {
            color_well::Target::ThemeCustom
        } else {
            color_well::Target::Accent
        };
        let open = |app: &Settings| {
            app.color_well
                .as_ref()
                .is_some_and(|well| well.target == target)
        };
        if !open(app) {
            if app.page == Page::Themes {
                if app.profiles.custom.is_none() {
                    native_click(app, native, "theme-color-custom");
                }
                native_click(app, native, "theme-color-hex");
            } else {
                native_click(app, native, "colors-hex");
            }
        }
        assert!(open(app), "the accent's control opens the color picker");
        send_settings(
            app,
            Message::ColorWell(color_well::Message::Picker(ColorPickerUpdate::Input(
                text.into(),
            ))),
        );
        if submit {
            send_settings(
                app,
                Message::ColorWell(color_well::Message::Picker(ColorPickerUpdate::AppliedColor)),
            );
        }
    }

    #[test]
    fn architecture_equal_choices_are_explicit_and_have_one_durable_undo() {
        if desktop_test_child(
            "architecture_equal_choices_are_explicit_and_have_one_durable_undo",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let (mut app, _) = Settings::init(Core::default(), Page::Appearance);
        let value = app.config.appearance.opacity;
        send_settings(
            &mut app,
            Message::AppearanceValue(AppearanceControl::Opacity, value.into()),
        );
        assert!(raw_preferences().pointer("/appearance/overrides").is_none());
        send_settings(&mut app, Message::SaveAppearance);
        assert_eq!(
            Config::load().appearance.overrides & 1,
            1,
            "choosing the same value is still an intentional customization"
        );
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let action = store.latest_change().unwrap().unwrap();
        drop(app);
        let (mut app, _) = Settings::init(Core::default(), Page::Themes);
        assert_eq!(store.latest_change().unwrap().unwrap().id, action.id);
        send_settings(&mut app, Message::UndoDesktop);
        assert!(!app.error, "{}", app.status);
        assert_eq!(Config::load().appearance.overrides & 1, 0);
        assert!(store.latest_change().unwrap().is_none());
        send_settings(
            &mut app,
            Message::Wallpaper(wallpaper::Message::Palette("rose".into())),
        );
        let chosen = crate::desktop_theme::bytes(crate::config::Palette::named("rose").accent);
        send_settings(
            &mut app,
            Message::Profiles(profiles::Message::Select(profiles::Selection::Preset(
                "theme-outline",
            ))),
        );
        send_settings(&mut app, Message::Profiles(profiles::Message::Apply));
        assert_eq!(
            Config::load().appearance.accent,
            Some(chosen),
            "the first theme preserves an explicitly chosen palette"
        );
        send_settings(
            &mut app,
            Message::OpenBar(crate::desktop::panels::PanelKind::Dock),
        );
        let value = app
            .desktop
            .current()
            .unwrap()
            .opacity()
            .known()
            .copied()
            .unwrap();
        send_settings(
            &mut app,
            Message::DesktopEditor(desktop::Message::Opacity((value * 100.).round() as u8)),
        );
        send_settings(&mut app, Message::DesktopEditor(desktop::Message::Apply));
        assert!(Config::load().appearance.overrides & (1 << 8) != 0);
        assert!(
            app.profiles
                .custom_surfaces
                .contains(&crate::desktop::profiles::Domain::Dock),
            "equal explicit geometry still offers a scoped reset"
        );
        send_settings(
            &mut app,
            Message::ResetThemeSurface(crate::desktop::profiles::Domain::Dock),
        );
        assert_eq!(Config::load().appearance.overrides & (0x1f << 8), 0);
    }
    #[test]
    fn architecture_wallpaper_preview_keeps_color_and_scope_local_until_use() {
        if desktop_test_child(
            "architecture_wallpaper_preview_keeps_color_and_scope_local_until_use",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::wallpaper::{BgColor, WallpaperDraft};
        use wallpaper::{Message as Paper, Pick};
        let (mut app, _) = Settings::init(Core::default(), Page::DesktopWallpaper);
        drive_wallpaper(&mut app);
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let before = raw_preferences();
        let native = store.load(&WallpaperDraft::keys()).unwrap();
        // There is no Use step any more: a plain color wallpaper applies at
        // once, and so does each color choice after it, each one undoable.
        send_settings(
            &mut app,
            Message::Wallpaper(Paper::Select(Pick::Color(BgColor::Single([0.2, 0.6, 0.8])))),
        );
        drive_wallpaper(&mut app);
        {
            let window = app.window;
            send_settings(&mut app, Message::Resized(window));
        }
        drive_wallpaper(&mut app);
        assert_ne!(store.load(&WallpaperDraft::keys()).unwrap(), native);
        assert!(
            store
                .latest_change()
                .unwrap()
                .unwrap()
                .label
                .contains("Wallpaper")
        );
        send_settings(&mut app, Message::Wallpaper(Paper::SyncColors(false)));
        send_settings(&mut app, Message::Wallpaper(Paper::AutomaticColors(true)));
        drive_wallpaper(&mut app);
        assert!(Config::load().appearance.wallpaper_colors);
        assert!(!Config::load().appearance.sync_colors);
        // The footer's Undo walks back every applied change (Ctrl+Z on this
        // page undoes preview steps first).
        for _ in 0..4 {
            if raw_preferences() == before
                && store.load(&WallpaperDraft::keys()).unwrap() == native
            {
                break;
            }
            let shown = app.last_desktop_change.as_ref().map(|(_, _, id)| id.clone());
            send_settings(&mut app, Message::UndoDesktopShown(shown));
            drive_wallpaper(&mut app);
            assert!(!app.error, "{}", app.status);
        }
        assert_eq!(raw_preferences(), before);
        assert_eq!(store.load(&WallpaperDraft::keys()).unwrap(), native);
    }
    #[test]
    fn architecture_theme_scope_is_local_and_widgets_only_is_enforced() {
        if desktop_test_child(
            "architecture_theme_scope_is_local_and_widgets_only_is_enforced",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use profiles::{Message as Look, Selection};
        let (mut app, _) = Settings::init(Core::default(), Page::Themes);
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let native = store
            .load(&crate::desktop::appearance::AppearanceDraft::keys())
            .unwrap();
        let before = raw_preferences();
        // The scope and a style each apply as soon as they are chosen; the
        // scope comes first so the style never reaches the system.
        send_settings(&mut app, Message::Profiles(Look::ThemeScope(false)));
        for job in app.profiles.take_theme_jobs() {
            send_settings(&mut app, Message::Profiles(job.run()));
        }
        assert!(!Config::load().appearance.sync_colors);
        send_settings(
            &mut app,
            Message::Profiles(Look::Select(Selection::Preset("theme-outline"))),
        );
        for job in app.profiles.take_theme_jobs() {
            send_settings(&mut app, Message::Profiles(job.run()));
        }
        if app.profiles.review_open() && app.profiles.can_apply() {
            send_settings(&mut app, Message::Profiles(Look::Apply));
        }
        assert_eq!(
            Config::load().appearance.family,
            Some(crate::desktop_theme::Family::Outline)
        );
        assert!(!Config::load().appearance.sync_colors);
        // Widgets only: the system appearance is never touched.
        assert_eq!(
            store
                .load(&crate::desktop::appearance::AppearanceDraft::keys())
                .unwrap(),
            native
        );
        assert!(matches!(app.profiles.selection(), Selection::Current));
        // Undo restores the preferences from before both choices.
        while raw_preferences() != before && app.last_desktop_change.is_some() {
            let previous = raw_preferences();
            send_settings(&mut app, Message::UndoDesktop);
            assert!(!app.error, "{}", app.status);
            if raw_preferences() == previous {
                break;
            }
        }
        assert_eq!(raw_preferences(), before);
    }
    #[test]
    fn architecture_hiding_widgets_keeps_applied_background_policy_running() {
        if desktop_test_child(
            "architecture_hiding_widgets_keeps_applied_background_policy_running",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::wallpaper::{BgColor, BgEntry, BgSource, automatic, shared_key};
        Config::save_appearance(json!({"color_policy":"wallpaper","wallpaper_colors":true}))
            .unwrap();
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let path = store.user_path(&shared_key());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            path,
            ron::to_string(&BgEntry::new(
                "all",
                BgSource::Color(BgColor::Single([0.4, 0.7, 0.2])),
            ))
            .unwrap(),
        )
        .unwrap();
        let (mut app, _) = Settings::init(Core::default(), Page::General);
        send_settings(&mut app, Message::Desktop(false));
        assert!(!Config::load().widgets_visible);
        assert!(Config::load().appearance.wallpaper_colors);
        assert!(!app.busy);
        let manual = store.latest_change().unwrap().unwrap();
        automatic::commit(&store, automatic::prepare(&store).unwrap().unwrap()).unwrap();
        assert_eq!(store.latest_change().unwrap().unwrap().id, manual.id);
        assert!(!automatic::paused(&store));
        assert!(Config::load().appearance.accent.is_some());
    }
    #[test]
    fn architecture_undo_rechecks_the_displayed_action_identity() {
        if desktop_test_child(
            "architecture_undo_rechecks_the_displayed_action_identity",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let (mut app, initial) = Settings::init(Core::default(), Page::Clock);
        settle_settings(&mut app, initial);
        send_settings(&mut app, Message::ClockFormat(false));
        let shown = app.last_desktop_change.clone().unwrap();
        crate::desktop::actions::in_action("Outside choice", || {
            Config::save_appearance(json!({"opacity":73}))
        })
        .unwrap();
        let before = raw_preferences();
        send_settings(&mut app, Message::UndoDesktop);
        assert!(app.error, "an unseen newer action must be reviewed first");
        assert_eq!(raw_preferences(), before);
        assert_ne!(app.last_desktop_change.clone().unwrap().2, shown.2);
        send_settings(&mut app, Message::UndoDesktop);
        assert!(!app.error, "{}", app.status);
        assert_ne!(raw_preferences()["appearance"]["opacity"], 73);
        assert_eq!(Config::load().clock.format_24h, false);
    }
    #[test]
    fn independent_r1_submit_color_after_scope_change() {
        if desktop_test_child(
            "independent_r1_submit_color_after_scope_change",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let (mut app, initial) = Settings::init(Core::default(), Page::Themes);
        settle_settings(&mut app, initial);
        send_settings(
            &mut app,
            Message::Wallpaper(wallpaper::Message::AccentText("#336699".into())),
        );
        assert_eq!(app.profiles.custom.as_deref(), Some("#336699"));
        let before = raw_preferences();
        send_settings(
            &mut app,
            Message::Wallpaper(wallpaper::Message::SyncColors(false)),
        );
        assert!(!app.profiles.color_preferences(&app.config).sync_colors);
        // The scope applies at once and takes the typed color with it.
        assert_ne!(raw_preferences(), before, "scope applies immediately");
        assert_eq!(Config::load().appearance.accent, Some([51, 102, 153]));
        assert!(!Config::load().appearance.sync_colors);
        let applied = raw_preferences();
        send_settings(
            &mut app,
            Message::Wallpaper(wallpaper::Message::AccentSubmit),
        );
        assert_eq!(
            raw_preferences(),
            applied,
            "obsolete completion cannot apply Colors again"
        );
        assert_eq!(Config::load().appearance.accent, Some([51, 102, 153]));
        assert!(!Config::load().appearance.sync_colors);
    }

    #[test]
    fn independent_r1_unfinished_hex_does_not_block_mode_or_other_inspectors() {
        if desktop_test_child(
            "independent_r1_unfinished_hex_does_not_block_mode_or_other_inspectors",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::appearance::{ColorRole, SystemMode};
        let (mut app, initial) = Settings::init(Core::default(), Page::DesktopAppearance);
        settle_settings(&mut app, initial);
        send_settings(
            &mut app,
            Message::SystemAppearance(system_appearance::Message::HexInput(
                ColorRole::Accent,
                "#F".into(),
            )),
        );
        send_settings(
            &mut app,
            Message::SystemAppearance(system_appearance::Message::Mode(SystemMode::Light)),
        );
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let draft = crate::desktop::appearance::AppearanceDraft::load(&store).unwrap();
        assert_eq!(draft.mode().known(), Some(&SystemMode::Light));
        assert_eq!(
            app.system_appearance.hex_text(ColorRole::Accent),
            Some("#F")
        );
        send_settings(
            &mut app,
            Message::OpenBar(crate::desktop::panels::PanelKind::Dock),
        );
        send_settings(
            &mut app,
            Message::DesktopEditor(desktop::Message::Anchor(
                crate::desktop::panels::Anchor::Left,
            )),
        );
        let dock = crate::desktop::panels::PanelDraft::load(
            &store,
            crate::desktop::panels::PanelKind::Dock,
        )
        .unwrap();
        assert_eq!(
            dock.anchor().known(),
            Some(&crate::desktop::panels::Anchor::Left)
        );
    }

    #[test]
    fn independent_r1_segmented_dock_corners_commit_directly() {
        if desktop_test_child(
            "independent_r1_segmented_dock_corners_commit_directly",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let (mut app, initial) = Settings::init(Core::default(), Page::DesktopDock);
        settle_settings(&mut app, initial);
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let old = app
            .desktop
            .current()
            .unwrap()
            .radius()
            .known()
            .copied()
            .unwrap();
        let next = if old == 0 { 12 } else { 0 };
        // This is the real event emitted by the Square/Rounded/Pill segmented control.
        send_settings(
            &mut app,
            Message::DesktopEditor(desktop::Message::RadiusChoice(next)),
        );
        let dock = crate::desktop::panels::PanelDraft::load(
            &store,
            crate::desktop::panels::PanelKind::Dock,
        )
        .unwrap();
        assert_eq!(
            dock.radius().known(),
            Some(&next),
            "the completed segmented choice must persist without touching a second control"
        );
    }

    #[test]
    fn independent_r1_native_slider_keyboard_completion() {
        if desktop_test_child(
            "independent_r1_native_slider_keyboard_completion",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use cosmic::iced::{Event, Point, Size, keyboard};
        let (mut app, initial) = Settings::init(Core::default(), Page::DesktopDock);
        settle_settings(&mut app, initial);
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let old = app
            .desktop
            .current()
            .unwrap()
            .opacity()
            .known()
            .copied()
            .unwrap();
        let value = (old * 100.).round() as u32;
        let mut native = crate::native_test::Native::new(Size::new(400., 60.));
        let slider = |value| {
            cosmic::widget::slider(0u32..=100, value, |value| {
                Message::DesktopEditor(desktop::Message::Opacity(value as u8))
            })
            .on_release(Message::DesktopEditor(desktop::Message::Apply))
            .step(1u32)
            .width(cosmic::iced::Length::Fill)
        };
        let slider = |value| {
            view::completed_slider(
                slider(value).into(),
                Message::DesktopEditor(desktop::Message::Apply),
            )
        };
        let key = keyboard::Key::Named(keyboard::key::Named::ArrowDown);
        let press = Event::Keyboard(keyboard::Event::KeyPressed {
            modified_key: key.clone(),
            key: key.clone(),
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::ArrowDown),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
            text: None,
            repeat: false,
        });
        let release = Event::Keyboard(keyboard::Event::KeyReleased {
            modified_key: key.clone(),
            key,
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::ArrowDown),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
        });
        let messages = native.event(slider(value), press, Point::new(200., 8.)).0;
        assert!(
            messages
                .iter()
                .any(|m| matches!(m, Message::DesktopEditor(desktop::Message::Opacity(_)))),
            "native slider must receive the key"
        );
        for message in messages {
            send_settings(&mut app, message);
        }
        for message in native
            .event(slider(value - 1), release, Point::new(200., 8.))
            .0
        {
            send_settings(&mut app, message);
        }
        let dock = crate::desktop::panels::PanelDraft::load(
            &store,
            crate::desktop::panels::PanelKind::Dock,
        )
        .unwrap();
        assert!(
            (dock.opacity().known().copied().unwrap() - (value - 1) as f32 / 100.).abs() < 0.001,
            "completed native key gesture must persist"
        );
    }
    fn repair_slider_event(pressed: bool, repeat: bool) -> cosmic::iced::Event {
        use cosmic::iced::keyboard::{self, key};
        let key = keyboard::Key::Named(key::Named::ArrowDown);
        let physical_key = key::Physical::Code(key::Code::ArrowDown);
        cosmic::iced::Event::Keyboard(if pressed {
            keyboard::Event::KeyPressed {
                modified_key: key.clone(),
                key,
                physical_key,
                location: keyboard::Location::Standard,
                modifiers: keyboard::Modifiers::empty(),
                text: None,
                repeat,
            }
        } else {
            keyboard::Event::KeyReleased {
                modified_key: key.clone(),
                key,
                physical_key,
                location: keyboard::Location::Standard,
                modifiers: keyboard::Modifiers::empty(),
            }
        })
    }

    #[test]
    fn repair_r1_corner_choices_and_advanced_radius_have_separate_completion() {
        if desktop_test_child(
            "repair_r1_corner_choices_and_advanced_radius_have_separate_completion",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::panels::{MAX_RADIUS, PanelDraft, PanelKind};
        let (mut app, initial) = Settings::init(Core::default(), Page::DesktopDock);
        settle_settings(&mut app, initial);
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        for kind in PanelKind::ALL {
            send_settings(&mut app, Message::OpenBar(kind));
            for value in [0, 12, MAX_RADIUS] {
                let before = PanelDraft::load(&store, kind)
                    .unwrap()
                    .radius()
                    .known()
                    .copied()
                    .unwrap();
                send_settings(
                    &mut app,
                    Message::DesktopEditor(desktop::Message::RadiusChoice(value)),
                );
                assert_eq!(
                    PanelDraft::load(&store, kind).unwrap().radius().known(),
                    Some(&value)
                );
                assert!(!app.desktop.current().unwrap().dirty());
                assert!(store.latest_change().unwrap().is_some());
                send_settings(&mut app, Message::UndoDesktop);
                assert_eq!(
                    PanelDraft::load(&store, kind).unwrap().radius().known(),
                    Some(&before)
                );
            }
            let before = PanelDraft::load(&store, kind)
                .unwrap()
                .radius()
                .known()
                .copied()
                .unwrap();
            for value in [5, 7] {
                send_settings(
                    &mut app,
                    Message::DesktopEditor(desktop::Message::Radius(value)),
                );
            }
            assert_eq!(
                PanelDraft::load(&store, kind).unwrap().radius().known(),
                Some(&before)
            );
            send_settings(&mut app, Message::DesktopEditor(desktop::Message::Apply));
            assert_eq!(
                PanelDraft::load(&store, kind).unwrap().radius().known(),
                Some(&7)
            );
            send_settings(&mut app, Message::UndoDesktop);
            assert_eq!(
                PanelDraft::load(&store, kind).unwrap().radius().known(),
                Some(&before)
            );
        }
    }

    #[test]
    fn repair_r1_repeated_keyboard_slider_gestures_are_scoped_and_guarded() {
        if desktop_test_child(
            "repair_r1_repeated_keyboard_slider_gestures_are_scoped_and_guarded",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::panels::{PanelDraft, PanelKind};
        use cosmic::iced::{Length, Point, Size};
        let (mut app, initial) = Settings::init(Core::default(), Page::Themes);
        settle_settings(&mut app, initial);
        send_settings(
            &mut app,
            Message::Wallpaper(wallpaper::Message::AccentText("#12".into())),
        );
        send_settings(&mut app, Message::OpenBar(PanelKind::Dock));
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let opacity = || {
            (PanelDraft::load(&store, PanelKind::Dock)
                .unwrap()
                .opacity()
                .known()
                .copied()
                .unwrap()
                * 100.)
                .round() as u32
        };
        let before = opacity();
        let mut native = crate::native_test::Native::new(Size::new(400., 60.));
        let slider = |value| {
            view::completed_slider(
                cosmic::widget::slider(0u32..=100, value, |v| {
                    Message::DesktopEditor(desktop::Message::Opacity(v as u8))
                })
                .on_release(Message::DesktopEditor(desktop::Message::Apply))
                .width(Length::Fill)
                .into(),
                Message::DesktopEditor(desktop::Message::Apply),
            )
        };
        for step in 0..3 {
            for message in native
                .event(
                    slider(before - step),
                    repair_slider_event(true, step != 0),
                    Point::new(200., 8.),
                )
                .0
            {
                send_settings(&mut app, message);
            }
            assert_eq!(opacity(), before, "a held key has not completed");
        }
        for message in native
            .event(
                slider(before - 3),
                repair_slider_event(false, false),
                Point::new(410., 8.),
            )
            .0
        {
            send_settings(&mut app, message);
        }
        assert_eq!(
            opacity(),
            before - 3,
            "release completes even after the pointer left"
        );
        let after_gesture = raw_preferences();
        send_settings(&mut app, Message::Page(Page::Themes));
        assert_eq!(app.profiles.custom.as_deref(), Some("#12"));
        assert_eq!(
            raw_preferences(),
            after_gesture,
            "returning to text does not submit it"
        );
        send_settings(&mut app, Message::OpenBar(PanelKind::Dock));
        send_settings(&mut app, Message::UndoDesktop);
        assert_eq!(opacity(), before, "one Undo reverses all repeats");
        // A later external value during another held key is never overwritten.
        for message in native
            .event(
                slider(before),
                repair_slider_event(true, false),
                Point::new(200., 8.),
            )
            .0
        {
            send_settings(&mut app, message);
        }
        let key = crate::desktop::store::ConfigKey::new(PanelKind::Dock.namespace(), 1, "opacity")
            .unwrap();
        std::fs::write(store.user_path(&key), "0.41").unwrap();
        for message in native
            .event(
                slider(before - 1),
                repair_slider_event(false, false),
                Point::new(200., 8.),
            )
            .0
        {
            send_settings(&mut app, message);
        }
        assert_eq!(opacity(), 41);
        assert!(matches!(
            app.desktop.notice,
            Some(desktop::Notice::Error(_))
        ));
        // The same wrapper completes a widget preference, without submitting text.
        send_settings(&mut app, Message::Page(Page::Appearance));
        let before = Config::load().appearance.opacity;
        let slider = |value| {
            view::completed_slider(
                cosmic::widget::slider(70u8..=100, value, |v| {
                    Message::AppearanceValue(AppearanceControl::Opacity, u16::from(v))
                })
                .on_release(Message::SaveAppearance)
                .width(Length::Fill)
                .into(),
                Message::SaveAppearance,
            )
        };
        let mut native = crate::native_test::Native::new(Size::new(400., 60.));
        for message in native
            .event(
                slider(before),
                repair_slider_event(true, false),
                Point::new(200., 8.),
            )
            .0
        {
            send_settings(&mut app, message);
        }
        assert_eq!(Config::load().appearance.opacity, before);
        for message in native
            .event(
                slider(before - 1),
                repair_slider_event(false, false),
                Point::new(200., 8.),
            )
            .0
        {
            send_settings(&mut app, message);
        }
        assert_eq!(Config::load().appearance.opacity, before - 1);
        let after_gesture = raw_preferences();
        send_settings(&mut app, Message::Page(Page::Themes));
        assert_eq!(app.profiles.custom.as_deref(), Some("#12"));
        assert_eq!(
            raw_preferences(),
            after_gesture,
            "unrelated edits do not submit text"
        );
        send_settings(&mut app, Message::Page(Page::Appearance));
        send_settings(&mut app, Message::UndoDesktop);
        assert_eq!(Config::load().appearance.opacity, before);
    }
    fn r2_native_event(
        app: &mut Settings,
        native: &mut crate::native_test::Native,
        event: cosmic::iced::Event,
        point: cosmic::iced::Point,
    ) -> Vec<Message> {
        let messages = native.event(app.settings_view(), event, point).0;
        for message in messages.clone() {
            send_settings(app, message);
        }
        messages
    }
    #[test]
    fn independent_r2_real_view_corner_buttons_and_slider_boundaries() {
        if desktop_test_child(
            "independent_r2_real_view_corner_buttons_and_slider_boundaries",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::panels::{MAX_RADIUS, PanelDraft, PanelKind};
        use cosmic::iced::{Event, Point, Size, keyboard, mouse, window};
        let (mut app, initial) = Settings::init(Core::default(), Page::DesktopDock);
        settle_settings(&mut app, initial);
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let opacity = |kind| {
            (PanelDraft::load(&store, kind)
                .unwrap()
                .opacity()
                .known()
                .copied()
                .unwrap()
                * 100.)
                .round() as u32
        };
        for kind in PanelKind::ALL {
            send_settings(&mut app, Message::OpenBar(kind));
            let _ = app.update(Message::ObjectTab(
                crate::settings::navigation::ObjectTab::Design,
            ));
            // Each bar's own corners wait in its folded section.
            send_settings(&mut app, Message::DesktopEditor(desktop::Message::Advanced(true)));
            let mut native = crate::native_test::Native::new(Size::new(1024., 1400.));
            for (label, radius) in
                [("Square", 0), ("Rounded", 12), ("Pill", MAX_RADIUS)].into_iter()
            {
                let before = PanelDraft::load(&store, kind)
                    .unwrap()
                    .radius()
                    .known()
                    .copied()
                    .unwrap();
                let point =
                    native_reveal(&app, &mut native, &format!("native-bar-radius-{radius}"))
                        .center();
                assert!(point.y < native.size.height, "{label} visible");
                r2_native_event(
                    &mut app,
                    &mut native,
                    Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                    point,
                );
                let messages = r2_native_event(
                    &mut app,
                    &mut native,
                    Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
                    point,
                );
                assert!(messages.iter().any(|m|matches!(m,Message::DesktopEditor(desktop::Message::RadiusChoice(n)) if *n==radius)),"actual {kind:?} {label} wiring: {messages:?}");
                assert_eq!(
                    PanelDraft::load(&store, kind).unwrap().radius().known(),
                    Some(&radius)
                );
                let action = store
                    .latest_change()
                    .unwrap()
                    .expect("completed choice has Undo");
                let undo_label = format!("Undo {}", action.label);
                let point = native
                    .text_bounds(app.settings_view(), &undo_label)
                    .center();
                for event in [
                    mouse::Event::ButtonPressed(mouse::Button::Left),
                    mouse::Event::ButtonReleased(mouse::Button::Left),
                ] {
                    r2_native_event(&mut app, &mut native, Event::Mouse(event), point);
                }
                assert_eq!(
                    PanelDraft::load(&store, kind).unwrap().radius().known(),
                    Some(&before)
                );
                assert!(
                    store.latest_change().unwrap().is_none(),
                    "one click, one Undo"
                );
            }
            let arrow = |pressed, repeat| repair_slider_event(pressed, repeat);
            let bounds = native_reveal(&app, &mut native, "native-bar-opacity");
            let point = Point::new(bounds.center_x(), bounds.y + bounds.height - 8.);
            let before = opacity(kind);
            for i in 0..3 {
                let messages = r2_native_event(&mut app, &mut native, arrow(true, i > 0), point);
                assert!(
                    messages
                        .iter()
                        .any(|m| matches!(m, Message::DesktopEditor(desktop::Message::Opacity(_)))),
                    "actual opacity slider receives arrow at {point:?}: {messages:?}"
                );
                assert_eq!(opacity(kind), before, "repeat has not completed");
            }
            let mut unrelated = arrow(false, false);
            if let Event::Keyboard(keyboard::Event::KeyReleased { physical_key, .. }) =
                &mut unrelated
            {
                *physical_key = keyboard::key::Physical::Code(keyboard::key::Code::KeyA);
            }
            r2_native_event(&mut app, &mut native, unrelated, point);
            assert_eq!(opacity(kind), before, "unrelated release must not complete");
            r2_native_event(
                &mut app,
                &mut native,
                arrow(false, false),
                Point::new(-20., -20.),
            );
            // The slider shows how see-through the bar is, so a step down
            // makes it more opaque.
            assert_eq!(
                opacity(kind),
                before + 3,
                "matching release completes outside slider"
            );
            send_settings(&mut app, Message::UndoDesktop);
            assert_eq!(opacity(kind), before, "one Undo restores all repeats");
            assert!(
                store.latest_change().unwrap().is_none(),
                "no duplicate completion/history"
            );
            r2_native_event(&mut app, &mut native, arrow(true, false), point);
            r2_native_event(
                &mut app,
                &mut native,
                Event::Window(window::Event::Unfocused),
                Point::new(-20., -20.),
            );
            assert_eq!(
                opacity(kind),
                before + 1,
                "focus loss completes changed key gesture"
            );
            r2_native_event(&mut app, &mut native, arrow(false, false), point);
            send_settings(&mut app, Message::UndoDesktop);
            assert_eq!(opacity(kind), before);
            assert!(
                store.latest_change().unwrap().is_none(),
                "later release after focus loss is not a second action"
            );
            r2_native_event(
                &mut app,
                &mut native,
                Event::Keyboard(keyboard::Event::ModifiersChanged(keyboard::Modifiers::CTRL)),
                point,
            );
            r2_native_event(
                &mut app,
                &mut native,
                Event::Mouse(mouse::Event::WheelScrolled {
                    delta: mouse::ScrollDelta::Lines { x: 0., y: -1. },
                }),
                point,
            );
            assert_eq!(
                opacity(kind),
                before + 1,
                "Ctrl+wheel completes without pointer release"
            );
            send_settings(&mut app, Message::UndoDesktop);
            r2_native_event(
                &mut app,
                &mut native,
                Event::Keyboard(keyboard::Event::ModifiersChanged(
                    keyboard::Modifiers::empty(),
                )),
                point,
            );
            r2_native_event(
                &mut app,
                &mut native,
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                point,
            );
            assert_eq!(opacity(kind), before, "pointer movement stays local");
            r2_native_event(
                &mut app,
                &mut native,
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
                Point::new(-20., -20.),
            );
            assert_ne!(opacity(kind), before, "pointer release still completes");
            send_settings(&mut app, Message::UndoDesktop);
            assert_eq!(opacity(kind), before);
            assert!(store.latest_change().unwrap().is_none());
        }
    }
    #[test]
    fn review_r1_repair_action_visibility_tracks_persisted_provenance() {
        if desktop_test_child(
            "review_r1_repair_action_visibility_tracks_persisted_provenance",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let (mut app, initial) = Settings::init(Core::default(), Page::Themes);
        settle_settings(&mut app, initial);
        let mut native = crate::native_test::Native::new(cosmic::iced::Size::new(1024., 1400.));
        for (family, marker, visible) in [
            (Some(crate::desktop_theme::Family::Paper), 0, true),
            (Some(crate::desktop_theme::Family::Paper), 1, false),
            (None, 0, false),
        ] {
            let path = Config::path().unwrap();
            let mut raw: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            raw["appearance"]["family"] = serde_json::json!(family);
            raw["appearance"]["native_mode_palettes"] = serde_json::json!(marker);
            std::fs::write(path, raw.to_string()).unwrap();
            app.config = Config::load();
            assert_eq!(
                native
                    .try_bounds(app.settings_view(), "theme-matching-repair")
                    .is_some(),
                visible
            );
        }
    }

    #[test]
    fn independent_r2_native_retained_text_uses_current_scope_and_preserves_outside_fields() {
        if desktop_test_child(
            "independent_r2_native_retained_text_uses_current_scope_and_preserves_outside_fields",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use cosmic::iced::Size;
        let (mut app, initial) = Settings::init(Core::default(), Page::Themes);
        settle_settings(&mut app, initial);
        let mut native = crate::native_test::Native::new(Size::new(1024., 1000.));
        send_settings(&mut app, Message::Resized(native.size));
        native_hex(&mut app, &mut native, "#336699", false);
        send_settings(
            &mut app,
            Message::Wallpaper(wallpaper::Message::SyncColors(false)),
        );
        // The typed code waits in the picker until "Use color"; the scope
        // applies at once on its own.
        assert_ne!(app.profiles.custom.as_deref(), Some("#336699"));
        assert!(!Config::load().appearance.sync_colors);
        let path = Config::path().unwrap();
        let mut outside: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        outside["clock"]["show_date"] = serde_json::json!(false);
        outside["appearance"]["accent"] = serde_json::json!([71, 82, 93]);
        std::fs::write(&path, outside.to_string()).unwrap();
        native_hex(&mut app, &mut native, "#336699", true);
        assert_eq!(raw_preferences(), outside, "Use color still writes nothing");
        // The submission is planned from the fresh preferences, so Apply
        // writes the color and keeps the outside fields.
        send_settings(&mut app, Message::Profiles(profiles::Message::Apply));
        assert_eq!(Config::load().appearance.accent, Some([51, 102, 153]));
        assert!(!Config::load().appearance.sync_colors);
        assert!(!Config::load().clock.show_date);
        let shown = app.last_desktop_change.as_ref().map(|(_, _, id)| id.clone());
        send_settings(&mut app, Message::UndoDesktopShown(shown));
        assert_eq!(
            Config::load().appearance.accent,
            Some([71, 82, 93]),
            "Undo restores the fresh submission baseline"
        );
        assert!(!Config::load().clock.show_date);
    }

    #[test]
    fn independent_r2_panel_corners_complete_from_actual_view() {
        if desktop_test_child(
            "independent_r2_panel_corners_complete_from_actual_view",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use crate::desktop::panels::{PanelDraft, PanelKind};
        use cosmic::iced::{Event, Size, mouse};
        let (mut app, initial) = Settings::init(Core::default(), Page::DesktopDock);
        settle_settings(&mut app, initial);
        send_settings(&mut app, Message::OpenBar(PanelKind::Panel));
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let _ = app.update(Message::ObjectTab(
            crate::settings::navigation::ObjectTab::Design,
        ));
        send_settings(&mut app, Message::DesktopEditor(desktop::Message::Advanced(true)));
        let mut native = crate::native_test::Native::new(Size::new(1024., 1400.));
        let old = PanelDraft::load(&store, PanelKind::Panel)
            .unwrap()
            .radius()
            .known()
            .copied()
            .unwrap();
        assert_ne!(old, 0);
        let point = native_reveal(&app, &mut native, "native-bar-radius-0").center();
        r2_native_event(
            &mut app,
            &mut native,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            point,
        );
        let messages = r2_native_event(
            &mut app,
            &mut native,
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            point,
        );
        eprintln!(
            "actual Panel Square event: {messages:?}; displayed={:?}; disk={:?}; history={:?}",
            app.desktop.current().unwrap().radius().known(),
            PanelDraft::load(&store, PanelKind::Panel)
                .unwrap()
                .radius()
                .known(),
            store.latest_change().unwrap().map(|v| v.label)
        );
        native.capture(
            app.settings_view(),
            &window_style::current(&app.config),
            "panel-square-completed",
        );
        assert_eq!(
            PanelDraft::load(&store, PanelKind::Panel)
                .unwrap()
                .radius()
                .known(),
            Some(&0),
            "completed Panel corner click must persist"
        );
        send_settings(&mut app, Message::UndoDesktop);
        assert_eq!(
            PanelDraft::load(&store, PanelKind::Panel)
                .unwrap()
                .radius()
                .known(),
            Some(&old)
        );
        assert!(
            store.latest_change().unwrap().is_none(),
            "one actual click creates one Undo"
        );
    }
    #[test]
    fn task2n1_legacy_repair_has_clickable_confirmation_at_supported_sizes() {
        if desktop_test_child(
            "task2n1_legacy_repair_has_clickable_confirmation_at_supported_sizes",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use cosmic::iced::{Event, mouse};
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let key = crate::desktop::ConfigKey::new("com.system76.CosmicPanel.Dock", 1, "background")
            .unwrap();
        let path = store.user_path(&key);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        for (size, maximized) in [
            (Size::new(1280., 800.), false),
            (Size::new(1280., 800.), true),
            (Size::new(1280., 720.), true),
            (Size::new(820., 600.), false),
        ] {
            std::fs::write(Config::path().unwrap(),r#"{"appearance":{"family":"frosted","native_mode_palettes":0,"sync_colors":true},"setup_dismissed":true}"#).unwrap();
            std::fs::write(&path, "Color((0.1,0.2,0.3))").unwrap();
            let (mut app, initial) = Settings::init(Core::default(), Page::Themes);
            settle_settings(&mut app, initial);
            app.core.window.is_maximized = maximized;
            send_settings(&mut app, Message::Resized(size));
            let mut native = crate::native_test::Native::new(size);
            // Use the full window view, including its real header and pinned
            // footer. Only pointer-generated messages may select or apply Repair.
            let click = |app: &mut Settings, native: &mut crate::native_test::Native, id: &str| {
                // The row sits below the styles; scroll it into view first.
                native.operate(app.view(), Box::new(navigation::Reveal::target(id)));
                let rect = native.bounds(app.view(), id);
                assert!(
                    rect.x >= 0.
                        && rect.y >= 0.
                        && rect.x + rect.width <= size.width
                        && rect.y + rect.height <= size.height,
                    "{id}: {rect:?} in {size:?}"
                );
                let mut emitted = false;
                for event in [
                    mouse::Event::CursorMoved {
                        position: rect.center(),
                    },
                    mouse::Event::ButtonPressed(mouse::Button::Left),
                    mouse::Event::ButtonReleased(mouse::Button::Left),
                ] {
                    for message in native
                        .event(app.view(), Event::Mouse(event), rect.center())
                        .0
                    {
                        emitted = true;
                        send_settings(app, message);
                    }
                }
                assert!(emitted, "rendered {id} must emit a real pointer action");
            };
            // On Appearance, Fix applies at once as one undoable change.
            click(&mut app, &mut native, "theme-matching-repair");
            assert_eq!(app.page, Page::Themes);
            assert_eq!(
                Config::load().appearance.native_mode_palettes,
                1,
                "the pointer action must commit Repair"
            );
            assert_eq!(std::fs::read_to_string(&path).unwrap(), "ThemeDefault");
            native.capture(
                app.view(),
                &window_style::current(&app.config),
                &format!(
                    "n1-repair-applied-{}x{}-max{}",
                    size.width, size.height, maximized
                ),
            );
        }
    }

    #[test]
    fn islands_toggle_check_again_retains_fresh_status() {
        if desktop_test_child(
            "islands_toggle_check_again_retains_fresh_status",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let root = store.fixture_root().unwrap();
        crate::desktop::islands::fixture_installed(root);
        crate::test_env::native_worker(&root, true);
        std::fs::write(root.join("status-islands-probe.py"),
            "import pathlib\nprint((pathlib.Path(__file__).parent/'islands-installation.json').read_text())\n").unwrap();
        let (mut app, initial) = Settings::init(Core::default(), Page::DesktopDock);
        settle_settings(&mut app, initial);
        let path = root.join("islands-installation.json");
        let original = std::fs::read(&path).unwrap();
        let generation = app.installation_generation;
        // Discover a package removed outside Settings through the exact banner
        // message, then discover its return through the same control.
        let mut absent: serde_json::Value = serde_json::from_slice(&original).unwrap();
        absent["installation"] = "absent".into();
        absent["provenance"] = serde_json::Value::Null;
        std::fs::write(&path, serde_json::to_vec(&absent).unwrap()).unwrap();
        send_settings(
            &mut app,
            Message::DesktopEditor(desktop::Message::Islands(desktop::islands::Edit::Check)),
        );
        assert!(!app.desktop.islands.installation.installed());
        assert!(app.installation_generation > generation);
        std::fs::write(&path, original).unwrap();
        send_settings(
            &mut app,
            Message::DesktopEditor(desktop::Message::Islands(desktop::islands::Edit::Check)),
        );
        assert!(app.desktop.islands.installation.installed());
        assert!(!app.installation_busy);
    }

    #[test]
    fn runtime_boundary_worker_one_observation_and_whole_refresh_deadline() {
        if desktop_test_child(
            "runtime_boundary_worker_one_observation_and_whole_refresh_deadline",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let root = store.fixture_root().unwrap();
        crate::desktop::islands::fixture_installed(root);
        let (mut app, initial) = Settings::init(Core::default(), Page::General);
        settle_settings(&mut app, initial);
        crate::test_env::native_worker(root, true);
        let helper = root.join("status-islands-probe.py");
        std::fs::write(
            &helper,
            r#"import json,sys,time
from pathlib import Path
root=Path(__file__).parent
presence='--presence' in sys.argv
with (root/'status-calls').open('a') as log: log.write('presence\n' if presence else 'compat\n')
record=json.loads((root/'islands-installation.json').read_text())
record.update(status_version=1,status='Checking',compatible=None)
print(json.dumps(record),flush=True)
if not presence:
    time.sleep(float((root/'status-delay').read_text()))
    record.update(status='Ready',compatible=True)
    print(json.dumps(record),flush=True)
"#,
        )
        .unwrap();
        // Reproduce the reviewed call chain independently: connect remains fresh
        // for write authority. It must not be used for the read-only UI refresh.
        std::fs::write(root.join("status-delay"), "0").unwrap();
        let observed = crate::desktop::islands::Installation::discover(&store);
        assert!(observed.installed());
        let _ = crate::desktop::islands::Client::connect(&store);
        assert_eq!(
            std::fs::read_to_string(root.join("status-calls")).unwrap(),
            "compat\ncompat\n"
        );
        eprintln!("reviewed discover + Client::connect chain: two compatibility invocations");
        for (delay, timeout) in [("0.15", false), ("30", true)] {
            std::fs::write(root.join("status-delay"), delay).unwrap();
            std::fs::write(root.join("status-calls"), "").unwrap();
            let start = std::time::Instant::now();
            let task = app.handle(Message::RecheckInstallation);
            assert!(start.elapsed() < std::time::Duration::from_millis(150));
            assert!(app.installation_busy);
            assert!(app.desktop.islands.installation.installed());
            assert_eq!(
                app.desktop.islands.installation.status_label(),
                "Checking compatibility"
            );
            let generation = app.installation_generation;
            let duplicate = app.handle(Message::RefreshInstallation);
            settle_settings(&mut app, duplicate);
            settle_settings(&mut app, task);
            let elapsed = start.elapsed();
            eprintln!(
                "actual Settings worker: delay={delay}s elapsed={elapsed:?} timeout={timeout}"
            );
            let calls = std::fs::read_to_string(root.join("status-calls")).unwrap();
            assert_eq!(
                calls, "presence\ncompat\n",
                "one full verification per refresh"
            );
            assert!(elapsed < std::time::Duration::from_secs(7), "{elapsed:?}");
            if timeout {
                assert!(elapsed > std::time::Duration::from_secs(5));
            }
            assert!(!app.installation_busy);
            assert_eq!(app.installation_retry, timeout);
            assert!(app.desktop.islands.installation.installed());
            send_settings(
                &mut app,
                Message::InstallationChecked(
                    generation - 1,
                    crate::desktop::islands::Installation::Absent,
                    Default::default(),
                ),
            );
            assert!(app.desktop.islands.installation.installed());
            if timeout {
                send_settings(&mut app, Message::RefreshInstallation);
                assert_eq!(app.installation_generation, generation);
                assert_eq!(
                    std::fs::read_to_string(root.join("status-calls")).unwrap(),
                    calls
                );
                assert_eq!(
                    app.desktop.islands.installation.status_label(),
                    "Checking compatibility"
                );
            }
            assert!(app.native_deferred.is_empty());
            assert!(app.native_tasks.is_empty());
        }
        // A deliberate retry after the timeout is the only new full check.
        std::fs::write(root.join("status-delay"), "0").unwrap();
        send_settings(&mut app, Message::RecheckInstallation);
        assert!(!app.installation_retry);
        assert_eq!(
            std::fs::read_to_string(root.join("status-calls")).unwrap(),
            "presence\ncompat\npresence\ncompat\n"
        );
    }

    #[test]
    fn runtime_boundary_installed_pending_coalesces_and_requires_explicit_retry() {
        if desktop_test_child(
            "runtime_boundary_installed_pending_coalesces_and_requires_explicit_retry",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        crate::desktop::islands::fixture_installed(store.fixture_root().unwrap());
        let (mut app, initial) = Settings::init(Core::default(), Page::General);
        settle_settings(&mut app, initial);
        let task = app.handle(Message::RefreshInstallation);
        let generation = app.installation_generation;
        assert!(app.installation_busy);
        assert!(app.desktop.islands.installation.installed());
        assert_eq!(
            app.desktop.islands.installation.status_label(),
            "Checking compatibility"
        );
        let duplicate = app.handle(Message::RefreshInstallation);
        assert_eq!(app.installation_generation, generation);
        settle_settings(&mut app, duplicate);
        settle_settings(&mut app, task);
        assert!(!app.installation_busy);
        let checking = app.desktop.islands.installation.checking();
        send_settings(
            &mut app,
            Message::InstallationChecked(generation, checking, Default::default()),
        );
        assert!(app.installation_retry);
        send_settings(&mut app, Message::RefreshInstallation);
        assert_eq!(app.installation_generation, generation);
        assert!(app.desktop.islands.installation.installed());
        send_settings(
            &mut app,
            Message::InstallationChecked(
                generation - 1,
                crate::desktop::islands::Installation::Absent,
                Default::default(),
            ),
        );
        assert!(app.desktop.islands.installation.installed());
        send_settings(&mut app, Message::RecheckInstallation);
        assert_eq!(app.installation_generation, generation + 1);
        assert!(!app.installation_busy);
        assert!(!app.installation_retry);
        assert!(app.native_deferred.is_empty());
        assert!(app.native_tasks.is_empty());
    }

    #[test]
    fn task2_native_recovery_confirmation_and_installed_only_addons() {
        if desktop_test_child(
            "task2_native_recovery_confirmation_and_installed_only_addons",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let key =
            crate::desktop::ConfigKey::new("com.system76.CosmicPanel.Dock", 1, "opacity").unwrap();
        let before = store.read_user(&key).unwrap();
        let mut patch = crate::desktop::DesktopPatch::new();
        patch.set(
            key.clone(),
            before.clone(),
            Some(crate::desktop::RawValue::parse("0.71").unwrap()),
        );
        store.apply(&patch).unwrap();
        let (mut app, initial) = Settings::init(Core::default(), Page::General);
        settle_settings(&mut app, initial);
        send_settings(&mut app, Message::AppSettingsPage(AppSettingsPage::Updates));
        let size = Size::new(1024., 1800.);
        send_settings(&mut app, Message::Resized(size));
        let mut native = crate::native_test::Native::new(size);
        assert!(
            native
                .try_bounds(app.settings_view(), "get-islands")
                .is_none(),
            "unverified installations cannot start a privileged package install"
        );
        native.capture(
            app.settings_view(),
            &window_style::current(&app.config),
            "task2-addons-absent",
        );
        app.desktop.islands.installation = crate::desktop::islands::Installation::Pending;
        assert!(
            native
                .try_bounds(app.settings_view(), "get-islands")
                .is_none()
        );
        crate::desktop::islands::fixture_installed(store.fixture_root().unwrap());
        send_settings(&mut app, Message::RefreshInstallation);
        assert!(
            native
                .try_bounds(app.settings_view(), "get-islands")
                .is_none()
        );
        send_settings(&mut app, Message::Page(Page::Changes));
        native_click(&mut app, &mut native, "restore-desktop");
        assert_eq!(
            store.read_user(&key).unwrap().unwrap().as_str(),
            "0.71",
            "preview is read-only"
        );
        native.capture(
            app.settings_view(),
            &window_style::current(&app.config),
            "task2-recovery-confirm",
        );
        native_click(&mut app, &mut native, "restore-desktop-confirm");
        assert_eq!(
            store.read_user(&key).unwrap().as_ref().map(|v| v.as_str()),
            before.as_ref().map(|v| v.as_str())
        );
        native.capture(
            app.settings_view(),
            &window_style::current(&app.config),
            "task2-recovery-after",
        );
        native_click(&mut app, &mut native, "undo-desktop-restore");
        assert_eq!(store.read_user(&key).unwrap().unwrap().as_str(), "0.71");
        native_click(&mut app, &mut native, "restore-desktop");
        native_click(&mut app, &mut native, "restore-desktop-confirm");
        let (mut reopened, initial) = Settings::init(Core::default(), Page::General);
        settle_settings(&mut reopened, initial);
        send_settings(&mut reopened, Message::Resized(size));
        send_settings(
            &mut reopened,
            Message::Page(Page::Changes),
        );
        native_click(&mut reopened, &mut native, "undo-desktop-restore");
        app = reopened;
        assert_eq!(store.read_user(&key).unwrap().unwrap().as_str(), "0.71");
        std::fs::remove_file(
            store
                .fixture_root()
                .unwrap()
                .join("islands-installation.json"),
        )
        .unwrap();
        send_settings(&mut app, Message::RefreshInstallation);
        send_settings(&mut app, Message::AppSettingsPage(AppSettingsPage::Updates));
        assert!(
            native
                .try_bounds(app.settings_view(), "get-islands")
                .is_none()
        );
    }
    #[test]
    fn task2r1_native_starter_thumbnail_adapts_absent_and_pending_islands() {
        if desktop_test_child(
            "task2r1_native_starter_thumbnail_adapts_absent_and_pending_islands",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        let (mut app, initial) = Settings::init(Core::default(), Page::DesktopProfiles);
        settle_settings(&mut app, initial);
        let preset = crate::desktop::profiles::preset("halcyon").unwrap();
        let mut native = crate::native_test::Native::new(Size::new(320., 180.));
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        crate::desktop::islands::fixture_installed(store.fixture_root().unwrap());
        let installed = crate::desktop::islands::Installation::discover(&store);
        let key = crate::desktop::islands::key(crate::desktop::panels::PanelKind::Panel);
        let enabled = dock_islands_core::Settings {
            enabled: true,
            ..Default::default()
        };
        seed(
            &store.fixture_root().unwrap().join("config/cosmic"),
            &[(
                key.namespace(),
                key.key(),
                &ron::to_string(&enabled).unwrap(),
            )],
        );
        app.profiles.open();
        app.desktop.islands.installation = installed;
        let original = native.render(
            app.preset_thumbnail(&preset, 180.),
            &window_style::current(&app.config),
        );
        app.desktop.islands.installation = crate::desktop::islands::Installation::Absent;
        let absent = native.render(
            app.preset_thumbnail(&preset, 180.),
            &window_style::current(&app.config),
        );
        assert!(
            absent != original,
            "absent starter must show the standard panel instead of Islands"
        );
        native.bounds(
            app.preset_thumbnail(&preset, 180.),
            &format!("starter-standard-panel-{}", preset.id),
        );
        app.desktop.islands.installation = crate::desktop::islands::Installation::Pending;
        let pending = native.render(
            app.preset_thumbnail(&preset, 180.),
            &window_style::current(&app.config),
        );
        assert_eq!(pending, absent);
        native.capture(
            app.preset_thumbnail(&preset, 180.),
            &window_style::current(&app.config),
            "task2r1-standard-thumbnail",
        );
    }

    include!("settings/native_queue_tests.rs");

    #[test]
    fn task2r1_slow_probe_never_runs_in_native_pointer_or_focus_completion() {
        if desktop_test_child(
            "task2r1_slow_probe_never_runs_in_native_pointer_or_focus_completion",
            DesktopEnv {
                app_config: true,
                fixture: true,
                ..Default::default()
            },
        ) {
            return;
        }
        use cosmic::iced::futures::StreamExt;
        use cosmic::iced::{Event, mouse};
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let root = store.fixture_root().unwrap();
        crate::desktop::islands::fixture_installed(root);
        let (mut app, initial) = Settings::init(Core::default(), Page::General);
        settle_settings(&mut app, initial);
        send_settings(&mut app, Message::AppSettingsPage(AppSettingsPage::Updates));
        send_settings(&mut app, Message::Resized(Size::new(1024., 1800.)));
        crate::test_env::native_worker(&root, true);
        std::fs::write(
            root.join("slow-islands-probe.py"),
            format!(
                "import time,pathlib\ntime.sleep(3)\nprint(pathlib.Path({:?}).read_text())\n",
                root.join("islands-installation.json").to_str().unwrap()
            ),
        )
        .unwrap();
        let mut native = crate::native_test::Native::new(Size::new(1024., 1800.));
        let rect = native_reveal(&app, &mut native, "updates-open-panel");
        let _ = native.event(
            app.settings_view(),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            rect.center(),
        );
        let messages = native
            .event(
                app.settings_view(),
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
                rect.center(),
            )
            .0;
        assert!(!messages.is_empty());
        let mut pending = Vec::new();
        for message in messages {
            let start = Instant::now();
            pending.push(app.update(message));
            // The helper sleeps 3s; a busy test machine can still take a
            // few hundred milliseconds for the update itself.
            assert!(
                start.elapsed() < Duration::from_millis(1500),
                "native navigation waited for the helper"
            );
        }
        for task in pending {
            settle_settings(&mut app, task);
        }
        assert_eq!(app.page, Page::DesktopPanel);
        let _ = app.update(Message::ObjectTab(navigation::ObjectTab::Design));
        let rect = native_reveal(&app, &mut native, "native-islands-style");
        assert!(rect.y + rect.height <= native.size.height);
        let _ = native.event(
            app.settings_view(),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            rect.center(),
        );
        let messages = native
            .event(
                app.settings_view(),
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
                rect.center(),
            )
            .0;
        assert!(!messages.is_empty());
        for message in messages {
            let start = Instant::now();
            let task = app.update(message);
            assert!(
                start.elapsed() < Duration::from_millis(1500),
                "native style action waited for pre-write discovery"
            );
            // Another ordinary control must not enter the config lock while
            // this window's worker can be checking installation under it.
            let before = Config::load().clock.show_date;
            let start = Instant::now();
            let preference = app.update(Message::ClockDate(!before));
            assert!(start.elapsed() < Duration::from_millis(1500));
            assert_eq!(
                Config::load().clock.show_date,
                before,
                "preference waits behind the active native transaction"
            );
            settle_settings(&mut app, Task::batch([task, preference]));
            assert_eq!(Config::load().clock.show_date, !before);
        }
        let key = crate::desktop::ConfigKey::new(
            dock_islands_core::NAMESPACE,
            1,
            app.desktop.selected.entry(),
        )
        .unwrap();
        assert!(
            store.read_user(&key).unwrap().is_some(),
            "rendered Islands choice must complete its Apply transaction"
        );
        // Installation disappears after the worker has accepted the displayed
        // choice, before its guarded commit. Cached UI capability is no authority.
        std::fs::remove_file(store.user_path(&key)).unwrap();
        app.desktop.refresh();
        let prior = store.latest_change().unwrap().map(|v| v.id);
        crate::test_env::native_worker(&root, true);
        std::fs::write(root.join("slow-islands-probe.py"),format!("import time,pathlib\ntime.sleep(0.6)\nc=pathlib.Path({:?})\nn=int(c.read_text())+1 if c.exists() else 1\nc.write_text(str(n))\np=pathlib.Path({:?})\nif n==3: p.write_text('{{\"format\":\"halcyon-islands-installation\",\"version\":1,\"installation\":\"absent\",\"enabled\":false}}')\nprint(p.read_text())\n",root.join("probe-count").to_str().unwrap(),root.join("islands-installation.json").to_str().unwrap())).unwrap();
        let rect = native_reveal(&app, &mut native, "native-islands-style");
        let _ = native.event(
            app.settings_view(),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            rect.center(),
        );
        let messages = native
            .event(
                app.settings_view(),
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
                rect.center(),
            )
            .0;
        assert!(!messages.is_empty());
        for message in messages {
            let start = Instant::now();
            let task = app.update(message);
            assert!(start.elapsed() < Duration::from_millis(250));
            settle_settings(&mut app, task);
        }
        assert!(
            std::fs::read_to_string(root.join("probe-count"))
                .unwrap()
                .parse::<u32>()
                .unwrap()
                >= 3
        );
        assert!(
            store.read_user(&key).unwrap().is_none(),
            "removal before commit must refuse the sidecar"
        );
        assert_eq!(store.latest_change().unwrap().map(|v| v.id), prior);
        assert!(matches!(
            app.desktop.notice,
            Some(desktop::Notice::Error(_))
        ));
        let start = Instant::now();
        let task = app.update(Message::RefreshInstallation);
        assert!(start.elapsed() < Duration::from_millis(250));
        // Collect the real background response, then dispatch it as the native
        // event loop does. Result handling itself must not launch another probe.
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let messages = runtime.block_on(async {
            let mut output = Vec::new();
            if let Some(mut stream) = cosmic::iced::runtime::task::into_stream(task) {
                while let Some(action) = stream.next().await {
                    if let cosmic::iced::runtime::Action::Output(cosmic::Action::App(message)) =
                        action
                    {
                        output.push(message);
                    }
                }
            }
            output
        });
        for message in messages {
            let start = Instant::now();
            let task = app.update(message);
            assert!(
                start.elapsed() < Duration::from_millis(250),
                "focus completion repeated discovery on the native thread"
            );
            settle_settings(&mut app, task);
        }
        // Closing waits for the asynchronous material completion rather than
        // dropping the final adjustment when the app exits.
        app.material_target = crate::materials::Target::Widgets;
        let finish = crate::materials::Finish::new(crate::materials::Kind::Frosted);
        app.material_draft = Some(finish);
        let start = Instant::now();
        let exit = app.on_app_exit();
        assert!(start.elapsed() < Duration::from_millis(250));
        assert!(
            exit.is_some(),
            "exit must wait for its pending native write"
        );
        send_settings(&mut app, exit.unwrap());
        assert_eq!(Config::load().materials.widgets, Some(finish));
        assert!(app.on_app_exit().is_none());
    }
}

impl Settings {
    fn apply_material(&mut self, finish: Option<crate::materials::Finish>) {
        let baseline = self.material_baseline.take();
        if self.native_worker_needed() {
            self.background_material(self.material_target, finish, baseline);
            return;
        }
        let result = crate::desktop::actions::history_store()
            .map_err(|e| e.to_string())
            .and_then(|store| {
                crate::desktop::materials::apply_from(
                    &store,
                    self.material_target,
                    finish,
                    baseline,
                )
            });
        match result {
            Ok(()) => {
                self.config = Config::load();
                self.saved();
            }
            Err(error) => self.failed(error),
        }
    }
    fn save_material_draft(&mut self) {
        if let Some(finish) = self.material_draft.take() {
            self.apply_material(Some(finish));
        }
    }
}
