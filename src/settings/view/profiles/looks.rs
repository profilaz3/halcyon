//! Curated Looks: the parts picker beside the preview and what the Looks
//! scene draws on top of the shared miniature. Every drawn part comes from
//! the preview, so it shows the look's value when its part is included and
//! the desktop's own value when it is left out.
use super::*;
use crate::desktop::desktop_icons::DesktopIcons;
use crate::desktop::panels::{Anchor, AutoHide, PanelKind};
use crate::desktop::profiles::{IconShape, PanelLook, Profile};
use crate::settings::profiles::{Parts, Preview as ScenePreview};

/// A rectangle on the miniature: position and size.
pub(super) type Rect = (Point, [f32; 2]);

pub(super) fn part_icon(domain: Domain) -> &'static str {
    match domain {
        Domain::Dock => "view-app-grid-symbolic",
        Domain::Panel => "view-continuous-symbolic",
        Domain::Appearance => "applications-graphics-symbolic",
        Domain::Windows => "preferences-system-windows-symbolic",
        Domain::Workspaces => "view-paged-symbolic",
        Domain::Wallpaper => "image-x-generic-symbolic",
        Domain::DesktopIcons => "user-desktop-symbolic",
        Domain::WidgetStyle => "weather-few-clouds-symbolic",
        Domain::WidgetLayout => "view-grid-symbolic",
    }
}

fn sentence(items: Vec<String>) -> Option<String> {
    let mut text = items.into_iter().take(3).collect::<Vec<_>>().join(", ");
    let first = text.chars().next()?;
    text.replace_range(..first.len_utf8(), &first.to_uppercase().to_string());
    Some(text)
}

/// "halcyon-first-snow" as "First snow".
pub(super) fn picture_title(name: &str) -> String {
    if name == crate::desktop::profiles::SIGNATURE {
        return "Halcyon".into();
    }
    let words = name
        .strip_prefix("halcyon-")
        .unwrap_or(name)
        .replace('-', " ");
    sentence(vec![words]).unwrap_or_default()
}

fn bar_note(look: &PanelLook, kind: PanelKind) -> Vec<String> {
    if look.colors_only() {
        let mut items = Vec::new();
        if let Some(background) = &look.background {
            use crate::desktop::panels::Background;
            let name = match background {
                Background::ThemeDefault => "system",
                Background::Dark => "dark",
                Background::Light => "light",
                Background::Color(_) => "custom tint",
            };
            items.push(name.into());
        }
        if let Some(opacity) = look.opacity {
            items.push(format!("{:.0}% opacity", opacity * 100.));
        }
        return items;
    }
    let mut items = Vec::new();
    if kind == PanelKind::Panel && look.islands.as_ref().is_some_and(|islands| islands.enabled) {
        items.push("islands".to_string());
    }
    match look.floating {
        Some(true) => items.push("floating".into()),
        Some(false) => items.push("edge to edge".into()),
        None => {}
    }
    if look.autohide == Some(AutoHide::Always) {
        items.push("hides until you need it".into());
    }
    match look.anchor {
        Some(Anchor::Bottom) if kind == PanelKind::Panel => items.push("at the bottom".into()),
        Some(Anchor::Top) if kind == PanelKind::Dock => items.push("at the top".into()),
        Some(Anchor::Left) => items.push("on the left".into()),
        Some(Anchor::Right) => items.push("on the right".into()),
        _ => {}
    }
    if look.applets.is_some() {
        items.push("applet layout".into());
    }
    items
}

