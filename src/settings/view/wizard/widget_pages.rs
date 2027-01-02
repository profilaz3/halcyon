use super::*;
use crate::drawer::Widget;
use cosmic::iced::widget::{pin, stack};
use cosmic::widget::{dropdown, responsive};

use crate::settings::view::library::description;
use crate::settings::wizard::widgets::Set;

/// What most people decide. Every other widget waits behind one row.
const DAILY: [Widget; 3] = [Widget::Clock, Widget::Weather, Widget::Calendar];
const FREQUENT: [Widget; 4] = [
    Widget::Devbox,
    Widget::Music,
    Widget::Notes,
    Widget::QuickLaunch,
];

/// The standard text button uses its visible label for accessibility, even
/// with a name override. Keep the action's object in the spoken name.
fn widget_action<'a>(label: &'static str, name: &'static str) -> button::Button<'a, Message> {
    button::custom(text::body(label).size(14.))
        .name(name)
        .class(cosmic::theme::Button::Text)
        .padding([7, 12])
}

/// The surface of a widget tile, and of the row that opens more of them.
fn tile_style(on: bool) -> cosmic::theme::Button {
    tactile_button(move |theme, focused| {
        let component = &theme.current_container().component;
        let accent: Color = theme.cosmic().accent.base.into();
        cosmic::widget::button::Style {
            background: Some(if on {
                surfaces::selected(theme)
            } else {
                Background::Color(component.base.into())
            }),
            border_color: if on { accent } else { component.divider.into() },
            border_width: if on || theme.theme_type.is_high_contrast() {
                1.
            } else {
                0.
            },
            border_radius: theme.cosmic().corner_radii.radius_s.into(),
            outline_width: if focused { 2. } else { 0. },
            outline_color: accent,
            ..Default::default()
        }
    })
}

/// One hit target per widget. The same tile works for a blank desktop,
/// a matched theme and a personalized arrangement.
fn widget_tile<'a>(wizard: &Wizard, widget: Widget, daily: bool) -> Element<'a, Message> {
    let on = wizard.widgets.selected(widget);
    let icon = icon::from_name(widget.icon())
        .size(if daily { 20 } else { 17 })
        .icon();
    let title = words(widget.title(), 13., INK);
    let body: Element<'a, Message> = if daily {
        let mark = container(choices::picked(on))
            .width(Length::Fill)
            .align_x(Alignment::End);
        let symbol = container(icon).center_x(Length::Fill);
        column::with_children(vec![
            stack(vec![symbol.into(), mark.into()])
                .width(Length::Fill)
                .into(),
            title,
        ])
        .spacing(4)
        .align_x(Alignment::Center)
        .into()
    } else {
        row::with_children(vec![
            icon.into(),
            container(title).width(Length::Fill).into(),
            choices::picked(on),
        ])
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    };
    button::custom(body)
        .width(Length::Fill)
        .padding([10, 9])
        .class(tile_style(on))
        .id(format!("wizard-widget-{}", widget.key()).into())
        .name(format!(
            "{} {}",
            if on { "Remove" } else { "Add" },
            widget.title()
        ))
        .description(description(widget))
        .selected(on)
        .on_press(go(Step::Widget(widget)))
        .into()
}

fn widget_group<'a>(
    wizard: &Wizard,
    label: Option<&'static str>,
    widgets: &[Widget],
) -> Element<'a, Message> {
    let mut rows: Vec<_> = label.map(|label| heading(label, 14.)).into_iter().collect();
    for pair in widgets.chunks(2) {
        let mut tiles: Vec<_> = pair
            .iter()
            .map(|&w| widget_tile(wizard, w, false))
            .collect();
        if tiles.len() == 1 {
            tiles.push(cosmic::widget::space().width(Length::Fill).into());
        }
        rows.push(row::with_children(tiles).spacing(8).into());
    }
    column::with_children(rows).spacing(8).into()
}

impl Settings {
    fn wizard_widget_sets<'a>(&self, wizard: &Wizard) -> Element<'a, Message> {
        let mut buttons = vec![words("Widget sets", 13., SOFT)];
        for set in Set::ALL {
            let selected = wizard.widgets.matches_set(set);
            let title = set.title();
            let description = if set == Set::Today {
                "Clock, weather and calendar in one card".into()
            } else {
                set.widgets().map(Widget::title).join(" · ")
            };
            let action = button::custom(words(title, 13., INK))
                .id(format!("wizard-set-{}", title.to_ascii_lowercase()).into())
                .name(format!("Use the {title} widget set"))
                .description(description.clone())
                .selected(selected)
                .class(if selected {
                    nav_style(true, self.settings_accent())
                } else {
                    cosmic::theme::Button::Standard
                })
                .padding([6, 10])
                .on_press(go(Step::WidgetSet(set)));
            buttons.push(tip::tip(action, &description));
        }
        row::with_children(buttons)
            .align_y(Alignment::Center)
            .spacing(8)
            .wrap()
            .into()
    }

