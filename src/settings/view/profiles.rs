//! Setup studio: compare the captured desktop with a local candidate, review
//! the planner’s included domains, and manage the portable setup library.
//! Scene objects only navigate; Apply and Cancel use the existing editor.
use super::desktop::{ERROR, WARN, banner, line, unreadable_banner};
use super::pages::section;
use super::system_appearance::{color, fill};
use super::*;
use crate::desktop::appearance::Preview;
use crate::desktop::profiles::{Domain, Preset, ProfilePlan};
use crate::drawer::Widget;
use crate::settings::profiles::{Message as Edit, NameAction, Selection, name_id};
use cosmic::Apply;
use cosmic::iced::Point;
use cosmic::iced::widget::{pin, stack};
use cosmic::widget::responsive;

#[cfg(test)]
mod cover_capture;
mod discovery;
mod glass;
pub(super) use glass::{Strip, card_layer, clock_layer, glass_layer};
mod library;
pub(super) use library::palette as profile_palette;
mod looks;
mod visual;
/// Reasons shown before the rest is counted.
mod mix;
mod packages;
mod studio;

const SHORT: usize = 3;

fn edit(message: Edit) -> Message {
    Message::Profiles(message)
}

/// Show the actual side and distribution of the widgets without having to
/// decode the wallpaper a second time or put private content on a button.
fn layout_picture(
    screen: [f32; 2],
    widgets: impl Iterator<Item = ([f32; 2], [f32; 2])>,
    accent: Color,
    groups: bool,
) -> Element<'static, Message> {
    let rect = |x: f32, y: f32, w: f32, h: f32, ink| {
        pin(fill(
            cosmic::widget::space().into(),
            ink,
            Color::TRANSPARENT,
            0.,
            1.5,
        )
        .width(w)
        .height(h))
        .position(Point::new(x, y))
        .into()
    };
    let mut layers = vec![
        fill(
            cosmic::widget::space().into(),
            Color::from_rgba(0., 0., 0., 0.22),
            Color { a: 0.42, ..accent },
            1.,
            4.,
        )
        .width(38)
        .height(24)
        .into(),
    ];
    if groups {
        for (x, w) in [(10., 4.), (15., 8.), (24., 4.)] {
            layers.push(rect(x, 2., w, 2., accent));
        }
    }
    if crate::layout::valid_size(screen) {
        for ([x, y], [w, h]) in widgets {
            let width = (30. * w / screen[0]).clamp(4., 30.);
            let height = (14. * h / screen[1]).clamp(3., 14.);
            layers.push(rect(
                4. + (30. * x / screen[0]).clamp(0., 30. - width),
                6. + (14. * y / screen[1]).clamp(0., 14. - height),
                width,
                height,
                accent,
            ));
        }
    }
    stack(layers).width(38).height(24).into()
}

/// A selectable tile: a quiet outline, or the accent when selected.
pub(super) fn tile_style(selected: bool, _accent: Color) -> cosmic::theme::Button {
    tactile_button(move |theme, focused| {
        let component = &theme.current_container().component;
        cosmic::widget::button::Style {
            background: Some(Background::Color(component.base.into())),
            border_color: if selected {
                theme.cosmic().accent.base.into()
            } else {
                component.divider.into()
            },
            border_width: if selected { 2. } else { 1. },
            border_radius: theme.cosmic().corner_radii.radius_s.into(),
            outline_width: if focused { 2. } else { 0. },
            outline_color: theme.cosmic().accent.base.into(),
            ..Default::default()
        }
    })
}

/// The bundled wallpaper a starter look shows, by palette name.
pub(in crate::settings) fn bundled_name(profile: &crate::desktop::profiles::Profile) -> Option<&str> {
    match profile
        .wallpaper
        .as_ref()?
        .background
        .as_ref()?
        .source
        .as_ref()?
    {
        crate::desktop::profiles::SourceLook::Bundled(name) => Some(name),
        _ => None,
    }
}
mod images;
pub(super) fn starter_cover(id: &str) -> Option<cosmic::widget::image::Handle> {
    images::starter_cover(id)
}
/// A look's tile when Halcyon's pictures aren't installed.
pub(in crate::settings) const PICTURE_MISSING: &str = "Picture not installed";
pub(super) fn look_image(id: &str) -> Option<cosmic::widget::image::Handle> {
    images::look(id)
}
pub(in crate::settings) fn bundled_handle(name: &str) -> Option<cosmic::widget::image::Handle> {
    images::bundled(name)
}
pub(super) fn comparison_image(name: &str) -> Option<cosmic::widget::image::Handle> {
    images::comparison(name)
}

/// Resolve the native Light or Dark bar variant for a self-contained look
/// illustration. Keep the saved variant so COSMIC also selects the right
/// applet foreground, including after a day/night switch.
pub(in crate::settings) fn preview_bar_color(
    bar: &mut crate::desktop::panels::PanelDraft,
    profile: &crate::desktop::profiles::Profile,
) {
    use crate::desktop::appearance::{ColorRole, ThemeVariant};
    use crate::desktop::panels::Background;
    let variant = match bar.background().known() {
        Some(Background::Light) => ThemeVariant::Light,
        Some(Background::Dark) => ThemeVariant::Dark,
        _ => return,
    };
    if let Some(color) = profile
        .appearance
        .as_ref()
        .and_then(|appearance| appearance.variant(variant))
        .and_then(|values| values.background.as_ref())
        .and_then(|choice| choice.color(ColorRole::Background).ok().flatten())
    {
        bar.set_background(Background::Color([color.red, color.green, color.blue]));
    }
}

/// Pure preset projection for the chooser. Sparse records retain unmentioned settings.
pub(in crate::settings) fn preset_config(config: &Config, preset: &Preset) -> Config {
    fn merge(base: &mut serde_json::Value, patch: &serde_json::Value) {
        if let (Some(base), Some(patch)) = (base.as_object_mut(), patch.as_object()) {
            for (key, value) in patch {
                merge(
                    base.entry(key.clone()).or_insert(serde_json::Value::Null),
                    value,
                );
            }
        } else {
            *base = patch.clone();
        }
    }
    let mut value = serde_json::to_value(config).expect("config serializes");
    for patch in [&preset.profile.widget_style, &preset.profile.widget_layout]
        .into_iter()
        .flatten()
    {
        merge(&mut value, patch);
    }
    let mut result: Config =
        serde_json::from_value(value).expect("built-in preset config is valid");
    result.desktop_palette = config.desktop_palette;
    result
}

/// Recover the comparison baseline from the same observation as the candidate.
/// Reversing only planned fields keeps system defaults and unrelated values.
/// This is a view projection, never an Undo or a write to the desktop.
pub(in crate::settings) fn comparison_current(
    candidate: &crate::settings::profiles::Preview,
    plan: Option<&ProfilePlan>,
) -> crate::settings::profiles::Preview {
    let Some(plan) = plan else {
        return candidate.clone();
    };
    comparison_from_patches(candidate, plan.patch(), plan.widget_patch())
}

fn comparison_from_patches(
    candidate: &crate::settings::profiles::Preview,
    native: &crate::desktop::store::DesktopPatch,
    widgets: &crate::desktop::store::widget::WidgetPatch,
) -> crate::settings::profiles::Preview {
    use crate::desktop::store::widget;
    let mut current = candidate.clone();
    current.bars = current
        .bars
        .into_iter()
        .map(|bar| {
            crate::desktop::panels::PanelDraft::from_snapshot(
                bar.kind(),
                original_snapshot(bar.into_snapshot(), native),
            )
        })
        .collect();
    current.appearance = current.appearance.map(|appearance| {
        crate::desktop::appearance::AppearanceDraft::from_snapshot(original_snapshot(
            appearance.into_snapshot(),
            native,
        ))
    });
    current.icons = current.icons_now.clone();
    current.desktop_icons = current.desktop_icons.map(|icons| {
        crate::desktop::desktop_icons::DesktopIconsDraft::from_snapshot(original_snapshot(
            icons.into_snapshot(),
            native,
        ))
    });
    current.windows = current.windows.map(|windows| {
        crate::desktop::windows::WindowsDraft::from_snapshot(original_snapshot(
            windows.into_snapshot(),
            native,
        ))
    });
    current.config = current.config.and_then(|config| {
        let mut value = serde_json::to_value(&config).ok()?;
        for (pointer, entry) in widgets.changes() {
            widget::put(&mut value, pointer, entry.original.clone()).ok()?;
        }
        let mut restored: Config = serde_json::from_value(value).ok()?;
        restored.desktop_palette = config.desktop_palette;
        Some(restored)
    });
    current
}

fn original_snapshot(
    mut snapshot: crate::desktop::store::Snapshot,
    native: &crate::desktop::store::DesktopPatch,
) -> crate::desktop::store::Snapshot {
    for (key, entry) in native.iter() {
        if let Some(observed) = snapshot.entry(key).cloned() {
            snapshot.insert(
                key.clone(),
                crate::desktop::store::KeyEntry {
                    user: entry.original.clone(),
                    system: observed.system,
                },
            );
        }
    }
    snapshot
}

/// A new candidate may remove custom sizes from the currently shown layout.
/// Start from the cached natural sizes so removal means automatic again.
pub(in crate::settings) fn scene_geometry(
    mut snapshot: crate::layout_state::Snapshot,
    config: &Config,
) -> crate::layout_state::Snapshot {
    for widget in &mut snapshot.widgets {
        if let Some(natural) = widget.natural_size {
            widget.size = natural;
        }
    }
    crate::layout_state::project(snapshot, config)
}

fn domain_hint(domain: Domain) -> &'static str {
    match domain {
        Domain::Appearance => "Native colors, fonts and window appearance",
        Domain::Wallpaper => "Backgrounds and any saved local display arrangement",
        Domain::Dock => "Dock appearance, behavior and saved contents",
        Domain::Panel => "Panel appearance, behavior and saved contents",
        Domain::Windows => "Tiling, focus and window controls",
        Domain::Workspaces => "Workspace behavior",
        Domain::DesktopIcons => "Desktop icon preferences",
        Domain::WidgetStyle => "Widget colors, typography and surface styling",
        Domain::WidgetLayout => "Replaces visible widgets and saved positions; your content stays",
    }
}

/// One reason per line (they are sentences), the first few and a count of
/// the rest, which the details list in full.
fn reasons(lines: &[String]) -> String {
    let mut text = lines[..lines.len().min(SHORT)].join("\n");
    if lines.len() > SHORT {
        text.push_str(&format!("\n+{} more in the details", lines.len() - SHORT));
    }
    text
}

/// A review can be as narrow as 248 px. Give the explanation the full
/// width and allow the actions to flow underneath it.
fn review_warning<'a>(
    message: impl Into<String>,
    actions: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut rows = vec![label(message, 13., WARN)];
    if !actions.is_empty() {
        rows.push(row::with_children(actions).spacing(8).wrap().into());
    }
    frame(
        column::with_children(rows)
            .spacing(10)
            .width(Length::Fill)
            .into(),
        Color { a: 0.10, ..WARN },
        Color { a: 0.35, ..WARN },
        12,
    )
}

/// A private-data-free desktop miniature. Render at the original logical
/// dimensions before scaling, so responsive controls and artwork fit.
pub(in crate::settings) fn card<'a>(
    widget: Widget,
    size: [f32; 2],
    config: &Config,
    scale: f32,
) -> Element<'a, Message> {
    card_at(widget, size, config, scale, None)
}

pub(in crate::settings) fn card_at<'a>(
    widget: Widget,
    size: [f32; 2],
    config: &Config,
    scale: f32,
    now: Option<chrono::DateTime<chrono::Local>>,
) -> Element<'a, Message> {
    let _card = crate::widget_style::for_card(widget);
    let scale = if scale.is_finite() && scale > 0. {
        scale
    } else {
        1.
    };
    if matches!(
        widget,
        Widget::Calendar | Widget::Devbox | Widget::Music | Widget::Focus
    ) && let Some(recipe) =
        crate::recipes::Kind::from_widget(widget).and_then(|kind| config.recipes.get(kind))
    {
        let source = [(size[0] / scale).max(1.), (size[1] / scale).max(1.)];
        return super::sample::thumbnail(
            crate::app::settings_recipe_preview_at(
                config,
                recipe,
                false,
                source,
                now.unwrap_or_else(chrono::Local::now),
            )
            .map(|_| Message::Preview),
            source,
            size,
        );
    }
    let source = crate::widget_presentation::viewport(
        [size[0] / scale, size[1] / scale],
        match widget {
            Widget::Clock | Widget::Weather => crate::widget_presentation::metrics(widget).natural,
            _ => crate::layout::minimum_size(widget),
        },
    );
    if widget == Widget::Calendar {
        let sample = crate::app::settings_calendar_preview_at(
            config,
            source[1],
            now.unwrap_or_else(chrono::Local::now),
        );
        return super::sample::thumbnail(sample.map(|_| Message::Preview), source, size);
    }
    if widget == Widget::Devbox {
        let sample = crate::app::settings_devbox_preview_at(config, source[1]);
        return super::sample::thumbnail(sample.map(|_| Message::Preview), source, size);
    }
    if let Some(card) = super::sample::example_tool(widget, config, source) {
        return super::sample::thumbnail(card, source, size);
    }
    if matches!(widget, Widget::Clock | Widget::Weather) {
        let preview = match (widget, now) {
            (Widget::Clock, Some(now)) => {
                crate::app::settings_clock_preview_at(config, source, now.naive_local())
            }
            (Widget::Clock, None) => crate::app::settings_clock_preview(config, source),
            (_, Some(now)) => crate::app::settings_weather_preview_at(config, source, now),
            (_, None) => crate::app::settings_weather_preview_sized(config, source),
        }
        .map(|_| Message::Preview);
        return super::sample::thumbnail(preview, source, size);
    }
    // At a glance can keep its own background under a widget style.
    debug_assert_eq!(widget, Widget::Glance);
    let transparent = !config.glance_panel();
    let palette = if transparent {
        config.wallpaper_palette()
    } else {
        config.palette()
    };
    let style = &config.appearance;
    // The style's border width and shadow, scaled to the miniature.
    let edge = {
        let _style = crate::widget_style::scope(config);
        crate::widget_style::edge(Palette {
            background: if transparent {
                Color::TRANSPARENT
            } else {
                palette.background
            },
            ..palette
        })
    };
    let background = if transparent {
        Color::TRANSPARENT
    } else if config.appearance.family.is_none() {
        Color {
            a: if style.contrast_assist {
                palette
                    .background
                    .a
                    .max(config.glance.opacity as f32 / 100.)
            } else {
                config.glance.opacity as f32 / 100.
            },
            ..palette.background
        }
    } else {
        palette.background
    };
    let border = Color {
        a: if transparent {
            0.
        } else {
            f32::from(style.border_opacity.min(50)) / 100.
        },
        ..palette.accent
    };
    let radius = (f32::from(style.corner_radius) * scale)
        .max(0.)
        .min((size[1] / 3.).max(0.));
    let temperature = format!("{:.0}°", config.weather.degrees(21.).round());
    let temperature_line = format!("{temperature} · Partly cloudy");
    let (title, detail) = if config.glance.show_clock {
        (
            "09:41",
            if config.glance.show_weather {
                temperature_line.as_str()
            } else if config.glance.show_calendar {
                "10:00 Design review"
            } else if config.clock.show_date {
                "Monday, 19 October"
            } else {
                ""
            },
        )
    } else if config.glance.show_weather {
        (temperature.as_str(), "Partly cloudy")
    } else {
        ("Today", "10:00 Design review")
    };
    let main_size = (52. * scale).clamp(4., 32.);
    let secondary_size = (26. * scale).clamp(3.8, 14.);
    let pad = (18. * scale).clamp(1., 12.);
    let font = config
        .theme_roles()
        .map_or(cosmic::iced::Font::DEFAULT, |r| r.clock);
    let gap = (6. * scale).max(1.);
    let used = main_size * 1.25;
    let available = (size[1] - pad * 2.).max(0.);
    let mut content = vec![
        text::body(title.to_string())
            .size(main_size)
            .line_height(1.25)
            .font(font)
            .class(cosmic::theme::Text::Color(palette.foreground))
            .into(),
    ];
    if available >= used + gap + secondary_size * 1.25 {
        content.push(line(detail.to_string(), secondary_size, palette.muted));
    }
    container(column::with_children(content).spacing(gap))
        .width(size[0].max(1.))
        .height(size[1].max(1.))
        .padding(pad)
        .clip(true)
        .class(cosmic::theme::Container::custom(move |_| {
            cosmic::iced::widget::container::Style {
                background: Some(Background::Color(background)),
                border: Border {
                    color: border,
                    width: if transparent {
                        1.
                    } else {
                        (edge.0 * scale * 2.).max(1.)
                    },
                    radius: radius.into(),
                },
                shadow: cosmic::iced::Shadow {
                    blur_radius: edge.1.blur_radius * scale,
                    offset: edge.1.offset * scale,
                    ..edge.1
                },
                ..Default::default()
            }
        }))
        .into()
}

