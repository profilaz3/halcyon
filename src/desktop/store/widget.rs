//! The Halcyon widget configuration as a transaction participant.
//!
//! Only a fixed allowlist of JSON members may be written, each addressed by
//! a JSON pointer from the table below and checked by its own validator. The
//! rest of `config.json` (location, project roots, accounts, intervals,
//! palette links and any member this version does not know) is read and
//! written back untouched. Nothing here names a file: the configuration path
//! always comes from the store's trusted context.
use crate::config::{MAX_CONFIG_BYTES, Palette};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Which profile domain a member belongs to. Every member has exactly one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WidgetGroup {
    /// Palette, card look and per-widget display options.
    Style,
    /// Visibility, order, positions and snap.
    Layout,
}

/// One writable configuration member.
#[derive(Debug)]
pub struct WidgetField {
    pub pointer: &'static str,
    pub label: &'static str,
    pub group: WidgetGroup,
    check: fn(&Value) -> bool,
}

impl WidgetField {
    /// Whether `value` is an acceptable new value for this member.
    pub fn accepts(&self, value: &Value) -> bool {
        (self.check)(value)
    }
}

const WIDGETS: [&str; 6] = [
    "calendar", "projects", "devbox", "weather", "clock", "glance",
];
const DEVBOX_SECTIONS: [&str; 8] = [
    "cpu", "memory", "disk", "network", "gpu", "uptime", "services", "power",
];
/// Bound on any single stored member value, serialized.
const MAX_VALUE_BYTES: usize = 16 * 1024;

/// A clock face this version draws, or `null` to follow the style.
fn clock_face(value: &Value) -> bool {
    value.is_null()
        || serde_json::from_value::<crate::widget_style::resolver::ClockFace>(value.clone()).is_ok()
}
/// A font family name, or `null` for the widget style's own.
fn font_family(value: &Value) -> bool {
    value.is_null()
        || value.as_str().is_some_and(|name| {
            !name.trim().is_empty() && name.len() <= 128 && !name.chars().any(char::is_control)
        })
}
fn monitor_layout(value: &Value) -> bool {
    let Ok(layouts) = serde_json::from_value::<
        BTreeMap<String, crate::config::monitors::MonitorLayout>,
    >(value.clone()) else {
        return false;
    };
    layouts.len() <= 32
        && layouts.iter().all(|(d, l)| {
            crate::displays::valid_name(d)
                && l.position
                    .is_none_or(|p| p.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v)))
                && l.size.is_none_or(crate::layout::valid_size)
        })
}
/// Activity island app rules, as the island itself would store them.
fn app_rules(value: &Value) -> bool {
    use crate::activity_island::preferences::{APP_RULES, AppRuleEntry, valid_rule};
    serde_json::from_value::<Vec<AppRuleEntry>>(value.clone()).is_ok_and(|rules| {
        rules.len() <= APP_RULES && rules.iter().all(|r| valid_rule(&r.app, &r.entry))
    })
}
fn boolean(value: &Value) -> bool {
    value.is_boolean()
}
fn int_in(value: &Value, min: u64, max: u64) -> bool {
    value.as_u64().is_some_and(|n| (min..=max).contains(&n))
}
fn card_opacity(value: &Value) -> bool {
    int_in(value, crate::config::MIN_CARD_OPACITY.into(), 100)
}
fn card_corners(value: &Value) -> bool {
    int_in(value, 0, 32)
}
fn card_outline(value: &Value) -> bool {
    int_in(value, 0, 50)
}
fn percent(value: &Value) -> bool {
    int_in(value, 0, 100)
}
fn palette(value: &Value) -> bool {
    value
        .as_str()
        .is_some_and(|name| Palette::CHOICES.iter().any(|(key, _)| *key == name))
}
fn accent(value: &Value) -> bool {
    value.is_null() || serde_json::from_value::<[u8; 3]>(value.clone()).is_ok()
}
fn color_source(value: &Value) -> bool {
    matches!(value.as_str(), Some("custom" | "desktop"))
}
fn glance_style(value: &Value) -> bool {
    matches!(value.as_str(), Some("transparent" | "panel"))
}
fn notes_size(value: &Value) -> bool {
    matches!(value.as_str(), Some("small" | "medium" | "large"))
}
fn glance_density(value: &Value) -> bool {
    matches!(value.as_str(), Some("compact" | "comfortable"))
}
fn clock_alignment(value: &Value) -> bool {
    matches!(value.as_str(), Some("left" | "center" | "right"))
}
fn clock_scale(value: &Value) -> bool {
    int_in(value, 50, 200)
}
fn unique_keys(value: &Value, allowed: &[&str]) -> bool {
    let Some(items) = value.as_array() else {
        return false;
    };
    let mut seen: Vec<&str> = Vec::new();
    items.len() <= allowed.len()
        && items.iter().all(|item| match item.as_str() {
            Some(key) if allowed.contains(&key) && !seen.contains(&key) => {
                seen.push(key);
                true
            }
            _ => false,
        })
}
fn widget_list(value: &Value) -> bool {
    unique_keys(value, &WIDGETS)
}
fn devbox_order(value: &Value) -> bool {
    unique_keys(value, &DEVBOX_SECTIONS)
}
fn position(value: &Value) -> bool {
    value.as_array().is_some_and(|items| {
        items.len() == 2
            && items.iter().all(|item| {
                item.as_f64()
                    .is_some_and(|n| n.is_finite() && (0.0..=1.0).contains(&n))
            })
    })
}

fn size(value: &Value) -> bool {
    serde_json::from_value::<[f32; 2]>(value.clone()).is_ok_and(crate::layout::valid_size)
}

