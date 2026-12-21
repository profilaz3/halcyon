//! Editors for the personal tools. The preview is isolated from all
//! providers, even if a permission or a repository has already been saved.
use super::*;
mod launcher;
use crate::settings::tools::{Message as Tool, personal::Edit};
use crate::widgets::habits;
use chrono::Local;

fn edit(value: Edit) -> Message {
    Message::Tools(Tool::Personal(value))
}

fn option(w: Widget, key: &'static str, current: bool) -> Element<'static, Message> {
    container(
        toggler(current).on_toggle(move |value| Message::Tools(Tool::Option(w, key, value.into()))),
    )
    .id(cosmic::widget::Id::new(format!("{}-{key}", w.key())))
    .into()
}

fn input<'a>(
    id: &'static str,
    hint: &'static str,
    text: &'a str,
    set: fn(String) -> Edit,
    submit: Edit,
) -> Element<'a, Message> {
    text_input(hint, text)
        .id(id.into())
        .on_input(move |s| edit(set(s)))
        .on_submit(move |_| edit(submit.clone()))
        .width(Length::Fill)
        .into()
}

fn labelled<'a>(title: &'static str, field: Element<'a, Message>) -> Element<'a, Message> {
    column::with_children(vec![label(title, 13., MUTED), field])
        .spacing(6)
        .width(Length::Fill)
        .into()
}
fn actions<'a>(parts: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    row::with_children(parts)
        .spacing(8)
        .align_y(Alignment::Center)
        .wrap()
        .into()
}

