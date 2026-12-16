//! Per-repository launcher choices. The project list is read only on request.
use super::{Message, Settings, navigation};
use crate::config::Config;
use crate::data::ProjectIdentity;
use cosmic::app::Task;
use std::path::Path;
use std::time::Instant;

#[derive(Debug)]
pub(super) struct Browser {
    pub(super) request: Instant,
    pub projects: Vec<ProjectIdentity>,
    pub selected: Option<String>,
    pub filter: String,
    pub loading: bool,
    pub failed: bool,
}

fn display_path(key: &str) -> &str {
    key.strip_suffix("/.git").unwrap_or(key)
}

impl Browser {
    pub fn choices(&self, config: &Config) -> Vec<ProjectIdentity> {
        let mut rows = self.projects.clone();
        // A disconnected drive must not strand a saved launcher.
        let live: std::collections::BTreeSet<_> =
            self.projects.iter().map(|row| &row.repository_id).collect();
        for key in config.project_open_commands.keys() {
            if !live.contains(key) {
                let path = display_path(key);
                let name = Path::new(path).file_name().and_then(|p| p.to_str());
                rows.push(ProjectIdentity {
                    repository_id: key.clone(),
                    title: name.unwrap_or(path).to_owned(),
                    path: path.to_owned(),
                });
            }
        }
        rows.sort_by_cached_key(|row| {
            (
                !config
                    .project_open_commands
                    .contains_key(&row.repository_id),
                row.title.to_lowercase(),
                row.path.clone(),
            )
        });
        rows
    }
}

impl Settings {
    pub(super) fn browse_project_apps(&mut self) -> Task<Message> {
        let roots = self.config.project_roots.clone();
        let request = Instant::now();
        self.project_apps = Some(Browser {
            request,
            projects: Vec::new(),
            selected: None,
            filter: String::new(),
            loading: !roots.is_empty(),
            failed: false,
        });
        let reveal = navigation::reveal("project-open-with");
        if roots.is_empty() {
            return reveal;
        }
        let scan = cosmic::task::future(async move {
            let result = crate::data::project_identities(roots).await;
            Message::ProjectAppsFound(request, result)
        });
        Task::batch([reveal, scan])
    }

    pub(super) fn project_apps_found(
        &mut self,
        request: Instant,
        result: Result<Vec<ProjectIdentity>, String>,
    ) -> Task<Message> {
        let Some(list) = self
            .project_apps
            .as_mut()
            .filter(|list| list.request == request && list.loading)
        else {
            return Task::none();
        };
        list.loading = false;
        list.failed = result.is_err();
        let mut seen = std::collections::BTreeSet::new();
        for mut project in result.unwrap_or_default() {
            let key = &project.repository_id;
            if !Path::new(key).is_absolute()
                || key.chars().any(char::is_control)
                || !seen.insert(key.clone())
            {
                continue;
            }
            // Match the widget's shared Git identity even if a linked worktree
            // was discovered before the primary checkout.
            if key.ends_with("/.git") {
                project.path = display_path(key).to_owned();
            }
            list.projects.push(project);
        }
        // Reveal the populated group: its loading placeholder is much shorter.
        let reveal = navigation::reveal("project-open-with");
        let saved_only = self
            .config
            .project_open_commands
            .keys()
            .filter(|key| !seen.contains(*key))
            .count();
        if list.projects.len() + saved_only > 5 {
            Task::batch([
                reveal,
                cosmic::widget::text_input::focus(cosmic::widget::Id::new("project-app-filter")),
            ])
        } else {
            reveal
        }
    }

    pub(super) fn selected_project(&self) -> Option<&str> {
        self.project_apps.as_ref()?.selected.as_deref()
    }

    pub(super) fn selected_project_command(&self) -> &str {
        match self.selected_project() {
            Some(key) => self.config.project_command(key),
            None => &self.config.project_open_command,
        }
    }

    pub(super) fn set_project_command(&mut self, command: Option<&str>) {
        if let Some(key) = self.selected_project() {
            if self
                .config
                .project_open_commands
                .get(key)
                .map(String::as_str)
                != command
            {
                match Config::save_project_command(key, command) {
                    Ok(config) => {
                        self.config = config;
                        self.saved();
                    }
                    Err(error) => {
                        self.failed(error);
                        return;
                    }
                }
            }
        } else if let Some(command) = command {
            if self.project_apps.is_some() {
                return;
            }
            if self.config.project_open_command != command {
                self.save(serde_json::json!({"project_open_command": command}));
                if self.config.project_open_command != command {
                    return;
                }
            }
        }
        self.project_command_input = None;
    }

    pub(super) fn close_project_apps(&mut self) {
        if self.project_apps.take().is_some() {
            self.project_command_input = None;
        }
    }
}