/// What the look sets in one part, in a few words ("Islands, floating").
pub(super) fn part_note(profile: &Profile, domain: Domain) -> String {
    use crate::desktop::profiles::{Corners, ModeName};
    let items: Vec<String> = match domain {
        Domain::Panel => profile
            .panel
            .as_ref()
            .map(|look| bar_note(look, PanelKind::Panel))
            .unwrap_or_default(),
        Domain::Dock => profile
            .dock
            .as_ref()
            .map(|look| bar_note(look, PanelKind::Dock))
            .unwrap_or_default(),
        Domain::Appearance => {
            let mut items = Vec::new();
            if let Some(look) = &profile.appearance {
                match look.mode {
                    Some(ModeName::Dark) => items.push("dark".to_string()),
                    Some(ModeName::Light) => items.push("light".into()),
                    Some(ModeName::Automatic) => items.push("light by day".into()),
                    None => items.push("colors".into()),
                }
                let variant = look.dark.as_ref().or(look.light.as_ref());
                match variant.and_then(|variant| variant.corners.as_ref()) {
                    Some(Corners::Preset(cosmic::cosmic_theme::Roundness::Round)) => {
                        items.push("round corners".into())
                    }
                    Some(Corners::Preset(cosmic::cosmic_theme::Roundness::SlightlyRound)) => {
                        items.push("soft corners".into())
                    }
                    Some(Corners::Preset(cosmic::cosmic_theme::Roundness::Square)) => {
                        items.push("square corners".into())
                    }
                    _ => {}
                }
                if let Some(font) = &look.interface_font {
                    items.push(font.family.clone());
                } else if let Some(theme) = &look.icon_theme {
                    items.push(format!("{theme} icons"));
                }
                if let Some(shape) = look.icon_shape.filter(|s| *s != IconShape::Original) {
                    items.push(format!("{} app icons", shape.title().to_lowercase()));
                }
                if look.folder_tint == Some(true) {
                    items.push("accent folders".into());
                }
            }
            items
        }
        Domain::Windows => {
            let mut items = Vec::new();
            if let Some(look) = &profile.windows {
                match look.active_hint {
                    Some(true) => items.push("active window outlined".to_string()),
                    Some(false) => items.push("no active outline".into()),
                    None => {}
                }
                match look.autotile {
                    Some(true) => items.push("tiling".into()),
                    Some(false) => items.push("free windows".into()),
                    None => {}
                }
                if look.show_minimize == Some(false) || look.show_maximize == Some(false) {
                    items.push("fewer title buttons".into());
                }
            }
            items
        }
        Domain::Workspaces => vec!["how workspaces are laid out".into()],
        Domain::Wallpaper => vec![match bundled_name(profile) {
            Some(name) => format!("{} picture", picture_title(name)),
            None => "its picture".into(),
        }],
        Domain::DesktopIcons => {
            let mut items = Vec::new();
            if let Some(look) = &profile.desktop_icons {
                match look.icon_size {
                    Some(size) if size < 100 => items.push("small icons".to_string()),
                    Some(size) if size > 100 => items.push("large icons".into()),
                    _ => {}
                }
                if look.show_folder == Some(false) {
                    items.push("a clear desktop".into());
                }
                if look.show_trash == Some(true) {
                    items.push("Trash shown".into());
                }
                if look.show_drives == Some(true) {
                    items.push("drives shown".into());
                }
            }
            items
        }
        Domain::WidgetStyle => {
            let mut notes = Vec::new();
            if let Some(effect) = profile_effect(profile) {
                notes.push(finish_name(&effect));
            }
            if profile
                .widget_style
                .as_ref()
                .and_then(|v| v.as_object())
                .is_some_and(|fields| fields.keys().any(|k| k != "rain"))
            {
                notes.push("card style".into());
            }
            notes
        }
        Domain::WidgetLayout => vec!["which widgets show and where".into()],
    };
    sentence(items).unwrap_or_else(|| domain.title().to_string())
}

pub(super) fn profile_effect(profile: &Profile) -> Option<crate::rain::Preferences> {
    serde::Deserialize::deserialize(profile.widget_style.as_ref()?.get("rain")?).ok()
}

pub(super) fn finish_name(prefs: &crate::rain::Preferences) -> String {
    if !prefs.enabled {
        "No effect".into()
    } else if prefs.weather {
        "Follows the weather".into()
    } else if prefs.effect == crate::rain::Effect::Lens {
        format!(
            "{} glass",
            prefs.glass.map_or("Classic", |g| g.mode.title())
        )
    } else if prefs.confined_to_widgets() {
        "Rain on widgets".into()
    } else {
        prefs.effect.title().into()
    }
}

