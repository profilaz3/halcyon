//! Persistent singleton groups. A stack owns its slot, never its members' settings.
use super::{Config, Widget, patch_config};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WidgetStack {
    pub members: Vec<Widget>,
    pub selected: Widget,
    pub position: [f32; 2],
    pub size: [f32; 2],
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub follow_music: bool,
}

pub(crate) const MIN_DRAG: f32 = 12.;
pub(crate) const MARKER_WIDTH: f32 = 16.;
pub(crate) const MARKER_PITCH: f32 = 20.;

/// Desktop and Arrange share the same inset page markers. For a large
/// stack the markers follow the current page, with a neighbour on each side.
pub(crate) fn markers(count: usize, current: usize, height: f32) -> std::ops::Range<usize> {
    const CORNERS: f32 = 2. * 28.;
    let capacity = (((height - CORNERS) / MARKER_PITCH) as usize)
        .clamp(3, 7)
        .min(count);
    let first = current.saturating_sub(capacity / 2).min(count - capacity);
    first..first + capacity
}

pub(crate) fn minimum_size(members: impl IntoIterator<Item = Widget>) -> [f32; 2] {
    let mut minimum = [0_f32; 2];
    for widget in members {
        let min = crate::layout::minimum_size(widget);
        minimum[0] = minimum[0].max(min[0]);
        minimum[1] = minimum[1].max(min[1]);
    }
    minimum
}

pub(crate) fn fitted_size(
    members: impl IntoIterator<Item = Widget>,
    size: [f32; 2],
    screen: [f32; 2],
) -> [f32; 2] {
    let min = minimum_size(members);
    [0, 1].map(|axis| {
        size[axis]
            .max(min[axis])
            .min((screen[axis] - 2. * crate::layout::EDGE_GAPS[axis]).max(1.))
    })
}

/// Draws each stack in `layout` as the one card in front of its group, and
/// returns how low each of those cards may become.
pub(crate) fn project(
    layout: &mut crate::layout_state::Snapshot,
    stacks: &[WidgetStack],
    enabled: impl Fn(Widget) -> bool,
) -> std::collections::BTreeMap<Widget, f32> {
    let mut heights = std::collections::BTreeMap::new();
    for stack in stacks {
        let pages = stack.pages_in(layout, &enabled);
        let Some(front) = stack.front(&pages) else {
            continue;
        };
        heights.insert(front, minimum_size(pages.iter().copied())[1]);
        let size = fitted_size(pages.iter().copied(), stack.size, layout.screen);
        layout.widgets.retain_mut(|g| {
            if g.key == front.key() {
                g.size = size;
                g.position = crate::layout::decode(stack.position, size, layout.screen);
                g.placed = crate::layout::fit::Placed::ByPerson;
                true
            } else {
                !pages.iter().any(|p| p.key() == g.key)
            }
        });
    }
    heights
}

/// Keep edges free for ordinary placement and near misses.
pub(crate) fn inside_target(pointer: [f32; 2], at: [f32; 2], size: [f32; 2]) -> bool {
    [0, 1].into_iter().all(|axis| {
        let inset = (size[axis] * 0.16).min(48.);
        (at[axis] + inset..=at[axis] + size[axis] - inset).contains(&pointer[axis])
    })
}

pub(crate) fn step(pages: &[Widget], current: Widget, direction: i8) -> Option<Widget> {
    let index = pages.iter().position(|w| *w == current)?;
    let next = (index as isize + isize::from(direction)).rem_euclid(pages.len() as isize);
    Some(pages[next as usize])
}

pub(crate) fn join(
    stacks: &mut Vec<WidgetStack>,
    member: Widget,
    owner: Widget,
    position: [f32; 2],
    size: [f32; 2],
) {
    if let Some(stack) = stacks.iter_mut().find(|s| s.members.contains(&owner)) {
        stack.members.push(member);
        stack.selected = member;
    } else {
        stacks.push(WidgetStack {
            members: vec![owner, member],
            selected: member,
            position,
            size,
            follow_music: false,
        });
    }
}

impl WidgetStack {
    /// Resolve the same-output group from a Settings snapshot. A disconnected
    /// display with Hide selected has no entry in a live placement map.
    pub(crate) fn pages_in(
        &self,
        snapshot: &crate::layout_state::Snapshot,
        enabled: impl Fn(Widget) -> bool,
    ) -> Vec<Widget> {
        let outputs = &snapshot.widget_displays;
        let enabled =
            |w: &Widget| enabled(*w) && (outputs.is_empty() || outputs.contains_key(w.key()));
        let Some(first) = self.members.iter().copied().find(enabled) else {
            return Vec::new();
        };
        self.members
            .iter()
            .copied()
            .filter(|w| enabled(w) && outputs.get(w.key()) == outputs.get(first.key()))
            .collect()
    }

    pub(crate) fn front(&self, pages: &[Widget]) -> Option<Widget> {
        if pages.len() < 2 {
            return None;
        }
        Some(if pages.contains(&self.selected) {
            self.selected
        } else {
            pages[0]
        })
    }
}

pub fn validate(stacks: &[WidgetStack]) -> Result<(), String> {
    let mut seen = [false; Widget::ALL.len()];
    for stack in stacks {
        if stack.members.len() < 2
            || !stack.members.contains(&stack.selected)
            || stack
                .members
                .iter()
                .any(|&w| std::mem::replace(&mut seen[w as usize], true))
        {
            return Err("Each stack needs at least two distinct widgets and a selected page. A widget can belong to only one stack.".into());
        }
        if !crate::layout::valid_size(stack.size)
            || !stack.position.iter().all(|n| (0.0..=1.0).contains(n))
        {
            return Err("Choose a valid desktop position and size for the widget stack.".into());
        }
    }
    Ok(())
}

