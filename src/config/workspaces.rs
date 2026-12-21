//! A workspace owns a view of the desktop. Its data sources, credentials,
//! permissions and monitor assignments always come from the desktop itself.
use super::{
    Appearance, Config, PlacementPreferences, Widget, monitors::MonitorLayout, stacks::WidgetStack,
};
use crate::desktop_theme::Family;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const LIMIT: u8 = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Work,
    Personal,
    Gaming,
}

impl Role {
    pub const ALL: [Self; 3] = [Self::Work, Self::Personal, Self::Gaming];
    pub fn key(self) -> &'static str {
        match self {
            Self::Work => "work",
            Self::Personal => "personal",
            Self::Gaming => "gaming",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Work => "Work",
            Self::Personal => "Personal",
            Self::Gaming => "Gaming",
        }
    }
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Preferences {
    pub enabled: bool,
    pub entries: BTreeMap<Role, Identity>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    pub number: u8,
    /// None follows the desktop, including day and night appearance.
    pub family: Option<Family>,
    pub show_widgets: bool,
    pub layout: Layout,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub visible: BTreeSet<Widget>,
    #[serde(default)]
    pub widget_positions: BTreeMap<String, [f32; 2]>,
    #[serde(default)]
    pub widget_sizes: BTreeMap<String, [f32; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub widget_stacks: Vec<WidgetStack>,
    #[serde(default)]
    pub placement: PlacementPreferences,
}

/// A command is tied to the workspace it was issued on. Never redirect a
/// queued gesture to a new assignment, even after a compositor reconnect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scope {
    pub role: Role,
    pub number: u8,
}

/// Only the overlaid values are kept here. This state is never serialized.
#[derive(Clone, Debug)]
pub struct Active {
    scope: Scope,
    original: Layout,
    monitors: BTreeMap<String, BTreeMap<String, MonitorLayout>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edit {
    Enabled(bool),
    Assign(Role, u8),
    Family(Role, Option<Family>),
    Show(Role, bool),
    Capture(Role),
}

impl Layout {
    fn capture(cfg: &Config) -> Self {
        Self {
            visible: Widget::ALL
                .into_iter()
                .filter(|&w| cfg.widget_enabled(w))
                .collect(),
            widget_positions: cfg
                .widget_positions
                .iter()
                .filter(|(key, _)| Widget::parse(key).is_some())
                .map(|(key, at)| (key.clone(), *at))
                .collect(),
            widget_sizes: cfg.widget_sizes.clone(),
            widget_stacks: cfg.widget_stacks.clone(),
            placement: cfg.placement,
        }
    }

    fn validate(&self) -> Result<(), String> {
        if !matches!(self.placement.columns, 12 | 16 | 24)
            || self.widget_positions.iter().any(|(k, p)| {
                Widget::parse(k).is_none() || p.iter().any(|v| !(0.0..=1.0).contains(v))
            })
            || self
                .widget_sizes
                .iter()
                .any(|(k, s)| Widget::parse(k).is_none() || !crate::layout::valid_size(*s))
        {
            return Err("Choose a valid workspace layout.".into());
        }
        super::stacks::validate(&self.widget_stacks)
    }

    fn swap(&mut self, config: &mut Config) {
        std::mem::swap(&mut self.widget_positions, &mut config.widget_positions);
        std::mem::swap(&mut self.widget_sizes, &mut config.widget_sizes);
        std::mem::swap(&mut self.widget_stacks, &mut config.widget_stacks);
        std::mem::swap(&mut self.placement, &mut config.placement);
    }
}

impl Preferences {
    pub fn empty(&self) -> bool {
        !self.enabled && self.entries.is_empty()
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.empty() && self.entries.len() != Role::ALL.len() {
            return Err("Choose a workspace for each identity.".into());
        }
        let mut assigned = BTreeSet::new();
        for entry in self.entries.values() {
            if !(1..=LIMIT).contains(&entry.number) || !assigned.insert(entry.number) {
                return Err("Give each identity a different workspace number.".into());
            }
            entry.layout.validate()?;
        }
        Ok(())
    }

    pub fn scope(&self, number: u8) -> Option<Scope> {
        if !self.enabled {
            return None;
        }
        self.entries
            .iter()
            .find_map(|(&role, entry)| (entry.number == number).then_some(Scope { role, number }))
    }