macro_rules! fields {
    ($($pointer:literal, $label:literal, $group:ident, $check:expr;)+) => {
        [$(WidgetField {
            pointer: $pointer,
            label: $label,
            group: WidgetGroup::$group,
            check: $check,
        }),+]
    };
}

/// Every member a profile, its Undo or its recovery may write.
pub static FIELDS: &[WidgetField] = &fields![
    "/recipes/music", "Music recipe", Style, |v| crate::recipes::accepts(v, crate::recipes::Kind::Music);
    "/recipes/focus", "Focus recipe", Style, |v| crate::recipes::accepts(v, crate::recipes::Kind::Focus);
    "/recipes/notes", "Notes recipe", Style, |v| crate::recipes::accepts(v, crate::recipes::Kind::Notes);
    "/recipes/devices", "Devices recipe", Style, |v| crate::recipes::accepts(v, crate::recipes::Kind::Devices);
    "/recipes/devbox", "System recipe", Style, |v| crate::recipes::accepts(v, crate::recipes::Kind::System);
    "/recipes/calendar", "Calendar recipe", Style, |v| crate::recipes::accepts(v, crate::recipes::Kind::Calendar);
    "/recipes/clock", "Clock recipe", Style, |v| crate::recipes::accepts(v, crate::recipes::Kind::Clock);
    "/weather/layout", "Weather layout", Style, |v| matches!(v.as_str(), Some("saved" | "classic" | "outlook"));
    "/weather/outlook_artwork", "Weather artwork", Style, boolean;
    "/weather/outlook_range", "Daily temperature range", Style, boolean;
    "/weather/outlook_forecast", "Outlook forecast", Style, boolean;
    "/recipes/weather", "Weather recipe", Style, |v| crate::recipes::accepts(v, crate::recipes::Kind::Weather);
    "/moments/active", "Active moment", Style, |v| v.is_null() || matches!(v.as_str(), Some("day" | "night"));
    "/moments/day/family", "Day widget style", Style, |v| serde_json::from_value::<Option<crate::desktop_theme::Family>>(v.clone()).is_ok();
    "/moments/day/clock/face", "Day clock face", Style, clock_face;
    "/moments/day/clock/weight", "Day clock weight", Style, |v| v.is_null() || matches!(v.as_str(), Some("light" | "normal" | "bold"));
    "/moments/day/clock/italic", "Day clock italic", Style, |v| v.is_null() || v.is_boolean();
    "/moments/day/clock/surface", "Day clock surface", Style, |v| v.is_null() || matches!(v.as_str(), Some("none" | "panel"));
    "/moments/night/family", "Night widget style", Style, |v| serde_json::from_value::<Option<crate::desktop_theme::Family>>(v.clone()).is_ok();
    "/moments/night/clock/face", "Night clock face", Style, clock_face;
    "/moments/night/clock/weight", "Night clock weight", Style, |v| v.is_null() || matches!(v.as_str(), Some("light" | "normal" | "bold"));
    "/moments/night/clock/italic", "Night clock italic", Style, |v| v.is_null() || v.is_boolean();
    "/moments/night/clock/surface", "Night clock surface", Style, |v| v.is_null() || matches!(v.as_str(), Some("none" | "panel"));
    "/material_motion", "Liquid widget motion", Style, boolean;
    "/rain", "Wallpaper rain", Style, |v| serde_json::from_value::<crate::rain::Preferences>(v.clone()).is_ok_and(|p| p.validate().is_ok());
    "/materials/shared", "Shared material", Style, material;
    "/materials/widgets", "Widget material", Style, material;
    "/materials/dock", "Dock material", Style, material;
    "/materials/panel", "Panel material", Style, material;
    "/appearance/color_policy", "Color source", Style, |v| v.is_null() || matches!(v.as_str(), Some("wallpaper" | "theme" | "custom"));
    "/appearance/overrides", "Custom properties", Style, |v| v.as_u64().is_some();

    "/theme", "Card palette", Style, palette;
    "/appearance/native_mode_palettes", "Native mode palettes", Style, |v| matches!(v.as_u64(), Some(0 | 1));
    "/appearance/family", "Theme family", Style, |v| serde_json::from_value::<Option<crate::desktop_theme::Family>>(v.clone()).is_ok();
    "/appearance/surface", "Widget surface", Style, |v| serde_json::from_value::<Option<crate::desktop_theme::Surface>>(v.clone()).is_ok();
    "/appearance/wallpaper_light", "Wallpaper text contrast", Style, boolean;
    "/appearance/color_source", "Widget colors", Style, color_source;
    "/appearance/accent", "Chosen color", Style, accent;
    "/appearance/sync_colors", "Color apply scope", Style, boolean;
    "/appearance/wallpaper_colors", "Follow wallpaper colors", Style, boolean;
    "/appearance/opacity", "Card opacity", Style, card_opacity;
    "/appearance/corner_radius", "Card corners", Style, card_corners;
    "/appearance/border_opacity", "Card outlines", Style, card_outline;
    "/appearance/contrast_assist", "Widget readability", Style, boolean;
    "/appearance/window_tone", "Window tone", Style, crate::desktop_theme::WindowTone::accepts;
    "/appearance/widget_tint", "Widget tint", Style, percent;
    "/appearance/widget_shadow", "Widget shadow", Style, |v| serde_json::from_value::<Option<crate::desktop_theme::Shadow>>(v.clone()).is_ok();
    "/clock/format_24h", "Clock 24-hour time", Style, |v| v.is_null() || v.is_boolean();
    "/clock/show_date", "Clock date", Style, boolean;
    "/clock/alignment", "Clock alignment", Style, clock_alignment;
    "/clock/scale", "Clock text size", Style, clock_scale;
    "/clock/depth", "Clock depth", Style, boolean;
    "/clock/lighting", "Clock scene lighting", Style, |v| matches!(v.as_str(), Some("off" | "soft" | "rich"));
    "/clock/face", "Clock face", Style, clock_face;
    "/clock/weight", "Clock weight", Style, |v| v.is_null() || matches!(v.as_str(), Some("light" | "normal" | "bold"));
    "/clock/italic", "Clock italic", Style, |v| v.is_null() || v.is_boolean();
    "/clock/surface", "Clock surface", Style, |v| v.is_null() || matches!(v.as_str(), Some("none" | "panel"));
    "/widget_font", "Widget font", Style, font_family;
    "/clock_font", "Clock font", Style, font_family;
    "/clock/center_vertically", "Clock vertical alignment", Style, boolean;
    "/glance/style", "Glance style", Style, glance_style;
    "/glance/density", "Glance density", Style, glance_density;
    "/glance/show_tomorrow", "Glance tomorrow", Style, boolean;
    "/glance/opacity", "Glance opacity", Style, percent;
    "/glance/own_background", "Glance own background", Style, boolean;
    "/appearance/style_bars", "Dock and panel follow the look’s style", Style, boolean;
    "/glance/font", "Glance font", Style, font_family;
    "/glance/clock_font", "Glance clock font", Style, font_family;
    "/devbox/cpu", "Devbox CPU", Style, boolean;
    "/devbox/memory", "Devbox memory", Style, boolean;
    "/devbox/memory_cache", "Devbox memory cache", Style, boolean;
    "/devbox/swap", "Devbox swap", Style, boolean;
    "/devbox/disk", "Devbox disk", Style, boolean;
    "/devbox/network", "Devbox network", Style, boolean;
    "/devbox/gpu", "Devbox GPU", Style, boolean;
    "/devbox/power", "Battery power", Style, boolean;
    "/devbox/uptime", "Devbox uptime", Style, boolean;
    "/devbox/services", "Devbox services", Style, boolean;
    "/devbox/order", "Devbox section order", Style, devbox_order;
    "/devbox/history/cpu", "Devbox CPU history", Style, boolean;
    "/devbox/history/memory", "Devbox memory history", Style, boolean;
    "/devbox/history/disk", "Devbox disk history", Style, boolean;
    "/devbox/history/network", "Devbox network history", Style, boolean;
    "/devbox/history/gpu", "Devbox GPU history", Style, boolean;
    "/calendar_show_today", "Calendar today", Style, boolean;
    "/calendar_show_tomorrow", "Calendar tomorrow", Style, boolean;
    "/music/visualizer", "Audio visualizer", Style, |v| serde_json::from_value::<crate::tools::visualizer::Preferences>(v.clone()).is_ok_and(|p| p.validate().is_ok());
    "/music/show_artwork", "Music artwork", Style, boolean;
    "/music/album_light", "Album lighting", Style, boolean;
    "/music/show_progress", "Music progress", Style, boolean;
    "/folder/show_hidden", "Hidden files", Style, boolean;
    "/markets/show_change", "Markets daily change", Style, boolean;
    "/markets/show_chart", "Markets chart", Style, boolean;
    "/markets/show_date", "Markets publication date", Style, boolean;
    "/markets/show_details", "Markets source and chart details", Style, boolean;
    "/markets/chart_range", "Markets chart range", Style, |v| matches!(v.as_str(), Some("week" | "month" | "quarter"));
    "/notes/size", "Notes size", Style, notes_size;
    "/notes/pages", "Notes pages", Style, boolean;
    "/enabled_widgets", "Visible widgets", Layout, widget_list;
    "/widget_order", "Widget order", Layout, widget_list;
    "/widget_stacks", "Widget stacks", Layout, crate::config::stacks::valid_value;
    "/widget_positions/calendar", "Calendar position", Layout, position;
    "/widget_positions/projects", "Projects position", Layout, position;
    "/widget_positions/devbox", "Devbox position", Layout, position;
    "/widget_positions/weather", "Weather position", Layout, position;
    "/widget_positions/clock", "Clock position", Layout, position;
    "/widget_positions/glance", "Glance position", Layout, position;
    "/placement/snap", "Snap to grid", Layout, boolean;
    "/glance/enabled", "Glance", Layout, boolean;
    "/glance/initialized", "Glance sections set up", Layout, boolean;
    "/glance/show_clock", "Glance clock", Layout, boolean;
    "/glance/show_weather", "Glance weather", Layout, boolean;
    "/glance/show_calendar", "Glance calendar", Layout, boolean;
    "/music/enabled", "Music", Layout, boolean;
    "/notes/enabled", "Notes", Layout, boolean;
    "/focus/enabled", "Focus timer", Layout, boolean;
    "/devices/enabled", "Devices", Layout, boolean;
    "/messages/enabled", "Messages", Layout, boolean;
    "/folder/enabled", "Folder", Layout, boolean;
    "/markets/enabled", "Markets", Layout, boolean;
    "/tiles/enabled", "Data tiles", Layout, boolean;
    "/mixer/enabled", "Audio mixer", Layout, boolean;
    "/storage/enabled", "Storage", Layout, boolean;
    "/github/enabled", "GitHub", Layout, boolean;
    "/network/enabled", "Network", Layout, boolean;
    "/clipboard/enabled", "Clipboard", Layout, boolean;
    "/countdown/enabled", "Countdown", Layout, boolean;
    "/habits/enabled", "Habits", Layout, boolean;
    "/briefing/enabled", "Daily briefing", Layout, boolean;
    "/quick_launch/enabled", "Quick launch", Layout, boolean;
    "/scratchpad/enabled", "Scratchpad", Layout, boolean;
    "/widget_positions/music", "Music position", Layout, position;
    "/widget_positions/notes", "Notes position", Layout, position;
    "/widget_positions/focus", "Focus position", Layout, position;
    "/widget_positions/devices", "Devices position", Layout, position;
    "/widget_positions/messages", "Messages position", Layout, position;
    "/widget_positions/folder", "Folder position", Layout, position;
    "/widget_positions/markets", "Markets position", Layout, position;
    "/widget_positions/tiles", "Data tiles position", Layout, position;
    "/widget_positions/mixer", "Audio mixer position", Layout, position;
    "/widget_positions/storage", "Storage position", Layout, position;
    "/widget_positions/github", "GitHub position", Layout, position;
    "/widget_positions/network", "Network position", Layout, position;
    "/widget_positions/clipboard", "Clipboard position", Layout, position;
    "/widget_positions/countdown", "Countdown position", Layout, position;
    "/widget_positions/habits", "Habits position", Layout, position;
    "/widget_positions/briefing", "Daily briefing position", Layout, position;
    "/widget_positions/quick_launch", "Quick launch position", Layout, position;
    "/widget_positions/scratchpad", "Scratchpad position", Layout, position;
    "/widget_sizes/clock", "Clock size", Layout, size;
    "/widget_sizes/weather", "Weather size", Layout, size;
    "/widget_sizes/calendar", "Calendar size", Layout, size;
    "/widget_sizes/devbox", "Devbox size", Layout, size;
    "/widget_sizes/projects", "Projects size", Layout, size;
    "/widget_sizes/glance", "Glance size", Layout, size;
    "/widget_sizes/music", "Music size", Layout, size;
    "/widget_sizes/notes", "Notes size", Layout, size;
    "/widget_sizes/focus", "Focus size", Layout, size;
    "/widget_sizes/devices", "Devices size", Layout, size;
    "/widget_sizes/messages", "Messages size", Layout, size;
    "/widget_sizes/folder", "Folder size", Layout, size;
    "/widget_sizes/markets", "Markets size", Layout, size;
    "/widget_sizes/tiles", "Data tiles size", Layout, size;
    "/widget_sizes/mixer", "Audio mixer size", Layout, size;
    "/widget_sizes/storage", "Storage size", Layout, size;
    "/widget_sizes/github", "GitHub size", Layout, size;
    "/widget_sizes/network", "Network size", Layout, size;
    "/widget_sizes/clipboard", "Clipboard size", Layout, size;
    "/widget_sizes/countdown", "Countdown size", Layout, size;
    "/widget_sizes/habits", "Habits size", Layout, size;
    "/widget_sizes/briefing", "Daily briefing size", Layout, size;
    "/widget_sizes/quick_launch", "Quick launch size", Layout, size;
    "/widget_sizes/scratchpad", "Scratchpad size", Layout, size;
];