pub fn valid_value(value: &Value) -> bool {
    // Portable profiles preserve the original JSON. Reject extra members
    // before that JSON can travel, even if normal deserialization ignores them.
    let known = ["members", "selected", "position", "size", "follow_music"];
    value.as_array().is_some_and(|items| {
        items.len() <= Widget::ALL.len() / 2
            && items.iter().all(|item| {
                item.as_object()
                    .is_some_and(|map| map.keys().all(|key| known.contains(&key.as_str())))
            })
    }) && Vec::<WidgetStack>::deserialize(value).is_ok_and(|stacks| validate(&stacks).is_ok())
}

pub(crate) fn patch(
    value: &mut Value,
    before: &[WidgetStack],
    after: &[WidgetStack],
) -> Result<(), String> {
    if before == after {
        return Ok(());
    }
    validate(after)?;
    let current = value
        .get("widget_stacks")
        .map(Vec::<WidgetStack>::deserialize)
        .transpose()
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    if current != before && current != after {
        return Err(
            "Widget stacks changed elsewhere. Reopen Arrange to use the latest layout.".into(),
        );
    }
    if after.is_empty() {
        value
            .as_object_mut()
            .ok_or("Invalid desktop preferences")?
            .remove("widget_stacks");
    } else {
        value["widget_stacks"] = serde_json::json!(after);
    }
    Ok(())
}

impl Config {
    pub(crate) fn save_stacks(&self, next: &[WidgetStack]) -> Result<Self, String> {
        let path = Self::path().ok_or("Configuration directory unavailable")?;
        let workspace = self.workspace_scope();
        let value = patch_config(&path, |raw| {
            let value = match workspace {
                Some(scope) => scope.layout_mut(raw)?,
                None => raw,
            };
            patch(value, &self.widget_stacks, next)
        })?;
        Self::from_saved_value(value).map(|config| config.for_workspace(workspace))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn pair() -> WidgetStack {
        WidgetStack {
            members: vec![Widget::Calendar, Widget::Music],
            selected: Widget::Calendar,
            position: [0.1, 0.4],
            size: [340., 260.],
            follow_music: false,
        }
    }

    #[test]
    fn widget_stack_paginated_dots_keep_the_active_page_and_its_neighbors_reachable() {
        for height in [64., 120., 180., 360.] {
            for count in 2..=24 {
                for current in 0..count {
                    let shown = markers(count, current, height);
                    assert!(shown.len() <= 7);
                    assert!(shown.contains(&current.saturating_sub(1)));
                    assert!(shown.contains(&current));
                    assert!(shown.contains(&((current + 1).min(count - 1))));
                    assert!(shown.end <= count);
                }
            }
        }
    }

    #[test]
    fn widget_stack_roundtrip_preserves_individual_preferences_and_rejects_stale_changes() {
        let original = json!({"widget_sizes":{"calendar":[390.,350.]}, "future":{"keep":true}});
        let mut value = original.clone();
        patch(&mut value, &[], &[pair()]).unwrap();
        assert!(valid_value(&value["widget_stacks"]));
        assert_eq!(Config::deserialize(&value).unwrap().widget_stacks, [pair()]);
        let mut other = pair();
        other.selected = Widget::Music;
        assert!(patch(&mut value, &[other], &[]).is_err());
        assert_eq!(Config::deserialize(&value).unwrap().widget_stacks, [pair()]);
        patch(&mut value, &[pair()], &[]).unwrap();
        assert_eq!(value, original);
    }

    #[test]
    fn widget_stack_uses_available_members_on_one_display() {
        let mut stack = pair();
        stack.members.push(Widget::Weather);
        let mut snapshot = crate::layout_state::public_preview(&Config::default());
        let all = stack.pages_in(&snapshot, |_| true);
        assert_eq!(all, stack.members);
        assert_eq!(minimum_size(all), [300., 240.]);
        snapshot.widget_displays = [
            ("calendar".into(), "DP-1".into()),
            ("music".into(), "DP-2".into()),
            ("weather".into(), "DP-2".into()),
        ]
        .into();
        let pages = stack.pages_in(&snapshot, |_| true);
        assert_eq!(pages, [Widget::Calendar]);
        assert!(stack.front(&pages).is_none());
        let pages = stack.pages_in(&snapshot, |w| w != Widget::Calendar);
        assert_eq!(pages, [Widget::Music, Widget::Weather]);
        assert_eq!(stack.front(&pages), Some(Widget::Music));
        snapshot.widget_displays.remove("calendar");
        assert_eq!(stack.pages_in(&snapshot, |_| true), pages);
    }

    #[test]
    fn widget_stack_rejects_duplicates_bad_geometry_and_missing_pages() {
        assert!(validate(&[pair(), pair()]).is_err());
        let mut invalid = pair();
        invalid.members[0] = Widget::Music;
        invalid.selected = Widget::Music;
        assert!(validate(&[invalid]).is_err());
        let mut invalid = pair();
        invalid.position[1] = f32::NAN;
        assert!(validate(&[invalid]).is_err());
        let mut invalid = pair();
        invalid.size[0] = 0.;
        assert!(validate(&[invalid]).is_err());
        let mut invalid = pair();
        invalid.selected = Widget::Clock;
        assert!(validate(&[invalid]).is_err());
        assert!(!valid_value(&json!([{"members":["clock","nonesuch"]}])));
    }
}