impl Settings {
    /// Constellations own COSMIC colors and wallpaper. The rest of the look
    /// can be mixed independently, including the two individual parts below.
    pub(super) fn constellation_choices(&self, preset: &Preset) -> Element<'_, Message> {
        let editor = &self.profiles;
        let height = if self.window.height < 760. { 42. } else { 68. };
        let theme = cosmic::theme::active();
        let native = [
            theme.cosmic().bg_color().into(),
            theme.cosmic().primary(theme.transparent).base.into(),
            theme.cosmic().accent_color().into(),
        ];
        let picture = |handle: Option<cosmic::widget::image::Handle>,
                       colors: Option<[Color; 3]>| {
            let cover = match handle {
                Some(handle) => gallery::cover(handle, Length::Fill, height, 6.),
                None => container(
                    icon::from_name("preferences-desktop-wallpaper-symbolic")
                        .size(20)
                        .icon(),
                )
                .center_x(Length::Fill)
                .center_y(height)
                .into(),
            };
            let Some(colors) = colors else { return cover };
            let dots = container(gallery::palette_dots(colors, 11))
                .padding(6)
                .align_bottom(height)
                .align_right(Length::Fill);
            stack([cover, dots.into()])
                .height(height)
                .width(Length::Fill)
                .into()
        };
        let background = bundled_name(&preset.profile).and_then(bundled_handle);
        let appearance = editor.included(Domain::Appearance);
        let wallpaper = editor.included(Domain::Wallpaper);
        let look = choices::tile(
            &preset.profile.name,
            "looks-theme-colors",
            appearance && wallpaper,
            Some(edit(Edit::UseLookTheme(true))),
            picture(background, gallery::starter_palette(preset)),
            Length::Fill,
        );
        let current = choices::tile(
            "My Constellation",
            "looks-keep-constellation",
            !appearance && !wallpaper,
            Some(edit(Edit::UseLookTheme(false))),
            picture(editor.home_image().cloned(), Some(native)),
            Length::Fill,
        );
        let title = split(
            label("Colors and wallpaper", 13., FG),
            button::custom(label("COSMIC ↗", 13., self.settings_accent()))
                .class(cosmic::theme::Button::Text)
                .padding([6, 10])
                .name("Choose a Constellation in COSMIC Settings")
                .id(cosmic::widget::Id::new("looks-open-constellations"))
                .on_press(Message::OpenDesktop("appearance"))
                .into(),
        );
        column::with_children(vec![
            title,
            row::with_children(vec![look, current]).spacing(8).into(),
        ])
        .spacing(4)
        .into()
    }
}

/// A shortcut has to select something, and two shortcuts should never
/// select the same set of parts. The individual toggles are always available.
pub(super) fn part_choices(domains: &[Domain], constellations: bool) -> Vec<Parts> {
    let mut choices: Vec<Parts> = Vec::new();
    for part in Parts::ALL {
        if (part == Parts::KeepConstellation && !constellations)
            || !domains.iter().any(|d| part.includes(*d))
            || choices.iter().any(|prior| {
                domains
                    .iter()
                    .all(|d| prior.includes(*d) == part.includes(*d))
            })
        {
            continue;
        }
        choices.push(part);
    }
    choices
}

fn tinted(color: Color, alpha: f32) -> Color {
    Color {
        a: color.a * alpha,
        ..color
    }
}

fn block<'a>(
    size: [f32; 2],
    background: Color,
    border: Color,
    width: f32,
    radius: f32,
) -> Element<'a, Message> {
    container(
        cosmic::widget::space()
            .width(size[0].max(1.))
            .height(size[1].max(1.)),
    )
    .width(size[0].max(1.))
    .height(size[1].max(1.))
    .class(cosmic::theme::Container::custom(move |_| {
        cosmic::iced::widget::container::Style {
            background: Some(Background::Color(background)),
            border: Border {
                color: border,
                width,
                radius: radius.into(),
            },
            ..Default::default()
        }
    }))
    .into()
}

/// A small deterministic sequence in `0..1` for scattering particles.
fn scatter(count: usize, seed: u32) -> impl Iterator<Item = (f32, f32, f32)> {
    let mut state = seed.wrapping_mul(2_654_435_761).max(1);
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state % 10_000) as f32 / 10_000.
    };
    (0..count).map(move |_| (next(), next(), next()))
}