// Local preferences participate in transactions and Undo but are never
// captured or exported by the profile library.
pub static LOCAL_FIELDS: &[WidgetField] = &fields![
    "/workspace_identities", "Widgets for each workspace", Layout, crate::config::workspaces::valid_value;
    "/found_places", "Widget places", Layout, crate::config::valid_found_places;
    "/appearance/evening_warmth", "Evening warmth", Style, boolean;
    "/appearance/pointer_highlight", "Pointer highlight", Style, boolean;
    "/clock/click_through", "Clock click-through", Layout, boolean;
    "/devices/hide_names", "Hide device names", Style, boolean;
    "/tiles/show_updated", "Data tile update times", Style, boolean;
    "/tiles/tiles", "Data tiles", Style, crate::tiles::valid_tiles;
    "/mixer/show_microphone", "Audio mixer · Microphone", Style, boolean;
    "/storage/show_used", "Storage · Used space", Style, boolean;
    "/github/show_chart", "GitHub · Activity graph", Style, boolean;
    "/network/show_totals", "Network · Traffic totals", Style, boolean;
    "/clipboard/capture", "Clipboard history", Style, boolean;
    "/github/repository", "GitHub repository", Style, crate::widgets::github::valid;
    "/countdown/event", "Countdown event", Style, crate::widgets::countdown::valid;
    "/quick_launch/items", "Quick launch targets", Style, crate::widgets::desk::valid;
    "/quick_launch/show_labels", "Quick launch labels", Style, boolean;
    "/scratchpad/show_preview", "Scratchpad previews", Style, boolean;
    "/briefing/show_agenda", "Daily briefing agenda", Style, boolean;
    "/habits/items", "Habits", Style, crate::widgets::habits::valid;
    "/clipboard/show_preview", "Clipboard · Show previews", Style, boolean;
    "/countdown/show_progress", "Countdown · Progress bar", Style, boolean;
    "/habits/show_streaks", "Habits · Streaks", Style, boolean;
    "/folder/path", "Local widget folder", Style, |v| v.is_null() || v.as_str().is_some_and(|s| std::path::Path::new(s).is_absolute());
    "/devbox/watched", "Watched services", Style, crate::config::valid_watched;
    "/markets/provider", "Market data source", Style, |v| matches!(v.as_str(), Some("public" | "twelve_data"));
    "/markets/symbols", "Markets watchlist", Style, |v| serde_json::from_value::<Vec<String>>(v.clone()).is_ok_and(|s| crate::markets::symbols(&s.join(",")).is_ok_and(|valid| valid == s));
    "/markets/selected", "Selected watchlist item", Style, |v| v.as_str().is_some_and(|s| s.is_empty() || crate::markets::symbols(s).is_ok_and(|valid| valid == [s]));
    "/markets/credential_revision", "Markets connection", Style, |v| v.as_u64().is_some();
    "/markets/alerts", "Markets price alerts", Style, crate::markets::valid_alerts;
    "/edge_menu/enabled", "Edge menu", Style, boolean;
    "/edge_menu/side", "Edge menu side", Style, |v| matches!(v.as_str(), Some("left" | "right"));
    "/edge_menu/position", "Edge menu position", Style, |v| int_in(v,0,100);
    "/edge_menu/length", "Edge menu length", Style, |v| int_in(v,crate::config::edge_menu::MIN_LENGTH.into(),100);
    "/edge_menu/open", "Edge menu opening", Style, |v| matches!(v.as_str(), Some("hover" | "click"));
    "/edge_menu/delay_ms", "Edge menu delay", Style, |v| int_in(v,0,crate::config::edge_menu::MAX_DELAY_MS.into());
    "/edge_menu/style", "Edge menu style", Style, |v| matches!(v.as_str(), Some("list" | "icons" | "grid"));
    "/edge_menu/icon_size", "Edge menu icon size", Style, |v| matches!(v.as_str(), Some("small" | "medium" | "large"));
    "/edge_menu/columns", "Edge menu columns", Style, |v| int_in(v,crate::config::edge_menu::MIN_COLUMNS.into(),crate::config::edge_menu::MAX_COLUMNS.into());
    "/edge_menu/labels", "Edge menu labels", Style, boolean;
    "/edge_menu/section_titles", "Edge menu section titles", Style, boolean;
    "/edge_menu/opacity", "Edge menu opacity", Style, |v| int_in(v,crate::config::edge_menu::MIN_OPACITY.into(),100);
    "/edge_menu/roundness", "Edge menu roundness", Style, |v| int_in(v,0,crate::config::edge_menu::MAX_ROUNDNESS.into());
    "/edge_menu/frame", "Edge menu panel", Style, |v| matches!(v.as_str(), Some("plain" | "widget"));
    "/edge_menu/handle", "Edge handle", Style, boolean;
    "/edge_menu/handle_size", "Edge handle thickness", Style, |v| int_in(v,crate::config::edge_menu::MIN_HANDLE.into(),crate::config::edge_menu::MAX_HANDLE.into());
    "/edge_menu/handle_opacity", "Edge handle opacity", Style, |v| int_in(v,crate::config::edge_menu::MIN_HANDLE_OPACITY.into(),100);
    "/edge_menu/handle_color", "Edge handle color", Style, |v| matches!(v.as_str(), Some("accent" | "neutral"));
    "/edge_menu/close", "Edge menu closing", Style, |v| matches!(v.as_str(), Some("never" | "actions" | "always"));
    "/edge_menu/speed", "Edge menu speed", Style, |v| matches!(v.as_str(), Some("slow" | "normal" | "fast"));
    "/edge_menu/displays", "Edge menu displays", Style, |v| matches!(v.as_str(), Some("main" | "all" | "chosen"));
    "/edge_menu/outputs", "Edge menu displays", Style, |v| v.is_null() || v.as_array().is_some_and(|o| o.len() <= 16 && o.iter().all(|n| n.is_string()));
    "/edge_menu/items", "Edge menu items", Style, |v| v.is_null() || v.as_array().is_some_and(|items| items.len() <= crate::config::edge_menu::MAX_ITEMS);
    "/activity_island/system", "Activity system sources", Style, boolean;
    "/activity_island/media", "Activity media", Style, boolean;
    "/activity_island/calendar", "Activity meetings", Style, boolean;
    "/activity_island/reveals", "Activity reveals", Style, boolean;
    "/activity_island/open_on_hover", "Activity hover opening", Style, boolean;
    "/activity_island/shelf", "Activity file shelf", Style, boolean;
    "/activity_island/lead_minutes", "Activity reminder", Style, |v| matches!(v.as_u64(),Some(5|10|15));
    "/activity_island/notifications", "Activity notifications", Style, boolean;
    "/activity_island/messages", "Activity phone messages", Style, boolean;
    "/activity_island/notification_text", "Activity message text", Style, boolean;
    "/activity_island/replace_popups", "Activity notification popups", Style, boolean;
    "/activity_island/battery", "Activity battery", Style, boolean;
    "/activity_island/sound", "Activity sound output", Style, boolean;
    "/activity_island/microphone", "Activity microphone", Style, boolean;
    "/activity_island/camera", "Activity camera", Style, boolean;
    "/activity_island/network", "Activity network", Style, boolean;
    "/activity_island/bluetooth", "Activity Bluetooth", Style, boolean;
    "/activity_island/device_banners", "Activity device banners", Style, boolean;
    "/activity_island/low_battery", "Activity low battery", Style, boolean;
    "/activity_island/updates", "Activity updates", Style, boolean;
    "/activity_island/style", "Activity island style", Style, |v| matches!(v.as_str(), Some("theme" | "dark"));
    "/activity_island/app_rules", "Activity app rules", Style, app_rules;
    "/calendar_private", "Calendar privacy", Style, boolean;
    "/calendar_show_week", "Calendar next 7 days", Style, boolean;
    "/calendar_all_day", "Calendar all-day events", Style, boolean;
    "/calendar_hide_finished", "Calendar finished events", Style, boolean;
    "/calendar_colors", "Calendar colors", Style, boolean;
    "/calendar_show_location", "Calendar event location", Style, boolean;
    "/widget_monitors/clock/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/clock/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/monitor_layouts/clock", "Display layout", Layout, monitor_layout;
    "/widget_monitors/calendar/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/calendar/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/monitor_layouts/calendar", "Display layout", Layout, monitor_layout;
    "/widget_monitors/weather/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/weather/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/monitor_layouts/weather", "Display layout", Layout, monitor_layout;
    "/widget_monitors/devbox/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/devbox/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/monitor_layouts/devbox", "Display layout", Layout, monitor_layout;
    "/widget_monitors/projects/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/projects/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/monitor_layouts/projects", "Display layout", Layout, monitor_layout;
    "/widget_monitors/glance/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/glance/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/monitor_layouts/glance", "Display layout", Layout, monitor_layout;
    "/widget_monitors/music/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/music/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/monitor_layouts/music", "Display layout", Layout, monitor_layout;
    "/widget_monitors/notes/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/notes/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/monitor_layouts/notes", "Display layout", Layout, monitor_layout;
    "/widget_monitors/focus/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/focus/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/monitor_layouts/focus", "Display layout", Layout, monitor_layout;
    "/widget_monitors/devices/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/devices/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/monitor_layouts/devices", "Display layout", Layout, monitor_layout;
    "/widget_monitors/messages/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/folder/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/markets/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/messages/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/widget_monitors/folder/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/widget_monitors/markets/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/monitor_layouts/messages", "Display layout", Layout, monitor_layout;
    "/monitor_layouts/folder", "Display layout", Layout, monitor_layout;
    "/monitor_layouts/markets", "Display layout", Layout, monitor_layout;
    "/widget_monitors/tiles/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/tiles/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/monitor_layouts/tiles", "Display layout", Layout, monitor_layout;
    "/widget_monitors/mixer/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/mixer/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/monitor_layouts/mixer", "Display layout", Layout, monitor_layout;
    "/widget_monitors/storage/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/storage/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/monitor_layouts/storage", "Display layout", Layout, monitor_layout;
    "/widget_monitors/github/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/github/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/monitor_layouts/github", "Display layout", Layout, monitor_layout;
    "/widget_monitors/network/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/network/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/monitor_layouts/network", "Display layout", Layout, monitor_layout;
    "/widget_monitors/clipboard/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/clipboard/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/monitor_layouts/clipboard", "Display layout", Layout, monitor_layout;
    "/widget_monitors/countdown/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/countdown/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/monitor_layouts/countdown", "Display layout", Layout, monitor_layout;
    "/widget_monitors/habits/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/briefing/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/quick_launch/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/scratchpad/display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/widget_monitors/habits/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/widget_monitors/briefing/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/widget_monitors/quick_launch/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/widget_monitors/scratchpad/hide_disconnected", "Disconnected widget", Layout, boolean;
    "/monitor_layouts/habits", "Display layout", Layout, monitor_layout;
    "/monitor_layouts/briefing", "Display layout", Layout, monitor_layout;
    "/monitor_layouts/quick_launch", "Display layout", Layout, monitor_layout;
    "/monitor_layouts/scratchpad", "Display layout", Layout, monitor_layout;
    "/widget_display", "Widget display", Layout, |v| v.is_null() || v.as_str().is_some_and(crate::displays::valid_name);
    "/appearance/match_wallpaper", "Matching wallpaper", Style, boolean;
    "/appearance/match_cosmic_colors", "Follow COSMIC colors", Style, boolean;
    "/weather/show_dew_point", "Weather dew point", Style, boolean;
    "/weather/fahrenheit", "Weather units", Style, boolean;
    "/placement/columns", "Arrangement grid", Layout, |v| int_in(v,12,24);
    "/widgets_visible", "Show widgets", Layout, boolean;
    "/location", "Weather city", Style, |v| v.is_null() || serde_json::from_value::<crate::config::Location>(v.clone()).is_ok();
    "/project_open_command", "Project click action", Style, Value::is_string;
    "/project_open_commands", "Project launchers", Style, |v| v.as_object().is_some_and(|apps| apps.values().all(Value::is_string));
    "/project_resume_enabled", "Resume work", Style, boolean;
    "/project_resume_editor", "Resume editor", Style, Value::is_string;
    "/project_roots", "Project folders", Style, |v| v.as_array().is_some_and(|a| a.len() <= 128 && a.iter().all(Value::is_string));
    "/refresh_intervals/devbox", "Monitor refresh", Style, |v| int_in(v,1,60);
    "/refresh_intervals/clock", "Clock refresh", Style, |v| int_in(v,1,60);
    "/refresh_intervals/weather", "Weather refresh", Style, |v| int_in(v,300,10800);
    "/refresh_intervals/calendar", "Calendar refresh", Style, |v| int_in(v,60,3600);
    "/refresh_intervals/projects", "Projects refresh", Style, |v| int_in(v,10,600);
    "/meeting_notice_minutes", "Meeting notice", Style, |v| int_in(v,1,60);
    "/sidebar_slide", "Sidebar animation", Style, boolean;
    "/settings_animations", "Settings animation", Style, boolean;
    "/window_style", "Window style", Style, |v| matches!(v.as_str(), Some("cosmic" | "softer"));
    "/show_explanations", "Show explanations", Style, boolean;
    "/setup_dismissed", "Setup guide", Style, boolean;
    "/islands_offer_dismissed", "Islands panel setup reminder", Style, boolean;
    "/setup_followup_weather_dismissed", "Weather setup reminder", Style, boolean;
    "/setup_followup_calendar_dismissed", "Calendar setup reminder", Style, boolean;
    "/setup_followup_projects_dismissed", "Projects setup reminder", Style, boolean;
    "/onboarded", "First-run setup", Style, boolean;
    "/music/player", "Music player", Style, |v| v.is_null() || v.as_str().is_some_and(|s| s.len() <= 256);
    "/focus/focus_minutes", "Focus duration", Style, |v| int_in(v,1,180);
    "/focus/break_minutes", "Break duration", Style, |v| int_in(v,1,60);
    "/focus/long_break_minutes", "Long break", Style, |v| int_in(v,1,90);
    "/focus/long_break_every", "Long break frequency", Style, |v| int_in(v,0,12);
    "/focus/auto_start_breaks", "Automatic breaks", Style, boolean;
    "/focus/notify", "Focus notifications", Style, boolean;
    "/messages/show_text", "Message text", Style, boolean;
];