    fn edit(&mut self, action: Edit, desktop: &Config) -> Result<(), String> {
        if let Edit::Enabled(on) = action {
            if on && self.entries.is_empty() {
                let layout = Layout::capture(desktop);
                for (role, number, family) in [
                    (Role::Work, 1, Family::Blueprint),
                    (Role::Personal, 2, Family::Soft),
                    (Role::Gaming, 3, Family::Midnight),
                ] {
                    self.entries.insert(
                        role,
                        Identity {
                            number,
                            family: Some(family),
                            show_widgets: role != Role::Gaming,
                            layout: layout.clone(),
                        },
                    );
                }
            }
            self.enabled = on;
            return self.validate();
        }
        if !self.enabled {
            return Err("Turn on workspace identities to edit them.".into());
        }
        let role = match action {
            Edit::Enabled(_) => unreachable!(),
            Edit::Assign(role, _)
            | Edit::Family(role, _)
            | Edit::Show(role, _)
            | Edit::Capture(role) => role,
        };
        if let Edit::Assign(_, number) = action {
            // Move both names and their layouts together. No identity is lost.
            let previous = self.entries[&role].number;
            if let Some(other) = self
                .entries
                .values_mut()
                .find(|entry| entry.number == number)
            {
                other.number = previous;
            }
        }
        let entry = self
            .entries
            .get_mut(&role)
            .ok_or("Workspace identity is unavailable.")?;
        match action {
            Edit::Enabled(_) => unreachable!(),
            Edit::Assign(_, number) => entry.number = number,
            Edit::Family(_, family) => entry.family = family,
            Edit::Show(_, on) => entry.show_widgets = on,
            Edit::Capture(_) => entry.layout = Layout::capture(desktop),
        }
        self.validate()
    }
}

pub fn valid_value(value: &Value) -> bool {
    Preferences::deserialize(value).is_ok_and(|p| p.validate().is_ok())
}

impl Scope {
    pub fn reset_layout(self) -> Result<Config, String> {
        let path = Config::path().ok_or("Configuration directory unavailable")?;
        let value = super::patch_config(&path, |raw| {
            let layout = self
                .layout_mut(raw)?
                .as_object_mut()
                .ok_or("Invalid workspace layout.")?;
            for key in ["widget_positions", "widget_sizes", "widget_stacks"] {
                layout.remove(key);
            }
            Ok(())
        })?;
        Config::from_saved_value(value).map(|config| config.for_workspace(Some(self)))
    }

    pub(crate) fn layout_mut(self, raw: &mut Value) -> Result<&mut Value, String> {
        let prefs = &mut raw["workspace_identities"];
        if prefs["enabled"] != true || prefs["entries"][self.role.key()]["number"] != self.number {
            return Err(
                "Workspace assignments changed. Reopen Arrange to use the current layout.".into(),
            );
        }
        prefs
            .get_mut("entries")
            .and_then(|v| v.get_mut(self.role.key()))
            .and_then(|v| v.get_mut("layout"))
            .ok_or_else(|| "The workspace layout is unavailable.".into())
    }
}

pub(crate) fn patch_shown(layout: &mut Value, shown: &[(Widget, bool)]) -> Result<(), String> {
    if shown.is_empty() {
        return Ok(());
    }
    let mut visible =
        BTreeSet::<Widget>::deserialize(&layout["visible"]).map_err(|e| e.to_string())?;
    for &(widget, on) in shown {
        if on {
            visible.insert(widget);
        } else {
            visible.remove(&widget);
        }
    }
    layout["visible"] = serde_json::json!(visible);
    Ok(())
}

impl Config {
    pub fn workspace_scope(&self) -> Option<Scope> {
        self.active_workspace.as_ref().map(|active| active.scope)
    }

    fn identity(&self) -> Option<&Identity> {
        self.workspace_identities
            .entries
            .get(&self.workspace_scope()?.role)
    }

    pub fn workspace_family(&self) -> Option<Family> {
        self.identity()?.family
    }

    pub fn workspace_appearance(&self, mut appearance: Appearance) -> Appearance {
        if let Some(family) = self.workspace_family() {
            let style = family.spec();
            appearance.family = Some(family);
            appearance.surface = None;
            appearance.accent = Some(style.accent);
            appearance.color_policy = Some(super::ColorPolicy::Theme);
            (
                appearance.opacity,
                appearance.corner_radius,
                appearance.border_opacity,
            ) = style.geometry;
        }
        appearance
    }

    pub fn workspace_allows(&self, w: Widget) -> bool {
        self.identity()
            .is_none_or(|i| i.show_widgets && i.layout.visible.contains(&w))
    }

    pub fn workspace_can_add(&self, w: Widget) -> bool {
        self.identity().is_none_or(|i| {
            // The sections of Daily overview belong to its single card.
            // Their global preferences are never workspace switches.
            i.show_widgets && self.widget_enabled(w) && self.widget_host(w) == w
        })
    }

