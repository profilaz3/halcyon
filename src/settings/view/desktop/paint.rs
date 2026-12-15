//! The same native tint and opacity as the Islands host. Bar geometry comes
//! from the COSMIC draft. A stock host only renders the native background.
use super::*;
use crate::materials::{Finish, Target};

#[derive(Clone, Copy)]
pub(in crate::settings::view) struct Bars {
    pub installed: bool,
    activity: crate::activity_island::preferences::IslandStyle,
    colors: crate::settings::desktop::BarColors,
    materials: crate::materials::Materials,
    family: Option<crate::desktop_theme::Family>,
    accent: Color,
}

#[derive(Clone, Copy)]
pub(in crate::settings::view) struct Paint {
    pub activity: crate::activity_island::preferences::IslandStyle,
    pub color: Color,
    pub finish: Option<Finish>,
}

impl Bars {
    /// Planned themes can change the accent. A live desktop uses the
    /// system accent even if the widgets have their own color.
    pub fn new(config: &Config, installed: bool) -> Self {
        Self {
            installed,
            activity: config.activity_island.style,
            colors: Default::default(),
            materials: config.materials,
            family: config.appearance.family,
            accent: config.palette().accent,
        }
    }

    pub fn current(
        config: &Config,
        installed: bool,
        colors: crate::settings::desktop::BarColors,
    ) -> Self {
        Self {
            colors,
            accent: cosmic::theme::active().cosmic().accent.base.into(),
            ..Self::new(config, installed)
        }
    }

    pub fn draft(self, draft: &PanelDraft) -> Paint {
        let background = draft.background();
        let base = background
            .known()
            .and_then(|bg| self.colors.resolve(bg))
            .map(|[r, g, b]| Color::from_rgb(r, g, b))
            .unwrap_or_else(|| base_color(background.known()));
        self.surface(
            draft.kind(),
            base,
            draft.opacity().known().copied().unwrap_or(1.),
        )
    }

    pub fn surface(self, kind: PanelKind, base: Color, opacity: f32) -> Paint {
        let target = match kind {
            PanelKind::Dock => Target::Dock,
            PanelKind::Panel => Target::Panel,
        };
        let finish = self
            .materials
            .effective(target)
            .filter(|_| self.installed)
            .map(|f| crate::desktop::materials::bar_record(f, self.family).finish);
        let color = match finish {
            None => Color { a: opacity, ..base },
            Some(f) => {
                let accent = self.accent;
                let [r, g, b, a] =
                    f.color([base.r, base.g, base.b, 1.], [accent.r, accent.g, accent.b]);
                Color::from_rgba(r, g, b, a * opacity)
            }
        };
        Paint {
            color,
            finish,
            activity: self.activity,
        }
    }
}

impl Paint {
    pub fn background(self, alpha: f32) -> Background {
        crate::materials::background(
            Color {
                a: (self.color.a * alpha).clamp(0., 1.),
                ..self.color
            },
            self.finish,
        )
    }
}

pub(super) fn base_color(background: Option<&PanelBackground>) -> Color {
    match background {
        Some(PanelBackground::Light) => Color::from_rgb(0.90, 0.90, 0.92),
        Some(PanelBackground::Color([r, g, b])) => Color::from_rgb(*r, *g, *b),
        Some(PanelBackground::Dark) => Color::from_rgb(0.06, 0.06, 0.08),
        _ => cosmic::theme::active()
            .current_container()
            .component
            .base
            .into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::materials::Kind;

    #[test]
    fn bar_sample_respects_the_host_override_floor_and_native_opacity() {
        let mut config = Config::default();
        let clear = Finish {
            opacity: Some(13),
            ..Finish::new(Kind::Clear)
        };
        config.materials.shared = Some(clear);
        config.materials.panel = Some(Finish::new(Kind::Smoked));
        let base = Color::from_rgb8(24, 34, 58);
        let stock = Bars::new(&config, false).surface(PanelKind::Dock, base, 0.72);
        assert_eq!(stock.finish, None);
        assert_eq!(stock.color, Color { a: 0.72, ..base });
        let bars = Bars::new(&config, true);
        let dock = bars.surface(PanelKind::Dock, base, 0.72);
        let panel = bars.surface(PanelKind::Panel, base, 0.87);
        assert_ne!(dock.color.g, base.g);
        assert_eq!(dock.finish.unwrap().opacity(), 45);
        assert!((dock.color.a - 0.72 * 0.45).abs() < 0.001);
        assert!((panel.color.a - 0.87 * 0.94).abs() < 0.001);
        assert!(matches!(panel.background(1.), Background::Gradient(_)));
        assert_eq!(config.materials.shared.unwrap().opacity(), 13);
    }
}
