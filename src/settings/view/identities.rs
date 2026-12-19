//! Workspace previews draw the layout and color palette only. They never
//! render notes, filenames, clipboard contents or other personal readings.
use super::*;
use crate::config::workspaces::{Edit, Identity, LIMIT, Role};
use crate::desktop_theme::Family;
use cosmic::iced::{Point, Rectangle, Size, mouse, widget::canvas};

struct Miniature {
    cards: Vec<[f32; 4]>,
    ink: Color,
    fill: Color,
    accent: Color,
}

impl canvas::Program<Message, cosmic::Theme> for Miniature {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &cosmic::Renderer,
        _: &cosmic::Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let (width, height) = ((bounds.width - 12.).max(1.), (bounds.height - 14.).max(1.));
        let mut block = |x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color| {
            let path =
                canvas::Path::rounded_rectangle(Point::new(x, y), Size::new(w, h), radius.into());
            frame.fill(&path, color);
        };
        for &[x, y, w, h] in &self.cards {
            let (w, h) = (
                (w * width).clamp(10., width.max(10.)),
                (h * height).clamp(6., height.max(6.)),
            );
            let x = 6. + (x * width).min(width - w).max(0.);
            let y = 5. + (y * height).min(height - h).max(0.);
            block(x, y, w, h, 2.4, self.fill);
            block(x + 2.5, y + 2.2, (w * 0.56).max(2.), 1.6, 0.8, self.accent);
            if h > 10. {
                block(
                    x + 2.5,
                    y + 5.8,
                    w - 5.,
                    1.1,
                    0.55,
                    self.ink.scale_alpha(0.52),
                );
            }
        }
        let bar = (width * 0.38).clamp(28., 56.);
        block(
            (bounds.width - bar) / 2.,
            bounds.height - 7.,
            bar,
            4.,
            2.,
            self.fill,
        );
        for i in 0..5 {
            block(
                bounds.width * 0.5 + (i as f32 - 2.) * 4.8 - 1.,
                bounds.height - 6.,
                2.,
                2.,
                1.,
                self.ink,
            );
        }
        vec![frame.into_geometry()]
    }
}

