//! The card renderer gets one local phase across outputs. It never updates
//! the saved accent, the wallpaper analysis or the system theme.
use super::{Config, Palette};
use crate::{drawer::Widget, moments::Phase, widget_style};
use chrono::{DateTime, Local, TimeZone, Timelike};
use cosmic::iced::Color;
use std::time::{Instant, SystemTime};

const MORNING: u32 = 7;
const EVENING: u32 = 19;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Warmth,
    Pointer,
}

impl Effect {
    pub fn key(self) -> &'static str {
        match self {
            Self::Warmth => "evening_warmth",
            Self::Pointer => "pointer_highlight",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Warmth => "Evening warmth",
            Self::Pointer => "Pointer highlight",
        }
    }
    pub fn enabled(self, config: &Config) -> bool {
        match self {
            Self::Warmth => config.appearance.evening_warmth,
            Self::Pointer => config.appearance.pointer_highlight,
        }
    }
}

fn evening(hour: u32) -> bool {
    !(MORNING..EVENING).contains(&hour)
}

pub fn local_evening() -> bool {
    evening(Local::now().hour())
}

/// Resolve the next boundary in civil time. A night spanning a clock change
/// can be eleven or thirteen hours long.
fn boundary<T: TimeZone>(now: DateTime<T>) -> Option<std::time::Duration> {
    let today = now.date_naive();
    let (date, hour) = match now.hour() {
        h if h < MORNING => (today, MORNING),
        h if h < EVENING => (today, EVENING),
        _ => (today.succ_opt()?, MORNING),
    };
    let wall = date.and_hms_opt(hour, 0, 0)?;
    // A local time can be missing when the offset jumps forward.
    let next = (0..=24).find_map(|offset| {
        now.timezone()
            .from_local_datetime(&wall.checked_add_signed(chrono::Duration::hours(offset))?)
            .earliest()
    })?;
    (next - now).to_std().ok()
}

impl Config {
    fn living_allowed(&self) -> bool {
        !self.appearance.contrast_assist && self.workspace_family().is_none()
    }

    pub fn pointer_highlight(&self) -> bool {
        self.appearance.pointer_highlight && self.material_motion && self.living_allowed()
    }

    pub fn follows_local_evening(&self) -> bool {
        self.appearance.evening_warmth
            && self.moments.active.is_none()
            && self.living_allowed()
            && self.widgets_visible
            && Widget::ALL.into_iter().any(|w| self.widget_visible(w))
    }

    /// Keep an unchanged deadline between events so a pointer move cannot
    /// restart the desktop's shared wake subscription.
    pub fn evening_deadline(&self, (tick, wall): (Instant, SystemTime)) -> Option<Instant> {
        if !self.follows_local_evening() {
            return None;
        }
        tick.checked_add(boundary(DateTime::<Local>::from(wall))?)
    }

    pub fn living_palette(&self, palette: Palette) -> Palette {
        if self.appearance.evening_warmth
            && self.living_allowed()
            && self
                .moments
                .active
                .map_or(self.local_evening, |phase| phase == Phase::Night)
        {
            // A per-widget glass setting can replace the shared card
            // opacity. Check the color at the opacity actually drawn.
            let mut card = warm(self.glass_palette(palette));
            card.background.a = palette.background.a;
            card
        } else {
            palette
        }
    }
}

/// Blend toward a soft amber, easing off on cards with very little contrast
/// to spare. A surface already at the limit (e.g. pure black behind a dim
/// accent) can stay unchanged. Never retint the text, artwork or accent.
pub fn warm(mut palette: Palette) -> Palette {
    let base = palette.background;
    if base.a <= 0. {
        return palette;
    }
    let inks = [palette.foreground, palette.muted, palette.accent];
    for strength in [0.075, 0.04, 0.02] {
        let target = Color {
            r: base.r + (1. - base.r) * strength,
            g: base.g + (0.53 - base.g) * strength,
            b: base.b + (0.14 - base.b) * strength,
            ..base
        };
        if inks.into_iter().all(|ink| {
            let after = widget_style::worst_ratio(ink, target, target.a);
            after >= 4.5 || after + 0.00001 >= widget_style::worst_ratio(ink, base, base.a)
        }) {
            palette.background = target;
            break;
        }
    }
    palette
}

#[cfg(test)]
mod tests;
