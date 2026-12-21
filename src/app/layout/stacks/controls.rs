use super::*;
use cosmic::widget::{Id, button, tooltip};

const DOT: f32 = 4.;
const SELECTED: f32 = 12.;

/// Keep the pager on the card's right padding. Its footprint also defines
/// the only additional input region on click-through pages.
struct Pager {
    pages: Vec<Widget>,
    current: usize,
    visible: std::ops::Range<usize>,
    at: [f32; 2],
    size: [f32; 2],
}

impl Pager {
    fn new(pages: Vec<Widget>, page: Widget, [w, h]: [f32; 2]) -> Self {
        let current = pages.iter().position(|&w| w == page).unwrap_or_default();
        let visible = groups::markers(pages.len(), current, h);
        let size = [
            groups::MARKER_WIDTH.min(w),
            (groups::MARKER_PITCH * visible.len() as f32).min(h),
        ];
        let at = [w - size[0], (h - size[1]) / 2.];
        Self {
            pages,
            current,
            visible,
            at,
            size,
        }
    }

    fn view(&self, owner: Widget, p: Palette, enabled: bool) -> Element<'static, Message> {
        let page = self.pages[self.current];
        let [width, height] = self.size;
        let step = height / self.visible.len() as f32;
        let controls = self.visible.clone().map(|i| {
            let target = self.pages[i];
            let selected = i == self.current;
            let more = (i == self.visible.start && i > 0)
                || (i + 1 == self.visible.end && i + 1 < self.pages.len());
            let dot = if more && !selected { DOT - 1. } else { DOT };
            let color = if selected {
                p.accent
            } else {
                Color {
                    a: 0.48,
                    ..p.foreground
                }
            };
            let mark = container(cosmic::iced::widget::space())
                .id(Id::new(format!("stack-dot-{}-{i}", owner.key())))
                .width(dot)
                .height(if selected { SELECTED } else { dot })
                .class(cosmic::theme::Container::custom(move |_| {
                    cosmic::iced::widget::container::Style {
                        background: Some(color.into()),
                        border: Border {
                            radius: (dot / 2.).into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                }));
            let name = format!("{} · {} of {}", target.title(), i + 1, self.pages.len());
            let button = button::custom(container(mark).center_x(width).center_y(step))
                .id(Id::new(format!("stack-page-{}-{i}", owner.key())))
                .name(name.clone())
                .class(marker_style(p))
                .width(width)
                .height(step)
                .padding(0)
                .on_press_maybe(enabled.then_some(Message::Stack(page, StackAction::Show(target))));
            tooltip(
                button,
                cosmic::widget::text(name).size(12),
                tooltip::Position::Left,
            )
            .delay(Duration::from_millis(220))
            .gap(4)
            .into()
        });
        container(column::with_children(controls.collect::<Vec<_>>()))
            .id(Id::new(format!("stack-pages-{}", owner.key())))
            .width(width)
            .height(height)
            .align_x(Alignment::Center)
            .into()
    }
}

fn marker_style(p: Palette) -> cosmic::theme::Button {
    let style = move |focus: bool, opacity: f32| cosmic::widget::button::Style {
        background: Some(
            Color {
                a: opacity,
                ..p.accent
            }
            .into(),
        ),
        border_radius: (groups::MARKER_WIDTH / 2.).into(),
        outline_color: p.accent,
        outline_width: if focus { 1. } else { 0. },
        ..Default::default()
    };
    cosmic::theme::Button::Custom {
        active: Box::new(move |focus, _| style(focus, 0.)),
        hovered: Box::new(move |focus, _| style(focus, 0.16)),
        pressed: Box::new(move |focus, _| style(focus, 0.28)),
        disabled: Box::new(move |_| style(false, 0.)),
    }
}

impl Cards {
    fn pager(&self, owner: Widget, size: [f32; 2]) -> Option<Pager> {
        let stack = self.stack_for(owner)?;
        Some(Pager::new(
            self.stack_members(stack).collect(),
            self.stack_page(owner),
            size,
        ))
    }

    pub(in crate::app::layout) fn stack_input_rects(&self, owner: Widget) -> Vec<[u32; 4]> {
        let size = self.widget_size(owner);
        let Some(pager) = self.pager(owner, size) else {
            return Vec::new();
        };
        let page = self.stack_page(owner);
        let mut rects = motion::draw_at(page, Some(size), || self.page_input_rects(page));
        let (margin, border) = self.shadow_px();
        rects.extend(crate::widget_presentation::input_rect(
            pager.at.map(|x| x + margin.max(0) as f32),
            pager.size,
            size.map(|v| v.ceil() + border as f32),
        ));
        rects
    }

    pub(in crate::app::layout) fn stack_card(&self, owner: Widget) -> Element<'_, Message> {
        let page = self.stack_page(owner);
        let size = self.widget_size(owner);
        let face = motion::draw_at(page, Some(size), || self.widget_face(page));
        let body = container(face).width(size[0]).height(size[1]);
        if self.layout_editor.active && self.on_arranged_display(owner) {
            // Arrange puts the pager above the card's move handle.
            return body.into();
        }
        let card = stack(vec![body.into(), self.stack_chrome(owner, 0., size)])
            .width(size[0])
            .height(size[1]);
        swipe::wrap(
            card.into(),
            page,
            !self.stack_editing(owner) && self.menu.is_none(),
            self.system_animations && self.config.settings_animations,
        )
    }

    pub(in crate::app::layout) fn stack_chrome(
        &self,
        owner: Widget,
        pad: f32,
        size: [f32; 2],
    ) -> Element<'_, Message> {
        let Some(pager) = self.pager(owner, size) else {
            return empty_surface();
        };
        let controls = pager.view(
            owner,
            self.config.surface_palette(),
            !self.stack_editing(owner),
        );
        pin(controls)
            .position(Point::new(pad + pager.at[0], pad + pager.at[1]))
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
