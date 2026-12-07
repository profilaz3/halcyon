//! Edit Music against the actual desktop. Each write owns just the selected widgets.
use super::*;
use crate::rain::GlassMode;
use cosmic::iced::platform_specific::shell::commands::popup::set_size;

use cosmic::widget::{button, checkbox, column, container, row, scrollable, text};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    Open,
    Choose(Option<GlassMode>),
    Share,
    Target(Widget, bool),
    Apply,
    Undo,
    Back,
    Done,
}

#[derive(Clone, Debug)]
pub struct Change {
    before: Vec<(Widget, Option<GlassMode>)>,
    after: Option<GlassMode>,
}

impl Change {
    fn matches(&self, config: &Config) -> bool {
        self.before
            .iter()
            .all(|(w, _)| config.rain.finishes.local.get(w).copied() == self.after)
    }

    pub(super) fn save(&self, undo: bool) -> Result<Config, String> {
        let path = Config::path().ok_or("Configuration directory unavailable")?;
        let value = crate::config::patch_config(&path, |value| {
            let current: Config =
                serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
            let mut local = current.rain.finishes.local;
            for &(widget, previous) in &self.before {
                let (expected, next) = if undo {
                    (self.after, previous)
                } else {
                    (previous, self.after)
                };
                if local.get(&widget).copied() != expected {
                    return Err(format!(
                        "The finish on {} changed elsewhere.",
                        widget.title()
                    ));
                }
                match next {
                    Some(mode) => {
                        local.insert(widget, mode);
                    }
                    None => {
                        local.remove(&widget);
                    }
                }
            }
            if local.is_empty() {
                if let Some(lib) = value
                    .pointer_mut("/rain/finishes")
                    .and_then(|v| v.as_object_mut())
                {
                    lib.remove("local");
                }
            } else {
                value["rain"]["finishes"]["local"] =
                    serde_json::to_value(local).map_err(|e| e.to_string())?;
            }
            Ok(())
        })?;
        Config::from_saved_value(value)
    }
}

#[derive(Default)]
pub(super) struct State {
    pub(super) open: bool,
    sharing: bool,
    targets: BTreeSet<Widget>,
    pub(super) undo: Option<Change>,
}
impl State {
    pub(super) fn close(&mut self) {
        self.open = false;
        self.sharing = false;
        self.targets.clear();
    }
}

fn msg(edit: Edit) -> Message {
    Message::WidgetMenuPick(layout::MenuPick::Finish(edit))
}

