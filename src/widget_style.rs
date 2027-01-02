//! Shared card geometry and readable ink. Contrast assistance is opt-in and
//! uses a worst-case wallpaper range, so it needs no sampling or background work.
use crate::config::Palette;
use cosmic::iced::{Color, Font};
pub mod clock_fonts;
pub mod resolver;
pub(crate) mod transition;

pub const PADDING: u16 = 18;
pub const TITLE: f32 = 16.;
pub const SECONDARY: f32 = 12.;
pub const META: f32 = 10.;
/// Font families chosen in Settings › Widget style, over the theme's.
#[derive(Clone, Copy, Default)]
struct Families {
    body: Option<&'static str>,
    clock: Option<&'static str>,
    weight: Option<cosmic::iced::font::Weight>,
    italic: Option<bool>,
}
thread_local! {
    static SHADOW: std::cell::Cell<Option<crate::desktop_theme::Shadow>> = const { std::cell::Cell::new(None) };
    static ASSIST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static HIGHLIGHT: std::cell::Cell<Option<u16>> = const { std::cell::Cell::new(None) };
    static GLASS: std::cell::Cell<Option<crate::rain::Glass>> = const { std::cell::Cell::new(None) };
    static MOTION: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static MATERIAL: std::cell::Cell<Option<crate::materials::Finish>> = const { std::cell::Cell::new(None) };
    static CONTEXT: std::cell::Cell<Option<crate::desktop_theme::Roles>> = const { std::cell::Cell::new(None) };
    static FAMILIES: std::cell::Cell<Families> = const { std::cell::Cell::new(Families { body: None, clock: None, weight: None, italic: None }) };
}
/// A lexical rendering/measurement context. The guard restores the prior
/// context, so a widget preview cannot recolor or change Settings typography.
pub struct Scope(
    Option<crate::desktop_theme::Roles>,
    Families,
    Option<crate::materials::Finish>,
    bool,
    bool,
    Option<crate::rain::Glass>,
    Option<u16>,
    Option<crate::desktop_theme::Shadow>,
);
/// An immutable rendering context captured with a component's inputs. Restoring
/// it while constructing the native tree cannot pick up another preview's style.
#[derive(Clone, Copy)]
pub struct Context {
    roles: Option<crate::desktop_theme::Roles>,
    families: Families,
    material: Option<crate::materials::Finish>,
    motion: bool,
    assist: bool,
    glass: Option<crate::rain::Glass>,
    highlight: Option<u16>,
    shadow: Option<crate::desktop_theme::Shadow>,
}
impl Context {
    pub fn capture() -> Self {
        Self {
            roles: CONTEXT.get(),
            families: FAMILIES.get(),
            material: MATERIAL.get(),
            motion: MOTION.get(),
            assist: ASSIST.get(),
            glass: GLASS.get(),
            highlight: HIGHLIGHT.get(),
            shadow: SHADOW.get(),
        }
    }
    pub fn enter(self) -> Scope {
        Scope(
            CONTEXT.replace(self.roles),
            FAMILIES.replace(self.families),
            MATERIAL.replace(self.material),
            MOTION.replace(self.motion),
            ASSIST.replace(self.assist),
            GLASS.replace(self.glass),
            HIGHLIGHT.replace(self.highlight),
            SHADOW.replace(self.shadow),
        )
    }
}
impl Drop for Scope {
    fn drop(&mut self) {
        CONTEXT.set(self.0);
        FAMILIES.set(self.1);
        MATERIAL.set(self.2);
        MOTION.set(self.3);
        ASSIST.set(self.4);
        GLASS.set(self.5);
        HIGHLIGHT.set(self.6);
        SHADOW.set(self.7);
    }
}
#[derive(Clone, Copy)]
enum CardFinish {
    Widget(crate::drawer::Widget),
    Preview(Option<crate::rain::Glass>),
}
thread_local! {
    static CARD: std::cell::Cell<Option<CardFinish>> = const { std::cell::Cell::new(None) };
}
pub struct CardScope(Option<CardFinish>);
impl Drop for CardScope {
    fn drop(&mut self) {
        CARD.set(self.0);
    }
}
pub fn for_card(widget: crate::drawer::Widget) -> CardScope {
    let current = CARD.get();
    if !matches!(current, Some(CardFinish::Preview(_))) {
        CARD.set(Some(CardFinish::Widget(widget)));
    }
    CardScope(current)
}
/// Apply unsaved optics even when the sample card reads its own desktop configuration.
pub fn for_glass_preview(glass: Option<crate::rain::Glass>) -> CardScope {
    CardScope(CARD.replace(Some(CardFinish::Preview(glass))))
}
pub fn selected_glass(config: &crate::config::Config) -> Option<crate::rain::Glass> {
    if config.borderless_widgets() {
        return None;
    }
    if let Some(glass) = transition::glass() {
        return glass;
    }
    let widget = match CARD.get() {
        Some(CardFinish::Preview(glass)) => return glass,
        Some(CardFinish::Widget(widget)) => Some(widget),
        None => None,
    };
    let p = &config.rain;
    if let Some(glass) = widget.and_then(|w| p.finishes.individual(w)) {
        return Some(glass);
    }
    if !p.enabled || p.effect != crate::rain::Effect::Lens {
        return None;
    }
    widget
        .and_then(|w| p.finishes.linked(w))
        .map_or(p.glass, |f| f.glass)
}
pub fn scope(config: &crate::config::Config) -> Scope {
    let clock = config.moment_clock();
    let families = Families {
        body: config.widget_font.as_deref().map(intern),
        clock: config.clock_font.as_deref().map(intern),
        weight: clock.weight.map(resolver::ClockWeight::native),
        italic: clock.italic,
    };
    Scope(
        CONTEXT.replace(config.theme_roles()),
        FAMILIES.replace(families),
        MATERIAL.replace(config.materials.widgets()),
        MOTION.replace(config.material_motion),
        ASSIST.replace(config.appearance.contrast_assist),
        GLASS.replace(selected_glass(config)),
        HIGHLIGHT.replace(
            config
                .pointer_highlight()
                .then_some(config.appearance.corner_radius),
        ),
        SHADOW.replace(config.appearance.widget_shadow),
    )
}
/// One widget's own families over the widget fonts; None keeps the current.
pub struct Fonts(Families);
impl Drop for Fonts {
    fn drop(&mut self) {
        FAMILIES.set(self.0);
    }
}
pub fn fonts(body: Option<&str>, clock: Option<&str>) -> Fonts {
    let current = FAMILIES.get();
    Fonts(
        FAMILIES.replace(Families {
            body: body.map(intern).or(current.body),
            clock: clock
                .map(intern)
                .or(if body.is_some() { None } else { current.clock }),
            weight: current.weight,
            italic: current.italic,
        }),
    )
}
/// The style's border width and the shadow around a card drawn with
/// palette `p` (no shadow without a background).
pub fn edge(p: Palette) -> (f32, cosmic::iced::Shadow) {
    use crate::desktop_theme::Shadow;
    if GLASS.get().is_some() && !ASSIST.get() {
        return (0., Default::default());
    }
    // A filled shadow behind transparent glass makes it unexpectedly opaque.
    if CONTEXT.get().is_some_and(|r| r.dark_glass.is_some()) {
        return (1., cosmic::iced::Shadow::default());
    }
    if MATERIAL.get().is_some() && SHADOW.get().is_none() && p.background.a > 0. {
        return (
            1.,
            cosmic::iced::Shadow {
                color: Color::from_rgba(0., 0., 0., 0.22),
                offset: cosmic::iced::Vector::new(0., 3.),
                blur_radius: 9.,
            },
        );
    }
    let (width, kind) = CONTEXT
        .get()
        .map_or((1., Shadow::None), |r| (r.border_width, r.shadow));
    let kind = if p.background.a == 0. {
        Shadow::None
    } else {
        SHADOW.get().unwrap_or(kind)
    };
    let shadow = match kind {
        Shadow::None => cosmic::iced::Shadow::default(),
        Shadow::Soft => cosmic::iced::Shadow {
            color: Color::from_rgba(0., 0., 0., 0.38),
            offset: cosmic::iced::Vector::new(0., 4.),
            blur_radius: 10.,
        },
        Shadow::Hard => cosmic::iced::Shadow {
            color: Color {
                a: 1.,
                ..p.foreground
            },
            offset: cosmic::iced::Vector::new(3., 3.),
            blur_radius: 0.,
        },
        Shadow::Glow => cosmic::iced::Shadow {
            color: Color { a: 0.6, ..p.accent },
            offset: cosmic::iced::Vector::new(0., 0.),
            blur_radius: 10.,
        },
    };
    (width, shadow)
}
/// A rounded rectangle as plain rectangles, for a compositor blur region:
/// the same coalesced logical-pixel mask used by native Islands.
pub fn rounded_rects(
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    radius: f32,
) -> Vec<cosmic::iced::Rectangle> {
    dock_islands_core::rounded_region(
        x.ceil() as i32,
        y.ceil() as i32,
        width.floor() as i32,
        height.floor() as i32,
        radius as f64,
    )
    .into_iter()
    .map(|[x, y, w, h]| cosmic::iced::Rectangle {
        x: x as f32,
        y: y as f32,
        width: w as f32,
        height: h as f32,
    })
    .collect()
}
/// Room every widget surface keeps around its card for the style's shadow.
pub fn shadow_margin(config: &crate::config::Config) -> f32 {
    if config.borderless_widgets()
        || (selected_glass(config).is_some() && !config.appearance.contrast_assist)
        || config.theme_roles().is_some_and(|r| r.dark_glass.is_some())
    {
        return 0.;
    }
    if let Some(choice) = config.appearance.widget_shadow {
        choice.margin()
    } else if config.materials.widgets().is_some() {
        12.
    } else {
        config.theme_roles().map_or(0., |r| r.shadow.margin())
    }
}
/// Font names live for the program: a few chosen families, kept once each.
pub(crate) fn intern(name: &str) -> &'static str {
    static NAMES: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let mut names = NAMES.lock().unwrap();
    if let Some(known) = names.iter().find(|known| **known == name) {
        return known;
    }
    let leaked: &'static str = Box::leak(name.to_owned().into_boxed_str());
    names.push(leaked);
    leaked
}
fn with_family(font: Font, family: Option<&'static str>) -> Font {
    family.map_or(font, |name| Font {
        family: cosmic::iced::font::Family::Name(name),
        ..font
    })
}
fn default_font(weight: cosmic::iced::font::Weight) -> Font {
    // A missing named font can resolve digits to a color emoji face. Choose
    // an installed text family, retaining Fira on desktops that have it.
    crate::desktop_theme::load_installed_fonts();
    crate::desktop_theme::FontSpec {
        names: &["Fira Sans", "Open Sans", "DejaVu Sans"],
        generic: crate::desktop_theme::Generic::Sans,
        weight,
    }
    .font(crate::desktop_theme::font_installed)
}
pub fn font() -> Font {
    let theme = CONTEXT.get().map_or_else(
        || default_font(cosmic::iced::font::Weight::Normal),
        |r| r.body,
    );
    with_family(theme, FAMILIES.get().body)
}
/// A card's heading uses the same family as its labels unless the style
/// calls for a display face. Measurement and ink stay with the widget.
pub fn label_font(size: f32) -> Font {
    use crate::desktop_theme::Family;
    use cosmic::iced::font::Weight;
    let body = font();
    if size != TITLE || FAMILIES.get().body.is_some() {
        return body;
    }
    match finish().map(|f| f.family) {
        Some(Family::Folio) => CONTEXT.get().map_or(body, |r| r.clock),
        Some(Family::Soda | Family::Signal) => Font {
            weight: Weight::Bold,
            ..body
        },
        _ => Font {
            weight: Weight::Semibold,
            ..body
        },
    }
}
pub fn clock_font() -> Font {
    let theme = CONTEXT.get().map_or_else(
        || default_font(cosmic::iced::font::Weight::Light),
        |r| r.clock,
    );
    // The clock follows the widget font unless it has its own.
    let families = FAMILIES.get();
    let mut font = with_family(theme, families.clock.or(families.body));
    if let Some(weight) = families.weight {
        font.weight = weight;
    }
    if let Some(italic) = families.italic {
        font.style = if italic {
            cosmic::iced::font::Style::Italic
        } else {
            cosmic::iced::font::Style::Normal
        };
    }
    font
}

