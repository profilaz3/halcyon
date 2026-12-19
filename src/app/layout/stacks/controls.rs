use super::*;
use cosmic::widget::{Id, button, tooltip};

const MAX_DOTS: usize = 7;
const DOT: f32 = 6.;
const DOT_GAP: f32 = 6.;
const BUTTON: f32 = 28.;
const COUNTER: f32 = 48.;

fn indicator_width(count: usize) -> f32 {
    if count > MAX_DOTS {
        COUNTER
    } else {
        DOT * (count as f32 + 1.5) + DOT_GAP * count.saturating_sub(1) as f32
    }
}

impl Cards {
    /// Input follows the page, including a click-through clock. Leave the
    /// transparent space on either side of the page switcher to the desktop.
    pub(in crate::app::layout) fn stack_input_rects(&self, owner: Widget) -> Vec<[u32; 4]> {
        let Some(stack) = self.stack_for(owner) else {
            return Vec::new();
        };
        let page = self.stack_page(owner);
        let size = self.widget_size(owner);
        let content = Self::stack_content_size(size);
        let mut rects = motion::draw_at(page, Some(content), || self.page_input_rects(page));
        let (margin, border) = self.shadow_px();
        let m = margin.max(0) as f32;
        let width =
            (2. * BUTTON + 18. + indicator_width(self.stack_members(stack).count())).min(size[0]);
        rects.extend(crate::widget_presentation::input_rect(
            [m + (size[0] - width) / 2., m + content[1]],
            [width, STRIP],
            size.map(|v| v.ceil() + border as f32),
        ));
        rects
    }

    pub(in crate::app::layout) fn stack_strip(
        &self,
        owner: Widget,
        width: f32,
        editing: bool,
    ) -> Element<'_, Message> {
        let Some(stack) = self.stack_for(owner) else {
            return empty_surface();
        };
        let pages: Vec<_> = self.stack_members(stack).collect();
        let page = self.stack_page(owner);
        let index = pages.iter().position(|&w| w == page).unwrap_or_default();
        let style = self.config.surface_palette();
        let arrow = |step: i8| {
            let next = step > 0;
            let target = if next {
                (index + 1) % pages.len()
            } else {
                (index + pages.len() - 1) % pages.len()
            };
            let (symbol, name, key) = if next {
                ("›", "next", "Page Down")
            } else {
                ("‹", "previous", "Page Up")
            };
            let control = button::custom(
                container(label(symbol, 21., style.foreground))
                    .center_x(BUTTON)
                    .center_y(BUTTON),
            )
            .id(Id::new(format!("stack-{name}-{}", owner.key())))
            .name(format!("Show {} · {key}", pages[target].title()))
            .padding(0)
            .width(BUTTON)
            .height(BUTTON)
            .on_press(Message::Stack(page, StackAction::Step(step)));
            tooltip(
                control,
                cosmic::widget::text(format!("{} · {key}", pages[target].title())).size(12),
                tooltip::Position::Top,
            )
            .into()
        };
        let indicator: Element<'_, Message> = if pages.len() > MAX_DOTS {
            container(label(
                format!("{} / {}", index + 1, pages.len()),
                12.,
                style.foreground,
            ))
            .center_x(COUNTER)
            .into()
        } else {
            row::with_children(
                (0..pages.len())
                    .map(|i| {
                        let active = i == index;
                        let color = if active {
                            style.accent
                        } else {
                            Color {
                                a: 0.55,
                                ..style.foreground
                            }
                        };
                        container(cosmic::iced::widget::space())
                            .id(Id::new(format!("stack-dot-{}-{i}", owner.key())))
                            .width(if active { 2.5 * DOT } else { DOT })
                            .height(DOT)
                            .class(cosmic::theme::Container::custom(move |_| {
                                cosmic::iced::widget::container::Style {
                                    background: Some(Background::Color(color)),
                                    border: Border {
                                        radius: (DOT / 2.).into(),
                                        ..Default::default()
                                    },
                                    ..Default::default()
                                }
                            }))
                            .into()
                    })
                    .collect::<Vec<_>>(),
            )
            .spacing(DOT_GAP)
            .align_y(Alignment::Center)
            .into()
        };
        let mut actions = vec![arrow(-1), indicator, arrow(1)];
        if editing && width >= 240. {
            actions.push(
                button::text("Unstack")
                    .id(Id::new(format!("stack-unstack-{}", owner.key())))
                    .padding([2, 6])
                    .height(BUTTON)
                    .on_press(Message::Stack(page, StackAction::Separate))
                    .into(),
            );
        }
        let controls = row::with_children(actions)
            .align_y(Alignment::Center)
            .spacing(6);
        let strip = container(controls)
            .id(Id::new(format!("stack-pages-{}", owner.key())))
            .padding([0, 3])
            .height(BUTTON)
            .align_y(Alignment::Center)
            .class(cosmic::theme::Container::custom(move |_| {
                let mut chrome = chrome_style(style);
                chrome.border.radius = (BUTTON / 2.).into();
                chrome.border.color.a = 0.26;
                chrome
            }));
        container(strip).center_x(width).center_y(STRIP).into()
    }

    pub(in crate::app::layout) fn stack_card(&self, owner: Widget) -> Element<'_, Message> {
        let page = self.stack_page(owner);
        let size = self.widget_size(owner);
        let content = Self::stack_content_size(size);
        let face = motion::draw_at(page, Some(content), || self.widget_face(page));
        let body = container(face).width(content[0]).height(content[1]);
        if self.layout_editor.active && self.on_arranged_display(owner) {
            // Arrange draws the strip over its drag handle, leaving buttons clickable.
            return container(body).width(size[0]).height(size[1]).into();
        }
        column::with_children(vec![body.into(), self.stack_strip(owner, size[0], false)]).into()
    }

    pub(in crate::app::layout) fn stack_chrome(
        &self,
        owner: Widget,
        pad: f32,
        size: [f32; 2],
    ) -> Element<'_, Message> {
        let strip = self.stack_strip(owner, size[0], true);
        pin(opaque(strip))
            .position(Point::new(pad, pad + (size[1] - STRIP).max(0.)))
            .into()
    }

    pub(in crate::app::layout) fn stack_hint(&self, target: Widget) -> Element<'_, Message> {
        let b = self.arrange_box(target);
        let p = self.config.surface_palette();
        let target_page = self.stack_page(target);
        let caption = match self.layout_editor.drag.as_ref() {
            Some(drag) if b.size[0] >= 290. => {
                format!("{} + {}", drag.widget.title(), target_page.title())
            }
            _ => target_page.title().to_owned(),
        };
        let copy = column::with_children(vec![
            label("Release to stack", 15., p.accent),
            label(caption, 12., p.foreground),
        ])
        .spacing(3)
        .align_x(Alignment::Center);
        let prompt = container(copy)
            .id(Id::new("arrange-stack-drop"))
            .max_width((b.size[0] - 20.).max(1.))
            .padding([9, 14])
            .class(cosmic::theme::Container::custom(move |_| chrome_style(p)));
        let highlight = container(prompt)
            .center_x(b.size[0])
            .center_y(b.size[1])
            .class(cosmic::theme::Container::custom(move |_| {
                cosmic::iced::widget::container::Style {
                    background: Some(Background::Color(Color {
                        a: 0.30,
                        ..p.accent
                    })),
                    border: Border {
                        color: p.accent,
                        width: 3.,
                        radius: 16.into(),
                    },
                    ..Default::default()
                }
            }));
        pin(highlight).position(Point::from(b.at)).into()
    }
}
