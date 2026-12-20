//! Launcher choices are desktop identities, never arbitrary commands.
use super::{Edit, Saved, Widget};
use crate::{
    settings::{self, tools},
    widgets::desk::{self, QuickLaunch, Shortcut},
};
use cosmic::app::Task;
use std::sync::Arc;

#[derive(Clone)]
pub enum Input {
    Apps,
    Loaded(Arc<Vec<Shortcut>>),
    Filter(String),
    Link,
    Folder,
    FolderChosen(Result<Option<String>, ()>),
    Address(String),
    Label(String),
    Save,
    Add(Shortcut),
    Remove(Shortcut),
    Move(Shortcut, bool),
    Drop(Shortcut, Shortcut),
    Select(Shortcut),
    PageOffset(usize),
    Cancel,
}

#[derive(Default, PartialEq)]
pub enum EditorMode {
    #[default]
    Closed,
    Browse,
    Location,
}

#[derive(Default)]
pub struct Editor {
    pub mode: EditorMode,
    pub apps: Option<Arc<Vec<Shortcut>>>,
    pub search: String,
    pub address: String,
    pub label: String,
    pub picking: bool,
    pub offset: usize,
    pub selected: Option<Shortcut>,
    loading: bool,
}

fn send(input: Input) -> settings::Message {
    settings::Message::Tools(tools::Message::Personal(Edit::Launcher(input)))
}

impl Editor {
    /// Resolve by identity after a reorder. If the selected item was
    /// removed, keep the next one, or the last one on a shorter page.
    pub fn selected_index(&self, items: &[Shortcut]) -> Option<usize> {
        let last = items.len().checked_sub(1)?;
        self.selected
            .as_ref()
            .and_then(|item| items.iter().position(|other| other == item))
            .or(Some(self.offset.min(last)))
    }

    pub fn saved(&mut self) {
        self.label.clear();
        self.address.clear();
        if self.mode == EditorMode::Location {
            self.mode = EditorMode::Closed;
        }
    }
    pub fn load(&mut self, input: &Input) -> Option<Task<settings::Message>> {
        match input {
            Input::Apps if self.apps.is_none() && !self.loading => {
                self.mode = EditorMode::Browse;
                self.loading = true;
                Some(cosmic::task::future(async {
                    let found = tokio::task::spawn_blocking(|| {
                        settings::edge_menu::catalog()
                            .sorted()
                            .into_iter()
                            .map(Shortcut::application)
                            .filter(Shortcut::valid)
                            .collect::<Vec<_>>()
                    })
                    .await
                    .unwrap_or_default();
                    send(Input::Loaded(Arc::new(found)))
                }))
            }
            Input::Folder if !self.picking => {
                self.picking = true;
                Some(cosmic::task::future(async {
                    use cosmic::dialog::file_chooser::{self, open::Dialog};
                    let result = match Dialog::new()
                        .title("Choose a Quick Launch folder")
                        .open_folder()
                        .await
                    {
                        Ok(r) => r
                            .url()
                            .to_file_path()
                            .ok()
                            .and_then(|p| p.into_os_string().into_string().ok())
                            .map(Some)
                            .ok_or(()),
                        Err(file_chooser::Error::Cancelled) => Ok(None),
                        Err(_) => Err(()),
                    };
                    send(Input::FolderChosen(result))
                }))
            }
            _ => None,
        }
    }

    pub fn change(&mut self, input: Input, c: &QuickLaunch) -> Result<Option<Saved>, &'static str> {
        use Input::*;
        let mut items = c.items.clone();
        let index = |item: &Shortcut| {
            c.items
                .iter()
                .position(|i| i == item)
                .ok_or("This shortcut changed. Try again.")
        };
        match input {
            Apps => self.mode = EditorMode::Browse,
            Loaded(items) => {
                self.apps = Some(items);
                self.loading = false;
            }
            Filter(s) => self.search = s.chars().take(100).collect(),
            Link => {
                self.mode = EditorMode::Location;
                self.address.clear();
                self.label.clear();
            }
            Folder => {}
            FolderChosen(result) => {
                self.picking = false;
                if let Some(path) = result.map_err(|_| "Choose a local folder or enter a path.")? {
                    self.address = path;
                    self.label.clear();
                    self.mode = EditorMode::Location;
                }
            }
            Label(s) => self.label = s,
            Address(s) => self.address = s,
            Cancel => {
                self.mode = EditorMode::Closed;
                self.search.clear();
                self.saved();
            }
            Save => return self.change(Add(Shortcut::destination(&self.label, &self.address)?), c),
            Add(item) => {
                if items.len() >= desk::MAX_SHORTCUTS {
                    return Err("Remove a shortcut to make room.");
                }
                if items.iter().any(|i| i.same_destination(&item)) {
                    return Err("Already in Quick Launch.");
                }
                if !item.valid() {
                    return Err("Choose a valid shortcut.");
                }
                self.offset = items.len();
                self.selected = Some(item.clone());
                items.push(item);
            }
            PageOffset(offset) => {
                self.offset = offset.min(items.len().saturating_sub(1));
                self.selected = items.get(self.offset).cloned();
            }
            Select(item) => {
                self.offset = index(&item)?;
                self.selected = Some(item);
            }
            Drop(from, to) if from != to => {
                index(&from)?;
                self.offset = index(&to)?;
                self.selected = Some(from.clone());
                return Ok(Some(Saved::Shortcut(from, to)));
            }
            Drop(_, _) => {}
            Move(item, up) => {
                let old = index(&item)?;
                let new = if up { old.saturating_sub(1) } else { old + 1 };
                if new < items.len() {
                    self.offset = new;
                    self.selected = Some(item.clone());
                    return Ok(Some(Saved::Shortcut(item, items[new].clone())));
                }
            }
            Remove(item) => {
                items.remove(index(&item)?);
                if self.selected.as_ref() == Some(&item) {
                    self.selected = None;
                }
            }
        }
        if items == c.items {
            return Ok(None);
        }
        let value = serde_json::json!(items);
        if value.to_string().len() > 16 * 1024 || !desk::valid(&value) {
            return Err("Use shorter names or links.");
        }
        Ok(Some(Saved::Tool(Widget::QuickLaunch, "items", value)))
    }
}
