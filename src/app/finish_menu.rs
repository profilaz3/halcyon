//! Per-widget quick edits. The popup keeps its grab while moving between panes.
//! Changes share the desktop's ordered writer and only own the fields they touch.
use super::*;
use crate::rain::{Glass, GlassMode};
use cosmic::iced::platform_specific::shell::commands::popup::set_size;
use std::collections::BTreeSet;

mod content;
mod view;

pub(super) const SCOPE: &str = "widget-edit-controls";
pub(super) const WIDTH: u32 = 340;
pub(super) const HEIGHT: u32 = 382;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Appearance,
    Content,
    Layout,
    Tune,
    Share,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Small,
    Medium,
    Large,
    Auto,
    Custom,
    Move,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    Open,
    Tab(Tab),
    Choose(Option<GlassMode>),
    Tune(Glass),
    Toggle(&'static str),
    Size(Size),
    Share,
    Target(Widget, bool),
    Apply,
    Undo,
    Back,
    Done,
}

#[derive(Clone, Debug)]
pub struct Change {
    source: Widget,
    update: Update,
}

#[derive(Clone, Debug)]
enum Update {
    Glass {
        before: Vec<(Widget, Option<Glass>)>,
        after: Option<Glass>,
    },
    Field {
        key: &'static str,
        before: bool,
    },
}

impl Change {
    fn matches(&self, config: &Config) -> bool {
        match &self.update {
            Update::Glass { before, after } => before
                .iter()
                .all(|(w, _)| config.rain.finishes.individual(*w) == *after),
            Update::Field { key, before } => content::fields(config, self.source)
                .iter()
                .any(|f| f.key == *key && f.value != *before && f.available),
        }
    }

    pub(super) fn save(&self, undo: bool) -> Result<Config, String> {
        let path = Config::path().ok_or("Configuration directory unavailable")?;
        let value = crate::config::patch_config(&path, |value| {
            let current: Config =
                serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
            match &self.update {
                Update::Field { key, before } => {
                    let Some(field) = content::fields(&current, self.source)
                        .into_iter()
                        .find(|f| f.key == *key && f.value == (*before != undo) && f.available)
                    else {
                        return Err("The content changed elsewhere.".into());
                    };
                    field.write(value, self.source, !field.value);
                }
                Update::Glass { before, after } => {
                    let mut library = current.rain.finishes;
                    for &(widget, previous) in before {
                        let (expected, next) = if undo {
                            (*after, previous)
                        } else {
                            (previous, *after)
                        };
                        if library.individual(widget) != expected {
                            return Err(format!(
                                "The finish on {} changed elsewhere.",
                                widget.title()
                            ));
                        }
                        if let Some(glass) = next {
                            glass.validate()?;
                        }
                        library.set_individual(widget, next);
                    }
                    if library.is_empty() {
                        if let Some(rain) = value.get_mut("rain").and_then(|v| v.as_object_mut()) {
                            rain.remove("finishes");
                        }
                    } else {
                        value["rain"]["finishes"] =
                            serde_json::to_value(library).map_err(|e| e.to_string())?;
                    }
                }
            }
            Ok(())
        })?;
        Config::from_saved_value(value)
    }
}

#[derive(Default)]
pub(super) struct State {
    pub(super) open: bool,
    tab: Tab,
    targets: BTreeSet<Widget>,
    pub(super) undo: Option<Change>,
}

impl State {
    pub(super) fn close(&mut self) {
        self.open = false;
        self.tab = Tab::Appearance;
        self.targets.clear();
    }
}

fn msg(edit: Edit) -> Message {
    Message::WidgetMenuPick(layout::MenuPick::Finish(edit))
}

impl Cards {
    fn finish_targets(&self, source: Widget) -> impl Iterator<Item = Widget> + '_ {
        let library = &self.config.rain.finishes;
        let glass = library.individual(source);
        Widget::ALL
            .into_iter()
            .filter(move |w| *w != source && self.tool_shown(*w) && library.individual(*w) != glass)
    }

    pub(super) fn edit_widget(&mut self, widget: Widget, edit: Edit) -> Task<Message> {
        let Some((popup, owner)) = self.menu else {
            return Task::none();
        };
        if owner != widget || (!self.finish_menu.open && edit != Edit::Open) {
            return Task::none();
        }
        let library = &self.config.rain.finishes;
        let glass = library.individual(widget);
        let sharing = self.finish_menu.tab == Tab::Share;
        let make = |targets: Vec<Widget>, after| Change {
            source: widget,
            update: Update::Glass {
                before: targets
                    .into_iter()
                    .map(|w| (w, library.individual(w)))
                    .filter(|(_, old)| *old != after)
                    .collect(),
                after,
            },
        };
        let (change, undo) = match edit {
            Edit::Open => {
                self.finish_menu.open = true;
                self.finish_menu.tab = Tab::Appearance;
                return set_size(popup, WIDTH, HEIGHT);
            }
            Edit::Done => return self.close_widget_menu(),
            Edit::Tab(tab) => {
                self.finish_menu.tab = tab;
                self.finish_menu.targets.clear();
                let height = self.edit_height(widget);
                return set_size(popup, WIDTH, height);
            }
            Edit::Share if glass.is_some() => {
                return self.edit_widget(widget, Edit::Tab(Tab::Share));
            }
            Edit::Back => return self.edit_widget(widget, Edit::Tab(Tab::Appearance)),
            Edit::Target(w, selected) if sharing && self.finish_targets(widget).any(|t| t == w) => {
                if selected {
                    self.finish_menu.targets.insert(w);
                } else {
                    self.finish_menu.targets.remove(&w);
                }
                return Task::none();
            }
            Edit::Choose(mode) if !sharing => (
                make(vec![widget], mode.map(|m| Glass::default().preset(m))),
                false,
            ),
            Edit::Tune(next) if !sharing => (make(vec![widget], Some(next)), false),
            Edit::Toggle(key) => {
                let Some(field) = content::fields(&self.config, widget)
                    .into_iter()
                    .find(|f| f.key == key && f.available)
                else {
                    return Task::none();
                };
                (
                    Change {
                        source: widget,
                        update: Update::Field {
                            key,
                            before: field.value,
                        },
                    },
                    false,
                )
            }
            Edit::Size(preset) => {
                let close = self.close_widget_menu();
                return close.chain(self.arrange_from_menu(widget, preset));
            }
            Edit::Apply if sharing && glass.is_some() => {
                let targets = self
                    .finish_targets(widget)
                    .filter(|w| self.finish_menu.targets.contains(w))
                    .collect();
                (make(targets, glass), false)
            }
            Edit::Undo => {
                let Some(change) = self
                    .finish_menu
                    .undo
                    .clone()
                    .filter(|c| c.source == widget && c.matches(&self.config))
                else {
                    return Task::none();
                };
                (change, true)
            }
            _ => return Task::none(),
        };
        if self.config_writes.pending != 0
            || matches!(&change.update, Update::Glass { before, .. } if before.is_empty())
        {
            return Task::none();
        }
        if sharing {
            self.finish_menu.tab = Tab::Appearance;
            self.finish_menu.targets.clear();
        }
        let label = if matches!(change.update, Update::Field { .. }) {
            "Widget content"
        } else {
            "Widget finish"
        };
        self.save_config_later(
            label,
            config_writes::Failure::notice(
                "Couldn’t change the widget",
                "Your previous settings are still in place.",
                None,
            ),
            Some(config_writes::AfterWrite::Finish(change.clone(), undo)),
            move || change.save(undo),
        )
    }
}
