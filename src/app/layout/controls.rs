//! Arrange lives on the actual desktop. The closed toolbars have to fit
//! inside the upper and lower margins, including the tabs and resize grips
//! that reach past a card's edge. Hints and the widget catalog open on demand.
use super::*;
use crate::config::Palette;
use cosmic::widget::{Id, button, icon};

const MAX_WIDTH: f32 = 1040.;
const INSET: f32 = 2.;

fn bar(p: Palette) -> cosmic::theme::Container<'static> {
    cosmic::theme::Container::custom(move |_| cosmic::iced::widget::container::Style {
        background: Some(Background::Color(Color {
            a: 1.,
            ..p.background
        })),
        border: Border {
            radius: 15.into(),
            color: Color { a: 0.3, ..p.accent },
            width: 1.,
        },
        ..Default::default()
    })
}

/// Keep the hit targets still when a size crosses a digit boundary.
fn dimension(
    p: Palette,
    name: &'static str,
    value: f32,
    axis: [i8; 2],
) -> Element<'static, Message> {
    let step = |direction: i8| {
        let (glyph, verb) = if direction < 0 {
            ("−", "Decrease")
        } else {
            ("+", "Increase")
        };
        let hint = format!("{verb} {}", name.to_ascii_lowercase());
        let control = button::text(glyph)
            .id(Id::new(
                format!("arrange-{verb}-{name}").to_ascii_lowercase(),
            ))
            .padding([4, 6])
            .width(30.)
            .on_press(Message::LayoutResize(axis.map(|n| n * direction)));
        cosmic::widget::tooltip(
            control,
            cosmic::widget::text(hint).size(13),
            cosmic::widget::tooltip::Position::Top,
        )
        .into()
    };
    let readout = label(format!("{name} {:.0}", value), 13., p.foreground);
    container(
        row::with_children(vec![
            step(-1),
            container(readout).center_x(80.).into(),
            step(1),
        ])
        .align_y(Alignment::Center),
    )
    .class(cosmic::theme::Container::custom(move |_| {
        cosmic::iced::widget::container::Style {
            background: Some(Background::Color(Color {
                a: 0.09,
                ..p.accent
            })),
            border: Border {
                radius: 9.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }))
    .into()
}

impl Cards {
    pub(in crate::app) fn toggle_arrange_tray(&mut self, tray: ArrangeTray) {
        self.layout_editor.tray = if self.layout_editor.tray == tray
            || (tray == ArrangeTray::Add && self.addable_widgets().is_empty())
        {
            ArrangeTray::Closed
        } else {
            tray
        };
    }

    pub(super) fn arrange_toolbar(&self, p: Palette) -> Element<'_, Message> {
        let width = MAX_WIDTH.min(self.screen_size[0] - 16.).max(0.);
        let compact = width < 800.;
        let hidden = !self.config.widgets_visible;
        let addable = self.addable_widgets();
        let mut actions: Vec<Element<'_, Message>> = Vec::new();
        let keys = arrange_keys_hint(self.layout_editor.selected.is_some());
        let inline_keys = width >= 1010.;
        if !compact {
            let heading = self.layout_editor.workspace.map_or_else(
                || "Arrange widgets".to_owned(),
                |scope| format!("Arrange {}", scope.role.title()),
            );
            let mut title = vec![label(heading, 16., p.foreground)];
            if inline_keys {
                title.push(label(keys, 12., p.muted));
            }
            actions.push(
                row::with_children(title)
                    .align_y(Alignment::Center)
                    .spacing(16)
                    .width(Length::Fill)
                    .into(),
            );
        }
        actions.push(
            button::text("Tips")
                .id(Id::new("arrange-tips"))
                .leading_icon(
                    icon::from_name(if self.layout_editor.tray == ArrangeTray::Tips {
                        "window-close-symbolic"
                    } else {
                        "input-keyboard-symbolic"
                    })
                    .size(16),
                )
                .padding([5, 8])
                .on_press(Message::LayoutTips)
                .into(),
        );
        actions.push(
            row::with_children(vec![
                label(if compact { "Snap" } else { "Snap to grid" }, 13., p.muted),
                cosmic::widget::toggler(self.layout_editor.grid.snap)
                    .on_toggle(Message::LayoutSnap)
                    .into(),
            ])
            .spacing(8)
            .align_y(Alignment::Center)
            .into(),
        );
        let add = if hidden {
            button::text("Show widgets")
                .id(Id::new("arrange-show-widgets"))
                .leading_icon(
                    icon::from_name(crate::config::edge_menu::Action::ShowWidgets.icon()).size(14),
                )
                .on_press(Message::SetWidgetsVisible(true))
        } else {
            button::text(if addable.is_empty() {
                "All widgets added"
            } else if self.layout_editor.tray == ArrangeTray::Add {
                "Close list"
            } else if compact {
                "Add"
            } else {
                "Add widget"
            })
            .id(Id::new("arrange-add"))
            .leading_icon(
                icon::from_name(if addable.is_empty() {
                    "object-select-symbolic"
                } else if self.layout_editor.tray == ArrangeTray::Add {
                    "window-close-symbolic"
                } else {
                    "list-add-symbolic"
                })
                .size(14),
            )
            .on_press_maybe((!addable.is_empty()).then_some(Message::LayoutAddMenu))
        };
        actions.extend([
            Element::from(add.padding([5, 8])),
            button::text("Undo")
                .id(Id::new("arrange-undo"))
                .padding([5, 8])
                .on_press_maybe(
                    (!self.layout_editor.history.is_empty()).then_some(Message::LayoutUndo),
                )
                .into(),
            button::text(if compact { "Reset" } else { "Reset layout" })
                .padding([5, 8])
                .on_press(Message::LayoutDefaults)
                .into(),
            button::text("Cancel")
                .id(Id::new("arrange-cancel"))
                .on_press(Message::LayoutFinish(false))
                .into(),
            button::suggested("Done")
                .id(Id::new("arrange-done"))
                .on_press(Message::LayoutFinish(true))
                .into(),
        ]);
        let mut rows: Vec<Element<'_, Message>> = vec![if compact {
            cosmic::widget::flex_row(actions)
                .row_spacing(4)
                .column_spacing(5)
                .align_items(Alignment::Center)
                .into()
        } else {
            row::with_children(actions)
                .spacing(8)
                .align_y(Alignment::Center)
                .into()
        }];
        if let Some(error) = self.layout_editor.error.as_deref() {
            rows.push(label(error, 14., p.foreground));
        } else if let Some(widget) = self
            .layout_editor
            .selected
            .filter(|widget| self.layout_editor.waiting.contains(widget))
        {
            rows.push(label(
                format!(
                    "No room for {}. Make it smaller, or move or hide another widget.",
                    self.stack_page(widget).title()
                ),
                14.,
                p.foreground,
            ));
        } else if hidden {
            rows.push(label("Widgets are hidden", 14., p.foreground));
        }
        match self.layout_editor.tray {
            ArrangeTray::Tips => {
                rows.push(
                    container(
                        column::with_children(vec![
                            label(
                                "Drag to move. Drop onto another widget to stack. Drag the corner to resize.",
                                14.,
                                p.foreground,
                            ),
                            label(
                                if inline_keys {
                                    "Use the arrow keys to move a widget. Press R to resize it with the same keys.".into()
                                } else {
                                    format!("Arrow keys move · R switches to resize · {keys}")
                                },
                                13.,
                                p.muted,
                            ),
                            label("Scroll, click a side dot or use Page Up and Page Down to switch pages. Press U to unstack.", 13., p.muted),
                        ])
                        .spacing(4),
                    )
                    .padding([4, 6])
                    .id(Id::new("arrange-shortcuts"))
                    .into(),
                );
            }
            ArrangeTray::Add if !addable.is_empty() => {
                let chips = addable
                    .iter()
                    .map(|widget| {
                        button::text(widget.title())
                            .id(Id::new(format!("arrange-add-{}", widget.key())))
                            .leading_icon(icon::from_name(widget.icon()).size(14))
                            .on_press(Message::LayoutShow(*widget, true))
                            .into()
                    })
                    .collect::<Vec<_>>();
                rows.push(
                    cosmic::widget::flex_row(chips)
                        .row_spacing(6)
                        .column_spacing(6)
                        .align_items(Alignment::Center)
                        .into(),
                );
            }
            _ => {}
        }
        let toolbar = container(column::with_children(rows).spacing(6))
            .id(Id::new("arrange-toolbar"))
            .padding([3, 12])
            .width(width)
            .class(bar(p));
        pin(opaque(toolbar))
            .position(Point::new(
                ((self.screen_size[0] - width) / 2.).max(0.),
                INSET,
            ))
            .into()
    }

    pub(super) fn arrange_inspector(&self, p: Palette) -> Element<'_, Message> {
        let inspector: Element<'_, Message> = if let Some(widget) = self.layout_editor.selected {
            let size = self.widget_size(widget);
            let compact = self.screen_size[0] < 900.;
            let page = self.stack_page(widget);
            let mut controls = vec![
                label(
                    if self.stack_for(widget).is_some() {
                        "Stack"
                    } else {
                        widget.title()
                    },
                    14.,
                    p.foreground,
                ),
                dimension(p, "Width", size[0], [1, 0]),
                dimension(p, "Height", size[1], [0, 1]),
                button::text(match (self.layout_editor.resize_mode, compact) {
                    (true, true) => "Move (R)",
                    (false, true) => "Resize (R)",
                    (true, false) => "Move with arrows",
                    (false, false) => "Resize with arrows",
                })
                .padding([5, 8])
                .on_press(Message::LayoutResizeMode)
                .into(),
            ];
            if let Some(stack) = self.stack_for(widget) {
                controls.push(
                    button::text("Unstack")
                        .id(Id::new(format!("stack-unstack-{}", widget.key())))
                        .padding([5, 8])
                        .on_press(Message::Stack(page, StackAction::Separate))
                        .into(),
                );
                if self.stack_for(Widget::Music) == Some(stack) {
                    controls.push(
                        row::with_children(vec![
                            label("Show Music on play", 13., p.foreground),
                            cosmic::widget::toggler(stack.follow_music)
                                .on_toggle(move |v| {
                                    Message::Stack(widget, StackAction::FollowMusic(v))
                                })
                                .into(),
                        ])
                        .spacing(8)
                        .align_y(Alignment::Center)
                        .into(),
                    );
                }
            } else {
                controls.extend([
                    button::text("Fit content")
                        .padding([5, 8])
                        .on_press(Message::LayoutAutomatic)
                        .into(),
                    button::text("Settings")
                        .id(Id::new("arrange-inspector-settings"))
                        .leading_icon(
                            cosmic::widget::icon::from_name("emblem-system-symbolic").size(14),
                        )
                        .on_press(Message::WidgetSettings(page))
                        .into(),
                    button::text("Hide")
                        .id(Id::new("arrange-inspector-remove"))
                        .on_press(Message::LayoutShow(page, false))
                        .into(),
                ]);
            }
            cosmic::widget::flex_row(controls)
                .row_spacing(6)
                .column_spacing(6)
                .align_items(Alignment::Center)
                .into()
        } else {
            let name = |w: Widget| {
                button::text(self.stack_page(w).title())
                    .padding([5, 8])
                    .on_press(Message::LayoutSelect(w))
                    .into()
            };
            let (waiting, drawn): (Vec<_>, Vec<_>) = Widget::ALL
                .into_iter()
                .filter(|w| self.arranged_slot(*w))
                .partition(|w| self.layout_editor.waiting.contains(w));
            let mut names: Vec<Element<'_, Message>> = drawn.into_iter().map(name).collect();
            if !waiting.is_empty() {
                names.push(label("No room:", 13., p.muted));
                names.extend(waiting.into_iter().map(name));
            }
            cosmic::widget::flex_row(names)
                .row_spacing(4)
                .column_spacing(4)
                .align_items(Alignment::Center)
                .into()
        };
        let inspector = container(inspector)
            .id(Id::new("arrange-inspector"))
            .padding([3, 6])
            .max_width((self.screen_size[0] - 16.).max(0.))
            .class(bar(p));
        container(opaque(inspector))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::End)
            .padding([0., 0., INSET, 0.])
            .into()
    }
}
