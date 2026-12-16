//! Pop's 1.12 stock panel uses optional overrides. The bundled Islands host
//! and older stock panels read the original numeric fields. Only a deliberate
//! edit synchronizes both formats. Never migrate settings while loading.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dimension {
    Corners,
    Padding,
}

impl Dimension {
    pub fn name(self) -> &'static str {
        match self {
            Self::Corners => "border_radius",
            Self::Padding => "padding",
        }
    }

    fn override_key(self) -> &'static str {
        match self {
            Self::Corners => "border_radius_override",
            Self::Padding => "padding_override",
        }
    }

    pub(super) fn of(name: &str) -> Option<Self> {
        match name {
            "border_radius" => Some(Self::Corners),
            "padding" => Some(Self::Padding),
            _ => None,
        }
    }

    // As in cosmic-panel 5e11c96, panel_space.rs. Follow a theme or a
    // geometry change in the draft without turning it into a fixed number.
    fn inherited(self, draft: &PanelDraft) -> u32 {
        let radii = cosmic::theme::active().cosmic().corner_radii;
        match self {
            Self::Corners if draft.floating().known() == Some(&true) => radii.radius_xl[0] as u32,
            Self::Corners if draft.extend().known() == Some(&false) => {
                (radii.radius_xl[0] as u32).min(12)
            }
            Self::Padding if draft.kind == PanelKind::Dock => {
                use cosmic::cosmic_theme::Roundness;
                match Roundness::from(radii) {
                    Roundness::Round | Roundness::SlightlyRound => 4,
                    Roundness::Square => 0,
                }
            }
            _ => 0,
        }
    }
}

impl PanelDraft {
    fn has_override(&self, dim: Dimension) -> bool {
        // The installed defaults are the schema signal. A leftover user file
        // alone must not convert an older system into an override-based one.
        self.base
            .entry(&key(self.kind, dim.override_key()))
            .is_some_and(|v| v.system.is_some())
    }

    pub(crate) fn from_store_snapshot(
        store: &DesktopStore,
        kind: PanelKind,
        base: Snapshot,
    ) -> Self {
        let mut bar = Self::from_snapshot(kind, base);
        if bar.has_override(Dimension::Corners) || bar.has_override(Dimension::Padding) {
            bar.companion = super::super::islands::Client::geometry_hint(store);
        }
        bar
    }

    /// Before the compositor publishes its work area the chosen panel host
    /// may still change. A theme-following stock panel can have no padding
    /// while Islands reads the numeric padding. Budget for either host
    /// without changing the real bar preview or its saved settings.
    pub(crate) fn estimated_reservation(&self, output: &str) -> Option<(Anchor, u32)> {
        let (edge, thickness) = self.reserves(output)?;
        if self.follows_theme(Dimension::Padding) != Some(true) {
            return Some((edge, thickness));
        }
        let extra = match (self.get::<u32>("padding"), self.padding()) {
            (Setting::Known(legacy), Setting::Known(stock)) => {
                legacy.min(MAX_PADDING).saturating_sub(stock) * 2
            }
            _ => 0,
        };
        Some((edge, thickness.saturating_add(extra)))
    }

    /// The space already charged to the desktop on this bar's own output.
    /// A cover changes its shape, never its screen assignment.
    pub(crate) fn reserved_thickness(&self) -> u32 {
        let target = self.output();
        let output = match target.known() {
            Some(Output::Name(name)) => name.as_str(),
            _ => "",
        };
        self.reserves(output).map_or(0, |(_, px)| px)
    }

    /// The outer Option identifies a system that can follow the theme.
    pub fn follows_theme(&self, dim: Dimension) -> Option<bool> {
        if self.companion || !self.has_override(dim) {
            return None;
        }
        self.get::<Option<u32>>(dim.override_key())
            .known()
            .map(Option::is_none)
    }

    pub fn follow_theme(&mut self, dim: Dimension) {
        if self.follows_theme(dim).is_some() {
            self.edits.remove(dim.name());
            self.set(dim.override_key(), &None::<u32>);
        }
    }

    /// Unknown values on either side are retained, also during profile import.
    pub(super) fn dimension(&self, dim: Dimension) -> Setting<u32> {
        let previous = self.get::<u32>(dim.name());
        if !self.has_override(dim) || previous.known().is_none() {
            return previous;
        }
        match self.get::<Option<u32>>(dim.override_key()) {
            Setting::Unsupported(raw) => Setting::Unsupported(raw),
            Setting::Known(_) if self.companion => previous,
            Setting::Known(value) => Setting::Known(value.unwrap_or_else(|| dim.inherited(self))),
        }
    }

    pub(super) fn set_dimension(&mut self, dim: Dimension, value: u32) -> bool {
        if self.has_override(dim) {
            if self.dimension(dim).known().is_none() {
                return false;
            }
            self.set(dim.override_key(), &Some(value));
        }
        self.set(dim.name(), &value);
        true
    }

    /// Carry the latest host observation through a live refresh. A saved
    /// draft never gets to decide which implementation is running.
    pub(crate) fn refresh_from(&mut self, other: Self) {
        self.companion = other.companion;
        self.refresh(other.into_snapshot());
    }
}
