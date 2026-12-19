//! Stack edits use the existing placement draft and Undo boundary. A group
//! carries its own dimensions, so changing pages cannot resize its members.
use super::*;
use crate::config::stacks::{self as groups, WidgetStack};

#[derive(Clone, Copy, Debug)]
pub enum Action {
    Step(i8),
    Separate,
    FollowMusic(bool),
    Join(Widget),
}

pub(in crate::settings) fn project(
    layout: &mut Snapshot,
    stacks: &[WidgetStack],
    enabled: impl Fn(Widget) -> bool,
) -> BTreeMap<Widget, f32> {
    let mut heights = BTreeMap::new();
    for stack in stacks {
        let pages = stack.pages_in(layout, &enabled);
        let Some(front) = stack.front(&pages) else {
            continue;
        };
        heights.insert(front, groups::minimum_size(pages.iter().copied())[1]);
        let size = groups::fitted_size(pages.iter().copied(), stack.size, layout.screen);
        layout.widgets.retain_mut(|g| {
            if g.key == front.key() {
                g.size = size;
                g.position = crate::layout::decode(stack.position, size, layout.screen);
                true
            } else {
                !pages.iter().any(|p| p.key() == g.key)
            }
        });
    }
    heights
}

impl PlacementEditor {
    fn stack_pages(&self, stack: &WidgetStack) -> Vec<Widget> {
        stack.pages_in(&self.snapshot, |w| self.enabled.contains(&w))
    }

    pub(super) fn stack_slot(&self, key: &str) -> Option<(usize, Vec<Widget>)> {
        let w = Widget::parse(key)?;
        let index = self.stacks.iter().position(|s| s.members.contains(&w))?;
        let pages = self.stack_pages(&self.stacks[index]);
        (pages.len() >= 2 && pages.contains(&w)).then_some((index, pages))
    }

    pub(in crate::settings) fn stack_front(&self, widget: Widget) -> Widget {
        self.stack_slot(widget.key())
            .and_then(|(i, pages)| self.stacks[i].front(&pages))
            .unwrap_or(widget)
    }

    pub(in crate::settings) fn slot_title(&self, widget: Widget) -> String {
        match self.stack_slot(widget.key()) {
            Some((_, pages)) => format!(
                "{} · Stack of {}",
                self.stack_front(widget).title(),
                pages.len()
            ),
            None => widget.title().into(),
        }
    }

    pub(super) fn stack_size(&self, key: &str) -> Option<[f32; 2]> {
        let (i, pages) = self.stack_slot(key)?;
        Some(groups::fitted_size(
            pages,
            self.stacks[i].size,
            self.screen(),
        ))
    }

    pub(super) fn put_stack(&mut self, key: &str, at: [f32; 2], size: Option<[f32; 2]>) -> bool {
        let Some((i, pages)) = self.stack_slot(key) else {
            return false;
        };
        let screen = self.screen();
        let desired = size.or_else(|| self.fitted_card(key).map(|card| card.size));
        let fitted = groups::fitted_size(pages, desired.unwrap_or(self.stacks[i].size), screen);
        let stack = &mut self.stacks[i];
        stack.position = crate::layout::encode(at, fitted, screen);
        if size.is_some() {
            stack.size = fitted;
        }
        true
    }

    fn can_join(&self, source: Widget, target: Widget) -> bool {
        source != target
            && self.visible.contains(source.key())
            && self.visible.contains(target.key())
            && self.stack_front(target) == target
            && !self.stacks.iter().any(|s| s.members.contains(&source))
            && (!self.stacks.iter().any(|s| s.members.contains(&target))
                || self.stack_slot(target.key()).is_some())
    }

    pub(super) fn drop_target(&self) -> Option<Widget> {
        let drag = self.drag.as_ref()?;
        let source = Widget::parse(&drag.key)?;
        let point = self.pointer?;
        if !self.inside
            || drag.resize
            || drag.kept
            || (point[0] - drag.origin[0]).hypot(point[1] - drag.origin[1]) < groups::MIN_DRAG
        {
            return None;
        }
        Widget::ALL.into_iter().find(|&w| {
            self.can_join(source, w)
                && self
                    .position(w.key())
                    .zip(self.display_size(w.key()))
                    .is_some_and(|(at, size)| groups::inside_target(point, at, size))
        })
    }

    /// Roll back just the drag before joining. The position to restore on
    /// separation is the member’s original location, not the drop point.
    pub(super) fn release_on_canvas(&mut self) {
        if let Some(target) = self.drop_target()
            && let Some(drag) = self.drag.take()
        {
            self.restore(drag.before.clone());
            self.selected = Some(drag.key);
            self.edit_stack(Action::Join(target));
            self.remember(drag.before);
            self.adopt_pending();
        } else {
            self.release();
        }
    }

    pub(super) fn edit_stack(&mut self, action: Action) {
        if self.dragging() {
            return;
        }
        let Some(widget) = self.selected() else {
            return;
        };
        if let Action::Join(target) = action {
            if !self.can_join(widget, target) {
                return;
            }
            let Some((at, size)) = self
                .position(target.key())
                .zip(self.display_size(target.key()))
            else {
                return;
            };
            let screen = self.screen();
            groups::join(
                &mut self.stacks,
                widget,
                target,
                crate::layout::encode(at, size, screen),
                size,
            );
            self.put_stack(widget.key(), at, Some(size));
            return;
        }
        let Some((i, pages)) = self.stack_slot(widget.key()) else {
            return;
        };
        let front = self.stack_front(widget);
        match action {
            Action::Separate => {
                self.stacks.remove(i);
            }
            Action::FollowMusic(on) if pages.contains(&Widget::Music) => {
                self.stacks[i].follow_music = on
            }
            Action::Step(direction) => {
                if let Some(next) = groups::step(&pages, front, direction) {
                    self.stacks[i].selected = next;
                    self.selected = Some(next.key().into());
                }
            }
            _ => {}
        }
    }

