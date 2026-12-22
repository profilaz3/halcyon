//! Home shows the desktop in one picture. Each part opens its editor.
//! Hover names the part. A click opens it, and dragging a widget moves it.
//! Starter themes are projected on the current layout until the person reviews
//! the changes. The small copy on an editor page takes no input.
use crate::settings::home_edit::{Input, Map};
use super::activate::{activate, quiet};
use super::profiles::{scene_geometry, schematic_window};
use super::*;
use crate::desktop::panels::{Anchor, PanelDraft, PanelKind};
use cosmic::iced::widget::{pin, stack};
use cosmic::iced::{Point, Rectangle};
use cosmic::widget::{canvas, responsive};

/// Prefer the middle of the picture, then the nearest clear gap beside
/// the real widgets and bars. On a full desktop leave the sample out.
/// A Files window behind a transparent widget obscures both sets of text.
fn sample_window(screen: [f32; 2], occupied: &[Rectangle]) -> Option<Rectangle> {
    let [w, h] = screen;
    let gap = (h * 0.025).clamp(3., 8.);
    for factor in [1., 0.8, 0.6] {
        let width = (w * 0.36 * factor).max(52.).min(w);
        let height = (h * 0.34 * factor).max(42.).min(h);
        let right = (w - width - gap).max(0.);
        let bottom = (h - height - gap).max(0.);
        let middle = Point::new((w - width) * 0.5, (h - height) * 0.42);
        let mut clear = None;
        let mut distance = f32::INFINITY;
        let xs = [middle.x, gap, right].into_iter().chain(
            occupied.iter().flat_map(|r| [r.x - width - gap, r.x + r.width + gap]),
        );
        for x in xs {
            if x < gap || x > right { continue; }
            let ys = [middle.y, gap, bottom].into_iter().chain(
                occupied.iter().flat_map(|r| [r.y - height - gap, r.y + r.height + gap]),
            );
            for y in ys {
                if y < gap || y > bottom { continue; }
                let offset = (x - middle.x).powi(2) + (y - middle.y).powi(2);
                if offset >= distance { continue; }
                let rect = Rectangle { x, y, width, height };
                let room = rect.expand(gap - 0.1);
                if occupied.iter().all(|r| r.intersection(&room).is_none()) {
                    if offset == 0. {
                        return Some(rect);
                    }
                    distance = offset;
                    clear = Some(rect);
                }
            }
        }
        if clear.is_some() {
            return clear;
        }
    }
    None
}

#[cfg(test)]
#[test]
fn sample_window_keeps_the_desktop_workable() {
    let screen = [310., 194.];
    let clock = Rectangle { x: 159., y: 68., width: 123., height: 48. };
    let top = Rectangle { x: 0., y: 0., width: 310., height: 23. };
    let bottom = Rectangle { x: 0., y: 171., width: 310., height: 23. };
    let current = sample_window(screen, &[top, bottom]).unwrap();
    assert!(current.intersection(&clock).is_some());
    for card in [clock, Rectangle { x: 32., ..clock }] {
        let rect = sample_window(screen, &[card, top, bottom]).unwrap();
        for blocked in [card, top, bottom] {
            assert!(blocked.intersection(&rect).is_none(), "{rect:?} {blocked:?}");
        }
        assert!(rect.width > 100.);
    }
    let desktop = Rectangle::new(Point::ORIGIN, screen.into());
    assert!(sample_window(screen, &[desktop]).is_none());
}

/// The desktop parts described on Home.
#[cfg(test)]
pub(in crate::settings) const PARTS: [Page; 11] = [
    Page::DesktopWallpaper,
    Page::WeatherEffects,
    Page::Overview,
    Page::DesktopPanel,
    Page::DesktopDock,
    Page::ActivityIsland,
    Page::Themes,
    Page::DesktopAppearance,
    Page::DesktopWindows,
    Page::DesktopMotion,
    Page::General,
];

/// Home edits items directly. Theme comparisons are read-only.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Picks {
    Preview,
    Current,
    Select,
}

pub(in crate::settings) fn part_id(page: Page) -> String {
    format!("home-part-{}", page.key())
}
pub(super) fn has_island(draft: &PanelDraft) -> bool {
    draft
        .applets()
        .known()
        .is_some_and(|regions| regions.contains(crate::activity_island::APPLET_ID))
}

/// The resting island leaves the panel visible in Follow the theme mode.
pub(super) fn island_pill<'a>(
    size: [f32; 2],
    style: crate::activity_island::preferences::IslandStyle,
    accent: Color,
) -> Element<'a, Message> {
    let (surface, accent) = style.preview_colors(accent);
    let w = size[0];
    let h = size[1].min(w).max(1.);
    let ink = surface.map_or(accent, |color| {
        crate::desktop_theme::ink(Color::WHITE, color)
    });
    let gap = (h * 0.065).max(0.7).min(w / 8.);
    let width = (h * 0.1).max(1.).min((w - 3. * gap) / 4.);
    let level = |fraction: f32| -> Element<'a, Message> {
        container(text::body(""))
            .width(width)
            .height(h * fraction)
            .class(cosmic::theme::Container::custom(move |_| {
                cosmic::iced::widget::container::Style {
                    background: Some(Background::Color(accent)),
                    border: Border {
                        radius: 1.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            }))
            .into()
    };
    let meter = row::with_children(vec![level(0.25), level(0.53), level(0.35), level(0.46)])
        .spacing(gap)
        .align_y(Alignment::Center);
    let label = (h * 0.47).clamp(9., 14.);
    let mut content = row::with_children(vec![meter.into()])
        .spacing((h * 0.21).max(2.))
        .align_y(Alignment::Center);
    if h >= 14. && w >= label * 3.6 + h * 1.5 {
        content = content.push(
            text::body("Music")
                .size(label)
                .class(cosmic::theme::Text::Color(ink)),
        );
    }
    container(content)
        .width(w)
        .height(size[1])
        .clip(true)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .class(cosmic::theme::Container::custom(move |_| {
            cosmic::iced::widget::container::Style {
                background: surface.map(Background::Color),
                border: Border {
                    radius: (h / 2.).into(),
                    color: Color::from_rgba(1., 1., 1., 0.12),
                    width: if surface.is_some() { 1. } else { 0. },
                },
                ..Default::default()
            }
        }))
        .into()
}

/// The effect, frozen: streaks for rain, flakes for snow, bands for fog
/// and soft shade for clouds. Drawn once per size from a fixed pattern.
struct Weather {
    effect: crate::rain::Effect,
    strength: f32,
}