/// Use the desktop catalog for both version checks and capture. Unconfigured
/// tools stay absent when applying a look on a different desktop.
pub fn tool_of(pointer: &str) -> Option<&'static str> {
    let rest = pointer
        .strip_prefix("/widget_positions/")
        .or_else(|| pointer.strip_prefix("/widget_sizes/"))
        .or_else(|| pointer.strip_prefix('/'))?;
    let name = rest.split('/').next()?;
    crate::drawer::Widget::TOOLS
        .into_iter()
        .map(crate::drawer::Widget::key)
        .find(|tool| {
            *tool == name
                && (rest.contains('/')
                    || pointer.starts_with("/widget_positions/")
                    || pointer.starts_with("/widget_sizes/"))
        })
}

/// The allowlisted member at `pointer`.
pub fn field(pointer: &str) -> Option<&'static WidgetField> {
    // The source stamp belongs to local transaction/Undo state. Profiles
    // may carry the mode, but never a machine-specific wallpaper version.
    static STAMP: WidgetField = WidgetField {
        pointer: "/appearance/wallpaper_color_stamp",
        label: "Wallpaper color source",
        group: WidgetGroup::Style,
        check: |value| value.as_u64().is_some(),
    };
    FIELDS
        .iter()
        .chain(LOCAL_FIELDS)
        .chain(std::iter::once(&STAMP))
        .find(|field| field.pointer == pointer)
}

