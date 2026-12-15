//! Local wallpaper candidates, explicit display scope and a cached scene.
//! The existing editor applies the wallpaper and linked colors together.
use super::desktop::{ERROR, WARN, banner, conflict_banner, kept, line};
use super::pages::section;
use super::system_appearance::fill;
use super::windows::{recovery_banner, store_pill};
use super::*;
use crate::desktop::panels::Setting;
use crate::desktop::wallpaper::{
    BgEntry, BgSource, Displays, ROTATIONS, SamplingMethod, ScalingMode, Target,
};
use crate::settings::desktop::Notice;
use crate::settings::wallpaper::{Custom, FitChoice, Message as Edit, Pick, Tab, Tile, hex};

fn edit(message: Edit) -> Message {
    Message::Wallpaper(message)
}

const TILE_W: f32 = 136.;
const TILE_H: f32 = 77.;

fn every_label(seconds: u64) -> String {
    match seconds {
        0 => "Paused".into(),
        seconds if seconds % 3600 == 0 => match seconds / 3600 {
            1 => "1 hour".into(),
            hours => format!("{hours} hours"),
        },
        seconds if seconds % 60 == 0 => format!("{} min", seconds / 60),
        seconds => format!("{seconds} s"),
    }
}

/// A tile's picture height for its width, in the thumbnails' proportion.
fn tile_height(width: f32) -> f32 {
    (width * TILE_H / TILE_W).round()
}

/// A tile's picture: thumbnail, rendered colour, or a quiet placeholder.
fn face<'a>(
    handle: Option<&cosmic::widget::image::Handle>,
    placeholder: Element<'a, Message>,
    width: f32,
) -> Element<'a, Message> {
    match handle {
        Some(handle) => cosmic::widget::image(handle.clone())
            .width(width)
            .height(tile_height(width))
            .content_fit(cosmic::iced::ContentFit::Cover)
            .border_radius(10.)
            .into(),
        None => fill(
            container(placeholder)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .into(),
            BASE,
            LINE,
            1.,
            10.,
        )
        .width(width)
        .height(tile_height(width))
        .into(),
    }
}