impl canvas::Program<Message, cosmic::Theme> for Weather {
    type State = canvas::Cache;
    fn draw(
        &self,
        cache: &canvas::Cache,
        renderer: &cosmic::Renderer,
        _: &cosmic::Theme,
        bounds: Rectangle,
        _: cosmic::iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        use crate::rain::Effect;
        let geometry = cache.draw(renderer, bounds.size(), |frame| {
            let [w, h] = [bounds.width, bounds.height];
            // A fixed sequence, so the picture is the same every time.
            let mut seed = 0x2545_f491_u32;
            let mut next = move || {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                (seed % 10_000) as f32 / 10_000.
            };
            let alpha = self.strength;
            match self.effect {
                Effect::Rain => {
                    let length = (h * 0.06).clamp(6., 22.);
                    for _ in 0..((w * h) / 900.).clamp(40., 420.) as usize {
                        let x = next() * (w + length) - length * 0.2;
                        let y = next() * h * 0.82;
                        // Rain thins out toward the bottom.
                        let fade = 1. - y / (h * 0.82);
                        frame.stroke(
                            &canvas::Path::line(
                                Point::new(x, y),
                                Point::new(x - length * 0.22, y + length),
                            ),
                            canvas::Stroke::default()
                                .with_width(1.)
                                .with_color(Color::from_rgba(
                                    0.88,
                                    0.94,
                                    0.96,
                                    alpha * (0.35 + 0.65 * fade),
                                )),
                        );
                    }
                }
                Effect::Snow => {
                    for _ in 0..((w * h) / 1400.).clamp(30., 260.) as usize {
                        let radius = 0.8 + next() * (w / 400.).clamp(1., 2.4);
                        frame.fill(
                            &canvas::Path::circle(Point::new(next() * w, next() * h), radius),
                            Color::from_rgba(1., 1., 1., alpha * (0.5 + next() * 0.5)),
                        );
                    }
                }
                Effect::Fog => {
                    for band in 0..4 {
                        let y = h * (0.35 + band as f32 * 0.16);
                        frame.fill(
                            &canvas::Path::rectangle(Point::new(0., y), [w, h * 0.14].into()),
                            Color::from_rgba(0.92, 0.94, 0.96, alpha * 0.28),
                        );
                    }
                }
                Effect::Lens => {}
                Effect::Clouds => {
                    for _ in 0..5 {
                        let radius = w * (0.12 + next() * 0.1);
                        frame.fill(
                            &canvas::Path::circle(Point::new(next() * w, next() * h), radius),
                            Color::from_rgba(0., 0., 0., alpha * 0.22),
                        );
                    }
                }
            }
        });
        vec![geometry]
    }
}

/// A flat fill over the whole picture.
fn veil<'a>(screen: [f32; 2], color: Color) -> Element<'a, Message> {
    quiet(
        container(text::body(""))
            .width(screen[0])
            .height(screen[1])
            .class(cosmic::theme::Container::custom(move |_| {
                cosmic::iced::widget::container::Style {
                    background: Some(Background::Color(color)),
                    border: Border {
                        radius: 10.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            })),
    )
}

/// The accent ring around a lit part, with a soft halo outside it.
fn ring<'a>(rect: Rectangle, accent: Color, radius: f32) -> Vec<Element<'a, Message>> {
    let outline = |grow: f32, width: f32, color: Color| -> Element<'a, Message> {
        pin(quiet(
            container(text::body(""))
                .width(rect.width + grow * 2.)
                .height(rect.height + grow * 2.)
                .class(cosmic::theme::Container::custom(move |_| {
                    cosmic::iced::widget::container::Style {
                        border: Border {
                            color,
                            width,
                            radius: (radius + grow).into(),
                        },
                        ..Default::default()
                    }
                })),
        ))
        .position(Point::new(rect.x - grow, rect.y - grow))
        .into()
    };
    vec![
        outline(5., 4., Color { a: 0.28, ..accent }),
        outline(2., 2., accent),
    ]
}

/// The lit part's name in a small accent pill, below the part when it
/// fits and above it otherwise.
fn tag<'a>(
    name: &'static str,
    rect: Rectangle,
    screen: [f32; 2],
    accent: Color,
) -> Element<'a, Message> {
    let width = name.chars().count() as f32 * 6.6 + 20.;
    let height = 20.;
    let x = (rect.center_x() - width / 2.).clamp(4., (screen[0] - width - 4.).max(4.));
    let below = rect.y + rect.height + 8.;
    let y = if below + height <= screen[1] - 4. {
        below
    } else if rect.y - height - 8. >= 4. {
        rect.y - height - 8.
    } else {
        (rect.center_y() - height / 2.).max(4.)
    };
    pin(quiet(
        container(text::body(name).size(12).font(cosmic::font::semibold()))
            .padding([2, 10])
            .class(cosmic::theme::Container::custom(move |theme| {
                cosmic::iced::widget::container::Style {
                    text_color: Some(theme.cosmic().on_accent_color().into()),
                    background: Some(Background::Color(accent)),
                    border: Border {
                        radius: 10.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            })),
    ))
    .position(Point::new(x, y))
    .into()
}

/// A card for one tile or the chosen part's row.
pub(super) fn surface<'a>(selected: bool, accent: Color) -> cosmic::theme::Button {
    let style = move |theme: &cosmic::Theme, hovered: bool, focused: bool| {
        let container = theme.current_container();
        cosmic::widget::button::Style {
            background: Some(Background::Color(if hovered || selected {
                container.component.hover.into()
            } else {
                container.component.base.into()
            })),
            border_color: if selected || focused {
                accent
            } else {
                Color::TRANSPARENT
            },
            border_width: if selected || focused { 2. } else { 0. },
            border_radius: 10.0.into(),
            ..Default::default()
        }
    };
    cosmic::theme::Button::Custom {
        active: Box::new(move |focused, theme| style(theme, false, focused)),
        hovered: Box::new(move |focused, theme| style(theme, true, focused)),
        pressed: Box::new(move |focused, theme| style(theme, true, focused)),
        disabled: Box::new(move |theme| style(theme, false, false)),
    }
}