/// A miniature Files window, rendered in the candidate window palette.
pub(super) fn schematic_window<'a>(preview: Preview, size: [f32; 2]) -> Element<'a, Message> {
    schematic_window_with(preview, size, 3)
}

pub(super) fn schematic_window_with<'a>(
    preview: Preview,
    size: [f32; 2],
    buttons: usize,
) -> Element<'a, Message> {
    window_sample(preview, size, [buttons >= 3, buttons >= 2], SampleApp::Files)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SampleApp {
    Files,
    Notes,
    Photos,
}

pub(super) fn window_sample<'a>(
    preview: Preview,
    [width, height]: [f32; 2],
    title_controls: [bool; 2],
    app: SampleApp,
) -> Element<'a, Message> {
    let pad = (width * 0.04).clamp(2., 8.);
    let ink = color(preview.on_background);
    let accent = color(preview.accent);
    let title_ink = color(preview.on_primary);
    let glyph = |name, size, tone| {
        icon::from_name(name).symbolic(true).size(size).icon()
            .class(cosmic::theme::Svg::custom(move |_| {
                cosmic::iced::widget::svg::Style { color: Some(tone) }
            })).into()
    };
    let icon_size = (height * 0.12).clamp(6., 14.) as u16;
    let (name, symbol) = match app {
        SampleApp::Files => ("Files", "folder-symbolic"),
        SampleApp::Notes => ("Notes", "text-x-generic-symbolic"),
        SampleApp::Photos => ("Photos", "image-x-generic-symbolic"),
    };
    let mut header = vec![glyph(symbol, icon_size, title_ink)];
    if width >= 86. {
        header.push(line(name, 10., title_ink));
    }
    header.push(cosmic::widget::space().width(Length::Fill).into());
    if width >= 105. {
        for (name, visible) in ["window-minimize-symbolic", "window-maximize-symbolic"]
            .into_iter().zip(title_controls)
        {
            if visible {
                header.push(glyph(name, icon_size.min(10), title_ink));
            }
        }
    }
    header.push(glyph("window-close-symbolic", icon_size.min(10), title_ink));
    let radius = preview.radius_m.min(width.min(height) * 0.12);
    let header_color = color(preview.primary);
    let header = container(row::with_children(header).spacing(3).align_y(Alignment::Center))
        .class(cosmic::theme::Container::custom(move |_| cosmic::iced::widget::container::Style {
            background: Some(header_color.into()),
            border: Border { radius: cosmic::iced::border::top(radius), ..Default::default() },
            ..Default::default()
        }))
        .padding([2., pad])
        .width(Length::Fill);
    let mut body = Vec::new();
    if app == SampleApp::Photos {
        let h = (height - 22. - 1.3 * pad).clamp(10., 75.);
        let thumbs = ["halcyon-calm", "halcyon-paper", "halcyon-evening"]
            .into_iter().filter_map(bundled_handle).map(|image| {
                super::gallery::cover(image, Length::FillPortion(1), h, 4.)
            });
        body.push(row::with_children(thumbs).spacing(5).width(Length::Fill).into());
    } else if app == SampleApp::Notes {
        for (fraction, tone) in [(0.52, accent), (0.83, ink), (0.70, ink), (0.42, ink)]
            .into_iter().take(if height < 54. { 2 } else { 4 }) {
            let tone = Color {
                a: tone.a * 0.55,
                ..tone
            };
            body.push(
                fill(
                    cosmic::widget::space().into(),
                    tone,
                    Color::TRANSPARENT,
                    0.,
                    1.,
                )
                .width(((width - 2. * pad) * fraction).max(1.))
                .height(2.)
                .into(),
            );
        }
    } else {
        let folders = [
            ("folder-documents-symbolic", "Documents"),
            ("folder-pictures-symbolic", "Pictures"),
            ("folder-download-symbolic", "Downloads"),
        ];
        let count = (((height - f32::from(icon_size) - pad * 2. - 5.) / (f32::from(icon_size) + 3.)).floor() as usize).clamp(1, folders.len());
        if width >= 170. && height >= 64. {
            let tiles = folders.into_iter().map(|(name, title)| {
                let glyph_size = (height * 0.24).clamp(14., 25.) as u16;
                column::with_children(vec![glyph(name, glyph_size, accent), line(title, 9., ink)])
                    .spacing(4)
                    .width(Length::FillPortion(1))
                    .align_x(Alignment::Center)
                    .into()
            });
            body.push(row::with_children(tiles).width(Length::Fill).into());
        } else if width < 76. {
            body.push(
                row::with_children(
                    folders
                        .iter()
                        .take(if width < 42. { 1 } else { 2 })
                        .map(|(name, _)| glyph(*name, icon_size, accent)),
                )
                .spacing(4)
                .into(),
            );
        } else {
            for (name, title) in &folders[..count] {
                body.push(
                    row::with_children(vec![glyph(*name, icon_size, accent), line(*title, 10., ink)])
                        .spacing(5)
                        .align_y(Alignment::Center)
                        .into(),
                );
            }
        }
    }
    let content = column::with_children(vec![
        header.into(),
        container(column::with_children(body).spacing(3))
            .align_y(Alignment::Center)
            .height(Length::Fill)
            .padding([pad * 0.65, pad])
            .into(),
    ]);
    container(content)
        .padding((preview.outline_width as f32).clamp(0., 3.))
        .width(width.max(1.))
        .height(height.max(1.))
        .clip(true)
        .class(cosmic::theme::Container::custom(move |_| {
            cosmic::iced::widget::container::Style {
                background: Some(color(preview.background).into()),
                icon_color: Some(ink),
                border: Border {
                    color: color(preview.outline),
                    width: (preview.outline_width as f32).clamp(0., 3.),
                    radius: radius.into(),
                },
                ..Default::default()
            }
        }))
        .into()
}

impl Settings {
    /// Fit the tiles to the actual content width, including the sidebar,
    /// padding, scrollbar allowance and gaps: four styles on Colors & theme,
    /// two spacious desktop compositions on Setups.
    fn tile_width(&self) -> f32 {
        // Rows are two pixels narrower than the content area.
        let available = self.content_width() - 2.;
        let minimum = if self.page == Page::Themes {
            168.
        } else {
            248.
        };
        let count = ((available + 16.) / (minimum + 16.)).floor().max(1.);
        ((available - (count - 1.) * 16.) / count).floor()
    }