/// Project current preferences without introducing another applied document.
/// Call inside `scope(config)` to retain grouped-widget font overrides.
pub fn presentation(
    config: &crate::config::Config,
    palette: Palette,
    clock: bool,
) -> resolver::Style {
    resolve(
        config,
        palette,
        clock,
        clock && config.recipes.clock.is_none(),
    )
}
/// A date/time part belongs to its enclosing surface, even when the
/// standalone clock would inherit a filled background from the style.
pub fn clock_part(config: &crate::config::Config, palette: Palette) -> resolver::Style {
    resolve(config, palette, true, false)
}
fn resolve(
    config: &crate::config::Config,
    palette: Palette,
    clock: bool,
    standalone: bool,
) -> resolver::Style {
    use resolver::{ClockFace, ClockSurface, Constraints, Layers, Patch, Surface, Values};
    let effective = config.moment_clock();
    let styled_clock = standalone
        && effective.surface.is_none()
        && !effective.depth
        && config
            .moment_appearance()
            .family
            .is_some_and(|f| f.picture().is_some())
        && !config.transparent_widgets();
    let palette = if styled_clock || (clock && effective.surface == Some(ClockSurface::Panel)) {
        config.palette()
    } else {
        palette
    };
    let surface = if (clock && !styled_clock) || palette.background.a == 0. {
        Surface::None
    } else {
        Surface::Solid(palette.background)
    };
    let base = Values {
        ink: palette.foreground,
        muted: palette.muted,
        accent: palette.accent,
        surface,
        body: font(),
        display: clock_font(),
        radius: GLASS
            .get()
            .and_then(|g| g.radius)
            .map_or(config.appearance.corner_radius, u16::from),
        padding: if clock && !styled_clock { 4 } else { PADDING },
        gap: 8,
        motion: config.material_motion,
        clock_face: ClockFace::Digital,
    };
    let mut layers = Layers::default();
    if config.appearance.family.is_some() {
        layers.setup = Patch {
            ink: Some(base.ink),
            muted: Some(base.muted),
            accent: Some(base.accent),
            body: Some(base.body),
            display: Some(base.display),
            ..Default::default()
        };
    }
    if config.widget_font.is_some() {
        layers.setup.body = Some(base.body);
        layers.setup.display = Some(base.display);
    }
    if config
        .moments
        .selected()
        .is_some_and(|look| look.family.is_some())
    {
        layers.moment = Patch {
            ink: Some(base.ink),
            muted: Some(base.muted),
            accent: Some(base.accent),
            surface: Some(base.surface),
            body: Some(base.body),
            display: Some(base.display),
            ..Default::default()
        };
    }
    if clock {
        layers.instance.clock_face = config.clock.face;
        if config.clock.weight.is_some()
            || config.clock.italic.is_some()
            || config.clock_font.is_some()
        {
            layers.instance.display = Some(base.display);
        }
        if let Some(surface) = config.clock.surface {
            layers.instance.surface = Some(match surface {
                ClockSurface::None => Surface::None,
                ClockSurface::Panel => Surface::Solid(config.palette().background),
            });
            if surface == ClockSurface::Panel {
                layers.instance.padding = Some(16);
            }
        }
    }
    if clock && let Some(look) = config.moments.selected() {
        layers.moment_instance.clock_face = look.clock.face;
        if look.clock.weight.is_some() || look.clock.italic.is_some() {
            layers.moment_instance.display = Some(base.display);
        }
        if let Some(surface) = look.clock.surface {
            layers.moment_instance.surface = Some(match surface {
                ClockSurface::None => Surface::None,
                ClockSurface::Panel => Surface::Solid(config.palette().background),
            });
            layers.moment_instance.padding = Some(if surface == ClockSurface::Panel {
                16
            } else {
                4
            });
        }
    }
    let constraints = Constraints {
        reduce_motion: !config.material_motion,
        readable: (clock && effective.surface.is_some() && config.appearance.contrast_assist)
            .then(|| readable(config.palette())),
    };
    resolver::resolve(
        base,
        layers,
        constraints,
        crate::desktop_theme::font_installed,
    )
}
/// Only the producer of a notice knows that its ink is a warning or
/// an error. Ordinary text and icons must keep their resolved palette,
/// including orange, gold and red accents.
pub fn warning() -> Color {
    warning_ink(Color::from_rgb8(233, 192, 124))
}