impl Settings {
    pub(super) fn sample_windows_button(&self) -> Element<'_, Message> {
        let label = if self.sample_windows {
            "Hide windows"
        } else {
            "Show windows"
        };
        button::standard(label)
            .id("theme-sample-windows".into())
            .name(format!("{label} in preview"))
            .on_press(Message::ToggleSampleWindows)
            .into()
    }

    /// The page Settings opens on.
    pub(super) fn home_page(&self) -> Element<'_, Message> {
        let selected = self.home_part;
        let candidate = self.home_edit.look.as_ref();
        let width = self.content_width();
        // Match the real monitor instead of reserving a 16:9 rectangle around
        // every display. Leave room for the controls at compact heights.
        let side = width >= 650.;
        let [w, h] = self.placement.screen();
        let column_width = if side { (width - 14.) * 2. / 3. } else { width };
        let inset = 2. * super::gallery::PREVIEW_INSET;
        let height = ((column_width - inset) * h.max(1.) / w.max(1.))
            .min((self.window.height - 260.).max(180.))
            .max(150.);
        let picture = super::gallery::preview_mount(
            self.home_scene(height, selected, if candidate.is_some() { Picks::Preview } else { Picks::Select }),
            self.settings_accent(),
            self.placement.screen(),
            height,
        );
        let picture = container(picture)
            .id(cosmic::widget::Id::new("home-picture"))
            .width(Length::Fill);
        let header = if let Some(look) = candidate {
            let (caption, hint) = if self.home_edit.comparing {
                (
                    "Your current desktop",
                    "Release to see the theme again.".into(),
                )
            } else if look.image.is_none() {
                (
                    look.name.as_str(),
                    "Preview only · Keeping your current wallpaper.".into(),
                )
            } else if let Some(layout) =
                crate::settings::profiles::signature::Arrangement::for_theme(look.id)
            {
                (
                    look.name.as_str(),
                    format!(
                        "Preview only · Suggested widgets include {}.",
                        layout.names(" & ")
                    ),
                )
            } else {
                (
                    look.name.as_str(),
                    format!(
                        "{} · Preview only. Your layout stays in place.",
                        crate::desktop::profiles::occasion(look.id)
                    ),
                )
            };
            let title = column::with_children(vec![
                text::title3(caption.to_owned()).size(28).into(),
                label(hint, 13., MUTED),
            ])
            .spacing(4)
            .width(Length::Fill)
            .into();
            split(
                title,
                super::inspect::actions(
                    look.window.is_some().then(|| self.sample_windows_button()),
                ),
            )
        } else if self.offers_setup() {
            self.home_setup_header()
        } else if self.widgets_stopped() {
            split(
                heading("Home", "Widgets are stopped. You can still edit this layout."),
                self.start_widgets_button(),
            )
        } else {
            let selected = self.current_preview();
            let output = selected
                .map(|(_, output)| output.display_name())
                .unwrap_or_else(|| format!("{} × {}", w.round(), h.round()));
            let style = self.shared_style_name();
            let screens = self.displays.outputs();
            if screens.len() > 1 {
                let details = selected.and_then(|(_, o)| o.dimensions());
                let caption = if let Some(details) = details.filter(|_| width > 600.) {
                    format!("{style}  ·  {output}  ·  {details}")
                } else {
                    format!("{style}  ·  {output}")
                };
                let title = heading("Home", &caption);
                if width < 650. || screens.len() > 4 {
                    column::with_children(vec![
                        split(title, self.sample_windows_button()),
                        self.preview_switcher(),
                    ])
                    .spacing(8)
                    .into()
                } else {
                    let actions = row::with_children(vec![
                        self.preview_switcher(),
                        self.sample_windows_button(),
                    ])
                    .spacing(10)
                    .align_y(cosmic::iced::Alignment::Center);
                    split(title, actions.into())
                }
            } else {
                let detail = if self.preview_missing() {
                    format!("Display disconnected. Previewing on {output}.")
                } else {
                    format!("{style}  ·  {output}")
                };
                split(heading("Home", &detail), self.sample_windows_button())
            }
        };
        let mut preview = column::with_children(vec![picture.into()]).spacing(8);
        if let Some(look) = candidate {
            preview = preview.push(self.home_compare(look.id, column_width));
        }
        let mut parts = vec![header];
        // Keep an offered or unfinished setup reachable after a reinstall. Routine
        // running status and an absent optional component belong in the island editor.
        let show_setup = match self.panel_host() {
            Host::Switch => !self.config.islands_offer_dismissed,
            Host::Switching | Host::SignIn | Host::Restoring | Host::Failed(_) => true,
            Host::Unavailable(_) => matches!(
                self.desktop.islands.installation,
                crate::desktop::islands::Installation::Installed { enabled: true, .. }
            ),
            Host::Running | Host::Checking => false,
        };
        // In a single column or on a short screen the preview can push
        // an unfinished setup entirely outside the visible area.
        // Reserve room for the header, setup actions, decorations and Undo.
        let setup_first = !side || self.window.height < (height + 320.).max(600.);
        if candidate.is_none() && show_setup && setup_first {
            parts.push(self.islands_activation_card());
        }
        if side {
            parts.push(
                row::with_children(vec![
                    container(preview).width(Length::FillPortion(2)).into(),
                    container(if candidate.is_some() {
                        self.starter_themes(Some(height + inset))
                    } else {
                        column::with_children(vec![
                            self.home_selection(true),
                            self.home_appearance(true),
                        ])
                        .spacing(12)
                        .into()
                    })
                    .width(Length::FillPortion(1))
                    .into(),
                ])
                .spacing(14)
                .align_y(Alignment::Start)
                .into(),
            );
        } else {
            parts.push(preview.into());
            parts.push(if candidate.is_some() {
                self.starter_themes(None)
            } else {
                self.home_selection(false)
            });
        }
        if candidate.is_none() {
            if !side {
                parts.push(self.home_appearance(false));
            }
            if show_setup && !setup_first {
                parts.push(self.islands_activation_card());
            }
            parts.extend(self.ignored_settings_banner());
            parts.push(self.starter_themes(None));
        }
        let body = column::with_children(parts.into_iter().map(slot)).spacing(12);
        container(activate(body.into()))
            .id(cosmic::widget::Id::new("home"))
            .width(Length::Fill)
            .into()
    }

    /// Keep the last inspected widget when the pointer leaves the picture,
    /// so its actions are still there when the pointer reaches them.
    fn home_selection(&self, side: bool) -> Element<'_, Message> {
        let widgets: Vec<_> = Widget::ALL
            .into_iter()
            .filter(|&w| self.config.widget_visible(w))
            .filter(|w| self.placement.display_size(w.key()).is_some())
            .collect();
        let manage = button::text("Widgets")
            .id("home-library".into())
            .on_press(Message::Page(Page::Overview));
        if widgets.is_empty() {
            return frame(
                split(
                    label(
                        if self.config.widgets_visible {
                            "Choose widgets for this display"
                        } else {
                            "Widgets are hidden"
                        },
                        BODY,
                        FG,
                    ),
                    manage.into(),
                ),
                SURFACE,
                LINE,
                12,
            );
        }
        let current = self
            .home_edit
            .selected
            .and_then(|w| widgets.iter().position(|v| *v == w))
            .unwrap_or(0);
        let widget = widgets[current];
        let size = self
            .placement
            .display_size(widget.key())
            .unwrap_or_default();
        let [w, h] = size.map(f32::round);
        let advance = |direction: isize, icon: &'static str, name: &'static str| {
            let at = (current as isize + direction).rem_euclid(widgets.len() as isize) as usize;
            button::custom(icon::from_name(icon).size(18).icon())
                .name(name)
                .class(cosmic::theme::Button::Text)
                .padding(7)
                .on_press_maybe(
                    (widgets.len() > 1).then_some(Message::HomeEdit(Input::Select(widgets[at]))),
                )
                .into()
        };
        let navigation = row::with_children(vec![
            advance(-1, "go-previous-symbolic", "Previous widget"),
            label(
                format!("{} / {}", current + 1, widgets.len()),
                CAPTION,
                MUTED,
            ),
            advance(1, "go-next-symbolic", "Next widget"),
        ])
        .spacing(3)
        .align_y(Alignment::Center);
        let edit = button::suggested("Edit widget")
            .id("home-edit-selected".into())
            .on_press(Message::Page(crate::settings::navigation::widget_page(
                widget,
            )));
        let info = detail_state(widget.title(), format!("{w} × {h}"));
        let content = if side {
            column::with_children(vec![
                split(manage.into(), navigation.into()),
                separator(),
                info,
                label("Drag to move it in the preview.", CAPTION, MUTED),
                edit.width(Length::Fill).into(),
                button::text("Move or resize")
                    .id("home-arrange-selected".into())
                    .on_press(Message::ArrangeWidget(widget))
                    .width(Length::Fill)
                    .into(),
            ])
            .spacing(10)
            .into()
        } else {
            let mut actions = row::with_children(vec![navigation.into(), edit.into()])
                .spacing(8)
                .align_y(Alignment::Center);
            if self.content_width() > 465. {
                actions = actions.push(manage);
            }
            split(info, actions.into())
        };
        container(frame(content, SURFACE, LINE, 12))
            .id("home-selection")
            .width(Length::Fill)
            .into()
    }

    /// These values describe the applied desktop. Keep them out of temporary
    /// comparisons, where pressing an editor would silently lose the preview.
    fn home_appearance(&self, side: bool) -> Element<'_, Message> {
        let config = &self.config;
        let palette = config.palette();
        let material = if config.rain.enabled && config.rain.effect == crate::rain::Effect::Lens {
            crate::rain::Glass::description(config.rain.glass)
        } else if let Some(finish) = config.materials.widgets() {
            finish.kind.title().to_owned()
        } else {
            format!("{}% see-through", 100 - (palette.background.a * 100.).round() as u8)
        };
        let [r, g, b] = crate::desktop_theme::bytes(palette.accent);
        let accent = format!("#{r:02X}{g:02X}{b:02X}");
        let ink = palette.accent;
        let glyph = |content: Element<'static, Message>, radius: f32, background: Background| container(content)
            .center_x(32.).center_y(32.)
            .class(cosmic::theme::Container::custom(move |theme| {
                cosmic::iced::widget::container::Style {
                    background: Some(background),
                    border: Border {
                        radius: cosmic::iced::border::Radius::from(radius),
                        color: if theme.theme_type.is_high_contrast() {
                            theme.cosmic().on_bg_color().into()
                        } else { Color { a: 0.52, ..ink } },
                        width: 1.,
                    },
                    ..Default::default()
                }
            })).into();
        let fill = Color { a: 1., ..palette.background };
        let letters = glyph(text::body("Aa").size(17.).font(crate::widget_style::font())
            .class(text_style(palette.foreground)).into(), 9., Background::Color(fill));
        let material_sample = glyph(cosmic::widget::space().into(), 9.,
            Background::Gradient(cosmic::iced::Gradient::Linear(
                cosmic::iced::gradient::Linear::new(0.68)
                    .add_stop(0., ink)
                    .add_stop(0.45, Color { a: 0.3, ..ink })
                    .add_stop(0.48, Color { a: 0.55, ..palette.foreground })
                    .add_stop(1., palette.background),
            )));
        let dot = glyph(cosmic::widget::space().into(), 16., Background::Color(ink));
        let entry = |id: &'static str, title: &str, value: &str, picture: Element<'static, Message>, action| {
            let copy = column::with_children(vec![
                label(title, CAPTION, MUTED),
                value_text(value, BODY, FG),
            ]).spacing(2).width(Length::Fill);
            button::custom(row::with_children(vec![picture, copy.into()])
                .spacing(12).align_y(Alignment::Center))
                .class(super::profiles::tile_style(false, self.settings_accent()))
                .padding([10, 14])
                .width(Length::Fill)
                .name(format!("Edit {title}. {value}"))
                .id(id.into())
                .on_press(action)
                .into()
        };
        let controls = vec![
            entry("home-style", "Style", self.shared_style_name(), letters, Message::Page(Page::Themes)),
            entry("home-material", "Widget finish", &material, material_sample, Message::Page(Page::Appearance)),
            entry("home-accent", "Accent color", &accent, dot,
                Message::SearchResult(crate::settings::navigation::ACCENT_COLOR)),
        ];
        if side || self.content_width() < 500. {
            column::with_children(controls).spacing(8).into()
        } else {
            row::with_children(controls).spacing(10).into()
        }
    }

    /// The bars as Home draws them: the live editor drafts.
    fn home_bars(&self) -> Vec<&PanelDraft> {
        PanelKind::ALL
            .into_iter()
            .filter_map(|kind| self.desktop.draft(kind))
            .collect()
    }

    fn effects_on(&self) -> Option<&crate::rain::Preferences> {
        Some(self.wallpaper.effect().unwrap_or(&self.config.rain)).filter(|effect| effect.enabled)
    }

    pub(super) fn home_scene(
        &self,
        height: f32,
        lit: Option<Page>,
        picks: Picks,
    ) -> Element<'_, Message> {
        let candidate = if self.inspection_active() {
            self.home_edit.look.as_ref()
        } else {
            self.home_edit.shown()
        }
        .filter(|_| picks == Picks::Preview);
        let config = candidate.map_or(&self.config, |look| &look.config);
        let accent = if candidate.is_some() { config.palette().accent } else { self.settings_accent() };
        let candidate_image = candidate.and_then(|look| self.inspected_wallpaper().or(look.image.as_ref()));
        let wallpaper = candidate_image.or_else(|| self.home_preview());
        let mut layout = if let Some(wizard) = &self.wizard {
            // The monitor chosen during setup can differ from the one last
            // edited on Home. Compare against its existing assignments.
            let mut baseline = wizard.preview_snapshot().clone();
            let applied = if self.displays.outputs().is_empty() {
                config.on_displays(&baseline.widget_displays)
            } else {
                baseline.widget_displays = self.displays.placements(config);
                self.displays.effective_config(config)
            };
            scene_geometry(baseline, &applied)
        } else {
            let mut layout = scene_geometry(self.placement.preview_snapshot().clone(), config);
            let offsets = if picks == Picks::Select {
                self.placement.home_offsets()
            } else {
                Vec::new()
            };
            for g in &mut layout.widgets {
                if let Some(at) = self.placement.home_position(&g.key, &offsets) {
                    g.position = at;
                }
                if let Some(size) = self.placement.display_size(&g.key) {
                    g.size = size;
                }
            }
            layout
        };
        if picks != Picks::Select {
            super::inspect::on_display(&mut layout, config);
        } else {
            layout
                .widgets
                .retain(|g| Widget::parse(&g.key).is_some_and(|w| self.placement.on_preview(w)));
        }
        let screen_size = layout.screen;
        let bars = candidate.map_or_else(|| self.home_bars(), |look| look.bars.iter().collect());
        let island = bars
            .iter()
            .find(|draft| draft.kind() == PanelKind::Panel && draft.listed())
            .filter(|draft| has_island(draft))
            .copied();
        // A dry widget lens is already visible on the cards. Only atmospheric
        // effects get the weather overlay and its clickable cloud badge.
        let effect = self.effects_on().map(|effect| effect.effect)
            .filter(|effect| *effect != crate::rain::Effect::Lens);
        let window = candidate.and_then(|look| look.window).or_else(||
            self.system_appearance.draft().map(|draft| draft.preview(draft.active_variant())));
        // Only parts drawn in the picture light up in it.
        let lit = lit.filter(|page| match page {
            Page::ActivityIsland => island.is_some(),
            Page::WeatherEffects => effect.is_some(),
            Page::DesktopAppearance | Page::DesktopMotion | Page::General => false,
            Page::DesktopPanel | Page::DesktopDock => bars
                .iter()
                .any(|draft| Some(draft.kind()) == page.bar() && draft.listed()),
            _ => true,
        });
        responsive(move |available| {
            let scale = (available.width.max(1.) / screen_size[0].max(1.))
                .min(available.height.max(1.) / screen_size[1].max(1.));
            let screen = [screen_size[0] * scale, screen_size[1] * scale];
            let mut regions = vec![(Page::DesktopWallpaper, Rectangle::new(Point::ORIGIN, screen.into()))];
            let mut hotspot = |content: Element<'static, Message>,
                           page: Page,
                           id: String,
                           name: String,
                           radius: f32,
                           size: [f32; 2],
                           position: Point|
             -> Element<'static, Message> {
                if picks != Picks::Select {
                    return quiet(container(content).width(size[0]).height(size[1]));
                }
                regions.push((page, Rectangle::new(position, size.into())));
                button::custom(content)
                    .class(super::home::hotspot(accent, radius))
                    .padding(0)
                    .width(size[0])
                    .height(size[1])
                    .id(cosmic::widget::Id::new(id))
                    .name(name)
                    .selected(lit == Some(page))
                    .on_press(Message::HomePart(page))
                    .into()
            };
            let mut layers: Vec<Element<'_, Message>> = vec![
                cosmic::widget::space()
                    .width(screen[0])
                    .height(screen[1])
                    .into(),
            ];
            // Wallpaper: the whole picture; on Home, empty space picks it.
            let backdrop = candidate_image.map(|image| {
                cosmic::widget::image(image.clone()).width(screen[0]).height(screen[1])
                    .content_fit(cosmic::iced::ContentFit::Cover).border_radius(10.).into()
            }).or_else(|| self.home_backdrop(screen).into_iter().next());
            if let Some(backdrop) = backdrop {
                layers.push(if picks != Picks::Select {
                    quiet(backdrop)
                } else {
                    button::custom(backdrop)
                        .class(super::home::hotspot(accent, 10.))
                        .padding(0)
                        .width(screen[0])
                        .height(screen[1])
                        .id(cosmic::widget::Id::new(part_id(Page::DesktopWallpaper)))
                        .name("Wallpaper")
                        .selected(lit == Some(Page::DesktopWallpaper))
                        .on_press(Message::HomePart(Page::DesktopWallpaper))
                        .into()
                });
            }
            let weather = |strength: f32| -> Option<Element<'static, Message>> {
                effect.map(|effect| {
                    quiet(
                        canvas::Canvas::new(Weather { effect, strength })
                            .width(screen[0])
                            .height(screen[1]),
                    )
                })
            };
            layers.extend(weather(0.55));
            // The wallpaper shader caches a scene for each arrangement. Do
            // not create another texture on every pixel of a live drag.
            if !self.placement.dragging() {
                layers.extend(super::profiles::glass_layer(wallpaper, config, &layout, screen));
            }
            // Widgets where they sit on the desktop.
            let mut cards = Vec::new();
            for geometry in &layout.widgets {
                let Some(widget) = Widget::parse(&geometry.key) else {
                    continue;
                };
                if !config.widgets_visible || !config.widget_visible(widget) {
                    continue;
                }
                let size = [geometry.size[0] * scale, geometry.size[1] * scale];
                let at = Point::new(geometry.position[0] * scale, geometry.position[1] * scale);
                cards.push((widget, Rectangle::new(at, size.into())));
            }
            let draw_card = |widget: Widget, size: [f32; 2]| -> Element<'static, Message> {
                if widget == Widget::Clock && candidate.is_none()
                    && let Some(handle) = self.depth_preview.image(true)
                {
                    return cosmic::widget::image(handle.clone())
                        .width(size[0])
                        .height(size[1])
                        .content_fit(cosmic::iced::ContentFit::Fill)
                        .into();
                }
                let pages = config
                    .widget_stacks
                    .iter()
                    .find(|s| s.members.contains(&widget))
                    .map(|s| s.pages_in(&layout, |w| config.widget_visible(w)))
                    .filter(|pages| pages.contains(&widget));
                crate::settings::placement::stacks::thumbnail(
                    widget,
                    size,
                    scale,
                    config,
                    pages.as_deref(),
                )
            };
            // The bars at their real edges.
            let output = layout
                .display
                .as_ref()
                .and_then(|d| d.output.as_deref())
                .or(self.placement.display.as_deref())
                .unwrap_or("");
            let installed = self.desktop.islands.installation.installed();
            let bar_style = if candidate.is_some() {
                super::desktop::paint::Bars::new(config, installed)
            } else {
                super::desktop::paint::Bars::current(config, installed, self.desktop.bar_colors)
            };
            // The sample stays put as the pointer moves. Only the completed
            // drop can change which part of the layout has room for it.
            let mut occupied = Vec::with_capacity(cards.len() + bars.len());
            for (widget, rect) in &cards {
                let mut saved = *rect;
                if let Some(start) = self.home_edit.grab.filter(|g| g.widget == *widget).and_then(|g| g.start) {
                    saved.x = start[0] * scale;
                    saved.y = start[1] * scale;
                }
                occupied.push(saved);
            }
            let bar_scale = super::desktop::preview::bar_scale(
                &bars,
                screen,
                scale,
                occupied.iter().map(|r| (r.position(), [r.width, r.height])),
            );
            let bounds = super::desktop::preview::bar_bands(
                installed,
                &self.desktop.catalog,
                &bars,
                screen,
                bar_scale,
            );
            occupied.extend(
                bounds
                    .iter()
                    .map(|(_, at, size)| Rectangle::new(*at, (*size).into())),
            );
            // Example windows are opt-in on every surface, including Home.
            let space = match picks {
                _ if !self.sample_windows || self.wizard.is_some() => None,
                Picks::Preview | Picks::Current => {
                    sample_window(screen, &occupied).or_else(|| sample_window(screen, &[]))
                }
                Picks::Select => sample_window(screen, &occupied),
            };
            let window = window.filter(|_| space.is_some());
            let window_rect = space.unwrap_or_else(|| Rectangle::new(Point::ORIGIN, screen.into()));
            let window_size = [window_rect.width, window_rect.height];
            let draw_window = || -> Option<Element<'static, Message>> {
                window.map(|preview| schematic_window(preview, window_size))
            };
            for (widget, rect) in &cards {
                let size = [rect.width, rect.height];
                layers.push(
                    pin(hotspot(
                        draw_card(*widget, size),
                        crate::settings::navigation::widget_page(*widget),
                        format!("home-part-widget-{}", widget.key()),
                        format!("Edit {}", widget.title()),
                        6.,
                        size,
                        rect.position(),
                    ))
                    .position(rect.position())
                    .into(),
                );
            }
            if let Some(drawn) = draw_window() {
                layers.push(
                    pin(hotspot(
                        drawn,
                        Page::DesktopWindows,
                        part_id(Page::DesktopWindows),
                        "Windows".into(),
                        6.,
                        window_size,
                        window_rect.position(),
                    ))
                    .position(window_rect.position())
                    .into(),
                );
            }
            let bar_rect = |draft: &PanelDraft| {
                let (_, at, size) = bounds.iter()
                    .find(|(kind, _, _)| *kind == draft.kind())
                    .expect("listed bar has bounds");
                let anchor = draft.anchor().known().copied().unwrap_or(Anchor::Bottom);
                (anchor, Rectangle::new(*at, (*size).into()))
            };
            let drawn_bars = super::desktop::preview::bars_on_output(
                bar_style,
                bars.clone(),
                &self.desktop.catalog,
                None,
                screen,
                bar_scale,
                accent,
                &|_| None,
                output,
            );
            layers.extend(drawn_bars.layers);
            layers.extend(super::desktop::preview::edge_handle(
                config,
                &self.displays,
                layout.display.as_ref().and_then(|d| d.output.as_deref()),
                screen,
                scale,
            ));
            // Each bar picks its own page, under a named, focusable spot.
            for draft in bars.iter().filter(|draft| draft.listed()) {
                let page = Page::of_bar(draft.kind());
                let rect = bar_rect(draft).1;
                let size = [rect.width.max(8.), rect.height.max(8.)];
                layers.push(
                    pin(hotspot(
                        cosmic::iced::widget::space().width(size[0]).height(size[1]).into(),
                        page,
                        part_id(page),
                        page.nav_title().into(),
                        rect.height.min(rect.width) / 2.,
                        size,
                        rect.position(),
                    ))
                    .position(rect.position())
                    .into(),
                );
            }
            // Position the hotspot over the drawn applet, even if its section has moved.
            let island_rect = island.and(drawn_bars.activity);
            if let Some(rect) = island_rect {
                let size = [rect.width, rect.height];
                layers.push(
                    pin(hotspot(
                        cosmic::iced::widget::space()
                            .width(size[0])
                            .height(size[1])
                            .into(),
                        Page::ActivityIsland,
                        part_id(Page::ActivityIsland),
                        "Activity Island".into(),
                        rect.height.min(rect.width) / 2.,
                        size,
                        rect.position(),
                    ))
                    .position(rect.position())
                    .into(),
                );
            }
            // The effect over everything, with a badge to pick it by.
            let top_inset = bars
                .iter()
                .filter(|draft| draft.listed())
                .map(|draft| bar_rect(draft))
                .filter(|(anchor, _)| *anchor == Anchor::Top)
                .map(|(_, rect)| rect.y + rect.height)
                .fold(0., f32::max);
            let badge = (screen[1] * 0.085).clamp(22., 34.);
            let badge_rect = Rectangle::new(
                Point::new(
                    screen[0] - badge - screen[0] * 0.025,
                    top_inset + screen[1] * 0.04,
                ),
                [badge, badge].into(),
            );
            let draw_badge = || -> Element<'static, Message> {
                container(
                    icon::from_name(Page::WeatherEffects.nav_icon())
                        .size((badge * 0.55) as u16)
                        .icon(),
                )
                .width(badge)
                .height(badge)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .class(cosmic::theme::Container::custom(|_| {
                    cosmic::iced::widget::container::Style {
                        icon_color: Some(Color::WHITE),
                        background: Some(Background::Color(Color::from_rgba(
                            0.05, 0.07, 0.09, 0.72,
                        ))),
                        border: Border {
                            radius: 999.0.into(),
                            color: Color::from_rgba(1., 1., 1., 0.18),
                            width: 1.,
                        },
                        ..Default::default()
                    }
                }))
                .into()
            };
            if effect.is_some() {
                layers.push(
                    pin(hotspot(
                        draw_badge(),
                        Page::WeatherEffects,
                        part_id(Page::WeatherEffects),
                        "Weather effects".into(),
                        badge / 2.,
                        [badge, badge],
                        badge_rect.position(),
                    ))
                    .position(badge_rect.position())
                    .into(),
                );
            }
            // The chosen part: everything else dims, it is redrawn above the
            // dimming with an accent ring and its name.
            let bar_of = |kind: PanelKind| {
                bars.iter()
                    .find(|draft| draft.kind() == kind && draft.listed())
                    .copied()
            };
            let lit_bar = |kind: PanelKind| -> Vec<Element<'static, Message>> {
                bar_of(kind)
                    .map(|draft| {
                        super::desktop::preview::bars_on_output(
                            bar_style,
                            vec![draft],
                            &self.desktop.catalog,
                            Some(kind),
                            screen,
                            bar_scale,
                            accent,
                            &|_| None,
                            output,
                        )
                        .layers
                        .into_iter()
                        .map(quiet)
                        .collect()
                    })
                    .unwrap_or_default()
            };
            let bar_box = |kind: PanelKind| bar_of(kind).map(|d| bar_rect(d).1);
            let lit_card = |widget: Widget, rect: Rectangle| -> Element<'static, Message> {
                pin(quiet(draw_card(widget, [rect.width, rect.height])))
                    .position(rect.position())
                    .into()
            };
            let lit_window = || -> Option<Element<'static, Message>> {
                draw_window().map(|drawn| {
                    pin(quiet(drawn))
                        .position(window_rect.position())
                        .into()
                })
            };
            let shade = |alpha: f32| veil(screen, Color::from_rgba(0., 0., 0., alpha));
            match lit {
                Some(page) if picks == Picks::Select => {
                    if let Some((_, rect)) = regions.iter().rev().find(|(target, _)| *target == page) {
                        let target = if page == Page::DesktopWallpaper {
                            Rectangle::new(Point::new(screen[0] * 0.5, screen[1] - 24.), [0., 0.].into())
                        } else { *rect };
                        if self.home_edit.grab.is_some() { layers.extend(ring(target, accent, 6.)); }
                        layers.push(tag(page.nav_title(), target, screen, accent));
                    }
                }
                Some(Page::DesktopWallpaper) => {
                    // The picture itself comes forward, the parts stay hinted.
                    if let Some(handle) = self.home_preview() {
                        layers.push(quiet(
                            cosmic::widget::image(handle.clone())
                                .width(screen[0])
                                .height(screen[1])
                                .content_fit(cosmic::iced::ContentFit::Cover)
                                .border_radius(10.)
                                .opacity(0.78),
                        ));
                    } else {
                        layers.push(shade(0.3));
                    }
                    layers.extend(ring(
                        Rectangle::new(Point::ORIGIN, screen.into()),
                        accent,
                        10.,
                    ));
                    layers.push(tag(
                        "Wallpaper",
                        Rectangle::new(
                            Point::new(screen[0] / 2., screen[1] * 0.5),
                            [0., 0.].into(),
                        ),
                        screen,
                        accent,
                    ));
                }
                Some(Page::Overview) => {
                    layers.push(shade(0.42));
                    let mut union: Option<Rectangle> = None;
                    for (widget, rect) in &cards {
                        layers.push(lit_card(*widget, *rect));
                        layers.extend(ring(*rect, accent, 6.));
                        union = Some(union.map_or(*rect, |u| u.union(rect)));
                    }
                    if let Some(union) = union {
                        layers.push(tag("Widgets", union, screen, accent));
                    }
                }
                Some(Page::DesktopWindows) if window.is_some() => {
                    layers.push(shade(0.42));
                    layers.extend(lit_window());
                    layers.extend(ring(window_rect, accent, 6.));
                    layers.push(tag("Windows", window_rect, screen, accent));
                }
                Some(page @ (Page::DesktopPanel | Page::DesktopDock)) => {
                    let kind = page.bar().unwrap_or(PanelKind::Panel);
                    layers.push(shade(0.42));
                    layers.extend(lit_bar(kind));
                    if let Some(rect) = bar_box(kind) {
                        layers.extend(ring(rect, accent, rect.height.min(rect.width) / 2.));
                        layers.push(tag(page.title(), rect, screen, accent));
                    }
                }
                Some(Page::ActivityIsland) => {
                    layers.push(shade(0.42));
                    if let Some(rect) = island_rect {
                        layers.extend(lit_bar(PanelKind::Panel));
                        layers.extend(ring(rect, accent, rect.height.min(rect.width) / 2.));
                        layers.push(tag("Activity Island", rect, screen, accent));
                    }
                }
                Some(Page::WeatherEffects) => {
                    layers.push(shade(0.18));
                    layers.extend(weather(0.95));
                    layers.extend(ring(badge_rect, accent, badge / 2.));
                    layers.push(tag("Weather effects", badge_rect, screen, accent));
                }
                Some(Page::Themes) => {
                    // Appearance styles all the chrome: bars, island, window
                    // and widget cards light together.
                    layers.push(shade(0.24));
                    for (widget, rect) in &cards {
                        layers.push(lit_card(*widget, *rect));
                        layers.extend(ring(*rect, accent, 6.));
                    }
                    if window.is_some() {
                        layers.extend(lit_window());
                        layers.extend(ring(window_rect, accent, 6.));
                    }
                    for kind in PanelKind::ALL {
                        layers.extend(lit_bar(kind));
                        if let Some(rect) = bar_box(kind) {
                            layers.extend(ring(rect, accent, rect.height.min(rect.width) / 2.));
                        }
                    }
                    layers.push(tag("Appearance", window_rect, screen, accent));
                }
                _ => {}
            }
            let scene = stack(layers).width(screen[0]).height(screen[1]).clip(true).into();
            let scene = if picks == Picks::Select {
                super::activate::interactive(scene, Map { regions, scale, hover: self.home_part,
                    grabbed: self.home_edit.grab.is_some() })
            } else { scene };
            container(scene)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .into()
        })
        .width(Length::Fill)
        .height(height)
        .into()
    }

    fn home_compare(&self, id: &'static str, width: f32) -> Element<'_, Message> {
        let compact = width < 520.;
        let before = self.home_edit.comparing;
        let compare = hold_compare(before, "home-compare", "home-compare-target", |on| {
            Message::HomeEdit(Input::Hold(on))
        });
        let controls = row::with_children(vec![
            button::text("Cancel")
                .padding([6, 8])
                .id("home-cancel".into())
                .on_press(Message::HomeEdit(Input::Close))
                .into(),
            compare,
            button::standard(if self.setup_kept {
                "Resume setup"
            } else {
                "Choose widgets"
            })
            .padding([6, 10])
            .id("home-choose-widgets".into())
            .on_press_maybe(
                (!before && !self.native_busy)
                    .then_some(Message::HomeEdit(Input::ChooseWidgets(id))),
            )
            .into(),
            button::suggested(if compact { "Review" } else { "Review changes" })
                .id("home-review".into())
                .on_press(Message::TryPreset(id))
                .into(),
        ])
        .spacing(if compact { 5 } else { 8 })
        .align_y(Alignment::Center)
        .wrap()
        .vertical_spacing(6);
        container(controls).center_x(Length::Fill).into()
    }

    /// How a part is set now, in a few words.
    pub(in crate::settings) fn part_state(&self, page: Page) -> String {
        let config = &self.config;
        let bar = |kind: PanelKind| -> String {
            let Some(draft) = self.desktop.draft(kind) else {
                return "Reading…".into();
            };
            if !draft.listed() {
                return "Off".into();
            }
            let anchor = draft.anchor().known().copied();
            let edge = anchor.map(|anchor| anchor.title()).unwrap_or("Custom");
            // The words the bar's own page uses for its Shape and Floating.
            // Islands always float, so that says it all.
            let islands = draft
                .islands()
                .known()
                .is_some_and(|islands| islands.enabled);
            let shape = if islands {
                "Islands"
            } else if !draft.extend().known().copied().unwrap_or(true) {
                "Compact"
            } else if anchor.is_none_or(|anchor| anchor.horizontal()) {
                "Full width"
            } else {
                "Full height"
            };
            if !islands && draft.floating().known().copied().unwrap_or(false) {
                format!("{edge} · {shape} · Floating")
            } else {
                format!("{edge} · {shape}")
            }
        };
        match page {
            Page::DesktopWallpaper => match self.wallpaper.current() {
                Some(crate::desktop::wallpaper::BgSource::Color(_)) => "A solid color".into(),
                Some(source @ crate::desktop::wallpaper::BgSource::Path(path)) => self
                    .wallpaper
                    .tiles()
                    .iter()
                    .find(|tile| tile.source(self.wallpaper.bundled_dir()) == *source)
                    .map(|tile| tile.label.clone())
                    .or_else(|| {
                        path.file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                    })
                    .unwrap_or_else(|| "A picture".into()),
                None => "Your desktop picture".into(),
            },
            Page::WeatherEffects => match self.effects_on() {
                None => "Off".into(),
                Some(effect) if effect.weather => "Match the weather".into(),
                Some(effect) => {
                    use crate::rain::Effect;
                    match effect.effect {
                        Effect::Rain => "Rain",
                        Effect::Lens => "Liquid lens",
                        Effect::Snow => "Snow",
                        Effect::Fog => "Fog",
                        Effect::Clouds => "Cloud shadows",
                    }
                    .into()
                }
            },
            Page::Overview => {
                let shown = Widget::ALL
                    .iter()
                    .filter(|widget| config.widget_visible(**widget))
                    .count();
                if !config.widgets_visible {
                    "Hidden".into()
                } else if self.widgets_stopped() {
                    format!("Stopped · {shown} selected")
                } else if !self.service_known {
                    format!("{shown} selected")
                } else if shown == 1 {
                    "1 on the desktop".into()
                } else {
                    format!("{shown} on the desktop")
                }
            }
            Page::DesktopPanel => bar(PanelKind::Panel),
            Page::DesktopDock => bar(PanelKind::Dock),
            Page::ActivityIsland => {
                let on = self
                    .desktop
                    .draft(PanelKind::Panel)
                    .is_some_and(|draft| draft.listed() && has_island(draft));
                if !on {
                    "Not on the panel".into()
                } else if config.activity_island.style
                    == crate::activity_island::preferences::IslandStyle::Dark
                {
                    "On · dark".into()
                } else {
                    "On · follows the theme".into()
                }
            }
            Page::Themes => match self.system_appearance.draft().map(|d| d.mode()) {
                Some(crate::desktop::panels::Setting::Known(mode)) => match mode {
                    crate::desktop::appearance::SystemMode::Light => "Light mode".into(),
                    crate::desktop::appearance::SystemMode::Dark => "Dark mode".into(),
                    crate::desktop::appearance::SystemMode::Automatic => {
                        "Light by day, dark at night".into()
                    }
                },
                _ => "Colors, glass and fonts".into(),
            },
            Page::DesktopAppearance => {
                use crate::desktop::appearance::FontRole;
                let editor = &self.system_appearance;
                let draft = editor.draft();
                let font = draft.and_then(|d| {
                    d.font(FontRole::Interface)
                        .known()
                        .map(|f| f.family.clone())
                });
                let icons = draft
                    .and_then(|d| d.icon_theme().known().cloned())
                    .map(|id| {
                        editor
                            .icons
                            .themes
                            .iter()
                            .find(|theme| theme.id == id)
                            .map_or(id, |theme| theme.name.clone())
                    });
                match (font, icons) {
                    (Some(font), Some(icons)) => format!("{font} · {icons}"),
                    (Some(one), None) | (None, Some(one)) => one,
                    (None, None) => "Fonts and icon theme".into(),
                }
            }
            Page::DesktopWindows => match self
                .windows
                .draft()
                .map(|draft| draft.value(crate::desktop::windows::Behavior::Autotile))
            {
                Some(crate::desktop::panels::Setting::Known(crate::desktop::windows::Choice::Flag(
                    true,
                ))) => "Tiling on".into(),
                Some(crate::desktop::panels::Setting::Known(_)) => "Floating windows".into(),
                _ => "Tiling, focus and gaps".into(),
            },
            Page::DesktopMotion => match self.motion.shown() {
                Some(true) => "Full motion".into(),
                Some(false) => "Reduced motion".into(),
                None => "Motion and readability".into(),
            },
            Page::DesktopProfiles => {
                use crate::settings::profiles::Selection;
                let editor = &self.profiles;
                let name = match editor.last_applied() {
                    Some(Selection::Preset(id)) => editor
                        .presets()
                        .iter()
                        .find(|preset| preset.id == id)
                        .map(|preset| preset.profile.name.clone()),
                    Some(Selection::Saved(id)) => editor.library().ok().and_then(|entries| {
                        entries
                            .iter()
                            .find(|entry| entry.id == id)
                            .and_then(|entry| entry.profile.as_ref().ok())
                            .map(|profile| profile.name.clone())
                    }),
                    _ => None,
                };
                name.map_or_else(
                    || "A whole new desktop in one go".into(),
                    |name| format!("Last applied: {name}"),
                )
            }
            Page::General => format!("Version {}", env!("CARGO_PKG_VERSION")),
            _ => String::new(),
        }
    }
}
