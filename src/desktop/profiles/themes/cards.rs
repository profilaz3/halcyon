//! Shared by the appearance planner and the comparison preview. A legacy
//! edit can predate the ownership bits, so also compare the previous style.
use super::*;
use crate::desktop::actions::override_for_widget;

const OPACITY: &str = "/appearance/opacity";
const CORNERS: &str = "/appearance/corner_radius";
const OUTLINE: &str = "/appearance/border_opacity";
const SHADOW: &str = "/appearance/widget_shadow";
const SURFACE: &str = "/appearance/surface";

#[derive(Clone, Copy, Default, PartialEq)]
pub struct CardEdits {
    opacity: Option<u8>,
    corners: Option<u16>,
    outline: Option<u8>,
    shadow: Option<desktop_theme::Shadow>,
    surface: Option<Option<desktop_theme::Surface>>,
}

impl CardEdits {
    pub fn from(a: Appearance) -> Self {
        let old = a.family.map(Family::geometry);
        let owns = |key| a.overrides & override_for_widget(key) != 0;
        Self {
            opacity: (owns(OPACITY) || old.is_some_and(|g| g.0 != a.opacity)).then_some(a.opacity),
            corners: (owns(CORNERS) || old.is_some_and(|g| g.1 != a.corner_radius))
                .then_some(a.corner_radius),
            outline: (owns(OUTLINE) || old.is_some_and(|g| g.2 != a.border_opacity))
                .then_some(a.border_opacity),
            shadow: a.widget_shadow,
            surface: (owns(SURFACE) || old.is_some() && a.surface.is_some()).then_some(a.surface),
        }
    }

    pub fn any(self) -> bool {
        self != Self::default()
    }

    pub fn preview(self, a: &mut Appearance) {
        if let Some(v) = self.opacity {
            a.opacity = v;
        }
        if let Some(v) = self.corners {
            a.corner_radius = v;
        }
        if let Some(v) = self.outline {
            a.border_opacity = v;
        }
        a.widget_shadow = self.shadow;
        if let Some(v) = self.surface {
            a.surface = v;
        }
    }

    pub(super) fn keep(a: Appearance, next: &mut Profile) -> Result<(), ProfileError> {
        let Some(style) = &mut next.widget_style else {
            return Ok(());
        };
        let own = Self::from(a);
        let assist = "/appearance/contrast_assist";
        let keep_assist = a.overrides & override_for_widget(assist) != 0
            || a.family.is_some() && a.contrast_assist;
        for (pointer, value) in [
            (OPACITY, own.opacity.map(Value::from)),
            (CORNERS, own.corners.map(Value::from)),
            (OUTLINE, own.outline.map(Value::from)),
            (SHADOW, own.shadow.map(|v| json!(v))),
            (SURFACE, own.surface.map(|v| json!(v))),
            (assist, keep_assist.then_some(json!(a.contrast_assist))),
        ] {
            if let Some(value) = value {
                widget::put(style, pointer, Some(value)).map_err(ProfileError::Invalid)?;
            }
        }
        Ok(())
    }

    /// Explicit opt-in for the card fields. Leave contrast,
    /// personal fonts, optical effects and all native overrides in place.
    pub fn reset(style: &mut Value, family: Family) {
        let (opacity, corners, outline) = family.geometry();
        let mut bits = style
            .pointer("/appearance/overrides")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        for (key, value) in [
            (OPACITY, json!(opacity)),
            (CORNERS, json!(corners)),
            (OUTLINE, json!(outline)),
            (SURFACE, Value::Null),
            (SHADOW, Value::Null),
        ] {
            bits &= !override_for_widget(key);
            let _ = widget::put(style, key, Some(value));
        }
        let _ = widget::put(style, "/appearance/overrides", Some(bits.into()));
    }
}