pub fn warning_ink(fallback: Color) -> Color {
    CONTEXT.get().map_or(fallback, |roles| roles.warning)
}

pub fn error_ink(fallback: Color) -> Color {
    CONTEXT.get().map_or(fallback, |roles| roles.error)
}

/// A highlight over a see-through card is a translucent ink layer. Mixing it
/// with the card's color as if the card were solid paints a dark box that
/// hides what is behind the card. `blend` gives one solid color.
pub fn tint(ink: Color, surface: Color, amount: f32) -> Color {
    if surface.a < 1. {
        Color {
            a: ink.a * amount,
            ..ink
        }
    } else {
        blend(ink, surface, amount)
    }
}

pub fn on_accent(palette: Palette) -> Color {
    if palette.background.a == 0. {
        crate::desktop_theme::ink(palette.foreground, palette.accent)
    } else {
        Color {
            a: 1.,
            ..palette.background
        }
    }
}

pub(crate) fn luminance(c: Color) -> f32 {
    let linear = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
}
/// `alpha` of `front` over `back`, both taken as solid colors.
pub(crate) fn blend(front: Color, back: Color, alpha: f32) -> Color {
    Color::from_rgb(
        front.r * alpha + back.r * (1. - alpha),
        front.g * alpha + back.g * (1. - alpha),
        front.b * alpha + back.b * (1. - alpha),
    )
}
pub(crate) fn ratio(a: Color, b: Color) -> f32 {
    let a = luminance(a);
    let b = luminance(b);
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
pub(crate) fn readable_ink(ink: Color, background: Color) -> Color {
    let target = if luminance(background) < 0.179 {
        Color::WHITE
    } else {
        Color::BLACK
    };
    (0..=100)
        .map(|n| blend(target, ink, n as f32 / 100.))
        .find(|candidate| ratio(*candidate, background) >= 4.55)
        .unwrap_or(target)
}
pub(crate) fn worst_ratio(ink: Color, background: Color, alpha: f32) -> f32 {
    let dark = blend(background, Color::BLACK, alpha);
    let light = blend(background, Color::WHITE, alpha);
    let l = luminance(ink);
    if (luminance(dark)..=luminance(light)).contains(&l) {
        1.
    } else {
        ratio(ink, dark).min(ratio(ink, light))
    }
}
/// A see-through card stays readable over any picture: it gets just
/// enough fill that its text and accent, in their own colours, pass 4.5:1
/// whether the wallpaper behind is white or black, keeping as much of the
/// see-through look as that allows. Secondary text leans toward black or
/// white at that fill until it passes too. Opaque and transparent cards are
/// left alone. (Readability help, `readable`, also keeps secondary text's
/// own colour.)
pub fn legible(mut p: Palette) -> Palette {
    let fill = p.background.a;
    if fill <= 0. || fill >= 1. {
        return p;
    }
    let start = (fill * 100. - 1e-3).ceil().max(0.) as u32;
    let fill = (start..=100)
        .map(|n| n as f32 / 100.)
        .find(|&alpha| {
            [p.foreground, p.accent]
                .into_iter()
                .all(|ink| worst_ratio(ink, p.background, alpha) >= 4.5)
        })
        .unwrap_or(1.)
        .max(p.background.a);
    p.background.a = fill;
    let target = if luminance(p.foreground) > luminance(p.background) {
        Color::WHITE
    } else {
        Color::BLACK
    };
    p.muted = (0..=100)
        .map(|n| blend(target, p.muted, n as f32 / 100.))
        .find(|candidate| worst_ratio(*candidate, p.background, fill) >= 4.5)
        .unwrap_or(target);
    p
}
pub fn readable(mut p: Palette) -> Palette {
    p.foreground = readable_ink(p.foreground, p.background);
    p.muted = readable_ink(p.muted, p.background);
    p.accent = readable_ink(p.accent, p.background);
    let start = (p.background.a.clamp(0., 1.) * 100.).ceil() as u32;
    p.background.a = (start..=100)
        .map(|n| n as f32 / 100.)
        .find(|&alpha| {
            [p.foreground, p.muted, p.accent]
                .into_iter()
                .all(|ink| worst_ratio(ink, p.background, alpha) >= 4.5)
        })
        .unwrap_or(1.);
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A box inside a clear glass card used to be painted as if the card
    /// were solid: nearly black, with the glass gone behind it.
    #[test]
    fn a_tint_on_a_see_through_card_keeps_the_card_see_through() {
        let ink = Color::from_rgb(0.5, 0.8, 1.);
        let solid = Color::from_rgb(0.02, 0.03, 0.05);
        let mixed = tint(ink, solid, 0.1);
        assert_eq!(mixed.a, 1.);
        assert!((mixed.g - (0.8 * 0.1 + 0.03 * 0.9)).abs() < 1e-5);
        for a in [0., 0.1, 0.58] {
            assert_eq!(tint(ink, Color { a, ..solid }, 0.1), Color { a: 0.1, ..ink });
        }
    }
    #[test]
    fn text_on_the_accent_is_solid_and_readable_on_every_card() {
        for name in Palette::CHOICES.map(|(name, _)| name) {
            for a in [0., 0.1, 0.58, 1.] {
                let mut p = Palette::named(name);
                p.background.a = a;
                let text = on_accent(p);
                assert_eq!(text.a, 1., "{name} at {a}");
                assert!(ratio(text, p.accent) >= 4.5, "{name} at {a}");
            }
        }
    }
    #[test]
    fn explicit_borderless_background_removes_the_veil_and_preserves_style_choices() {
        use crate::desktop_theme::{Family, Shadow, Surface};
        let mut config = crate::config::Config::default();
        config.appearance.family = Some(Family::Air);
        config.appearance.widget_shadow = Some(Shadow::Glow);
        {
            let _scope = scope(&config);
            assert!(paint(config.palette()).is_some());
        }
        config.appearance.surface = Some(Surface::Transparent);
        for family in Family::ALL {
            config.appearance.family = Some(family);
            let _scope = scope(&config);
            assert!(config.borderless_widgets(), "{family:?}");
            assert_eq!(config.palette().background.a, 0.);
            assert!(paint(config.palette()).is_none(), "{family:?}");
            assert_eq!(shadow_margin(&config), 0.);
            assert_eq!(config.appearance.widget_shadow, Some(Shadow::Glow));
        }
        config.appearance.surface = Some(Surface::Panel);
        assert!(!config.borderless_widgets());
        assert!(shadow_margin(&config) > 0.);
    }

    #[test]
    fn assisted_text_is_readable_over_bright_dark_and_colored_wallpapers() {
        for name in Palette::CHOICES.map(|(name, _)| name) {
            let mut p = Palette::named(name);
            p.background.a = 0.7;
            let p = readable(p);
            for wallpaper in [
                Color::BLACK,
                Color::WHITE,
                Color::from_rgb(1., 0., 0.),
                Color::from_rgb(0., 1., 0.),
                Color::from_rgb(0., 0., 1.),
            ] {
                let background = blend(p.background, wallpaper, p.background.a);
                for ink in [p.foreground, p.muted, p.accent] {
                    assert!(ratio(ink, background) >= 4.5, "{name}");
                }
            }
        }
        let light = Palette {
            background: Color::WHITE,
            foreground: Color::from_rgb(0.1, 0.1, 0.1),
            muted: Color::from_rgb(0.6, 0.6, 0.6),
            accent: Color::from_rgb(0.3, 0.8, 0.8),
        };
        let p = readable(light);
        for ink in [p.foreground, p.muted, p.accent] {
            assert!(ratio(ink, p.background) >= 4.5)
        }
    }
    #[test]
    fn decorative_material_scrims_keep_light_and_dark_text_readable() {
        for family in crate::desktop_theme::Family::ALL {
            for kind in crate::materials::Kind::ALL {
                let mut config = crate::config::Config::default();
                config.appearance.family = Some(family);
                config.materials.shared = Some(crate::materials::Finish::new(kind));
                let saved = config.materials;
                let unassisted = config.palette();
                config.appearance.contrast_assist = true;
                let p = config.palette();
                assert_eq!(config.materials, saved);
                if p.background.a == 0. {
                    assert_eq!(unassisted.background.a, 0.);
                    continue;
                }
                for wallpaper in [Color::BLACK, Color::WHITE] {
                    let bg = blend(p.background, wallpaper, p.background.a);
                    for ink in [p.foreground, p.muted, p.accent] {
                        assert!(ratio(ink, bg) >= 4.5, "{family:?}/{kind:?}");
                    }
                }
                let _scope = scope(&config);
                assert!(matches!(
                    background(p.background),
                    cosmic::iced::Background::Color(_)
                ));
            }
        }
    }

    #[test]
    fn assistance_is_optional_and_does_not_replace_the_saved_opacity() {
        let mut config = crate::config::Config::default();
        config.appearance.opacity = 70;
        let original = config.palette();
        assert!(!config.appearance.contrast_assist);
        config.appearance.contrast_assist = true;
        assert!(config.palette().background.a >= original.background.a);
        assert_eq!(config.appearance.opacity, 70);
        config.appearance.contrast_assist = false;
        assert_eq!(config.palette(), original);
    }
}

#[cfg(test)]
mod edge_tests {
    use super::*;
    #[test]
    fn blur_regions_stay_inside_the_rounded_card() {
        let (x, y, w, h, r) = (12., 12., 300., 200., 22.);
        let rects = rounded_rects(x, y, w, h, r);
        for rect in &rects {
            assert!(rect.x >= x && rect.y >= y, "{rect:?}");
            assert!(rect.x + rect.width <= x + w + 0.01 && rect.y + rect.height <= y + h + 0.01);
            // Every corner of every rectangle is inside the rounded shape.
            for (px, py) in [
                (rect.x + 0.5, rect.y + 0.5),
                (rect.x + rect.width - 0.5, rect.y + 0.5),
                (rect.x + 0.5, rect.y + rect.height - 0.5),
                (rect.x + rect.width - 0.5, rect.y + rect.height - 0.5),
            ] {
                let cx = px.clamp(x + r, x + w - r);
                let cy = py.clamp(y + r, y + h - r);
                assert!(
                    (px - cx).hypot(py - cy) <= r + 0.01,
                    "({px},{py}) outside the curve"
                );
            }
        }
        // The middle band covers the full width.
        assert!(
            rects
                .iter()
                .any(|rect| rect.width == w && rect.height == h - 2. * r)
        );
        // Square cards are one rectangle.
        assert_eq!(rounded_rects(0., 0., 100., 50., 0.).len(), 1);
    }
}

#[cfg(test)]
mod font_tests {
    use super::*;
    use cosmic::iced::font::Family;

    #[test]
    fn chosen_fonts_override_the_style_and_the_clock_follows_the_text_font() {
        let mut config = crate::config::Config::default();
        let theme = {
            let _scope = scope(&config);
            (font(), clock_font())
        };
        config.widget_font = Some("Inter".into());
        {
            let _scope = scope(&config);
            assert_eq!(font().family, Family::Name("Inter"));
            assert_eq!(
                clock_font().family,
                Family::Name("Inter"),
                "clock follows text"
            );
            assert_eq!(
                clock_font().weight,
                theme.1.weight,
                "the style's weight stays"
            );
        }
        config.clock_font = Some("Noto Serif".into());
        {
            let _scope = scope(&config);
            assert_eq!(font().family, Family::Name("Inter"));
            assert_eq!(clock_font().family, Family::Name("Noto Serif"));
        }
        // Leaving the scope restores whatever was there before.
        assert_eq!(font(), theme.0);
        config.widget_font = None;
        config.clock_font = None;
        let _scope = scope(&config);
        assert_eq!(font(), theme.0);
        assert_eq!(clock_font(), theme.1);
    }
}

/// Capture while the widget's lexical style scope is active.
pub(crate) fn finish() -> Option<crate::desktop_theme::Finish> {
    if GLASS.get().is_some() || MATERIAL.get().is_some() || ASSIST.get() {
        return None;
    }
    CONTEXT.get()?.finish
}

fn paint(p: Palette) -> Option<crate::materials::wallpaper::Frame> {
    let mut finish = finish()?;
    if p.background.a == 0.
        && (finish.family != crate::desktop_theme::Family::Air
            || CONTEXT.get().is_some_and(|roles| roles.borderless))
    {
        return None;
    }
    finish.radius = radius(finish.radius as u16);
    let widget = match CARD.get() {
        Some(CardFinish::Widget(widget)) => Some(widget),
        _ => None,
    };
    Some(crate::materials::wallpaper::Frame {
        finish,
        palette: p,
        widget,
        shadow: edge(p).1,
    })
}

/// Keep the container's text, icon and interaction semantics. A decorated
/// surface draws its fill under the content in the same native widget tree.
pub fn card_class(p: Palette, radius: f32, outline: f32) -> cosmic::theme::Container<'static> {
    let (width, shadow) = edge(p);
    let decorated = paint(p).is_some();
    let background = background(p.background);
    let color = border(Color {
        a: outline,
        ..p.accent
    });
    cosmic::theme::Container::custom(move |theme| {
        let mut style = cosmic::iced::widget::container::Style {
            text_color: Some(p.foreground),
            icon_color: Some(p.foreground),
            ..Default::default()
        };
        if !decorated || theme.cosmic().is_high_contrast {
            style.background = (p.background.a > 0.).then_some(background);
            style.border = cosmic::iced::Border {
                color: if p.background.a == 0. {
                    Color::TRANSPARENT
                } else {
                    color
                },
                width,
                radius: radius.into(),
            };
            style.shadow = shadow;
        }
        style
    })
}

