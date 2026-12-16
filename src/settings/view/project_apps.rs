use super::*;
use crate::project_command::Launcher;

fn launcher_name(launchers: &[Launcher], command: &str) -> &'static str {
    launchers
        .iter()
        .find(|app| app.command == command)
        .map_or("Custom command", |app| app.name)
}

fn short_path(path: &str) -> String {
    if let Some(home) = dirs::home_dir()
        && let Ok(relative) = std::path::Path::new(path).strip_prefix(home)
    {
        return format!("~/{}", relative.display());
    }
    path.to_owned()
}

impl Settings {
    pub(super) fn project_app_group<'a>(
        &self,
        fields: Vec<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        container(group(Some("Open with"), fields))
            .id(cosmic::widget::Id::new("project-open-with"))
            .into()
    }

    pub(super) fn project_app_header<'a>(
        &'a self,
        launchers: &[Launcher],
    ) -> Vec<Element<'a, Message>> {
        let default = launcher_name(launchers, &self.config.project_open_command);
        let Some(browser) = &self.project_apps else {
            let count = self.config.project_open_commands.len();
            let summary = match count {
                0 => "Default for all projects".to_string(),
                1 => "Default · 1 exception".into(),
                n => format!("Default · {n} exceptions"),
            };
            return vec![split(
                label(summary, CAPTION, MUTED),
                button::text("Per-project apps")
                    .id(cosmic::widget::Id::new("project-apps"))
                    .on_press_maybe(
                        self.project_command_input
                            .is_none()
                            .then_some(Message::BrowseProjectApps),
                    )
                    .into(),
            )];
        };
        let mut projects = browser.choices(&self.config);
        if let Some(key) = self.selected_project() {
            let project = projects.iter().find(|project| project.repository_id == key);
            let name = project.map_or(key, |p| &p.title);
            let path = short_path(project.map_or(key, |p| &p.path));
            let inherited = !self.config.project_open_commands.contains_key(key);
            let status = if inherited {
                format!("Uses default · {default}")
            } else {
                format!("Default · {default}")
            };
            let mut fields = vec![split(
                detail_state(name, path),
                button::text("All projects")
                    .id(cosmic::widget::Id::new("project-list-back"))
                    .on_press(Message::ProjectAppsBack)
                    .into(),
            )];
            let status = label(status, CAPTION, MUTED);
            fields.push(if inherited {
                status
            } else {
                split(
                    status,
                    button::text("Use default")
                        .id(cosmic::widget::Id::new("project-use-default"))
                        .on_press(Message::ResetProjectApp)
                        .into(),
                )
            });
            return fields;
        }
        let mut fields = vec![split(
            detail_state("Per-project apps", format!("Default · {default}")),
            button::text("Done")
                .id(cosmic::widget::Id::new("project-apps-done"))
                .on_press(Message::ProjectAppsBack)
                .into(),
        )];
        if browser.loading {
            fields.push(label("Finding projects…", BODY, MUTED));
            return fields;
        }
        if browser.failed || projects.is_empty() {
            let hint = if self.config.project_roots.is_empty() {
                "Choose a folder that contains Git projects."
            } else if browser.failed {
                "Couldn’t load projects. Check your folders and try again."
            } else {
                "No Git projects found in these folders."
            };
            let action = if self.config.project_roots.is_empty() {
                button::standard("Choose folder").on_press(Message::BrowseFolder)
            } else {
                button::standard("Try again").on_press(Message::BrowseProjectApps)
            };
            fields.push(split(label(hint, BODY, MUTED), action.into()));
        }
        let searchable = projects.len() > 5 || !browser.filter.is_empty();
        let filter = browser.filter.trim().to_lowercase();
        if !filter.is_empty() {
            projects.retain(|project| {
                project.title.to_lowercase().contains(&filter)
                    || project.path.to_lowercase().contains(&filter)
            });
        }
        if searchable {
            let mut search = text_input("Find a project or folder", &browser.filter)
                .id(cosmic::widget::Id::new("project-app-filter"))
                .on_input(Message::FilterProjectApps)
                .width(Length::Fill);
            if let [only] = projects.as_slice() {
                let key = only.repository_id.clone();
                search = search.on_submit(move |_| Message::EditProjectApp(key.clone()));
            }
            fields.push(search.into());
        }
        if projects.is_empty() && !filter.is_empty() {
            fields.push(label("No matching projects", BODY, MUTED));
        }
        for project in projects {
            let key = project.repository_id;
            let choice = self.config.project_open_commands.get(&key);
            let action = choice.map_or(default, |cmd| launcher_name(launchers, cmd));
            let ink = if choice.is_some() {
                self.settings_accent()
            } else {
                MUTED
            };
            let path = short_path(&project.path);
            let row = row::with_children(vec![
                icon::from_name("folder-symbolic").size(18).icon().into(),
                container(detail_state(project.title.clone(), path.clone()))
                    .width(Length::Fill)
                    .into(),
                label(
                    if choice.is_some() {
                        action.to_owned()
                    } else {
                        format!("Default · {action}")
                    },
                    CAPTION,
                    ink,
                ),
                icon::from_name("go-next-symbolic").size(14).icon().into(),
            ])
            .spacing(8)
            .align_y(Alignment::Center);
            fields.push(
                button::custom(row)
                    .name(format!(
                        "Choose app for {}, {path}. Currently {action}",
                        project.title
                    ))
                    .id(cosmic::widget::Id::new(format!("project-app-{key}")))
                    .width(Length::Fill)
                    .padding([6, 4])
                    .class(cosmic::theme::Button::Text)
                    .on_press(Message::EditProjectApp(key))
                    .into(),
            );
        }
        fields
    }
}
