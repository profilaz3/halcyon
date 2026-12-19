//! Workspaces subpage: a small diagram of the orientation and display mode,
//! then Navigation, Multiple displays and Overview.
use super::desktop::{ERROR, WARN, banner, conflict_banner, kept};
use super::system_appearance::fill;
use super::windows::{recovery_banner, store_pill};
use super::*;
use crate::desktop::panels::Setting;
use crate::desktop::workspaces::{TypingAction, WorkspaceConfig, WorkspaceLayout, WorkspaceMode};
use crate::settings::workspaces::Message as Edit;

fn edit(message: Edit) -> Message {
    Message::Workspaces(message)
}

fn choice<'a, T: PartialEq + Copy>(
    current: Option<T>,
    options: &[(&'static str, T)],
    message: impl Fn(T) -> Edit,
    accent: Color,
) -> Element<'a, Message> {
    segmented(
        options
            .iter()
            .map(|(title, value)| {
                (
                    title.to_string(),
                    current == Some(*value),
                    current.is_some().then(|| edit(message(*value))),
                )
            })
            .collect(),
        accent,
    )
}

impl Settings {
    pub(super) fn workspaces_page(&self) -> Element<'_, Message> {
        self.workspaces_section(false)
    }

    /// Windows embeds the workspace choices below window controls.
    pub(super) fn workspaces_section(&self, embedded: bool) -> Element<'_, Message> {
        let accent = self.settings_accent();
        let editor = &self.workspaces;
        let mut items: Vec<Element<'_, Message>> = Vec::new();
        if let Some(error) = editor.unavailable() {
            items.push(split(
                heading("Workspaces", ""),
                store_pill(editor.store(), accent),
            ));
            items.push(banner(
                format!("Workspace settings are unavailable. {error}"),
                ERROR,
                Vec::new(),
            ));
            items.push(self.identity_controls());
            return column::with_children(items).spacing(14).into();
        }
        let Some(draft) = editor.draft() else {
            items.push(split(
                heading("Workspaces", ""),
                store_pill(editor.store(), accent),
            ));
            items.push(label("Reading workspace settings…", 12., MUTED));
            items.push(self.identity_controls());
            return column::with_children(items).spacing(14).into();
        };
        let config = draft.config();
        let known = config.known().copied();
        if !embedded {
            items.push(split(
                heading("Workspaces", ""),
                store_pill(editor.store(), accent),
            ));
            let height = (self.window.height * 0.15).clamp(76., 104.);
            items.push(
                container(workspace_diagram(known.unwrap_or_default(), accent, height))
                    .max_width(520)
                    .width(Length::Fill)
                    .into(),
            );
        }
        // Embedded under Windows, which already shows the same journal.
        let shown_above = embedded && self.windows.recovery().is_some();
        if !shown_above
            && let Some(banner) = recovery_banner(
                editor.recovery(),
                editor.writable(),
                edit(Edit::Recover),
                edit(Edit::KeepRecovery),
            )
        {
            items.push(banner);
        }
        if !draft.conflicts().is_empty() {
            items.push(conflict_banner(
                crate::settings::system_appearance::describe(draft.conflicts()),
                edit(Edit::UseCurrent),
                edit(Edit::KeepMine),
            ));
        }
        if let Setting::Unsupported(raw) = &config {
            items.push(banner(
                "Halcyon doesn’t recognize some workspace settings. They’re unchanged and read-only.",
                WARN,
                vec![kept(raw)],
            ));
        }
        let wrap: Element<'_, Message> = match draft.config() {
            Setting::Known(config) => toggler(config.workspace_wraparound)
                .on_toggle(|on| edit(Edit::Wraparound(on)))
                .into(),
            Setting::Unsupported(_) => text::body("").into(),
        };
        // On the combined Windows page there is no separate workspace
        // preview. Let the two controls explain direction and linking.
        let layout = known.map(|config| config.workspace_layout);
        let direction = [
            ("Vertical", "workspace-vertical", WorkspaceLayout::Vertical),
            (
                "Horizontal",
                "workspace-horizontal",
                WorkspaceLayout::Horizontal,
            ),
        ]
        .map(|(name, id, value)| {
            let strip = workspace_strip(value, 1, false, accent, true);
            choices::tile(
                name,
                id,
                layout == Some(value),
                known.map(|_| edit(Edit::Layout(value))),
                container(strip).center_x(Length::Fill).center_y(58.).into(),
                Length::Fill,
            )
        });
        let mode = known.map(|config| config.workspace_mode);
        let displays = [
            (
                "Per display",
                "workspace-per-display",
                WorkspaceMode::OutputBound,
            ),
            ("All together", "workspace-together", WorkspaceMode::Global),
        ]
        .map(|(name, id, value)| {
            let example = WorkspaceConfig {
                workspace_mode: value,
                workspace_wraparound: false,
                ..known.unwrap_or_default()
            };
            choices::tile(
                name,
                id,
                mode == Some(value),
                known.map(|_| edit(Edit::Mode(value))),
                workspace_diagram(example, accent, 58.),
                Length::Fill,
            )
        });
        let column = |title, description, options: [Element<'static, Message>; 2]| {
            column::with_children(vec![
                detail(title, description),
                row::with_children(options).spacing(6).into(),
            ])
            .spacing(6)
            .into()
        };
        items.push(group(
            Some("Workspaces"),
            vec![
                adaptive::columns(
                    column("Direction", "How workspaces are lined up", direction),
                    column(
                        "Switch workspaces",
                        "Switch each display on its own or move all displays together.",
                        displays,
                    ),
                    [300., 300.],
                    false,
                ),
                group_row(
                    "Wrap around",
                    "Going past the last workspace returns to the first",
                    wrap,
                ),
            ],
        ));
        items.push(self.identity_controls());
        // The overview is its own thing, not a workspace setting.
        items.push(group(
            Some("Overview"),
            vec![group_row(
                "When you start typing",
                "In the workspace overview",
                choice(
                    known.map(|config| config.action_on_typing),
                    &[
                        ("Nothing", TypingAction::None),
                        ("Search apps", TypingAction::OpenApplications),
                        ("Run a command", TypingAction::OpenLauncher),
                    ],
                    Edit::Typing,
                    accent,
                ),
            )],
        ));
        column::with_children(items).spacing(16).into()
    }
}

