//! A deliberately small presentation surface. It is independent of the
//! user's widgets, menus, chosen fonts, images and per-widget templates.
use super::*;
use crate::activity_island::{
    bridge::{Command, Event},
    timer::Timer,
    timer_clock,
};
use crate::config::edge_menu::DEFAULT_TIMER_MINUTES;
use crate::screen_sharing::Action;
use crate::tools::{focus, music};
use cosmic::widget::{button, icon};

#[derive(Debug, Clone, Copy)]
pub enum Control {
    Timer(Option<Timer>),
    Focus(bool),
    Media,
}

/// The bar can control a player even if the user has hidden Music. Only
/// the transport state crosses over, never a player name, art or error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Playback {
    Idle,
    Pending,
    Updated(bool),
    Unavailable,
}

/// Ignore deferred gestures, stale popup actions and commands from the old
/// view. Continue to process worker completions, monitor changes and alarms.
pub(super) fn blocked(message: &Message) -> bool {
    use Message::*;
    match message {
        Activity(Event::Command(command)) => !matches!(
            command,
            Command::TimerStart { .. }
                | Command::TimerPause
                | Command::TimerResume
                | Command::TimerCancel
                | Command::TimerAdd { .. }
        ),
        Personal((_, crate::widgets::runtime::Event::Click(_))) => true,
        _ => matches!(
            message,
            SurfaceMessage(..)
                | SurfaceInput(..)
                | Pointer(..)
                | KeyInput(..)
                | Hover(..)
                | EdgeClick(_)
                | EdgeHover(..)
                | EdgeTip(_)
                | EdgeItem(_)
                | EdgeCustomize
                | Peek(_)
                | PeekPage(_)
                | PeekInside
                | LookSwitcher
                | LookSwitcherSaved(..)
                | LookSwitcherPress(_)
                | DrawerToggle
                | WidgetMenu(_)
                | CheckoutMenu(_)
                | WidgetMenuPick(_)
                | Tool(_)
                | Stack(..)
                | StackWheel(..)
                | ToggleWidget(_)
                | FocusWidget(_)
                | ShowControls
                | Arrange
                | ArrangeDisplay(_)
                | ArrangeIdentity(_)
                | ArrangePick(..)
                | ResetLayout
                | LayoutPress(_)
                | LayoutResizePress(_)
                | LayoutSelect(_)
                | LayoutResize(_)
                | LayoutResizeMode
                | LayoutAutomatic
                | LayoutUndo
                | LayoutShow(..)
                | LayoutAddMenu
                | LayoutTips
                | LayoutFront
                | LayoutFinish(_)
                | LayoutResume
                | LayoutDefaults
                | LayoutSnap(_)
                | LayoutKey(..)
                | SidebarPress(_)
                | LocateWidget(_)
                | ReadingDetails(_)
                | Open(_)
                | OpenCheckout(_)
                | ResumeCheckout(_)
                | ResumeWithEditor(_)
                | AgendaLink(..)
                | CopyPath(_)
                | Terminal(_)
                | LaunchApp(_)
                | ProjectExpanded(..)
                | ReadProjectGroup(_)
                | NoticeRetry
                | NoticeDetails
                | SetWidgetsVisible(_)
                | SetWidgetVisible(..)
                | SaveOrder(_)
                | RequestCapture
                | CaptureScreens
                | Captured(..)
        ),
    }
}

impl Cards {
    pub(super) fn change_sharing(&mut self, action: Action) -> Task<Message> {
        if !self.sharing.update(action) {
            return Task::none();
        }
        self.activity_dirty = true;
        let mut tasks = Vec::new();
        if self.sharing.enabled {
            self.retire_drawer();
            self.pause_note();
            // Don't call leave_tool or close_peek: they intentionally discard
            // a scratchpad edit. This is a suspension, not a cancellation.
            self.interacting_tool = None;
            if let Some(peek) = self.peek.take() {
                tasks.push(edge::destroy(peek.id));
            }
            tasks.push(self.close_look_switcher());
            // Disconnect the history listener. Its replacement skips the
            // current selection, and queued copies carry an obsolete ticket.
            let personal = &mut self.tools.personal;
            personal.clips.generation = personal.clips.generation.wrapping_add(1);
            personal.pad.history.generation = personal.pad.history.generation.wrapping_add(1);
            personal.pad.receiving = false;
            personal.pad.dropping = false;
            tasks.push(self.close_widget_menu());
            tasks.push(self.handle_update(Message::CloseReading));
            self.cancel_layout_drag();
        }
        tasks.push(self.share_floating_shelf());
        if self.layout_editor.active {
            // Retire exclusive keyboard input and restore the same draft
            // after sharing, including the case where Settings had focus.
            tasks.push(self.replace_arrange_surface());
        }
        tasks.push(self.sync_edge_visibility());
        tasks.extend(self.sync_tool_surfaces());
        Task::batch(tasks)
    }