    /// The selection over the current desktop: the planned wallpaper (or a
    /// neutral backdrop), a sample window in the theme, the visible cards
    /// where they sit, and both bars.
    pub(super) fn profile_preview(&self, height: f32) -> Element<'_, Message> {
        if !self.scene_open() {
            return cosmic::widget::space().into();
        }
        let editor = &self.profiles;
        let Some(preview) = editor.preview() else {
            return label("Reading your desktop…", 12., MUTED);
        };
        self.profile_scene(
            preview.clone(),
            height,
            false,
            !matches!(self.page, Page::DesktopProfiles | Page::AdaptiveLooks),
        )
    }

    pub(super) fn profile_scene(
        &self,
        preview: crate::settings::profiles::Preview,
        height: f32,
        current: bool,
        interactive: bool,
    ) -> Element<'_, Message> {
        let editor = &self.profiles;
        let mut config = preview
            .config
            .clone()
            .unwrap_or_else(|| self.config.clone());
        config.wallpaper_lighting = if current {
            self.config.wallpaper_lighting.clone()
        } else {
            editor.visible_palette().map(|suggestion| suggestion.lighting(0))
        };
        if self.page == Page::Themes && self.appearance_pending.contains(&AppearanceControl::Tint) {
            config.appearance.widget_tint = self.appearance_draft.widget_tint;
        }
        // Wallpaper polarity is derived state, not a style choice. Only
        // project a bundled candidate's known polarity when that wallpaper
        // is actually in the plan; excluded/missing backgrounds keep current
        // contrast. Runtime analysis owns the persisted value after Apply.
        if !current
            && editor.included(Domain::Wallpaper)
            && let Some(name) = editor.profile().and_then(bundled_name)
            && crate::desktop::wallpaper::bundled_name(name).is_some()
        {
            config.appearance.wallpaper_light = crate::desktop::wallpaper::bundled_light(name);
        }
        let accent = config.palette().accent;
        let mut bars = preview.bars.clone();
        // Looks draws a bar that always hides faintly, where it waits.
        if self.page == Page::Overview {
            bars.retain(|bar| {
                bar.autohide().known() != Some(&crate::desktop::panels::AutoHide::Always)
            });
        }
        // Leaving Appearance unchecked keeps the live palettes for both
        // bars, even when a look changes one bar's layout or opacity.
        let planned_colors = !current
            && editor.included(Domain::Appearance)
            && editor
                .profile()
                .is_some_and(|look| look.has(Domain::Appearance));
        let installed = self.desktop.islands.installation.installed();
        let bar_style = if !planned_colors {
            super::desktop::paint::Bars::current(&config, installed, self.desktop.bar_colors)
        } else {
            super::desktop::paint::Bars::new(&config, installed)
        };
        if planned_colors && let Some(appearance) = &preview.appearance {
            for bar in &mut bars {
                use crate::desktop::panels::Background as BarBackground;
                let variant = match bar.background().known() {
                    Some(BarBackground::Light) => crate::desktop::appearance::ThemeVariant::Light,
                    Some(BarBackground::Dark) => crate::desktop::appearance::ThemeVariant::Dark,
                    Some(BarBackground::ThemeDefault) => appearance.active_variant(),
                    _ => continue,
                };
                let c = appearance.preview(variant).background;
                bar.set_background(BarBackground::Color([c.red, c.green, c.blue]));
            }
        }
        let mut snapshot = self.placement.preview_snapshot().clone();
        let mut layout = if !current && editor.signature_selected() {
            let area = editor.signature_area(&snapshot, false);
            snapshot.screen = area.size;
            let mut projected = scene_geometry(snapshot, &config);
            area.preview(&mut projected);
            projected
        } else {
            scene_geometry(snapshot, &config)
        };
        if self.page == Page::DesktopProfiles {
            super::inspect::on_display(&mut layout, &config);
        }
        let screen_size = layout.screen;
        // An active COSMIC window shows the planned window colors and its
        // outline, which a theme now coordinates too.
        let show_window = !matches!(self.page, Page::DesktopProfiles | Page::Overview);
        // Looks draws every part a look can change: tiled windows with the
        // gaps, desktop icons, the weather effect, and a ring on the part
        // the parts list points at.
        let looks = self.page == Page::DesktopProfiles;
        let painting = looks && self.visual.open && !self.inspection_active()
            && editor.studio.as_ref().is_some_and(|d| !d.reviewing && d.picking.is_none());
        let paint = painting && !current;
        let selected = self.visual.target;
        let highlight = editor
            .highlight
            .filter(|_| looks && !self.inspection_active());
        // A part of the picture answers a click only on its own menu: the
        // widgets on Widgets, the window on Appearance. Parts that another
        // sidebar page edits are drawn but inert; the labelled shortcuts
        // below the picture are the way there.
        let page = self.page;
        let own = move |part: Page| interactive && page.owns(part);
        let mut objects: Vec<Element<'_, Message>> = Vec::new();
        if interactive {
            objects.push(
                button::text("Wallpaper")
                    .id(cosmic::widget::Id::new("scene-open-wallpaper"))
                    .on_press(Message::Page(Page::DesktopWallpaper))
                    .into(),
            );
            objects.push(
                button::text("Window appearance")
                    .id(cosmic::widget::Id::new("scene-open-window"))
                    .on_press(Message::Page(Page::DesktopAppearance))
                    .into(),
            );
            for bar in &bars {
                if bar.listed() {
                    objects.push(
                        button::text(bar.kind().title())
                            .on_press(Message::OpenBar(bar.kind()))
                            .into(),
                    );
                }
            }
            for geometry in &layout.widgets {
                if let Some(widget) =
                    Widget::parse(&geometry.key).filter(|w| config.widget_visible(*w))
                {
                    objects.push(
                        button::text(widget.title())
                            .on_press(Message::Page(super::home::widget_page(widget)))
                            .into(),
                    );
                }
            }
        }
        // Until the picture is read, the backdrop stands in for it in a color
        // the widgets' text reads on: the picture's own main color when it
        // is known and readable, else a plain dark or light one.
        let ink = config.wallpaper_palette().foreground;
        let neutral = if config.appearance.wallpaper_light {
            Color::from_rgb8(226, 224, 218)
        } else {
            Color::from_rgb8(30, 33, 37)
        };
        let stand_in = editor
            .suggestion()
            .and_then(|s| s.swatches.first())
            .map(|swatch| crate::desktop_theme::tone::color(swatch.rgb))
            .filter(|color| crate::desktop_theme::contrast(ink, *color) >= 4.5)
            .unwrap_or(neutral);
        let loading = !editor.use_sample_wallpaper(current) && editor.backdrop_loading(current);
        let scene = responsive(move |available| {
            let scale = (available.width.max(1.) / screen_size[0].max(1.))
                .min(available.height.max(1.) / screen_size[1].max(1.));
            let screen = [screen_size[0] * scale, screen_size[1] * scale];
            let picture = if current {
                self.home_preview()
            } else {
                self.plan_preview().or_else(|| {
                    // A theme must wait for its analyzed image/version. Home
                    // may still hold an older picture at the very same path.
                    if editor.profile().is_some_and(|p| p.appearance_only) {
                        None
                    } else {
                        self.home_preview()
                    }
                })
            };
            let wallpaper = picture.map(|handle| {
                cosmic::widget::image(handle.clone())
                    .width(screen[0])
                    .height(screen[1])
                    .content_fit(cosmic::iced::ContentFit::Cover)
                    .border_radius(9.)
                    .into()
            });
            let note: Element<'_, Message> = if loading {
                text::caption("Loading wallpaper…")
                    .class(cosmic::theme::Text::Color(Color { a: 0.75, ..ink }))
                    .into()
            } else {
                text::body("").into()
            };
            let backdrop = container(note)
                .width(screen[0])
                .height(screen[1])
                .padding(10)
                .align_x(Alignment::Start)
                .align_y(Alignment::End)
                .class(cosmic::theme::Container::custom(move |theme| {
                    cosmic::iced::widget::container::Style {
                        background: Some(Background::Color(stand_in)),
                        border: Border {
                            color: theme.current_container().component.divider.into(),
                            width: 1.,
                            radius: 9.into(),
                        },
                        ..Default::default()
                    }
                }));
            let background = wallpaper.unwrap_or_else(|| backdrop.into());
            let background = if own(Page::DesktopWallpaper) {
                button::custom(background)
                    .class(super::home::hotspot(accent, 9.))
                    .padding(0)
                    .width(screen[0])
                    .height(screen[1])
                    .on_press(Message::Page(Page::DesktopWallpaper))
                    .into()
            } else {
                background
            };
            let mut layers: Vec<Element<'_, Message>> = vec![
                cosmic::widget::space()
                    .width(screen[0])
                    .height(screen[1])
                    .into(),
                background,
            ];
            let bar_refs: Vec<&crate::desktop::panels::PanelDraft> = bars.iter().collect();
            let widget_areas: Vec<looks::Rect> = layout
                .widgets
                .iter()
                .filter(|geometry| {
                    Widget::parse(&geometry.key).is_some_and(|w| config.widget_visible(w))
                })
                .map(|geometry| {
                    (
                        Point::new(geometry.position[0] * scale, geometry.position[1] * scale),
                        [geometry.size[0] * scale, geometry.size[1] * scale],
                    )
                })
                .collect();
            let bar_scale = super::desktop::preview::bar_scale(
                &bar_refs,
                screen,
                scale,
                widget_areas.iter().copied(),
            );
            let insets = super::desktop::preview::edge_insets(&bar_refs, bar_scale);
            layers.extend(glass_layer(picture, &config, &layout, screen));
            let mut icon_area = None;
            let mut window_area = None;
            if looks {
                layers.extend(looks::weather_layers(&config.rain, screen));
                // Starter themes leave desktop files and icon placement alone.
                // Match Home instead of inventing a folder and a document in Review.
                if !self.previewing_starter_theme()
                    && let Some(icons) = preview
                        .desktop_icons
                        .as_ref()
                        .and_then(|draft| draft.config().known().copied())
                {
                    // The Projects folder in the look's folder tint.
                    let folder = preview
                        .icons
                        .as_ref()
                        .filter(|style| style.tint)
                        .and_then(|_| {
                            let pictures = editor.preview_pictures(&preview);
                            let index = editor.preview_icons().iter().position(|s| {
                                s.kind == crate::settings::profiles::icon_art::Kind::Folder
                            })?;
                            match pictures.into_iter().nth(index)? {
                                crate::settings::profiles::icon_art::Picture::Drawn(handle) => {
                                    Some(handle)
                                }
                                _ => None,
                            }
                        });
                    let (icons, area) =
                        looks::icon_layers(&icons, insets, &widget_areas, screen, scale, folder);
                    layers.extend(icons);
                    icon_area = area;
                }
            }
            for geometry in &layout.widgets {
                let Some(widget) = Widget::parse(&geometry.key) else {
                    continue;
                };
                if !config.widget_visible(widget) {
                    continue;
                }
                let size = [geometry.size[0] * scale, geometry.size[1] * scale];
                let sample = if widget == Widget::Clock && !painting {
                    self.depth_preview
                        .image(current)
                        .map(|handle| {
                            cosmic::widget::image(handle.clone())
                                .width(size[0])
                                .height(size[1])
                                .content_fit(cosmic::iced::ContentFit::Fill)
                                .into()
                        })
                        .unwrap_or_else(|| card(widget, size, &config, scale))
                } else {
                    card(widget, size, &config, scale)
                };
                let sample: Element<'_, Message> = if paint {
                    visual::pick_card(sample, widget, selected, accent, size)
                } else if own(super::home::widget_page(widget)) {
                    button::custom(sample)
                        .class(super::home::hotspot(accent, 6.))
                        .id(cosmic::widget::Id::new(format!(
                            "scene-widget-{}",
                            widget.key()
                        )))
                        .name(widget.title())
                        .padding(0)
                        .on_press(Message::Page(super::home::widget_page(widget)))
                        .into()
                } else {
                    container(sample)
                        .id(cosmic::widget::Id::new(format!(
                            "scene-card-{}",
                            widget.key()
                        )))
                        .into()
                };
                layers.push(
                    pin(sample)
                        .position(Point::new(
                            geometry.position[0] * scale,
                            geometry.position[1] * scale,
                        ))
                        .into(),
                );
            }
            // Windows sit above the cards, as on the desktop; centered,
            // where cards rarely are.
            if let Some(draft) = preview.appearance.as_ref().filter(|_| show_window) {
                let size = [screen[0] * 0.36, (screen[1] * 0.34).max(64.)];
                let window = schematic_window(
                    self.held_tone(
                        draft.preview(draft.active_variant()),
                        draft.active_variant(),
                    ),
                    size,
                );
                let window = if own(Page::DesktopAppearance) {
                    button::custom(window)
                        .class(super::home::hotspot(accent, 6.))
                        .id(cosmic::widget::Id::new("scene-part-window"))
                        .name("Window appearance")
                        .padding(0)
                        .on_press(Message::Page(Page::DesktopAppearance))
                        .into()
                } else {
                    window
                };
                layers.push(
                    pin(window)
                        .position(Point::new(
                            (screen[0] - size[0]) / 2.,
                            (screen[1] - size[1]) * 0.42,
                        ))
                        .into(),
                );
            }
            let mut avoid = widget_areas.clone();
            avoid.extend(icon_area);
            if looks && !painting
                && (!self.previewing_starter_theme() || self.sample_windows)
                && let Some((pair, area)) = looks::window_pair(
                    &preview,
                    insets,
                    screen,
                    scale,
                    &avoid,
                    Some("looks-sample-windows"),
                )
            {
                layers.push(pair);
                window_area = Some(area);
            }
            layers.extend(
                super::desktop::preview::bars_on_output(
                    bar_style,
                    bar_refs.clone(),
                    &self.desktop.catalog,
                    None,
                    screen,
                    bar_scale,
                    accent,
                    &|kind| own(Page::of_bar(kind)).then_some(Message::OpenBar(kind)),
                    self.placement.display.as_deref().unwrap_or(""),
                )
                .layers,
            );
            if let Some(domain) = highlight {
                let ring = self.settings_accent();
                let bands = super::desktop::preview::bar_bands(
                    self.desktop.islands.installation.installed(),
                    &self.desktop.catalog,
                    &bar_refs,
                    screen,
                    bar_scale,
                );
                for area in looks::part_areas(
                    domain,
                    &bands,
                    &widget_areas,
                    window_area,
                    icon_area,
                    screen,
                ) {
                    layers.push(looks::ring(area, ring, 8.));
                }
            }
            container(stack(layers).width(screen[0]).height(screen[1]).clip(true))
                .id(cosmic::widget::Id::new(if current {
                    "profile-scene-current"
                } else {
                    "profile-scene-candidate"
                }))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .into()
        })
        .width(Length::Fill)
        .height(height);
        if interactive && matches!(self.page, Page::Overview | Page::Themes) {
            // The list beside the picture names every widget on the landing;
            // Appearance edits the window by clicking the preview itself.
            scene.into()
        } else if interactive {
            let mut content = vec![scene.into()];
            content.push(
                button::text(if self.scene_objects_open {
                    "Hide shortcuts"
                } else {
                    "Customize an element…"
                })
                .id(cosmic::widget::Id::new("scene-objects-toggle"))
                .leading_icon(icon::from_name("document-edit-symbolic").size(16))
                .on_press(Message::ToggleSceneObjects)
                .into(),
            );
            if self.scene_objects_open {
                content.push(row::with_children(objects).spacing(6).wrap().into());
            }
            column::with_children(content).spacing(8).into()
        } else {
            scene.into()
        }
    }

    fn tile_config(&self, preset: &Preset) -> Config {
        let mut config = preset_config(&self.config, preset);
        // A catalogue specimen describes the recipe even when the live desktop is hidden.
        config.widgets_visible = true;
        // Family specimens stay legible while the actual selection's backdrop
        // is loading or changing. The larger preview uses the planned desktop.
        if let Some(family) = crate::desktop::profiles::themes::family(&preset.profile) {
            config.appearance.wallpaper_light = bundled_name(&preset.profile)
                .map_or_else(|| family.light(), crate::desktop::wallpaper::bundled_light);
        }
        config
    }

    /// A miniature desktop: the look's wallpaper (or style colors) with its
    /// widget cards where the layout puts them.
    pub(crate) fn preset_thumbnail(
        &self,
        preset: &Preset,
        height: f32,
    ) -> Element<'static, Message> {
        if let Some(cover) = images::starter_cover(preset.id) {
            return cosmic::widget::image(cover)
                .width(Length::Fill)
                .height(height)
                .content_fit(cosmic::iced::ContentFit::Contain)
                .border_radius(6.)
                .into();
        }
        // Complete setups illustrate their widget layout and available panel implementation.
        let starter =
            !preset.profile.appearance_only && preset.id != crate::desktop::profiles::CLEAN;
        let installed = self.desktop.islands.installation.installed();
        let panel = self.setup_panel_baseline().and_then(|applied| {
            let look = preset.profile.panel.as_ref()?;
            let mut specimen =
                crate::desktop::profiles::preview_panel_style(applied, look, installed);
            if let Some(mut islands) = specimen.islands().known().cloned() {
                // A catalogue card illustrates the portable composition. The
                // selected review uses this display's actual retained override.
                islands.outputs.clear();
                specimen.set_islands(islands);
            }
            Some(specimen)
        });
        let has_islands = installed
            && panel
                .as_ref()
                .and_then(|p| p.islands().known().cloned())
                .is_some_and(|s| s.enabled);
        let config = self.tile_config(preset);
        let family = crate::desktop::profiles::themes::family(&preset.profile);
        let mut specimen = self.placement.preview_snapshot().clone();
        // Catalogue compositions use a consistent canvas. Review still uses
        // the actual display and its effective geometry.
        specimen.screen = [1920., 1080.];
        specimen.display = None;
        specimen.widget_displays.clear();
        let geometry = scene_geometry(specimen, &config);
        // A starter look shows its own wallpaper; a style shows its colors.
        let wallpaper = look_image(preset.id)
            .or_else(|| bundled_name(&preset.profile).and_then(bundled_handle))
            .or_else(|| {
                family
                    .is_none()
                    .then(|| self.home_preview().cloned())
                    .flatten()
            });
        let id = preset.id;
        let dock_autohide = preset.profile.dock.as_ref().and_then(|dock| dock.autohide);
        let applets = has_islands.then(|| self.profiles.installed.applets.clone());
        responsive(move |bounds| {
            let scale = (bounds.width / geometry.screen[0]).min(bounds.height / geometry.screen[1]);
            let screen = [geometry.screen[0] * scale, geometry.screen[1] * scale];
            let background: Element<'_, Message> = match &wallpaper {
                Some(handle) => cosmic::widget::image(handle.clone())
                    .width(screen[0])
                    .height(screen[1])
                    .content_fit(cosmic::iced::ContentFit::Cover)
                    .border_radius(6.)
                    .into(),
                None if family.is_some() => {
                    let (a, b) = family.unwrap().wallpaper();
                    container(cosmic::iced::widget::space())
                        .class(cosmic::theme::Container::custom(move |_| {
                            cosmic::iced::widget::container::Style {
                                background: Some(Background::Gradient(
                                    cosmic::iced::gradient::Linear::new(2.4)
                                        .add_stop(0., Color::from_rgb8(a[0], a[1], a[2]))
                                        .add_stop(1., Color::from_rgb8(b[0], b[1], b[2]))
                                        .into(),
                                )),
                                border: Border {
                                    radius: 6.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            }
                        }))
                        .width(screen[0])
                        .height(screen[1])
                        .into()
                }
                // No picture: the same soft wash the desktop previews use.
                None => container(cosmic::iced::widget::space())
                    .class(cosmic::theme::Container::custom(|_| {
                        cosmic::iced::widget::container::Style {
                            background: Some(Background::Gradient(
                                cosmic::iced::gradient::Linear::new(2.4)
                                    .add_stop(0., Color::from_rgb(0.20, 0.23, 0.29))
                                    .add_stop(1., Color::from_rgb(0.08, 0.09, 0.12))
                                    .into(),
                            )),
                            border: Border {
                                radius: 6.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }
                    }))
                    .width(screen[0])
                    .height(screen[1])
                    .into(),
            };
            let mut layers = vec![background];
            if starter {
                let bar_height = (screen[1] * 0.04).max(6.);
                let light = config.appearance.wallpaper_light;
                let bar_fill = if light {
                    Color::from_rgba(0.98, 0.95, 0.89, 0.94)
                } else {
                    Color::from_rgba(0.08, 0.09, 0.11, 0.92)
                };
                if let (Some(applets), Some(draft)) = (&applets, &panel) {
                    let mut draft = draft.clone();
                    draft.set_background(crate::desktop::panels::Background::Color([
                        bar_fill.r, bar_fill.g, bar_fill.b,
                    ]));
                    let rendered = super::desktop::preview::bars(
                        super::desktop::paint::Bars::new(&config, installed),
                        vec![&draft],
                        applets,
                        None,
                        screen,
                        scale,
                        config.palette().accent,
                        None,
                    );
                    layers.push(
                        container(stack(rendered).width(screen[0]).height(screen[1]))
                            .id(cosmic::widget::Id::new(format!(
                                "starter-islands-panel-{}",
                                id
                            )))
                            .into(),
                    );
                } else {
                    layers.push(
                        pin(container(
                            fill(
                                cosmic::widget::space().into(),
                                bar_fill,
                                Color::TRANSPARENT,
                                0.,
                                0.,
                            )
                            .width(screen[0])
                            .height(bar_height),
                        )
                        .id(cosmic::widget::Id::new(format!(
                            "starter-standard-panel-{}",
                            id
                        ))))
                        .position(Point::ORIGIN)
                        .into(),
                    );
                }
                if !matches!(
                    dock_autohide,
                    Some(crate::desktop::panels::AutoHide::Always)
                ) {
                    layers.push(
                        pin(fill(
                            cosmic::widget::space().into(),
                            bar_fill,
                            Color::TRANSPARENT,
                            0.,
                            3.,
                        )
                        .width(screen[0] * 0.3)
                        .height(bar_height))
                        .position(Point::new(screen[0] * 0.35, screen[1] - bar_height - 3.))
                        .into(),
                    );
                }
            }

            for geometry in &geometry.widgets {
                if let Some(widget) =
                    Widget::parse(&geometry.key).filter(|widget| config.widget_visible(*widget))
                {
                    layers.push(
                        pin(card(
                            widget,
                            [geometry.size[0] * scale, geometry.size[1] * scale],
                            &config,
                            scale,
                        ))
                        .position(Point::new(
                            geometry.position[0] * scale,
                            geometry.position[1] * scale,
                        ))
                        .into(),
                    );
                }
            }
            container(stack(layers).width(screen[0]).height(screen[1]).clip(true))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .into()
        })
        .height(height)
        .into()
    }

    pub(super) fn preset_tile<'a>(&'a self, preset: &'a Preset) -> Element<'a, Message> {
        let selected = *self.profiles.selection() == Selection::Preset(preset.id);
        if preset.id == crate::desktop::profiles::SIGNATURE
            && self.page == Page::DesktopProfiles
            && let Some(art) = bundled_name(&preset.profile).and_then(bundled_handle)
        {
            let missing = self.profiles.picture_missing(preset.id);
            let note = if missing {
                PICTURE_MISSING
            } else if self.profiles.last_applied() == Some(Selection::Preset(preset.id)) {
                "Last applied"
            } else {
                "Crystal glass and lilac accents"
            };
            let width = self.content_width() - 6.;
            let picture = super::gallery::postcard(
                preset,
                art,
                width,
                (width * 0.16).clamp(96., 158.),
                missing,
                Some(note),
            );
            return button::custom(picture)
                .name(format!("Preview {}", preset.profile.name))
                .description(note)
                .id(cosmic::widget::Id::new(format!("preset-{}", preset.id)))
                .class(tile_style(selected, self.settings_accent()))
                .selected(selected)
                .padding(2)
                .width(Length::Fill)
                .on_press(edit(Edit::Select(Selection::Preset(preset.id))))
                .into();
        }
        // On a short page keep a pair of complete alternatives under the
        // featured look. Leave the full artwork intact beside its caption.
        let compact = self.page == Page::DesktopProfiles
            && self.window.height > 0.
            && self.window.height < 720.
            && crate::desktop::profiles::STARTER_THEMES.contains(&preset.id);
        const CAPTION_GAP: f32 = 10.;
        const CAPTION_WIDTH: f32 = 124.;
        let inner_width = self.tile_width() - 24.;
        let image_width = if compact {
            // Leave room for “Racing Orange” and its caption even at the
            // four-column breakpoint. Contain keeps the whole cover visible.
            (inner_width / 2.).min((inner_width - CAPTION_GAP - CAPTION_WIDTH).max(80.))
        } else {
            inner_width
        };
        let thumbnail = self.preset_thumbnail(
            preset,
            if self.page == Page::Themes {
                76.
            } else {
                (image_width * 9. / 16.).round()
            },
        );
        let mut title = row::with_children(Vec::with_capacity(3))
            .push(
                container(
                    text::body(preset.profile.name.clone())
                        .size(if self.page == Page::Themes || compact {
                            15
                        } else {
                            17
                        })
                        .font(cosmic::font::semibold()),
                )
                .width(Length::Fill),
            )
            .spacing(6)
            .align_y(Alignment::Center);
        if selected {
            title = title.push(label("✓", 14., self.settings_accent()));
        } else if !compact
            && self.page != Page::Themes
            && crate::desktop::profiles::STARTER_THEMES.contains(&preset.id)
            && let Some(colors) = super::gallery::starter_palette(preset)
        {
            title = title.push(super::gallery::palette_dots(colors, 13));
        }
        let mut parts = vec![title.into()];
        if self.page != Page::Themes {
            // The look applied last says so instead of its occasion, and
            // one whose picture isn't installed says that.
            let last = self.profiles.last_applied() == Some(Selection::Preset(preset.id));
            parts.push(if last {
                label("Last applied", 13., self.settings_accent())
            } else if self.profiles.picture_missing(preset.id) {
                label(PICTURE_MISSING, 13., WARN)
            } else {
                label(crate::desktop::profiles::occasion(preset.id), 13., MUTED)
            });
        }
        let body: Element<'a, Message> = if compact {
            if let Some(colors) = super::gallery::starter_palette(preset) {
                parts.push(super::gallery::palette_dots(colors, 11));
            }
            row::with_children(vec![
                container(thumbnail)
                    .width(image_width)
                    .height((inner_width / 2. * 9. / 16.).round())
                    .align_y(Alignment::Center)
                    .into(),
                column::with_children(parts)
                    .spacing(4)
                    .width(Length::Fill)
                    .into(),
            ])
            .spacing(CAPTION_GAP)
            .align_y(Alignment::Center)
            .into()
        } else {
            parts.insert(0, thumbnail);
            column::with_children(parts).spacing(8).into()
        };
        button::custom(body)
            .id(cosmic::widget::Id::new(format!("preset-{}", preset.id)))
            .class(tile_style(selected, self.settings_accent()))
            .selected(selected)
            .padding(if self.page == Page::Themes { 8 } else { 12 })
            .width(self.tile_width())
            .on_press(edit(Edit::Select(Selection::Preset(preset.id))))
            .into()
    }

    pub(super) fn name_field(&self, save: &'static str) -> Element<'_, Message> {
        let text = self
            .profiles
            .name
            .as_ref()
            .map(|name| name.text.clone())
            .unwrap_or_default();
        row::with_children(vec![
            text_input(
                if self.page == Page::Themes {
                    "Style name"
                } else {
                    "Look name"
                },
                text,
            )
            .id(name_id())
            .on_input(|value| edit(Edit::NameInput(value)))
            .on_submit(|_| edit(Edit::NameSubmit))
            .width(Length::Fill)
            .into(),
            button::text("Cancel")
                .on_press(edit(Edit::Name(None)))
                .into(),
            button::suggested(save)
                .on_press(edit(Edit::NameSubmit))
                .into(),
        ])
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    }

    pub(super) fn library_section(&self) -> Element<'_, Message> {
        let editor = &self.profiles;
        let accent = self.settings_accent();
        let writable = editor.writable();
        let empty_setup = self.page != Page::Themes
            && editor.library().is_ok_and(|entries| {
                !entries
                    .iter()
                    .any(|entry| entry.profile.as_ref().map_or(true, |p| !p.appearance_only))
            });
        let mut items: Vec<Element<'_, Message>> = vec![split(
            label(
                if self.page == Page::Themes {
                    "Your saved styles"
                } else {
                    "Your looks"
                },
                15.,
                FG,
            ),
            row::with_children(vec![
                button::text("Import…")
                    .leading_icon(icon::from_name("document-open-symbolic").size(14))
                    .on_press_maybe((writable && !editor.busy()).then_some(edit(
                        if self.page == Page::Themes {
                            Edit::ImportTheme
                        } else {
                            Edit::Import
                        },
                    )))
                    .into(),
                button::text(if self.page == Page::Themes {
                    "Save current style…"
                } else {
                    "Save look…"
                })
                .leading_icon(icon::from_name("list-add-symbolic").size(14))
                .on_press_maybe((writable && !editor.busy()).then_some(edit(Edit::Name(Some(
                    if self.page == Page::Themes {
                        NameAction::CaptureTheme
                    } else {
                        NameAction::Capture
                    },
                )))))
                .into(),
            ])
            .spacing(6)
            .into(),
        )];
        if empty_setup {
            items.clear();
            items.push(label("Your looks", 15., FG));
        }
        if editor.name.as_ref().is_some_and(|name| {
            matches!(name.action, NameAction::Capture | NameAction::CaptureTheme)
        }) {
            items.push(self.name_field("Save"));
        }
        match editor.library() {
            Err(error) => items.push(banner(
                format!("Saved looks can’t be read. {error}"),
                ERROR,
                Vec::new(),
            )),
            Ok(entries)
                if !entries.iter().any(|entry| {
                    entry
                        .profile
                        .as_ref()
                        .map_or(true, |p| p.appearance_only == (self.page == Page::Themes))
                }) =>
            {
                if empty_setup {
                    let thumbnail = editor
                        .preview()
                        .map(|preview| self.profile_scene(preview.clone(), 126., true, false))
                        .unwrap_or_else(|| label("Your desktop", 14., MUTED));
                    items.push(
                        row::with_children(vec![
                            container(thumbnail).width(220).into(),
                            container(
                                column::with_children(vec![
                                    label("Save your current desktop", 20., FG),
                                    label("Keep a look you can use again.", 14., MUTED),
                                    row::with_children(vec![
                                        button::suggested("Save look…")
                                            .id(cosmic::widget::Id::new("setup-save-current"))
                                            .on_press_maybe((writable && !editor.busy()).then_some(
                                                edit(Edit::Name(Some(NameAction::Capture))),
                                            ))
                                            .into(),
                                        button::text("Import…")
                                            .id(cosmic::widget::Id::new("setup-import"))
                                            .on_press_maybe(
                                                (writable && !editor.busy())
                                                    .then_some(edit(Edit::Import)),
                                            )
                                            .into(),
                                    ])
                                    .spacing(8)
                                    .wrap()
                                    .into(),
                                    label("Current layout · sample content", 11., MUTED),
                                ])
                                .spacing(10),
                            )
                            .width(Length::Fill)
                            .into(),
                        ])
                        .spacing(20)
                        .align_y(Alignment::Center)
                        .wrap()
                        .into(),
                    );
                } else {
                    items.push(label(
                        "Save the style on your desktop to use it again later.",
                        14.,
                        MUTED,
                    ));
                }
            }
            Ok(entries) => {
                for entry in entries {
                    if entry
                        .profile
                        .as_ref()
                        .is_ok_and(|p| p.appearance_only != (self.page == Page::Themes))
                    {
                        continue;
                    }
                    if self.page == Page::Themes {
                        items.push(self.saved_style_row(entry));
                        continue;
                    }
                    let selected = *editor.selection() == Selection::Saved(entry.id.clone());
                    let (name, tone) = match &entry.profile {
                        Ok(profile) => (profile.name.clone(), if selected { FG } else { MUTED }),
                        Err(_) => ("Look that can’t be read".to_string(), WARN),
                    };
                    let mut parts = vec![
                        container(
                            column::with_children(vec![
                                line(name, 16., tone),
                                label(
                                    entry
                                        .profile
                                        .as_ref()
                                        .map(|p| {
                                            p.domains()
                                                .iter()
                                                .map(|d| d.title())
                                                .collect::<Vec<_>>()
                                                .join(" · ")
                                        })
                                        .unwrap_or_else(|_| "Needs attention".into()),
                                    12.,
                                    MUTED,
                                ),
                            ])
                            .spacing(5),
                        )
                        .width(Length::Fill)
                        .into(),
                        icon::from_name("go-next-symbolic").size(16).into(),
                    ];
                    if entry.profile.is_err() {
                        parts.push(label(entry.id.as_str().to_string(), 10., MUTED));
                    }
                    items.push(
                        button::custom(
                            row::with_children(parts)
                                .spacing(10)
                                .align_y(Alignment::Center),
                        )
                        .class(nav_style(selected, accent))
                        .selected(selected)
                        .padding([14, 12])
                        .width(Length::Fill)
                        .on_press(edit(Edit::Select(Selection::Saved(entry.id.clone()))))
                        .into(),
                    );
                }
            }
        }
        section(items)
    }

    fn saved_style_row(
        &self,
        entry: &crate::desktop::profiles::ProfileEntry,
    ) -> Element<'_, Message> {
        let editor = &self.profiles;
        let id = &entry.id;
        let name = entry
            .profile
            .as_ref()
            .map_or("Unreadable style", |profile| profile.name.as_str());
        let ready = editor.writable() && !editor.busy();
        let readable = entry.profile.is_ok();
        let menu = editor.style_menu.as_ref() == Some(id);
        let apply = button::text("Apply")
            .name(format!("Apply {name}"))
            .id(cosmic::widget::Id::new(format!(
                "apply-style-{}",
                id.as_str()
            )))
            .on_press_maybe(
                (ready && readable && !self.native_busy)
                    .then(|| edit(Edit::Select(Selection::Saved(id.clone())))),
            );
        let more = button::icon(icon::from_name("view-more-symbolic").size(16))
            .name(format!("Manage {name}"))
            .id(cosmic::widget::Id::new(format!(
                "manage-style-{}",
                id.as_str()
            )))
            .on_press(edit(Edit::StyleMenu(id.clone())))
            .apply(|control| super::tip::tip(control, "Manage saved style"));
        let identity = match &entry.profile {
            Ok(profile) => library::identity(profile, self.settings_accent()),
            Err(_) => label(name.to_owned(), 16., FG),
        };
        let mut rows = vec![split(
            identity,
            row::with_children(vec![apply.into(), more.into()])
                .spacing(6)
                .into(),
        )];
        if menu {
            let mut actions = vec![
                button::text("Rename…")
                    .on_press_maybe(
                        (ready && readable)
                            .then(|| edit(Edit::Name(Some(NameAction::Rename(id.clone()))))),
                    )
                    .into(),
                button::text("Export…")
                    .on_press_maybe(
                        (ready && readable).then(|| edit(Edit::ExportStyle(id.clone()))),
                    )
                    .into(),
            ];
            if id.as_str() != crate::desktop::profiles::themes::BEFORE_THEMES {
                actions.push(
                    button::text("Delete…")
                        .on_press_maybe(
                            ready.then(|| edit(Edit::ConfirmStyleDelete(id.clone(), true))),
                        )
                        .into(),
                );
            }
            rows.push(row::with_children(actions).spacing(6).wrap().into());
            if editor.name.as_ref().is_some_and(
                |name| matches!(&name.action, NameAction::Rename(target) if target == id),
            ) {
                rows.push(self.name_field("Save"));
            }
            if editor.confirm_style_delete {
                rows.push(self.delete_confirm_actions(
                    format!("“{name}”"),
                    Edit::ConfirmStyleDelete(id.clone(), false),
                    Edit::DeleteStyle(id.clone()),
                ));
            }
        }
        column::with_children(rows).spacing(6).into()
    }

    fn previewing_starter_theme(&self) -> bool {
        self.profiles.mix.is_none()
            && matches!(self.profiles.selection(), Selection::Preset(id)
                if crate::desktop::profiles::STARTER_THEMES.contains(id))
    }

    pub(super) fn can_toggle_look_windows(&self) -> bool {
        self.previewing_starter_theme()
            && self
                .profiles
                .preview()
                .is_some_and(|p| p.appearance.is_some())
    }

    fn cover_choices(
        &self,
        layout: crate::settings::profiles::signature::Arrangement,
        area: crate::settings::profiles::signature::Area,
    ) -> Element<'_, Message> {
        let editor = &self.profiles;
        let current = self.placement.preview_snapshot();
        let mine = !editor.signature_selected() && !editor.cover_bars_selected();
        let matching = editor.matches_cover();
        let accent = self.settings_accent();
        let original = current
            .widgets
            .iter()
            .filter(|g| Widget::parse(&g.key).is_some_and(|w| self.config.widget_visible(w)))
            .map(|g| (g.position, g.size));
        let proposed = layout.placements(area.size).unwrap_or_default();
        let buttons = [
            super::choices::illustrated(
                "Keep my layout",
                "cover-keep",
                mine,
                (!mine).then(|| edit(Edit::MatchCover(None))),
                layout_picture(current.screen, original, accent, false),
                Length::Fill,
                true,
            ),
            super::choices::illustrated(
                "Match cover",
                "cover-match",
                matching,
                (!matching && !proposed.is_empty())
                    .then(|| edit(Edit::MatchCover(Some(area.size)))),
                layout_picture(
                    area.size,
                    proposed.into_iter().map(|(_, p, s)| (p, s)),
                    accent,
                    editor.offers_cover_islands(),
                ),
                Length::Fill,
                true,
            ),
        ];
        row::with_children(buttons).spacing(8).into()
    }

    /// Setting a shape is reversible with the look. Replacing the session's
    /// panel is independent and always requires an explicit decision.
    pub(super) fn look_panel_hint(&self) -> Option<&'static str> {
        if !self
            .profiles
            .plan()?
            .domains
            .iter()
            .any(|part| part.needs_islands)
        {
            return None;
        }
        self.islands_preview_hint()
    }

    pub(super) fn islands_preview_hint(&self) -> Option<&'static str> {
        Some(match self.panel_host() {
            Host::Running => return None,
            Host::Switch if self.wizard.is_some() => {
                "Turn on Islands after setup to see these panel groups."
            }
            Host::Switch => "Islands is off. Your groups will be saved.",
            Host::Restoring => "COSMIC starts next time. Your Islands layout stays saved.",
            Host::SignIn => "Your floating groups will appear at the next sign-in.",
            Host::Checking => "Checking whether the Islands panel is available…",
            Host::Switching => "Preparing the panel for your next sign-in…",
            Host::Failed(_) | Host::Unavailable(_) if self.wizard.is_some() => {
                "The panel keeps its standard shape until Islands is running."
            }
            Host::Unavailable(_) if !self.profiles.islands() => {
                "Without Islands, your panel keeps its standard shape."
            }
            Host::Failed(_) | Host::Unavailable(_) => "Your saved groups need the Islands panel.",
        })
    }

    fn look_panel_step(&self) -> Option<Element<'_, Message>> {
        let caption = self.look_panel_hint()?;
        Some(split(
            label(caption, 12., MUTED),
            button::text("Panel setup")
                .id("review-islands-setup".into())
                .on_press(Message::SearchResult(
                    crate::settings::navigation::ISLANDS_PANEL,
                ))
                .into(),
        ))
    }

    /// A preview never starts a player or reads track data. A running
    /// desktop can already tell us the Music card is on screen.
    pub(super) fn music_preview_hint(&self) -> Option<&'static str> {
        let shown = self.placement.preview_snapshot().widgets.iter().any(|g| {
            g.key == Widget::Music.key() && g.presence == Some(crate::layout_state::Presence::Shown)
        });
        (!shown).then_some("Music appears when a track is loaded.")
    }

    /// Keep prerequisites visible even when the Islands panel also needs
    /// attention. These shortcuts leave the review open and never add accounts
    /// or pick a city on the user's behalf.
    fn cover_widget_step(&self) -> Option<Element<'_, Message>> {
        use crate::settings::wizard::follow_up::Task;
        if !self.profiles.signature_selected() {
            return None;
        }
        let layout = self.profiles.arrangement()?;
        let widgets = layout.widgets();
        let setup = if widgets.contains(&Widget::Weather) && self.config.location.is_none() {
            Some((
                "Weather needs a city for your forecast.",
                Task::Weather.action(),
                "review-weather-city",
                Message::SearchResult(crate::settings::navigation::WEATHER_LOCATION),
            ))
        } else if widgets.contains(&Widget::Calendar) && !self.calendar.connection.connected() {
            Some((
                "Connect a calendar to see your events.",
                Task::Calendar.action(),
                "review-calendar",
                Message::Page(Page::Calendar),
            ))
        } else {
            None
        };
        let hint = if self.config.multi_monitor() {
            "Replaces the layout on all saved displays. Undo restores it."
        } else if !self.config.widgets_visible {
            "Widgets stay hidden. You can show them after applying."
        } else if self.widgets_stopped() {
            "Widgets are stopped. You can start them after applying."
        } else if let Some((explanation, ..)) = setup {
            explanation
        } else if widgets.contains(&Widget::Music) {
            self.music_preview_hint()?
        } else {
            return None;
        };
        let hint = label(hint, 12., MUTED);
        Some(if let Some((_, title, id, message)) = setup {
            split(
                hint,
                button::text(title)
                    .id(id.into())
                    .padding([2, 0])
                    .on_press(message)
                    .into(),
            )
        } else {
            hint
        })
    }

    /// The selection: miniature, name and actions, parts to include, what
    /// blocks it, missing components and (on demand) every change.
    fn selection_scene(&self) -> Element<'_, Message> {
        let editor = &self.profiles;
        let accent = self.settings_accent();
        let looks = self.page == Page::DesktopProfiles;
        // Leave room for navigation, the setup title, comparison controls,
        // caption and fixed actions in the minimum-height native window.
        let panel_step = self.look_panel_step();
        let widget_step = self.cover_widget_step();
        let reserved = if looks && self.previewing_starter_theme() {
            // Reserve the layout picker and caption above the action bar.
            match (panel_step.is_some(), widget_step.is_some()) {
                (true, true) => 425.,
                (true, false) => 397.,
                (false, _) => 376.,
            }
        } else if looks {
            430.
        } else {
            390.
        };
        let height = self
            .stage_height()
            .min((self.window.height - reserved).max(160.));
        let now = editor.showing_now();
        let mut content = Vec::new();
        let choices = row::with_children(vec![
            button::custom(label(
                if looks { "With this look" } else { "Preview" },
                13.,
                FG,
            ))
            .class(nav_style(!now, accent))
            .selected(!now)
            .padding([8, 14])
            .id(cosmic::widget::Id::new("setup-show-candidate"))
            .on_press(edit(Edit::Compare(false)))
            .into(),
            button::custom(label(if looks { "Now" } else { "Current" }, 13., FG))
                .class(nav_style(now, accent))
                .selected(now)
                .padding([8, 14])
                .id(cosmic::widget::Id::new("setup-show-current"))
                .on_press(edit(Edit::Compare(true)))
                .into(),
        ])
        .spacing(6)
        .into();
        if looks && editor.profile().is_some() && editor.preview().is_some() {
            let windows = self
                .can_toggle_look_windows()
                .then(|| self.sample_windows_button());
            content.push(split(choices, super::inspect::actions(windows)));
        } else {
            content.push(choices);
        }
        let shown = editor.preview().map(|preview| {
            if now {
                comparison_current(preview, editor.plan())
            } else {
                preview.clone()
            }
        });
        let scene = if now {
            shown
                .clone()
                .map(|preview| self.profile_scene(preview, height, true, false))
                .unwrap_or_else(|| label("Reading your desktop…", 12., MUTED))
        } else {
            self.profile_preview(height)
        };
        if self.scene_open() {
            // Press and hold the picture to see the desktop as it is now.
            let scene: Element<'_, Message> = if looks && editor.profile().is_some() {
                cosmic::widget::mouse_area(scene)
                    .on_press(edit(Edit::Hold(true)))
                    .on_release(edit(Edit::Hold(false)))
                    .on_exit(edit(Edit::Hold(false)))
                    .into()
            } else {
                scene
            };
            content.push(
                container(scene)
                    .id(cosmic::widget::Id::new("desktop-scene"))
                    .into(),
            );
            if looks && self.previewing_starter_theme() {
                let matching = editor.profile().and_then(|p| self.review_layout(p));
                if let Some((layout, area)) = matching {
                    content.push(self.cover_choices(layout, area));
                }
                if panel_step.is_some() || widget_step.is_some() {
                    content.extend(panel_step);
                    content.extend(widget_step);
                } else if editor.signature_selected() {
                    content.push(label(
                        "Only the selected parts change. Undo restores your layout.",
                        12.,
                        MUTED,
                    ));
                } else if editor.cover_bars_selected() {
                    content.push(label(
                        "Your widgets, apps and screen edges stay in place.",
                        12.,
                        MUTED,
                    ));
                } else if let Some((layout, _)) = matching {
                    let names = layout.names(" & ");
                    let description = if editor.offers_cover_islands() {
                        format!("{names} · Floating bars with centered Islands")
                    } else if editor.offers_cover_bars() {
                        format!("{names} · Floating bars")
                    } else {
                        names
                    };
                    content.push(label(format!("Cover · {description}"), 12., MUTED));
                } else {
                    content.push(label(
                        "Your widgets, dock and panel stay in place. Select Now to compare.",
                        12.,
                        MUTED,
                    ));
                }
                return column::with_children(content).spacing(8).into();
            }
            if looks && let (Some(preview), Some(profile)) = (&shown, editor.profile()) {
                let config = preview
                    .config
                    .clone()
                    .unwrap_or_else(|| self.config.clone());
                let from_look = |domain| !now && editor.included(domain) && profile.has(domain);
                let pictures = editor.preview_pictures(preview);
                let pills = looks::facts(preview, &config, from_look)
                    .into_iter()
                    .map(|(text, look, icons)| {
                        // The icon fact carries a row of sample icons in
                        // the shape and tint it names.
                        let body: Element<'_, Message> = if icons && !pictures.is_empty() {
                            let mut items: Vec<Element<'_, Message>> =
                                pictures.iter().map(|picture| picture.icon(16)).collect();
                            items.push(label(text, 12., if look { FG } else { MUTED }));
                            row::with_children(items)
                                .spacing(4)
                                .align_y(Alignment::Center)
                                .into()
                        } else {
                            label(text, 12., if look { FG } else { MUTED })
                        };
                        fill(
                            body,
                            Color::TRANSPARENT,
                            if look {
                                accent
                            } else {
                                Color { a: 0.3, ..MUTED }
                            },
                            1.,
                            12.,
                        )
                        .padding([3, 10])
                        .into()
                    })
                    .collect::<Vec<_>>();
                content.push(row::with_children(pills).spacing(6).wrap().into());
                let kept: Vec<&str> = profile
                    .domains()
                    .into_iter()
                    .filter(|domain| !editor.included(*domain))
                    .map(Domain::title)
                    .collect();
                content.push(label(
                    if now {
                        "Your current desktop. Release or select With this look to compare."
                            .to_string()
                    } else if kept.is_empty() {
                        format!(
                            "Outlined items come from {}. Hold the preview to see your desktop.",
                            profile.name
                        )
                    } else {
                        format!(
                            "Unchanged · {}. Hold the preview to compare.",
                            kept.join(", ")
                        )
                    },
                    12.,
                    MUTED,
                ));
            } else {
                content.push(label(
                    format!("Sample desktop · {}", self.setup_islands_status()),
                    12.,
                    MUTED,
                ));
            }
        }
        column::with_children(content).spacing(12).into()
    }
    pub(super) fn selection_section(&self) -> Element<'_, Message> {
        let mut content = Vec::new();
        if let Some(profile) = self.profiles.profile() {
            let title = label(&profile.name, 26., FG);
            content.push(if let Some(description) = self.profiles.description() {
                column::with_children(vec![title, label(description, 13., MUTED)])
                    .spacing(4)
                    .into()
            } else {
                title
            });
        }
        content.push(self.inspector_layout(
            self.selection_scene(),
            self.selection_details(),
            "setup",
        ));
        column::with_children(content).spacing(16).into()
    }
    pub(in crate::settings) fn workspace_apps<'a>(
        &'a self,
        id: &crate::desktop::profiles::ProfileId,
        profile: &crate::desktop::profiles::Profile,
    ) -> Element<'a, Message> {
        use crate::settings::workspace_launch::Edit as W;
        let action = Message::LaunchWorkspace;
        let state = &self.workspace_launch;
        let mut rows = Vec::new();
        if state.edit.as_ref() == Some(id) {
            rows.push(label(
                "Apps open in this order when you start the workspace.",
                13.,
                MUTED,
            ));
            for (index, app) in state.selected.iter().enumerate() {
                let info = state.catalog.as_ref().and_then(|c| c.get(app));
                let name = info.map_or(app.as_str(), |a| a.name.as_str());
                let glyph = info.map_or("application-x-executable-symbolic", |a| a.icon.as_str());
                let unavailable = if info.is_none() && state.catalog.is_some() {
                    " · Unavailable"
                } else {
                    ""
                };
                rows.push(
                    row::with_children(vec![
                        icon::from_name(glyph).size(20).icon().into(),
                        container(label(format!("{name}{unavailable}"), 14., FG))
                            .width(Length::Fill)
                            .into(),
                        button::text("Move up")
                            .on_press_maybe((index > 0).then_some(action(W::Earlier(index))))
                            .into(),
                        button::text("Remove")
                            .on_press(action(W::Toggle(app.clone())))
                            .into(),
                    ])
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .into(),
                );
            }
            rows.push(
                text_input("Find an installed app", &state.query)
                    .on_input(|v| Message::LaunchWorkspace(W::Search(v)))
                    .into(),
            );
            if let Some(catalog) = state.catalog.as_ref() {
                let query = state.query.trim().to_lowercase();
                let mut found = 0;
                for item in state
                    .ordered
                    .iter()
                    .filter_map(|id| catalog.get(id))
                    .filter(|a| {
                        !state.selected.contains(&a.id)
                            && (a.name.to_lowercase().contains(&query)
                                || a.id.to_lowercase().contains(&query))
                    })
                    .take(7)
                {
                    rows.push(
                        button::text(item.name.clone())
                            .leading_icon(icon::from_name(item.icon.as_str()).size(16))
                            .on_press_maybe(
                                (state.selected.len() < 12)
                                    .then(|| action(W::Toggle(item.id.clone()))),
                            )
                            .into(),
                    );
                    found += 1;
                }
                if found == 0 {
                    rows.push(label(
                        if query.is_empty() && !state.selected.is_empty() {
                            "All available apps have been added"
                        } else {
                            "No matching apps"
                        },
                        13.,
                        MUTED,
                    ));
                }
            } else {
                rows.push(label("Reading installed apps…", 13., MUTED));
            }
            rows.push(
                row::with_children(vec![
                    button::suggested("Save apps")
                        .on_press(action(W::Save))
                        .into(),
                    button::text("Cancel").on_press(action(W::Cancel)).into(),
                ])
                .spacing(6)
                .into(),
            );
        } else {
            let n = profile.workspace_apps.len();
            let title = match n {
                0 => "Choose apps to open with this Look".into(),
                1 => "1 workspace app".into(),
                _ => format!("{n} workspace apps"),
            };
            let mut controls = vec![
                button::text("Choose apps…")
                    .on_press_maybe(
                        (state.running.is_none() && self.profiles.writable())
                            .then(|| action(W::Manage(id.clone()))),
                    )
                    .into(),
            ];
            if n > 0 {
                controls.push(
                    button::suggested(if state.running.as_ref() == Some(id) {
                        "Starting…"
                    } else {
                        "Start workspace"
                    })
                    .on_press_maybe(
                        (state.running.is_none() && !self.native_busy && !self.profiles.busy())
                            .then(|| action(W::Start(id.clone()))),
                    )
                    .into(),
                );
            }
            rows.push(group_row(
                "Workspace",
                &title,
                row::with_children(controls).spacing(6).wrap().into(),
            ));
        }
        if let Some((owner, report)) = &state.report
            && owner == id
        {
            rows.push(label(report.clone(), 13., FG));
        }
        group(None, rows)
    }
    fn selection_details(&self) -> Element<'_, Message> {
        let editor = &self.profiles;
        let accent = self.settings_accent();
        let selection = editor.selection();
        let mut items: Vec<Element<'_, Message>> = Vec::new();
        if let Some(error) = editor.load_error() {
            items.push(label("Look that can’t be read", 18., WARN));
            items.push(banner(
                format!("This look can’t be read. {error}"),
                ERROR,
                vec![
                    button::text("Delete")
                        .on_press_maybe(editor.writable().then_some(edit(Edit::Delete(false))))
                        .into(),
                ],
            ));
            if editor.confirm_delete {
                items.push(self.delete_confirm("this unreadable look".into()));
            }
            return section(items);
        }
        let Some(profile) = editor.profile() else {
            items.push(detail_state(
                "Current desktop",
                "Choose a look to compare its changes.",
            ));
            return section(items);
        };
        let saved = matches!(selection, Selection::Saved(_));
        let writable = editor.writable();
        let available = writable
            && !self.native_busy
            && !editor.busy()
            && !editor.theme_loading()
            && editor.theme_problem().is_none();
        let mut library_actions: Vec<Element<'_, Message>> = Vec::new();
        library_actions.extend(self.studio_edit_button(available));
        // Remixing is the studio started from this look (Make a look from
        // this), where any part can come from another look. A built-in
        // look is copied the same way, so only your own looks get a plain
        // copy.
        if editor.mix.is_none() && (saved || self.page == Page::Themes) {
            library_actions.push(
                button::text("Save a copy…")
                    .leading_icon(icon::from_name("edit-copy-symbolic").size(14))
                    .on_press_maybe(
                        available.then_some(edit(Edit::Name(Some(NameAction::Duplicate)))),
                    )
                    .into(),
            );
        }
        if let Selection::Saved(id) = selection
            && id.as_str() != "before-themes"
        {
            items.push(self.workspace_apps(id, profile));
        }
        if let Selection::Saved(id) = selection {
            library_actions.push(
                button::text("Rename…")
                    .on_press_maybe(
                        available.then(|| edit(Edit::Name(Some(NameAction::Rename(id.clone()))))),
                    )
                    .into(),
            );
        }
        if saved && !matches!(selection, Selection::Saved(id) if id.as_str() == "before-themes") {
            library_actions.push(
                button::text("Delete…")
                    .leading_icon(icon::from_name("user-trash-symbolic").size(14))
                    .on_press_maybe(available.then_some(edit(Edit::Delete(false))))
                    .into(),
            );
        }
        let mut export_actions: Vec<Element<'_, Message>> = vec![
            button::text(if editor.sharing() {
                "Cancel image"
            } else {
                "Save image…"
            })
            .id(cosmic::widget::Id::new("profiles-share-image"))
            .on_press_maybe(
                (available || editor.sharing()).then_some(edit(if editor.sharing() {
                    Edit::CancelShare
                } else {
                    Edit::ShareImage
                })),
            )
            .into(),
            button::text(if profile.appearance_only {
                "Theme file (.json)…"
            } else {
                "Look file (.json)…"
            })
            .id(cosmic::widget::Id::new("setup-export-file"))
            .leading_icon(icon::from_name("document-save-as-symbolic").size(14))
            .on_press_maybe(available.then_some(edit(Edit::Export)))
            .into(),
        ];
        if self.page != Page::Themes {
            export_actions.push(
                button::text("Portable package (.halcyon)…")
                    .id(cosmic::widget::Id::new("package-open"))
                    .on_press_maybe(available.then_some(edit(Edit::Package(
                        crate::settings::profiles::packages::Edit::Open,
                    ))))
                    .into(),
            );
        }
        let mut more = Vec::new();
        if !library_actions.is_empty() {
            more.push(label("Library · save without applying", 12., MUTED));
            more.push(row::with_children(library_actions).spacing(6).wrap().into());
        }
        more.push(label("Export", 12., MUTED));
        more.push(row::with_children(export_actions).spacing(6).wrap().into());
        more.push(label(
            "Images use sample content. Personal pictures stay on this computer.",
            12.,
            MUTED,
        ));
        let mut review = self.plan_attention();

        if editor.mix.is_none()
            && let Some(origin) = &profile.composition
        {
            items.push(
                row::with_children(vec![
                    detail_state("Picture from", origin.picture.name.clone()),
                    detail_state("Style from", origin.style.name.clone()),
                    detail_state("Layout from", origin.layout.name.clone()),
                ])
                .spacing(16)
                .wrap()
                .into(),
            );
        }
        items.push(self.disclosure(
            "setup-library-actions",
            "Save and export",
            column::with_children(more).spacing(8).into(),
        ));
        if let Some(origin) = &profile.package {
            items.push(label(
                format!(
                    "Credits: {}",
                    if origin.credits.author.is_empty() && origin.credits.license.is_empty() {
                        "not provided".into()
                    } else {
                        [&origin.credits.author, &origin.credits.license]
                            .into_iter()
                            .filter(|s| !s.is_empty())
                            .map(String::as_str)
                            .collect::<Vec<_>>()
                            .join(" · ")
                    }
                ),
                12.,
                MUTED,
            ));
            if !origin.credits.source.is_empty() {
                items.push(label(&origin.credits.source, 12., MUTED));
            }
        }
        if self.page != Page::Themes {
            items.push(self.setup_sources());
        }

        if editor.mix.is_none()
            && editor.name.as_ref().is_some_and(|name| {
                !matches!(name.action, NameAction::Capture | NameAction::CaptureTheme)
            })
        {
            items.push(self.name_field("Save"));
        }
        if editor.confirm_delete {
            items.push(self.delete_confirm(format!("“{}”", profile.name)));
        }
        items.push(separator());
        if let Selection::Preset(id) = selection
            && let Some(description) = crate::desktop::profiles::islands_description(id)
        {
            let preview_panel = editor.preview().and_then(|p| {
                p.bars
                    .iter()
                    .find(|b| b.kind() == crate::desktop::panels::PanelKind::Panel)
            });
            let customized = preview_panel
                .and_then(|p| p.islands().known().cloned())
                .is_some_and(|s| {
                    self.placement
                        .display
                        .as_ref()
                        .is_some_and(|output| s.outputs.contains_key(output))
                });
            items.push(detail_state("Panel composition", description));
            items.push(label(if !editor.included(Domain::Panel) {
                "Panel is excluded, so your current arrangement stays."
            } else if customized {
                "This display keeps its custom island positions. The look changes the default arrangement."
            } else if !self.desktop.islands.installation.installed() {
                "The standard panel is used until Islands is installed and enabled."
            } else if preview_panel.and_then(|p| p.islands().known().cloned()).is_some_and(|s| !s.enabled) {
                "The panel stays standard. Your arrangement is saved for later."
            } else {
                "Your applets and display-specific arrangements stay in place."
            }, 12., MUTED));
        }
        if !profile.appearance_only {
            review.push(self.parts(profile, accent));
        }
        if !self.previewing_starter_theme() || !self.scene_open() {
            review.extend(self.look_panel_step());
        }
        review.extend(self.plan_states());
        review.extend(items);
        column::with_children(review).spacing(16).into()
    }

    pub(super) fn delete_confirm(&self, name: String) -> Element<'_, Message> {
        self.delete_confirm_actions(name, Edit::Delete(false), Edit::Delete(true))
    }

    fn delete_confirm_actions(
        &self,
        name: String,
        cancel: Edit,
        delete: Edit,
    ) -> Element<'_, Message> {
        let rules = match self.profiles.rules_using {
            0 => String::new(),
            1 => " An automation rule uses it and will stop working.".into(),
            count => format!(" {count} automation rules use it and will stop working."),
        };
        banner(
            format!(
                "Delete {name} from your {}?{rules}",
                if self.page == Page::Themes {
                    "themes"
                } else {
                    "looks"
                }
            ),
            WARN,
            vec![
                button::text("Cancel").on_press(edit(cancel)).into(),
                button::destructive("Delete").on_press(edit(delete)).into(),
            ],
        )
    }

    fn review_layout(
        &self,
        profile: &crate::desktop::profiles::Profile,
    ) -> Option<(
        crate::settings::profiles::signature::Arrangement,
        crate::settings::profiles::signature::Area,
    )> {
        let layout = self.profiles.arrangement()?;
        let area = self
            .profiles
            .signature_area(self.placement.preview_snapshot(), true);
        (layout.fits(area) || profile.has(Domain::WidgetLayout)).then_some((layout, area))
    }

    fn parts_count(&self, profile: &crate::desktop::profiles::Profile) -> (usize, usize) {
        let editor = &self.profiles;
        let domains = profile.domains();
        let selected = domains.iter().filter(|d| editor.included(**d)).count();
        let layout = !profile.has(Domain::WidgetLayout) && self.review_layout(profile).is_some();
        let bars = editor.offers_cover_bars();
        (
            selected + usize::from(bars && editor.cover_bars_selected()),
            domains.len() + usize::from(layout) + usize::from(bars),
        )
    }

    /// Selected themes also offer an opt-in widget layout. Counts and restrictions come
    /// from the same plan that gates Apply; an omitted domain stays untouched.
    /// Each part is a chip with what the look sets in it; pointing at one
    /// rings that part in the preview.
    fn parts<'a>(
        &'a self,
        profile: &'a crate::desktop::profiles::Profile,
        accent: Color,
    ) -> Element<'a, Message> {
        let editor = &self.profiles;
        let plan = editor.plan();
        let arrangement = self.review_layout(profile);
        let optional = arrangement.is_some();
        let mut domains = profile.domains();
        let (on_count, total) = self.parts_count(profile);
        if optional && !profile.has(Domain::WidgetLayout) {
            domains.push(Domain::WidgetLayout);
        }
        let mut rows = vec![
            row::with_children(vec![
                container(self.help(
                    "setup-include",
                    "Parts to apply",
                    "Only selected parts change. Turn a part off to keep its current settings.",
                ))
                .width(Length::Fill)
                .into(),
                label(format!("{on_count} of {total}"), 12., MUTED),
            ])
            .align_y(Alignment::Center)
            .into(),
        ];
        let shortcuts = looks::part_choices(&domains, editor.installed.constellations);
        if self.page == Page::DesktopProfiles
            && self.previewing_starter_theme()
            && editor.installed.constellations
            && profile.has(Domain::Appearance)
            && profile.has(Domain::Wallpaper)
            && let Selection::Preset(id) = editor.selection()
            && let Some(preset) = editor.presets().iter().find(|p| p.id == *id)
        {
            rows.insert(0, self.constellation_choices(preset));
        } else if !self.previewing_starter_theme() && shortcuts.len() > 1 {
            use crate::settings::profiles::Parts;
            let choices = shortcuts.into_iter();
            let current = choices.clone().find(|choice| {
                domains
                    .iter()
                    .all(|d| choice.includes(*d) == editor.included(*d))
            });
            rows.push(
                row::with_children(
                    choices
                        .map(|choice| {
                            let selected = current == Some(choice);
                            button::custom(label(choice.title(), 12., FG))
                                .class(nav_style(selected, accent))
                                .selected(selected)
                                .padding([5, 10])
                                .id(cosmic::widget::Id::new(choice.id()))
                                .on_press(edit(Edit::Parts(choice)))
                                .into()
                        })
                        .collect::<Vec<_>>(),
                )
                .spacing(6)
                .wrap()
                .into(),
            );
            if current == Some(Parts::KeepConstellation) {
                let name = editor
                    .constellation_name
                    .as_deref()
                    .unwrap_or("your current Constellation");
                rows.push(label(format!("COSMIC keeps the colors and wallpaper from {name}. Halcyon applies the parts selected below."), 13., MUTED));
                rows.push(
                    button::text("Choose a Constellation in COSMIC Settings")
                        .on_press(Message::OpenDesktop("appearance"))
                        .into(),
                );
            }
        }
        // On a short window each chip is one line, so every part shows
        // without scrolling.
        let short = self.window.height > 0. && self.window.height < 760.;
        let paired = short && optional && editor.offers_cover_bars();
        let mut layout_buttons = Vec::new();
        let mut chips = Vec::new();
        let make_chip = |title: &'static str, symbol: &'static str, note: String, on, blocked| {
            let compact = paired && note.is_empty();
            button::custom(
                row::with_children(vec![
                    icon::from_name(symbol).size(18).icon().into(),
                    if note.is_empty() {
                        container(label(title, 13., if on { FG } else { MUTED }))
                            .width(Length::Fill)
                            .into()
                    } else if short {
                        row::with_children(vec![
                            label(title, 13., if on { FG } else { MUTED }),
                            container(super::desktop::line(
                                note,
                                11.,
                                if blocked { WARN } else { MUTED },
                            ))
                            .width(Length::Fill)
                            .into(),
                        ])
                        .spacing(8)
                        .align_y(Alignment::Center)
                        .width(Length::Fill)
                        .into()
                    } else {
                        column::with_children(vec![
                            label(title, 13., if on { FG } else { MUTED }),
                            super::desktop::line(note, 11., if blocked { WARN } else { MUTED }),
                        ])
                        .spacing(1)
                        .width(Length::Fill)
                        .into()
                    },
                    if blocked {
                        label("Needs attention", 11., WARN)
                    } else {
                        icon::from_name(if on {
                            "checkbox-checked-symbolic"
                        } else {
                            "checkbox-symbolic"
                        })
                        .size(16)
                        .icon()
                        .into()
                    },
                ])
                .spacing(if compact { 6 } else { 10 })
                .align_y(Alignment::Center),
            )
            .class(nav_style(on, accent))
            .selected(on)
            .padding(if compact {
                [5, 7]
            } else if short {
                [5, 10]
            } else {
                [6, 10]
            })
            .width(Length::Fill)
        };
        for domain in domains {
            let matching = arrangement.filter(|_| domain == Domain::WidgetLayout);
            let on = profile.has(domain) && editor.included(domain);
            let part = plan.and_then(|plan| plan.domains.iter().find(|p| p.domain == domain));
            let blocked = on && part.is_some_and(|part| !part.blocked.is_empty());
            let note = if let Some((layout, _)) = matching {
                if short {
                    layout.names(", ")
                } else if on {
                    format!("Replaces layout with {}", layout.names(" & "))
                } else {
                    format!("Optional · {}", layout.names(" & "))
                }
            } else if on && part.is_some_and(|p| p.center_panel) {
                "Centered Islands".to_owned()
            } else if on && part.is_some_and(|p| p.keeps_islands) {
                "Keeps your groups".to_owned()
            } else if on && part.is_some_and(|p| p.recheck_components) {
                if matches!(domain, Domain::Panel | Domain::Dock) {
                    "Keeps your applets".into()
                } else {
                    "Available parts only".into()
                }
            } else if on {
                looks::part_note(profile, domain)
            } else {
                "Keeps yours".to_string()
            };
            let pair_widget = paired && matching.is_some() && !blocked;
            let chip = make_chip(
                if pair_widget {
                    "Widgets"
                } else {
                    domain.title()
                },
                looks::part_icon(domain),
                if pair_widget { String::new() } else { note },
                on,
                blocked,
            )
            .id(cosmic::widget::Id::new(format!(
                "setup-include-{}",
                format!("{domain:?}").to_lowercase()
            )))
            .name(if let Some((layout, _)) = matching {
                if on {
                    "Widget layout, selected. Keep my current layout instead".to_string()
                } else {
                    format!(
                        "Widget layout, optional. Replace my layout with {}",
                        layout.names(" and ")
                    )
                }
            } else if part.is_some_and(|p| p.center_panel) {
                "Panel, selected. Applies colors and centers Islands".to_string()
            } else if part.is_some_and(|p| p.keeps_islands) {
                format!("{}, selected. Keeps your groups", domain.title())
            } else {
                format!(
                    "{}: {}",
                    domain.title(),
                    if on { "applies" } else { "keeps yours" }
                )
            })
            .on_press(edit(if let Some((_, area)) = matching {
                Edit::SignatureLayout((!on).then_some(area.size))
            } else {
                Edit::Include(domain, !on)
            }));
            let chip = cosmic::widget::mouse_area(chip)
                .on_enter(edit(Edit::Highlight(Some(domain))))
                .on_exit(edit(Edit::Highlight(None)))
                .into();
            if pair_widget {
                layout_buttons.push(chip);
            } else {
                chips.push(chip);
            }
        }
        if editor.offers_cover_bars() {
            let on = editor.cover_bars_selected();
            let note = if !layout_buttons.is_empty() {
                ""
            } else if editor.offers_cover_islands() && (!on || editor.centers_panel()) {
                "Floating · Centered Islands"
            } else {
                "Floating"
            };
            layout_buttons.push(
                make_chip(
                    "Bar shapes",
                    "video-display-symbolic",
                    note.into(),
                    on,
                    false,
                )
                .id("setup-include-bar-shapes".into())
                .name(if on {
                    "Bar shapes, selected. Restore my bar shapes"
                } else {
                    "Use the cover’s floating bars"
                })
                .on_press(edit(Edit::CoverBars(!on)))
                .into(),
            );
        }
        if !layout_buttons.is_empty() {
            chips.push(row::with_children(layout_buttons).spacing(6).into());
        }
        rows.push(
            column::with_children(chips)
                .spacing(if short { 4 } else { 6 })
                .into(),
        );
        if profile.local_member().is_some() {
            rows.push(label(
                "Personal pictures and display arrangements stay on this computer and are omitted on export.",
                12., MUTED,
            ));
        }
        column::with_children(rows).spacing(8).into()
    }

    /// Blockers, overlapping drafts, a stale preview and missing components
    /// stay visible; every change is listed on demand.
    fn plan_attention(&self) -> Vec<Element<'_, Message>> {
        let editor = &self.profiles;
        let mut items = Vec::new();
        let Some(plan) = editor.plan() else {
            return Vec::new();
        };
        if editor.stale() {
            items.push(review_warning(
                "Review the current changes before applying.",
                vec![
                    button::standard("Review changes")
                        .on_press(edit(Edit::Replan))
                        .into(),
                ],
            ));
        }
        // A saved look still names its missing picture, so its existing
        // blocker can offer both actions. A preset can keep the wallpaper
        // without a blocker and still needs a way to check again.
        let picture_missing = match editor.selection() {
            Selection::Preset(id) => editor.picture_missing(id),
            _ => editor.profile().and_then(bundled_name).is_some_and(|name| {
                !crate::desktop::wallpaper::bundled_present(&editor.bundled_dir(), name)
            }),
        };
        let blocked_picture = picture_missing
            && plan
                .domains
                .iter()
                .any(|part| part.domain == Domain::Wallpaper && !part.blocked.is_empty());
        let check_pictures = || {
            button::standard("Check again")
                .id(cosmic::widget::Id::new("look-get-pictures"))
                .on_press_maybe((editor.writable() && !self.busy).then_some(Message::CheckPictures))
                .into()
        };
        if picture_missing && !blocked_picture {
            items.push(review_warning(
                crate::desktop::profiles::PICTURE_NOT_INSTALLED,
                vec![check_pictures()],
            ));
        }
        let blocked = plan.blocking_reasons();
        if !blocked.is_empty() {
            // A part that can't be applied can be left out to apply the rest.
            let others = plan.domains.iter().any(|part| part.blocked.is_empty());
            let mut actions: Vec<Element<'_, Message>> = Vec::new();
            // A vertical bar over Islands: one explicit choice turns
            // Islands off for that bar and applies the look.
            if plan.only_islands_conflicts() {
                let mut sides = plan
                    .domains
                    .iter()
                    .filter(|part| part.islands_conflict)
                    .map(|part| part.domain);
                let action = match (sides.next(), sides.next()) {
                    (Some(Domain::Panel), None) => "Apply with a side panel",
                    (Some(Domain::Dock), None) => "Apply with a side dock",
                    _ => "Apply with side bars",
                };
                actions.push(
                    button::suggested(action)
                        .id(cosmic::widget::Id::new("looks-islands-off"))
                        .on_press_maybe(
                            (!self.native_busy && editor.can_apply_with_side_bars())
                                .then_some(edit(Edit::ApplyWithoutIslands)),
                        )
                        .into(),
                );
            }
            actions.extend(
                plan.domains
                    .iter()
                    .filter(|part| !part.blocked.is_empty() && others)
                    .map(|part| {
                        let title = match part.domain {
                            Domain::Panel if part.islands_conflict => "Keep my panel".into(),
                            Domain::Dock if part.islands_conflict => "Keep my dock".into(),
                            _ => format!("Leave out {}", part.domain.title()),
                        };
                        button::standard(title)
                            .id(cosmic::widget::Id::new(format!(
                                "look-leave-out-{}",
                                part.domain.key()
                            )))
                            .on_press(edit(Edit::Include(part.domain, false)))
                            .into()
                    }),
            );
            if blocked_picture {
                actions.push(check_pictures());
            }
            items.push(review_warning(reasons(&blocked), actions));
        }
        items
    }

    fn plan_states(&self) -> Vec<Element<'_, Message>> {
        let editor = &self.profiles;
        let Some(plan) = editor.plan() else {
            return Vec::new();
        };
        let mut items = Vec::new();
        let warnings: Vec<String> = plan
            .domains
            .iter()
            .flat_map(|part| part.warnings.iter().cloned())
            .collect();
        // Don't clip names of missing fonts, icon packs or applets. After
        // installing them, recheck this same selection without reopening it.
        if plan.domains.iter().any(|part| part.recheck_components) {
            let mut rows = vec![
                split(
                    label("Unavailable here", 13., FG),
                    button::text("Check again")
                        .id("look-check-components".into())
                        .on_press_maybe(
                            (!self.native_busy && !editor.busy())
                                .then_some(edit(Edit::CheckComponents)),
                        )
                        .into(),
                ),
                label(reasons(&warnings), 12., MUTED),
            ];
            if plan.domains.iter().any(|part| part.missing_icon_theme) {
                rows.push(
                    button::text("Find icon packs")
                        .id("look-find-icons".into())
                        .padding([3, 0])
                        .on_press(Message::SearchResult(
                            crate::settings::navigation::GET_MORE_ICONS,
                        ))
                        .into(),
                );
            }
            items.push(section(rows));
        } else if let Some(first) = warnings.first() {
            let mut parts = vec![
                container(line(first.clone(), 12., WARN))
                    .width(Length::Fill)
                    .into(),
            ];
            if warnings.len() > 1 {
                parts.push(label(format!("+{} more", warnings.len() - 1), 12., MUTED));
            }
            items.push(
                row::with_children(parts)
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .into(),
            );
        }
        if !plan.has_blockers() && warnings.is_empty() && plan.is_empty() {
            items.push(label("Already matches your desktop.", 12., MUTED));
        }
        if plan.domains.iter().any(|part| {
            !part.changes.is_empty() || !part.warnings.is_empty() || !part.blocked.is_empty()
        }) {
            items.push(
                button::text(if editor.details {
                    "Hide changes"
                } else {
                    "Review changes"
                })
                .trailing_icon(
                    icon::from_name(if editor.details {
                        "go-up-symbolic"
                    } else {
                        "go-down-symbolic"
                    })
                    .size(14),
                )
                .on_press(edit(Edit::Details(!editor.details)))
                .into(),
            );
        }
        if editor.details {
            items.push(plan_details(plan));
        }
        items
    }

    /// Setups can open before the Dock editor. Its own cached observation is
    /// authoritative, including the baseline behind a selected candidate.
    fn setup_panel_baseline(&self) -> Option<crate::desktop::panels::PanelDraft> {
        let kind = crate::desktop::panels::PanelKind::Panel;
        let panel = self
            .profiles
            .preview()?
            .bars
            .iter()
            .find(|p| p.kind() == kind)?;
        let mut snapshot = panel.clone().into_snapshot();
        if let Some(plan) = self.profiles.plan() {
            snapshot = original_snapshot(snapshot, plan.patch());
        }
        Some(crate::desktop::panels::PanelDraft::from_snapshot(
            kind, snapshot,
        ))
    }

    fn setup_islands_status(&self) -> &'static str {
        let shown = if self.profiles.showing_now() {
            self.setup_panel_baseline()
        } else {
            self.profiles.preview().and_then(|preview| {
                preview
                    .bars
                    .iter()
                    .find(|p| p.kind() == crate::desktop::panels::PanelKind::Panel)
                    .cloned()
            })
        };
        if !self.desktop.islands.installation.installed() {
            "Standard panel · Islands unavailable"
        } else if shown
            .and_then(|p| p.islands().known().cloned())
            .is_some_and(|s| s.enabled)
        {
            match self.panel_host() {
                Host::Running => "Islands layout · your applet groups",
                Host::SignIn => "Islands at next sign-in",
                Host::Restoring => "Standard panel at next sign-in",
                _ => "Saved Islands layout",
            }
        } else {
            "Standard bar shape"
        }
    }

    pub(super) fn profiles_page(&self) -> Element<'_, Message> {
        if let Some(package) = &self.profiles.package {
            return self.package_page(package);
        }
        if self.profiles.studio.is_some() && self.page == Page::DesktopProfiles {
            return self.studio_page();
        }
        let editor = &self.profiles;
        let accent = self.settings_accent();
        let reviewing = editor.mix.is_some()
            || editor.profile().is_some()
            || editor.selection() != &Selection::Current
            || editor.load_error().is_some();
        let mut items: Vec<Element<'_, Message>> = if reviewing {
            // The header's link returns to Looks; the selection names itself.
            let mut head = Vec::new();
            if editor.mix.is_some() {
                head.push(heading(
                    "Make a look from parts",
                    "Pick which look each part comes from.",
                ));
            }
            head.push(super::windows::store_pill(editor.store(), accent));
            head
        } else {
            vec![split(
                heading(
                    "Looks",
                    "Preview a look, then choose which parts to apply.",
                ),
                // Two ways to a look of your own: save the desktop as it
                // is, or make one in the studio. Importing waits behind ⋯.
                row::with_children(vec![
                    button::standard("Save current desktop…")
                        .id(cosmic::widget::Id::new("setup-save-current"))
                        .on_press_maybe(
                            (editor.writable() && !editor.busy())
                                .then_some(edit(Edit::Name(Some(NameAction::Capture)))),
                        )
                        .into(),
                    button::suggested("Create a look…")
                        .id(cosmic::widget::Id::new("looks-make"))
                        .on_press(Message::ToggleHelp("looks-make"))
                        .into(),
                    button::icon(icon::from_name("view-more-symbolic").size(18))
                        .id(cosmic::widget::Id::new("looks-more"))
                        .selected(self.help_open == Some("looks-more"))
                        .on_press(Message::ToggleHelp("looks-more"))
                        .apply(|control| super::tip::tip(control, "Import a look")),
                ])
                .spacing(6)
                .align_y(Alignment::Center)
                .into(),
            )]
        };
        if !reviewing {
            items.extend(self.look_widgets_banner());
        }
        // Make a look: the studio from your desktop or from a blank look,
        // or a look put together from parts of others. A look of the
        // gallery starts the studio from its own review.
        if !reviewing && self.help_open == Some("looks-make") {
            items.push(
                column::with_children(vec![
                    row::with_children(
                        [container(label("Start from", 13., MUTED))
                            .width(Length::Fill)
                            .into()]
                        .into_iter()
                        .chain(self.studio_starts())
                        .chain([button::standard("Parts of other looks…")
                            .id(cosmic::widget::Id::new("mix-start"))
                            .on_press(edit(Edit::MixStart))
                            .into()])
                        .collect::<Vec<_>>(),
                    )
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .wrap()
                    .into(),
                    label(
                        "To start from a built-in look, open it and choose Make a look from this.",
                        12.,
                        MUTED,
                    ),
                ])
                .spacing(6)
                .into(),
            );
        }
        if !reviewing && self.help_open == Some("looks-more") {
            items.push(
                row::with_children(vec![
                    cosmic::iced::widget::space().width(Length::Fill).into(),
                    button::standard("Import a look…")
                        .id(cosmic::widget::Id::new("discovery-import"))
                        .on_press_maybe(
                            (editor.writable() && !self.native_busy).then_some(edit(Edit::Import)),
                        )
                        .into(),
                ])
                .spacing(6)
                .wrap()
                .into(),
            );
        }
        // As on Dock and Panel: what is wrong and a way on; the footer
        // says why, with the technical text under Details.
        if editor.unavailable().is_some() {
            items.push(unreadable_banner("looks-retry", edit(Edit::Retry)));
            return column::with_children(items).spacing(16).into();
        }
        items.extend(super::windows::recovery_banner(
            editor.recovery(),
            editor.writable(),
            edit(Edit::Recover),
            edit(Edit::KeepRecovery),
        ));
        if !editor.notes.is_empty() {
            items.push(
                column::with_children(
                    editor
                        .notes
                        .iter()
                        .map(|note| label(note.clone(), 12., MUTED))
                        .collect::<Vec<_>>(),
                )
                .spacing(4)
                .into(),
            );
        }
        if editor.mix.is_some() {
            items.push(self.mix_board());
        } else if reviewing {
            items.push(self.selection_section());
        } else {
            if editor
                .name
                .as_ref()
                .is_some_and(|name| name.action == NameAction::Capture)
            {
                items.push(self.name_field("Save"));
            }
            // Time of day as a card on top, then the looks themselves.
            items.push(self.looks_schedule());
            items.extend(self.your_looks());
            items.push(self.looks_gallery());
        }
        column::with_children(items)
            .spacing(if reviewing { 20 } else { 16 })
            .into()
    }

    /// Saved whole-desktop looks, newest first, when there are any.
    fn your_looks(&self) -> Option<Element<'_, Message>> {
        let entries = self.profiles.library().ok()?;
        let last_applied = self.profiles.last_applied();
        let rows: Vec<Element<'_, Message>> = entries
            .iter()
            .filter(|entry| entry.profile.as_ref().map_or(true, |p| !p.appearance_only))
            .map(|entry| {
                let last = last_applied.as_ref() == Some(&Selection::Saved(entry.id.clone()));
                let mut items = match &entry.profile {
                    Ok(profile) => vec![library::identity(profile, self.settings_accent())],
                    Err(_) => vec![detail_state(
                        "Look that can’t be read",
                        "Open it to remove it",
                    )],
                };
                if last && entry.profile.is_ok() {
                    items.push(pill("Last applied", self.settings_accent()));
                }
                items.push(icon::from_name("go-next-symbolic").size(16).icon().into());
                button::custom(
                    row::with_children(items)
                        .spacing(12)
                        .align_y(Alignment::Center),
                )
                .id(cosmic::widget::Id::new(format!(
                    "saved-look-{}",
                    entry.id.as_str()
                )))
                .class(nav_style(false, self.settings_accent()))
                .padding([4, 0])
                .width(Length::Fill)
                .on_press(edit(Edit::Select(Selection::Saved(entry.id.clone()))))
                .into()
            })
            .collect();
        (!rows.is_empty()).then(|| group(Some("Your looks"), rows))
    }

    /// Every built-in look as a picture; choosing one opens its preview.
    fn looks_gallery(&self) -> Element<'_, Message> {
        let editor = &self.profiles;
        use crate::desktop::profiles::STARTER_THEMES;
        let mut ids: Vec<&str> = crate::desktop::profiles::discovery::CURATED.to_vec();
        for id in ["halcyon", "focus", "paper", "rose", "calm", "evening"] {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        // Handcrafted looks from resources/looks, by file name.
        ids.extend(
            crate::desktop::profiles::built_in_looks()
                .iter()
                .map(|look| look.id)
                .filter(|id| !ids.contains(id))
                .collect::<Vec<_>>(),
        );
        ids.push(crate::desktop::profiles::CLEAN);
        let [signature, others @ ..] = STARTER_THEMES;
        let gallery = |ids: Vec<&str>| {
            let tiles = ids
                .into_iter()
                .filter_map(|id| editor.presets().iter().find(|p| p.id == id))
                .map(|preset| self.preset_tile(preset))
                .collect::<Vec<_>>();
            row::with_children(tiles).spacing(16).wrap().into()
        };
        // Lead with the reversible visual changes. Layout replacements
        // remain easy to compare, but their scope is explicit before a click.
        ids.retain(|id| !STARTER_THEMES.contains(id));
        let section = |title: &'static str, hint: &'static str| {
            split(text::heading(title).into(), label(hint, 13., MUTED))
        };
        column::with_children(vec![
            section(
                "Desktop themes",
                "Wallpaper and style · Optional widgets and bar shapes",
            ),
            gallery(vec![signature]),
            gallery(others.to_vec()),
            cosmic::widget::space().height(4).into(),
            section("Desktop setups", "Can rearrange widgets, dock and panel"),
            gallery(ids),
        ])
        .spacing(8)
        .into()
    }

    /// Less frequent ways to use looks, as plain rows.
    /// The time-of-day row, shown first on Looks.
    fn looks_schedule(&self) -> Element<'_, Message> {
        // What it does right now stays visible on the card.
        let (schedule, line) = match self.automation.settings() {
            Ok(settings) if settings.enabled && !settings.rules.is_empty() => (
                "On",
                crate::automation::status::status_with_solar(
                    settings,
                    &self.automation.state,
                    &chrono::Local,
                    chrono::Utc::now(),
                    self.automation.manual_at,
                    self.config.clock.format_24h,
                    &self.automation.solar,
                )
                .headline,
            ),
            _ => (
                "Off",
                "Switch your look or widget style by morning, evening and night".into(),
            ),
        };
        group(
            None,
            vec![
                button::custom(
                    row::with_children(vec![
                        icon::from_name("alarm-symbolic").size(20).icon().into(),
                        container(detail_state("Time of day", line))
                            .width(Length::Fill)
                            .into(),
                        label(schedule, 13., MUTED),
                        icon::from_name("go-next-symbolic").size(16).icon().into(),
                    ])
                    .spacing(12)
                    .align_y(Alignment::Center),
                )
                .id(cosmic::widget::Id::new("presets-schedules"))
                .class(nav_style(false, self.settings_accent()))
                .padding([4, 0])
                .width(Length::Fill)
                .on_press(Message::Page(Page::DesktopAutomation))
                .into(),
            ],
        )
    }

    /// "Apply 4 of 6 parts" on Looks, so the count of parts that change is
    /// always in view.
    pub(in crate::settings) fn apply_label(&self) -> String {
        let editor = &self.profiles;
        if self.page == Page::Themes {
            return "Apply appearance".into();
        }
        match editor
            .profile()
            .filter(|_| self.page == Page::DesktopProfiles && editor.mix.is_none())
        {
            Some(profile) if !profile.appearance_only => {
                let (on, total) = self.parts_count(profile);
                let all_included = profile.domains().into_iter().all(|d| editor.included(d));
                match (on, total) {
                    _ if all_included && editor.signature_selected() => "Apply with widgets".into(),
                    _ if all_included && self.previewing_starter_theme() => "Apply theme".into(),
                    (_, 1) => "Apply look".into(),
                    (on, total) if on == total => format!("Apply all {total} parts"),
                    (on, total) => format!("Apply {on} of {total} parts"),
                }
            }
            _ => "Apply look".into(),
        }
    }

    pub(super) fn profiles_actions(&self) -> Element<'_, Message> {
        let editor = &self.profiles;
        if editor.package.is_some() {
            return column::with_children(vec![self.simple_status(), self.package_actions()])
                .into();
        }
        if editor.studio.is_some() && self.page == Page::DesktopProfiles {
            return self.studio_actions();
        }
        // Repair/reset previews can be based on Current without selecting a
        // preset. Their active profile still needs an explicit confirmation.
        if !editor.review_open() {
            return self.simple_status();
        }
        // Appearance applies as you choose; the footer only asks for a
        // decision when the change cannot apply on its own.
        if self.page == Page::Themes
            && editor.conflicts().is_empty()
            && editor.theme_problem().is_none()
            && editor
                .custom
                .as_deref()
                .is_none_or(|text| crate::settings::wallpaper::parse_rgb(text).is_some())
        {
            return self.simple_status();
        }
        let problem = self.page_error().unwrap_or_else(|| {
            editor.theme_problem().unwrap_or(if self.native_busy {
                "Saving…"
            } else if editor.theme_loading() {
                "Finding wallpaper colors…"
            } else if !editor.conflicts().is_empty() {
                "Choose which values to keep"
            } else if editor
                .custom
                .as_deref()
                .is_some_and(|text| crate::settings::wallpaper::parse_rgb(text).is_none())
            {
                "Enter a complete color or discard the preview"
            } else {
                "Your desktop hasn’t changed yet"
            })
        });
        let mut extra: Vec<Element<'_, Message>> = Vec::new();
        if !editor.conflicts().is_empty() {
            extra.push(
                button::text("Review conflicts")
                    .id("review-preview-conflicts".into())
                    .on_press(Message::ReviewPreviewConflicts)
                    .into(),
            );
        }
        if editor.mix.is_some() && editor.profile().is_some() {
            extra.push(
                button::text(if editor.name.is_some() {
                    "Save look"
                } else {
                    "Save look…"
                })
                .id(cosmic::widget::Id::new("mix-save"))
                .on_press_maybe(
                    (editor.writable()
                        && !self.native_busy
                        && !editor.theme_loading()
                        && editor.theme_problem().is_none())
                    .then_some(edit(if editor.name.is_some() {
                        Edit::NameSubmit
                    } else {
                        Edit::Name(Some(NameAction::SaveMix))
                    })),
                )
                .into(),
            );
        }
        let apply = button::suggested(self.apply_label())
            .id("profiles-confirm".into())
            .on_press_maybe((editor.can_apply() && !self.native_busy).then_some(edit(Edit::Apply)))
            .into();
        let status = if self.page_error().is_some() {
            self.error_line(problem)
        } else {
            label(problem, 12., MUTED).into()
        };
        let bar = self.preview_bar(
            status,
            editor.can_undo_step(),
            extra,
            edit(Edit::Discard),
            "profiles-discard",
            apply,
        );
        bar
    }

    pub(super) fn preview_conflicts(&self) -> Element<'_, Message> {
        let rows = self.profiles.conflict_values().iter().map(|conflict| {
            let choices = row::with_children(vec![
                button::text("Keep current")
                    .id(cosmic::widget::Id::new(format!(
                        "conflict-current-{}",
                        conflict.id
                    )))
                    .on_press(edit(Edit::ResolveValueConflict(conflict.id.clone(), false)))
                    .into(),
                button::standard("Use my preview")
                    .id(cosmic::widget::Id::new(format!(
                        "conflict-preview-{}",
                        conflict.id
                    )))
                    .on_press(edit(Edit::ResolveValueConflict(conflict.id.clone(), true)))
                    .into(),
            ])
            .spacing(8)
            .wrap()
            .into();
            pages::section(vec![
                detail_state(conflict.label.clone(), conflict.domain.title()),
                label(format!("Current: {}", conflict.current), 12., MUTED),
                label(format!("Preview: {}", conflict.preview), 12., FG),
                choices,
            ])
        });
        container(
            column::with_children(
                std::iter::once(heading(
                    "Changed elsewhere",
                    "Choose which value to keep. Other changes stay intact.",
                ))
                .chain(rows)
                .collect::<Vec<_>>(),
            )
            .spacing(10),
        )
        .id("preview-conflicts")
        .width(Length::Fill)
        .into()
    }
}