pub fn background(color: Color) -> cosmic::iced::Background {
    crate::materials::background(
        color,
        if ASSIST.get() || GLASS.get().is_some() {
            None
        } else {
            MATERIAL.get()
        },
    )
}
pub fn border(color: Color) -> Color {
    MATERIAL.get().map_or(color, |f| {
        Color::from_rgba(
            1.,
            1.,
            1.,
            color.a
                * match f.kind {
                    crate::materials::Kind::Liquid => 1.6,
                    crate::materials::Kind::Clear => 1.2,
                    _ => 0.6,
                },
        )
    })
}

/// Additional black behind the content well. The card's outer edge keeps
/// its configured opacity. Calculate against white, the brightest wallpaper.
fn glass_backing(p: Palette) -> f32 {
    if p.background.a >= 1. {
        return 0.;
    }
    let dimmest_ink = [p.foreground, p.muted, p.accent]
        .map(luminance)
        .into_iter()
        .fold(1., f32::min);
    // Leave a little headroom for the material's upper-edge highlight.
    let max_luminance = (dimmest_ink + 0.05) / 4.8 - 0.05;
    let luminance_over_white = |backing| {
        let behind = blend(Color::BLACK, Color::WHITE, backing);
        luminance(blend(p.background, behind, p.background.a))
    };
    if luminance_over_white(0.) <= max_luminance {
        return 0.;
    }
    let (mut low, mut high) = (0., 1.);
    for _ in 0..8 {
        let middle = (low + high) / 2.;
        if luminance_over_white(middle) > max_luminance {
            low = middle;
        } else {
            high = middle;
        }
    }
    high
}