fn workspace_strip<'a>(
    layout: WorkspaceLayout,
    active: usize,
    wrap: bool,
    accent: Color,
    large: bool,
) -> Element<'a, Message> {
    let vertical = layout == WorkspaceLayout::Vertical;
    let thumb = |current: bool| -> Element<'a, Message> {
        let (w, h) = match (large, vertical) {
            (true, true) => (28., 15.),
            (true, false) => (28., 18.),
            (false, true) => (16., 10.),
            (false, false) => (14., 9.),
        };
        container(cosmic::widget::space())
            .width(w)
            .height(h)
            .class(cosmic::theme::Container::custom(move |theme| {
                let ink = if current {
                    accent
                } else {
                    theme.cosmic().on_bg_color().into()
                };
                cosmic::iced::widget::container::Style {
                    background: Some(
                        Color {
                            a: if current { 0.46 } else { 0.09 },
                            ..ink
                        }
                        .into(),
                    ),
                    border: Border {
                        color: Color {
                            a: if current || theme.theme_type.is_high_contrast() {
                                1.
                            } else {
                                0.46
                            },
                            ..ink
                        },
                        width: if large { 1.4 } else { 1. },
                        radius: if large { 4. } else { 2. }.into(),
                    },
                    ..Default::default()
                }
            }))
            .into()
    };
    let mut parts: Vec<_> = (0..3).map(|i| thumb(i == active)).collect();
    if wrap {
        parts.push(label("↻", 10., MUTED));
    }
    if vertical {
        column::with_children(parts)
            .spacing(3)
            .align_x(Alignment::Center)
            .into()
    } else {
        row::with_children(parts)
            .spacing(3)
            .align_y(Alignment::Center)
            .into()
    }
}

/// Two displays and their workspaces: a strip beside (vertical) or below
/// (horizontal) each display, or one strip shared by both. No titles or
/// window contents; the number of workspaces is only illustrative.
fn workspace_diagram<'a>(
    config: WorkspaceConfig,
    accent: Color,
    height: f32,
) -> Element<'a, Message> {
    let vertical = config.workspace_layout == WorkspaceLayout::Vertical;
    let display = |name: &'static str| -> Element<'a, Message> {
        fill(
            container(label(name, 10., MUTED))
                .center(Length::Fill)
                .into(),
            BASE,
            LINE,
            1.,
            4.,
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    };
    let with_strip = |screen: Element<'a, Message>, active| -> Element<'a, Message> {
        let strip = workspace_strip(
            config.workspace_layout,
            active,
            config.workspace_wraparound,
            accent,
            false,
        );
        if vertical {
            row::with_children(vec![strip, screen])
                .spacing(5)
                .align_y(Alignment::Center)
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else {
            column::with_children(vec![screen, strip])
                .spacing(5)
                .align_x(Alignment::Center)
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        }
    };
    let content: Element<'a, Message> = match config.workspace_mode {
        WorkspaceMode::OutputBound => row::with_children(vec![
            with_strip(display("1"), 0),
            with_strip(display("2"), 1),
        ])
        .spacing(10)
        .into(),
        WorkspaceMode::Global => with_strip(
            row::with_children(vec![display("1"), display("2")])
                .spacing(6)
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
            0,
        ),
    };
    fill(content, Color { a: 0.4, ..BASE }, LINE, 1., 8.)
        .padding(8)
        .width(Length::Fill)
        .height(height)
        .into()
}