impl Settings {
    fn identity_tile(
        &self,
        role: Role,
        item: &Identity,
        current: Option<u8>,
    ) -> Element<'_, Message> {
        let selected = self.workspace_role == role;
        let active = current == Some(item.number);
        let accent = self.settings_accent();
        let projected = self
            .config
            .clone()
            .for_workspace(self.config.workspace_identities.scope(item.number));
        let family = projected.moment_appearance().family.unwrap_or(Family::Soft);
        let (a, b) = family.wallpaper();
        let mut snapshot = crate::layout_state::public_preview(&projected);
        crate::settings::placement::stacks::project(&mut snapshot, &projected.widget_stacks, |w| {
            projected.widget_visible(w)
        });
        let [width, height] = snapshot.screen;
        let cards = snapshot
            .widgets
            .iter()
            .filter(|g| Widget::parse(&g.key).is_some_and(|w| projected.widget_visible(w)))
            .map(|g| {
                [
                    g.position[0] / width,
                    g.position[1] / height,
                    g.size[0] / width,
                    g.size[1] / height,
                ]
            })
            .collect();
        let palette = projected.surface_palette();
        let sample = Miniature {
            cards,
            ink: palette.foreground,
            fill: Color {
                a: 0.96,
                ..palette.background
            },
            accent: palette.accent,
        };
        let miniature = container(canvas(sample).width(Length::Fill).height(68.))
            .width(Length::Fill)
            .class(cosmic::theme::Container::custom(move |_| {
                cosmic::iced::widget::container::Style {
                    background: Some(Background::Gradient(
                        cosmic::iced::gradient::Linear::new(2.4)
                            .add_stop(0., Color::from_rgb8(a[0], a[1], a[2]))
                            .add_stop(1., Color::from_rgb8(b[0], b[1], b[2]))
                            .into(),
                    )),
                    border: Border {
                        radius: 7.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            }));
        let summary = if !item.show_widgets {
            "Widgets off"
        } else {
            item.family.map_or("Desktop style", Family::title)
        };
        let title = format!("{} · {}", item.number, role.title());
        let header = row::with_children(vec![
            label(title.clone(), 14., if selected { accent } else { FG }),
            cosmic::widget::space().width(Length::Fill).into(),
            label(if active { "Now" } else { "" }, 12., accent),
        ])
        .align_y(Alignment::Center);
        button::custom(
            column::with_children(vec![
                miniature.into(),
                header.into(),
                label(summary, 12., MUTED),
            ])
            .spacing(5),
        )
        .id(cosmic::widget::Id::new(format!("identity-{}", role.key())))
        .name(format!("Workspace {title}, {summary}"))
        .padding(8)
        .width(Length::Fill)
        .class(profiles::tile_style(selected, accent))
        .selected(selected)
        .on_press(Message::SelectIdentity(role))
        .into()
    }

    pub(in crate::settings) fn identity_controls(&self) -> Element<'_, Message> {
        let prefs = &self.config.workspace_identities;
        let current = self.workspace_frame.current(&self.config, &self.displays);
        let mut rows = vec![field(
            Some("Workspace identities".into()),
            Some(prefs.enabled),
            detail_state(
                "Workspace identities",
                "Give each workspace its own widget layout and style.",
            ),
            toggler(prefs.enabled)
                .on_toggle(|on| Message::Identity(Edit::Enabled(on)))
                .into(),
        )];
        if prefs.enabled
            && let Some(entry) = prefs.entries.get(&self.workspace_role)
        {
            let role = self.workspace_role;
            let tiles: Vec<_> = Role::ALL
                .into_iter()
                .filter_map(|r| Some(self.identity_tile(r, prefs.entries.get(&r)?, current)))
                .collect();
            let cards = if self.content_width() >= 510. {
                row::with_children(tiles).spacing(8).into()
            } else {
                column::with_children(tiles).spacing(6).into()
            };
            rows.push(cards);
            let numbers = (1..=LIMIT)
                .map(|number| {
                    prefs.scope(number).map_or_else(
                        || format!("Workspace {number}"),
                        |s| format!("{number} · {}", s.role.title()),
                    )
                })
                .collect::<Vec<_>>();
            let number = cosmic::widget::dropdown(
                numbers,
                Some(usize::from(entry.number.saturating_sub(1))),
                move |i| Message::Identity(Edit::Assign(role, i as u8 + 1)),
            );
            let families = std::iter::once("Follow desktop")
                .chain(Family::ALL.map(Family::title))
                .collect::<Vec<_>>();
            let family = cosmic::widget::dropdown(
                families,
                Some(
                    entry
                        .family
                        .and_then(|f| Family::ALL.iter().position(|choice| *choice == f))
                        .map_or(0, |i| i + 1),
                ),
                move |i| {
                    Message::Identity(Edit::Family(
                        role,
                        i.checked_sub(1).and_then(|i| Family::ALL.get(i).copied()),
                    ))
                },
            );
            rows.push(adaptive::columns(
                column::with_children(vec![
                    label(format!("{} workspace", role.title()), 14., FG),
                    number.into(),
                ])
                .spacing(5)
                .into(),
                column::with_children(vec![label("Widget style", 14., FG), family.into()])
                    .spacing(5)
                    .into(),
                [195., 195.],
                false,
            ));
            let visible = entry.show_widgets;
            rows.push(field(
                Some("Show widgets on this workspace".into()),
                Some(visible),
                detail_state(
                    "Show widgets",
                    if visible {
                        "Arrange changes only this workspace."
                    } else {
                        "Your saved layout stays here while widgets are off."
                    },
                ),
                toggler(visible)
                    .on_toggle(move |on| Message::Identity(Edit::Show(role, on)))
                    .into(),
            ));
            if visible {
                let mut actions = vec![
                    button::text("Copy default layout")
                        .id("identity-copy".into())
                        .on_press(Message::Identity(Edit::Capture(role)))
                        .into(),
                ];
                if current == Some(entry.number)
                    && !self.widgets_stopped()
                    && desktop_arrange_available(&self.config)
                {
                    actions.push(
                        button::suggested(format!("Arrange {}", role.title()))
                            .id("identity-arrange".into())
                            .on_press(Message::ArrangeIdentity(role))
                            .into(),
                    );
                }
                let status = match current {
                    None => "Waiting for workspace information from the widget display.".to_owned(),
                    Some(_) if !self.config.widgets_visible => {
                        "All widgets are hidden in Settings.".into()
                    }
                    Some(_) if self.widgets_stopped() => {
                        "Start the widget service to arrange this layout.".into()
                    }
                    Some(n) if n == entry.number => {
                        format!("Workspace {n} is active. Other layouts stay unchanged.")
                    }
                    Some(_) => format!(
                        "Switch to workspace {} to arrange {}.",
                        entry.number,
                        role.title()
                    ),
                };
                rows.push(
                    column::with_children(vec![
                        label(status, 12., MUTED),
                        row::with_children(actions)
                            .spacing(6)
                            .align_y(Alignment::Center)
                            .wrap()
                            .into(),
                    ])
                    .spacing(6)
                    .into(),
                );
            }
            rows.push(label("Choosing a number already in use swaps the two identities. Other workspaces use your default desktop.",12.,MUTED));
        }
        container(group(None, rows))
            .id("workspace-identities")
            .into()
    }
}
