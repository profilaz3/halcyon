//! Appearance: one page for the look of widgets, dock, panel and windows.
//! Style, color and mode apply as soon as they are chosen (one recoverable
//! desktop transaction each, undone from the footer); surfaces, fonts and
//! icons open as detail subpages.
use super::desktop::{ERROR, WARN, banner, line, unreadable_banner};
use super::profiles::tile_style;
use super::system_appearance::fill;
use super::*;
use crate::desktop::profiles::themes;
use crate::desktop::wallpaper::automatic;
use crate::desktop_theme::{Family, tone};
use crate::settings::profiles::{Message as Edit, NameAction, Selection};
use cosmic::Apply;
use cosmic::iced::widget::stack;

mod compare;
mod living;

pub(super) fn edit(message: Edit) -> Message {
    Message::Profiles(message)
}

/// A segmented choice as a row's trailing control. Without the wrapping
/// row, a trailing segmented control lays out with no room for its labels.
fn choice_row(control: Element<'_, Message>) -> Element<'_, Message> {
    row::with_children(vec![control])
        .align_y(Alignment::Center)
        .wrap()
        .into()
}

/// A ring around the chosen color dot.
fn swatch_style(selected: bool, _accent: Color) -> cosmic::theme::Button {
    tactile_button(move |theme, focused| cosmic::widget::button::Style {
        background: Some(Background::Color(Color::TRANSPARENT)),
        border_radius: 99.into(),
        border_width: if selected { 2. } else { 0. },
        border_color: theme.current_container().on.into(),
        outline_width: if focused { 2. } else { 0. },
        outline_color: theme.cosmic().accent.base.into(),
        ..Default::default()
    })
}

/// What the page shows: the selected look, otherwise the applied one.
#[derive(Clone, Copy)]
struct Look {
    family: Option<Family>,
    /// Colors follow the wallpaper.
    auto: bool,
    accent: Option<[u8; 3]>,
    selected: bool,
}

/// The color the look uses, as the color row names it.
#[derive(Clone, Copy, PartialEq)]
enum Choice {
    Wallpaper,
    Hue(usize),
    Style,
    Custom,
}

impl Settings {
    fn look(&self) -> Look {
        if self.profiles.profile().is_some_and(|p| p.appearance_only) {
            let appearance = self.profiles.color_preferences(&self.config);
            return Look {
                family: appearance.family,
                auto: appearance.wallpaper_colors,
                accent: appearance.accent,
                selected: true,
            };
        }
        let a = &self.config.appearance;
        // Before the first theme, specimens show the colors choosing one
        // would start with (see `ProfilesEditor::first_theme_colors`); after
        // it, choosing another style keeps this color.
        let first = a.family.is_none()
            && (a.wallpaper_colors
                || (a.accent.is_none()
                    && self
                        .profiles
                        .suggestion()
                        .is_some_and(|s| !s.swatches.is_empty())));
        Look {
            family: a.family,
            auto: (a.family.is_some() && a.wallpaper_colors) || first,
            accent: a.accent,
            selected: false,
        }
    }
    // A fixed copy of the dominant accent is useful even when the
    // wallpaper only has one hue. “From wallpaper” keeps following it.
    fn wallpaper_hues(&self) -> &[[u8; 3]] {
        self.profiles.wallpaper_accents()
    }
    fn choice(&self, look: &Look) -> Choice {
        if look.auto {
            return Choice::Wallpaper;
        }
        let choice = themes::LookColor::applied(self.profiles.color_preferences(&self.config));
        match choice {
            themes::LookColor::Wallpaper => Choice::Wallpaper,
            themes::LookColor::Style => Choice::Style,
            themes::LookColor::Fixed(rgb) => self
                .wallpaper_hues()
                .iter()
                .position(|hue| *hue == rgb)
                .map_or(Choice::Custom, Choice::Hue),
        }
    }
    /// The seed color a look would use for `family`. A style's own color is
    /// each style's own, as choosing that style gives it.
    fn look_accent(&self, look: &Look, family: Family) -> Option<[u8; 3]> {
        if look.auto {
            self.profiles
                .suggestion()
                .and_then(|s| automatic::recommended_for(s, Some(family)))
        } else {
            let policy = themes::LookColor::applied(self.profiles.color_preferences(&self.config));
            match policy {
                themes::LookColor::Fixed(rgb) => Some(rgb),
                _ => None,
            }
        }
    }

    pub(super) fn shared_style_name(&self) -> &str {
        let appearance = &self.config.appearance;
        themes::applied_named(appearance).map_or_else(
            || appearance.family.unwrap_or(Family::Soft).title(),
            |preset| preset.profile.name.as_str(),
        )
    }

    /// Shared entry point from Widgets and the individual bar inspectors.
    pub(super) fn widget_style_link(&self, id: &'static str) -> Element<'_, Message> {
        let name = self.shared_style_name();
        let palette = self.config.palette();
        let radius = crate::widget_style::corner_radius(&self.config).min(12.);
        let sample = container(
            text::body("Aa")
                .size(20.)
                .font(crate::widget_style::font())
                .class(text_style(palette.foreground)),
        )
        .center_x(50.)
        .center_y(40.)
        .class(cosmic::theme::Container::custom(move |_| {
            cosmic::iced::widget::container::Style {
                background: Some(palette.background.into()),
                border: Border {
                    radius: radius.into(),
                    width: 1.,
                    color: palette.accent,
                },
                ..Default::default()
            }
        }));
        button::custom(
            row::with_children(vec![
                sample.into(),
                detail_state(
                    "Choose widget style",
                    format!("{name} · Shared across widgets"),
                ),
                icon::from_name("go-next-symbolic").size(16).icon().into(),
            ])
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .id(cosmic::widget::Id::new(id))
        .class(nav_style(false, self.settings_accent()))
        .width(Length::Fill)
        .padding([4, 0])
        .on_press(Message::OpenWidgetStyle)
        .into()
    }

    pub(super) fn themes_page(&self) -> Element<'_, Message> {
        if let Some(trial) = self.style_trial {
            return self.compare_styles(trial);
        }
        let editor = &self.profiles;
        let look = self.look();
        let resume = editor
            .parked()
            .iter()
            .any(|draft| draft.kind == crate::settings::profiles::previews::PreviewKind::Setup);
        let action = if resume {
            Message::Page(Page::DesktopProfiles)
        } else {
            use crate::settings::profiles::studio::{Edit as Studio, Start};
            edit(Edit::Studio(Studio::Start(Start::Desktop)))
        };
        let create = button::standard(if resume {
            "Resume look"
        } else {
            "Create a look…"
        })
        .id("theme-create-look".into())
        .on_press_maybe(
            (!editor.busy() && !self.native_busy && (resume || editor.writable()))
                .then_some(action),
        );
        let title = heading(
            "Themes",
            "Styles and colors apply immediately. Use Undo to go back.",
        );
        let actions = row::with_children(vec![
            super::windows::store_pill(editor.store(), self.settings_accent()),
            self.compare_button(&look),
            create.into(),
            button::suggested("Visual editor")
                .id("theme-visual-editor".into())
                .on_press_maybe(
                    (!editor.busy() && !self.native_busy && !resume && editor.writable())
                        .then_some(Message::Visual(crate::settings::visual::Action::Open)),
                )
                .into(),
        ])
        .align_y(Alignment::Center)
        .spacing(8)
        .wrap()
        .vertical_spacing(6)
        .into();
        // Keep the explanation readable beside the three actions. At
        // compact widths a single extra row avoids a column of short words.
        let mut rows = vec![if self.content_width() < 720. {
            column::with_children(vec![title, actions])
                .spacing(10)
                .into()
        } else {
            split(title, actions)
        }];
        // Like Looks: say so plainly, keep the raw error under Details in
        // the footer, and offer a way on.
        if editor.unavailable().is_some() {
            rows.push(unreadable_banner("themes-retry", edit(Edit::Retry)));
            return column::with_children(rows).spacing(16).into();
        }
        rows.extend(super::windows::recovery_banner(
            editor.recovery(),
            editor.writable(),
            edit(Edit::Recover),
            edit(Edit::KeepRecovery),
        ));
        rows.push(self.appearance_styles(&look));
        if look.family.is_some() {
            let value = self.appearance_draft.widget_tint;
            rows.push(self.search_target(
                "appearance-widget-tint",
                self.style_slider(
                    "Widget tint",
                    format!("{value}%"),
                    0..=100,
                    u16::from(value),
                    AppearanceControl::Tint,
                ),
            ));
        }
        let scene = self.theme_stage(&look);
        let wide = self.content_width() >= 660.;
        // The palette specimens and the live desktop have a similar aspect
        // ratio. Keep them beside each other. A layout or recovery control
        // should never stretch just one of these columns.
        if wide && !themes::named().is_empty() {
            let palettes = self.appearance_themes((self.content_width() - 16.) / 2.);
            rows.push(
                row::with_children(vec![
                    container(scene).width(Length::FillPortion(1)).into(),
                    container(palettes).width(Length::FillPortion(1)).into(),
                ])
                .spacing(16)
                .align_y(Alignment::Center)
                .into(),
            );
        } else {
            rows.push(scene);
            if !themes::named().is_empty() {
                rows.push(self.appearance_themes(self.content_width()));
            }
        }

        let mut bars = vec![
            self.subpage_row(
                "Dock layout",
                "Size, position and behavior",
                Page::DesktopDock,
                "style-dock-layout",
            ),
            self.subpage_row(
                "Panel layout",
                "Position, spacing and applets",
                Page::DesktopPanel,
                "style-panel-layout",
            ),
        ];
        if wide {
            bars = vec![row::with_children(bars).spacing(32).into()];
        }
        if let Some(row) = self.style_bars_row() {
            bars.insert(0, row);
        }
        rows.push(group(Some("Dock and panel"), bars));
        rows.push(self.appearance_color(&look));
        rows.push(self.living_themes());
        rows.push(self.appearance_surfaces());
        rows.push(self.appearance_windows());
        rows.push(self.appearance_looks());
        rows.push(self.library_section());
        if let Some(p) = editor.profile().filter(|p| !p.appearance_only) {
            rows.push(banner(
                format!("“{}” is a whole-desktop look. Open it in Looks.", p.name),
                WARN,
                vec![
                    button::text("Open Looks")
                        .on_press(Message::Page(Page::DesktopProfiles))
                        .into(),
                ],
            ));
        }
        if look.family == Some(Family::Paper)
            && editor.installed.fonts.family(false, "Noto Serif").is_none()
        {
            rows.push(label(
                "Noto Serif isn’t installed, so the clock uses the system font.",
                12.,
                MUTED,
            ));
        }
        for note in &editor.notes {
            rows.push(label(note.clone(), 12., MUTED));
        }
        if let Some(error) = editor.theme_problem() {
            rows.push(banner(
                error,
                ERROR,
                vec![
                    button::text("Use the theme’s color")
                        .on_press(edit(Edit::ThemeColors(false)))
                        .into(),
                ],
            ));
        }
        column::with_children(rows).spacing(20).into()
    }

    /// How many tiles fit in a row and how wide each one is. The rows have
    /// the same width as the rows below, so the right edges line up.
    fn tile_grid(&self) -> (usize, f32) {
        let content = (self.content_width() - 2.).max(320.);
        let columns = (((content + 10.) / 178.).floor() as usize).clamp(2, 6);
        let tile = ((content - 10. * (columns - 1) as f32) / columns as f32).floor();
        (columns, tile)
    }

    /// Whole-desktop alternatives to the shared style.
    fn appearance_looks(&self) -> Element<'_, Message> {
        let (columns, tile) = self.tile_grid();
        let presets = self.profiles.presets();
        let tiles: Vec<Element<'_, Message>> =
            ["halcyon", "rain", "carbon", "paper", "snow", "fog"]
                .into_iter()
                .filter_map(|id| presets.iter().find(|preset| preset.id == id))
                .take(columns)
                .map(|preset| self.look_tile(preset, tile))
                .collect();
        column::with_children(vec![
            split(
                section_title(
                    "Looks",
                    "A whole new desktop at once: wallpaper, style, widgets, dock and panel",
                ),
                button::text("See all looks")
                    .id(cosmic::widget::Id::new("appearance-looks"))
                    .on_press(Message::Page(Page::DesktopProfiles))
                    .into(),
            ),
            row::with_children(tiles)
                .spacing(10)
                .wrap()
                .vertical_spacing(10)
                .into(),
        ])
        .spacing(10)
        .into()
    }

    /// A look as a small picture and its name; choosing it opens it in
    /// Looks, where it is reviewed before it applies.
    pub(super) fn look_action(&self, id: &'static str) -> Message {
        Message::TryPreset(id)
    }

    fn look_tile<'a>(
        &'a self,
        preset: &'a crate::desktop::profiles::Preset,
        width: f32,
    ) -> Element<'a, Message> {
        let height = ((width - 16.) * 9. / 16.).round();
        let mut parts = vec![
            self.gallery_tile(preset.id, width - 16., height, move || {
                self.preset_thumbnail(preset, height)
            }),
            line(preset.profile.name.clone(), 14., FG),
        ];
        if self.profiles.picture_missing(preset.id) {
            parts.push(line(super::profiles::PICTURE_MISSING, 12., MUTED));
        }
        container(
            button::custom(column::with_children(parts).spacing(6))
                .name(format!("Preview {}", preset.profile.name))
                .class(tile_style(self.home_edit.look.as_ref().is_some_and(|look| look.id == preset.id), self.settings_accent()))
                .padding(8)
                .width(Length::Fill)
                .on_press(self.look_action(preset.id)),
        )
        .id(cosmic::widget::Id::new(format!(
            "appearance-look-{}",
            preset.id
        )))
        .width(width)
        .into()
    }

    /// The ready-made themes: a style in its own colors. Choosing one
    /// applies it at once; the dock and panel keep their shape.
    fn appearance_themes(&self, width: f32) -> Element<'_, Message> {
        let tile = ((width - 12.) / 2.).floor().min(288.);
        let tiles: Vec<Element<'_, Message>> = themes::named()
            .iter()
            .map(|preset| self.theme_tile(preset, tile))
            .collect();
        column::with_children(vec![
            section_title("Color palettes", "Colors for widgets, windows, the dock and panel"),
            row::with_children(tiles)
                .spacing(10)
                .wrap()
                .vertical_spacing(10)
                .into(),
        ])
        .spacing(10)
        .into()
    }

    /// Every style as a small specimen; choosing one applies it.
    fn appearance_styles(&self, look: &Look) -> Element<'_, Message> {
        let (columns, tile) = self.tile_grid();
        // One row of styles, the chosen one included; the rest on request.
        let all = self.open_sections.contains("appearance-all-styles");
        let applied = Some(self.config.appearance.family.unwrap_or(Family::Soft));
        // Give a small window visibly different starting points. The expanded
        // gallery keeps its familiar order and every saved family stays available.
        let mut families = if all {
            Family::FEATURED
                .into_iter()
                .chain(Family::ALL.into_iter().filter(|f| f.picture().is_none()))
                .collect()
        } else {
            Family::FEATURED.to_vec()
        };
        if !all {
            if let Some(applied) = applied.filter(|family| !families.contains(family)) {
                families.push(applied);
            }
            if let Some(index) = applied.and_then(|f| families.iter().position(|x| *x == f))
                && index >= columns
            {
                let chosen = families.remove(index);
                families.insert(columns - 1, chosen);
            }
            families.truncate(columns);
        }
        let tiles: Vec<Element<'_, Message>> = families
            .into_iter()
            .map(|family| self.style_tile(family, look, tile))
            .collect();
        let items = vec![
            self.search_target(
                "widget-style-picker",
                split(
                    section_title(
                        "Widget style",
                        "Styles change widget shapes, fonts and finishes. Your layout stays in place.",
                    ),
                    button::text(if all {
                        "Show fewer".to_string()
                    } else {
                        format!("Show all {}", Family::ALL.len())
                    })
                    .id(cosmic::widget::Id::new("appearance-all-styles"))
                    .on_press(Message::ToggleSection("appearance-all-styles"))
                    .into(),
                ),
            ),
            row::with_children(tiles)
                .spacing(10)
                .wrap()
                .vertical_spacing(10)
                .into(),
        ];
        column::with_children(items).spacing(10).into()
    }

    /// Choosing a style or theme leaves the dock and panel's shape as it
    /// is. While theirs differs from the applied one's, this offers it.
    fn style_bars_row(&self) -> Option<Element<'_, Message>> {
        let a = &self.config.appearance;
        let (id, what) = match themes::applied_named(a) {
            Some(preset) => (preset.id, "Use this theme’s dock and panel"),
            None => (a.family?.preset(), "Use this style’s dock and panel"),
        };
        // An unresolved preview may show a different style from the one
        // on disk. Its layout action must never install the previous style.
        if self.profiles.review_open()
            && matches!(self.profiles.selection(), Selection::Preset(selected) if *selected != id)
        {
            return None;
        }
        let record = &self
            .profiles
            .presets()
            .iter()
            .find(|preset| preset.id == id)?
            .profile;
        if !a.style_bars || !self.profiles.bar_shape_differs(record) {
            return None;
        }
        Some(column::with_children(vec![
            label(
                "Your dock and panel keep their own shape when you choose a style.",
                12.,
                MUTED,
            ),
            button::text(what)
                .id(cosmic::widget::Id::new("appearance-style-bars"))
                .on_press_maybe(
                    (!self.native_busy && !self.profiles.busy())
                        .then_some(edit(Edit::UseStyleBars(id))),
                )
                .into(),
        ])
        .spacing(4)
        .into())
    }

    /// One color, light or dark, and where the color is used.
    fn appearance_color(&self, look: &Look) -> Element<'_, Message> {
        let accent = self.settings_accent();
        let mut rows = self.look_colors(look);
        rows.push(self.search_target("appearance-mode", group_row(
            "Mode",
            "Automatic turns dark after sunset",
            choice_row(segmented(
                crate::desktop::appearance::SystemMode::ALL
                    .into_iter()
                    .map(|mode| {
                        (
                            mode.title().into(),
                            self.profiles.color_mode() == Some(mode),
                            Some(edit(Edit::Color(
                                crate::settings::profiles::colors::Edit::Mode(mode),
                            ))),
                        )
                    })
                    .collect(),
                accent,
            )),
        )));
        if let Some(row) = self.window_tone_row(look) {
            rows.push(self.search_target("appearance-window-tone", row));
        }
        if self.config.appearance.family.is_some()
            && self.config.appearance.native_mode_palettes == 0
        {
            rows.push(group_row(
                "Dock and panel don’t follow light and dark yet",
                "",
                button::standard("Fix")
                    .id("theme-matching-repair".into())
                    .on_press(edit(Edit::RepairThemeMatching))
                    .into(),
            ));
        }
        let sync = self.profiles.color_preferences(&self.config).sync_colors;
        rows.push(group_row(
            "Use these colors in apps",
            "Off keeps COSMIC’s own colors in apps",
            container(toggler(sync).on_toggle(|on| edit(Edit::ThemeScope(on))))
                .id(cosmic::widget::Id::new("colors-scope"))
                .into(),
        ));
        group(Some("Color"), rows)
    }

    /// The variant whose windows the Window tone row shows: the one in use.
    fn tone_variant(&self, family: Family) -> crate::desktop::appearance::ThemeVariant {
        use crate::desktop::appearance::ThemeVariant;
        match self.system_appearance.draft() {
            Some(draft) => draft.active_variant(),
            None if family.light() => ThemeVariant::Light,
            None => ThemeVariant::Dark,
        }
    }
    /// The Window tone the look shows for `family`: held on the slider,
    /// else the previewed or applied one.
    pub(in crate::settings) fn shown_tone(&self, family: Family) -> i8 {
        let saved = self
            .profiles
            .color_preferences(&self.config)
            .window_tone
            .get(family);
        match self.window_tone_drag {
            Some(held) if self.look().family == Some(family) => held,
            _ => saved,
        }
    }
    /// The preview's window while the Window tone slider is held: the
    /// style's surfaces at the held tone, before it applies. A background
    /// that does not follow the style stays as it is.
    pub(super) fn held_tone(
        &self,
        preview: crate::desktop::appearance::Preview,
        variant: crate::desktop::appearance::ThemeVariant,
    ) -> crate::desktop::appearance::Preview {
        use cosmic::cosmic_theme::palette::Srgba;
        let (Some(held), Some(family)) = (
            self.window_tone_drag.filter(|_| self.page == Page::Themes),
            self.look().family,
        ) else {
            return preview;
        };
        if self.system_appearance.draft().is_some_and(|draft| {
            matches!(
                themes::tone_state(draft, self.config.appearance, variant),
                themes::ToneState::Explicit | themes::ToneState::Custom
            )
        }) {
            return preview;
        }
        let a = self.profiles.color_preferences(&self.config);
        let seed = a.accent.unwrap_or_else(|| family.accent());
        let dark = variant == crate::desktop::appearance::ThemeVariant::Dark;
        let srgba = |[r, g, b]: [u8; 3]| {
            Srgba::new(
                f32::from(r) / 255.,
                f32::from(g) / 255.,
                f32::from(b) / 255.,
                1.,
            )
        };
        let rgb = |c: Srgba| tone::bytes(Color::from_rgb(c.red, c.green, c.blue));
        let background = family.window_for(seed, dark, held);
        // COSMIC derives the rest from the background: move them with it.
        let shift = tone::lch(background).l - tone::lch(rgb(preview.background)).l;
        let moved = |c: Srgba| {
            let Srgba { alpha, .. } = c;
            let rgb = rgb(c);
            Srgba {
                alpha,
                ..srgba(tone::at(rgb, tone::lch(rgb).l + shift))
            }
        };
        crate::desktop::appearance::Preview {
            background: srgba(background),
            primary: srgba(family.window_container_for(seed, dark, held)),
            secondary: moved(preview.secondary),
            divider: moved(preview.divider),
            ..preview
        }
    }
    /// Window tone: darker or lighter windows for the look's style, saved
    /// per style. A Background chosen in Advanced theme colors wins, and the
    /// row says so instead of offering a slider that would do nothing.
    fn window_tone_row(&self, look: &Look) -> Option<Element<'_, Message>> {
        let family = look.family?;
        let accent = self.settings_accent();
        let variant = self.tone_variant(family);
        let dark = variant == crate::desktop::appearance::ThemeVariant::Dark;
        let state = self
            .system_appearance
            .draft()
            .map_or(themes::ToneState::Follows, |draft| {
                themes::tone_state(draft, self.config.appearance, variant)
            });
        if matches!(
            state,
            themes::ToneState::Explicit | themes::ToneState::Custom
        ) {
            return Some(group_row_state(
                "Window tone",
                if state == themes::ToneState::Explicit {
                    "Background color set in Advanced theme colors"
                } else {
                    "Background color set outside this style"
                },
                container(button::text("Open").on_press(Message::SearchResult(
                    crate::settings::navigation::ADVANCED_THEME_COLORS,
                )))
                .id(cosmic::widget::Id::new("window-tone-open"))
                .into(),
            ));
        }
        let (low, high) = family.tone_range(dark);
        let tone = self.shown_tone(family).clamp(low, high);
        let value = match tone {
            0 => "Style default".to_string(),
            1 => "1 step lighter".into(),
            -1 => "1 step darker".into(),
            t if t > 0 => format!("{t} steps lighter"),
            t => format!("{} steps darker", -t),
        };
        let mut heading = vec![
            container(detail(
                "Window tone",
                "Background and panels in apps, kept for each style",
            ))
            .width(Length::Fill)
            .into(),
            label(value, 13., accent),
        ];
        if tone != 0 || state == themes::ToneState::Earlier {
            heading.push(
                button::text(if tone == 0 { "Update" } else { "Default" })
                    .id(cosmic::widget::Id::new("window-tone-default"))
                    .on_press(Message::Profiles(Edit::WindowTone(0)))
                    .apply(|control| {
                        super::tip::tip(
                            control,
                            if tone == 0 {
                                "Use this style’s current window background"
                            } else {
                                "Back to this style’s own window background"
                            },
                        )
                    }),
            );
        }
        let mut items = vec![
            row::with_children(heading)
                .spacing(12)
                .align_y(Alignment::Center)
                .into(),
            container(
                slider(i16::from(low)..=i16::from(high), i16::from(tone), |value| {
                    Message::WindowTone(value.clamp(-10, 10) as i8)
                })
                .on_release(Message::WindowToneSave)
                .step(1i16)
                .width(Length::Fill)
                .apply(|control| completed_slider(control.into(), Message::WindowToneSave)),
            )
            .id(cosmic::widget::Id::new("window-tone"))
            .into(),
            split(label("Darker", 11., MUTED), label("Lighter", 11., MUTED)),
        ];
        if state == themes::ToneState::Earlier && tone == 0 {
            items.push(label(
                format!(
                    "Windows still use an earlier {} background.",
                    family.title()
                ),
                11.,
                MUTED,
            ));
        }
        Some(column::with_children(items).spacing(6).into())
    }

    /// The shared material and corners; details open on a subpage.
    fn appearance_surfaces(&self) -> Element<'_, Message> {
        use crate::materials::Target;
        let accent = self.settings_accent();
        let shared = self.config.materials.effective(Target::Shared);
        let finish = self
            .material_draft
            .filter(|_| self.material_target == Target::Shared)
            .or(shared);
        let mut rows = vec![self.link_row_state(
            "Materials",
            self.finish_summary(finish),
            Message::Page(Page::Appearance),
            "appearance-surfaces".into(),
        )];
        // One choice for every surface. Each surface's own corners wait in
        // its advanced settings; when they differ, Mixed says so.
        let shown = self.corner_step;
        let mut steps: Vec<(String, bool, Option<Message>)> = crate::settings::corners::Step::ALL
            .into_iter()
            .map(|step| (step.title().into(), shown == Some(step), Some(Message::Corners(step))))
            .collect();
        if shown.is_none() {
            steps.push(("Mixed".into(), true, None));
        }
        rows.push(self.search_target(
            "appearance-corners",
            group_row(
                "Corners",
                "Windows, widgets, the dock and the panel. Windows can’t be pill-shaped, so Pill makes them very round",
                choice_row(segmented(steps, accent)),
            ),
        ));
        // A day or night widget style overrides the style above, so while
        // one shows, say so. Time of day, which also switches whole looks,
        // opens from here, by the name it has everywhere.
        rows.push(self.link_row_state(
            "Time of day",
            match self.config.moments.active {
                Some(phase) => format!("Showing the {} style", phase.title().to_lowercase()),
                None => "Day and night styles for widgets, or whole looks".into(),
            },
            Message::Page(Page::Moments),
            "appearance-moments".into(),
        ));
        group(Some("Surfaces"), rows)
    }

    /// Density in apps. Colors & typography have their own sidebar entry.
    fn appearance_windows(&self) -> Element<'_, Message> {
        let accent = self.settings_accent();
        let mut rows = Vec::new();
        if let Some(draft) = self.system_appearance.draft() {
            rows.push(self.search_target(
                "appearance-density",
                group_row(
                    "Density",
                    "Spacing in apps",
                    super::system_appearance::choice(
                        &draft.density(),
                        &[
                            ("Compact", cosmic::cosmic_theme::Density::Compact),
                            ("Standard", cosmic::cosmic_theme::Density::Standard),
                            ("Spacious", cosmic::cosmic_theme::Density::Spacious),
                        ],
                        crate::settings::system_appearance::Message::Density,
                        accent,
                    ),
                ),
            ));
        }
        group(Some("Apps"), rows)
    }

    /// A row that opens a detail page.
    pub(super) fn subpage_row(
        &self,
        title: &'static str,
        description: &'static str,
        page: Page,
        id: &'static str,
    ) -> Element<'_, Message> {
        button::custom(
            row::with_children(vec![
                detail(title, description),
                icon::from_name("go-next-symbolic").size(16).icon().into(),
            ])
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .id(cosmic::widget::Id::new(id))
        .class(nav_style(false, self.settings_accent()))
        .padding([4, 0])
        .width(Length::Fill)
        .on_press(Message::Page(page))
        .into()
    }

    /// The live preview of what the desktop looks like now. It has no live
    /// desktop side effects.
    fn theme_stage(&self, look: &Look) -> Element<'_, Message> {
        // Always shown, without a header: the style tiles name the current
        // style, and parts of the scene are clicked to edit them.
        let height = self.stage_height();
        let scene = match self.profiles.preview() {
            Some(preview) => self.profile_scene(preview.clone(), height, false, true),
            None => label("Reading your desktop…", 12., MUTED),
        };
        let mut parts = vec![container(scene)
            .id(cosmic::widget::Id::new("desktop-scene"))
            .width(Length::Fill)
            .into()];
        // A saved theme keeps its name and library actions.
        if matches!(self.profiles.selection(), Selection::Saved(_)) {
            parts.push(pages::section(vec![self.theme_caption(look)]));
        }
        column::with_children(parts).spacing(12).into()
    }

    /// The look's name and what can be done with it.
    fn theme_caption(&self, look: &Look) -> Element<'_, Message> {
        let editor = &self.profiles;
        let selection = editor.selection();
        let (title, subtitle) = match (editor.profile(), look.family) {
            (Some(p), family) if p.appearance_only => (
                p.name.clone(),
                match (selection, family) {
                    (Selection::Saved(id), _) if id.as_str() == themes::BEFORE_THEMES => {
                        "Your look before the first theme".to_string()
                    }
                    (Selection::Saved(_), _) => "Saved on this computer".to_string(),
                    (_, Some(family)) => family.description().to_string(),
                    (_, None) => String::new(),
                },
            ),
            (None, Some(family)) => (
                format!("{} · on your desktop", family.title()),
                "Your applied theme".into(),
            ),
            _ => (
                "Your desktop".into(),
                "Choose a style to preview it here".into(),
            ),
        };
        let mut actions: Vec<Element<'_, Message>> = Vec::new();
        if editor.profile().is_some_and(|p| p.appearance_only) {
            let writable = editor.writable();
            let action = |name: &'static str, tip: &'static str, message: Option<Message>| {
                button::icon(icon::from_name(name).size(16))
                    .on_press_maybe(message)
                    .apply(|control| super::tip::tip(control, tip))
            };
            actions.push(action(
                "edit-copy-symbolic",
                "Save a copy",
                writable.then_some(edit(Edit::Name(Some(NameAction::Duplicate)))),
            ));
            if !matches!(selection, Selection::Saved(_)) {
                actions.push(action(
                    "document-save-as-symbolic",
                    "Export…",
                    (writable && !editor.busy()).then_some(edit(Edit::Export)),
                ));
            }
        }
        let mut items = vec![
            row::with_children(vec![
                column::with_children(vec![label(title, 15., FG), label(subtitle, 12., MUTED)])
                    .spacing(2)
                    .width(Length::Fill)
                    .into(),
                row::with_children(actions).spacing(2).into(),
            ])
            .spacing(8)
            .align_y(Alignment::Center)
            .into(),
        ];
        if editor.name.as_ref().is_some_and(|name| {
            !matches!(
                name.action,
                NameAction::Capture | NameAction::CaptureTheme | NameAction::Rename(_)
            )
        }) {
            items.push(self.name_field("Save"));
        }
        if editor.confirm_delete
            && let Some(p) = editor.profile()
        {
            items.push(self.delete_confirm(format!("“{}”", p.name)));
        }
        column::with_children(items).spacing(10).into()
    }

    /// The configuration a style would draw with: the style's geometry and
    /// fonts (not the user's overrides) in the look's color.
    fn style_config(&self, family: Family, look: &Look) -> Config {
        let mut config = self.config.clone();
        let a = &mut config.appearance;
        a.family = Some(family);
        (a.opacity, a.corner_radius, a.border_opacity) = family.geometry();
        a.surface = None;
        a.contrast_assist = false;
        a.accent = self.look_accent(look, family);
        a.wallpaper_colors = look.auto;
        a.wallpaper_light = self
            .profiles
            .suggestion()
            .map_or(family.light(), automatic::light);
        a.widget_tint = self.appearance_draft.widget_tint;
        config.wallpaper_lighting = self.profiles.suggestion().map(|s| s.lighting(0));
        config.widget_font = None;
        config.clock_font = None;
        config
    }

    /// A style as a small desktop, including the chosen accent on the bars.
    fn style_specimen(&self, family: Family, look: &Look, width: f32) -> Element<'static, Message> {
        if let Some(sample) = self.photo_specimen(family, look, width) {
            return sample;
        }
        let spec = family.spec();
        let seed = self
            .look_accent(look, family)
            .unwrap_or_else(|| family.accent());
        // The bars paint the window background, at the style's own tone.
        let tone = {
            let [r, g, b] =
                family.window_for(seed, !family.light(), self.shown_tone(family));
            Color::from_rgba8(r, g, b, spec.bar.opacity)
        };
        self.specimen(
            self.style_config(family, look),
            spec.bar,
            tone,
            spec.wallpaper,
            width,
        )
    }

    /// The configuration a ready-made theme draws with: its style, color
    /// and widget shape.
    fn named_config(&self, profile: &crate::desktop::profiles::Profile) -> Option<Config> {
        let family = themes::family(profile)?;
        let style = profile.widget_style.as_ref()?.get("appearance")?;
        let number = |key: &str, default: u64| {
            style
                .get(key)
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(default)
        };
        let (opacity, radius, border) = family.geometry();
        let mut config = self.config.clone();
        let a = &mut config.appearance;
        a.family = Some(family);
        a.opacity = number("opacity", opacity.into()).min(100) as u8;
        a.corner_radius = number("corner_radius", radius.into()).min(u16::MAX.into()) as u16;
        a.border_opacity = number("border_opacity", border.into()).min(100) as u8;
        a.surface = None;
        a.contrast_assist = false;
        a.accent = match themes::LookColor::of(profile) {
            Some(themes::LookColor::Fixed(rgb)) => Some(rgb),
            _ => None,
        };
        a.wallpaper_light = family.light();
        if let Some(theme) = profile
            .widget_style
            .as_ref()
            .and_then(|s| s.get("theme"))
            .and_then(serde_json::Value::as_str)
        {
            config.theme = theme.to_string();
        }
        config.widget_font = None;
        config.clock_font = None;
        Some(config)
    }

    /// A ready-made theme as a small desktop: its cards, and its dock and
    /// panel in its own colors (the variant its style is made for), on a
    /// wallpaper of those colors.
    fn theme_specimen(
        &self,
        profile: &crate::desktop::profiles::Profile,
        width: f32,
    ) -> Option<Element<'static, Message>> {
        let config = self.named_config(profile)?;
        let family = config.appearance.family?;
        let bars = profile.panel.as_ref()?;
        let variant = profile.appearance.as_ref()?.variant(if family.light() {
            crate::desktop::appearance::ThemeVariant::Light
        } else {
            crate::desktop::appearance::ThemeVariant::Dark
        })?;
        let rgb = |choice: &Option<crate::desktop::profiles::ColorChoice>| {
            let color = choice
                .as_ref()?
                .color(crate::desktop::appearance::ColorRole::Background)
                .ok()??;
            Some(crate::desktop_theme::bytes(Color::from_rgba(
                color.red,
                color.green,
                color.blue,
                1.,
            )))
        };
        let background = rgb(&variant.background)?;
        let accent = rgb(&variant.accent).unwrap_or(background);
        let spec = family.spec().bar;
        let bar = crate::desktop_theme::BarSpec {
            opacity: bars.opacity.unwrap_or(spec.opacity),
            radius: bars.border_radius.unwrap_or(spec.radius),
            floating: bars.floating.unwrap_or(spec.floating),
            ..spec
        };
        let [r, g, b] = background;
        let tone = Color::from_rgba8(r, g, b, bar.opacity);
        // A glow of the accent over the theme's background.
        let mix = |t: f32| -> [u8; 3] {
            std::array::from_fn(|i| {
                (f32::from(background[i]) * (1. - t) + f32::from(accent[i]) * t).round() as u8
            })
        };
        Some(self.specimen(config, bar, tone, (mix(0.32), mix(0.04)), width))
    }

    /// A style as a small desktop `width` wide, on a gradient wallpaper: the
    /// panel with workspaces, Activity Island and tray; clock and weather
    /// cards in the style's fonts, borders and
    /// shadows; and the dock. `tone` is the dock and panel's color.
    fn specimen(
        &self,
        config: Config,
        bar: crate::desktop_theme::BarSpec,
        tone: Color,
        (top, bottom): ([u8; 3], [u8; 3]),
        width: f32,
    ) -> Element<'static, Message> {
        let roles = config.theme_roles().expect("a family is set");
        let card = roles.card;
        let (border_width, shadow) = {
            let _style = crate::widget_style::scope(&config);
            crate::widget_style::edge(card)
        };
        let height = (width * 0.62).round();
        let s = height / 160.;
        let border = Color {
            a: if roles.transparent {
                0.
            } else {
                f32::from(config.appearance.border_opacity.min(50)) / 100.
            },
            ..card.accent
        };
        let radius = f32::from(config.appearance.corner_radius.min(32)) * s * 0.6;
        let card_style = move |_: &cosmic::Theme| cosmic::iced::widget::container::Style {
            background: Some(Background::Color(card.background)),
            border: Border {
                color: border,
                width: if roles.transparent { 0. } else { border_width },
                radius: radius.into(),
            },
            shadow: cosmic::iced::Shadow {
                blur_radius: shadow.blur_radius * s * 0.8,
                offset: shadow.offset * s * 0.8,
                ..shadow
            },
            ..Default::default()
        };
        let text = |value: &'static str, size: f32, font, color| -> Element<'static, Message> {
            text::body(value)
                .size((size * s).round().max(6.))
                .line_height(1.2)
                .font(font)
                .wrapping(cosmic::iced::advanced::text::Wrapping::None)
                .class(cosmic::theme::Text::Color(color))
                .into()
        };
        let block = |w: f32, h: f32, color: Color, r: f32| -> Element<'static, Message> {
            fill(
                cosmic::iced::widget::space()
                    .width(w * s)
                    .height(h * s)
                    .into(),
                color,
                Color::TRANSPARENT,
                0.,
                r * s,
            )
            .into()
        };
        let bar_radius = (bar.radius as f32 * s * 0.5).min(8. * s);
        let ink = card.foreground;
        let bar_style = move |_: &cosmic::Theme| cosmic::iced::widget::container::Style {
            background: Some(Background::Color(tone)),
            border: Border {
                radius: bar_radius.into(),
                ..Default::default()
            },
            ..Default::default()
        };
        let dot_radius = if bar.radius == 0 { 0. } else { 3. };
        let glyph = |name, size: f32, color| -> Element<'static, Message> {
            let pixels = (size * s).round().max(6.) as u16;
            let Some(path) = icon::from_name(name).size(pixels).path() else {
                return block(size, size, color, 2.);
            };
            icon::from_path(path)
                .symbolic(true)
                .icon()
                .size(pixels)
                .class(cosmic::theme::Svg::custom(move |_| {
                    cosmic::iced::widget::svg::Style { color: Some(color) }
                }))
                .into()
        };
        let panel = container(
            row::with_children(vec![
                row::with_children(vec![
                    block(6., 6., card.accent, dot_radius),
                    block(6., 6., Color { a: 0.45, ..ink }, dot_radius),
                ])
                .spacing(4. * s)
                .width(Length::Fill)
                .into(),
                super::home_picture::island_pill(
                    [36. * s, 11. * s],
                    config.activity_island.style,
                    card.accent,
                ),
                container(
                    row::with_children(vec![
                        glyph("network-wireless-symbolic", 8., ink),
                        glyph("audio-volume-high-symbolic", 8., ink),
                    ])
                    .spacing(4. * s),
                )
                .width(Length::Fill)
                .align_x(Alignment::End)
                .into(),
            ])
            .align_y(Alignment::Center),
        )
        .padding([2. * s, 8. * s])
        .width(Length::Fill)
        .class(cosmic::theme::Container::custom(bar_style));
        let event = row::with_children(vec![
            block(3., 12., card.accent, 1.5),
            text("Standup", 10., roles.body, card.foreground),
        ])
        .spacing(5. * s)
        .align_y(Alignment::Center);
        let main = container(
            column::with_children(vec![
                text("09:41", 30., roles.clock, card.foreground),
                text("Wednesday", 10., roles.body, card.muted),
                event.into(),
            ])
            .spacing(4. * s),
        )
        .padding([9. * s, 11. * s])
        .width(118. * s)
        .class(cosmic::theme::Container::custom(card_style));
        let side = container(
            column::with_children(vec![
                row::with_children(vec![
                    glyph("weather-clear-symbolic", 13., card.accent),
                    text("18°", 16., roles.body, card.foreground),
                ])
                .spacing(4. * s)
                .align_y(Alignment::Center)
                .into(),
                text("Sunny", 10., roles.body, card.muted),
            ])
            .spacing(2. * s),
        )
        .padding([10. * s, 10. * s])
        .width(76. * s)
        .height(52. * s)
        .class(cosmic::theme::Container::custom(card_style));
        let dock = container(
            row::with_children(vec![
                glyph("view-app-grid-symbolic", 12., card.accent),
                glyph("folder-symbolic", 12., ink),
                glyph("utilities-terminal-symbolic", 12., ink),
                glyph("preferences-system-symbolic", 12., ink),
            ])
            .spacing(5. * s),
        )
        .padding([4. * s, 7. * s])
        .class(cosmic::theme::Container::custom(bar_style));
        let stage = container(cosmic::iced::widget::space())
            .width(width)
            .height(height)
            .class(cosmic::theme::Container::custom(move |_| {
                cosmic::iced::widget::container::Style {
                    background: Some(Background::Gradient(
                        cosmic::iced::gradient::Linear::new(2.4)
                            .add_stop(0., Color::from_rgb8(top[0], top[1], top[2]))
                            .add_stop(1., Color::from_rgb8(bottom[0], bottom[1], bottom[2]))
                            .into(),
                    )),
                    border: Border {
                        radius: 7.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            }));
        let floating = if bar.floating { 5. * s } else { 0. };
        stack(vec![
            stage.into(),
            container(panel)
                .padding([floating, floating])
                .width(width)
                .into(),
            container({
                // A small specimen keeps just the main card.
                let mut cards: Vec<Element<'_, Message>> = vec![main.into()];
                if width >= 180. {
                    cards.push(
                        container(side)
                            .width(Length::Fill)
                            .align_x(Alignment::End)
                            .into(),
                    );
                }
                row::with_children(cards).align_y(Alignment::Start)
            })
            .padding([24. * s, 12. * s, 0., 12. * s])
            .width(width)
            .height(height)
            .into(),
            container(dock)
                .padding([0., 0., 5. * s + floating * 0.4, 0.])
                .width(width)
                .height(height)
                .align_x(Alignment::Center)
                .align_y(Alignment::End)
                .into(),
        ])
        .width(width)
        .height(height)
        .clip(true)
        .into()
    }

    /// A ready-made theme to choose: its small desktop, name and description.
    /// Reuse this illustration while a scroll only changes its position.
    fn gallery_tile<'a>(
        &'a self,
        id: &'static str,
        width: f32,
        height: f32,
        build: impl Fn() -> Element<'static, Message> + 'a,
    ) -> Element<'a, Message> {
        // Iced's lazy widget advertises Shrink until its tree exists. Reserve
        // the image dimensions so short labels cannot shrink a whole scene.
        container(cosmic::iced::widget::lazy(
            (id, width.to_bits(), self.gallery_revision),
            move |_| build(),
        ))
        .width(width)
        .height(height)
        .into()
    }

    /// Reserve the finished image dimensions. Warm an illustration a short
    /// scroll ahead of the viewport. Once ready, it needs no further sensor.
    fn gallery_specimen<'a>(
        &'a self,
        id: &'static str,
        width: f32,
        build: impl Fn() -> Element<'static, Message> + 'a,
    ) -> Element<'a, Message> {
        let height = (width * 0.62).round();
        if self.gallery_visible.contains(id) {
            return self.gallery_tile(id, width, height, build);
        }
        cosmic::iced::widget::sensor(cosmic::iced::widget::space().width(width).height(height))
            .key(id)
            .anticipate(240.)
            .on_show(move |_| Message::GalleryVisible(id))
            .into()
    }

    fn gallery_marker(&self, applied: bool, selected: bool) -> Element<'_, Message> {
        if applied {
            label("Current", CAPTION, self.settings_accent())
        } else if selected {
            label("Preview", CAPTION, self.settings_accent())
        } else {
            cosmic::iced::widget::space().into()
        }
    }

    fn theme_tile(
        &self,
        preset: &'static crate::desktop::profiles::Preset,
        width: f32,
    ) -> Element<'_, Message> {
        let selected = *self.profiles.selection() == Selection::Preset(preset.id);
        let applied = themes::applied_named(&self.config.appearance)
            .is_some_and(|applied| applied.id == preset.id);
        let marker = self.gallery_marker(applied, selected);
        let specimen = self.gallery_specimen(preset.id, width - 16., move || {
            self.theme_specimen(&preset.profile, width - 16.)
                .unwrap_or_else(|| cosmic::iced::widget::space().into())
        });
        container(
            button::custom(
                column::with_children(vec![
                    specimen,
                    row::with_children(vec![
                        container(line(preset.profile.name.clone(), 14., FG))
                            .width(Length::Fill)
                            .into(),
                        marker,
                    ])
                    .spacing(4)
                    .align_y(Alignment::Center)
                    .into(),
                    label(preset.description, 12., MUTED),
                ])
                .spacing(6),
            )
            .class(tile_style(selected || applied, self.settings_accent()))
            .selected(selected || applied)
            .padding(8)
            .width(Length::Fill)
            .on_press(edit(Edit::Select(Selection::Preset(preset.id)))),
        )
        .id(cosmic::widget::Id::new(format!("preset-{}", preset.id)))
        .width(width)
        .into()
    }

    /// A style to choose: its small desktop, name and description. While a
    /// ready-made theme is chosen or applied, that theme's tile is marked
    /// instead of its style's.
    fn style_tile(&self, family: Family, look: &Look, width: f32) -> Element<'_, Message> {
        let look = *look;
        let editor = &self.profiles;
        let named = matches!(editor.selection(), Selection::Preset(id) if themes::is_named(id));
        let selected = *editor.selection() == Selection::Preset(family.preset())
            || (look.selected
                && look.family == Some(family)
                && !named
                && matches!(editor.selection(), Selection::Preset(_)));
        // Before any style is chosen, widgets are drawn the way Soft draws
        // them (rounded, bordered, no shadow), so Soft is the current one.
        let applied = (self.config.appearance.family == Some(family)
            || (self.config.appearance.family.is_none() && family == Family::Soft))
            && themes::applied_named(&self.config.appearance).is_none();
        let selected = selected || applied;
        let marker = self.gallery_marker(applied, selected);
        container(
            button::custom(
                column::with_children(vec![
                    self.gallery_specimen(family.preset(), width - 16., move || {
                        self.style_specimen(family, &look, width - 16.)
                    }),
                    row::with_children(vec![
                        container(line(family.title(), 14., FG))
                            .width(Length::Fill)
                            .into(),
                        marker,
                    ])
                    .spacing(4)
                    .align_y(Alignment::Center)
                    .into(),
                    container(label(family.description(), 12., MUTED))
                        .height(36.)
                        .clip(true)
                        .into(),
                ])
                .spacing(6),
            )
            .class(tile_style(selected, self.settings_accent()))
            .selected(selected)
            .padding(8)
            .width(Length::Fill)
            .on_press(edit(Edit::Select(Selection::Preset(family.preset())))),
        )
        .id(cosmic::widget::Id::new(format!(
            "preset-{}",
            family.preset()
        )))
        .width(width)
        .into()
    }

    /// The pictures on Looks, without the names that sit beside its tabs.
    pub(super) fn choice_picture(
        &self,
        id: &'static str,
        width: f32,
        height: f32,
    ) -> Option<Element<'_, Message>> {
        if let Some(family) = Family::ALL.into_iter().find(|family| family.preset() == id) {
            let look = self.look();
            return Some(self.gallery_tile(id, width, height, move || {
                self.style_specimen(family, &look, width)
            }));
        }
        if let Some(cover) = super::profiles::starter_cover(id) {
            return Some(super::gallery::cover(cover, Length::Fill, height, self.picture_radius()));
        }
        let preset = self.profiles.presets().iter().find(|preset| preset.id == id)?;
        Some(self.gallery_tile(id, width, height, move || {
            self.preset_thumbnail(preset, height)
        }))
    }

    /// Two pixels inside a tile's own corners.
    fn picture_radius(&self) -> f32 {
        let corners = match self.config.window_style {
            crate::config::WindowStyle::Softer => window_style::CORNERS,
            crate::config::WindowStyle::Cosmic => cosmic::theme::active().cosmic().corner_radii,
        };
        (corners.radius_s[0] - 2.).max(0.)
    }

    /// The same choices as `look_colors`, as dots for a single row.
    pub(super) fn accent_dots(&self) -> Element<'_, Message> {
        let look = self.look();
        let choice = self.choice(&look);
        let accent = self.settings_accent();
        let mut dots: Vec<Element<'_, Message>> = Vec::new();
        let mut add = |rgb: Option<[u8; 3]>,
                       symbol: Option<&'static str>,
                       name: &str,
                       selected: bool,
                       id: String,
                       message: Message| {
            let fill = rgb.map(tone::color);
            let mark: Element<'_, Message> = match symbol {
                Some(symbol) => icon::from_name(symbol).size(12).icon().into(),
                None => cosmic::iced::widget::space().into(),
            };
            let ink = fill.map(|fill| {
                let light = 0.299 * fill.r + 0.587 * fill.g + 0.114 * fill.b;
                if light > 0.55 { Color::BLACK } else { Color::WHITE }
            });
            let content = container(mark).center(20.).class(cosmic::theme::Container::custom(
                move |theme| cosmic::iced::widget::container::Style {
                    icon_color: ink,
                    background: fill.map(Background::Color),
                    border: Border {
                        radius: 10.into(),
                        width: if fill.is_some() { 0. } else { 1. },
                        color: theme.current_container().component.divider.into(),
                    },
                    ..Default::default()
                },
            ));
            dots.push(super::tip::tip(
                button::custom(content)
                    .name(name.to_owned())
                    .selected(selected)
                    .id(cosmic::widget::Id::new(id))
                    .padding(3)
                    .class(swatch_style(selected, accent))
                    .on_press(message),
                name,
            ));
        };
        let wallpaper = self
            .profiles
            .suggestion()
            .and_then(|s| automatic::recommended_for(s, look.family));
        add(
            wallpaper,
            Some("preferences-desktop-wallpaper-symbolic"),
            "Follow the wallpaper",
            choice == Choice::Wallpaper,
            "looks-color-wallpaper".into(),
            edit(Edit::ThemeColors(true)),
        );
        add(
            Some(look.family.map_or_else(
                || crate::desktop_theme::bytes(Palette::named(&self.config.theme).accent),
                Family::accent,
            )),
            None,
            "The style’s own color",
            choice == Choice::Style,
            "looks-color-style".into(),
            edit(Edit::ThemeColors(false)),
        );
        for (index, &hue) in self.wallpaper_hues().iter().take(5).enumerate() {
            add(
                Some(hue),
                None,
                &format!("Keep {}", hue_name(hue)),
                choice == Choice::Hue(index),
                format!("looks-color-hue-{index}"),
                edit(Edit::ThemeAccent(hue)),
            );
        }
        let custom = (choice == Choice::Custom).then_some(look.accent).flatten();
        add(
            custom,
            Some("list-add-symbolic"),
            "Choose your own color",
            choice == Choice::Custom,
            "looks-color-custom".into(),
            Message::SearchResult(crate::settings::navigation::ACCENT_COLOR),
        );
        row::with_children(dots).spacing(2).into()
    }

    /// One color choice: from the wallpaper (it follows changes), one of
    /// its fixed hues, the style's own color, or a custom one; then the
    /// optional matching wallpaper.
    fn look_colors(&self, look: &Look) -> Vec<Element<'_, Message>> {
        let family = look.family;
        let accent = self.settings_accent();
        let choice = self.choice(look);
        let chip = |content: Element<'static, Message>,
                    selected: bool,
                    message: Message,
                    id: String|
         -> Element<'static, Message> {
            container(
                button::custom(content)
                    .class(tile_style(selected, accent))
                    .selected(selected)
                    .padding([5, 10])
                    .on_press(message),
            )
            .id(cosmic::widget::Id::new(id))
            .into()
        };
        let named = |rgb: Option<[u8; 3]>, title: String| -> Element<'static, Message> {
            let mut parts: Vec<Element<'static, Message>> = Vec::new();
            if let Some(rgb) = rgb {
                parts.push(dot(tone::color(rgb), 16.));
            }
            parts.push(label(title, 13., FG));
            row::with_children(parts)
                .spacing(7)
                .align_y(Alignment::Center)
                .into()
        };
        let auto_rgb = self
            .profiles
            .suggestion()
            .and_then(|s| automatic::recommended_for(s, family));
        let mut chips = vec![chip(
            named(auto_rgb, "From wallpaper".into()),
            choice == Choice::Wallpaper,
            edit(Edit::ThemeColors(true)),
            "theme-color-wallpaper".into(),
        )];
        chips.push(chip(
            named(
                Some(family.map_or_else(
                    || crate::desktop_theme::bytes(Palette::named(&self.config.theme).accent),
                    Family::accent,
                )),
                family.map_or("Style color", Family::title).into(),
            ),
            choice == Choice::Style,
            edit(Edit::ThemeColors(false)),
            "theme-color-style".into(),
        ));
        let custom_rgb = (choice == Choice::Custom).then_some(look.accent).flatten();
        chips.push(chip(
            named(custom_rgb, "Custom".into()),
            choice == Choice::Custom,
            edit(Edit::ThemeCustom(Some(
                custom_rgb
                    .or(look.accent)
                    .map(|[r, g, b]| format!("#{r:02X}{g:02X}{b:02X}"))
                    .unwrap_or_default(),
            ))),
            "theme-color-custom".into(),
        ));
        let neutral = self
            .profiles
            .suggestion()
            .is_some_and(|s| s.accents.is_empty() && !s.swatches.is_empty());
        // Always show the scope and status of a wallpaper-linked accent.
        let live = matches!(choice, Choice::Wallpaper);
        let description = match choice {
            Choice::Wallpaper if neutral => format!(
                "This wallpaper has no strong color, so {}’s own is used until it changes",
                family.map_or("your palette", Family::title)
            ),
            Choice::Wallpaper if auto_rgb.is_some() => {
                "One accent across all displays. Updates when the wallpaper changes.".to_string()
            }
            Choice::Wallpaper => self
                .profiles
                .theme_problem()
                .or(self.profiles.colors_unavailable())
                .map_or_else(
                    || "Finding your wallpaper’s colors…".to_string(),
                    str::to_string,
                ),
            Choice::Hue(_) => "A color from your wallpaper. It stays as it is".to_string(),
            Choice::Style => match family {
                Some(family) => format!("Highlights and buttons, from the {} style", family.title()),
                None => "Highlights and buttons, from your style".to_string(),
            },
            Choice::Custom => "Your color".to_string(),
        };
        // Labelled like every other row: the name left, the choices right.
        let mut rows = vec![self.search_target(
            "appearance-accent",
            split(
                if live {
                    detail_state("Accent color", description)
                } else {
                    detail("Accent color", description)
                },
                row::with_children(chips)
                    .spacing(4)
                    .wrap()
                    .vertical_spacing(4)
                    .into(),
            ),
        )];
        let hues = self.wallpaper_hues();
        if !hues.is_empty() {
            let swatches = hues.iter().enumerate().map(|(index, &hue)| {
                let [r, g, b] = hue;
                let title = hue_name(hue);
                let label = if hues.iter().any(|&h| h != hue && hue_name(h) == title) {
                    format!("#{r:02X}{g:02X}{b:02X}")
                } else {
                    title.to_owned()
                };
                cosmic::widget::tooltip(
                    chip(
                        named(Some(hue), label),
                        choice == Choice::Hue(index),
                        edit(Edit::ThemeAccent(hue)),
                        format!("theme-color-hue-{index}"),
                    ),
                    text::body(format!("Keep {title} · #{r:02X}{g:02X}{b:02X} when the wallpaper changes")).size(12),
                    cosmic::widget::tooltip::Position::Top,
                ).into()
            });
            rows.push(self.search_target(
                "appearance-wallpaper-color",
                split(
                    detail_state("Keep a wallpaper color", "Stays the same if you change the picture"),
                    row::with_children(swatches.collect::<Vec<_>>())
                        .spacing(6).wrap().vertical_spacing(6).into(),
                ),
            ));
        } else if self.search_selected == Some(crate::settings::navigation::KEEP_WALLPAPER_COLOR) {
            // The source can be neutral or still loading. Search should
            // land on an explanation even when there are no swatches.
            rows.push(self.search_target(
                "appearance-wallpaper-color",
                detail_state(
                    "Keep a wallpaper color",
                    if neutral {
                        "This picture has no strong colors. Choose Custom above to set your own."
                    } else {
                        "No suggestions available yet. Choose Custom above to set your own color."
                    },
                ),
            ));
        }
        if let Some(text) = &self.profiles.custom {
            let target = crate::settings::color_well::Target::ThemeCustom;
            rows.push(
                row::with_children(vec![
                    self.color_button(
                        "theme-color-hex",
                        target,
                        crate::settings::wallpaper::parse_rgb(text),
                        true,
                    ),
                    button::text("Done")
                        .on_press(edit(Edit::ThemeCustom(None)))
                        .into(),
                ])
                .spacing(8)
                .align_y(Alignment::Center)
                .into(),
            );
            if let Some(panel) = self.color_panel(target, &[]) {
                rows.push(panel);
            }
        }
        rows
    }
}

