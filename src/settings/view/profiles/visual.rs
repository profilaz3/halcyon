//! Live draft of the desktop. Controls project into the same Config used by
//! the normal look preview. Only the studio can save or apply it.
use super::*;
use crate::desktop_theme::{Family, Shadow, Surface};
use crate::rain::GlassMode;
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
        .name(format!("Edit {} glass", widget.title()))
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
            label(title, 12., FG),
            label(format!("{value}{units}"), 12., accent),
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
    column::with_children(vec![label(title, 12., MUTED), options])
        .spacing(4)
        .into()
}

impl Settings {
    pub(super) fn visual_editor<'a>(
        &'a self,
        name: Element<'a, Message>,
        available: f32,
    ) -> Element<'a, Message> {
        let before = self.visual.compare;
        let wide = available >= 646.;
        let compact = self.window.height < 680.;
        let controls_width = (available * 0.35).clamp(296., 370.);
        let scene_width = if wide {
            available - controls_width - 18.
        } else {
            available
        };
        let height =
            (scene_width * 0.585).clamp(156., (self.window.height - 398.).clamp(174., 540.));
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
        let compare = hold_compare(before, "visual-compare", "visual-hold", |on| {
            action(Action::Compare(on))
        });
        let left = column::with_children(vec![
            container(picture)
                .width(Length::Fill)
                .id("studio-preview")
                .into(),
            split(
                button::text("All parts")
                    .id("visual-close".into())
                    .on_press(action(Action::Close))
                    .into(),
                compare,
            ),
            name,
            self.visual_colors(&config),
        ])
        .spacing(if compact { 6 } else { 10 })
        .width(Length::Fill);
        let tabs = segmented(
            [
                (Tab::Glass, "Glass"),
                (Tab::Surface, "Cards"),
                (Tab::Type, "Type"),
            ]
            .map(|(tab, title)| {
                (
                    title.to_string(),
                    self.visual.tab == tab,
                    Some(action(Action::Tab(tab))),
                )
            })
            .into(),
            self.settings_accent(),
        );
        let mut controls = vec![container(tabs).id("visual-tabs").into()];
        match self.visual.tab {
            Tab::Glass => self.visual_glass(&config, &mut controls),
            Tab::Surface => self.visual_surface(&config, &mut controls),
            Tab::Type => self.visual_type(&config, &mut controls),
        };
        let right = column::with_children(controls)
            .spacing(if compact { 5 } else { 10 })
            .width(Length::Fill);
        if wide {
            row::with_children(vec![
                left.into(),
                container(right).width(controls_width).into(),
            ])
            .spacing(18)
            .align_y(Alignment::Start)
            .width(Length::Fill)
            .into()
        } else {
            column::with_children(vec![left.into(), right.into()])
                .spacing(16)
                .into()
        }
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
            split(label(subtitle, 12., MUTED), generate.into()),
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
            .map(|w| w.map_or("Shared glass", Widget::title))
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
                    label(mode.title(), 12., if active { accent } else { FG }),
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
        controls.push(split(label("All finishes", 12., MUTED), select.into()));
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
        controls.push(label(help, 12., MUTED));
    }
    fn visual_surface(&self, c: &Config, controls: &mut Vec<Element<'static, Message>>) {
        let a = c.appearance;
        let families = Family::ALL;
        let labels: Vec<_> = families.iter().map(|f| f.title()).collect();
        let selected = families.iter().position(|f| Some(*f) == a.family);
        let select_family = dropdown(labels, selected, move |i| set(Change::Family(families[i])));
        controls.push(split(label("Card style", 12., MUTED), select_family.into()));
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
            }, 12., MUTED));
            return;
        }
        for (d, title, v) in [
            (Dial::Tint, "Wallpaper tint", a.widget_tint),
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
        controls.push(split(label("Shadow", 12., MUTED), choice.into()));
        controls.push(label(
            "Sets the base style for all cards. Glass supplies its own edge and shadows.",
            12.,
            MUTED,
        ));
    }
    fn visual_type(&self, c: &Config, controls: &mut Vec<Element<'static, Message>>) {
        let families = self.widget_font_families();
        if self.font_loading {
            controls.push(label("Reading installed fonts…", 12., MUTED));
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
