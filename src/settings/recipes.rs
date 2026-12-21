use super::*;
use crate::recipes::{self as model, Arrangement, Kind, Part, Recipe};
#[derive(Clone, Debug)]
pub enum Message {
    New(Kind),
    Proposed(Box<Recipe>),
    Template(usize),
    Finish(Option<model::Finish>),
    TimerFace(model::TimerFace),
    PreviewState(crate::tools::cards::recipe::PreviewState),
    Name(String),
    Caption(String),
    Add(Part),
    Remove(usize),
    Move(usize, bool),
    Pick(Part),
    Place(Part, Part),
    Arrangement(bool, Arrangement),
    Wide(bool),
    Missing(bool),
    Load(String),
    Save,
    Duplicate,
    Delete,
    ConfirmDelete,
    /// Close the delete review without deleting.
    CancelDelete,
    Apply,
    UseBuiltin,
    Reload,
    Discard,
}
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct SavedDraft {
    draft: Recipe,
    origin: Recipe,
    expected: Option<Recipe>,
    baseline: Option<serde_json::Value>,
}
#[derive(Clone, Debug)]
pub struct Editor {
    pub draft: Recipe,
    pub library: model::library::Library,
    pub library_labels: Vec<String>,
    pub library_ids: Vec<String>,
    pub expected: Option<Recipe>,
    pub wide: bool,
    pub missing: bool,
    pub selection: Option<Part>,
    pub preview_state: crate::tools::cards::recipe::PreviewState,
    pub delete_review: bool,
    pub notice: Option<String>,
    pub error: bool,
    origin: Option<Recipe>,
    steps: Vec<Recipe>,
    baseline: Option<serde_json::Value>,
    typing: bool,
    baseline_captured: bool,
}
impl Default for Editor {
    fn default() -> Self {
        Self {
            draft: Recipe::starter(Kind::Clock),
            library: Default::default(),
            library_labels: Vec::new(),
            library_ids: Vec::new(),
            expected: None,
            wide: false,
            missing: false,
            selection: None,
            preview_state: Default::default(),
            delete_review: false,
            notice: None,
            error: false,
            origin: None,
            steps: Vec::new(),
            baseline: None,
            typing: false,
            baseline_captured: false,
        }
    }
}
impl Editor {
    pub fn dirty(&self) -> bool {
        self.origin
            .as_ref()
            .is_some_and(|origin| origin != &self.draft)
    }
    pub fn can_undo_step(&self) -> bool {
        !self.steps.is_empty()
    }
    pub fn undo_step(&mut self) -> bool {
        let Some(previous) = self.steps.pop() else {
            return false;
        };
        self.draft = previous;
        self.typing = false;
        self.notice = Some("Undid a widget design edit".into());
        self.error = false;
        true
    }
    pub(crate) fn saved_draft(&self) -> Option<SavedDraft> {
        self.dirty().then(|| SavedDraft {
            draft: self.draft.clone(),
            origin: self.origin.clone().unwrap(),
            expected: self.expected.clone(),
            baseline: self.baseline.clone(),
        })
    }
    pub(crate) fn restore_draft(&mut self, saved: SavedDraft) -> Result<(), String> {
        // An unfinished name is legal in the editor; structural limits still apply.
        let mut check = saved.draft.clone();
        if check.name.trim().is_empty() {
            check.name = "Untitled".into();
        }
        check.seal();
        check.validate()?;
        saved.origin.validate()?;
        if let Some(expected) = &saved.expected {
            expected.validate()?;
        }
        if saved.origin.kind != saved.draft.kind {
            return Err("The saved widget design has a different widget type".into());
        }
        self.draft = saved.draft;
        self.steps = vec![saved.origin.clone()];
        self.origin = Some(saved.origin);
        self.expected = saved.expected;
        self.baseline = saved.baseline;
        self.baseline_captured = true;
        self.typing = false;
        self.notice = Some("Widget design preview restored · not applied".into());
        Ok(())
    }
    pub fn loaded() -> Self {
        let mut editor = Self::default();
        editor.load_library();
        editor
    }
    pub fn index_library(&mut self) {
        self.library_ids = self.library.entries.keys().cloned().collect();
        self.library_labels = self
            .library
            .entries
            .values()
            .map(|r| format!("{} · {}", r.name, r.kind.title()))
            .collect();
    }
    pub fn load_library(&mut self) {
        match model::library::path().and_then(|p| model::library::load(&p)) {
            Ok(l) => {
                self.library = l;
                self.index_library();
                self.error = false;
            }
            Err(e) => {
                self.notice = Some(e);
                self.error = true;
            }
        }
    }
    pub fn update(&mut self, edit: Message) {
        if let Message::Pick(part) = edit {
            self.selection = self.draft.parts.contains(&part).then_some(part);
            return;
        }
        let before = self.draft.clone();
        let typing = matches!(edit, Message::Name(_) | Message::Caption(_));
        let reset = matches!(edit, Message::New(_) | Message::Load(_));
        if matches!(edit, Message::Discard) {
            if let Some(origin) = self.origin.take() {
                self.draft = origin;
            }
            self.steps.clear();
            self.typing = false;
            self.notice = None;
            self.error = false;
            return;
        }
        self.delete_review = matches!(edit, Message::Delete);
        match edit {
            Message::Proposed(proposal) if proposal.kind == self.draft.kind
                && proposal.id == self.draft.id && proposal.validate().is_ok() => {
                self.draft = *proposal;
                self.notice = None;
                self.error = false;
            }
            Message::New(kind) => {
                self.draft = Recipe::starter(kind);
                self.preview_state = crate::tools::cards::recipe::PreviewState::first(kind);
                self.expected = None;
                self.notice = None;
            }
            Message::Template(index) => {
                self.draft = Recipe::template(self.draft.kind, index);
                self.expected = None;
                self.notice = None;
            }
            Message::Finish(finish) => self.draft.finish = finish,
            Message::TimerFace(face) => self.draft.timer_face = Some(face),
            Message::PreviewState(state) => self.preview_state = state,
            Message::Name(name) => self.draft.name = name.chars().take(80).collect(),
            Message::Caption(caption) => self.draft.caption = caption.chars().take(120).collect(),
            Message::Add(part) => {
                if self.draft.parts.len() < 8
                    && self.draft.kind.parts().contains(&part)
                    && !self.draft.parts.contains(&part)
                {
                    self.draft.parts.push(part)
                }
            }
            Message::Remove(i) => {
                if self.draft.can_remove(i) {
                    self.draft.parts.remove(i);
                }
            }
            Message::Place(from, to) => {
                let position = |part| self.draft.parts.iter().position(|p| *p == part);
                if let (Some(source), Some(target)) = (position(from), position(to)) {
                    let part = self.draft.parts.remove(source);
                    self.draft.parts.insert(target, part);
                    self.selection = Some(part);
                }
            }
            Message::Move(i, up) => {
                let to = if up {
                    i.checked_sub(1)
                } else {
                    i.checked_add(1)
                };
                if let Some(to) = to.filter(|to| *to < self.draft.parts.len())
                    && i < self.draft.parts.len()
                {
                    self.selection = Some(self.draft.parts[i]);
                    self.draft.parts.swap(i, to);
                }
            }
            Message::Arrangement(wide, value) => {
                if wide {
                    self.draft.wide = value
                } else {
                    self.draft.compact = value
                }
            }
            Message::Wide(wide) => self.wide = wide,
            Message::Missing(missing) => self.missing = missing,
            Message::Load(id) => {
                if let Some(r) = self.library.entries.get(&id) {
                    if self.draft.kind != r.kind {
                        self.preview_state =
                            crate::tools::cards::recipe::PreviewState::first(r.kind);
                    }
                    self.draft = r.clone();
                    self.expected = Some(r.clone());
                    self.notice = None;
                }
            }
            Message::Duplicate => match model::new_id() {
                Ok(id) => {
                    self.draft.id = id;
                    self.draft.seal();
                    self.expected = None;
                    self.notice = Some("New copy · save it to keep it in your library".into());
                }
                Err(e) => {
                    self.notice = Some(e);
                    self.error = true;
                }
            },
            _ => {}
        }
        self.selection = self
            .selection
            .filter(|part| !reset && self.draft.parts.contains(part));
        self.draft.seal();
        if reset {
            self.origin = None;
            self.steps.clear();
        } else if self.draft != before {
            self.origin.get_or_insert_with(|| before.clone());
            if !typing || !self.typing {
                self.steps.push(before);
                if self.steps.len() > 32 {
                    self.steps.remove(0);
                }
            }
        }
        self.typing = typing;
    }
    /// All blocking library/store work is admitted through the existing native queue.
    pub fn work(
        &mut self,
        edit: Message,
        baseline: Option<serde_json::Value>,
    ) -> Result<Option<Config>, String> {
        match edit {
            Message::Save => {
                let path = model::library::path()?;
                self.draft = model::library::save(&path, &self.draft, self.expected.as_ref())?;
                self.expected = Some(self.draft.clone());
                self.library = model::library::load(&path)?;
                self.index_library();
                self.notice = Some("Widget saved · the desktop is unchanged".into());
            }
            Message::ConfirmDelete => {
                if !self.delete_review {
                    return Err("Review the saved widget before deleting it".into());
                }
                let expected = self
                    .expected
                    .as_ref()
                    .ok_or("Choose a saved widget first")?;
                let path = model::library::path()?;
                model::library::delete(&path, expected)?;
                self.library = model::library::load(&path)?;
                self.index_library();
                self.expected = None;
                self.delete_review = false;
                self.draft.id = model::new_id()?;
                self.draft.seal();
                self.notice =
                    Some("Library copy deleted · applied and saved looks are kept".into());
            }
            Message::Reload => {
                self.load_library();
                if self.error {
                    return Err(self.notice.clone().unwrap_or_default());
                }
            }
            Message::Apply | Message::UseBuiltin => {
                let path = Config::path().ok_or("No settings directory")?;
                if !crate::design::storage::managed(&path) {
                    return Err(
                        "Choose Review update under App settings › Updates › Custom widget designs."
                            .into(),
                    );
                }
                let value = if matches!(edit, Message::Apply) {
                    self.draft.validate()?;
                    serde_json::to_value(&self.draft).map_err(|e| e.to_string())?
                } else {
                    serde_json::Value::Null
                };
                let store =
                    crate::desktop::actions::preference_store(&path).map_err(|e| e.to_string())?;
                let raw = crate::config::parse_config_text(
                    crate::config::read_config_text(&path)?.as_deref(),
                )?;
                let original = crate::desktop::store::widget::get(&raw, self.draft.kind.pointer());
                let baseline = if self.origin.is_some() && self.baseline_captured {
                    self.baseline.clone()
                } else {
                    baseline
                };
                if original.clone().filter(|v| !v.is_null()) != baseline {
                    return Err(
                        "The applied widget changed. Check the current widget before applying."
                            .into(),
                    );
                }
                let mut patch = crate::desktop::store::WidgetPatch::new();
                patch.set(self.draft.kind.pointer(), original, Some(value))?;
                if self.draft.kind == crate::recipes::Kind::Weather
                    && raw.pointer("/weather/layout").is_some()
                {
                    patch.set(
                        "/weather/layout",
                        crate::desktop::store::widget::get(&raw, "/weather/layout"),
                        None,
                    )?;
                }
                crate::desktop::actions::commit(
                    &store,
                    &crate::desktop::DesktopPatch::new(),
                    Some(&patch),
                    crate::desktop::Owner::Preferences,
                    "Widget recipe",
                    crate::desktop::store::Source::Manual,
                )
                .map_err(|e| e.to_string())?;
                self.origin = None;
                self.steps.clear();
                self.typing = false;
                self.notice = Some(if matches!(edit, Message::UseBuiltin) {
                    "Built-in widget restored · Undo in Changes".into()
                } else {
                    "Widget applied · Undo in Changes".into()
                });
                return Config::try_load().map(Some);
            }
            _ => {}
        }
        Ok(None)
    }
}
impl Settings {
    pub(super) fn update_recipe(&mut self, edit: Message) {
        if self.recipe_editor.origin.is_none() {
            self.recipe_editor.baseline = self
                .config
                .recipes
                .get(self.recipe_editor.draft.kind)
                .and_then(|recipe| serde_json::to_value(recipe).ok());
            self.recipe_editor.baseline_captured = true;
        }
        if !matches!(edit, Message::Proposed(_)) {
            self.assisted.status = None;
        }
        self.recipe_editor.update(edit);
    }
}
#[cfg(test)]
mod tests;

/// The existing isolated Settings capture protocol admits only these typed edits.
pub(super) fn capture(value: &serde_json::Value) -> Option<Message> {
    let action = value.get("action")?.as_str()?;
    Some(match action {
        "new" => Message::New(serde_json::from_value(value.get("kind")?.clone()).ok()?),
        "name" => Message::Name(value.get("value")?.as_str()?.into()),
        "caption" => Message::Caption(value.get("value")?.as_str()?.into()),
        "add" => Message::Add(serde_json::from_value(value.get("part")?.clone()).ok()?),
        "wide" => Message::Wide(value.get("value")?.as_bool()?),
        "missing" => Message::Missing(value.get("value")?.as_bool()?),
        "save" => Message::Save,
        "apply" => Message::Apply,
        "builtin" => Message::UseBuiltin,
        "delete" => Message::Delete,
        "confirm_delete" => Message::ConfirmDelete,
        "cancel_delete" => Message::CancelDelete,
        _ => return None,
    })
}