/// Members of `group`, in table order.
pub fn fields(group: WidgetGroup) -> impl Iterator<Item = &'static WidgetField> {
    FIELDS.iter().filter(move |field| field.group == group)
}

fn segments(pointer: &str) -> impl Iterator<Item = &str> {
    pointer.split('/').skip(1)
}

/// The member at an allowlisted `pointer` (`None` when absent).
pub fn get(value: &Value, pointer: &str) -> Option<Value> {
    value.pointer(pointer).cloned()
}

/// Sets (or, with `None`, removes) the member at `pointer`, creating
/// missing parent objects. A parent that is not an object is an error, so
/// an unexpected shape is never replaced.
pub fn put(value: &mut Value, pointer: &str, member: Option<Value>) -> Result<(), String> {
    let parts: Vec<&str> = segments(pointer).collect();
    let (last, parents) = parts.split_last().ok_or("Empty setting name")?;
    let mut current = value;
    for part in parents {
        let object = current
            .as_object_mut()
            .ok_or_else(|| format!("{pointer}: a parent is not an object"))?;
        if !object.contains_key(*part) {
            if member.is_none() {
                return Ok(());
            }
            object.insert((*part).to_string(), Value::Object(Default::default()));
        }
        current = object.get_mut(*part).expect("inserted above");
    }
    let object = current
        .as_object_mut()
        .ok_or_else(|| format!("{pointer}: a parent is not an object"))?;
    match member {
        Some(member) => {
            object.insert((*last).to_string(), member);
        }
        None => {
            object.remove(*last);
        }
    }
    Ok(())
}