    pub(super) fn sync_sharing_bar(&mut self) -> Task<Message> {
        let wanted = self.sharing.enabled && self.output_known && self.selected_output.is_some();
        if self
            .sharing_bar
            .is_some_and(|(_, epoch)| wanted && epoch == self.display_generation)
        {
            return Task::none();
        }
        let close = self
            .sharing_bar
            .take()
            .map_or_else(Task::none, |(id, _)| edge::destroy(id));
        self.sharing_playback = Playback::Idle;
        if !wanted {
            return close;
        }
        let id = window::Id::unique();
        self.sharing_bar = Some((id, self.display_generation));
        let width = self.screen_size[0].clamp(240., 536.) as u32;
        close.chain(get_layer_surface(SctkLayerSurfaceSettings {
            id,
            output: self.layer_output(),
            layer: Layer::Bottom,
            anchor: Anchor::TOP,
            margin: IcedMargin {
                top: 20,
                ..Default::default()
            },
            size: Some((Some(width), Some(64))),
            keyboard_interactivity: KeyboardInteractivity::None,
            exclusive_zone: 0,
            namespace: "halcyon-screen-sharing".into(),
            ..Default::default()
        }))
    }

    pub(super) fn sharing_clock(&self) -> Subscription<Message> {
        let running =
            self.activity.timer.is_some_and(|t| t.running()) || self.tools.focus.running();
        if running {
            cosmic::iced::time::every(Duration::from_secs(1)).map(|_| Message::SharingClock)
        } else {
            crate::widgets::runtime::clock(true).map(|_| Message::SharingClock)
        }
    }

    pub(super) fn sharing_control(&mut self, control: Control) -> Task<Message> {
        if !self.sharing.enabled || self.rain.lifecycle.locked || self.rain.lifecycle.sleeping {
            return Task::none();
        }
        self.activity_dirty = true;
        match control {
            Control::Timer(expected) if self.activity.timer == expected => {
                let command = match expected {
                    None => Command::TimerStart {
                        ms: i64::from(DEFAULT_TIMER_MINUTES) * 60_000,
                    },
                    Some(t) if t.done => Command::TimerCancel,
                    Some(t) if t.running() => Command::TimerPause,
                    Some(_) => Command::TimerResume,
                };
                self.timer_command(Some(&command));
            }
            Control::Focus(running) if running == self.tools.focus.running() => {
                return self.focus_command(if running { "pause" } else { "start" });
            }
            Control::Media => return self.sharing_media(),
            _ => {}
        }
        Task::none()
    }

    fn sharing_media(&mut self) -> Task<Message> {
        let Some((id, _)) = self.sharing_bar else {
            return Task::none();
        };
        if self.sharing_playback == Playback::Pending {
            return Task::none();
        }
        self.sharing_playback = Playback::Pending;
        let pinned = self.tools.pinned.clone();
        let preferred = self.config.music.player.clone();
        let recent = self.tools.recent.clone();
        cosmic::task::future(async move {
            let result =
                music::press(false, pinned.as_deref(), preferred.as_deref(), &recent).await;
            let status = result.ok().and_then(|players| {
                let player =
                    music::choose(&players, pinned.as_deref(), preferred.as_deref(), &recent)?;
                Some(Playback::Updated(player.status == music::Playback::Playing))
            });
            Message::SharingPlayback(id, status.unwrap_or(Playback::Unavailable))
        })
    }

