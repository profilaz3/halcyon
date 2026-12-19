//! Render-only keyframes. Capture the paint a card needs, never its
//! preferences, providers or text. A frame is visible only while building
//! the desktop tree. Config writes, Settings and layout math see the target.
use super::{CARD, CardFinish};
use crate::config::{Config, Palette};
use crate::drawer::Widget;
use crate::rain::{Glass, GlassMode};
use cosmic::iced::Color;
use std::cell::RefCell;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Optics {
    pub glass: Option<Glass>,
    pub bend: u8,
    // Smoked, polished, crystal and prism contributions. Frost is continuous.
    pub weights: [f32; 4],
    pub adaptive: [f32; 4],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Look {
    pub card: Palette,
    pub wallpaper: Palette,
    pub surface: Palette,
    pub accent: [u8; 3],
    pub radius: f32,
    shared: Optics,
    optics: [Optics; Widget::ALL.len()],
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn byte(a: u8, b: u8, t: f32) -> u8 {
    mix(a as f32, b as f32, t).round() as u8
}

fn rgb(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    std::array::from_fn(|i| byte(a[i], b[i], t))
}

fn color(a: Color, b: Color, t: f32) -> Color {
    Color::from_rgba(
        mix(a.r, b.r, t),
        mix(a.g, b.g, t),
        mix(a.b, b.b, t),
        mix(a.a, b.a, t),
    )
}

fn palette(a: Palette, b: Palette, t: f32) -> Palette {
    if a == b {
        return b;
    }
    let background = color(a.background, b.background, t);
    let ink = |old, new| {
        let value = color(old, new, t);
        // Light and dark ink would otherwise disappear into one another
        // halfway through a change of polarity.
        if background.a > 0. && super::ratio(value, background) < 4.5 {
            super::readable_ink(value, background)
        } else {
            value
        }
    };
    Palette {
        background,
        foreground: ink(a.foreground, b.foreground),
        accent: ink(a.accent, b.accent),
        muted: ink(a.muted, b.muted),
    }
}

impl Optics {
    fn read(config: &Config, widget: Option<Widget>) -> Self {
        let p = &config.rain;
        let _card = widget.map(super::for_card);
        let glass = super::selected_glass(config);
        let bend = widget
            .filter(|w| p.finishes.individual(*w).is_none())
            .and_then(|w| p.finishes.linked(w))
            .map_or(p.refraction, |f| f.refraction);
        let weights = match glass.map(|g| g.mode) {
            Some(GlassMode::Smoked) => [1., 0., 0., 0.],
            Some(GlassMode::Polished) => [0., 1., 0., 0.],
            Some(GlassMode::Crystal) => [0., 0., 1., 0.],
            Some(GlassMode::Prism) => [0., 0., 0., 1.],
            _ => [0.; 4],
        };
        Self {
            glass,
            bend,
            weights,
            adaptive: glass.map_or([0.; 4], |g| g.mode.adaptive()),
        }
    }

    fn between(self, end: Self, a: &Look, b: &Look, t: f32) -> Self {
        let weights = std::array::from_fn(|i| mix(self.weights[i], end.weights[i], t));
        let bend = byte(self.bend, end.bend, t);
        let neutral = |look: &Look| Glass {
            opacity: (look.card.background.a * 100.).round() as u8,
            tint: 0,
            ..Glass::default()
        };
        let glass = self.glass.or(end.glass).map(|_| {
            let old = self.glass.unwrap_or_else(|| neutral(a));
            let new = end.glass.unwrap_or_else(|| neutral(b));
            Glass {
                mode: new.mode,
                opacity: byte(old.opacity, new.opacity, t),
                radius: Some(byte(
                    old.radius.unwrap_or(a.radius as u8),
                    new.radius.unwrap_or(b.radius as u8),
                    t,
                )),
                blur: byte(old.blur, new.blur, t),
                frost: byte(old.frost, new.frost, t),
                tint: byte(old.tint, new.tint, t),
                color: Some(rgb(
                    old.color.unwrap_or(a.accent),
                    new.color.unwrap_or(b.accent),
                    t,
                )),
            }
        });
        Self {
            glass,
            bend,
            weights,
            adaptive: std::array::from_fn(|i| mix(self.adaptive[i], end.adaptive[i], t)),
        }
    }
}

impl Look {
    pub fn read(config: &Config) -> Self {
        let shared = Optics::read(config, None);
        let mut optics = [shared; Widget::ALL.len()];
        for w in Widget::ALL {
            optics[w as usize] = Optics::read(config, Some(w));
        }
        let _plain = super::for_glass_preview(None);
        Self {
            card: config.palette(),
            wallpaper: config.wallpaper_palette(),
            surface: config.surface_palette(),
            accent: config.widget_theme_accent(),
            radius: super::corner_radius(config),
            shared,
            optics,
        }
    }

    pub fn for_widget(&self, widget: Widget) -> Optics {
        self.optics[widget as usize]
    }

    pub fn between(&self, end: &Self, t: f32) -> Self {
        if t <= 0. {
            return *self;
        }
        if t >= 1. {
            return *end;
        }
        Self {
            card: palette(self.card, end.card, t),
            wallpaper: palette(self.wallpaper, end.wallpaper, t),
            surface: palette(self.surface, end.surface, t),
            accent: rgb(self.accent, end.accent, t),
            radius: mix(self.radius, end.radius, t),
            shared: self.shared.between(end.shared, self, end, t),
            optics: std::array::from_fn(|i| self.optics[i].between(end.optics[i], self, end, t)),
        }
    }
}

thread_local! {
    static PAINT: RefCell<Option<Look>> = const { RefCell::new(None) };
}

pub(crate) struct Scope(Option<Look>);
impl Drop for Scope {
    fn drop(&mut self) {
        PAINT.replace(self.0);
    }
}

pub(crate) fn enter(look: &Look) -> Scope {
    Scope(PAINT.replace(Some(*look)))
}

pub(crate) fn current<T>(value: impl FnOnce(&Look) -> T) -> Option<T> {
    PAINT.with_borrow(|look| look.as_ref().map(value))
}

pub(super) fn glass() -> Option<Option<Glass>> {
    current(|look| match CARD.get() {
        Some(CardFinish::Preview(glass)) => glass,
        Some(CardFinish::Widget(w)) => look.for_widget(w).glass,
        None => look.shared.glass,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_polarity_never_blends_the_ink_into_the_surface() {
        let mut c = Config::default();
        c.appearance.family = Some(crate::desktop_theme::Family::Paper);
        let paper = Look::read(&c);
        c.appearance.family = Some(crate::desktop_theme::Family::Midnight);
        let dark = Look::read(&c);
        assert_ne!(paper.card, dark.card);
        for n in 1..40 {
            let frame = paper.between(&dark, n as f32 / 40.);
            let _scope = enter(&frame);
            assert_eq!(c.surface_palette(), frame.surface);
            assert_eq!(c.wallpaper_palette(), frame.wallpaper);
            for p in [c.palette(), c.surface_palette()] {
                for color in [p.foreground, p.accent, p.muted] {
                    assert!(
                        super::super::ratio(color, p.background) >= 4.5,
                        "{p:?} at {n}"
                    );
                }
            }
        }
        assert_eq!(c.palette(), dark.card);
        assert_eq!(c.surface_palette(), dark.surface);
        assert_eq!(paper.between(&dark, 0.), paper);
        assert_eq!(paper.between(&dark, 1.), dark);
    }
}
