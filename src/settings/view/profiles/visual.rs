//! Live draft of the desktop. Controls project into the same Config used by
//! the normal look preview. Only the studio can save or apply it.
use super::super::{adaptive, gallery};
use super::*;
use crate::desktop_theme::{Family, Shadow, Surface};
use crate::materials::Kind;
use crate::rain::GlassMode;
use crate::settings::profiles::studio::Pick;
use crate::settings::visual::{self, Action, Change, Dial, Tab};
use cosmic::widget::dropdown;

fn action(value: Action) -> Message {
    Message::Visual(value)
}
fn set(value: Change) -> Message {
    action(Action::Set(value))
}

pub(super) fn pick_card<'a>(
    sample: Element<'a, Message>,
    widget: Widget,
    selected: Option<Widget>,
    accent: Color,
    size: [f32; 2],
) -> Element<'a, Message> {
    let chosen = selected == Some(widget);
    let sample =
        container(sample)
            .width(size[0])
            .height(size[1])
            .class(cosmic::theme::Container::custom(move |_| {
                cosmic::iced::widget::container::Style {
                    border: Border {
                        color: accent,
                        width: if chosen { 2. } else { 0. },
                        radius: 6.into(),
                    },
                    ..Default::default()
                }
            }));
    button::custom(sample)
        .class(super::super::home::hotspot(accent, 6.))
        .padding(0)
        .id(format!("visual-card-{}", widget.key()).into())
        .name(format!("Edit the {} lens", widget.title()))
        .on_press(action(Action::Target(Some(widget))))
        .into()
}

fn dial(
    d: Dial,
    title: &'static str,
    value: u8,
    target: Option<Widget>,
    accent: Color,
) -> Element<'static, Message> {
    let units = match d {
        Dial::Radius | Dial::Blur | Dial::Curve => " px",
        _ => "%",
    };
    let value = value.clamp(*d.range().start(), *d.range().end());
    let slider = slider(d.range(), value, move |v| {
        action(Action::Try(Change::Set(d, v, target)))
    })
    .name(title)
    .on_release(action(Action::Commit));
    column::with_children(vec![
        split(
            label(title, 13., FG),
            label(format!("{value}{units}"), 13., accent),
        ),
        container(completed_slider(slider.into(), action(Action::Commit)))
            .id(format!("visual-{d:?}").to_lowercase())
            .width(Length::Fill)
            .into(),
    ])
    .spacing(2)
    .into()
}

fn select<'a>(title: &'static str, options: Element<'a, Message>) -> Element<'a, Message> {
    column::with_children(vec![label(title, 13., MUTED), options])
        .spacing(4)
        .into()
}

