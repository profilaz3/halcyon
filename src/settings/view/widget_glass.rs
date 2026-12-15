//! One staged finish for the native card and the optical pane behind it.
use super::*;
use crate::rain::{Effect, Glass, GlassMode, Preferences};
use crate::settings::{
    color_well,
    rain::{Edit, FinishTarget, GlassTab},
};
use cosmic::iced::widget::Stack;
use cosmic::widget::image::Handle;

mod choices;

fn set(p: Preferences) -> Message {
    Message::Rain(Edit::Set(p))
}

impl Settings {
    pub(super) fn widget_glass_editor(&self) -> Element<'_, Message> {
        let base = self.wallpaper.effect().unwrap_or(&self.config.rain);
        let target = self.rain.current_finish;
        let id = target.saved();
        let widget = target.individual();
        // Undo or another window may remove the finish being edited. Do
        // not retarget the next tint or slider change to shared glass.
        if id.is_some_and(|id| !base.finishes.entries.contains_key(&id)) {
            let (label, back) = self.rain.finish_widget.map_or_else(
                || ("Edit shared finish".to_owned(), FinishTarget::Shared),
                |w| {
                    (
                        format!("Edit {} only", w.title()),
                        FinishTarget::Individual(w),
                    )
                },
            );
            return column::with_children(vec![
                heading("Widget glass", "This saved finish is no longer available."),
                button::standard(label)
                    .id(cosmic::widget::Id::new("glass-missing-back"))
                    .on_press(Message::Rain(Edit::SelectFinish(back)))
                    .into(),
            ])
            .spacing(12)
            .into();
        }
        let p = target.read(base);
        let set = |next| set(target.store(base, next));
        let enabled = p.enabled && p.effect == Effect::Lens;
        let mut lens = p.clone();
        lens.enabled = true;
        lens.effect = Effect::Lens;
        let scope = match widget {
            Some(w) => {
                let source = base
                    .finishes
                    .linked(w)
                    .filter(|_| base.enabled && base.effect == Effect::Lens)
                    .map_or("the shared finish", |f| f.name.as_str());
                format!("Only {} changes. Choose Follow to use {source}.", w.title())
            }
            None if id.is_some() => "Changes apply to widgets using this saved finish.".into(),
            None => "Changes apply to widgets that follow the shared finish.".into(),
        };
        let mut rows = vec![heading("Widget glass", &scope)];
        if let Some(error) = self.wallpaper.unavailable() {
            rows.push(desktop::banner(error.to_owned(), desktop::WARN, vec![]));
            return column::with_children(rows).spacing(12).into();
        }
        let available = self.content_width();
        let side_by_side = available >= 642.;
        let width = if side_by_side {
            (available * 0.55).min(528.)
        } else {
            available.clamp(180., 528.)
        };
        let sample = self
            .rain
            .finish_widget
            .or(self.rain.glass_example)
            .unwrap_or(Widget::Music);
        let preview = self.glass_sample(&p, width, sample);
        let glass = lens.glass.unwrap_or_default();
        // A saved or individual finish can be edited while the desktop is
        // running a different effect. Follow always clears just the local pane.
        let modes = std::iter::once(None)
            .chain(GlassMode::ALL.map(Some))
            .map(|mode| {
                let mut next = lens.clone();
                next.glass = mode.map(|m| {
                    if glass.mode == m {
                        glass
                    } else {
                        glass.preset(m)
                    }
                });
                let selected = if let Some(w) = widget {
                    base.finishes.individual(w).map(|g| g.mode) == mode
                } else {
                    enabled && p.glass.map(|g| g.mode) == mode
                };
                let follow = widget.filter(|_| mode.is_none()).map(|w| {
                    if !base.enabled || base.effect != Effect::Lens {
                        choices::Follow::Off
                    } else if let Some(link) = base.finishes.linked(w) {
                        choices::Follow::Linked(link.glass.map(|g| g.mode))
                    } else {
                        choices::Follow::Shared(base.glass.map(|g| g.mode))
                    }
                });
                choices::Choice {
                    mode,
                    follow,
                    selected,
                    action: set(next),
                }
            });
        if let Some(f) = id.and_then(|id| base.finishes.entries.get(&id)) {
            rows.push(label(
                format!(
                    "Editing {} · {} linked",
                    f.name,
                    base.finishes
                        .links
                        .values()
                        .filter(|v| Some(**v) == id)
                        .count()
                ),
                13.,
                MUTED,
            ));
        }
        let adjustable = enabled && (widget.is_none() || p.glass.is_some());
        let customize = adjustable && self.open_sections.contains("customize-widget-glass");
        let mut editor = Vec::new();
        let name = if enabled {
            p.glass.map_or("Classic", |g| g.mode.title())
        } else {
            "Glass is off"
        };
        let mut title = vec![text::title3(name).into()];
        if target == FinishTarget::Shared && enabled {
            let mut off = base.clone();
            off.enabled = false;
            title.push(cosmic::widget::space().width(Length::Fill).into());
            title.push(
                button::text("Turn off")
                    .name("Turn off shared glass")
                    .id("widget-glass-off".into())
                    .on_press(Message::Rain(Edit::Set(off)))
                    .into(),
            );
        }
        editor.push(row::with_children(title).align_y(Alignment::Center).into());
        // Keep the named adjustment button in the same layout slot as
        // the description folds away, including on individual finishes.
        let mut description = Vec::new();
        if !customize {
            let hint = if enabled {
                choices::description(p.glass.map(|g| g.mode)).to_owned()
            } else if target == FinishTarget::Shared && base.enabled {
                format!(
                    "Choosing a finish replaces the {} wallpaper effect.",
                    base.effect.title()
                )
            } else if widget.is_some() {
                "Choose a finish below for this widget.".into()
            } else {
                "Choose a finish below to turn on widget glass.".into()
            };
            description.push(label(hint, BODY, FG));
            if self.rain.finish_widget.is_none() {
                description.push(label("Preview with sample data", 12., MUTED));
                description.push(segmented_group(
                    [Widget::Music, Widget::Weather, Widget::Messages]
                        .into_iter()
                        .map(|w| {
                            (
                                w.title().to_owned(),
                                sample == w,
                                Some(Message::Rain(Edit::GlassExample(w))),
                            )
                        })
                        .collect(),
                    self.settings_accent(),
                    Some("glass-example"),
                ));
            }
            if p.weather && widget.is_none() {
                description.push(label(
                    "Match the weather can temporarily replace this finish.",
                    12.,
                    MUTED,
                ));
            }
        }
        editor.push(column::with_children(description).spacing(9).into());
        let mut controls = Vec::new();
        if let Some(g) = p.active_glass().filter(|_| customize) {
            let tabs = [
                (GlassTab::Surface, "Surface"),
                (GlassTab::Tint, "Tint"),
                (GlassTab::Shape, "Shape"),
            ];
            controls.push(segmented(
                tabs.into_iter()
                    .map(|(tab, name)| {
                        (
                            name.to_owned(),
                            self.rain.glass_tab == tab,
                            Some(Message::Rain(Edit::GlassTab(tab))),
                        )
                    })
                    .collect(),
                self.settings_accent(),
            ));
            let make_slider = |title, unit, max, value, change: fn(&mut Glass, u8)| {
                let next = lens.clone();
                self.glass_slider(title, unit, max, value, move |value| {
                    let mut next = next.clone();
                    if let Some(glass) = &mut next.glass {
                        change(glass, value);
                    }
                    Message::Rain(Edit::Draft(target.store(base, next)))
                })
            };
            match self.rain.glass_tab {
                GlassTab::Surface => controls.push(group(
                    None,
                    vec![
                        make_slider("Frost level", "%", 100, g.frost, |g, n| g.frost = n),
                        make_slider("Backdrop blur", " px", 32, g.blur, |g, n| g.blur = n),
                        make_slider("Surface opacity", "%", 100, g.opacity, |g, n| g.opacity = n),
                    ],
                )),
                GlassTab::Tint => {
                    let target = color_well::Target::GlassTint;
                    let swatch = g.color.unwrap_or_else(|| self.config.widget_theme_accent());
                    let mut tint = vec![group_row_state(
                        "Tint color",
                        if g.color.is_some() {
                            "Custom color"
                        } else {
                            "Follows theme accent"
                        },
                        self.color_button(
                            "glass-tint-color",
                            target,
                            Some(color_well::rgb(swatch)),
                            true,
                        ),
                    )];
                    if let Some(picker) = self.color_panel(target, &[]) {
                        tint.push(picker);
                    } else if g.color.is_some() {
                        let mut next = lens.clone();
                        next.glass = Some(Glass { color: None, ..g });
                        tint.push(
                            button::text("Use theme accent")
                                .id(cosmic::widget::Id::new("glass-tint-theme"))
                                .on_press(set(next))
                                .into(),
                        );
                    }
                    tint.push(make_slider("Tint strength", "%", 100, g.tint, |g, n| {
                        g.tint = n
                    }));
                    controls.push(group(None, tint));
                }
                GlassTab::Shape => {
                    let mut style_config = self.config.clone();
                    style_config.rain.glass = None;
                    let style_radius = crate::widget_style::corner_radius(&style_config) as u8;
                    let mut shape = vec![make_slider(
                        "Corner radius",
                        " px",
                        32,
                        g.radius.unwrap_or(style_radius),
                        |g, n| g.radius = Some(n),
                    )];
                    if g.radius.is_some() {
                        let mut next = lens.clone();
                        next.glass = Some(Glass { radius: None, ..g });
                        shape.push(button::text("Use style corners").on_press(set(next)).into());
                    }
                    controls.push(group(None, shape));
                }
            }
        }
        if customize
            && widget.is_none()
            && enabled
            && (p.glass.is_none()
                || (matches!(glass.mode, GlassMode::Polished | GlassMode::Crystal | GlassMode::Prism)
                    && self.rain.glass_tab == GlassTab::Surface))
        {
            let next = lens.clone();
            controls.push(self.glass_slider(
                "Edge refraction",
                "%",
                100,
                p.refraction,
                move |value| {
                    let mut next = next.clone();
                    next.refraction = value;
                    Message::Rain(Edit::Draft(target.store(base, next)))
                },
            ));
        }
        if adjustable {
            editor.push(
                button::standard(if customize {
                    "Hide adjustments"
                } else {
                    "Customize finish…"
                })
                .id("customize-widget-glass".into())
                .on_press(Message::ToggleSection("customize-widget-glass"))
                .into(),
            );
        }
        editor.extend(controls);
        let inspector = column::with_children(editor)
            .spacing(10)
            .width(Length::Fill);
        if side_by_side {
            rows.push(
                row::with_children(vec![preview, inspector.into()])
                    .spacing(18)
                    .align_y(if customize {
                        Alignment::Start
                    } else {
                        Alignment::Center
                    })
                    .into(),
            );
        } else {
            rows.push(container(preview).center_x(Length::Fill).into());
            rows.push(inspector.into());
        }
        rows.push(choices::grid(modes, available, self.settings_accent()));
        rows.push(
            row::with_children(vec![
                button::text(if self.rain.library_open {
                    "Close saved finishes"
                } else {
                    "Saved finishes…"
                })
                .id(cosmic::widget::Id::new("glass-show-saved"))
                .on_press(Message::Rain(Edit::Library))
                .into(),
                button::text("Base surfaces · widgets, dock and panel")
                    .on_press(Message::Page(Page::Appearance))
                    .into(),
                button::text("Weather effects")
                    .on_press(Message::SearchResult(
                        crate::settings::navigation::WEATHER_EFFECTS,
                    ))
                    .into(),
            ])
            .spacing(8)
            .wrap()
            .into(),
        );
        if self.rain.library_open {
            rows.push(self.finish_library(base, id));
        }
        column::with_children(rows).spacing(14).into()
    }

    fn finish_library<'a>(&'a self, p: &'a Preferences, id: Option<u32>) -> Element<'a, Message> {
        let lib = &p.finishes;
        let name = &self.rain.finish_name;
        let action = |v| Message::Rain(v);
        let mut rows = Vec::new();
        let widget = self.rain.finish_widget;
        if let Some(w) = widget {
            let target = FinishTarget::Individual(w);
            let selected = self.rain.current_finish == target;
            rows.push(group_row_state(
                format!("{} only", w.title()),
                self.inherited_finish(w),
                button::text(if selected { "Editing" } else { "Edit" })
                    .id(cosmic::widget::Id::new("glass-edit-individual"))
                    .on_press_maybe((!selected).then_some(action(Edit::SelectFinish(target))))
                    .into(),
            ));
        }
        let mut choose = |key: Option<u32>, title: String| {
            let target = key.map_or(FinishTarget::Shared, FinishTarget::Saved);
            let selected = self.rain.current_finish == target;
            let mut buttons = vec![
                button::text(if selected { "Editing" } else { "Edit" })
                    .on_press_maybe((!selected).then_some(action(Edit::SelectFinish(target))))
                    .into(),
            ];
            if let Some(w) = widget {
                let linked = !lib.local.contains_key(&w) && lib.links.get(&w).copied() == key;
                buttons.push(
                    button::text(if linked {
                        "In use".to_string()
                    } else {
                        format!("Use on {}", w.title())
                    })
                    .on_press_maybe((!linked).then_some(action(Edit::LinkFinish(w, key))))
                    .into(),
                );
            }
            rows.push(group_row(
                &title,
                "",
                row::with_children(buttons).spacing(4).into(),
            ));
        };
        choose(None, "Shared finish".into());
        for (&key, f) in &lib.entries {
            choose(Some(key), f.name.clone());
        }
        rows.push(
            text_input("Finish name", name)
                .on_input(|v| Message::Rain(Edit::FinishName(v)))
                .into(),
        );
        let mut actions = vec![
            button::suggested(if id.is_some() {
                "Save as copy"
            } else {
                "Save finish"
            })
            .on_press_maybe(
                (lib.entries.len() < 32
                    && (lib.valid_name(name, None)
                        || id.is_some_and(|id| lib.entries[&id].name == name.trim())))
                .then_some(action(Edit::StoreFinish { copy: true })),
            )
            .into(),
        ];
        if let Some(key) = id {
            actions.push(
                button::text("Rename")
                    .on_press_maybe(
                        (lib.valid_name(name, id) && name.trim() != lib.entries[&key].name)
                            .then_some(action(Edit::StoreFinish { copy: false })),
                    )
                    .into(),
            );
            actions.push(
                button::text(if self.rain.confirm_remove {
                    "Confirm removal"
                } else {
                    "Remove…"
                })
                .on_press(action(Edit::RemoveFinish))
                .into(),
            );
            if self.rain.confirm_remove {
                let n = lib
                    .links
                    .iter()
                    .filter(|(w, v)| **v == key && !lib.local.contains_key(w))
                    .count();
                rows.push(label(
                    format!(
                        "{n} linked widgets will use the shared finish. You can undo this change."
                    ),
                    13.,
                    MUTED,
                ));
            }
        }
        rows.push(row::with_children(actions).spacing(6).into());
        group(Some("Saved finishes"), rows)
    }

    fn glass_slider<'a>(
        &self,
        title: &'static str,
        unit: &str,
        max: u8,
        value: u8,
        change: impl Fn(u8) -> Message + 'a,
    ) -> Element<'a, Message> {
        let commit = Message::Rain(Edit::Commit);
        column::with_children(vec![
            split(
                label(title, 13., FG),
                label(format!("{value}{unit}"), 12., MUTED),
            ),
            slider(0..=max, value, change)
                .on_release(commit.clone())
                .width(Length::Fill)
                .apply(|v| completed_slider(v.into(), commit)),
        ])
        .spacing(4)
        .into()
    }

    fn glass_sample(&self, prefs: &Preferences, w: f32, target: Widget) -> Element<'_, Message> {
        static SAMPLE: std::sync::OnceLock<Handle> = std::sync::OnceLock::new();
        let fallback = || {
            SAMPLE.get_or_init(|| {
                let image = ::image::load_from_memory(include_bytes!(
                    "../../../assets/looks/evening-wallpaper.jpg"
                ))
                .expect("bundled glass preview wallpaper")
                .resize_to_fill(800, 450, ::image::imageops::FilterType::Triangle)
                .into_rgba8();
                Handle::from_rgba(image.width(), image.height(), image.into_raw())
            })
        };
        let handle = self
            .wallpaper
            .shown()
            .handle
            .as_ref()
            .filter(|h| matches!(h, Handle::Rgba { .. }))
            .unwrap_or_else(fallback);
        // Wallpaper previews are already fitted to a 16:9 screen. Give
        // the photo and the refracting pane exactly the same frame.
        let h = (w * 9. / 16.).max(186.);
        let cw = (w - 40.).min(472.);
        let ch = (h - 42.).min(212.);
        let mut cfg = self.config.clone();
        cfg.rain = prefs.clone();
        let _finish = crate::widget_style::for_glass_preview(prefs.active_glass());
        let mut layers = vec![
            cosmic::widget::image(handle.clone())
                .content_fit(cosmic::iced::ContentFit::Fill)
                .border_radius(12.)
                .width(w)
                .height(h)
                .into(),
        ];
        if prefs.enabled
            && prefs.effect == Effect::Lens
            && let Some(scene) = self.rain.scene(handle)
        {
            scene.set_panes(crate::rain::gpu::Panes {
                rects: vec![[(w - cw) / (2. * w), (h - ch) / (2. * h), cw / w, ch / h]],
                radius: crate::widget_style::corner_radius(&cfg) / h,
                ..crate::rain::gpu::Panes::for_theme(&cfg)
            });
            layers.push(
                cosmic::iced::widget::Shader::new(crate::rain::gpu::Program {
                    scene,
                    preferences: prefs.clone(),
                    running: false,
                    fixed_time: Some(0.),
                    fade: Default::default(),
                })
                .width(w)
                .height(h)
                .into(),
            );
        }
        use crate::tools::cards;
        let size = Some([cw, ch]);
        let card: Element<'_, Message> = match target {
            Widget::Music => {
                let now = std::time::Instant::now();
                let (feed, player) = cards::recipe::paused_sample();
                cards::music(
                    cards::MusicView {
                        feed: Some(feed),
                        player: Some(player),
                        art: Some(cards::recipe::sample_art()),
                        now,
                        manually_selected: false,
                        problem: false,
                        last: None,
                    },
                    &cfg,
                    None,
                    size,
                )
            }
            Widget::Folder => {
                let sample = crate::folder::sample();
                cfg.folder.path = Some(sample.source.clone());
                cfg.folder.show_hidden = false;
                cards::folder(&sample, &cfg, [cw, ch], |_| None, None)
            }
            Widget::Weather => {
                crate::app::settings_weather_preview_sized(&cfg, [cw, ch]).map(|_| Message::Preview)
            }
            Widget::Clock => {
                crate::app::settings_clock_preview(&cfg, [cw, ch]).map(|_| Message::Preview)
            }
            Widget::Devbox => crate::app::settings_devbox_preview(&cfg).map(|_| Message::Preview),
            Widget::Projects => {
                crate::app::settings_projects_preview(&cfg).map(|_| Message::Preview)
            }
            Widget::Markets => cards::markets(&self.tools.market_preview, &cfg, None, size),
            Widget::Devices => cards::devices(&cards::sample_devices(), &cfg, None, size),
            Widget::Focus => cards::focus(
                &Default::default(),
                &cfg,
                0,
                "",
                None::<fn(cards::Action) -> Message>,
                size,
            ),
            Widget::Calendar => self.samples.calendar_view().map(|_| Message::Preview),
            Widget::Glance => self.samples.overview_view().map(|_| Message::Preview),
            Widget::Notes => {
                static SAMPLE: std::sync::OnceLock<crate::tools::notes::Note> =
                    std::sync::OnceLock::new();
                let note = SAMPLE.get_or_init(|| {
                    let mut n = crate::tools::notes::Note::default();
                    n.text = "Plan the next studio session".into();
                    n
                });
                cards::notes(
                    cards::NotesView {
                        note: Ok(note),
                        editing: None,
                        paused: false,
                        problem: None,
                        discarded: false,
                        page: 0,
                    },
                    &cfg,
                    None,
                    size,
                )
            }
            Widget::Messages => {
                cards::messages::<Message>(&crate::messages::sample(), &cfg, None, size)
            }
            Widget::Tiles => {
                static SAMPLE: std::sync::OnceLock<(Vec<crate::tiles::Tile>, crate::tiles::State)> =
                    std::sync::OnceLock::new();
                let (tiles, state) = SAMPLE.get_or_init(crate::tiles::sample);
                cards::tiles(state, tiles, &cfg, size, None)
            }
        };
        layers.push(
            container(container(card).width(cw))
                .center_x(w)
                .center_y(h)
                .into(),
        );
        container(Stack::with_children(layers).width(w).height(h).clip(true))
            .id("glass-live-preview")
            .into()
    }
}