/// The weather effect over the wallpaper, below windows and widgets:
/// streaks for rain, flakes for snow, soft bands for fog and clouds.
pub(super) fn weather_layers<'a>(
    rain: &crate::rain::Preferences,
    screen: [f32; 2],
) -> Vec<Element<'a, Message>> {
    use crate::rain::Effect;
    if !rain.enabled {
        return Vec::new();
    }
    let strength = (f32::from(rain.intensity) / 100.).clamp(0.25, 1.);
    let area = screen[0] * screen[1];
    let mut layers = Vec::new();
    match rain.effect {
        Effect::Lens => {}
        Effect::Rain => {
            let count = ((area / 2600.) * strength).clamp(24., 140.) as usize;
            for (x, y, z) in scatter(count, 7) {
                let length = screen[1] * (0.03 + 0.04 * z);
                layers.push(
                    pin(block(
                        [1.2, length],
                        Color::from_rgba(0.85, 0.92, 1., 0.22 + 0.3 * z),
                        Color::TRANSPARENT,
                        0.,
                        0.6,
                    ))
                    .position(Point::new(x * screen[0], y * (screen[1] - length)))
                    .into(),
                );
            }
        }
        Effect::Snow => {
            let count = ((area / 2200.) * strength).clamp(30., 160.) as usize;
            for (x, y, z) in scatter(count, 11) {
                let size = 1.6 + 2.6 * z;
                layers.push(
                    pin(block(
                        [size, size],
                        Color::from_rgba(1., 1., 1., 0.55 + 0.4 * z),
                        Color::TRANSPARENT,
                        0.,
                        size / 2.,
                    ))
                    .position(Point::new(x * screen[0], y * screen[1]))
                    .into(),
                );
            }
        }
        Effect::Fog | Effect::Clouds => {
            let clouds = rain.effect == Effect::Clouds;
            let bands: &[(f32, f32)] = if clouds {
                &[(0.08, 0.22), (0.3, 0.18), (0.55, 0.2)]
            } else {
                &[(0.35, 0.3), (0.58, 0.32), (0.78, 0.26)]
            };
            for (index, (top, depth)) in bands.iter().enumerate() {
                let height = screen[1] * depth;
                let width = if clouds { screen[0] * 0.55 } else { screen[0] };
                let left = if clouds {
                    screen[0] * [0.05, 0.42, 0.18][index % 3]
                } else {
                    0.
                };
                let haze = Color::from_rgba(0.93, 0.95, 0.98, 0.32 * strength.max(0.6));
                let band = container(cosmic::widget::space().width(width).height(height))
                    .width(width)
                    .height(height)
                    .class(cosmic::theme::Container::custom(move |_| {
                        cosmic::iced::widget::container::Style {
                            background: Some(Background::Gradient(
                                cosmic::iced::gradient::Linear::new(0.)
                                    .add_stop(0., Color::TRANSPARENT)
                                    .add_stop(0.5, haze)
                                    .add_stop(1., Color::TRANSPARENT)
                                    .into(),
                            )),
                            border: Border {
                                radius: if clouds {
                                    (height / 2.).into()
                                } else {
                                    0.into()
                                },
                                ..Default::default()
                            },
                            ..Default::default()
                        }
                    }));
                layers.push(pin(band).position(Point::new(left, screen[1] * top)).into());
            }
        }
    }
    layers
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.0.x < b.0.x + b.1[0]
        && b.0.x < a.0.x + a.1[0]
        && a.0.y < b.0.y + b.1[1]
        && b.0.y < a.0.y + a.1[1]
}

