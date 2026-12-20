//! Draft input stays local to the window. Enter and the action button
//! validate and save the same value. Cancelling never overwrites a newer file.
use super::Saved;
pub mod launch;
use crate::{
    config::Config,
    drawer::Widget,
    widgets::{countdown::Event, github::Repository, habits},
};
use serde_json::json;

#[derive(Clone)]
pub enum Edit {
    Launcher(launch::Input),
    Repo(String),
    Cli(bool),
    SaveRepo,
    ForgetRepo,
    Title(String),
    Date(String),
    Time(String),
    SaveEvent,
    ClearEvent,
    Name(String),
    Rename(u64),
    SaveHabit,
    Move(u64, bool),
    Remove(u64),
    Confirm(u64),
    Cancel(Widget),
}
impl std::fmt::Debug for Edit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Personal widget edit")
    }
}

#[derive(Default)]
pub struct Editor {
    pub launcher: launch::Editor,
    pub name: String,
    pub editing: Option<u64>,
    pub removing: Option<u64>,
    pub repo: Option<String>,
    pub cli: Option<bool>,
    pub title: Option<String>,
    pub date: Option<String>,
    pub time: Option<String>,
    last_event: Option<Event>,
    pub problem: Option<(Widget, &'static str)>,
}

impl Editor {
    pub fn repository<'a>(&'a self, config: &'a Config) -> (&'a str, bool) {
        let repo = config.github.repository.as_ref();
        (
            self.repo
                .as_deref()
                .or_else(|| repo.map(|r| r.name.as_str()))
                .unwrap_or_default(),
            self.cli.unwrap_or_else(|| repo.is_some_and(|r| r.cli)),
        )
    }
    pub fn event<'a>(&'a self, config: &'a Config) -> (&'a str, &'a str, &'a str) {
        let event = config.countdown.event.as_ref();
        (
            self.title
                .as_deref()
                .or_else(|| event.map(|e| e.title.as_str()))
                .unwrap_or_default(),
            self.date
                .as_deref()
                .or_else(|| event.map(|e| e.date.as_str()))
                .unwrap_or_default(),
            self.time
                .as_deref()
                .or_else(|| event.and_then(|e| e.time.as_deref()))
                .unwrap_or_default(),
        )
    }
    pub fn validate_event(
        &self,
        config: &Config,
    ) -> Result<Event, (crate::widgets::countdown::Field, &'static str)> {
        let (title, date, time) = self.event(config);
        let mut event = Event::validate(title, date, time, chrono::Local::now())?;
        if let Some(old) = config
            .countdown
            .event
            .as_ref()
            .into_iter()
            .chain(self.last_event.as_ref())
            .find(|old| old.date == event.date && old.time == event.time)
        {
            event.created = old.created;
        }
        Ok(event)
    }

    pub fn preview_event(&self, config: &Config) -> Option<Event> {
        if self.title.is_none() && self.date.is_none() && self.time.is_none() {
            return config.countdown.event.clone();
        }
        self.validate_event(config)
            .ok()
            .or_else(|| self.last_event.clone())
            .or_else(|| config.countdown.event.clone())
    }

    pub fn committed(&mut self, w: Widget, key: &str) {
        match (w, key) {
            (Widget::QuickLaunch, "items") => self.launcher.saved(),
            (Widget::Github, "repository") => {
                self.repo = None;
                self.cli = None;
            }
            (Widget::Countdown, "event") => {
                self.title = None;
                self.date = None;
                self.time = None;
                self.last_event = None;
            }
            (Widget::Habits, "items") => {
                self.name.clear();
                self.editing = None;
                self.removing = None;
            }
            _ => return,
        }
        self.problem = None;
    }

    pub fn update(&mut self, edit: Edit, c: &Config) -> Option<Saved> {
        self.problem = None;
        let event_input = matches!(edit, Edit::Title(_) | Edit::Date(_) | Edit::Time(_));
        let result = self.apply(edit, c);
        if event_input && let Ok(event) = self.validate_event(c) {
            self.last_event = Some(event);
        }
        match result {
            Ok(save) => save,
            Err(problem) => {
                self.problem = Some(problem);
                None
            }
        }
    }
    fn apply(&mut self, edit: Edit, c: &Config) -> Result<Option<Saved>, (Widget, &'static str)> {
        use Edit::*;
        use Widget::{Countdown, Github, Habits};
        let list = &c.habits.items;
        let find = |id: u64| {
            list.iter()
                .position(|h| h.id == id)
                .ok_or((Habits, "This habit has changed. Try again."))
        };
        match edit {
            Repo(input) => self.repo = Some(input),
            Cli(enabled) => self.cli = Some(enabled),
            SaveRepo => {
                let (name, private) = self.repository(c);
                let repo = Repository::new(name, private).map_err(|e| (Github, e))?;
                return Ok(Some(Saved::Tool(Github, "repository", json!(repo))));
            }
            ForgetRepo => return Ok(Some(Saved::Tool(Github, "repository", json!(null)))),
            Title(input) => self.title = Some(input),
            Date(input) => self.date = Some(input),
            Time(input) => self.time = Some(input),
            SaveEvent => {
                let event = self
                    .validate_event(c)
                    .map_err(|(_, why)| (Countdown, why))?;
                return Ok(Some(Saved::Tool(Countdown, "event", json!(event))));
            }
            ClearEvent => return Ok(Some(Saved::Tool(Countdown, "event", json!(null)))),
            Name(input) => self.name = input,
            Rename(id) => {
                self.name = list[find(id)?].name.clone();
                self.editing = Some(id);
                self.removing = None;
            }
            SaveHabit => {
                let mut items = list.clone();
                if let Some(id) = self.editing {
                    let index = find(id)?;
                    let others: Vec<_> = items.iter().filter(|h| h.id != id).cloned().collect();
                    items[index].name = habits::Habit::checked_name(&self.name, &others)
                        .map_err(|e| (Habits, e))?
                        .into();
                } else {
                    items.push(habits::Habit::new(&self.name, list).map_err(|e| (Habits, e))?);
                }
                return Ok(Some(Saved::Tool(Habits, "items", json!(items))));
            }
            Remove(id) => {
                find(id)?;
                self.removing = Some(id);
            }
            Confirm(id) if self.removing == Some(id) => {
                let mut items = list.clone();
                items.remove(find(id)?);
                return Ok(Some(Saved::Tool(Habits, "items", json!(items))));
            }
            Confirm(_) => {}
            Move(id, up) => {
                let index = find(id)?;
                let mut items = list.clone();
                let dest = if up {
                    index.saturating_sub(1)
                } else {
                    index + 1
                };
                if dest != index && dest < items.len() {
                    items.swap(index, dest);
                    return Ok(Some(Saved::Tool(Habits, "items", json!(items))));
                }
            }
            Launcher(input) => {
                return self
                    .launcher
                    .change(input, &c.quick_launch)
                    .map_err(|why| (Widget::QuickLaunch, why));
            }
            Cancel(w) => match w {
                Countdown => self.committed(w, "event"),
                Github => self.committed(w, "repository"),
                Habits => self.committed(w, "items"),
                _ => {}
            },
        }
        Ok(None)
    }
}
