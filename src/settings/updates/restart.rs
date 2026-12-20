//! A successful exec replaces the owner. Until then neither the window nor
//! the settings lock is closed. See ADR 0037.
use super::{Check, Message as Update};
use crate::settings::{Message, Page, Settings};
use crate::upgrade::{Ledger, Plan, Program};
use cosmic::app::Task;
use cosmic::iced::{Event, Subscription, keyboard, mouse, touch};
use std::time::Duration;

const GRACE: Duration = Duration::from_secs(20);

#[derive(Clone, Debug)]
pub enum Action {
    WindowReady,
    Replaced(Program),
    Interacted,
    Idle,
    Later,
    Request,
    Checked(Option<Program>),
}

fn event(action: Action) -> Message {
    Message::Updates(Update::Restart(action))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Current,
    Offered,
    Waiting,
    Later,
    Checking {
        automatic: bool,
    },
    Failed(&'static str),
}

#[derive(Default)]
pub(in crate::settings) struct State {
    phase: Phase,
    interacted: bool,
    pub(in crate::settings) view: Option<crate::settings_lifecycle::RestartView>,
}

impl State {
    pub(in crate::settings) fn available(&self) -> bool {
        self.phase != Phase::Current
    }

    pub(in crate::settings) fn show(&self) -> bool {
        !matches!(self.phase, Phase::Current | Phase::Later)
    }

    pub(in crate::settings) fn checking(&self) -> bool {
        matches!(self.phase, Phase::Checking { .. })
    }

    pub(in crate::settings) fn notice(&self) -> &'static str {
        match self.phase {
            Phase::Waiting => "Update ready. Settings will restart after 20 seconds of inactivity.",
            Phase::Checking { .. } => "Checking the installed app…",
            Phase::Failed(problem) => problem,
            _ => "Halcyon was updated. Settings is still running the previous build.",
        }
    }

    pub(in crate::settings) fn interacted(&mut self) {
        self.interacted = true;
        if matches!(
            self.phase,
            Phase::Waiting | Phase::Checking { automatic: true }
        ) {
            self.phase = Phase::Offered;
        }
    }
}

// A window-only form must remain in the current process until the user
// saves or cancels it. Never put credentials or draft text in a command.
impl Settings {
    pub(in crate::settings) fn restart_form(&self) -> Option<Page> {
        let personal = &self.tools.personal;
        let calendar = &self.calendar;
        if personal.title.is_some() || personal.date.is_some() || personal.time.is_some() {
            Some(Page::Countdown)
        } else if personal.repo.is_some() || personal.cli.is_some() {
            Some(Page::Github)
        } else if !personal.name.is_empty() || personal.editing.is_some() {
            Some(Page::Habits)
        } else if !personal.launcher.address.is_empty() || !personal.launcher.label.is_empty() {
            Some(Page::QuickLaunch)
        } else if self.tools.tiles.draft != Default::default() {
            Some(Page::Tiles)
        } else if !self.tools.market_key.0.is_empty()
            || !self.tools.market_symbols.is_empty()
            || !self.tools.market_alert_drafts.is_empty()
        {
            Some(Page::Markets)
        } else if calendar.subscription_form
            || calendar.caldav_form
            || calendar.file_pending.is_some()
            || !calendar.folder_found.is_empty()
            || calendar.pending.is_some()
        {
            Some(Page::Calendar)
        } else if !self.watch_draft.1.is_empty() {
            Some(Page::Devbox)
        } else if !self.folder_input.is_empty() || self.project_command_input.is_some() {
            Some(Page::Projects)
        } else if self.edge_menu.title.is_some() || self.edge_menu.draft.is_some() {
            Some(Page::EdgeMenu)
        } else if self.workspace_launch.edit.is_some() {
            Some(Page::DesktopProfiles)
        } else if !self.assisted.instruction.is_empty() {
            Some(Page::Builder)
        } else if self.desktop.items_held() || self.desktop.dirty() {
            Some(Page::of_bar(self.desktop.selected))
        } else {
            None
        }
    }

    pub(in crate::settings) fn restart_busy(&self) -> bool {
        self.sharing.enabled
            || self.wizard.is_some()
            || self.inspection.is_some()
            || self.busy
            || self.native_busy
            || !self.native_deferred.is_empty()
            || !self.native_tasks.is_empty()
            || self.usage_busy
            || self.tools.saving()
            || self.tools.autosave_pending()
            || self.tools.market_busy
            || self.tools.personal.launcher.picking
            || self.tools.tiles.choosing
            || self.calendar.busy
            || self.calendar.connecting
            || self.calendar.caldav_searching
            || self.folder_pending
            || self.edge_menu.folder_pending
            || self.assisted.busy()
            || self.profiles.busy()
            || self.workspace_launch.running.is_some()
            || self.style_trial.is_some()
            || self.shortcuts.recording()
            || self.placement.dragging()
            || self.clock_stage.dragging()
            || self.updates.check == Check::Checking
            || self.updates.store_busy
            || self.updates.islands.busy()
            || self.appearance_editing
            || self.notice_editing
            || self.save_at.is_some()
            || self.material_draft.is_some()
    }

    fn idle_for_restart(&self) -> bool {
        !self.updates.restart.interacted
            && matches!(
                self.page,
                Page::Home | Page::Overview | Page::AppearanceMenu | Page::DesktopMenu
            )
            && !self.search_open
            && self.search_query.is_empty()
            && self.library_query.is_empty()
            && !self.arranging
            && self.canvas.is_none()
            && self.history.is_empty()
            && self.sidebar_menu.is_none()
            && !self.error
            && self.config.design_problem.is_none()
            && self.session_drafts.recovered == 0
            && self.session_drafts.error.is_none()
            && !self.tools.dirty()
            && self.restart_form().is_none()
            && !self.restart_busy()
    }