/// Short color names help distinguish the swatches without relying on
/// color vision. Hue is perceptual, using the same OKLCH space as analysis.
fn hue_name(rgb: [u8; 3]) -> &'static str {
    let color = tone::lch(rgb);
    if color.c < tone::NEUTRAL {
        return "Gray";
    }
    match color.h.to_degrees().rem_euclid(360.) as u16 {
        12..=36 => "Red",
        37..=64 => "Orange",
        65..=86 => "Amber",
        87..=112 => "Yellow",
        113..=132 => "Lime",
        133..=161 => "Green",
        162..=193 => "Teal",
        194..=219 => "Cyan",
        220..=244 => "Sky",
        245..=268 => "Blue",
        269..=291 => "Violet",
        292..=323 => "Purple",
        _ => "Pink",
    }
}

/// A section's name with one line on what it changes.
fn section_title<'a>(title: &'a str, description: &'a str) -> Element<'a, Message> {
    column::with_children(vec![
        text::heading(title).into(),
        label(description, 12., MUTED),
    ])
    .spacing(2)
    .width(Length::Fill)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_test::Native;
    use cosmic::{Application, iced::Size};

    #[test]
    fn gallery_images_keep_their_size_and_build_once_after_entering_view() {
        let name = "settings::view::themes::tests::gallery_images_keep_their_size_and_build_once_after_entering_view";
        if crate::displays::test_support::isolated(name) {
            return;
        }
        use std::cell::Cell;
        fn tile<'a>(app: &'a Settings, builds: &'a Cell<u32>) -> Element<'a, Message> {
            let image = app.gallery_specimen("sample", 220., move || {
                builds.set(builds.get() + 1);
                container(cosmic::iced::widget::space())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .id("painted-image")
                    .into()
            });
            column::with_children(vec![image, label("X", 14., FG)]).into()
        }
        let (mut app, _) = Settings::init(cosmic::app::Core::default(), Page::Themes);
        let builds = Cell::new(0);
        let mut native = Native::new(Size::new(400., 300.));
        let (messages, _) = native.event(
            tile(&app, &builds),
            cosmic::iced::Event::Window(cosmic::iced::window::Event::RedrawRequested(
                std::time::Instant::now(),
            )),
            cosmic::iced::Point::ORIGIN,
        );
        assert_eq!(builds.get(), 0);
        assert!(
            messages
                .iter()
                .any(|message| matches!(message, Message::GalleryVisible("sample")))
        );
        for message in messages {
            let _ = app.update(message);
        }
        let bounds = native.bounds(tile(&app, &builds), "painted-image");
        assert_eq!((bounds.width, bounds.height), (220., 136.));
        native.render(tile(&app, &builds), &cosmic::Theme::dark());
        assert_eq!(builds.get(), 1);
    }

    #[test]
    fn surface_styles_open_from_search_and_preview_without_applying() {
        if crate::displays::test_support::isolated(
            "settings::view::themes::tests::surface_styles_open_from_search_and_preview_without_applying",
        ) {
            return;
        }
        if std::env::var_os("DESKTOP_CARDS_LAYOUT_EVIDENCE").is_some()
            && std::path::Path::new("/usr/share/icons").is_dir()
        {
            let root = crate::test_env::assert_isolated();
            std::os::unix::fs::symlink("/usr/share/icons", root.join("data/icons")).unwrap();
        }
        let (mut app, _) = Settings::init(cosmic::app::Core::default(), Page::Overview);
        let mut page = Native::new(Size::new(1024., 720.));
        let mut specimen = Native::new(Size::new(520., 322.));
        let applied = app.config.appearance.family;
        for (query, family) in [
            ("Windows 11", Family::MicaSlate),
            ("tape deck", Family::TapeDeck),
            ("porcelain", Family::Porcelain),
            ("blueprint", Family::Blueprint),
        ] {
            let hit = crate::settings::navigation::search(query)[0];
            assert_eq!(hit.anchor(), format!("preset-{}", family.preset()));
            let _ = app.handle(Message::SearchResult(hit));
            assert!(page.try_bounds(app.settings_view(), hit.anchor()).is_some());
            assert_eq!(app.config.appearance.family, applied);
            let preview = || app.style_specimen(family, &app.look(), 520.);
            let clock = specimen.text_bounds(preview(), "09:41");
            let date = specimen.text_bounds(preview(), "Wednesday");
            assert!(clock.y + clock.height <= date.y, "overlapping clock in {family:?}");
            specimen.capture(
                preview(),
                &cosmic::Theme::dark(),
                family.id(),
            );
        }
    }
}