impl Settings {
    pub(super) fn personal_page(&self, widget: Widget) -> Element<'_, Message> {
        let (name, key, value) =
            crate::widgets::display_option(&self.config, widget).expect("personal widget page");
        let editing = matches!(
            widget,
            Widget::Countdown | Widget::QuickLaunch | Widget::Habits
        );
        let mut size = self.tool_preview_size(widget);
        if editing {
            size[0] = size[0].min((self.content_width() - 32.).max(180.));
            if self.window.height < 560. && self.content_width() < 698. {
                size[1] = size[1].min(if widget == Widget::QuickLaunch {
                    177.
                } else {
                    144.
                });
            }
        }
        let (preview, note) = self.personal_preview(widget, size);
        let note = container(label(note, CAPTION, MUTED))
            .id("personal-sample")
            .width(Length::Fill)
            .align_x(Alignment::Center)
            .into();
        let mut sections = Vec::new();
        let mut rows = Vec::new();
        match widget {
            Widget::Github => sections.push(self.search_target("personal-form", self.repository_form())),
            Widget::Countdown => sections.push(self.search_target("personal-form", self.countdown_form())),
            Widget::Habits => sections.push(self.search_target("personal-form", self.habits_form())),
            Widget::QuickLaunch => sections.push(self.search_target("personal-form", self.shortcut_form())),
            Widget::Briefing => {
                rows.push(label("See today's weather, your next appointments and your active countdown together. Uses the city, calendar and countdown you already set up.", 13., MUTED));
                rows.push(actions(vec![
                    button::standard("Weather").on_press(Message::Page(Page::Weather)).into(),
                    button::standard("Calendar").on_press(Message::Page(Page::Calendar)).into(),
                    button::standard("Countdown").on_press(Message::Page(Page::Countdown)).into(),
                ]));
            }
            Widget::Scratchpad => rows.push(label(
                "Drop text, links or pictures on the widget, or choose Paste. Click an item to copy it. Hover or use Tab to edit a single-line note or remove an item. Disabling Scratchpad or exiting Halcyon clears all ten slots.",
                13., MUTED,
            )),
            Widget::Clipboard => {
                rows.push(group_row_state("Remember new copies",
                    "Keep up to 10 texts, links or PNG images in memory while this widget is visible. Hiding the widget or quitting erases them.",
                    option(widget,"capture",self.config.clipboard.capture)));
                rows.push(label("History pauses when the session is locked or an app is fullscreen. Sensitive formats are skipped, but unmarked passwords can still be copied. Pause before copying secrets.",13.,MUTED));
            }
            _ => {}
        }
        let explanation = match widget {
            Widget::Mixer => {
                "Show the input level and mute switch alongside playback volume. Apps appear while they have audio streams."
            }
            Widget::Storage => {
                "Show how much of the selected disk is in use. Scan Home measures folders on request and opens them for inspection. It never deletes files."
            }
            Widget::Github => {
                "Show six weeks of repository commits or your personal contributions with GitHub CLI."
            }
            Widget::Network => {
                "Count traffic measured today while the widget is visible. Test router sends one ping to the local gateway only when you ask."
            }
            Widget::Clipboard => {
                "Show text and thumbnails on the desktop. When off, each item shows only its type and position."
            }
            Widget::Countdown => {
                "Count from the day you set the event. Dates follow your local time zone."
            }
            Widget::QuickLaunch => {
                "Show names below icons when there’s room. On the desktop, drag shortcuts to reorder them or use Alt and the arrow keys."
            }
            Widget::Scratchpad => {
                "Show text and thumbnails on the desktop. Turn off to show only item types. Scratchpad never listens for new copies."
            }
            Widget::Briefing => {
                "Include upcoming events. Calendar privacy settings also apply here."
            }
            Widget::Habits => {
                "Show consecutive days beside each habit. Missing today only ends the streak after midnight."
            }
            _ => unreachable!(),
        };
        rows.push(group_row_state(
            name,
            explanation,
            option(widget, key, value),
        ));
        sections.push(self.search_target("widget-display-options", group(None, rows)));
        if editing
            && !self.canvas_visible()
            && let Some(card) = preview
        {
            let stage = container(self.widget_stage(
                widget,
                container(card).width(size[0]).into(),
                Some(size[0]),
            ))
            .id("desktop-scene")
            .width(Length::Fill);
            let body = adaptive::page(
                column::with_children(vec![stage.into(), note])
                    .spacing(6)
                    .into(),
                column::with_children(sections).spacing(12).into(),
                [size[0] + 28., 320.],
                adaptive::Pattern::Scene,
            );
            self.widget_template(widget, widget.title(), None, vec![body])
        } else {
            sections.insert(0, note);
            self.widget_template(widget, widget.title(), preview, sections)
        }
    }

    /// Only show the fields the user is editing here. The library, Home,
    /// exports and saved Look covers always use the offline samples.
    fn personal_preview(
        &self,
        widget: Widget,
        size: [f32; 2],
    ) -> (Option<Element<'static, Message>>, &'static str) {
        use crate::settings::tools::personal::launch::Input;
        use crate::widgets::runtime::{Action, State};
        let editor = &self.tools.personal;
        let _card = crate::widget_style::for_card(widget);
        let mut state = State::default();
        let mut config = self.config.clone();
        config.material_motion &= self.system_animations && config.settings_animations;
        let note = match widget {
            Widget::Countdown => {
                let Some(event) = editor.preview_event(&config) else {
                    return (
                        sample::example_tool(widget, &config, size),
                        "Sample · Enter an event and date to preview it",
                    );
                };
                config.countdown.event = Some(event);
                if editor.validate_event(&config).is_ok() {
                    "Preview"
                } else {
                    "Showing the last valid event"
                }
            }
            Widget::QuickLaunch if !config.quick_launch.items.is_empty() => {
                state.editing_shortcut = editor.launcher.selected_index(&config.quick_launch.items);
                if let Some(index) = state.editing_shortcut {
                    state.offsets.insert(widget, index);
                }
                "Drag to reorder · Select a shortcut to edit"
            }
            Widget::Habits if !config.habits.items.is_empty() || !editor.name.trim().is_empty() => {
                state.habits.loaded = true;
                let others: Vec<_> = config
                    .habits
                    .items
                    .iter()
                    .filter(|habit| Some(habit.id) != editor.editing)
                    .cloned()
                    .collect();
                if let Ok(name) = habits::Habit::checked_name(&editor.name, &others) {
                    if let Some(habit) = config
                        .habits
                        .items
                        .iter_mut()
                        .find(|habit| Some(habit.id) == editor.editing)
                    {
                        habit.name = name.to_owned();
                    } else if editor.editing.is_none() {
                        config.habits.items.push(habits::Habit {
                            id: 0,
                            name: name.to_owned(),
                        });
                    }
                    state.offsets.insert(
                        widget,
                        config
                            .habits
                            .items
                            .iter()
                            .position(|h| h.id == editor.editing.unwrap_or(0))
                            .unwrap_or(0),
                    );
                }
                "Preview · Checkmarks are hidden"
            }
            _ => return (sample::example_tool(widget, &config, size), "Sample"),
        };
        let card =
            crate::tools::cards::personal::view(widget, &config, size, &state).map(move |action| {
                match action {
                    Action::MoveShortcut(from, to) => edit(Edit::Launcher(Input::Drop(from, to))),
                    Action::Launch(item) => edit(Edit::Launcher(Input::Select(item))),
                    Action::Page(Widget::QuickLaunch, offset) => {
                        edit(Edit::Launcher(Input::PageOffset(offset)))
                    }
                    Action::Settings(Widget::QuickLaunch) => edit(Edit::Launcher(Input::Apps)),
                    _ => Message::Preview,
                }
            });
        (Some(card), note)
    }

    fn editor_problem(&self, w: Widget) -> Option<Element<'static, Message>> {
        let (widget, text) = self.tools.personal.problem?;
        (widget == w).then(|| label(text, 13., desktop::WARN))
    }

    fn repository_form(&self) -> Element<'_, Message> {
        let draft = &self.tools.personal;
        let (name, cli) = draft.repository(&self.config);
        let saved = self.config.github.repository.as_ref();
        let dirty = saved.is_none_or(|repo| repo.name != name || repo.cli != cli);
        let mut parts = vec![
            labelled(
                "Repository",
                input(
                    "github-repository",
                    "owner/repository",
                    name,
                    Edit::Repo,
                    Edit::SaveRepo,
                ),
            ),
            group_row_state(
                "Use GitHub CLI",
                if cli {
                    "Uses the account already signed in with gh for private access and your contributions. Halcyon never stores the token."
                } else {
                    "Public repositories only. Halcyon contacts github.com while the widget is visible."
                },
                toggler(cli).on_toggle(|v| edit(Edit::Cli(v))).into(),
            ),
        ];
        parts.extend(self.editor_problem(Widget::Github));
        let mut controls = vec![
            button::suggested(if saved.is_some() {
                "Save repository"
            } else {
                "Follow repository"
            })
            .id("github-save".into())
            .on_press_maybe((!name.trim().is_empty() && dirty).then_some(edit(Edit::SaveRepo)))
            .into(),
        ];
        if saved.is_some() {
            controls.push(if dirty {
                button::standard("Cancel")
                    .on_press(edit(Edit::Cancel(Widget::Github)))
                    .into()
            } else {
                button::standard("Stop following")
                    .id("github-forget".into())
                    .on_press(edit(Edit::ForgetRepo))
                    .into()
            });
        }
        parts.push(actions(controls));
        group(Some("Repository activity"), parts)
    }

    fn countdown_form<'a>(&'a self) -> Element<'a, Message> {
        let draft = &self.tools.personal;
        let (title, date, time) = draft.event(&self.config);
        let saved = self.config.countdown.event.as_ref();
        use crate::widgets::countdown::Field;
        let dirty = match saved {
            Some(e) => {
                e.title != title || e.date != date || e.time.as_deref().unwrap_or("") != time
            }
            None => !title.is_empty() || !date.is_empty() || !time.is_empty(),
        };
        let validation = draft.validate_event(&self.config);
        let attempted = draft.problem.is_some_and(|(w, _)| w == Widget::Countdown);
        let field =
            |which: Field, touched: bool, id: &'static str, element: Element<'a, Message>| {
                let mut column = column::with_children(vec![element]).spacing(4);
                if let Err((bad, why)) = &validation
                    && *bad == which
                    && (attempted || touched)
                {
                    column = column.push(container(label(*why, CAPTION, desktop::WARN)).id(id));
                }
                column.width(Length::Fill)
            };
        let mut parts = vec![
            field(
                Field::Title,
                draft.title.is_some(),
                "countdown-title-error",
                labelled(
                    "Event",
                    input(
                        "countdown-title",
                        "Trip, birthday or milestone",
                        title,
                        Edit::Title,
                        Edit::SaveEvent,
                    ),
                ),
            )
            .into(),
        ];
        let date_input = field(
            Field::Date,
            draft.date.is_some(),
            "countdown-date-error",
            labelled(
                "Date · YYYY-MM-DD",
                input(
                    "countdown-date",
                    "2027-06-12",
                    date,
                    Edit::Date,
                    Edit::SaveEvent,
                ),
            ),
        );
        let time_input = field(
            Field::Time,
            draft.time.is_some(),
            "countdown-time-error",
            labelled(
                "Time · optional",
                input("countdown-time", "14:30", time, Edit::Time, Edit::SaveEvent),
            ),
        );
        parts.push(adaptive::columns(
            date_input.into(),
            time_input.into(),
            [169., 123.],
            false,
        ));
        let tomorrow = Local::now().date_naive() + chrono::Duration::days(1);
        let mut controls = vec![
            button::suggested("Save event")
                .id("countdown-save".into())
                .on_press_maybe((dirty && validation.is_ok()).then_some(edit(Edit::SaveEvent)))
                .into(),
        ];
        if date.is_empty() {
            controls.push(
                button::standard("Tomorrow")
                    .on_press(edit(Edit::Date(tomorrow.to_string())))
                    .into(),
            );
        }
        if saved.is_some() || dirty {
            controls.push(if dirty {
                button::standard("Cancel")
                    .id("countdown-cancel".into())
                    .on_press(edit(Edit::Cancel(Widget::Countdown)))
                    .into()
            } else {
                button::standard("Clear event")
                    .id("countdown-clear".into())
                    .on_press(edit(Edit::ClearEvent))
                    .into()
            });
        }
        parts.push(actions(controls));
        group(Some("Count down to"), parts)
    }

    fn habits_form(&self) -> Element<'_, Message> {
        let editor = &self.tools.personal;
        let list = &self.config.habits.items;
        let mut rows = vec![];
        let cancel = || {
            button::standard("Cancel")
                .on_press(edit(Edit::Cancel(Widget::Habits)))
                .into()
        };
        let form = || {
            row::with_children(vec![
                container(input(
                    "habit-name",
                    "Habit name",
                    &editor.name,
                    Edit::Name,
                    Edit::SaveHabit,
                ))
                .width(Length::Fill)
                .into(),
                button::suggested(if editor.editing.is_some() {
                    "Save"
                } else {
                    "Add"
                })
                .id("habit-save".into())
                .on_press_maybe((!editor.name.trim().is_empty()).then_some(edit(Edit::SaveHabit)))
                .into(),
            ])
            .align_y(Alignment::Center)
            .spacing(8)
            .into()
        };

        for (i, item) in list.iter().enumerate() {
            let id = item.id;
            if editor.removing == Some(id) {
                rows.push(
                    column::with_children(vec![
                        label(
                            format!("Remove “{}” from your daily list?", item.name),
                            14.,
                            FG,
                        ),
                        actions(vec![
                            cancel(),
                            button::destructive("Remove")
                                .id("habit-confirm".into())
                                .on_press(edit(Edit::Confirm(id)))
                                .into(),
                        ]),
                    ])
                    .spacing(8)
                    .into(),
                );
            } else if editor.editing == Some(id) {
                rows.push(
                    column::with_children(vec![form(), cancel()])
                        .spacing(6)
                        .into(),
                );
            } else {
                let button =
                    |icon_name: &'static str, title: &'static str, action: Option<Edit>| {
                        button::icon(icon::from_name(icon_name).size(16))
                            .name(title)
                            .id(format!("habit-{id}-{icon_name}").into())
                            .on_press_maybe(action.map(edit))
                            .into()
                    };
                let controls = actions(vec![
                    button(
                        "go-up-symbolic",
                        "Move up",
                        (i > 0).then_some(Edit::Move(id, true)),
                    ),
                    button(
                        "go-down-symbolic",
                        "Move down",
                        (i + 1 < list.len()).then_some(Edit::Move(id, false)),
                    ),
                    button("edit-symbolic", "Rename habit", Some(Edit::Rename(id))),
                    button(
                        "window-close-symbolic",
                        "Remove habit",
                        Some(Edit::Remove(id)),
                    ),
                ]);
                rows.push(group_row_state(&item.name, "", controls));
            }
        }
        if editor.editing.is_none() && list.len() < habits::LIMIT {
            rows.push(form());
        }
        rows.extend(self.editor_problem(Widget::Habits));
        rows.push(label("Tap a habit to check it off for today. Tap again to undo. History stays on this computer.",13.,MUTED));
        group(Some("Daily list"), rows)
    }
}
