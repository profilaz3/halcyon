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
    Vec::<WidgetStack>::deserialize(value).is_ok_and(|stacks| validate(&stacks).is_ok())
}

pub(super) fn patch(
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
        let value = patch_config(&path, |value| patch(value, &self.widget_stacks, next))?;
        Self::from_saved_value(value)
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
