//! A comparison is entirely local until the visitor chooses Apply.
//! The final choice joins the existing style transaction, including Undo.
use super::{LookColor, Profile, profiles, widget};
use crate::desktop_theme::Family;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picture {
    Current,
    Paired,
    Bundled(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trial {
    pub family: Family,
    pub picture: Picture,
    pub color: LookColor,
    pub tint: u8,
    pub reset_cards: bool,
    pub shape_bars: bool,
}

impl Trial {
    pub fn new(family: Family, tint: u8) -> Self {
        Self {
            family,
            picture: Picture::Paired,
            color: LookColor::Wallpaper,
            tint,
            reset_cards: false,
            shape_bars: false,
        }
    }

    pub fn photo(self) -> Option<&'static str> {
        match self.picture {
            Picture::Current => None,
            Picture::Paired => self.family.picture(),
            Picture::Bundled(id) => Some(id),
        }
    }

    pub(super) fn stage(self, profile: &mut Profile) {
        self.color.set(profile);
        profile.wallpaper = self.photo().map(profiles::themes::picture);
        let style = profile
            .widget_style
            .get_or_insert_with(|| serde_json::json!({}));
        if self.reset_cards {
            profiles::themes::CardEdits::reset(style, self.family);
        }
        let _ = widget::put(
            style,
            "/appearance/widget_tint",
            Some(self.tint.min(100).into()),
        );
    }
}