/// The selection ring (accent) and current-background dot around a face.
fn framed<'a>(
    face: Element<'a, Message>,
    selected: bool,
    current: bool,
    missing: bool,
    accent: Color,
) -> Element<'a, Message> {
    let ring = fill(
        face,
        Color::TRANSPARENT,
        if selected { accent } else { Color::TRANSPARENT },
        2.,
        12.,
    )
    .padding(2);
    let mut layers: Vec<Element<'a, Message>> = vec![ring.into()];
    if current {
        layers.push(
            container(fill(
                cosmic::iced::widget::space().width(10).height(10).into(),
                accent,
                Color { a: 0.9, ..FG },
                1.,
                5.,
            ))
            .width(Length::Fill)
            .align_right(Length::Fill)
            .padding([8, 8])
            .into(),
        );
    }
    if missing {
        layers.push(
            // Dimmed, with a quiet note, rather than a warning on every tile.
            // Light on the dark veil in either theme.
            container(label(
                "Not installed",
                CAPTION,
                Color {
                    a: 0.9,
                    ..Color::WHITE
                },
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .class(cosmic::theme::Container::custom(|_| {
                cosmic::iced::widget::container::Style {
                    background: Some(Background::Color(Color::from_rgba(0., 0., 0., 0.5))),
                    border: Border {
                        radius: 8.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            }))
            .into(),
        );
    }
    cosmic::iced::widget::Stack::with_children(layers).into()
}

impl Settings {
    fn wallpaper_accent(&self) -> Color {
        self.settings_accent()
    }

    /// The logical size of the display this page edits: the chosen display,
    /// or with one background on all displays, the display the widgets are
    /// on. 16:9 until a display is known.
    pub(in crate::settings) fn wallpaper_screen(&self) -> [f32; 2] {
        let usable = |size: [f32; 2]| (size[0] >= 1. && size[1] >= 1.).then_some(size);
        let measured = |output: &crate::displays::Output| {
            let (w, h) = output.info.logical_size?;
            usable([w as f32, h as f32])
        };
        let snapshot = self.placement.preview_snapshot();
        match self.wallpaper.target() {
            Target::Output(name) => self
                .displays
                .outputs()
                .iter()
                .find(|output| output.name() == Some(name.as_str()))
                .and_then(measured)
                .or_else(|| snapshot.monitors.get(name).copied().and_then(usable)),
            Target::Shared => snapshot
                .output
                .as_ref()
                .and_then(|frame| usable(frame.size))
                .or_else(|| usable(snapshot.screen))
                .or_else(|| self.displays.outputs().iter().find_map(measured)),
        }
        .unwrap_or([1920., 1080.])
    }

    /// Whether the widgets are on the display this page edits.
    fn wallpaper_has_widgets(&self) -> bool {
        let Target::Output(name) = self.wallpaper.target() else {
            return true;
        };
        self.placement
            .preview_snapshot()
            .display
            .as_ref()
            .and_then(|display| display.output.as_ref())
            .is_none_or(|widgets| widgets == name)
    }

    /// The clock where it sits on the desktop, drawn by the shared desktop
    /// preview's card renderer, scaled to a `size` picture of the display.
    fn wallpaper_clock(&self, size: [f32; 2], config: &Config) -> Option<Element<'_, Message>> {
        let layout =
            super::profiles::scene_geometry(self.placement.preview_snapshot().clone(), config);
        let geometry = layout
            .widgets
            .iter()
            .find(|geometry| Widget::parse(&geometry.key) == Some(Widget::Clock))?;
        // Widgets sit on the usable area; panels may keep the rest.
        let (full, origin) = match &layout.output {
            Some(frame) if frame.size[0] >= 1. => (frame.size, frame.origin),
            _ => (layout.screen, [0., 0.]),
        };
        if full[0] < 1. || full[1] < 1. {
            return None;
        }
        let scale = (size[0] / full[0]).min(size[1] / full[1]);
        let card_size = [geometry.size[0] * scale, geometry.size[1] * scale];
        let at = cosmic::iced::Point::new(
            (origin[0] + geometry.position[0]) * scale,
            (origin[1] + geometry.position[1]) * scale,
        );
        Some(
            cosmic::iced::widget::pin(
                container(super::profiles::card(
                    Widget::Clock,
                    card_size,
                    config,
                    scale,
                ))
                .id(cosmic::widget::Id::new("wallpaper-preview-clock"))
                .width(card_size[0])
                .height(card_size[1]),
            )
            .position(at)
            .into(),
        )
    }

    /// The selected display's draft background, as COSMIC will draw it, in
    /// that display's shape, with the clock where it sits when the clock is
    /// a separate card on this display.
    fn wallpaper_preview(&self, width: f32) -> Element<'_, Message> {
        let editor = &self.wallpaper;
        let screen = self.wallpaper_screen();
        // A tall (rotated) display is narrower, never taller than wide.
        let ratio = (screen[1] / screen[0]).clamp(0.2, 4.);
        let frame = width;
        let width = (frame / ratio.max(1.)).round();
        let height = (width * ratio).round();
        let shown = editor.shown();
        let handle = editor.picture(screen);
        let picture: Element<'_, Message> = match &handle {
            Some(handle) => cosmic::widget::image(handle.clone())
                .width(Length::Fill)
                .height(height)
                .content_fit(cosmic::iced::ContentFit::Fill)
                .border_radius(12.)
                .into(),
            // No picture: the soft wash every desktop preview falls back to,
            // with the reason quietly on it.
            None => container(label(
                shown.note.unwrap_or("No preview"),
                12.,
                Color {
                    a: 0.75,
                    ..Color::WHITE
                },
            ))
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .width(Length::Fill)
            .height(height)
            .class(cosmic::theme::Container::custom(|_| {
                cosmic::iced::widget::container::Style {
                    background: Some(Background::Gradient(
                        cosmic::iced::gradient::Linear::new(2.4)
                            .add_stop(0., Color::from_rgb(0.20, 0.23, 0.29))
                            .add_stop(1., Color::from_rgb(0.08, 0.09, 0.12))
                            .into(),
                    )),
                    border: Border {
                        radius: 12.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            }))
            .into(),
        };
        let picture = if let Some(rain) = self.rain_preview(height, handle.as_ref()) {
            cosmic::iced::widget::Stack::with_children(vec![picture, rain]).into()
        } else {
            picture
        };
        let mut layers = vec![
            cosmic::iced::widget::space()
                .width(Length::Fill)
                .height(height)
                .into(),
            picture,
        ];
        // Only cards that are on the desktop; never panels or a dock.
        if width >= 160.
            && handle.is_some()
            && !self.config.glance.enabled
            && self.config.widgets_visible
            && self.config.data_visible(Widget::Clock)
            && self.wallpaper_has_widgets()
        {
            let mut config = self.config.clone();
            config.desktop_palette = Some(editor.preview_palette(&self.config));
            config.appearance.color_source = crate::config::ColorSource::Desktop;
            if let Some(clock) = self.wallpaper_clock([width, height], &config) {
                layers.push(clock);
            }
        }
        let mut notes = Vec::new();
        if shown.animated {
            // cosmic-bg draws one frame of an animated picture.
            notes.push(pill("Animated · shown still", FG));
        }
        if shown.folder
            && let Some(Setting::Known(entry)) = editor.effective()
        {
            notes.push(pill(
                format!(
                    "Slideshow · every {}",
                    every_label(entry.rotation_frequency)
                ),
                FG,
            ));
        }
        if !notes.is_empty() {
            layers.push(
                container(row::with_children(notes).spacing(6))
                    .width(Length::Fill)
                    .height(height)
                    .align_bottom(height)
                    .padding([8, 10])
                    .into(),
            );
        }
        container(
            container(
                cosmic::iced::widget::Stack::with_children(layers)
                    .width(Length::Fill)
                    .clip(true),
            )
            .id(cosmic::widget::Id::new("wallpaper-preview"))
            .width(width)
            .height(height),
        )
        .center_x(frame)
        .into()
    }

    /// Same background on all displays, and which display is being edited.
    fn wallpaper_displays(&self) -> Option<Vec<Element<'_, Message>>> {
        let accent = self.wallpaper_accent();
        let editor = &self.wallpaper;
        let draft = editor.draft()?;
        let displays = draft.displays();
        let same = displays != Setting::Known(Displays::Separate);
        let mut same_toggle = toggler(same);
        if matches!(displays, Setting::Known(_)) {
            same_toggle = same_toggle.on_toggle(|on| edit(Edit::Same(on)));
        }
        let mut controls = Vec::new();
        if let Setting::Unsupported(raw) = &displays {
            controls.push(kept(raw));
        }
        controls.push(same_toggle.into());
        let mut rows = vec![split(
            label("Same on all displays", 14., FG),
            row::with_children(controls)
                .spacing(10)
                .align_y(Alignment::Center)
                .into(),
        )];
        // Light and dark modes with wallpapers of their own: Apply keeps
        // the other mode's unless both are chosen.
        if draft.separate_modes() {
            let both = draft.both_modes();
            let this = if draft.shows_dark() {
                "Dark mode only"
            } else {
                "Light mode only"
            };
            rows.push(
                column::with_children(vec![
                    split(
                        label("Apply to", 14., FG),
                        segmented(
                            vec![
                                (this.to_string(), !both, Some(edit(Edit::BothModes(false)))),
                                (
                                    "Both modes".to_string(),
                                    both,
                                    Some(edit(Edit::BothModes(true))),
                                ),
                            ],
                            accent,
                        ),
                    ),
                    label(
                        "Light and dark modes each have their own wallpaper.",
                        CAPTION,
                        MUTED,
                    ),
                ])
                .spacing(4)
                .into(),
            );
        }
        if !same {
            let mut chips = vec![(
                "Shared".to_string(),
                *editor.target() == Target::Shared,
                Some(edit(Edit::Display(Target::Shared))),
            )];
            for view in editor.displays() {
                if !crate::desktop::wallpaper::valid_output_name(&view.name) {
                    continue;
                }
                let mut text = self.displays.display_name(&view.name);
                text.push_str(if view.listed { " · own" } else { " · shared" });
                if !view.connected {
                    text.push_str(" · not connected");
                }
                let target = Target::Output(view.name.clone());
                chips.push((
                    text,
                    *editor.target() == target,
                    Some(edit(Edit::Display(target))),
                ));
            }
            rows.push(segmented(chips, accent));
        }
        if let Target::Output(name) = editor.target()
            && editor.target_blocked().is_none()
            && editor
                .displays()
                .iter()
                .any(|view| view.name == *name && view.listed)
        {
            rows.push(split(
                label(
                    format!(
                        "{} has its own background.",
                        self.displays.display_name(name)
                    ),
                    12.,
                    MUTED,
                ),
                button::text("Use the shared background")
                    .on_press(edit(Edit::UseShared))
                    .into(),
            ));
        }
        Some(rows)
    }

    /// Theme mode and fonts are a separate System appearance draft, so they
    /// are linked rather than mixed into this page's Apply.
    fn wallpaper_related(&self) -> Element<'_, Message> {
        group(
            Some("Desktop"),
            vec![
                self.subpage_row(
                    "Desktop icons",
                    "Files, folders and drives on top of the wallpaper",
                    Page::DesktopIcons,
                    "desktop-open-desktop-icons",
                ),
                self.cosmic_link("wallpaper"),
            ],
        )
    }

    fn wallpaper_choose(&self) -> Element<'_, Message> {
        container(button::standard("Choose picture…").on_press(edit(Edit::AddPicture)))
            .id(cosmic::widget::Id::new("wallpaper-choose-picture"))
            .into()
    }

    /// Page title with the store note (fixture or preview mode only).
    pub(super) fn wallpaper_header(&self) -> Element<'_, Message> {
        // Choose picture… sits with the pictures, not up here.
        split(
            heading("Wallpaper", ""),
            store_pill(self.wallpaper.store(), self.wallpaper_accent()),
        )
    }

    /// `width` is the picture's; the selection ring adds 4.
    fn wallpaper_tile<'a>(
        &'a self,
        tile: &'a Tile,
        enabled: bool,
        width: f32,
    ) -> Element<'a, Message> {
        let accent = self.wallpaper_accent();
        let editor = &self.wallpaper;
        let source = tile.source(editor.bundled_dir());
        let selected = editor
            .entry()
            .and_then(|entry| entry.known().map(|entry| entry.source == source))
            .unwrap_or(false);
        let current = editor.current() == Some(&source);
        let placeholder: Element<'a, Message> = match &tile.pick {
            Pick::Folder(path) => {
                let count = match editor.scan(path) {
                    Some(Ok(scan)) if scan.truncated => format!("{}+ pictures", scan.images),
                    Some(Ok(scan)) if scan.images == 1 => "1 picture".into(),
                    Some(Ok(scan)) => format!("{} pictures", scan.images),
                    Some(Err(_)) => "Can’t be read".into(),
                    None if tile.missing => String::new(),
                    None => "Counting…".into(),
                };
                column::with_children(vec![
                    icon::from_name("folder-pictures-symbolic")
                        .size(22)
                        .icon()
                        .into(),
                    label(count, CAPTION, MUTED),
                ])
                .spacing(4)
                .align_x(Alignment::Center)
                .into()
            }
            _ => label(
                editor
                    .thumb_note(tile)
                    .filter(|_| !tile.missing)
                    .unwrap_or(if tile.missing { "" } else { "…" }),
                11.,
                MUTED,
            ),
        };
        let picture = framed(
            face(editor.thumb(tile), placeholder, width),
            selected,
            current,
            tile.missing,
            accent,
        );
        let mut parts = vec![picture];
        if !tile.label.is_empty() {
            parts.push(
                container(line(
                    if tile.external {
                        format!("{} · COSMIC Settings", tile.label)
                    } else {
                        tile.label.clone()
                    },
                    11.,
                    if selected { FG } else { MUTED },
                ))
                .width(width + 4.)
                .padding([0, 4])
                .into(),
            );
        }
        button::custom(column::with_children(parts).spacing(3))
            .name(tile.name())
            .class(nav_style(false, accent))
            .padding(0)
            .on_press_maybe(enabled.then(|| edit(Edit::Select(tile.pick.clone()))))
            .into()
    }

    fn add_tile<'a>(
        &self,
        title: &'static str,
        symbol: &'static str,
        message: Edit,
        width: f32,
    ) -> Element<'a, Message> {
        let accent = self.wallpaper_accent();
        button::custom(
            column::with_children(vec![
                fill(
                    container(icon::from_name(symbol).size(22).icon())
                        .center_x(Length::Fill)
                        .center_y(Length::Fill)
                        .into(),
                    Color { a: 0.04, ..FG },
                    LINE,
                    1.,
                    10.,
                )
                // Same outer size as a framed wallpaper, so the gallery wraps
                // as an even grid.
                .width(width + 4.)
                .height(tile_height(width) + 4.)
                .padding(2)
                .into(),
                container(label(title, CAPTION, FG))
                    .width(width + 4.)
                    .padding([0, 4])
                    .into(),
            ])
            .spacing(3),
        )
        .class(nav_style(false, accent))
        .padding(0)
        .on_press(edit(message))
        .into()
    }

    pub(super) fn wallpaper_page(&self) -> Element<'_, Message> {
        let editor = &self.wallpaper;
        let mut items: Vec<Element<'_, Message>> = vec![self.wallpaper_header()];
        if let Some(error) = editor.unavailable() {
            items.push(banner(
                format!("Wallpaper settings are unavailable. {error}"),
                ERROR,
                Vec::new(),
            ));
            return column::with_children(items).spacing(14).into();
        }
        let Some(draft) = editor.draft() else {
            items.push(label("Reading wallpaper settings…", 12., MUTED));
            return column::with_children(items).spacing(14).into();
        };
        if let Some(banner) = recovery_banner(
            editor.recovery(),
            editor.writable(),
            edit(Edit::Recover),
            edit(Edit::KeepRecovery),
        ) {
            items.push(banner);
        }
        if !draft.conflicts().is_empty() {
            items.push(conflict_banner(
                crate::settings::system_appearance::describe(draft.conflicts()),
                edit(Edit::UseCurrent),
                edit(Edit::KeepMine),
            ));
        }
        let blocked_target = editor.target_blocked();
        if let Some(raw) = &blocked_target {
            let mut actions = vec![kept(raw)];
            if let Target::Output(name) = editor.target()
                && editor
                    .displays()
                    .iter()
                    .any(|view| view.name == *name && view.listed)
            {
                actions.push(
                    button::text("Use the shared background")
                        .on_press(edit(Edit::UseShared))
                        .into(),
                );
            }
            items.push(banner(
                "This background has settings this version can’t change. It is kept.",
                WARN,
                actions,
            ));
        }
        let blocked = editor.blocked();
        if !blocked.is_empty() {
            items.push(banner(
                format!(
                    "Can’t apply: {} {}",
                    crate::settings::system_appearance::describe(
                        &blocked.iter().map(|b| b.key.clone()).collect::<Vec<_>>()
                    ),
                    blocked[0].reason
                ),
                WARN,
                Vec::new(),
            ));
        }
        if let Some(problem) = editor.source_problem() {
            let mut actions = Vec::new();
            let bundled_missing = matches!(
                editor.entry().and_then(|entry| entry.known().map(|entry| entry.source.clone())),
                Some(BgSource::Path(path)) if path.starts_with(editor.bundled_dir())
            );
            if bundled_missing {
                actions.push(
                    button::standard("Reinstall bundled wallpapers")
                        .on_press_maybe(editor.writable().then(|| edit(Edit::Reinstall)))
                        .into(),
                );
            }
            items.push(banner(problem.to_string(), WARN, actions));
        }
        // An unchanged missing background warns; Apply isn't held back.
        if editor.shown().warning {
            let mut actions = Vec::new();
            // The Halcyon tab has its own Reinstall banner.
            if editor.shown().bundled && editor.tab != Tab::Bundled {
                actions.push(
                    button::standard("Reinstall bundled wallpapers")
                        .on_press_maybe(editor.writable().then(|| edit(Edit::Reinstall)))
                        .into(),
                );
            }
            items.push(banner(
                "Your wallpaper picture can’t be found. Choose another one below.",
                WARN,
                actions,
            ));
        }
        items.extend(self.colors_conflicts());

        let enabled = blocked_target.is_none();
        // A compact picture with its options beside it keeps the gallery,
        // the page's main task, in view without scrolling.
        let width = (self.content_width() * 0.4).clamp(220., 400.);
        let preview: Element<'_, Message> = container(self.wallpaper_preview(width))
            .id(cosmic::widget::Id::new("desktop-scene"))
            .width(width)
            .into();
        let mut side = Vec::new();
        let mut fit = Vec::new();
        if let Some(Setting::Known(entry)) = editor.entry() {
            match &entry.source {
                BgSource::Path(_) if editor.shown().folder => {
                    side.push(self.wallpaper_slideshow(&entry, enabled))
                }
                BgSource::Path(_) => fit = self.wallpaper_fit(&entry, enabled),
                BgSource::Color(_) => {}
            }
        }
        // Picture size and displays share one card beside the preview.
        if let Some(displays) = self.wallpaper_displays() {
            fit.extend(displays);
        }
        if !fit.is_empty() {
            side.push(group(None, fit));
        }
        // Effects have a page of their own; one row leads there.
        side.push(group(
            None,
            vec![self.subpage_row(
                "Weather effects",
                "Rain, snow, fog and cloud shadows over the wallpaper",
                Page::WeatherEffects,
                "wallpaper-open-weather",
            )],
        ));
        items.push(
            row::with_children(vec![
                preview,
                container(column::with_children(side).spacing(12))
                    .width(Length::Fill)
                    .into(),
            ])
            .spacing(20)
            .into(),
        );
        // Pictures come first: choosing one is the main task here.
        items.push(self.wallpaper_gallery(enabled, true));
        items.push(self.wallpaper_related());
        column::with_children(items).spacing(20).into()
    }

    /// Weather: rain, snow, fog and cloud shadows over the wallpaper. They
    /// are part of the wallpaper's draft, so its preview, Apply and Undo
    /// work here too.
    pub(super) fn weather_effects_page(&self) -> Element<'_, Message> {
        if self.rain.glass_editor {
            return self.widget_glass_editor();
        }
        let editor = &self.wallpaper;
        let mut items: Vec<Element<'_, Message>> = vec![split(
            heading(
                "Weather effects",
                "Animate your wallpaper or match the Weather widget.",
            ),
            store_pill(editor.store(), self.wallpaper_accent()),
        )];
        if let Some(error) = editor.unavailable() {
            items.push(banner(
                format!("Weather effects are unavailable. {error}"),
                ERROR,
                Vec::new(),
            ));
            return column::with_children(items).spacing(14).into();
        }
        if editor.draft().is_none() {
            items.push(label("Reading wallpaper settings…", 12., MUTED));
            return column::with_children(items).spacing(14).into();
        }
        // Keep the picture in view and the picker under the pointer when
        // selecting another effect adds or removes its adjustment controls.
        let content = self.content_width();
        let width = (content - (content * 0.4).clamp(366., 420.) - 24.).clamp(224., 640.);
        let preview = container(self.wallpaper_preview(width))
            .id(cosmic::widget::Id::new("desktop-scene"))
            .center_x(Length::Fill);
        let p = editor.effect().unwrap_or(&self.config.rain);
        let related = group(
            None,
            vec![
                super::rain::power_switch(p),
                self.subpage_row(
                    "Wallpaper",
                    "The picture the weather plays over",
                    Page::DesktopWallpaper,
                    "weather-open-wallpaper",
                ),
            ],
        );
        let mut stage = vec![preview.into()];
        if let Some(reason) = self.effect_paused() {
            stage.push(
                row::with_children(vec![
                    icon::from_name("media-playback-pause-symbolic")
                        .size(14)
                        .icon()
                        .into(),
                    label(reason, 12., MUTED),
                ])
                .spacing(6)
                .align_y(Alignment::Center)
                .into(),
            );
        }
        stage.push(related);
        items.push(adaptive::columns(
            column::with_children(stage).spacing(12).into(),
            self.rain_controls(),
            [224., 366.],
            true,
        ));
        column::with_children(items).spacing(20).into()
    }

    /// Wallpapers heading, sources, thumbnails and the options for what the
    /// selected display shows.
    fn wallpaper_gallery(&self, enabled: bool, choose: bool) -> Element<'_, Message> {
        let accent = self.wallpaper_accent();
        let editor = &self.wallpaper;
        let mut items: Vec<Element<'_, Message>> = Vec::new();
        let title: Element<'_, Message> = text::heading("Pictures").into();
        items.push(if choose {
            split(title, self.wallpaper_choose())
        } else {
            title
        });
        let tab = editor.tab;
        items.push(segmented(
            [
                ("Featured", Tab::Bundled),
                ("System", Tab::Cosmic),
                ("Your pictures", Tab::Yours),
                ("Colors", Tab::Colors),
            ]
            .into_iter()
            .map(|(title, value)| {
                (
                    title.to_string(),
                    tab == value,
                    Some(edit(Edit::Tab(value))),
                )
            })
            .collect(),
            accent,
        ));
        let (page, pages) = (editor.page(), editor.pages());
        if pages > 1 {
            items.push(split(
                label(format!("{} of {pages}", page + 1), 12., MUTED),
                row::with_children(vec![
                    button::text("Previous")
                        .on_press_maybe((page > 0).then(|| edit(Edit::Page(page - 1))))
                        .into(),
                    button::text("Next")
                        .on_press_maybe((page + 1 < pages).then(|| edit(Edit::Page(page + 1))))
                        .into(),
                ])
                .spacing(8)
                .into(),
            ));
        }
        // Spread the tiles so the grid ends where the rows do. Past the
        // widest gap, the tiles grow instead (narrow windows just short of
        // one more column).
        let available = self.content_width() - 2.;
        let outer = TILE_W + 4.;
        let columns = ((available + 6.) / (outer + 6.)).floor().max(2.);
        let gap = ((available - columns * outer) / (columns - 1.))
            .floor()
            .clamp(6., 24.);
        let outer = ((available - gap * (columns - 1.)) / columns)
            .floor()
            .max(outer);
        let width = outer - 4.;
        let mut tiles: Vec<Element<'_, Message>> = Vec::new();
        if tab == Tab::Yours {
            tiles.push(self.add_tile("Add folder", "folder-new-symbolic", Edit::AddFolder, width));
        }
        // Featured pictures that aren’t installed wait behind “Get more
        // pictures”; the one in use stays so its ring and warning show.
        let in_use = |tile: &Tile| {
            let source = tile.source(editor.bundled_dir());
            editor.current() == Some(&source)
                || editor
                    .entry()
                    .and_then(|entry| entry.known().map(|entry| entry.source == source))
                    .unwrap_or(false)
        };
        let mut not_installed = 0;
        for tile in editor.page_tiles() {
            if tab == Tab::Bundled && tile.missing && !in_use(tile) {
                not_installed += 1;
                continue;
            }
            tiles.push(self.wallpaper_tile(tile, enabled, width));
        }
        let shown = tiles.len();
        items.push(
            row::with_children(tiles)
                .spacing(gap)
                .wrap()
                .vertical_spacing(10)
                .into(),
        );
        match tab {
            Tab::Bundled if not_installed > 0 => {
                items.push(split(
                    label(
                        if shown == 0 {
                            "Halcyon’s pictures aren’t installed yet.".to_string()
                        } else {
                            format!("{not_installed} more aren’t installed yet.")
                        },
                        12.,
                        MUTED,
                    ),
                    container(
                        button::standard(format!("Get more pictures ({not_installed})"))
                            .on_press_maybe(editor.writable().then(|| edit(Edit::Reinstall))),
                    )
                    .id(cosmic::widget::Id::new("wallpaper-get-more"))
                    .into(),
                ));
            }
            Tab::Cosmic if editor.tiles().is_empty() => {
                items.push(label("No COSMIC backgrounds are installed.", 12., MUTED));
            }
            Tab::Yours => {
                if let Some(error) = editor.collection_error() {
                    items.push(banner(error.to_string(), WARN, Vec::new()));
                }
                if editor.session() {
                    items.push(label(
                        crate::settings::wallpaper::ADDED_IN_PREVIEW,
                        11.,
                        MUTED,
                    ));
                }
                let selected = editor
                    .entry()
                    .and_then(|entry| entry.known().map(|entry| entry.source.clone()));
                if let Some(BgSource::Path(path)) = selected
                    && editor.in_collection(&path)
                {
                    items.push(
                        container(
                            button::text("Remove from collection")
                                .on_press(edit(Edit::Remove(path.clone()))),
                        )
                        .into(),
                    );
                }
            }
            Tab::Colors => items.push(self.wallpaper_custom(enabled)),
            _ => {}
        }

        column::with_children(items).spacing(12).into()
    }

    fn wallpaper_fit<'a>(&'a self, entry: &BgEntry, enabled: bool) -> Vec<Element<'a, Message>> {
        use cosmic::iced::ContentFit;
        let editor = &self.wallpaper;
        let choice = match entry.scaling_mode {
            ScalingMode::Zoom => FitChoice::Fill,
            ScalingMode::Fit(_) => FitChoice::Fit,
            ScalingMode::Stretch => FitChoice::Stretch,
        };
        // A square scene in a wide frame shows cropping, letterboxing and
        // distortion even when the user's own image fits the screen exactly.
        let sun = profiles::bundled_handle("sunwake").expect("bundled Sunwake thumbnail");
        let pictures = [
            ("Fill", "wallpaper-fill", FitChoice::Fill, ContentFit::Cover),
            ("Fit", "wallpaper-fit", FitChoice::Fit, ContentFit::Contain),
            (
                "Stretch",
                "wallpaper-stretch",
                FitChoice::Stretch,
                ContentFit::Fill,
            ),
        ];
        let height = 52.;
        let sizes = pictures.map(|(title, id, value, fit)| {
            // Clip Fit to the square source too. The image renderer can
            // otherwise paint the uncropped sides into the letterbox.
            let width = if value == FitChoice::Fit {
                Length::Fixed(height)
            } else {
                Length::Fill
            };
            let picture = cosmic::widget::image(sun.clone())
                .crop(cosmic::iced::Rectangle {
                    x: 130,
                    y: 0,
                    width: 180,
                    height: 180,
                })
                .width(width)
                .height(height)
                .border_radius(if value == FitChoice::Fit { 0. } else { 5. })
                .content_fit(fit);
            let frame = container(gallery::clipped_picture(picture.into(), width, height))
                .center_x(Length::Fill)
                .height(height)
                .class(cosmic::theme::Container::custom(|_| {
                    cosmic::iced::widget::container::Style {
                        background: Some(Color::BLACK.into()),
                        border: Border::default().rounded(5.),
                        ..Default::default()
                    }
                }));
            choices::tile(
                title,
                id,
                choice == value,
                enabled.then(|| edit(Edit::Fit(value))),
                frame.into(),
                Length::Fill,
            )
        });
        let strip = container(row::with_children(sizes).spacing(6))
            .width(Length::Fill)
            .max_width(368.);
        let mut rows = vec![split(label("Picture size", 14., FG), strip.into())];
        if let ScalingMode::Fit(color) = entry.scaling_mode {
            let background = self.config.palette().background;
            let palette = hex([background.r, background.g, background.b]);
            let text = editor
                .fit_text()
                .map(String::from)
                .unwrap_or_else(|| hex(color));
            let target = crate::settings::color_well::Target::Fit;
            let controls: Vec<Element<'a, Message>> = vec![
                self.color_button(
                    "wallpaper-fit-color",
                    target,
                    crate::settings::wallpaper::parse_rgb(&text).or(Some(color)),
                    enabled,
                ),
                button::text("Black")
                    .on_press_maybe(enabled.then(|| edit(Edit::FitColor("#000000".into()))))
                    .into(),
                button::text("Palette background")
                    .on_press_maybe(enabled.then(|| edit(Edit::FitColor(palette))))
                    .into(),
            ];
            rows.push(split(
                label("Letterbox color", 13., MUTED),
                row::with_children(controls)
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .wrap()
                    .into(),
            ));
            if let Some(panel) = self.color_panel(target, &[]) {
                rows.push(panel);
            }
        }
        rows
    }

    fn wallpaper_slideshow<'a>(&'a self, entry: &BgEntry, enabled: bool) -> Element<'a, Message> {
        let accent = self.wallpaper_accent();
        let editor = &self.wallpaper;
        let every = entry.rotation_frequency;
        let mut rows = vec![label("Slideshow", 15., FG)];
        if let BgSource::Path(path) = &entry.source
            && let Some(scan) = editor.scan(path)
        {
            match scan {
                Ok(scan) => {
                    let count = if scan.truncated {
                        format!(
                            "{}+ pictures · only part of this large folder was counted",
                            scan.images
                        )
                    } else {
                        format!(
                            "{} picture{}",
                            scan.images,
                            if scan.images == 1 { "" } else { "s" }
                        )
                    };
                    rows.push(label(count, 12., MUTED));
                    if scan.others > 0 {
                        rows.push(label(
                            "Some files aren’t pictures; the slideshow skips a turn on them.",
                            12.,
                            WARN,
                        ));
                    }
                }
                Err(error) => rows.push(label(error.clone(), 12., WARN)),
            }
        }
        let mut every_controls = vec![segmented(
            ROTATIONS
                .iter()
                .map(|seconds| {
                    (
                        every_label(*seconds),
                        every == *seconds,
                        enabled.then(|| edit(Edit::Every(*seconds))),
                    )
                })
                .collect(),
            accent,
        )];
        if !ROTATIONS.contains(&every) {
            every_controls.insert(
                0,
                pill(
                    if every == 0 {
                        "Paused · kept".to_string()
                    } else {
                        format!("Every {} · kept", every_label(every))
                    },
                    WARN,
                ),
            );
        }
        rows.push(split(
            label("Change every", 13., FG),
            row::with_children(every_controls)
                .spacing(8)
                .align_y(Alignment::Center)
                .wrap()
                .into(),
        ));
        rows.push(split(
            label("Order", 13., FG),
            segmented(
                [
                    ("In order", SamplingMethod::Alphanumeric),
                    ("Shuffle", SamplingMethod::Random),
                ]
                .into_iter()
                .map(|(title, value)| {
                    (
                        title.to_string(),
                        entry.sampling_method == value,
                        enabled.then(|| edit(Edit::Order(value))),
                    )
                })
                .collect(),
                accent,
            ),
        ));
        section(rows)
    }

    fn wallpaper_custom(&self, enabled: bool) -> Element<'_, Message> {
        let accent = self.wallpaper_accent();
        let editor = &self.wallpaper;
        let color = match editor.entry() {
            Some(Setting::Known(BgEntry {
                source: BgSource::Color(color),
                ..
            })) => Some(color),
            _ => None,
        };
        // As typed, else as displayed: the draft's own values.
        let custom = editor
            .custom()
            .cloned()
            .or_else(|| color.as_ref().map(Custom::of));
        let count = custom.as_ref().map_or(1, |custom| custom.values.len());
        let mut rows = vec![split(
            label("Custom", 15., FG),
            segmented(
                [("1 color", 1), ("2 colors", 2), ("3 colors", 3)]
                    .into_iter()
                    .map(|(title, value)| {
                        (
                            title.to_string(),
                            count == value,
                            enabled.then(|| edit(Edit::Stops(value))),
                        )
                    })
                    .collect(),
                accent,
            ),
        )];
        if count > 3 {
            rows.push(
                row::with_children(vec![
                    pill(format!("{count} colors · kept"), WARN),
                    label("Choose 1–3 colors to edit them here.", 12., MUTED),
                ])
                .spacing(10)
                .align_y(Alignment::Center)
                .into(),
            );
        } else {
            let mut fields: Vec<Element<'_, Message>> = Vec::new();
            for index in 0..count.max(1) {
                let text = custom
                    .as_ref()
                    .map(|custom| custom.text(index))
                    .unwrap_or_default();
                let shown = custom
                    .as_ref()
                    .and_then(|custom| custom.shown(index))
                    .unwrap_or([0.2, 0.4, 0.6]);
                let _ = text;
                fields.push(self.color_button(
                    format!("wallpaper-stop-{index}"),
                    crate::settings::color_well::Target::Stop(index),
                    Some(shown),
                    enabled,
                ));
            }
            if custom
                .as_ref()
                .is_some_and(|custom| custom.invalid().is_some())
            {
                fields.push(label("Use #RRGGBB", CAPTION, WARN));
            }
            rows.push(
                row::with_children(fields)
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .wrap()
                    .into(),
            );
            rows.extend((0..count.max(1)).filter_map(|index| {
                self.color_panel(crate::settings::color_well::Target::Stop(index), &[])
            }));
        }
        if count > 1 {
            let radius = custom.as_ref().map_or(180., |custom| custom.radius);
            let cardinal = [0., 90., 180., 270.].contains(&radius);
            let mut controls = Vec::new();
            if !cardinal {
                controls.push(pill("Custom angle · kept", WARN));
            }
            controls.push(segmented(
                [("↑", 0u16), ("→", 90), ("↓", 180), ("←", 270)]
                    .into_iter()
                    .map(|(title, degrees)| {
                        (
                            title.to_string(),
                            radius == f32::from(degrees),
                            enabled.then(|| edit(Edit::Direction(degrees))),
                        )
                    })
                    .collect(),
                accent,
            ));
            rows.push(split(
                label("Direction", 13., FG),
                row::with_children(controls)
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .into(),
            ));
        }
        section(rows)
    }

    pub(super) fn wallpaper_actions(&self) -> Element<'_, Message> {
        let editor = &self.wallpaper;
        let failed = matches!(editor.notice(), Some(Notice::Error(_)));
        let waiting = matches!(editor.notice(), Some(Notice::Busy(_)));
        // Clicked choices apply on their own; the bar is only for a typed
        // value, a change that could not apply, or one still being prepared.
        if !editor.preview_open()
            || (!failed && !waiting && (!editor.dirty() || self.wallpaper_instant))
        {
            return self.simple_status();
        }
        let status: Element<'_, Message> = match editor.notice() {
            Some(notice @ Notice::Error(_)) => self.error_line(notice.text()),
            Some(notice @ Notice::Busy(_)) => label(notice.text(), 12., MUTED).into(),
            _ if self.native_busy => label("Saving…", 12., MUTED).into(),
            _ => label("Not applied yet", 12., MUTED).into(),
        };
        self.preview_bar(
            status,
            editor.can_undo_step(),
            Vec::new(),
            edit(Edit::Discard),
            "wallpaper-discard",
            // The effects page shares this bar; its button names what it applies.
            button::suggested(if self.page == Page::WeatherEffects {
                "Apply effects"
            } else {
                "Apply wallpaper"
            })
            .id(cosmic::widget::Id::new("wallpaper-apply"))
            .on_press_maybe((editor.can_apply() && !self.native_busy).then_some(edit(Edit::Apply)))
            .into(),
        )
    }
}
