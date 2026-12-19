use super::*;
use cosmic::widget::{button, checkbox, column, container, row, scrollable, text, toggler};

type Item = Element<'static, Message>;

fn select(name: impl Into<String>, id: String, selected: bool, action: Option<Edit>) -> Item {
    let name = name.into();
    let ink = if selected {
        cosmic::theme::Text::Custom(|theme| cosmic::iced::widget::text::Style {
            color: Some(theme.cosmic().on_accent_color().into()),
            ..Default::default()
        })
    } else {
        cosmic::theme::Text::Default
    };
    button::custom(container(text::body(name.clone()).size(14).class(ink)).center_x(Length::Fill))
        .name(name)
        .id(id.into())
        .selected(selected)
        .padding([7, 5])
        .class(if selected {
            cosmic::theme::Button::Suggested
        } else {
            cosmic::theme::Button::Standard
        })
        .width(Length::Fill)
        .on_press_maybe(action.map(msg))
        .into()
}

fn group(items: impl IntoIterator<Item = Item>) -> Item {
    row::with_children(items)
        .spacing(5)
        .width(Length::Fill)
        .align_y(Alignment::Center)
        .into()
}

fn link(name: impl Into<String>, id: impl Into<String>, action: Option<Message>) -> Item {
    button::text(name.into())
        .width(Length::Fill)
        .id(id.into().into())
        .on_press_maybe(action)
        .into()
}

fn tune(glass: Glass, ready: bool, contrast: bool) -> Item {
    let mut controls = column::with_capacity(5).spacing(9);
    for (label, options, selected) in [
        ("Opacity", [25, 45, 65, 85], glass.opacity),
        ("Tint", [0, 12, 25, 40], glass.tint),
        ("Blur", [0, 4, 12, 24], glass.blur),
        ("Corners", [0, 8, 16, 28], glass.radius.unwrap_or(255)),
    ] {
        if label == "Opacity" && contrast {
            controls = controls.push(text::caption("Contrast assist controls opacity."));
            continue;
        }
        let suffix = if matches!(label, "Blur" | "Corners") {
            " px"
        } else {
            "%"
        };
        let choices = options.into_iter().map(|v| {
            let mut next = glass;
            match label {
                "Opacity" => next.opacity = v,
                "Tint" => next.tint = v,
                "Blur" => next.blur = v,
                _ => next.radius = Some(v),
            }
            select(
                format!("{v}{suffix}"),
                format!("tune-{label}-{v}"),
                selected == v,
                ready.then_some(Edit::Tune(next)),
            )
        });
        controls = controls
            .push(column::with_children([text::caption(label).into(), group(choices)]).spacing(3));
    }
    controls.into()
}

impl Cards {
    pub(in crate::app) fn edit_height(&self, widget: Widget) -> u32 {
        match self.finish_menu.tab {
            Tab::Content => {
                let fields = content::fields(&self.config, widget);
                let hint = if widget == Widget::Messages || fields.is_empty() {
                    48
                } else {
                    0
                };
                (206 + 31 * fields.len() as u32 + hint).min(HEIGHT)
            }
            _ => HEIGHT,
        }
    }

    fn edit_contents(&self, widget: Widget, ready: bool) -> Item {
        let mut body = column::with_capacity(8).spacing(6);
        let fields = content::fields(&self.config, widget);
        if fields.is_empty() {
            body = body.push(
                text::body("Your custom layout chooses which parts appear. Edit it in Settings.")
                    .size(14),
            );
        }
        for field in fields {
            let key = field.key;
            let switch = toggler(field.value)
                .label(field.label.to_owned())
                .text_size(14)
                .width(Length::Fill)
                .spacing(8)
                .on_toggle_maybe(
                    (ready && field.available).then_some(move |_| msg(Edit::Toggle(key))),
                );
            body = body.push(container(switch).id(format!("quick-content-{key}")));
        }
        if widget == Widget::Messages {
            body = body.push(text::caption(
                "Also applies to phone messages in the Activity island.",
            ));
        }
        body.push(link(
            format!("All {} settings…", widget.title()),
            "quick-settings",
            Some(Message::WidgetMenuPick(layout::MenuPick::Settings)),
        ))
        .into()
    }

    fn edit_layout(&self, widget: Widget) -> Item {
        let size = self.widget_size(widget);
        let mut body = column::with_children([
            text::caption(format!("Now {:.0} × {:.0} px", size[0], size[1])).into(),
            group(
                [
                    ("Small", Size::Small),
                    ("Medium", Size::Medium),
                    ("Large", Size::Large),
                ]
                .into_iter()
                .map(|(name, preset)| {
                    select(
                        name,
                        format!("quick-size-{name}"),
                        self.quick_size(widget, preset) == Some(size),
                        Some(Edit::Size(preset)),
                    )
                }),
            ),
            text::caption("Preview in Arrange. Drag to adjust, then choose Done or Undo.").into(),
            link(
                "Custom size…",
                "quick-custom",
                Some(msg(Edit::Size(Size::Custom))),
            ),
            link(
                "Fit to content",
                "quick-auto",
                Some(msg(Edit::Size(Size::Auto))),
            ),
            link(
                "Move on desktop…",
                "quick-move",
                Some(msg(Edit::Size(Size::Move))),
            ),
        ])
        .spacing(6);
        for (index, (_, name)) in self.menu_displays(widget).into_iter().enumerate() {
            body = body.push(link(
                format!("Move to {name}"),
                format!("quick-display-{index}"),
                Some(Message::WidgetMenuPick(layout::MenuPick::Display(index))),
            ));
        }
        body.into()
    }