    /// The row that opens everything most people never need here. Closed, it
    /// still names the chosen widgets it hides.
    fn wizard_more_row<'a>(&self, wizard: &Wizard) -> Element<'a, Message> {
        let open = wizard.more_widgets;
        let hidden: Vec<_> = wizard
            .widgets
            .active()
            .into_iter()
            .filter(|w| *w != Widget::Glance && !DAILY.contains(w) && !FREQUENT.contains(w))
            .map(Widget::title)
            .collect();
        let status = if open || hidden.is_empty() {
            "Every other widget, sets and order".to_owned()
        } else if hidden.len() <= 3 {
            format!("Also chosen: {}", hidden.join(", "))
        } else {
            format!("Also chosen: {} widgets", hidden.len())
        };
        button::custom(
            row::with_children(vec![
                detail_state("More widgets", status),
                // Opens in place, so it uses the fold-away arrows.
                icon::from_name(if open {
                    "go-up-symbolic"
                } else {
                    "go-down-symbolic"
                })
                .size(14)
                .icon()
                .into(),
            ])
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .id("wizard-more-widgets".into())
        .name("More widgets")
        .class(tile_style(false))
        .padding([8, 12])
        .width(Length::Fill)
        .on_press(go(Step::MoreWidgets(!open)))
        .into()
    }

    /// Personalize the forecast without leaving a matched theme layout.
    fn wizard_city_fields<'a>(&'a self, wizard: &'a Wizard) -> Vec<Element<'a, Message>> {
        let chosen = wizard.city.as_ref().or(self.config.location.as_ref());
        if let Some(city) = chosen
            && !self.city_editing
        {
            return vec![group_row(
                "Weather city",
                city.name.clone(),
                button::text("Change city")
                    .id("wizard-edit-city".into())
                    .on_press(Message::EditCity(true))
                    .into(),
            )];
        }
        let mut fields = vec![
            row::with_children(vec![
                words("Weather city", 13., INK),
                text_input("City name (optional)", &self.city_search.query)
                    .id(cosmic::widget::Id::new("wizard-city"))
                    .width(Length::Fill)
                    .on_input(Message::CityInput)
                    .on_submit(|_| Message::SearchCity)
                    .into(),
            ])
            .spacing(10)
            .align_y(Alignment::Center)
            .into(),
        ];
        fields.extend(self.wizard_city_results());
        if let Some(city) = chosen {
            fields.push(group_row(
                "Current choice",
                city.name.clone(),
                widget_action("Cancel", "Cancel city change")
                    .id("wizard-cancel-city".into())
                    .on_press(Message::EditCity(false))
                    .into(),
            ));
        }
        fields
    }

    pub(super) fn wizard_widgets<'a>(
        &'a self,
        wizard: &'a Wizard,
        arrange: bool,
        plan: Plan,
    ) -> Element<'a, Message> {
        let compact = self.wizard_inner_width() < 900.;
        // Order is one of the things behind the row, so both show its tabs.
        let more = arrange || wizard.more_widgets;
        let mut header = vec![
            container(if more {
                self.wizard_widget_tabs(wizard.step)
            } else {
                words("Select a widget to add or remove it.", 13., SOFT)
            })
            .width(Length::Fill)
            .into(),
            widget_action("Undo", "Undo widget change")
                .id("wizard-widget-undo".into())
                .on_press_maybe(
                    wizard
                        .widgets
                        .can_undo()
                        .then_some(go(Step::UndoWidgetChange)),
                )
                .into(),
        ];
        if more {
            header.push(
                widget_action("Clear", "Clear all widgets")
                    .id("wizard-widget-clear".into())
                    .on_press_maybe(
                        (!plan.visible.is_empty() || !plan.elsewhere.is_empty())
                            .then_some(go(Step::ClearWidgets)),
                    )
                    .into(),
            );
        }
        let mut controls = vec![
            row::with_children(header)
                .align_y(Alignment::Center)
                .spacing(4)
                .into(),
        ];
        if arrange {
            let mut list = Vec::new();
            for (index, widget) in plan.visible.iter().copied().enumerate() {
                let key = widget.key();
                let selected = wizard.widgets.focused.as_deref() == Some(key);
                // An arrow that can't move the row is dimmed, not hidden.
                let arrow = |name: &'static str, id: String, tip: &'static str, message: Option<Message>| -> Element<'a, Message> {
                    match message {
                        Some(message) => button::icon(icon::from_name(name).size(16))
                            .id(cosmic::widget::Id::new(id))
                            .name(format!("{tip} · {}", widget.title()))
                            .tooltip(tip)
                            .on_press(message)
                            .into(),
                        None => container(
                            icon::from_name(name).size(16).icon().class(cosmic::theme::Svg::custom(|_| {
                                cosmic::iced::widget::svg::Style {
                                    color: Some(Color::from_rgb(0.36, 0.36, 0.38)),
                                }
                            })),
                        )
                        .id(cosmic::widget::Id::new(id))
                        .padding(8)
                        .into(),
                    }
                };
                let up = arrow(
                    "go-up-symbolic",
                    format!("wizard-up-{key}"),
                    "Move up",
                    (index > 0).then(|| go(Step::MoveWidget(key.into(), -1))),
                );
                let down = arrow(
                    "go-down-symbolic",
                    format!("wizard-down-{key}"),
                    "Move down",
                    (index + 1 < plan.visible.len()).then(|| go(Step::MoveWidget(key.into(), 1))),
                );
                let grip = mouse_area(
                    container(icon::from_name("grip-lines-symbolic").size(16).icon().class(
                        cosmic::theme::Svg::custom(|_| cosmic::iced::widget::svg::Style {
                            color: Some(Color::from_rgb(0.5, 0.5, 0.54)),
                        }),
                    ))
                        .id(cosmic::widget::Id::new(format!("wizard-grip-{key}")))
                        .padding([8, 2]),
                )
                .on_press(go(Step::DragWidget(key.into())))
                .interaction(cosmic::iced::mouse::Interaction::Grab);
                let select = button::custom(
                    row::with_children(vec![
                        fill_box(
                            container(words(
                                (index + 1).to_string(),
                                11.,
                                Color::from_rgb(0.04, 0.05, 0.1),
                            ))
                            .center_x(20.)
                            .center_y(18.)
                            .into(),
                            PRIMARY,
                            Color::TRANSPARENT,
                            9.,
                        )
                        .width(20.)
                        .height(18.)
                        .into(),
                        icon::from_name(widget.icon()).size(16).into(),
                        detail(widget.title(), description(widget)),
                    ])
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .name(format!("{}. {}", index + 1, widget.title()))
                .id(cosmic::widget::Id::new(format!("wizard-order-{key}")))
                .class(nav_style(false, self.settings_accent())) // native focus and keyboard activation
                .padding([2, 4])
                .width(Length::Fill)
                .on_press(go(Step::SelectWidget(key.into())));
                let content =
                    row::with_children(vec![grip.into(), select.into(), up, down])
                        .spacing(4)
                        .align_y(Alignment::Center);
                let lit = selected || wizard.widgets.over.as_deref() == Some(key);
                let row = container(content)
                    .class(cosmic::theme::Container::custom(move |theme| {
                        cosmic::iced::widget::container::Style {
                            background: lit.then(|| {
                                let accent: Color = theme.cosmic().accent.base.into();
                                Background::Color(Color { a: 0.14, ..accent })
                            }),
                            border: Border {
                                radius: 8.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }
                    }))
                    .padding([0, 2])
                    .width(Length::Fill);
                list.push(
                    mouse_area(row)
                        .on_enter(go(Step::OverWidget(key.into())))
                        .on_exit(go(Step::LeaveWidget(key.into())))
                        .into(),
                );
            }
            if list.is_empty() {
                list.push(words(
                    if plan.elsewhere.is_empty() {
                        "No widgets selected. You can add them later in Widgets."
                    } else {
                        "Your selected widgets are on other displays."
                    },
                    14.,
                    SOFT,
                ));
            }
            controls.push(
                container(group(None, list))
                    .id(cosmic::widget::Id::new("wizard-widget-list"))
                    .into(),
            );
            if !plan.visible.is_empty() {
                controls.push(
                    row::with_children(vec![
                        container(words("Numbers match the preview.", 12., SOFT))
                            .width(Length::Fill)
                            .into(),
                        button::text("Reset order")
                            .id("wizard-reset-order".into())
                            .on_press_maybe(
                                (!wizard.widgets.signature).then_some(go(Step::SetupWidgetOrder)),
                            )
                            .into(),
                    ])
                    .align_y(Alignment::Center)
                    .into(),
                );
            }
        } else {
            use Widget::*;
            controls.push(
                row::with_children(DAILY.into_iter().map(|w| widget_tile(wizard, w, true)))
                    .spacing(8)
                    .into(),
            );
            controls.push(widget_group(wizard, None, &FREQUENT));
            controls.push(self.wizard_more_row(wizard));
            if wizard.more_widgets {
                controls.push(
                    row::with_children(vec![
                        container(words("Clock, weather and calendar in one card", 13., INK))
                            .width(Length::Fill)
                            .into(),
                        container(
                            toggler(wizard.widgets.grouped())
                                .name("Combine clock, weather and calendar")
                                .on_toggle(|on| go(Step::GroupWidgets(on))),
                        )
                        .id("wizard-widget-group")
                        .into(),
                    ])
                    .align_y(Alignment::Center)
                    .spacing(8)
                    .into(),
                );
                controls.extend([
                    self.wizard_widget_sets(wizard),
                    widget_group(
                        wizard,
                        Some("Productivity"),
                        &[
                            Focus, Countdown, Habits, Clipboard, Folder, Messages, Scratchpad,
                            Briefing,
                        ],
                    ),
                    widget_group(wizard, Some("System"), &[Devices, Storage, Mixer, Network]),
                    widget_group(
                        wizard,
                        Some("Projects and data"),
                        &[Github, Projects, Tiles, Markets],
                    ),
                ]);
            }
        }

        let count = plan.visible.len() + plan.elsewhere.len();
        let selection = match count {
            0 => "No widgets".to_owned(),
            1 => "1 widget".to_owned(),
            _ => format!("{count} widgets"),
        };
        let preset = wizard
            .look
            .and_then(|id| self.profiles.presets().iter().find(|p| p.id == id));
        let name = preset.map_or("My desktop", |p| p.profile.name.as_str());
        let height = self.wizard_preview_height(plan.snapshot.screen);
        let mut caption = vec![
            container(words(format!("{name} · {selection}"), 13., SOFT))
                .padding([3, 0])
                .id("wizard-widget-count")
                .into(),
        ];
        if wizard.widgets.customized && !wizard.widgets.signature {
            caption.push(tip::tip(
                widget_action("Reset", "Reset to starting widgets")
                    .id("wizard-restore-widgets".into())
                    .padding([3, 8])
                    .on_press(go(Step::UseSetupWidgets)),
                "Restore starting widgets",
            ));
        }
        let mut preview = vec![
            container(
                row::with_children(caption)
                    .align_y(Alignment::Center)
                    .spacing(6),
            )
            .center_x(Length::Fill)
            .into(),
        ];
        if !plan.elsewhere.is_empty()
            || (self.displays.outputs().len() > 1
                && (more || wizard.widgets.display.is_some()))
        {
            preview.push(words("Preview display", 12., INK));
            let choices = self.displays.choices(wizard.widgets.display.as_deref());
            let labels = choices.iter().map(|c| c.0.clone()).collect::<Vec<_>>();
            let selected = choices.iter().position(|c| c.1 == wizard.widgets.display);
            preview.push(
                dropdown(labels, selected, move |i| {
                    go(Step::WidgetDisplay(choices[i].1.clone()))
                })
                .into(),
            );
            if !plan.elsewhere.is_empty() {
                preview.push(words(
                    format!(
                        "Elsewhere: {}",
                        plan.elsewhere
                            .iter()
                            .map(|w| w.title())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    12.,
                    SOFT,
                ));
                preview.push(
                    button::text("Move selected widgets here")
                        .on_press(go(Step::MoveWidgetsHere))
                        .into(),
                );
            }
        }
        if wizard.shows_city_search() {
            preview.push(group(None, self.wizard_city_fields(wizard)));
        }
        preview.insert(
            0,
            self.wizard_planned_preview(
                wizard,
                plan,
                if compact { height.min(228.) } else { height },
            ),
        );
        super::super::adaptive::columns(
            container(column::with_children(preview).spacing(8))
                .width(Length::Fill)
                .into(),
            container(column::with_children(controls).spacing(12))
                .width(Length::Fill)
                .into(),
            [300., 340.],
            true,
        )
    }
    pub(in crate::settings::view) fn wizard_widget_preview<'a>(
        &'a self,
        wizard: &Wizard,
        height: f32,
    ) -> Element<'a, Message> {
        self.wizard_planned_preview(wizard, wizard.widget_plan(&self.config), height)
    }

    pub(super) fn wizard_planned_preview<'a>(
        &'a self,
        wizard: &Wizard,
        mut plan: Plan,
        height: f32,
    ) -> Element<'a, Message> {
        // Theme styling affects the samples only. Preserve the placement and
        // visibility used to validate the draft, including per-display overrides.
        if wizard.look.is_some() {
            plan.config = wizard.widgets.config(&self.wizard_preview_config(wizard));
        }
        if wizard.show_edge_handle && crate::settings::wizard::new_edge_menu(&self.config) {
            plan.config.edge_menu.handle = true;
            plan.config.edge_menu.length = crate::config::edge_menu::NEW_INSTALL_LENGTH;
        }
        super::super::inspect::on_display(&mut plan.snapshot, &plan.config);
        let wallpaper = self.wizard_wallpaper(wizard);
        let expanded = self.inspection_active();
        let expand = !expanded && self.can_inspect();
        let selected = wizard.widgets.focused.clone().filter(|_| !expanded);
        let numbered = wizard.step == Screen::Arrange;
        let drafts = self.wizard_bar_drafts(wizard);
        let accent = self.settings_accent();
        let style = self.wizard_bar_style(wizard, &plan.config);
        let scene = responsive(move |bounds| {
            let scale =
                (bounds.width / plan.snapshot.screen[0]).min(height / plan.snapshot.screen[1]);
            let screen = [
                plan.snapshot.screen[0] * scale,
                plan.snapshot.screen[1] * scale,
            ];
            let bg = match &wallpaper {
                Some(h) => cosmic::widget::image(h.clone())
                    .width(screen[0])
                    .height(screen[1])
                    .content_fit(cosmic::iced::ContentFit::Cover)
                    .border_radius(9.)
                    .into(),
                None => shape(screen[0], screen[1], 9., TILE),
            };
            let mut layers = vec![
                cosmic::widget::space()
                    .width(screen[0])
                    .height(screen[1])
                    .into(),
                bg,
            ];
            layers.extend(super::super::profiles::glass_layer(
                wallpaper.as_ref(), &plan.config, &plan.snapshot, screen,
            ));
            for (index, w) in plan.visible.iter().enumerate() {
                let Some(g) = plan.snapshot.widgets.iter().find(|g| g.key == w.key()) else {
                    continue;
                };
                let size = [g.size[0] * scale, g.size[1] * scale];
                let card = super::super::profiles::card(*w, size, &plan.config, scale);
                let card = fill_box(
                    card,
                    Color::TRANSPARENT,
                    if selected.as_deref() == Some(w.key()) {
                        LAVENDER
                    } else {
                        Color::TRANSPARENT
                    },
                    4.,
                )
                .width(size[0])
                .height(size[1]);
                layers.push(
                    pin(card)
                        .position(cosmic::iced::Point::new(
                            g.position[0] * scale,
                            g.position[1] * scale,
                        ))
                        .into(),
                );
                if numbered {
                    layers.push(
                        pin(
                            fill_box(
                                words((index + 1).to_string(), 11., Color::from_rgb(0.04, 0.05, 0.1)),
                                PRIMARY,
                                Color::TRANSPARENT,
                                9.,
                            )
                            .padding([1, 6]),
                        )
                        .position(cosmic::iced::Point::new(
                            g.position[0] * scale,
                            (g.position[1] * scale - 16.).max(0.),
                        ))
                        .into(),
                    );
                }
            }
            // The dock and panel as setup leaves them, to scale.
            let bars: Vec<_> = drafts.iter().collect();
            let areas = plan.snapshot.widgets.iter().filter_map(|g| {
                plan.visible
                    .iter()
                    .any(|widget| g.key == widget.key())
                    .then(|| {
                        (
                            cosmic::iced::Point::new(g.position[0] * scale, g.position[1] * scale),
                            g.size.map(|v| v * scale),
                        )
                    })
            });
            let bar_scale = super::super::desktop::preview::bar_scale(&bars, screen, scale, areas);
            let output = plan.snapshot.display.as_ref().and_then(|d| d.output.as_deref());
            layers.extend(super::super::desktop::preview::bars_on_output(
                style,
                bars,
                &self.desktop.catalog,
                None,
                screen,
                bar_scale,
                accent,
                &|_| None,
                output.unwrap_or(""),
            ).layers);
            layers.extend(super::super::desktop::preview::edge_handle(
                &plan.config,
                &self.displays,
                output,
                screen,
                scale,
            ));
            let picture = stack(layers)
                .width(screen[0])
                .height(screen[1])
                .clip(true)
                .into();
            let picture = if expand {
                super::super::inspect::expandable(picture)
            } else {
                picture
            };
            container(picture)
                .width(Length::Fill)
                .height(height)
                .align_x(Alignment::Center)
                .align_y(Alignment::Start)
                .into()
        });
        container(scene).height(height).width(Length::Fill).into()
    }
}