impl Cards {
    fn finish_targets(&self) -> impl Iterator<Item = Widget> + '_ {
        let local = &self.config.rain.finishes.local;
        let music = local.get(&Widget::Music);
        Widget::ALL.into_iter().filter(move |w| {
            *w != Widget::Music && self.tool_shown(*w) && (music.is_none() || local.get(w) != music)
        })
    }
    pub(super) fn edit_music_finish(&mut self, widget: Widget, edit: Edit) -> Task<Message> {
        let Some((popup, Widget::Music)) = self.menu else {
            return Task::none();
        };
        if widget != Widget::Music || (!self.finish_menu.open && edit != Edit::Open) {
            return Task::none();
        }
        let local = &self.config.rain.finishes.local;
        let music = local.get(&Widget::Music).copied();
        let make = |targets: Vec<Widget>, after| Change {
            before: targets
                .into_iter()
                .map(|w| (w, local.get(&w).copied()))
                .filter(|(_, old)| *old != after)
                .collect(),
            after,
        };
        let (change, undo) = match edit {
            Edit::Open => {
                self.finish_menu.open = true;
                return set_size(popup, 278, 244);
            }
            Edit::Done => return self.close_widget_menu(),
            Edit::Share if music.is_some() => {
                self.finish_menu.sharing = true;
                self.finish_menu.targets.clear();
                return set_size(
                    popup,
                    278,
                    106 + 27 * self.finish_targets().count().min(7) as u32,
                );
            }
            Edit::Back => {
                self.finish_menu.sharing = false;
                self.finish_menu.targets.clear();
                return set_size(popup, 278, 244);
            }
            Edit::Target(w, selected)
                if self.finish_menu.sharing && w != Widget::Music && self.tool_shown(w) =>
            {
                if selected {
                    self.finish_menu.targets.insert(w);
                } else {
                    self.finish_menu.targets.remove(&w);
                }
                return Task::none();
            }
            Edit::Choose(mode) if !self.finish_menu.sharing => {
                (make(vec![Widget::Music], mode), false)
            }
            Edit::Apply if self.finish_menu.sharing && music.is_some() => {
                let targets = self
                    .finish_menu
                    .targets
                    .iter()
                    .copied()
                    .filter(|w| self.tool_shown(*w))
                    .collect();
                (make(targets, music), false)
            }
            Edit::Undo => {
                let Some(change) = self
                    .finish_menu
                    .undo
                    .clone()
                    .filter(|c| c.matches(&self.config))
                else {
                    return Task::none();
                };
                (change, true)
            }
            _ => return Task::none(),
        };
        if self.config_writes.pending != 0 || change.before.is_empty() {
            return Task::none();
        }
        let resize = if self.finish_menu.sharing {
            self.finish_menu.sharing = false;
            self.finish_menu.targets.clear();
            set_size(popup, 278, 244)
        } else {
            Task::none()
        };
        let save = self.save_config_later(
            "Widget finish",
            config_writes::Failure::notice(
                "Couldn’t change the finish",
                "Your previous finish is still in place.",
                None,
            ),
            Some(config_writes::AfterWrite::Finish(change.clone(), undo)),
            move || change.save(undo),
        );
        Task::batch([resize, save])
    }

    pub(super) fn music_finish_view(&self) -> Element<'_, Message> {
        let mode = self.config.rain.finishes.local.get(&Widget::Music).copied();
        let ready = self.config_writes.pending == 0;
        let content = if self.finish_menu.sharing {
            let mut targets = column::with_capacity(Widget::ALL.len()).spacing(5);
            for w in self.finish_targets() {
                targets = targets.push(
                    checkbox(self.finish_menu.targets.contains(&w))
                        .label(w.title())
                        .on_toggle(move |on| msg(Edit::Target(w, on))),
                );
            }
            let count = self.finish_menu.targets.len();
            column::with_children(vec![
                text::title4(format!(
                    "Use {} on…",
                    mode.map_or("finish", GlassMode::title)
                ))
                .into(),
                scrollable(targets).height(Length::Fill).into(),
                row::with_children(vec![
                    button::text("Back").on_press(msg(Edit::Back)).into(),
                    button::suggested(if count == 0 {
                        "Apply finish".to_owned()
                    } else {
                        format!("Apply to {count}")
                    })
                    .on_press_maybe((ready && count > 0).then_some(msg(Edit::Apply)))
                    .into(),
                ])
                .spacing(6)
                .into(),
            ])
        } else {
            let mut presets = Vec::new();
            for pair in GlassMode::ALL.chunks(2) {
                let buttons = pair.iter().map(|&m| {
                    let selected = mode == Some(m);
                    button::custom(container(text::body(m.title())).center_x(Length::Fill))
                        .name(m.title())
                        .selected(selected)
                        .padding([6, 8])
                        .class(if selected {
                            cosmic::theme::Button::Suggested
                        } else {
                            cosmic::theme::Button::Standard
                        })
                        .id(format!("music-finish-{}", m.title().to_lowercase()).into())
                        .width(Length::Fill)
                        .on_press_maybe(ready.then_some(msg(Edit::Choose(Some(m)))))
                        .into()
                });
                presets.push(
                    row::with_children(buttons)
                        .width(Length::Fill)
                        .spacing(6)
                        .into(),
                );
            }
            let mut body = column::with_children(vec![
                row::with_children(vec![
                    container(text::title4("Music finish"))
                        .width(Length::Fill)
                        .into(),
                    text::caption("Music only").into(),
                ])
                .align_y(Alignment::Center)
                .into(),
                column::with_children(presets).spacing(5).into(),
                button::text(if mode.is_none() {
                    "Following widget style"
                } else {
                    "Follow widget style"
                })
                .on_press_maybe((ready && mode.is_some()).then_some(msg(Edit::Choose(None))))
                .into(),
            ]);
            body = body.push(
                button::text("Use on other widgets…").on_press_maybe(
                    (ready && mode.is_some() && self.finish_targets().next().is_some())
                        .then_some(msg(Edit::Share)),
                ),
            );
            let mut footer = row::with_capacity(3).spacing(8);
            if let Some(change) = self
                .finish_menu
                .undo
                .as_ref()
                .filter(|c| c.matches(&self.config))
            {
                let label = if change.before.iter().any(|(w, _)| *w != Widget::Music) {
                    "Undo copy"
                } else {
                    "Undo"
                };
                footer = footer
                    .push(button::text(label).on_press_maybe(ready.then_some(msg(Edit::Undo))));
            }
            footer = footer
                .push(cosmic::widget::space().width(Length::Fill))
                .push(button::standard("Done").on_press(msg(Edit::Done)));
            body.push(footer)
        };
        container(content.spacing(6))
            .id("music-finish-controls")
            .padding(12)
            .width(Length::Fill)
            .height(Length::Fill)
            .class(cosmic::theme::Container::Dropdown)
            .into()
    }
}
