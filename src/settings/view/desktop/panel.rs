//! Matching visual choices for the dock and panel. The editor retains the
//! actual native values, including shapes Halcyon cannot currently install.
use super::*;
use crate::settings::desktop::PanelStyle;

const PICTURE_HEIGHT: f32 = 46.;

/// Keep the two sets of pictures level even if only one has a link.
fn heading<'a>(title: &'static str, action: Option<Element<'a, Message>>) -> Element<'a, Message> {
    let title = label(title, 14., FG);
    let content = match action {
        Some(action) => {
            row::with_children(vec![container(title).width(Length::Fill).into(), action])
                .align_y(Alignment::Center)
                .into()
        }
        None => title,
    };
    container(content).center_y(30.).into()
}

impl Settings {
    // On a short, narrow window the check goes on the picture. Adding
    // it to the caption would wrap "Full width" and move the next row.
    fn bar_tile<'a>(
        &self,
        title: &str,
        id: &'static str,
        selected: bool,
        message: Message,
        picture: Element<'a, Message>,
    ) -> Element<'a, Message> {
        if !self.compact_bar_choices() {
            return choices::tile(title, id, selected, Some(message), picture, Length::Fill);
        }
        let mark = container(choices::picked(selected))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::End)
            .align_y(Alignment::End);
        let body = column::with_children(vec![
            layered::illustrated(picture, mark.into(), PICTURE_HEIGHT),
            container(label(title, 12., FG))
                .center_x(Length::Fill)
                .into(),
        ])
        .spacing(4);
        choices::picture_button(
            title,
            id,
            selected,
            Some(message),
            body.into(),
            Length::Fill,
        )
    }

    /// A short window can end just below the pictures. If the shape was
    /// saved but the desktop still has the standard bar, explain it here.
    /// Opening setup only shows the next step. It never switches the panel.
    fn islands_shape_hint(&self, selected: bool, installed: bool) -> Element<'_, Message> {
        use super::host::Host;
        if !installed {
            return if selected {
                label("Islands · not installed", 12., WARN)
            } else {
                label("Choose Islands to set up floating groups.", 12., MUTED)
            };
        }
        let title = match (selected, self.panel_host()) {
            (false, _) | (_, Host::Running | Host::Checking) => {
                return label("Islands split the bar into floating groups.", 12., MUTED);
            }
            (_, Host::Switching) => return label("Preparing the panel…", 12., MUTED),
            (_, Host::SignIn) => {
                return label(
                    if self.can_switch_panel() {
                        "Islands is ready. Switch to it above to see this."
                    } else {
                        "Sign out and back in to see this."
                    },
                    12.,
                    MUTED,
                );
            }
            (_, Host::Restoring) => {
                return label("Your Islands layout will stay saved.", 12., MUTED);
            }
            (_, Host::Switch) => "Islands off · Set up panel…",
            (_, Host::Stopped) => "Islands stopped · View details…",
            (_, Host::Failed(_)) => "Setup failed · View details…",
            (_, Host::Unavailable(_)) => "Islands unavailable · View details…",
        };
        button::custom(
            row::with_children(vec![
                icon::from_name("dialog-information-symbolic")
                    .size(14)
                    .icon()
                    .into(),
                text::body(title).size(12.).line_height(1.25).into(),
            ])
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .id("native-islands-status".into())
        .name(title)
        .class(cosmic::theme::Button::Text)
        .padding([2, 0])
        .on_press(Message::SearchResult(
            crate::settings::navigation::ISLANDS_PANEL,
        ))
        .into()
    }

    pub(super) fn bar_edge(&self, draft: &PanelDraft) -> Element<'_, Message> {
        let anchor = draft.anchor();
        let edges = Anchor::ALL.map(|edge| {
            let id = match edge {
                Anchor::Left => "native-edge-left",
                Anchor::Right => "native-edge-right",
                Anchor::Top => "native-edge-top",
                Anchor::Bottom => "native-edge-bottom",
            };
            let selected = anchor.known() == Some(&edge);
            let diagram = choices::edge(edge, selected);
            self.bar_tile(
                edge.title(),
                id,
                selected,
                edit(Edit::Anchor(edge)),
                container(diagram)
                    .center_x(Length::Fill)
                    .center_y(PICTURE_HEIGHT)
                    .into(),
            )
        });
        let mut parts = vec![
            heading("Screen edge", None),
            row::with_children(edges).spacing(6).into(),
            label(restarts(draft.kind()), 12., MUTED),
        ];
        if let Setting::Unsupported(raw) = anchor {
            parts.push(kept(&raw));
        }
        container(column::with_children(parts).spacing(5))
            .max_width(510.)
            .width(Length::Fill)
            .into()
    }

    pub(super) fn panel_style(&self, draft: &PanelDraft) -> Element<'_, Message> {
        let layout = draft.islands();
        let islands = layout.known().is_some_and(|s| s.enabled);
        let extend = draft.extend().known().copied();
        let current = miniature::Bar::current(self, draft);
        let option = |title, id, shape, selected| {
            self.bar_tile(
                title,
                id,
                selected,
                edit(Edit::PanelStyle(shape)),
                current.picture(self, shape, PICTURE_HEIGHT),
            )
        };
        let mut options = vec![
            option(
                "Compact",
                "native-shape-compact",
                PanelStyle::Compact,
                !islands && extend == Some(false),
            ),
            option(
                if current.edge.horizontal() {
                    "Full width"
                } else {
                    "Full height"
                },
                "native-shape-full",
                PanelStyle::FullWidth,
                !islands && extend == Some(true),
            ),
        ];
        let installed = self.desktop.islands.installation.installed();
        if layout.known().is_some() {
            if installed {
                options.push(option(
                    "Islands",
                    "native-islands-style",
                    PanelStyle::Islands,
                    islands,
                ));
            } else {
                // The preview stays discoverable on a fresh installation.
                // Open setup instead of writing a setting the stock bar ignores.
                options.push(self.bar_tile(
                    "Islands…",
                    "native-islands-setup",
                    islands,
                    Message::SearchResult(crate::settings::navigation::ISLANDS_PANEL),
                    current.picture(self, PanelStyle::Islands, PICTURE_HEIGHT),
                ));
            }
        }
        let action = (draft.kind() == PanelKind::Panel).then(|| {
            button::text(if self.compact_bar_choices() {
                "Activity Island"
            } else {
                "Activity Island settings"
            })
            .on_press(Message::Page(Page::ActivityIsland))
            .into()
        });
        let mut shape = vec![
            heading("Shape", action),
            row::with_children(options).spacing(6).into(),
        ];
        if layout.known().is_some() {
            shape.push(self.islands_shape_hint(islands, installed));
        }
        if let Setting::Unsupported(raw) = draft.extend()
            && !islands
        {
            shape.push(kept(&raw));
        }
        self.search_target(
            "bar-shape",
            container(column::with_children(shape).spacing(5))
                .max_width(510.)
                .width(Length::Fill)
                .into(),
        )
    }
}