/// Every part: what would change, what to know and what prevents it.
fn plan_details<'a>(plan: &ProfilePlan) -> Element<'a, Message> {
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    for part in &plan.domains {
        let count = part.changes.len();
        let mut lines = vec![
            label(
                format!(
                    "{} · {} {}",
                    part.domain.title(),
                    count,
                    if count == 1 { "change" } else { "changes" }
                ),
                12.,
                FG,
            ),
            label(domain_hint(part.domain), 11., MUTED),
        ];
        if part.changes.is_empty() && part.blocked.is_empty() {
            lines.push(label("No changes", 11., MUTED));
        } else if !part.changes.is_empty() {
            lines.push(label(part.changes.join(", "), 11., MUTED));
        }
        for warning in &part.warnings {
            lines.push(label(warning.clone(), 11., WARN));
        }
        for reason in &part.blocked {
            lines.push(label(reason.clone(), 11., ERROR));
        }
        for note in &part.notes {
            lines.push(label(note.clone(), 11., MUTED));
        }
        rows.push(column::with_children(lines).spacing(3).into());
    }
    column::with_children(rows).spacing(10).into()
}

#[cfg(test)]
mod image_tests {
    use super::*;

    #[test]
    fn fb13_illustrative_readings_never_leave_partial_lines_in_short_cards() {
        use crate::native_test::Native;
        use cosmic::iced::Size;

        for (size, scale) in [([180., 113.], 0.5), ([240., 180.], 2. / 3.)] {
            // Thumbnails are inert and deliberately expose no child operations.
            // Check the real card at the logical size the thumbnail lays out.
            let mut config = Config::default();
            let [width, height] = size.map(|n| n / scale);
            let mut source = Native::new(Size::new(width, height));
            let view = |height| crate::app::settings_devbox_preview_at(&config, height);
            let readings = source.placed_text(view(height));
            assert!(readings.len() >= 3);
            for name in ["CPU", "Memory", "Disk"] {
                assert!(
                    readings.iter().any(|(s, _)| s == name),
                    "{size:?}: missing {name}"
                );
            }
            assert!(source.scrollables(view(height)).is_empty());
            // Compare each shared label against an uncropped card. Each row
            // uses its own font size and has to fit in its entirety.
            source.size.height = 520.;
            let full = source.placed_text(view(520.));
            // Empty text nodes draw indicator tracks and spacers, not readings.
            for (name, rect) in readings.iter().filter(|(name, _)| !name.is_empty()) {
                assert!(rect.height > 0., "hidden {name}");
                assert!(
                    rect.y >= 0. && (rect.y + rect.height) * scale <= size[1] + 0.01,
                    "{name} at {size:?}: {rect:?}"
                );
                if let Some((_, reference)) = full.iter().find(|(s, _)| s == name) {
                    assert!(
                        rect.height + 0.01 >= reference.height,
                        "partial {name}: {rect:?}"
                    );
                }
            }
            let mut tile = Native::new(Size::new(size[0], size[1]));
            let draw = |config: &Config| card(Widget::Devbox, size, config, scale);
            let before = tile.render(draw(&config), &cosmic::Theme::dark());
            config.devbox.cpu = false;
            let after = tile.render(draw(&config), &cosmic::Theme::dark());
            assert!(
                before.iter().zip(&after).filter(|(a, b)| a != b).count() > 100,
                "the rendered thumbnail must reflect the visible metrics"
            );
        }
    }