    fn sharing_media_button(&self) -> Element<'_, Message> {
        // Without a Music widget or Activity Island media source we don't
        // know which action a press will perform. Don't guess, or start a
        // metadata subscription just for a glyph.
        let status = match self.sharing_playback {
            Playback::Idle if self.music_demand() => self
                .current_player()
                .map(|p| Playback::Updated(p.status == music::Playback::Playing))
                .unwrap_or(Playback::Idle),
            other => other,
        };
        let symbol = |glyph: &'static str, size| -> Element<'static, Message> {
            icon::from_name(glyph).symbolic(true).size(size).into()
        };
        let play = "media-playback-start-symbolic";
        let pause = "media-playback-pause-symbolic";
        let (glyph, action) = match status {
            Playback::Updated(true) => (symbol(pause, 18), "Pause media"),
            Playback::Updated(false) => (symbol(play, 18), "Play media"),
            Playback::Pending => (symbol("content-loading-symbolic", 18), "Waiting for player"),
            Playback::Unavailable => (
                symbol("view-refresh-symbolic", 18),
                "Check your player and try again",
            ),
            Playback::Idle => (
                row::with_children(vec![symbol(play, 14), symbol(pause, 14)]).into(),
                "Play or pause media",
            ),
        };
        crate::tip::tip(
            button::custom(container(glyph).center_x(36.).center_y(36.))
                .class(cosmic::theme::Button::Icon)
                .padding(0)
                .name(action)
                .id("sharing-media".into())
                .on_press_maybe(
                    (status != Playback::Pending)
                        .then_some(Message::SharingControl(Control::Media)),
                ),
            action,
        )
    }

    pub(super) fn sharing_controls(&self) -> Element<'_, Message> {
        let now = Local::now();
        let time = if self.config.clock.format_24h {
            "%H:%M"
        } else {
            "%-I:%M %p"
        };
        let width = self.screen_size[0];
        let mut stamp = now.format(time).to_string();
        if self.sharing.error {
            stamp = "Try again".to_owned();
        } else if width >= 500. && self.sharing_playback == Playback::Unavailable {
            stamp.push_str(" · Check player");
        }
        let mut content: Vec<Element<'_, Message>> = vec![
            icon::from_name("security-high-symbolic")
                .symbolic(true)
                .size(22)
                .into(),
            column::with_children(vec![
                text::body(if width >= 490. {
                    "Screen sharing"
                } else {
                    "Sharing"
                })
                .size(14.)
                .into(),
                text::body(stamp).size(13.).into(),
            ])
            .spacing(1)
            .into(),
            cosmic::widget::space().width(Length::Fill).into(),
        ];
        if width >= 372. {
            let focus = &self.tools.focus;
            let (clock, glyph, action, control) = if let Some(t) = self.activity.timer {
                let (icon, name) = if t.done {
                    ("window-close-symbolic", "Dismiss timer")
                } else if t.running() {
                    ("media-playback-pause-symbolic", "Pause timer")
                } else {
                    ("media-playback-start-symbolic", "Resume timer")
                };
                (
                    timer_clock(t.remaining(now.timestamp_millis())),
                    icon,
                    name,
                    Control::Timer(Some(t)),
                )
            } else if matches!(
                focus.status,
                focus::Status::Running { .. } | focus::Status::Paused { .. }
            ) {
                let running = focus.running();
                (
                    timer_clock(focus.remaining(now.timestamp_millis(), &self.config.focus)),
                    if running {
                        "media-playback-pause-symbolic"
                    } else {
                        "media-playback-start-symbolic"
                    },
                    if running {
                        "Pause focus"
                    } else {
                        "Resume focus"
                    },
                    Control::Focus(running),
                )
            } else {
                (
                    format!("{DEFAULT_TIMER_MINUTES} min"),
                    "alarm-symbolic",
                    "Start timer",
                    Control::Timer(None),
                )
            };
            let timer = button::custom(
                row::with_children(vec![
                    icon::from_name(glyph).symbolic(true).size(16).into(),
                    text::body(clock).size(14.).into(),
                ])
                .align_y(Alignment::Center)
                .spacing(7),
            )
            .name(action)
            .class(cosmic::theme::Button::Standard)
            .padding([8, 10])
            .id("sharing-timer".into())
            .on_press(Message::SharingControl(control));
            content.push(crate::tip::tip(timer, action));
        }
        if width >= 428. {
            content.push(self.sharing_media_button());
        }
        content.push(
            button::standard("End mode")
                .id("sharing-end".into())
                .on_press(Message::Sharing(Action::Set(false)))
                .into(),
        );
        let row = row::with_children(content)
            .align_y(Alignment::Center)
            .spacing(10);
        container(row)
            .padding([8, 12, 8, 17])
            .center_y(Length::Fill)
            .width(Length::Fill)
            .class(cosmic::theme::Container::custom(|theme| {
                let c = theme.cosmic();
                cosmic::iced::widget::container::Style {
                    background: Some(Background::Color(c.bg_color().into())),
                    text_color: Some(c.on_bg_color().into()),
                    icon_color: Some(c.accent_text_color().into()),
                    border: Border {
                        width: 1.,
                        color: c.bg_divider().into(),
                        radius: 22.into(),
                    },
                    ..Default::default()
                }
            }))
            .into()
    }
}
