//! How Halcyon's own windows look. Pages, words and order are the same in
//! every style; only color, corners and movement differ (ADR 0048).
use crate::config::{Config, WindowStyle};
use cosmic::cosmic_theme::palette::{Clamp, IntoColor, Oklch, Srgb, Srgba, WithAlpha};
use cosmic::cosmic_theme::{CornerRadii, CosmicPalette, Theme as CosmicTheme, ThemeBuilder};
use cosmic::iced::Color;
use std::sync::Arc;

/// Lightness of the window background; its color is the accent's, faintly.
const DARK: f32 = 0.225;
const LIGHT: f32 = 0.972;
const TINT: f32 = 0.11;

pub(super) const CORNERS: CornerRadii = CornerRadii {
    radius_0: [0.; 4],
    radius_xs: [6.; 4],
    // libcosmic rounds the window itself 4 px further than this.
    radius_s: [14.; 4],
    radius_m: [16.; 4],
    radius_l: [24.; 4],
    radius_xl: [160.; 4],
};

/// The theme Halcyon's windows open with.
pub(super) fn current(config: &Config) -> cosmic::Theme {
    let system = cosmic::theme::system_preference();
    match config.window_style {
        WindowStyle::Cosmic => system,
        WindowStyle::Softer => softer(system.cosmic()),
    }
}

/// COSMIC's own light or dark theme with rounder corners and its accent mixed
/// into the background. libcosmic only follows COSMIC by itself for a system
/// theme, so this one is rebuilt from `system_theme_update`. High contrast
/// keeps COSMIC's exact colors and corners.
pub(super) fn softer(system: &CosmicTheme) -> cosmic::Theme {
    if system.is_high_contrast {
        return cosmic::Theme::custom(Arc::new(system.clone()));
    }
    let accent = system.accent.base.color;
    let palette = system.palette.clone();
    let theme = ThemeBuilder {
        palette: if system.is_dark {
            CosmicPalette::Dark(palette)
        } else {
            CosmicPalette::Light(palette)
        },
        spacing: system.spacing,
        corner_radii: CORNERS,
        neutral_tint: Some(accent),
        bg_color: Some(tinted(accent, if system.is_dark { DARK } else { LIGHT })),
        accent: Some(accent),
        success: Some(system.success.base.color),
        warning: Some(system.warning.base.color),
        destructive: Some(system.destructive.base.color),
        gaps: system.gaps,
        active_hint: system.active_hint,
        window_hint: system.window_hint,
        // These also decide how bright text is.
        frosted: system.frosted,
        frosted_windows: system.frosted_windows,
        frosted_system_interface: system.frosted_system_interface,
        frosted_panel: system.frosted_panel,
        frosted_applets: system.frosted_applets,
        alpha_map: system.alpha_map,
        ..ThemeBuilder::default()
    }
    .build();
    cosmic::Theme::custom(Arc::new(theme))
}

fn tinted(accent: Srgb, lightness: f32) -> Srgba {
    let accent: Oklch = accent.into_color();
    let color: Srgb = Oklch::new(lightness, accent.chroma * TINT, accent.hue).into_color();
    color.clamp().with_alpha(1.)
}

/// Whether a window is drawn in Softer. High contrast never is.
pub(super) fn is_softer(theme: &cosmic::Theme) -> bool {
    matches!(theme.theme_type, cosmic::theme::ThemeType::Custom(_))
        && !theme.theme_type.is_high_contrast()
}

/// Cards on a light Softer window are white. COSMIC would darken them.
pub(super) fn card(theme: &cosmic::Theme) -> Color {
    let base: Color = theme.current_container().component.base.into();
    if is_softer(theme) && !theme.theme_type.is_dark() {
        Color {
            a: 0.85,
            ..Color::WHITE
        }
    } else {
        base
    }
}
