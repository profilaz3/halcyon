use super::*;
use crate::drawer::Widget;
use cosmic::iced::widget::{pin, stack};
use cosmic::widget::{dropdown, responsive};

/// The Weather city row, its title in line with the widget titles above
/// and its field on the line below, at the title's indent, so neither the
/// title nor the field is squeezed in a narrow window.
fn split_row<'a>(
    title: &'static str,
    description: &'static str,
    control: Element<'a, Message>,
) -> Element<'a, Message> {
    column::with_children(vec![
        row::with_children(vec![
            icon::from_name("mark-location-symbolic").size(16).into(),
            container(detail(title, description))
                .width(Length::Fill)
                .into(),
        ])
        .spacing(12)
        .align_y(Alignment::Center)
        .into(),
        container(control)
            .padding([0, 0, 0, 28])
            .max_width(360.)
            .into(),
    ])
    .spacing(8)
    .into()
}

fn description(widget: Widget) -> &'static str {
    match widget {
        Widget::Clock => "Time and date",
        Widget::Weather => "Forecast for a city",
        Widget::Calendar => "Today’s events",
        Widget::Devbox => "CPU, memory and more",
        Widget::Notes => "Notes and checklists",
        Widget::Focus => "Work sessions and breaks",
        Widget::Music => "Appears when a track is loaded",
        Widget::Projects => "Git projects and local changes",
        Widget::Glance => "Clock, weather and calendar",
        Widget::Devices => "Battery of connected devices",
        Widget::Messages => "Phone texts via KDE Connect",
        Widget::Folder => "Recent files from a local folder",
        Widget::Markets => "Stocks, currency pairs and charts",
        Widget::Tiles => "Values from JSON files or URLs",
        Widget::Mixer => "Volumes, microphone and sound output",
        Widget::Storage => "Free space and large folders",
        Widget::Github => "Repository activity, pull requests and checks",
        Widget::Network => "Live upload and download history",
        Widget::Clipboard => "Recent copies, only with your permission",
        Widget::Countdown => "Time until a date you choose",
        Widget::Habits => "Daily checkmarks and streaks",
        Widget::Briefing => "Weather, events and reminders",
        Widget::QuickLaunch => "Favorite apps, folders and links",
        Widget::Scratchpad => "Keep temporary text, links and images",
    }
}
impl Settings {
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
        let mut fields = vec![split_row(
            "Weather city",
            "Used for your forecast",
            container(
                text_input("City name", &self.city_search.query)
                    .id(cosmic::widget::Id::new("wizard-city"))
                    .on_input(Message::CityInput)
                    .on_submit(|_| Message::SearchCity),
            )
            .width(Length::Fill)
            .into(),
        )];
        fields.extend(self.wizard_city_results());
        if let Some(city) = chosen {
            fields.push(group_row(
                "Current choice",
                city.name.clone(),
                button::text("Cancel")
                    .id("wizard-cancel-city".into())
                    .name("Cancel city change")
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
    ) -> Element<'a, Message> {
        let plan = wizard.widget_plan(&self.config);
        let compact = self.wizard_inner_width() < 900.;
        let available = (self.window.height - 330.).clamp(200., 400.);
        let mut controls = Vec::new();
        let matching = wizard.widgets.signature;
        if (!arrange || matching)
            && wizard.offers_signature_layout()
            && let Some(layout) = wizard.arrangement()
            && let Some(preset) = wizard.look.and_then(crate::desktop::profiles::preset)
        {
            let summary = match (matching, wizard.layout_includes_islands()) {
                (true, true) => "Centers the panel Islands and replaces your widget layout.".into(),
                (true, false) => "Replaces your widget layout when you apply setup.".into(),
                (false, true) => format!(
                    "Replace your layout with {} and center the panel Islands.",
                    layout.names(" and ")
                ),
                (false, false) => format!("Replace your layout with {}.", layout.names(" and ")),
            };
            controls.push(group(
                None,
                vec![
                    row::with_children(vec![
                        container(detail_state(
                            format!("{} layout", preset.profile.name),
                            summary,
                        ))
                        .width(Length::Fill)
                        .into(),
                        container(
                            toggler(matching)
                                .name(format!("{} layout", preset.profile.name))
                                .on_toggle(|on| go(Step::SignatureLayout(on))),
                        )
                        .id(cosmic::widget::Id::new("wizard-signature-layout"))
                        .into(),
                    ])
                    .spacing(12)
                    .align_y(Alignment::Center)
                    .into(),
                ],
            ));
        }
        if !matching {
            controls.push(self.wizard_widget_tabs(wizard.step));
        }
        if matching {
            controls.push(group(
                Some("Included widgets"),
                wizard
                    .widgets
                    .active()
                    .into_iter()
                    .map(|widget| {
                        row::with_children(vec![
                            icon::from_name(widget.icon()).size(18).into(),
                            container(detail(widget.title(), description(widget)))
                                .width(Length::Fill)
                                .into(),
                        ])
                        .spacing(12)
                        .align_y(Alignment::Center)
                        .into()
                    })
                    .collect(),
            ));
            if wizard.shows_city_search() {
                controls.push(group(None, self.wizard_city_fields(wizard)));
            }
        } else if arrange {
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
            let _ = available;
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
                            .on_press(go(Step::SetupWidgetOrder))
                            .into(),
                    ])
                    .align_y(Alignment::Center)
                    .into(),
                );
            }
        } else {
            // The same rows as Settings: icon, name and a switch.
            let pick = |widget: Widget| -> Element<'a, Message> {
                let on = wizard.widgets.selected(widget);
                row::with_children(vec![
                    icon::from_name(widget.icon()).size(16).into(),
                    container(detail(widget.title(), description(widget)))
                        .width(Length::Fill)
                        .into(),
                    container(
                        toggler(on)
                            .name(widget.title())
                            .on_toggle(move |_| go(Step::Widget(widget))),
                    )
                    .id(cosmic::widget::Id::new(format!(
                        "wizard-widget-{}",
                        widget.key()
                    )))
                    .into(),
                ])
                .spacing(12)
                .align_y(Alignment::Center)
                .into()
            };
            let mut main = vec![pick(Widget::Clock), pick(Widget::Weather)];
            // The city sits under Weather, only while it matters.
            if wizard.shows_city_search() {
                main.extend(self.wizard_city_fields(wizard));
            }
            main.push(pick(Widget::Calendar));
            main.push(
                row::with_children(vec![
                    icon::from_name(Widget::Glance.icon()).size(16).into(),
                    container(detail(
                        "Combine into a Daily overview card",
                        "Clock, weather and calendar together in one card",
                    ))
                    .width(Length::Fill)
                    .into(),
                    container(
                        toggler(wizard.widgets.grouped)
                            .name("Combine into a Daily overview card")
                            .on_toggle(|on| go(Step::GroupWidgets(on))),
                    )
                    .id(cosmic::widget::Id::new("wizard-widget-group"))
                    .into(),
                ])
                .spacing(12)
                .align_y(Alignment::Center)
                .into(),
            );
            // Named as on the Widgets page.
            controls.push(group(Some("Daily"), main));
            controls.push(group(
                Some("More widgets"),
                Widget::MORE.into_iter().map(pick).collect(),
            ));
        }
        if !matching && !arrange && wizard.widgets.customized && wizard.look.is_some() {
            controls.push(
                button::text("Use setup widgets")
                    .on_press(go(Step::UseSetupWidgets))
                    .into(),
            );
        }
        let mut preview = vec![
            self.wizard_widget_preview(
                wizard,
                if compact {
                    self.wizard_preview_height().min(228.)
                } else {
                    self.wizard_preview_height()
                },
            ),
            container(words(CAPTION, 12., SOFT))
                .width(Length::Fill)
                .center_x(Length::Fill)
                .into(),
        ];
        if self.displays.outputs().len() > 1 || !plan.elsewhere.is_empty() {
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
        super::super::adaptive::columns(
            container(column::with_children(preview).spacing(10))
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
        let mut config = self.wizard_preview_config(wizard);
        if wizard.show_edge_handle && crate::settings::wizard::new_edge_menu(&self.config) {
            config.edge_menu.handle = true;
            config.edge_menu.length = crate::config::edge_menu::NEW_INSTALL_LENGTH;
        }
        let mut plan = wizard.widget_plan(&config);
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
