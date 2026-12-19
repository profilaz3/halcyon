use super::*;

impl Pane<'_> {
    pub(super) fn habits(&self) -> Card {
        let p = self.p;
        let w = Widget::Habits;
        let items = &self.config.habits.items;
        let days = &self.state.habits;
        if items.is_empty() {
            return self.setup(
                w,
                "Start with something small to do each day.",
                "Add a habit",
            );
        }
        if days.error {
            return self.message(
                w,
                "Couldn’t read or save today's checkmarks.",
                Some(("Try again", Action::RetryHistory)),
            );
        }
        if !days.loaded {
            return self.message(w, "Reading today's list…", None);
        }
        let today = Local::now().date_naive();
        let count = items
            .iter()
            .filter(|item| days.history.done(item.id, today))
            .count();
        let capacity = ((self.h - 42.) / 35.).floor().max(1.) as usize;
        let (range, page) = self.page(w, items.len(), capacity);
        let summary = if count == items.len() {
            "All done".into()
        } else {
            format!("{count} of {}", items.len())
        };
        let mut actions = vec![line(summary, 13., p.accent)];
        actions.extend(page);
        actions.push(tool(
            "edit-symbolic",
            "Edit habits",
            Action::Settings(w),
            p.muted,
        ));
        let mut rows = vec![
            self.heading("Today", actions),
            track(count as f32 / items.len() as f32, p.accent, p),
        ];
        let row_height = ((self.h - 37.) / range.len() as f32 - 5.).clamp(28., 48.);
        for item in &items[range] {
            let done = days.history.done(item.id, today);
            let mut pieces = vec![
                checkbox(done, p),
                wide(line(
                    &item.name,
                    14.,
                    if done { p.muted } else { p.foreground },
                )),
            ];
            if self.config.habits.show_streaks {
                let streak = days.history.streak(item.id, today);
                if self.w >= 280. {
                    let days = (0..7)
                        .rev()
                        .map(|n| days.history.done(item.id, today - Duration::days(n)))
                        .collect::<Vec<_>>();
                    pieces.push(graphs::week(days, p));
                }
                if streak > 0 || self.w >= 280. {
                    let length = if streak == 0 {
                        "—".into()
                    } else {
                        format!("{streak} {}", if streak == 1 { "day" } else { "days" })
                    };
                    pieces.push(
                        container(line(length, 12., if done { p.accent } else { p.muted }))
                            .align_x(Alignment::End)
                            .width(if self.w >= 280. { 53. } else { 48. })
                            .into(),
                    );
                }
            }
            let action = (!days.busy).then_some(Action::Habit(item.id, today, !done));
            let label = format!("{} {}", if done { "Undo" } else { "Complete" }, item.name);
            let row = container(across(pieces, 10))
                .center_y(row_height)
                .width(Length::Fill)
                .into();
            rows.push(identified(
                row_action(row, action, label),
                format!("habit-{}", item.id),
            ));
        }
        down(rows, 5)
    }

    pub(super) fn clipboard(&self) -> Card {
        let p = self.p;
        let w = Widget::Clipboard;
        let clips = &self.state.clips;
        if !self.config.clipboard.capture {
            return self.setup(
                w,
                "History is off. Choose what to keep on this desktop.",
                "Set up history",
            );
        }
        if clips.private {
            return self.message(w, "History is hidden during fullscreen or while this session is locked or unavailable.", None);
        }
        if clips.supported == Some(false) {
            return self.message(
                w,
                "This session doesn’t offer clipboard history.",
                Some(("Try again", Action::RetryClips)),
            );
        }
        let mut actions = vec![identified(
            chip(
                None,
                if clips.paused { "Resume" } else { "Pause" },
                Some(Action::PauseClips),
                p,
                false,
            ),
            "clipboard-pause",
        )];
        if !clips.items.is_empty() {
            actions.push(identified(
                chip(None, "Clear", Some(Action::Clear), p, false),
                "clipboard-clear",
            ));
        }
        let mut rows = vec![self.heading("Clipboard", actions)];
        if clips.items.is_empty() {
            let note = if clips.paused {
                "Paused. New copies won’t be saved."
            } else if clips.supported.is_none() {
                "Connecting to the clipboard…"
            } else {
                "Copy text, a link or a PNG image to see it here."
            };
            rows.push(pad());
            rows.push(label(note, 13., p.muted));
            rows.push(pad());
            return down(rows, 6);
        }
        let capacity = ((self.h - 61.) / 34.).floor().max(1.) as usize;
        let (range, page) = self.page(w, clips.items.len(), capacity);
        let start = range.start;
        let footer = if page.is_some() { 26. } else { 16. };
        let row_height = ((self.h - 34. - footer) / range.len() as f32 - 4.).clamp(28., 44.);
        for (i, (id, clip)) in clips.items[range].iter().enumerate() {
            let preview = self.config.clipboard.show_preview;
            let link = matches!(clip,clipboard::Clip::Text(t) if t.starts_with("https://") || t.starts_with("http://"));
            let (visual, kind) = match clip {
                clipboard::Clip::Png {
                    preview: handle, ..
                } if preview => (
                    cosmic::widget::image(handle.clone())
                        .width(24.)
                        .height(22.)
                        .into(),
                    "Image",
                ),
                clipboard::Clip::Png { .. } => {
                    (ink_icon("image-x-generic-symbolic", 16, p.muted), "Image")
                }
                _ if link => (graphs::link(p.accent), "Link"),
                _ => (ink_icon("text-x-generic-symbolic", 16, p.muted), "Text"),
            };
            let title = if preview {
                clip.label()
            } else {
                format!("{kind} · {}", start + i + 1)
            };
            let name = format!("Copy {kind} {}", start + i + 1);
            let tail = if clips.copied == Some(*id) {
                line("Copied", 12., p.accent)
            } else {
                ink_icon("edit-copy-symbolic", 14, p.muted)
            };
            let body = container(across(
                vec![visual, wide(line(title, 13., p.foreground)), tail],
                8,
            ))
            .center_y(row_height)
            .width(Length::Fill)
            .into();
            rows.push(across(
                vec![
                    wide(identified(
                        row_action(body, Some(Action::Copy(*id)), name),
                        format!("clip-copy-{id}"),
                    )),
                    identified(
                        tool(
                            "window-close-symbolic",
                            "Remove from history",
                            Action::Remove(*id),
                            p.muted,
                        ),
                        format!("clip-remove-{id}"),
                    ),
                ],
                6,
            ));
        }
        rows.push(pad());
        let status = if clips.copy_failed {
            "Copy failed · try again"
        } else if clips.paused {
            "Paused"
        } else if self.config.clipboard.show_preview {
            "Only on this desktop"
        } else {
            "Previews hidden"
        };
        rows.push(across(
            vec![wide(line(
                status,
                12.,
                if clips.copy_failed {
                    warning()
                } else {
                    p.muted
                },
            ))]
            .into_iter()
            .chain(page)
            .collect(),
            4,
        ));
        down(rows, 4)
    }

    pub(super) fn audio(&self) -> Card {
        use mixer::{Control, Kind};
        let audio = &self.state.audio;
        let w = Widget::Mixer;
        let p = self.p;
        let Some(mix) = &audio.mix else {
            return self.message(
                w,
                audio.error.unwrap_or("Connecting to audio…"),
                audio.error.map(|_| ("Try again", Action::AudioRefresh)),
            );
        };
        let mut channels = Vec::new();
        channels.extend(mix.main(Kind::Output));
        if self.config.mixer.show_microphone {
            channels.extend(mix.main(Kind::Input));
        }
        channels.extend(mix.channels.iter().filter(|c| c.target.kind == Kind::App));
        if channels.is_empty() && mix.next_output().is_none() {
            return self.message(
                w,
                "No output or active audio applications.",
                Some(("Refresh", Action::AudioRefresh)),
            );
        }
        let footer = audio.error.is_some() || mix.next_output().is_some();
        let list_height = self.h - if footer { 66. } else { 36. };
        let capacity = (list_height / 34.).floor().max(1.) as usize;
        let (range, page) = self.page(w, channels.len(), capacity);
        let row_height = (list_height / range.len().max(1) as f32 - 4.).clamp(28., 44.);
        let mut rows = vec![self.heading("Audio mixer", page.into_iter().collect())];
        let mut levels = Vec::new();
        for c in &channels[range] {
            // Keep slider drag state with its stream across insertions and exits.
            use std::hash::{Hash, Hasher};
            let mut hash = std::hash::DefaultHasher::new();
            c.target.identity.hash(&mut hash);
            let key = (c.target.kind, c.target.index, hash.finish());
            let target = c.target.clone();
            let microphone = target.kind == Kind::Input;
            let sound = if microphone {
                if c.muted {
                    "microphone-sensitivity-muted-symbolic"
                } else {
                    "audio-input-microphone-symbolic"
                }
            } else if c.muted {
                "audio-volume-muted-symbolic"
            } else {
                "audio-volume-high-symbolic"
            };
            let level = audio
                .drag
                .as_ref()
                .filter(|(t, _)| t == &target)
                .map_or(c.level, |(_, v)| *v);
            let action = Action::AudioChange(target.clone(), Control::Mute(!c.muted));
            let mute_label = format!("{} {}", if c.muted { "Unmute" } else { "Mute" }, c.label);
            let mute = tool(
                sound,
                &mute_label,
                action,
                if c.muted { warning() } else { p.accent },
            );
            let t = target.clone();
            let slider = cosmic::widget::slider(0..=100, level.min(100), move |level| {
                Action::AudioSlide(t.clone(), level)
            })
            .on_release(Action::AudioCommit(target.clone()))
            .class(volume_style(p, c.muted))
            .height(26.)
            .width(Length::Fill);
            let id = format!("mixer-{:?}-{}", target.kind, target.index);
            let label = if microphone && self.w < 305. {
                "Mic"
            } else {
                &c.label
            };
            let name = container(line(
                label,
                13.,
                if c.muted { p.muted } else { p.foreground },
            ))
            .width((self.w * 0.29).clamp(62., 156.))
            .into();
            let number = container(line(format!("{level}%"), 12., p.muted))
                .align_x(Alignment::End)
                .width(41.)
                .into();
            let mut parts = vec![identified(mute, format!("{id}-mute")), name];
            let step = |up: bool| {
                tool(
                    if up {
                        "list-add-symbolic"
                    } else {
                        "list-remove-symbolic"
                    },
                    if up { "Raise volume" } else { "Lower volume" },
                    Action::AudioChange(
                        target.clone(),
                        Control::Volume(if up {
                            level.saturating_add(5).min(100)
                        } else {
                            level.saturating_sub(5).min(100)
                        }),
                    ),
                    p.muted,
                )
            };
            if self.w >= 330. {
                parts.push(step(false));
            }
            parts.push(wide(identified(slider.into(), format!("{id}-level"))));
            if self.w >= 330. {
                parts.push(step(true));
            }
            parts.push(number);
            levels.push((
                key,
                container(across(parts, 6))
                    .center_y(row_height)
                    .width(Length::Fill)
                    .into(),
            ));
        }
        rows.push(
            cosmic::iced::widget::keyed_column(levels)
                .spacing(4)
                .width(Length::Fill)
                .into(),
        );
        rows.push(pad());
        if let Some(reason) = audio.error {
            rows.push(press(
                line(reason, 12., warning()),
                Some(Action::AudioRefresh),
                "Refresh audio",
            ));
        } else if let Some(next) = mix.next_output() {
            let body = across(
                vec![
                    ink_icon("audio-speakers-symbolic", 16, p.muted),
                    wide(line(format!("Switch to {}", next.label), 13., p.accent)),
                    ink_icon("go-next-symbolic", 14, p.muted),
                ],
                7,
            );
            let switch = Action::AudioChange(next.target.clone(), Control::Default);
            rows.push(identified(
                row_action(
                    container(body).center_y(26.).width(Length::Fill).into(),
                    (!audio.busy).then_some(switch),
                    "Switch output",
                ),
                "mixer-switch",
            ));
        } else if self.h > 110. && !channels.iter().any(|c| c.target.kind == Kind::App) {
            rows.push(line("Playing apps will appear here", 12., p.muted));
        }
        down(rows, 4)
    }
}

fn volume_style(p: Palette, muted: bool) -> cosmic::theme::style::iced::Slider {
    use cosmic::iced::widget::slider;
    use std::rc::Rc;

    let style = move |radius| {
        let active = if muted { p.muted } else { p.accent };
        slider::Style {
            rail: slider::Rail {
                backgrounds: (
                    Background::Color(active),
                    Background::Color(mix(p.muted, p.background, 0.28)),
                ),
                border: Border {
                    radius: 2.into(),
                    ..Default::default()
                },
                width: 4.,
            },
            handle: slider::Handle {
                shape: slider::HandleShape::Circle { radius },
                background: Background::Color(active),
                border_width: 1.,
                border_color: p.background,
            },
            breakpoint: slider::Breakpoint {
                color: Color::TRANSPARENT,
            },
        }
    };
    cosmic::theme::style::iced::Slider::Custom {
        active: Rc::new(move |_| style(7.)),
        hovered: Rc::new(move |_| style(8.)),
        dragging: Rc::new(move |_| style(9.)),
    }
}