    #[test]
    fn fb06_setup_clock_thumbnail_uses_the_selected_native_face() {
        use crate::native_test::Native;
        use cosmic::iced::Size;
        let mut config = Config::default();
        let mut native = Native::new(Size::new(245., 100.));
        config.clock.face = Some(crate::widget_style::resolver::ClockFace::Digital);
        let digital = native.render(
            card(Widget::Clock, [245., 100.], &config, 0.5),
            &cosmic::Theme::dark(),
        );
        config.clock.face = Some(crate::widget_style::resolver::ClockFace::Analog);
        let analog = native.render(
            card(Widget::Clock, [245., 100.], &config, 0.5),
            &cosmic::Theme::dark(),
        );
        assert!(
            digital
                .chunks_exact(4)
                .zip(analog.chunks_exact(4))
                .filter(|(a, b)| a != b)
                .count()
                > 100,
            "setup scene retained a digital placeholder"
        );
    }

    #[test]
    fn redesign_candidate_removing_custom_size_returns_to_natural_geometry() {
        let automatic = Config::default();
        let mut snapshot = crate::layout_state::read(&automatic);
        let clock = snapshot
            .widgets
            .iter_mut()
            .find(|w| w.key == "clock")
            .unwrap();
        clock.natural_size = Some([360., 140.]);
        clock.size = [800., 360.];
        let candidate = scene_geometry(snapshot.clone(), &automatic);
        assert_eq!(
            candidate
                .widgets
                .iter()
                .find(|w| w.key == "clock")
                .unwrap()
                .size,
            [360., 140.]
        );
        let mut custom = automatic.clone();
        custom.widget_sizes.insert("clock".into(), [800., 360.]);
        let current = scene_geometry(snapshot, &custom);
        assert_eq!(
            current
                .widgets
                .iter()
                .find(|w| w.key == "clock")
                .unwrap()
                .size,
            crate::layout::sized(Widget::Clock, [800., 360.], current.screen)
        );
    }