    pub(super) fn stack_controls(
        &self,
        widget: Widget,
    ) -> Option<Element<'_, super::super::Message>> {
        let send = |action| message(Message::Stack(action));
        let Some((i, pages)) = self.stack_slot(widget.key()) else {
            let options: Vec<_> = Widget::ALL
                .into_iter()
                .filter(|&target| self.can_join(widget, target))
                .collect();
            if options.is_empty() {
                return None;
            }
            return Some(
                cosmic::widget::dropdown(
                    options.iter().map(|w| w.title()).collect::<Vec<_>>(),
                    None,
                    move |i| send(Action::Join(options[i])),
                )
                .placeholder("Stack with…")
                .into(),
            );
        };
        let front = self.stack_front(widget);
        let index = pages.iter().position(|w| *w == front)?;
        let arrow = |step: i8| {
            let (symbol, id, key) = if step > 0 {
                ("›", "canvas-stack-next", "Page Down")
            } else {
                ("‹", "canvas-stack-prev", "Page Up")
            };
            let target = groups::step(&pages, front, step).unwrap_or(front);
            let title = format!("Show {} · {key}", target.title());
            let button = button::custom(
                container(text::body(symbol).size(20))
                    .center_x(30.)
                    .center_y(30.),
            )
            .id(id.into())
            .name(title.clone())
            .padding(0)
            .on_press(send(Action::Step(step)));
            cosmic::widget::tooltip(
                button,
                text::caption(title),
                cosmic::widget::tooltip::Position::Top,
            )
            .into()
        };
        let mut parts = vec![
            row::with_children(vec![
                arrow(-1),
                text::caption(format!("{} of {}", index + 1, pages.len())).into(),
                arrow(1),
                button::text("Unstack")
                    .id("canvas-stack-unstack".into())
                    .on_press(send(Action::Separate))
                    .into(),
            ])
            .spacing(4)
            .align_y(Alignment::Center)
            .wrap()
            .into(),
        ];
        if pages.contains(&Widget::Music) {
            parts.push(
                row::with_children(vec![
                    text::caption("Show Music on play").into(),
                    toggler(self.stacks[i].follow_music)
                        .on_toggle(move |v| send(Action::FollowMusic(v)))
                        .into(),
                ])
                .spacing(8)
                .align_y(Alignment::Center)
                .into(),
            );
        }
        Some(column::with_children(parts).spacing(6).into())
    }
}

/// The miniature gets the same page marker as the desktop. At this scale
/// the card moves as a whole and the larger inspector operates the pages.
pub(in crate::settings) fn thumbnail<'a>(
    widget: Widget,
    size: [f32; 2],
    scale: f32,
    config: &Config,
    pages: Option<&[Widget]>,
) -> Element<'a, super::super::Message> {
    use crate::settings::view::profiles::card;
    let Some(pages) = pages.filter(|p| p.len() >= 2) else {
        return card(widget, size, config, scale);
    };
    let style = config.surface_palette();
    let strip = (groups::STRIP * scale).min(size[1]);
    let body = card(widget, [size[0], (size[1] - strip).max(1.)], config, scale);
    let index = pages.iter().position(|&w| w == widget).unwrap_or_default();
    // Keep the page marker readable on small laptop previews.
    let marker_scale = scale.max(0.36).min(size[0] / 120.);
    let indicator: Element<'a, super::super::Message> = if pages.len() <= 7 {
        row::with_children(
            pages
                .iter()
                .map(|&w| {
                    let active = w == widget;
                    line(
                        (if active { 15. } else { 6. }) * marker_scale,
                        6. * marker_scale,
                        if active { style.accent } else { style.muted },
                    )
                })
                .collect::<Vec<_>>(),
        )
        .spacing(6. * marker_scale)
        .align_y(Alignment::Center)
        .into()
    } else {
        label(
            format!("{} / {}", index + 1, pages.len()),
            13. * scale,
            style.foreground,
        )
    };
    let switcher = container(indicator)
        .padding([0., 18. * scale])
        .center_y(28. * scale)
        .class(cosmic::theme::Container::custom(move |_| {
            cosmic::iced::widget::container::Style {
                background: Some(Background::Color(Color {
                    a: 1.,
                    ..style.background
                })),
                border: Border {
                    radius: 14.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        }));
    column::with_children(vec![
        body,
        container(switcher).center_x(size[0]).center_y(strip).into(),
    ])
    .width(size[0])
    .height(size[1])
    .into()
}

pub(super) fn drop_hint<'a>(
    width: f32,
    height: f32,
    accent: Color,
) -> Element<'a, super::super::Message> {
    let badge = container(label(
        if width >= 128. {
            "Release to stack"
        } else {
            "Stack"
        },
        12.,
        Color::WHITE,
    ))
    .padding([5., 8.])
    .class(cosmic::theme::Container::custom(move |_| {
        cosmic::iced::widget::container::Style {
            background: Some(Background::Color(Color::from_rgb(0.095, 0.10, 0.13))),
            border: Border {
                radius: 8.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }));
    container(badge)
        .id("canvas-stack-drop")
        .center_x(width)
        .center_y(height)
        .class(cosmic::theme::Container::custom(move |_| {
            cosmic::iced::widget::container::Style {
                background: Some(Background::Color(Color { a: 0.23, ..accent })),
                border: Border {
                    color: accent,
                    width: 2.,
                    radius: 7.into(),
                },
                ..Default::default()
            }
        }))
        .into()
}