fn bounded(value: &Value) -> bool {
    serde_json::to_vec(value).is_ok_and(|bytes| bytes.len() <= MAX_VALUE_BYTES)
}

/// The original and desired state of one member.
#[derive(Clone, Debug, PartialEq)]
pub struct WidgetEntry {
    pub original: Option<Value>,
    pub desired: Option<Value>,
}

/// Touched widget members, compared and written like a `DesktopPatch`.
/// Entries whose desired value equals the original are guards: checked for
/// outside changes, never written.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WidgetPatch {
    entries: BTreeMap<&'static str, WidgetEntry>,
    /// Undo only: when the file still holds exactly the first text, write
    /// the second (its bytes from before the change; `None` = no file).
    exact: Option<(Option<String>, Option<String>)>,
}

impl WidgetPatch {
    pub fn new() -> Self {
        Self::default()
    }
    /// Records `pointer`, which must be allowlisted. A new desired value
    /// must pass the member's validator; `None` restores absence.
    pub fn set(
        &mut self,
        pointer: &str,
        original: Option<Value>,
        desired: Option<Value>,
    ) -> Result<(), String> {
        let field = field(pointer).ok_or_else(|| format!("Halcyon does not edit {pointer}"))?;
        if let Some(value) = &desired
            && original.as_ref() != Some(value)
            && !field.accepts(value)
        {
            return Err(format!("Invalid value for {}", field.label));
        }
        for value in original.iter().chain(desired.iter()) {
            if !bounded(value) {
                return Err(format!("{} is too large", field.label));
            }
        }
        self.entries
            .insert(field.pointer, WidgetEntry { original, desired });
        Ok(())
    }
    pub(crate) fn with_exact(mut self, expected: Option<String>, restore: Option<String>) -> Self {
        self.exact = Some((expected, restore));
        self
    }
    pub(crate) fn forget_exact(&mut self) {
        self.exact = None;
    }
    pub(crate) fn exact(&self) -> Option<&(Option<String>, Option<String>)> {
        self.exact.as_ref()
    }

