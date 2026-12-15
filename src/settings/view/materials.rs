//! Compare finishes on the same light and dark band, then see them on this desktop.
use super::desktop::paint::{Bars, Paint};
use super::*;
use crate::desktop::panels::PanelKind;
use crate::materials::{Finish, Kind, Target};

/// Widgets may become nearly bare glass; the dock and panel stop where
/// the installed panel does.
fn see_through_limit(target: Target, family: Option<crate::desktop_theme::Family>) -> u8 {
    use dock_islands_core::material::{BAR_MIN_OPACITY, MIN_OPACITY};
    100 - match target {
        Target::Dock | Target::Panel => family.map_or(BAR_MIN_OPACITY, |family| {
            family.spec().bar.glass_floor.max(BAR_MIN_OPACITY)
        }),
        Target::Shared | Target::Widgets => MIN_OPACITY,
    }
}

impl Settings {
    pub(in crate::settings) fn finish_summary(&self, finish: Option<Finish>) -> String {
        let mut config = self.config.clone();
        config.materials.shared = finish;
        config.materials.widgets = None;
        let name = finish.map(|value| value.kind.title()).unwrap_or_else(|| {
            config
                .appearance
                .family
                .map_or("Style default", |family| family.title())
        });
        let _base = crate::widget_style::for_glass_preview(None);
        let opacity = (100. * config.palette().background.a).round() as u8;
        format!("{name}, {}% see-through", 100 - opacity)
    }

    /// An individual pane takes precedence over a named link. A disabled
    /// shared lens keeps its assignments for later but does not draw them.
    pub(super) fn finish_owner(&self, widget: Widget) -> Option<String> {
        let prefs = &self.config.rain;
        if let Some(local) = prefs.finishes.individual(widget) {
            return Some(format!("{} · This widget only", local.mode.title()));
        }
        if prefs.enabled && prefs.effect == crate::rain::Effect::Lens {
            return prefs
                .finishes
                .linked(widget)
                .map(|f| format!("Linked to {}", f.name));
        }
        None
    }

    pub(super) fn inherited_finish(&self, widget: Widget) -> String {
        self.finish_owner(widget).unwrap_or_else(|| {
            let rain = &self.config.rain;
            if rain.enabled && rain.effect == crate::rain::Effect::Lens {
                format!(
                    "Follows shared glass · {}",
                    rain.glass.map_or("Classic", |g| g.mode.title())
                )
            } else if let Some(finish) = self.config.materials.widgets() {
                let scope = if self.config.materials.widgets.is_some() {
                    "widget"
                } else {
                    "shared"
                };
                format!("Follows {scope} material · {}", finish.kind.title())
            } else {
                "Follows the theme".to_owned()
            }
        })
    }

    fn glass_reach(&self) -> String {
        let mut separate = Vec::new();
        let mut shared = Vec::new();
        for w in Widget::ALL
            .into_iter()
            .filter(|w| self.config.widget_visible(*w))
        {
            if self.finish_owner(w).is_some() {
                separate.push(w.title());
            } else {
                shared.push(w.title());
            }
        }
        match (shared.is_empty(), separate.is_empty()) {
            (true, true) => "New widgets follow the shared finish.".to_owned(),
            (false, true) => "All visible widgets follow the shared finish.".to_owned(),
            (true, false) => "All visible widgets use their own or a linked finish.".to_owned(),
            _ => format!(
                "Shared by {}. Separate finishes on {}.",
                shared.join(", "),
                separate.join(", ")
            ),
        }
    }