/// Desktop icons as COSMIC Files lays them out: a column from the top
/// left, at the planned size and spacing, around the widgets. Returns the
/// icons and the area they cover.
pub(super) fn icon_layers<'a>(
    icons: &DesktopIcons,
    insets: [f32; 4],
    avoid: &[Rect],
    screen: [f32; 2],
    scale: f32,
    folder: Option<cosmic::widget::image::Handle>,
) -> (Vec<Element<'a, Message>>, Option<Rect>) {
    let mut items: Vec<(&'static str, &'static str)> = Vec::new();
    if icons.show_content {
        items.push(("folder", "Projects"));
        items.push(("text-x-generic", "Notes.txt"));
    }
    if icons.show_mounted_drives {
        items.push(("drive-harddisk", "Drive"));
    }
    if icons.show_trash {
        items.push(("user-trash", "Trash"));
    }
    if items.is_empty() {
        return (Vec::new(), None);
    }
    // Exaggerated like the bars so the size reads on the miniature.
    let zoom = (scale * 1.6).max(0.25);
    let size = (48. * f32::from(icons.icon_size.get()) / 100. * zoom).clamp(10., 56.);
    let spacing = f32::from(icons.grid_spacing.get()) / 100.;
    let cell = [size * 1.7 * spacing, (size + 14.) * 1.25 * spacing];
    let left = insets[3] + 6.;
    let top = insets[0] + 6.;
    let rows = (((screen[1] - insets[2] - top) / cell[1]).floor() as usize).max(1);
    let mut layers = Vec::new();
    let mut bounds: Option<Rect> = None;
    let mut slot = 0;
    for (name, title) in items {
        let position = loop {
            let column = slot / rows;
            let row = slot % rows;
            slot += 1;
            let position = Point::new(left + column as f32 * cell[0], top + row as f32 * cell[1]);
            if column > 6 || !avoid.iter().any(|area| overlaps((position, cell), *area)) {
                break position;
            }
        };
        let mut parts: Vec<Element<'a, Message>> = vec![match (&folder, name) {
            // The look's folder tint, drawn from its theme's folder.
            (Some(handle), "folder") => cosmic::widget::image(handle.clone())
                .width(Length::Fixed(size))
                .height(Length::Fixed(size))
                .into(),
            _ => icon::from_name(name).size(size as u16).icon().into(),
        }];
        if size >= 16. {
            parts.push(
                text::body(title)
                    .size((size / 4.).clamp(8., 11.))
                    .class(cosmic::theme::Text::Color(Color::from_rgba(
                        1., 1., 1., 0.92,
                    )))
                    .into(),
            );
        }
        layers.push(
            pin(container(
                column::with_children(parts)
                    .spacing(2)
                    .align_x(Alignment::Center),
            )
            .width(cell[0])
            .align_x(Alignment::Center))
            .position(position)
            .into(),
        );
        let area = (position, cell);
        bounds = Some(match bounds {
            None => area,
            Some((at, extent)) => {
                let x = at.x.min(area.0.x);
                let y = at.y.min(area.0.y);
                let right = (at.x + extent[0]).max(area.0.x + area.1[0]);
                let bottom = (at.y + extent[1]).max(area.0.y + area.1[1]);
                (Point::new(x, y), [right - x, bottom - y])
            }
        });
    }
    (layers, bounds)
}

/// Two tiled windows in the planned theme: colors, corners, outline, the
/// inner gap between them and, with the active hint on, the accent ring
/// around the focused one. Title buttons follow the window settings. `id`
/// names the pair where only one is drawn.
pub(super) fn window_pair<'a>(
    preview: &ScenePreview,
    insets: [f32; 4],
    screen: [f32; 2],
    scale: f32,
    avoid: &[Rect],
    id: Option<&'static str>,
) -> Option<(Element<'a, Message>, Rect)> {
    use crate::desktop::windows::Behavior;
    let appearance = preview.appearance.as_ref()?;
    let variant = appearance.active_variant();
    let colors = appearance.preview(variant);
    let (_, inner) = appearance.gaps(variant).known().copied().unwrap_or((0, 8));
    let flag = |behavior, default| {
        preview
            .windows
            .as_ref()
            .and_then(|windows| windows.flag(behavior).known().copied())
            .unwrap_or(default)
    };
    let hint = flag(Behavior::ActiveHint, true);
    let title_controls = [
        flag(Behavior::ShowMinimize, true),
        flag(Behavior::ShowMaximize, true),
    ];
    let zoom = (scale * 2.).max(0.3);
    let gap = if inner == 0 {
        0.
    } else {
        (inner as f32 * zoom).max(1.5)
    };
    let (at, size) = window_spot(insets, screen, avoid);
    let first = ((size[0] - gap) * 0.6).floor();
    let second = size[0] - gap - first;
    let ring = if hint {
        (colors.outline_width.max(1) as f32 * zoom * 0.8).clamp(1.5, 3.)
    } else {
        0.
    };
    let radius = colors.radius_m.min(size[1] / 6.);
    let accent = color(colors.accent);
    let focused = container(super::window_sample(
        colors.clone(),
        [first - 2. * ring, size[1] - 2. * ring],
        title_controls,
        super::SampleApp::Files,
    ))
    .padding(ring)
    .class(cosmic::theme::Container::custom(move |_| {
        cosmic::iced::widget::container::Style {
            border: Border {
                color: accent,
                width: ring,
                radius: (radius + ring).into(),
            },
            ..Default::default()
        }
    }));
    let other = super::window_sample(colors, [second, size[1]], title_controls, super::SampleApp::Notes);
    let mut pair = container(
        row::with_children(vec![focused.into(), other])
            .spacing(gap)
            .width(size[0])
            .height(size[1]),
    );
    if let Some(id) = id {
        pair = pair.id(cosmic::widget::Id::new(id));
    }
    Some((pin(pair).position(at).into(), (at, size)))
}