pub fn surface<'a, M: 'a>(content: cosmic::Element<'a, M>, p: Palette) -> cosmic::Element<'a, M> {
    let highlight = HIGHLIGHT
        .get()
        .filter(|_| p.background.a > 0.)
        .map(|r| (p.accent, radius(r)));
    // Custom glass supplies the edge on the wallpaper layer. Keep pointer
    // light on the native card so no additional wallpaper frame is needed.
    if GLASS.get().is_some() {
        return if highlight.is_some() {
            crate::materials::sheen(content, false, highlight)
        } else {
            content
        };
    }
    if !ASSIST.get()
        && p.background.a > 0.
        && let Some(glass_radius) = CONTEXT.get().and_then(|roles| roles.dark_glass)
    {
        return crate::materials::dark_glass(
            content,
            p.accent,
            radius(glass_radius as u16),
            glass_backing(p),
            MOTION.get(),
            highlight.is_some(),
        );
    }
    crate::materials::painted(
        content,
        p.background.a > 0.
            && MOTION.get()
            && MATERIAL
                .get()
                .is_some_and(|f| f.kind == crate::materials::Kind::Liquid),
        highlight,
        paint(p),
    )
}

pub fn radius(value: u16) -> f32 {
    if let Some(radius) = GLASS.get().and_then(|g| g.radius) {
        return f32::from(radius);
    }
    if let Some(radius) = transition::current(|look| look.radius) { return radius; }
    let radius = f32::from(value.min(32));
    if MATERIAL
        .get()
        .is_some_and(|f| f.kind == crate::materials::Kind::Liquid)
    {
        radius.max(24.)
    } else {
        radius
    }
}
pub fn corner_radius(config: &crate::config::Config) -> f32 {
    let _scope = scope(config);
    radius(config.appearance.corner_radius)
}