    /// Undo over a newer, unrelated edit must merge individual fields. Remove
    /// only the empty containers created for those fields. A pre-existing
    /// empty object or a sibling added since the change still belongs to the user.
    pub(super) fn restore_absent_parents(&self, value: &mut Value) -> Result<(), String> {
        let Some((_, restore)) = self.exact() else {
            return Ok(());
        };
        let prior = crate::config::parse_config_text(restore.as_deref())?;
        for (mut pointer, entry) in self.changes() {
            if entry.desired.is_some() {
                continue;
            }
            while let Some((parent, _)) = pointer.rsplit_once('/') {
                if parent.is_empty()
                    || prior.pointer(parent).is_some()
                    || !value
                        .pointer(parent)
                        .and_then(Value::as_object)
                        .is_some_and(serde_json::Map::is_empty)
                {
                    break;
                }
                put(value, parent, None)?;
                pointer = parent;
            }
        }
        Ok(())
    }

    /// Every entry, guards included.
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, &WidgetEntry)> {
        self.entries
            .iter()
            .map(|(pointer, entry)| (*pointer, entry))
    }
    /// Entries that write.
    pub fn changes(&self) -> impl Iterator<Item = (&'static str, &WidgetEntry)> {
        self.iter()
            .filter(|(_, entry)| entry.original != entry.desired)
    }
    /// Whether nothing would be written.
    pub fn is_empty(&self) -> bool {
        self.changes().next().is_none()
    }
    /// Combines patches from independent domains. Identical entries are
    /// kept once; anything else touching the same member is an overlap and
    /// leaves `self` unchanged.
    pub fn merge(&mut self, other: WidgetPatch) -> Result<(), Vec<String>> {
        let overlaps: Vec<String> = other
            .entries
            .iter()
            .filter(|(pointer, entry)| {
                self.entries
                    .get(*pointer)
                    .is_some_and(|mine| mine != *entry)
            })
            .map(|(pointer, _)| label(pointer))
            .collect();
        if !overlaps.is_empty() || (self.exact.is_some() && other.exact.is_some()) {
            return Err(overlaps);
        }
        self.entries.extend(other.entries);
        self.exact = self.exact.take().or(other.exact);
        Ok(())
    }
}