/// Where the sample windows go: centered and fairly large, as most desktops
/// have them, unless that covers a widget (a big clock, a weather card) or
/// the desktop icons. Then the largest spot that covers none, or the least.
fn window_spot(insets: [f32; 4], screen: [f32; 2], avoid: &[Rect]) -> Rect {
    let top = insets[0];
    let free = (screen[1] - insets[0] - insets[2]).max(1.);
    let margin = (screen[0] * 0.03).max(4.);
    // A little air around each widget.
    let air = (screen[0] * 0.01).max(2.);
    let avoid: Vec<Rect> = avoid
        .iter()
        .map(|(at, size)| {
            (
                Point::new(at.x - air, at.y - air),
                [size[0] + 2. * air, size[1] + 2. * air],
            )
        })
        .collect();
    let covered = |spot: Rect| -> f32 {
        avoid
            .iter()
            .filter(|area| overlaps(spot, **area))
            .map(|(at, size)| {
                let w = (spot.0.x + spot.1[0]).min(at.x + size[0]) - spot.0.x.max(at.x);
                let h = (spot.0.y + spot.1[1]).min(at.y + size[1]) - spot.0.y.max(at.y);
                w.max(0.) * h.max(0.)
            })
            .sum()
    };
    let mut best: Option<(f32, Rect)> = None;
    for (width, height) in [(0.46, 0.5), (0.4, 0.44), (0.34, 0.38), (0.28, 0.32)] {
        let size = [screen[0] * width, (free * height).max(56.).min(free)];
        for down in [0.62, 0.96, 0.3, 0.04] {
            for across in [0.5, 0., 1.] {
                let x = margin + (screen[0] - 2. * margin - size[0]).max(0.) * across;
                let spot = (Point::new(x, top + (free - size[1]) * down), size);
                let area = covered(spot);
                if area < 1. {
                    return spot;
                }
                if best.is_none_or(|(least, _)| area < least) {
                    best = Some((area, spot));
                }
            }
        }
    }
    best.map(|(_, spot)| spot).expect("at least one spot")
}

/// A soft accent ring around a part the parts list points at.
pub(super) fn ring<'a>(area: Rect, accent: Color, radius: f32) -> Element<'a, Message> {
    let pad = 3.;
    let size = [area.1[0] + 2. * pad, area.1[1] + 2. * pad];
    pin(block(size, tinted(accent, 0.14), accent, 2., radius + pad))
        .position(Point::new(area.0.x - pad, area.0.y - pad))
        .into()
}

/// Where each part sits on the miniature, for the ring.
pub(super) fn part_areas(
    domain: Domain,
    bands: &[(PanelKind, Point, [f32; 2])],
    widgets: &[Rect],
    windows: Option<Rect>,
    icons: Option<Rect>,
    screen: [f32; 2],
) -> Vec<Rect> {
    let band = |kind: PanelKind| {
        bands.iter().copied()
            .filter(move |(bar, _, _)| *bar == kind)
            .map(|(_, at, size)| (at, size))
    };
    match domain {
        Domain::Wallpaper => vec![(Point::new(3., 3.), [screen[0] - 6., screen[1] - 6.])],
        Domain::Panel => band(PanelKind::Panel).collect(),
        Domain::Dock => band(PanelKind::Dock).collect(),
        Domain::Appearance | Domain::Windows => windows.into_iter().collect(),
        Domain::DesktopIcons => icons.into_iter().collect(),
        Domain::WidgetStyle | Domain::WidgetLayout => widgets.to_vec(),
        Domain::Workspaces => band(PanelKind::Panel).collect(),
    }
}