    /// Applying an identity is reversible and does not touch the config file.
    pub fn for_workspace(mut self, scope: Option<Scope>) -> Self {
        if let Some(mut previous) = self.active_workspace.take() {
            previous.original.swap(&mut self);
            self.monitor_layouts = previous.monitors;
        }
        if let Some(scope) = scope
            && self.workspace_identities.scope(scope.number) == Some(scope)
        {
            let mut original = self.workspace_identities.entries[&scope.role]
                .layout
                .clone();
            original.swap(&mut self);
            self.active_workspace = Some(Box::new(Active {
                scope,
                original,
                monitors: std::mem::take(&mut self.monitor_layouts),
            }));
        }
        self
    }

    pub fn save_workspace_edit(
        &self,
        action: Edit,
        displays: &super::monitors::Contexts,
    ) -> Result<Self, String> {
        let path = Self::path().ok_or("Configuration directory unavailable")?;
        let value = super::patch_config(&path, |raw| {
            let current: Config = serde_json::from_value(raw.clone()).map_err(|e| e.to_string())?;
            let mut prefs = current.workspace_identities.clone();
            if prefs != self.workspace_identities {
                return Err(
                    "Workspace identities changed elsewhere. Refresh before editing them.".into(),
                );
            }
            prefs.validate()?;
            prefs.edit(action, &current.on_displays(displays))?;
            raw["workspace_identities"] = serde_json::json!(prefs);
            Ok(())
        })?;
        Self::from_saved_value(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::store::widget::{self, WidgetGroup};

    #[test]
    fn workspace_identities_are_local_and_capture_only_safe_layout_fields() {
        let mut cfg = Config::default();
        cfg.calendar_private = true;
        cfg.project_roots = vec!["/home/private/checkout".into()];
        cfg.widget_display = Some("private-monitor-identifier".into());
        cfg.clipboard.capture = true;
        cfg.widget_positions.insert("weather".into(), [0.2, 0.8]);
        let mut prefs = Preferences::default();
        prefs.edit(Edit::Enabled(true), &cfg).unwrap();
        let value = serde_json::json!(&prefs);
        assert!(valid_value(&value));
        assert!(widget::field("/workspace_identities").is_some());
        assert!(!widget::fields(WidgetGroup::Layout).any(|f| f.pointer == "/workspace_identities"));
        let saved = value.to_string();
        for secret in [
            "private",
            "project_roots",
            "capture",
            "account",
            "monitor",
            "location",
            "calendar_private",
        ] {
            assert!(!saved.contains(secret), "captured {secret}");
        }
        assert_eq!(
            prefs.entries[&Role::Work].layout.widget_positions,
            cfg.widget_positions
        );
        let mut bad = value.clone();
        bad["entries"]["work"]["layout"]["account"] = true.into();
        assert!(!valid_value(&bad));
        let mut bad = value.clone();
        bad["entries"]["gaming"]["number"] = 2.into();
        assert!(!valid_value(&bad));
        let mut bad = value;
        bad["entries"]["personal"]["layout"]["widget_sizes"] =
            serde_json::json!({"weather":[-2.,180.]});
        assert!(!valid_value(&bad));
    }

    #[test]
    fn workspace_assignment_swap_preserves_layouts_and_global_access() {
        let mut cfg = Config::default();
        cfg.widget_positions.insert("calendar".into(), [0.6, 0.45]);
        cfg.workspace_identities = {
            let mut prefs = Preferences::default();
            prefs.edit(Edit::Enabled(true), &cfg).unwrap();
            prefs.edit(Edit::Assign(Role::Gaming, 1), &cfg).unwrap();
            prefs
        };
        let prefs = &cfg.workspace_identities;
        assert_eq!(prefs.scope(3).unwrap().role, Role::Work);
        assert_eq!(prefs.scope(1).unwrap().role, Role::Gaming);
        assert_eq!(prefs.scope(2).unwrap().role, Role::Personal);
        assert!(prefs.scope(4).is_none());
        let active = cfg.clone().for_workspace(prefs.scope(1));
        assert!(Widget::ALL.into_iter().all(|w| !active.widget_visible(w)));
        let mut base = active.for_workspace(None);
        assert_eq!(base.widget_positions, cfg.widget_positions);
        base.widgets_visible = false;
        let work = base.for_workspace(prefs.scope(3));
        assert!(Widget::ALL.into_iter().all(|w| !work.widget_visible(w)));
        assert!(!work.workspace_can_add(Widget::Clipboard));
    }
}
