use super::*;
use crate::widgets::desk::{Shortcut, Target};

mod grid;

impl Pane<'_> {
    pub(super) fn launcher(&self) -> Card {
        let w = Widget::QuickLaunch;
        let p = self.p;
        let launch = &self.config.quick_launch;
        let count = launch.items.len();
        let strip = self.h < 92.;
        if count == 0 {
            if self.h < 112. {
                let choose = chip(
                    Some("list-add-symbolic"),
                    "Choose shortcuts",
                    Some(Action::Settings(w)),
                    p,
                    true,
                );
                return container(identified(choose, "quick_launch-action"))
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .into();
            }
            return self.setup(
                w,
                "Pin the apps, folders and links you reach for.",
                "Choose shortcuts",
            );
        }
        let problem = self.state.launch_problem;
        let budget = self.h - if problem.is_some() { 19. } else { 0. };
        let labels = launch.show_labels && !strip && budget >= 87.;
        let rows = ((budget - 32.) / if labels { 55. } else { 43. })
            .floor()
            .max(1.) as usize;
        let minimum = if strip {
            40.
        } else if labels {
            66.
        } else {
            53.
        };
        let columns = (self.w / minimum).floor().clamp(2., 12.) as usize;
        let columns = if strip && count > columns {
            ((self.w - 61.) / minimum).floor().max(1.) as usize
        } else {
            columns
        };
        let (range, page) = self.page(w, count, columns * rows);
        let grid_w = self.w - if strip && page.is_some() { 61. } else { 0. };
        let grid_h = if strip { budget } else { budget - 32. };
        let rows = range.len().div_ceil(columns);
        // A full page stays in the same slots on the last, shorter page.
        let cols = columns.min(count.div_ceil(rows)).max(1);
        let cell_w = grid_w / cols as f32;
        let cell_h = (grid_h / rows as f32).min(if labels { 106. } else { 80. });
        let size = (cell_h - if labels { 28. } else { 8. })
            .min(cell_w - 8.)
            .clamp(18., if strip { 34. } else { 42. }) as u16;
        let items = &launch.items[range.clone()];
        let children = items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let mut parts = vec![shortcut_icon(item, size)];
                if labels {
                    parts.push(
                        container(line(&item.name, 12., p.foreground))
                            .max_width(cell_w - 6.)
                            .clip(true)
                            .into(),
                    );
                }
                let content = column::with_children(parts)
                    .spacing(if cell_h >= 68. { 6 } else { 3 })
                    .align_x(Alignment::Center);
                let button = cosmic::widget::button::custom(
                    container(content)
                        .center_x(cell_w)
                        .center_y(cell_h)
                        .clip(true),
                )
                .name(item.name.clone())
                .padding(0)
                .class(choice_button(
                    p,
                    13.,
                    self.state.editing_shortcut == Some(range.start + index),
                ))
                .on_press(Action::Launch(item.clone()));
                let button = if labels && item.name.chars().count() as f32 * 7. < cell_w - 6. {
                    button.into()
                } else {
                    crate::tip::widget_tip(button, &item.name)
                };
                identified(button, format!("quick_launch-{}", range.start + index))
            })
            .collect();
        let grid = grid::shortcuts(
            items,
            children,
            cols,
            [cell_w, cell_h],
            p,
            self.config.material_motion,
        );
        let grid = container(grid).center_y(grid_h).width(grid_w).into();
        let mut body = if strip {
            let mut parts = vec![grid];
            parts.extend(page);
            vec![across(parts, 4)]
        } else {
            let title = if count == 1 {
                "1 shortcut".to_owned()
            } else {
                format!("{count} shortcuts")
            };
            let idle = self.heading("Quick Launch", vec![line(title, 12., p.muted)]);
            let edit = identified(
                quiet_tool(
                    "edit-symbolic",
                    "Edit shortcuts",
                    Action::Settings(w),
                    p.accent,
                ),
                "quick_launch-add",
            );
            let mut actions: Vec<_> = page.into_iter().collect();
            actions.push(edit);
            let header =
                |content: Card| -> Card { container(content).padding([0, 5]).center_y(28.).into() };
            vec![
                reveal(header(idle), header(self.heading("Quick Launch", actions))),
                grid,
            ]
        };
        if let Some(message) = problem {
            body.push(line(message, 12., warning()));
        }
        down(body, 4)
    }
}

/// Keep an app's chosen icon. For generic launchers, first try its actual
/// desktop ID so Files, the terminal and browser retain their own artwork.
fn shortcut_icon(item: &Shortcut, size: u16) -> Card {
    let mut primary = item.icon();
    let mut fallback = Vec::new();
    if let Target::App { id, .. } = &item.target {
        let id = id.trim_end_matches(".desktop");
        if matches!(
            primary,
            "application-x-executable"
                | "system-file-manager"
                | "web-browser"
                | "utilities-terminal"
                | "accessories-text-editor"
                | "folder-pictures"
                | "folder-music"
        ) {
            fallback.push(primary.to_owned().into());
            primary = id;
        } else if id != primary {
            fallback.push(id.to_owned().into());
        }
    }
    if matches!(item.target, Target::Folder { .. }) {
        fallback.push(primary.to_owned().into());
        primary = "folder-blue";
    }
    fallback.push("application-x-executable".into());
    icon::from_name(primary.to_owned())
        .fallback(Some(icon::IconFallback::Names(fallback)))
        .size(size)
        .icon()
        .into()
}