    pub(in crate::app) fn widget_edit_view(&self, widget: Widget) -> Element<'_, Message> {
        let local = self.config.rain.finishes.individual(widget);
        let ready = self.config_writes.pending == 0;
        let tab = self.finish_menu.tab;
        let nested = matches!(tab, Tab::Tune | Tab::Share);
        let title = match tab {
            Tab::Share => "Copy finish",
            Tab::Tune => "Fine-tune glass",
            _ => widget.title(),
        };
        let header = text::title4(title);
        let tabs = group(
            [
                ("Appearance", Tab::Appearance),
                ("Content", Tab::Content),
                ("Size & move", Tab::Layout),
            ]
            .into_iter()
            .map(|(title, target)| {
                select(
                    title,
                    format!("quick-tab-{target:?}"),
                    target == tab,
                    Some(Edit::Tab(target)),
                )
            }),
        );
        let controls: Item = match tab {
            Tab::Content => self.edit_contents(widget, ready),
            Tab::Layout => self.edit_layout(widget),
            Tab::Tune => {
                let _card = crate::widget_style::for_card(widget);
                let glass = crate::widget_style::selected_glass(&self.config).unwrap_or_default();
                tune(glass, ready, self.config.appearance.contrast_assist)
            }
            Tab::Share => {
                let mut targets = column::with_capacity(Widget::ALL.len()).spacing(9);
                targets = targets.push(text::caption(format!(
                    "Copy {}’s current finish to the widgets you choose.",
                    widget.title()
                )));
                for w in self.finish_targets(widget) {
                    targets = targets.push(
                        checkbox(self.finish_menu.targets.contains(&w))
                            .label(w.title())
                            .on_toggle(move |on| msg(Edit::Target(w, on))),
                    );
                }
                targets.into()
            }
            Tab::Appearance => {
                let mut body = column::with_capacity(6).spacing(6);
                let follows = self
                    .config
                    .rain
                    .finishes
                    .linked(widget)
                    .filter(|_| {
                        self.config.rain.enabled
                            && self.config.rain.effect == crate::rain::Effect::Lens
                    })
                    .map_or("widget style", |f| f.name.as_str());
                let follows = if follows.chars().count() > 25 {
                    format!("{}…", follows.chars().take(24).collect::<String>())
                } else {
                    follows.to_string()
                };
                body = body.push(text::caption(if let Some(glass) = local {
                    format!("{} · This widget only", glass.mode.title())
                } else {
                    format!("Following {follows}")
                }));
                for modes in GlassMode::ALL.chunks(3) {
                    body = body.push(group(modes.iter().map(|&m| {
                        select(
                            match m {
                                GlassMode::LiquidGlass => "Liquid",
                                GlassMode::SmokedGlass => "Smoke",
                                GlassMode::FrostedSilk => "Silk",
                                _ => m.title(),
                            },
                            format!("{}-finish-{}", widget.key(), m.title().to_lowercase()),
                            local.is_some_and(|glass| glass.mode == m),
                            ready.then_some(Edit::Choose(Some(m))),
                        )
                    })));
                }
                body.push(link(
                    "Fine-tune glass…",
                    "quick-tune",
                    Some(msg(Edit::Tab(Tab::Tune))),
                ))
                .push(link(
                    format!("Follow {follows}"),
                    "quick-follow",
                    (ready && local.is_some()).then_some(msg(Edit::Choose(None))),
                ))
                .push(link(
                    "Use on other widgets…",
                    "quick-share",
                    (ready && local.is_some() && self.finish_targets(widget).next().is_some())
                        .then_some(msg(Edit::Share)),
                ))
                .into()
            }
        };
        let mut footer = row::with_capacity(4).spacing(6);
        if nested {
            footer = footer.push(
                button::text("Back")
                    .id("quick-back".into())
                    .on_press(msg(Edit::Back)),
            );
        }
        if tab != Tab::Share
            && let Some(change) = self
                .finish_menu
                .undo
                .as_ref()
                .filter(|c| c.source == widget && c.matches(&self.config))
        {
            let label = match &change.update {
                Update::Glass { before, .. } if before.iter().any(|(w, _)| *w != widget) => {
                    "Undo copy"
                }
                Update::Field { .. } => "Undo content",
                _ => "Undo",
            };
            footer = footer.push(
                button::text(label)
                    .id("quick-undo".into())
                    .on_press_maybe(ready.then_some(msg(Edit::Undo))),
            );
        }
        footer = footer.push(cosmic::widget::space().width(Length::Fill));
        if tab == Tab::Share {
            let count = self.finish_menu.targets.len();
            footer = footer.push(
                button::suggested(if count == 0 {
                    "Copy finish".into()
                } else {
                    format!("Copy to {count}")
                })
                .on_press_maybe((ready && count > 0).then_some(msg(Edit::Apply))),
            );
        } else {
            footer = footer.push(
                button::standard("Done")
                    .id("quick-done".into())
                    .on_press(msg(Edit::Done)),
            );
        }
        let mut parts = column::with_capacity(4).push(header);
        if !nested {
            parts = parts.push(tabs);
        }
        let scroll = scrollable(container(controls).padding([0, 6])).height(Length::Fill);
        let inside = container(parts.push(scroll).push(footer).spacing(10)).class(
            cosmic::theme::Container::custom(|theme| cosmic::iced::widget::container::Style {
                text_color: Some(theme.cosmic().on_primary_container_color().into()),
                ..Default::default()
            }),
        );
        container(inside)
            .id(SCOPE)
            .padding(14)
            .width(Length::Fill)
            .height(Length::Fill)
            .class(cosmic::theme::Container::Dropdown)
            .into()
    }
}