    pub(super) fn appearance_page(&self) -> Element<'_, Message> {
        let target = self.material_target;
        let selected = self
            .material_draft
            .or(self.config.materials.effective(target));
        let accent = self.settings_accent();
        let installed = self.desktop.islands.installation.installed();
        // Compare like with like. A shared lens or a local finish can
        // override opacity on the desktop, never on the base swatches.
        let _base = crate::widget_style::for_glass_preview(None);
        let own = self.material_draft.or(self.config.materials.get(target));
        let mut preview = self.config.clone();
        preview.materials.set(target, own);
        let sample = self.material_sample(&preview, target, installed);
        let mut tiles = vec![];
        let mut actual = None;
        let mut adjusted = false;
        for choice in std::iter::once(None).chain(Kind::ALL.into_iter().map(Some)) {
            let chosen = choice == own.map(|finish| finish.kind);
            let candidate = choice.map(|kind| {
                selected
                    .filter(|f| f.kind == kind)
                    .unwrap_or_else(|| Finish::new(kind))
            });
            let title = choice
                .map(Kind::title)
                .unwrap_or(if target == Target::Shared {
                    "Style default"
                } else {
                    "Use shared"
                });
            preview.materials.set(target, candidate);
            let (plate, amount) = self.material_specimen(&mut preview, target, installed);
            adjusted |= amount.base != amount.visible;
            if chosen {
                actual = Some(amount.visible);
            }
            tiles.push(material_tile(
                plate,
                title,
                amount,
                chosen,
                format!("material-{}", choice.map_or("none", Kind::key)),
                Message::MaterialChoose(choice),
                accent,
            ));
        }
        // Fit the comparison in one row in the smallest Settings window.
        // Keep room for the longest label and the selected check mark.
        let per_row = match self.content_width() as u32 {
            660.. => 5,
            414.. => 3,
            270.. => 2,
            _ => 1,
        };
        // A flat grid keeps button state and focus when the window crosses
        // from three columns to five.
        let chooser = cosmic::iced::widget::Grid::with_children(tiles)
            .columns(per_row)
            .height(Length::Shrink)
            .spacing(8);
        let scopes = segmented(
            Target::ALL
                .into_iter()
                .filter(|t| {
                    installed
                        || self.config.materials.get(*t).is_some()
                        || *t == target
                        || matches!(t, Target::Shared | Target::Widgets)
                })
                .map(|t| {
                    (
                        match t {
                            Target::Shared if installed => "Widgets, dock and panel",
                            Target::Shared => "Shared",
                            Target::Widgets => "Widgets only",
                            Target::Dock => "Dock only",
                            Target::Panel => "Panel only",
                        }
                        .to_owned(),
                        target == t,
                        Some(Message::MaterialTarget(t)),
                    )
                })
                .collect(),
            self.settings_accent(),
        );
        let state = if target == Target::Shared {
            let materials = self.config.materials;
            let independent = [
                (materials.widgets, "Widgets"),
                (materials.dock, "Dock"),
                (materials.panel, "Panel"),
            ]
            .into_iter()
            .filter_map(|(finish, name)| finish.map(|_| name))
            .collect::<Vec<_>>();
            if independent.is_empty() {
                "Shared base material".to_owned()
            } else {
                format!("Separate choices · {}", independent.join(", "))
            }
        } else if matches!(target, Target::Dock | Target::Panel) {
            if own.is_some() {
                "Independent material"
            } else {
                "Follows shared"
            }
            .to_owned()
        } else if own.is_some() {
            format!("Independent · {}", self.finish_summary(selected))
        } else {
            format!("Follows shared · {}", self.finish_summary(selected))
        };
        // Without the panel add-on, glass reaches the widgets only, so a
        // choice of where to use it would offer nothing real.
        let scoped = installed
            || target != Target::Shared
            || self.config.materials.dock.is_some()
            || self.config.materials.panel.is_some()
            || self.config.materials.widgets.is_some();
        let mut rows = Vec::new();
        if scoped {
            rows.push(
                container(group(None, vec![group_row_state("Use on", state, scopes)]))
                    .id("material-scope")
                    .width(Length::Fill)
                    .into(),
            );
            rows.push(sample);
        } else {
            rows.push(
                container(sample)
                    .id("material-scope")
                    .width(Length::Fill)
                    .into(),
            );
        }
        let bar_only = matches!(target, Target::Dock | Target::Panel);
        let available = !bar_only || installed;
        if available {
            rows.push(chooser.into());
        }
        if !bar_only && installed {
            rows.push(group(None, vec![self.material_glass_link()]));
        }
        if let Some(finish) = selected.filter(|_| available) {
            let limit = see_through_limit(target, self.config.appearance.family);
            let through = (100 - finish.opacity()).min(limit);
            let mut controls = vec![
                if limit == 0 {
                    detail_state(
                        "Solid bar material",
                        "Change the bar’s own transparency under Other surfaces.",
                    )
                } else {
                    self.material_slider(
                        "See-through",
                        match (target, actual) {
                            (_, Some(visible)) if through == visible => format!("{through}%"),
                            (Target::Dock | Target::Panel, Some(visible)) => {
                                format!("{through}% · {visible}% with bar opacity")
                            }
                            (_, Some(100)) => format!("{through}% · No card background"),
                            (_, Some(visible)) => {
                                format!("{through}% · {visible}% for text contrast")
                            }
                            _ => format!("{through}%"),
                        },
                        0..=limit,
                        through,
                        true,
                    )
                },
                self.material_slider(
                    "Color tint",
                    format!("{}%", finish.tint),
                    0..=100,
                    finish.tint,
                    false,
                ),
            ];
            if finish.kind == Kind::Liquid && !bar_only {
                controls.push(
                    container(split(
                        detail("Liquid motion", "Liquid glass moves gently"),
                        toggler(self.config.material_motion)
                            .on_toggle(Message::MaterialMotion)
                            .into(),
                    ))
                    .id("material-motion")
                    .width(Length::Fill)
                    .into(),
                );
            }
            if self.config.materials.get(target).is_some() {
                let shared = target == Target::Shared;
                controls.push(group_row_state(
                    if shared {
                        "Return to the style default"
                    } else {
                        "Follow the shared material"
                    },
                    "",
                    container(
                        button::text(if shared { "Reset" } else { "Use shared" })
                            .on_press(Message::MaterialChoose(None)),
                    )
                    .id("material-reset")
                    .into(),
                ));
            }
            rows.push(group(Some("Fine-tune"), controls));
        }
        if (bar_only || (target == Target::Shared && installed))
            && let Some(status) = self.desktop.islands.availability_message()
        {
            rows.push(desktop::banner(
                status,
                desktop::WARN,
                vec![
                    button::text("Islands panel setup")
                        .id("material-panel-setup".into())
                        .on_press(Message::SearchResult(
                            crate::settings::navigation::ISLANDS_PANEL,
                        ))
                        .into(),
                    button::text("Check again")
                        .on_press(Message::DesktopEditor(
                            crate::settings::desktop::Message::Islands(
                                crate::settings::desktop::islands::Edit::Check,
                            ),
                        ))
                        .into(),
                ],
            ));
        }
        if matches!(target, Target::Shared | Target::Widgets) {
            rows.push(group(
                None,
                vec![field(
                    Some("Easier to read".into()),
                    Some(self.config.appearance.contrast_assist),
                    detail_state(
                        "Easier to read",
                        "Strengthens the background behind widget text.",
                    ),
                    container(
                        self.search_target(
                            "contrast-assist",
                            container(
                                toggler(self.config.appearance.contrast_assist)
                                    .on_toggle(Message::ContrastAssist),
                            )
                            .id("material-readability")
                            .into(),
                        ),
                    )
                    .width(52)
                    .into(),
                )],
            ));
        }
        // Keep older style controls and their search targets available.
        let mut advanced = vec![self.widget_corners()];
        if self.config.materials.effective(Target::Widgets).is_none() {
            advanced.push(self.legacy_widget_style());
        }
        rows.push(self.page_settings_advanced(Page::Appearance, advanced));
        // Native opacity remains a separate control on each bar.
        let elsewhere = |place: &'static str, id: &'static str, hit| {
            self.link_row_state(place, "", Message::SearchResult(hit), id.to_owned())
        };
        rows.push(group(
            Some("Other surfaces"),
            vec![
                elsewhere(
                    "Dock › See-through",
                    "material-open-dock",
                    crate::settings::navigation::DOCK_SEE_THROUGH,
                ),
                elsewhere(
                    "Panel › See-through",
                    "material-open-panel",
                    crate::settings::navigation::PANEL_SEE_THROUGH,
                ),
                elsewhere(
                    "Windows › Frosted surfaces and blur",
                    "material-open-windows",
                    crate::settings::navigation::WINDOW_BLUR,
                ),
            ],
        ));
        let controls = column::with_children(rows).spacing(12).into();
        column::with_children(vec![
            heading(
                "Materials",
                // Without the panel add-on, glass reaches the widgets only.
                if bar_only {
                    "Adjust the material on this bar. Its own transparency also affects the result."
                } else if installed && adjusted {
                    "Islands follow their bar. The widget preview includes extra opacity for text contrast."
                } else if adjusted {
                    "Compare base finishes. The preview includes extra opacity for text contrast."
                } else if installed {
                    "Choose a base for widgets, dock and panel. Islands follow their bar."
                } else {
                    "Choose a base for your widgets. Add blur and refraction with Widget glass."
                },
            ),
            controls,
        ])
        .spacing(16)
        .width(Length::Fill)
        .into()
    }
    /// Widget cards' corners alone, in the steps Appearance's Corners uses.
    /// A size set some other way is kept and shown as Custom.
    fn widget_corners(&self) -> Element<'_, Message> {
        use crate::settings::corners::Step;
        let radius = self.config.appearance.corner_radius;
        let mut steps: Vec<(String, bool, Option<Message>)> = Step::ALL
            .into_iter()
            .map(|step| {
                (
                    step.title().to_string(),
                    radius == step.widget(),
                    Some(Message::WidgetCorners(step.widget())),
                )
            })
            .collect();
        if !Step::ALL.iter().any(|step| step.widget() == radius) {
            steps.push((format!("Custom · {radius} px"), true, None));
        }
        container(group_row(
            "Widget corners",
            "",
            row::with_children(vec![segmented(steps, self.settings_accent())])
                .wrap()
                .into(),
        ))
        .id(cosmic::widget::Id::new("widget-corners"))
        .width(Length::Fill)
        .into()
    }
    pub(super) fn material_slider(
        &self,
        title: &'static str,
        value: String,
        range: std::ops::RangeInclusive<u8>,
        current: u8,
        opacity: bool,
    ) -> Element<'_, Message> {
        column::with_children(vec![
            split(
                label(title, 12., FG),
                label(value, 11., self.settings_accent()),
            ),
            container(
                slider(range, current, move |v| {
                    Message::MaterialValue(opacity, if opacity { 100 - v } else { v })
                })
                .on_release(Message::MaterialSave)
                .width(Length::Fill)
                .apply(|v| completed_slider(v.into(), Message::MaterialSave)),
            )
            .id(cosmic::widget::Id::new(if opacity {
                "material-transparency"
            } else {
                "material-tint"
            }))
            .into(),
        ])
        .spacing(5)
        .into()
    }
    fn material_glass_link(&self) -> Element<'_, Message> {
        let glass = self.config.rain.active_glass();
        let state = match glass {
            Some(g) => format!(
                "{} sets widget opacity. {}",
                g.mode.title(),
                self.glass_reach()
            ),
            None => format!("Blur, tint and refraction. {}", self.glass_reach()),
        };
        self.link_row_state(
            "Widget glass",
            state,
            Message::Rain(crate::settings::rain::Edit::OpenGlass),
            "material-glass-editor".into(),
        )
    }

    fn material_sample(
        &self,
        config: &Config,
        target: Target,
        installed: bool,
    ) -> Element<'_, Message> {
        let mut parts = vec![];
        let widgets = matches!(target, Target::Shared | Target::Widgets);
        let bars = if installed && target != Target::Widgets {
            PanelKind::ALL
                .into_iter()
                .filter(|kind| {
                    target == Target::Shared
                        || matches!(
                            (target, kind),
                            (Target::Dock, PanelKind::Dock) | (Target::Panel, PanelKind::Panel)
                        )
                })
                .filter_map(|kind| self.desktop.draft(kind).cloned())
                .collect()
        } else {
            Vec::new()
        };
        const HEIGHT: f32 = 162.;
        if widgets {
            let width = ((self.content_width() - 12.) * 0.5 - 28.).clamp(192., 320.);
            let card = profiles::card(self.appearance_preview, [width, HEIGHT - 24.], config, 0.78);
            parts.push(
                container(self.preview_stage_padded(card, 12))
                    .id("material-widget-preview")
                    .width(Length::Fill)
                    .into(),
            );
        }
        if !bars.is_empty() {
            let height = if !widgets && bars.len() == 1 {
                self.single_bar_sample_height(&bars[0])
            } else {
                HEIGHT
            };
            parts.push(
                container(self.bars_sample(
                    bars,
                    Bars::current(config, installed, self.desktop.bar_colors),
                    self.profiles.home_image().cloned(),
                    height,
                ))
                .id("material-bars-preview")
                .width(Length::Fill)
                .into(),
            );
        } else if widgets {
            let choices = [Widget::Weather, Widget::Clock, Widget::Devbox]
                .into_iter()
                .map(|w| {
                    let name = if w == Widget::Devbox {
                        "System"
                    } else {
                        w.title()
                    };
                    (
                        name.to_owned(),
                        w == self.appearance_preview,
                        Some(Message::AppearancePreview(w)),
                    )
                })
                .collect();
            let mut controls = vec![
                value_text(
                    self.finish_summary(config.materials.effective(target)),
                    BODY,
                    FG,
                ),
                segmented(choices, self.settings_accent()),
            ];
            if !installed {
                controls.push(group(None, vec![self.material_glass_link()]));
            }
            parts.push(
                column::with_children(controls)
                    .spacing(9)
                    .width(Length::Fill)
                    .into(),
            );
        } else {
            return label("Bar preview unavailable", BODY, MUTED);
        }
        if self.content_width() < 594. {
            column::with_children(parts)
                .spacing(10)
                .width(Length::Fill)
                .into()
        } else {
            row::with_children(parts)
                .align_y(Alignment::Center)
                .spacing(12)
                .width(Length::Fill)
                .into()
        }
    }

    /// A controlled band of light makes even two dark surfaces comparable.
    /// Text stays underneath, clear of very light and transparent finishes.
    fn material_specimen(
        &self,
        config: &mut Config,
        target: Target,
        installed: bool,
    ) -> (Element<'static, Message>, Transparency) {
        let bar = matches!(target, Target::Dock | Target::Panel);
        let mut paint = if bar {
            let kind = if target == Target::Dock {
                PanelKind::Dock
            } else {
                PanelKind::Panel
            };
            let bars = Bars::current(config, installed, self.desktop.bar_colors);
            self.desktop.draft(kind).map_or_else(
                || bars.surface(kind, config.palette().background, 1.),
                |draft| bars.draft(draft),
            )
        } else {
            // The shared choice remains visible even if widgets have an override.
            if target == Target::Shared {
                config.materials.widgets = None;
            }
            Paint {
                activity: config.activity_island.style,
                color: config.palette().background,
                finish: config.materials.widgets(),
            }
        };
        // The text-free swatch can show the material before the style's
        // readability adjustment. The main preview keeps the real result.
        let visible = 100 - (paint.color.a.clamp(0., 1.) * 100.).round() as u8;
        let base = if !bar
            && visible != 100
            && let Some(finish) = paint.finish
        {
            paint.color.a = f32::from(finish.opacity()) / 100.;
            100 - finish.opacity()
        } else {
            visible
        };
        let plate: Element<'static, Message> = container(cosmic::iced::widget::space())
            .width(Length::Fill)
            .height(51.)
            .class(cosmic::theme::Container::custom(move |_| {
                cosmic::iced::widget::container::Style {
                    background: Some(paint.background(1.)),
                    border: Border {
                        color: Color::from_rgba(1., 1., 1., 0.16),
                        width: 1.,
                        radius: 12.into(),
                    },
                    shadow: cosmic::iced::Shadow {
                        color: Color::from_rgba(0., 0., 0., 0.22),
                        offset: cosmic::iced::Vector::new(0., 2.),
                        blur_radius: 7.,
                    },
                    ..Default::default()
                }
            }))
            .into();
        let accent = config.palette().accent;
        let band = container(cosmic::iced::widget::space())
            .width(Length::Fill)
            .height(75.)
            .class(cosmic::theme::Container::custom(move |_| {
                let ink = Color::from_rgb8(22, 24, 40);
                let mix = |a, b, fraction| crate::widget_style::tint(b, a, fraction);
                let violet = Color::from_rgb8(117, 91, 193);
                let sea = mix(Color::from_rgb8(64, 194, 214), accent, 0.56);
                let gradient = cosmic::iced::gradient::Linear::new(0.94)
                    .add_stop(0., mix(ink, violet, 0.62))
                    .add_stop(0.22, mix(ink, sea, 0.57))
                    .add_stop(0.40, sea)
                    .add_stop(0.46, mix(sea, Color::WHITE, 0.50))
                    .add_stop(0.57, mix(ink, sea, 0.24))
                    .add_stop(0.71, ink)
                    .add_stop(0.91, mix(violet, accent, 0.12))
                    .add_stop(1., mix(violet, Color::WHITE, 0.42));
                cosmic::iced::widget::container::Style {
                    background: Some(Background::Gradient(gradient.into())),
                    border: Border {
                        radius: 9.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            }));
        let stage = cosmic::iced::widget::Stack::new()
            .push(band)
            .push(container(plate).padding(12).width(Length::Fill))
            .width(Length::Fill)
            .height(75.)
            .clip(true);
        (stage.into(), Transparency { base, visible })
    }
}

struct Transparency {
    base: u8,
    visible: u8,
}

fn material_tile<'a>(
    specimen: Element<'a, Message>,
    title: &'static str,
    amount: Transparency,
    chosen: bool,
    id: String,
    message: Message,
    accent: Color,
) -> Element<'a, Message> {
    container(
        button::custom(
            column::with_children(vec![
                specimen,
                container(
                    column::with_children(vec![
                        row::with_children(vec![
                            label(title, 14., FG),
                            cosmic::widget::space().width(Length::Fill).into(),
                            label(if chosen { "✓" } else { "" }, 14., accent),
                        ])
                        .align_y(Alignment::Center)
                        .into(),
                        label(
                            if amount.visible == amount.base {
                                format!("{}% see-through", amount.visible)
                            } else {
                                format!("{}% base · {}% here", amount.base, amount.visible)
                            },
                            12.,
                            MUTED,
                        ),
                    ])
                    .spacing(2),
                )
                .padding([2, 3])
                .into(),
            ])
            .spacing(5),
        )
        .name(if amount.visible == amount.base {
            format!("{title}, {}% see-through", amount.visible)
        } else {
            format!(
                "{title}, {}% see-through, adjusted to {}% for text contrast",
                amount.base, amount.visible
            )
        })
        .class(profiles::tile_style(chosen, accent))
        .selected(chosen)
        .padding(7)
        .width(Length::Fill)
        .on_press(message),
    )
    .id(cosmic::widget::Id::new(id))
    .width(Length::Fill)
    .into()
}