    #[test]
    fn comparison_restores_captured_defaults_without_mutating_candidate() {
        use crate::desktop::panels::{PanelDraft, PanelKind};
        use crate::desktop::store::{
            ConfigKey, DesktopPatch, KeyEntry, RawValue, Snapshot, widget::WidgetPatch,
        };
        use serde_json::json;
        let opacity = ConfigKey::new(PanelKind::Dock.namespace(), 1, "opacity").unwrap();
        let output = ConfigKey::new(PanelKind::Dock.namespace(), 1, "output").unwrap();
        let proposed = RawValue::parse("0.2").unwrap();
        let inherited = RawValue::parse("0.9").unwrap();
        let binding = RawValue::parse("Name(\"DP-1\")").unwrap();
        let mut snapshot = Snapshot::default();
        snapshot.insert(
            opacity.clone(),
            KeyEntry {
                user: Some(proposed.clone()),
                system: Some(inherited.clone()),
            },
        );
        snapshot.insert(
            output.clone(),
            KeyEntry {
                user: Some(binding.clone()),
                system: None,
            },
        );
        let mut native = DesktopPatch::new();
        native.set(opacity.clone(), None, Some(proposed));
        let defaults = Config::default();
        let mut config = defaults.clone();
        config.clock.format_24h = !defaults.clock.format_24h;
        config.clock.show_date = !defaults.clock.show_date;
        let mut widgets = WidgetPatch::new();
        widgets
            .set(
                "/clock/format_24h",
                None,
                Some(json!(config.clock.format_24h)),
            )
            .unwrap();
        let candidate = crate::settings::profiles::Preview {
            bars: vec![PanelDraft::from_snapshot(PanelKind::Dock, snapshot.clone())],
            bar_space: Vec::new(),
            appearance: None,
            config: Some(config.clone()),
            desktop_icons: None,
            windows: None,
            icons: None,
            icons_now: None,
        };
        let current = comparison_from_patches(&candidate, &native, &widgets);
        let restored = current.bars[0].clone().into_snapshot();
        assert!(restored.entry(&opacity).unwrap().user.is_none());
        assert_eq!(restored.effective(&opacity), Some(&inherited));
        assert_eq!(restored.effective(&output), Some(&binding));
        let current_config = current.config.unwrap();
        assert_eq!(current_config.clock.format_24h, defaults.clock.format_24h);
        assert_eq!(current_config.clock.show_date, config.clock.show_date);
        assert_eq!(candidate.bars[0].clone().into_snapshot(), snapshot);
        assert_eq!(
            serde_json::to_value(candidate.config.as_ref().unwrap()).unwrap(),
            serde_json::to_value(&config).unwrap()
        );
    }

    #[test]
    fn look_handles_reuse_the_same_decoded_pixels() {
        use cosmic::widget::image::Handle;
        for id in ["halcyon", "calm", "evening", "focus", "paper", "rose"] {
            let first = look_image(id).unwrap();
            let second = look_image(id).unwrap();
            assert_eq!(first.id(), second.id());
            let (
                Handle::Rgba {
                    pixels: a,
                    width,
                    height,
                    ..
                },
                Handle::Rgba { pixels: b, .. },
            ) = (&first, &second)
            else {
                panic!("decoded pixels");
            };
            assert_eq!(
                a.as_ptr(),
                b.as_ptr(),
                "handles share the only cached pixel buffer"
            );
            assert_eq!(a.len(), *width as usize * *height as usize * 4);
        }
        assert!(look_image("unknown").is_none());
    }
}