impl Settings {
    pub(in crate::settings::view) fn appearance_title(&self) -> Element<'_, Message> {
        if let Some(draft) = &self.profiles.studio {
            return self.studio_title(draft);
        }
        self.title_row(Page::AppearanceMenu.title(), vec![self.look_library_link()])
    }

    pub(in crate::settings::view) fn appearance_editor(&self) -> Element<'_, Message> {
        // Recovery allows navigation but blocks design edits, including
        // the editor's tab switches. Keep the page links directly reachable.
        if self.config.design_problem.is_some() {
            let mut links = Vec::new();
            self.visual_more(&mut links);
            return column::with_children(links).spacing(12).width(Length::Fill).into();
        }
        let editor = &self.profiles;
        if editor.studio.is_some() {
            return self.studio_page();
        }
        let mut items = Vec::new();
        if editor.unavailable().is_some() {
            items.push(unreadable_banner("looks-retry", edit(Edit::Retry)));
        }
        items.extend(super::super::windows::recovery_banner(
            editor.recovery(),
            editor.writable(),
            edit(Edit::Recover),
            edit(Edit::KeepRecovery),
        ));
        if let Some(notice) = &editor.notice {
            items.push(label(notice.text().to_string(), 13., MUTED));
        }
        items.push(self.visual_editor(None, (self.content_width() - 12.).max(220.)));
        column::with_children(items)
            .spacing(12)
            .width(Length::Fill)
            .into()
    }

    pub(in crate::settings::view) fn look_library_link(&self) -> Element<'static, Message> {
        title_action("All looks", "appearance-looks")
            .on_press(Message::Page(Page::DesktopProfiles))
            .into()
    }

    pub(super) fn visual_editor<'a>(
        &'a self,
        name: Option<Element<'a, Message>>,
        available: f32,
    ) -> Element<'a, Message> {
        let before = self.visual.compare;
        let compact = self.window.height < 640.;
        let wide = available >= 494.;
        let scene_width = if wide { available * 0.61 } else { available };
        let height =
            (scene_width * 0.59).clamp(112., (self.window.height - 343.).clamp(120., 497.));
        let mut preview = self.profiles.preview().cloned();
        let mut config = preview
            .as_ref()
            .and_then(|p| p.config.clone())
            .unwrap_or_else(|| self.config.clone());
        if let Some(change) = &self.visual.slider {
            let _ = change.project(&mut config);
        }
        let picture = if let Some(mut draft) = preview.take() {
            if before {
                draft = comparison_current(&draft, self.profiles.plan());
            } else {
                draft.config = Some(config.clone());
            }
            self.profile_scene(draft, height, before, false)
        } else {
            label("Reading desktop…", 14., MUTED)
        };
        let mut scene = vec![
            container(picture)
                .width(Length::Fill)
                .id("studio-preview")
                .into(),
        ];
        let scope = match self.visual.tab {
            Tab::Wallpaper | Tab::More => "Whole desktop",
            Tab::Glass if self.visual.target.is_some() => "This widget",
            _ => "All widgets",
        };
        let accent = self.settings_accent();
        let status = label(scope, 13., accent);
        if let Some(name) = name {
            let compare = hold_compare(before, "visual-compare", "visual-hold", |on| {
                action(Action::Compare(on))
            });
            scene.push(
                row::with_children(vec![container(status).width(Length::Fill).into(), compare])
                    .spacing(5)
                    .align_y(Alignment::Center)
                    .into(),
            );
            if self.page != Page::AppearanceMenu {
                scene.push(name);
                scene.push(
                    button::text("All parts")
                        .id("visual-close".into())
                        .on_press(action(Action::Close))
                        .into(),
                );
            }
        } else {
            scene.push(split(status, label("Preview", 13., MUTED)));
            if wide {
                scene.push(label(
                    "Select a widget in the picture to edit its lens.",
                    13.,
                    MUTED,
                ));
            }
        }
        let left = column::with_children(scene)
            .spacing(if compact { 6 } else { 10 })
            .width(Length::Fill);
        let tabs = row::with_children(Tab::ALL.map(|tab| {
            let active = self.visual.tab == tab;
            button::custom(label(tab.label(), 13., if active { FG } else { MUTED }))
                .padding([7, if available >= 670. { 12 } else { 6 }])
                .id(format!("visual-tab-{tab:?}").to_lowercase().into())
                .class(chip_style(active, accent))
                .selected(active)
                .name(tab.label())
                .on_press(action(Action::Tab(tab)))
                .into()
        }))
        .spacing(3)
        .wrap()
        .vertical_spacing(3);
        let mut controls = vec![];
        match self.visual.tab {
            Tab::Style => self.visual_styles(&config, &mut controls),
            Tab::Wallpaper => self.visual_wallpaper(&mut controls),
            Tab::Glass => self.visual_glass(&config, &mut controls),
            Tab::Surface => self.visual_surface(&config, &mut controls),
            Tab::Colors => {
                controls.push(self.visual_colors(&config));
                controls.push(dial(
                    Dial::Tint,
                    "Wallpaper tint",
                    config.appearance.widget_tint,
                    None,
                    accent,
                ));
                controls.push(label(
                    "Follow the wallpaper or choose a fixed accent for your widgets.",
                    13.,
                    MUTED,
                ));
            }
            Tab::Type => self.visual_type(&config, &mut controls),
            Tab::More => self.visual_more(&mut controls),
        };
        let right = column::with_children(controls)
            .spacing(10)
            .width(Length::Fill);
        let right: Element<'_, Message> = if wide {
            // Keep the scene and tabs fixed while browsing a long collection.
            scrollable(container(right).padding([0, 10, 6, 0]).width(Length::Fill))
                .height((self.window.height - 258.).clamp(184., 840.))
                .width(Length::Fill)
                .id(format!("visual-options-{:?}", self.visual.tab))
                .into()
        } else {
            right.into()
        };
        let columns = adaptive::page(left.into(), right, [236., 252.], adaptive::Pattern::Scene);
        column::with_children(vec![
            container(tabs).width(Length::Fill).id("visual-tabs").into(),
            columns,
        ])
        .spacing(if compact { 8 } else { 14 })
        .width(Length::Fill)
        .into()
    }

    fn visual_styles(&self, c: &Config, controls: &mut Vec<Element<'static, Message>>) {
        let accent = self.settings_accent();
        let selected = c.appearance.family;
        controls.push(
            container(split(
                label("Widget theme", 14., FG),
                label(selected.map_or("Custom", Family::title), 13., accent),
            ))
            .id("visual-widget-theme")
            .width(Length::Fill)
            .into(),
        );
        for pair in Family::ALL.chunks(2) {
            let mut cells = vec![];
            for &family in pair {
                let (a, b) = family.wallpaper();
                let palette = [a, b, family.accent()].map(|[r, g, b]| Color::from_rgb8(r, g, b));
                let title = family.title();
                let active = selected == Some(family);
                let [r, g, b] = family.surface(family.accent());
                let bg = Color::from_rgb8(r, g, b);
                let ink = crate::desktop_theme::ink(palette[2], bg);
                let sample = container(
                    text::body("Aa")
                        .size(18)
                        .font(
                            family
                                .spec()
                                .body
                                .font(crate::desktop_theme::font_installed),
                        )
                        .class(cosmic::theme::Text::Color(ink)),
                )
                .center_x(34.)
                .center_y(30.)
                .class(cosmic::theme::Container::custom(move |_| {
                    cosmic::iced::widget::container::Style {
                        background: Some(bg.into()),
                        border: Border {
                            radius: (family.geometry().1 as f32 * 0.38).into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                }));
                let body = column::with_children(vec![
                    row::with_children(vec![sample.into(), gallery::palette_dots(palette, 12)])
                        .spacing(7)
                        .align_y(Alignment::Center)
                        .into(),
                    label(title, 13., if active { accent } else { FG }),
                ])
                .spacing(6);
                cells.push(
                    button::custom(body)
                        .class(tile_style(active, accent))
                        .padding([9, 10])
                        .name(title)
                        .id(format!("visual-style-{}", family.id()).into())
                        .width(Length::FillPortion(1))
                        .on_press(set(Change::Family(family)))
                        .into(),
                );
            }
            if cells.len() < 2 {
                cells.push(cosmic::widget::space().width(Length::FillPortion(1)).into());
            }
            controls.push(row::with_children(cells).spacing(8).into());
        }
    }

    fn visual_wallpaper(&self, controls: &mut Vec<Element<'static, Message>>) {
        let active = self.profiles.profile().and_then(bundled_name);
        let choose = button::standard("Open file…")
            .id("visual-picture".into())
            .on_press(action(Action::ChoosePicture));
        let reset = button::text("Keep mine").on_press_maybe(
            self.profiles
                .profile()
                .is_some_and(|p| p.wallpaper.is_some())
                .then(|| action(Action::Wallpaper(Pick::Leave))),
        );
        controls.push(
            row::with_children(vec![choose.into(), reset.into()])
                .spacing(6)
                .align_y(Alignment::Center)
                .wrap()
                .into(),
        );
        for pair in crate::desktop::wallpaper::BUNDLED.chunks(2) {
            let entries = pair.iter().map(|&(key, title)| {
                let mut parts = vec![];
                if let Some(image) = bundled_handle(key) {
                    parts.push(gallery::cover(image, Length::Fill, 63., 6.));
                }
                parts.push(label(title, 13., FG));
                button::custom(column::with_children(parts).spacing(6))
                    .class(tile_style(active == Some(key), self.settings_accent()))
                    .name(title)
                    .id(format!("visual-wallpaper-{key}").into())
                    .width(Length::FillPortion(1))
                    .padding(6)
                    .on_press(action(Action::Wallpaper(Pick::Wallpaper(key))))
                    .into()
            });
            controls.push(row::with_children(entries).spacing(8).into());
        }
    }

    fn visual_more(&self, controls: &mut Vec<Element<'static, Message>>) {
        controls.push(label("Desktop settings", 15., FG));
        for &(page, caption) in crate::settings::navigation::APPEARANCE_PAGES {
            let title = page.title();
            controls.push(
                button::custom(split(
                    detail_state(title, caption),
                    icon::from_name("go-next-symbolic").size(14).icon().into(),
                ))
                .id(page.key().into())
                .name(title)
                .width(Length::Fill)
                .class(tile_style(false, self.settings_accent()))
                .on_press(Message::Page(page))
                .into(),
            );
        }
        controls.push(
            button::text("Quick themes and system colors")
                .id(Page::Themes.key().into())
                .on_press(Message::Page(Page::Themes))
                .into(),
        );
    }

    fn visual_colors(&self, c: &Config) -> Element<'static, Message> {
        let auto = self.profiles.visible_palette().and_then(|p| {
            crate::desktop::wallpaper::automatic::recommended_for(p, c.appearance.family)
        });
        let follow = c.appearance.wallpaper_colors;
        let generate = button::standard(if follow {
            "Following wallpaper"
        } else {
            "Match wallpaper"
        })
        .id("visual-generate".into())
        .on_press_maybe(auto.map(|_| action(Action::Generate)));
        let mut colors: Vec<_> = self
            .profiles
            .wallpaper_accents()
            .iter()
            .copied()
            .take(7)
            .collect();
        if colors.is_empty() {
            colors.extend([
                [128, 181, 241],
                [146, 212, 197],
                [238, 189, 138],
                [226, 150, 174],
                [184, 162, 242],
            ]);
        }
        if let Some(color) = c.appearance.accent.filter(|v| !colors.contains(v)) {
            colors.insert(0, color);
        }
        let chips: Vec<Element<'static, Message>> = colors
            .into_iter()
            .enumerate()
            .map(|(i, rgb @ [r, g, b])| {
                let color = Color::from_rgb8(r, g, b);
                button::custom(dot(color, 23.))
                    .padding(4)
                    .class(tile_style(
                        !follow && Some(rgb) == c.appearance.accent,
                        self.settings_accent(),
                    ))
                    .id(format!("visual-accent-{i}").into())
                    .name(format!("Use #{r:02X}{g:02X}{b:02X}"))
                    .on_press(set(Change::Accent(rgb)))
                    .into()
            })
            .collect();
        let subtitle = if auto.is_some() {
            "Accent"
        } else {
            "Accent · wallpaper colors unavailable"
        };
        column::with_children(vec![
            split(label(subtitle, 13., MUTED), generate.into()),
            row::with_children(chips)
                .spacing(5)
                .wrap()
                .vertical_spacing(5)
                .into(),
        ])
        .spacing(7)
        .into()
    }

    fn visual_glass(&self, c: &Config, controls: &mut Vec<Element<'static, Message>>) {
        if c.borderless_widgets() {
            controls.push(label(
                "Borderless widgets use the wallpaper directly. Your glass choices are saved.",
                13.,
                MUTED,
            ));
            controls.push(
                button::text("Show card backgrounds")
                    .on_press(set(Change::Surface(Some(Surface::Panel))))
                    .into(),
            );
            return;
        }
        let target = self.visual.target;
        let mut widgets = vec![None];
        widgets.extend(
            Widget::ALL
                .into_iter()
                .filter(|w| c.widget_visible(*w) || Some(*w) == target)
                .map(Some),
        );
        let labels: Vec<_> = widgets
            .iter()
            .map(|w| w.map_or("All widgets", Widget::title))
            .collect();
        let choice = dropdown(
            labels,
            widgets.iter().position(|w| *w == target),
            move |i| action(Action::Target(widgets[i])),
        );
        let reset = if let Some(widget) = target {
            if c.rain.finishes.linked(widget).is_some() {
                "Use linked"
            } else {
                "Use shared"
            }
        } else {
            "Off"
        };
        let own = target.map_or(
            c.rain.enabled && c.rain.effect == crate::rain::Effect::Lens,
            |w| c.rain.finishes.individual(w).is_some(),
        );
        let unset = button::text(reset)
            .id("visual-inherit".into())
            .on_press_maybe(own.then_some(set(Change::Glass(target, None))));
        controls.push(split(choice.into(), unset.into()));
        let glass = visual::glass(c, target);
        let accent = self.settings_accent();
        let tiles: Vec<Element<'static, Message>> = GlassMode::ALL
            .into_iter()
            .filter(|mode| mode.follows_picture())
            .map(|mode| {
                let image = cosmic::widget::image(super::super::widget_glass::still(Some(mode)))
                    .width(Length::Fill)
                    .height(Length::Shrink)
                    .content_fit(cosmic::iced::ContentFit::Contain)
                    .border_radius(6.);
                let active = glass.is_some_and(|g| g.mode == mode);
                let content = column::with_children(vec![
                    image.into(),
                    label(mode.title(), 13., if active { accent } else { FG }),
                ])
                .spacing(5)
                .align_x(Alignment::Center);
                button::custom(content)
                    .padding(5)
                    .class(tile_style(active, accent))
                    .name(mode.title())
                    .width(Length::FillPortion(1))
                    .id(format!("visual-{}", mode.title().to_lowercase().replace(' ', "-")).into())
                    .on_press(set(Change::Glass(target, Some(mode))))
                    .into()
            })
            .collect();
        controls.push(
            row::with_children(tiles)
                .spacing(6)
                .width(Length::Fill)
                .into(),
        );
        let modes = GlassMode::ALL;
        let labels: Vec<_> = modes.iter().map(|mode| mode.title()).collect();
        let selected = modes
            .iter()
            .position(|mode| glass.is_some_and(|g| g.mode == *mode));
        let select = dropdown(labels, selected, move |i| {
            set(Change::Glass(target, Some(modes[i])))
        });
        controls.push(split(label("All finishes", 13., MUTED), select.into()));
        if let Some(g) = glass {
            for (d, title, v) in [
                (Dial::Blur, "Blur", g.blur),
                (Dial::Frost, "Frost", g.frost),
                (Dial::Color, "Tint", g.tint),
                (Dial::Density, "Opacity", g.opacity),
                (
                    Dial::Curve,
                    "Corners",
                    g.radius.unwrap_or(c.appearance.corner_radius.min(32) as u8),
                ),
            ] {
                controls.push(dial(d, title, v, target, accent));
            }
        }
        let help = match target {
            Some(Widget::Clock) if crate::depth::behind_glass(c) => {
                "This clock is behind the wallpaper. Its glass appears when it returns to the front."
            }
            Some(_) if own => "This widget has its own finish. Other widgets keep their settings.",
            Some(_) => "Choose a finish or move a slider to give this widget its own glass.",
            None if c.rain.enabled && c.rain.effect != crate::rain::Effect::Lens => {
                "Shared glass replaces the wallpaper effect. Select one widget to keep the effect."
            }
            None => {
                "Shared glass applies to widgets without their own finish. Select a widget to customize it."
            }
        };
        controls.push(label(help, 13., MUTED));
    }
    fn visual_surface(&self, c: &Config, controls: &mut Vec<Element<'static, Message>>) {
        let a = c.appearance;
        let mut labels = vec!["Use shared"];
        labels.extend(Kind::ALL.map(Kind::title));
        let selected = c
            .materials
            .widgets
            .and_then(|f| {
                Kind::ALL
                    .iter()
                    .position(|kind| *kind == f.kind)
                    .map(|i| i + 1)
            })
            .unwrap_or(0);
        let material = dropdown(labels, Some(selected), |i| {
            set(Change::Material(
                i.checked_sub(1).and_then(|i| Kind::ALL.get(i).copied()),
            ))
        });
        controls.push(split(label("Material", 13., MUTED), material.into()));
        if c.materials
            .widgets()
            .is_some_and(|f| f.kind == Kind::Liquid)
        {
            controls.push(label(
                "Liquid colors the widget surface. The Lens tab controls optical effects.",
                13.,
                MUTED,
            ));
        }
        let backgrounds = [
            (None, "Auto"),
            (Some(Surface::Panel), "Panel"),
            (Some(Surface::Transparent), "Borderless"),
        ];
        let surface = segmented(
            backgrounds
                .map(|(value, name)| {
                    (
                        name.to_string(),
                        a.surface == value,
                        Some(set(Change::Surface(value))),
                    )
                })
                .into(),
            self.settings_accent(),
        );
        controls.push(
            container(select("Background", surface))
                .id("visual-background")
                .into(),
        );
        if a.surface == Some(Surface::Transparent) {
            let contrast = toggler(a.contrast_assist)
                .on_toggle(|enabled| set(Change::ContrastAssist(enabled)));
            controls.push(
                container(split(label("Easier to read", 13., MUTED), contrast.into()))
                    .id("visual-borderless-contrast")
                    .into(),
            );
            controls.push(label(if a.contrast_assist {
                "Easier to read adds a backing behind the text. Turn it off to see the wallpaper through your widgets."
            } else {
                "Widgets sit directly on the wallpaper. Choose Panel to restore your saved backgrounds and glass."
            }, 13., MUTED));
            return;
        }
        for (d, title, v) in [
            (Dial::Opacity, "Opacity", a.opacity),
            (Dial::Radius, "Corners", a.corner_radius.min(32) as u8),
            (Dial::Outline, "Border", a.border_opacity),
        ] {
            controls.push(dial(d, title, v, None, self.settings_accent()));
        }
        let shadows = [
            None,
            Some(Shadow::None),
            Some(Shadow::Soft),
            Some(Shadow::Hard),
            Some(Shadow::Glow),
        ];
        let choice = dropdown(
            vec!["Style default", "None", "Soft", "Hard", "Glow"],
            shadows.iter().position(|s| *s == a.widget_shadow),
            move |i| set(Change::Shadow(shadows[i])),
        );
        controls.push(split(label("Shadow", 13., MUTED), choice.into()));
        controls.push(label(
            "A lens can add its own edge and shadow on top of this surface.",
            12.,
            MUTED,
        ));
    }
    fn visual_type(&self, c: &Config, controls: &mut Vec<Element<'static, Message>>) {
        let families = self.widget_font_families();
        if self.font_loading {
            controls.push(label("Reading installed fonts…", 13., MUTED));
            return;
        }
        for (title, clock, current) in [
            ("Widget text", false, c.widget_font.as_deref()),
            ("Clock", true, c.clock_font.as_deref()),
        ] {
            let mut options = vec![None];
            options.extend(families.iter().cloned().map(Some));
            if let Some(name) = current.filter(|name| !families.iter().any(|s| s == name)) {
                options.push(Some(name.to_owned()));
            }
            let names: Vec<_> = options
                .iter()
                .map(|o| o.clone().unwrap_or_else(|| "Style default".into()))
                .collect();
            let choice = dropdown(
                names,
                options.iter().position(|s| s.as_deref() == current),
                move |i| set(Change::Font(clock, options[i].clone())),
            );
            controls.push(select(title, choice.into()));
        }
        controls.push(label(
            "Type applies to all cards. The clock can use a separate font.",
            12.,
            MUTED,
        ));
    }
}
