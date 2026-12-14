//! Color matching uses the draft on screen. Applying a saved look on
//! another computer should never create a missing bar or move its applets.
use super::ProfilesEditor;
use crate::desktop::panels::{Background, PanelKind};
use crate::desktop::profiles::PanelLook;
use cosmic::iced::Color;

#[derive(Clone, Copy)]
struct Paint {
    rgb: [f32; 3],
    opacity: f32,
}

impl Paint {
    fn new(config: &crate::config::Config, kind: PanelKind) -> Self {
        let palette = config.palette();
        let base = palette.background;
        let glass = config.rain.active_glass();
        let tint = glass
            .and_then(|g| g.color)
            .map(|[r, g, b]| Color::from_rgb8(r, g, b))
            .unwrap_or(palette.accent);
        // Keep the color quiet behind applet text, even with a saturated
        // glass swatch. Unlike a widget, a bar can sit above a bright window.
        let weight = glass.map_or(0.10, |g| 0.10 + f32::from(g.tint) * 0.0015);
        let blend = |channel: f32, target: f32| channel + weight * (target - channel);
        let rgb = [
            blend(base.r, tint.r),
            blend(base.g, tint.g),
            blend(base.b, tint.b),
        ];
        let opacity = if config.appearance.contrast_assist || base.a >= 1. {
            1.
        } else {
            let floor = if kind == PanelKind::Dock { 0.65 } else { 0.72 };
            floor + (1. - floor) * base.a.clamp(0., 1.)
        };
        Self { rgb, opacity }
    }

    fn matches(self, bar: &PanelLook) -> bool {
        bar.background == Some(Background::Color(self.rgb)) && bar.opacity == Some(self.opacity)
    }

    fn apply(self, bar: &mut Option<PanelLook>) {
        let bar = bar.get_or_insert_with(PanelLook::default);
        bar.background = Some(Background::Color(self.rgb));
        bar.opacity = Some(self.opacity);
    }
}

impl ProfilesEditor {
    /// Read the existing preview. No desktop reads or plans on a redraw.
    fn studio_paint(&self, kind: PanelKind) -> Option<Paint> {
        let preview = self.preview()?;
        preview
            .bars
            .iter()
            .find(|bar| bar.kind() == kind && bar.listed())?;
        Some(Paint::new(preview.config.as_ref()?, kind))
    }

    /// Caption and whether there is anything left to change.
    pub fn studio_bar_action(&self) -> Option<(&'static str, bool)> {
        let draft = &self.studio.as_ref()?.profile;
        let dock = self.studio_paint(PanelKind::Dock);
        let panel = self.studio_paint(PanelKind::Panel);
        let title = match (dock.is_some(), panel.is_some()) {
            (true, true) => "Match bars to widgets",
            (true, false) => "Match dock to widgets",
            (false, true) => "Match panel to widgets",
            _ => return None,
        };
        let changed = |paint: Option<Paint>, bar: &Option<PanelLook>| {
            paint.is_some_and(|paint| !bar.as_ref().is_some_and(|bar| paint.matches(bar)))
        };
        let can_match = changed(dock, &draft.dock) || changed(panel, &draft.panel);
        Some((
            if can_match {
                title
            } else {
                "Bar colors matched"
            },
            can_match,
        ))
    }

    pub(super) fn studio_match_bars(&mut self) {
        let Some(draft) = self.studio.as_ref() else {
            return;
        };
        let mut profile = draft.profile.clone();
        if let Some(paint) = self.studio_paint(PanelKind::Dock) {
            paint.apply(&mut profile.dock);
        }
        if let Some(paint) = self.studio_paint(PanelKind::Panel) {
            paint.apply(&mut profile.panel);
        }
        self.studio_commit(profile);
    }

    fn studio_islands(&self) -> Option<dock_islands_core::Settings> {
        if !self.islands {
            return None;
        }
        let bar = self
            .preview()?
            .bars
            .iter()
            .find(|bar| bar.kind() == PanelKind::Panel && bar.listed())?;
        if !bar.anchor().known()?.horizontal() {
            return None;
        }
        bar.islands().known().cloned()
    }

    pub fn studio_panel_grouped(&self) -> Option<bool> {
        Some(self.studio_islands()?.enabled)
    }

    pub(super) fn studio_group_panel(&mut self, on: bool) {
        let Some(mut islands) = self.studio_islands() else {
            return;
        };
        if islands.enabled == on {
            return;
        }
        let Some(draft) = self.studio.as_ref() else {
            return;
        };
        let mut profile = draft.profile.clone();
        let panel = profile.panel.get_or_insert_with(PanelLook::default);
        islands.enabled = on;
        // The planner carries the destination's local connector overrides.
        // An explicit arrangement in the draft still takes precedence.
        islands.outputs.clear();
        islands.default_layout = panel
            .islands
            .as_ref()
            .map(|s| s.default_layout.clone())
            .unwrap_or_default();
        panel.islands = Some(islands);
        profile.version = profile.version.max(profile.written_version());
        self.studio_commit(profile);
    }
}