/// The user-facing name of an allowlisted member.
pub fn label(pointer: &str) -> String {
    field(pointer).map_or_else(|| pointer.to_string(), |field| field.label.to_string())
}

/// One member as a completed change wrote it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WidgetFieldChange {
    pub pointer: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present_value"
    )]
    pub before: Option<Value>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present_value"
    )]
    pub after: Option<Value>,
}

/// The widget part of a journal or Undo record: the whole file before and
/// after (for exact restoration) plus each member written.
fn present_value<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Value>, D::Error> {
    Value::deserialize(deserializer).map(Some)
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WidgetChange {
    /// New receipts target reserved instance identities through the adapter.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub design_v1: bool,
    pub before: Option<String>,
    pub after: Option<String>,
    pub fields: Vec<WidgetFieldChange>,
}

impl<'de> Deserialize<'de> for WidgetChange {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Record {
            #[serde(default)]
            design_v1: bool,
            before: Option<String>,
            after: Option<String>,
            fields: Vec<WidgetFieldChange>,
        }
        let mut record = Record::deserialize(deserializer)?;
        let before = crate::config::parse_config_text(record.before.as_deref())
            .map_err(serde::de::Error::custom)?;
        let after = crate::config::parse_config_text(record.after.as_deref())
            .map_err(serde::de::Error::custom)?;
        for field in &mut record.fields {
            // Version-one records encoded both absent and explicit null as
            // JSON null. Their exact file snapshots resolve that ambiguity.
            if field.before == Some(Value::Null) {
                field.before = get(&before, &field.pointer);
            }
            if field.after == Some(Value::Null) {
                field.after = get(&after, &field.pointer);
            }
        }
        Ok(Self {
            design_v1: record.design_v1,
            before: record.before,
            after: record.after,
            fields: record.fields,
        })
    }
}

impl WidgetChange {
    /// Refuses records that name members outside the allowlist or carry
    /// oversized text, so a damaged file can never address anything else.
    pub fn validate(&self) -> Result<(), String> {
        for text in self.before.iter().chain(self.after.iter()) {
            if text.len() > MAX_CONFIG_BYTES {
                return Err("Recorded widget settings are too large".into());
            }
        }
        if self.fields.len() > FIELDS.len() + LOCAL_FIELDS.len() + 1 {
            return Err("Too many recorded widget settings".into());
        }
        for change in &self.fields {
            if field(&change.pointer).is_none() {
                return Err(format!("Unsupported widget setting {}", change.pointer));
            }
            if change
                .before
                .iter()
                .chain(change.after.iter())
                .any(|value| !bounded(value))
            {
                return Err(format!("{} is too large", label(&change.pointer)));
            }
        }
        Ok(())
    }
    /// The patch that reverses this change, for Undo.
    pub(crate) fn reverse(&self) -> Result<WidgetPatch, String> {
        self.validate()?;
        let mut patch = WidgetPatch::new();
        for change in &self.fields {
            let field = field(&change.pointer).ok_or("Unsupported widget setting")?;
            // The original value is restored as it was, without the
            // new-value validator (it may predate this version's limits).
            patch.entries.insert(
                field.pointer,
                WidgetEntry {
                    original: change.after.clone(),
                    desired: change.before.clone(),
                },
            );
        }
        Ok(patch.with_exact(self.after.clone(), self.before.clone()))
    }
    pub fn labels(&self) -> Vec<String> {
        self.fields
            .iter()
            .map(|change| label(&change.pointer))
            .collect()
    }
}

fn material(value: &Value) -> bool {
    serde_json::from_value::<Option<crate::materials::Finish>>(value.clone())
        .is_ok_and(|f| f.is_none_or(|f| f.validate().is_ok()))
}

#[cfg(test)]
#[path = "widget_tests.rs"]
mod tests;