/// What the picture can't show on its own: type, icons, light or dark,
/// the weather effect and a dock that hides. `(text, from the look, the
/// icons fact)`.
pub(super) fn facts(
    preview: &ScenePreview,
    config: &Config,
    from_look: impl Fn(Domain) -> bool,
) -> Vec<(String, bool, bool)> {
    use crate::desktop::appearance::{FontRole, ThemeVariant};
    let mut facts = Vec::new();
    if let Some(appearance) = &preview.appearance {
        let look = from_look(Domain::Appearance);
        if let Some(font) = appearance.font(FontRole::Interface).known() {
            facts.push((format!("Aa {}", font.family), look, false));
        }
        // The base theme with its shape and tint, never Halcyon's overlay.
        let theme = preview
            .icons
            .as_ref()
            .and_then(|style| style.base.clone())
            .or_else(|| appearance.icon_theme().known().cloned())
            .filter(|theme| !crate::desktop::icon_packs::overlay::is_overlay(theme));
        if let Some(theme) = theme {
            let mut items = vec![format!("{theme} icons")];
            if let Some(style) = &preview.icons {
                items.extend(crate::settings::profiles::icon_art::words(style));
            }
            facts.push((items.join(", "), look, true));
        }
        facts.push((
            match appearance.active_variant() {
                ThemeVariant::Dark => "Dark".to_string(),
                ThemeVariant::Light => "Light".to_string(),
            },
            look,
            false,
        ));
    }
    facts.push((
        finish_name(&config.rain),
        from_look(Domain::WidgetStyle),
        false,
    ));
    for bar in &preview.bars {
        if bar.listed() && bar.autohide().known() == Some(&AutoHide::Always) {
            let domain = match bar.kind() {
                PanelKind::Dock => Domain::Dock,
                PanelKind::Panel => Domain::Panel,
            };
            facts.push((
                format!("{} hides until you need it", bar.kind().title()),
                from_look(domain),
                false,
            ));
        }
    }
    facts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_only_bar_summaries_identify_native_tones_and_opacity() {
        use crate::desktop::panels::Background;
        let mut profile = Profile::new("Studio sample").unwrap();
        for (background, expected) in [
            (Some(Background::Dark), "Dark, 76% opacity"),
            (Some(Background::Light), "Light, 76% opacity"),
            (Some(Background::ThemeDefault), "System, 76% opacity"),
            (
                Some(Background::Color([0.1, 0.4, 0.2])),
                "Custom tint, 76% opacity",
            ),
            (None, "76% opacity"),
        ] {
            let bar = PanelLook {
                background,
                opacity: Some(0.76),
                ..PanelLook::default()
            };
            profile.dock = Some(bar.clone());
            profile.panel = Some(bar);
            for domain in [Domain::Dock, Domain::Panel] {
                assert_eq!(part_note(&profile, domain), expected);
            }
        }
    }

    #[test]
    fn review_shortcuts_select_distinct_nonempty_parts_for_every_look_shape() {
        for mask in 1..(1 << Domain::ALL.len()) {
            let domains: Vec<_> = Domain::ALL
                .into_iter()
                .enumerate()
                .filter(|(i, _)| mask & (1 << i) != 0)
                .map(|(_, domain)| domain)
                .collect();
            for installed in [false, true] {
                let mut results = Vec::new();
                let choices = part_choices(&domains, installed);
                assert_eq!(choices.first(), Some(&Parts::Everything));
                for choice in choices {
                    assert!(installed || choice != Parts::KeepConstellation);
                    let included: Vec<_> =
                        domains.iter().filter(|d| choice.includes(**d)).collect();
                    assert!(!included.is_empty());
                    assert!(!results.contains(&included));
                    results.push(included);
                }
            }
        }
    }
}