    pub(in crate::settings) fn restart_subscription(&self) -> Subscription<Message> {
        let mut subscriptions = Vec::new();
        let state = &self.updates.restart;
        if state.view.is_some() {
            // A command in init may run before the compositor has created
            // the toplevel. Wait for its first frame only.
            subscriptions.push(cosmic::iced::window::frames().map(|_| event(Action::WindowReady)));
        }
        if !state.available() {
            subscriptions.push(crate::upgrade::watch().map(|new| event(Action::Replaced(new))));
        }
        // Only the first interaction matters. Do not keep listening to
        // high-frequency motion after the automatic action is cancelled.
        if !state.interacted {
            let waiting = state.available();
            subscriptions.push(cosmic::iced::event::listen_with(|ev, _, _| match ev {
                Event::Keyboard(keyboard::Event::KeyPressed { .. })
                | Event::Mouse(
                    mouse::Event::ButtonPressed(_) | mouse::Event::WheelScrolled { .. },
                )
                | Event::Touch(touch::Event::FingerPressed { .. }) => {
                    Some(event(Action::Interacted))
                }
                _ => None,
            }));
            if waiting {
                subscriptions.push(cosmic::iced::event::listen_with(|ev, _, _| {
                    matches!(ev, Event::Mouse(mouse::Event::CursorMoved { .. }))
                        .then_some(event(Action::Interacted))
                }));
            }
        }
        Subscription::batch(subscriptions)
    }

    pub(super) fn update_restart(&mut self, action: Action) -> Task<Message> {
        match action {
            Action::WindowReady => {
                let Some(view) = self.updates.restart.view.take() else {
                    return Task::none();
                };
                let maximize = if view.maximized && !self.core.window.is_maximized {
                    self.core.maximize(None, true)
                } else {
                    Task::none()
                };
                let offset = view.scroll.min(1_000_000) as f32;
                self.page_scroll.insert(self.page.key().into(), offset);
                return maximize.chain(cosmic::iced::widget::scrollable::scroll_to(
                    cosmic::widget::Id::new("settings-content"),
                    cosmic::iced::widget::scrollable::AbsoluteOffset {
                        x: None,
                        y: Some(offset),
                    },
                ));
            }
            Action::Replaced(new) => {
                let automatic = self.idle_for_restart()
                    && matches!(
                        Ledger::session("settings").plan(&new),
                        Plan::Restart { after } if after.is_zero()
                    );
                self.updates.restart.phase = if automatic {
                    Phase::Waiting
                } else {
                    Phase::Offered
                };
                let refresh = self.handle(Message::RefreshInstallation);
                if automatic {
                    return Task::batch([
                        refresh,
                        cosmic::task::future(async {
                            tokio::time::sleep(GRACE).await;
                            event(Action::Idle)
                        }),
                    ]);
                }
                return refresh;
            }
            Action::Interacted => self.updates.restart.interacted(),
            Action::Later => {
                self.updates.restart.interacted();
                self.updates.restart.phase = Phase::Later;
            }
            Action::Idle | Action::Request => {
                let automatic = matches!(action, Action::Idle);
                if automatic && self.updates.restart.phase != Phase::Waiting
                    || self.updates.restart.checking()
                {
                    return Task::none();
                }
                if (automatic && !self.idle_for_restart())
                    || self.restart_busy()
                    || self.restart_form().is_some()
                {
                    self.updates.restart.phase = Phase::Offered;
                    return Task::none();
                }
                self.updates.restart.phase = Phase::Checking { automatic };
                return cosmic::task::future(async {
                    event(Action::Checked(Program::verified_replacement().await))
                });
            }
            Action::Checked(new) => {
                let Phase::Checking { automatic } = self.updates.restart.phase else {
                    return Task::none();
                };
                self.updates.restart.phase = Phase::Offered;
                if (automatic && !self.idle_for_restart())
                    || self.restart_busy()
                    || self.restart_form().is_some()
                {
                    return Task::none();
                }
                let Some(new) = new.filter(Program::is_installed_replacement) else {
                    self.updates.restart.phase = Phase::Failed(
                        "The update isn’t ready. Try again when installation finishes.",
                    );
                    return Task::none();
                };
                if let Err(reason) = self.reopen(&new, automatic) {
                    self.updates.restart.phase = Phase::Failed(reason);
                }
            }
        }
        Task::none()
    }

    fn reopen(&mut self, new: &Program, automatic: bool) -> Result<(), &'static str> {
        self.flush_edits();
        if self.error || self.restart_busy() {
            return Err("Settings stayed open. Check your changes before restarting.");
        }
        self.checkpoint_session_drafts();
        if self.session_drafts.error.is_some() {
            return Err("Couldn’t keep your edits. Settings stayed open.");
        }
        if automatic {
            let ledger = Ledger::session("settings");
            if !matches!(ledger.plan(new), Plan::Restart { after } if after.is_zero())
                || ledger.record(new).is_err()
            {
                return Err("Settings stayed open. Restart when you’re ready.");
            }
        }
        if self.page == Page::General {
            crate::settings::navigation::remember_app_destination(self.app_settings_page);
        }
        self.automation.release_hold();
        let view = crate::settings_lifecycle::RestartView {
            size: [
                self.window.width.round() as u32,
                self.window.height.round() as u32,
            ],
            maximized: self.core.window.is_maximized,
            scroll: self
                .page_scroll
                .get(self.page.key())
                .copied()
                .unwrap_or_default()
                .round() as u32,
        };
        let error = crate::settings_lifecycle::restart(new, self.page.key(), view);
        eprintln!("Could not restart Settings: {error}");
        Err("Couldn’t start the update. Your window is still open.")
    }
}
