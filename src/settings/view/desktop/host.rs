//! Islands and Blend into wallpaper both need the Islands panel. This is the
//! single place that says whether it is running and, if not, the one next step.
//! Full diagnostics live in Settings › Updates.
use super::*;
use crate::desktop::islands::{CompatibilityStatus, Installation, Provenance};
use crate::settings::updates::Message as Update;
use crate::settings::updates::islands::{self, Message as Panel, Phase};

/// What stands between the person and the Islands panel, in their terms.

#[derive(Clone, Debug, PartialEq)]
pub(in crate::settings) enum Host {
    /// It answers right now; its features work.
    Running,
    /// Installation or package checks haven't finished.
    Checking,
    /// The helper is changing the panel.
    Switching,
    /// One click away.
    Switch,
    /// Prepared, but this session still runs the other panel.
    SignIn,
    /// The Islands process still serves this session, but COSMIC starts next.
    Restoring,
    /// Islands stopped, so COSMIC's panel runs until someone tries again.
    Stopped,
    /// The last attempt failed with this reason.
    Failed(&'static str),
    /// Nothing here can fix it; Troubleshooting explains.
    Unavailable(&'static str),
}

const READY: Color = Color::from_rgb(0.45, 0.82, 0.55);

fn actions(items: Vec<Element<'_, Message>>) -> Element<'_, Message> {
    row::with_children(items).spacing(8).wrap().into()
}

fn update(message: Panel) -> Message {
    Message::Updates(Update::Islands(message))
}

impl Settings {
    fn panel_verified(&self) -> bool {
        self.updates
            .identity
            .as_ref()
            .is_some_and(|id| id.can_enable_islands())
    }

    pub(in crate::settings) fn panel_host(&self) -> Host {
        let installation = &self.desktop.islands.installation;
        let state = &self.updates.islands;
        if state.busy() {
            return Host::Switching;
        }
        if let Phase::DisableFailed(error) = &state.phase
            && islands::can_disable(installation)
        {
            return Host::Failed(error.label());
        }
        // The process that answers today and the panel registered for the
        // next session can differ. Never infer a switch from a manual install
        // or a pending package probe.
        if self.desktop.islands.compatible {
            if !islands::can_enable(installation) {
                return Host::Running;
            }
            return match &state.phase {
                Phase::Failed(error) => Host::Failed(error.label()),
                _ => Host::Restoring,
            };
        }
        let checking = self.installation_busy
            || self.updates.identity.is_none()
            || matches!(
                installation,
                Installation::Pending
                    | Installation::Installed {
                        status: Some(CompatibilityStatus::Checking),
                        ..
                    }
            );
        if checking {
            return Host::Checking;
        }
        if matches!(
            installation,
            Installation::Installed {
                enabled: true,
                status: Some(
                    CompatibilityStatus::LogoutRequired | CompatibilityStatus::ReleaseChanged
                ),
                ..
            }
        ) {
            return Host::SignIn;
        }
        if let Phase::Failed(error) = &state.phase {
            return Host::Failed(error.label());
        }
        if islands::can_retry(installation) && self.panel_verified() {
            return Host::Stopped;
        }
        if islands::can_enable(installation) {
            return match self.panel_verified() {
                true => Host::Switch,
                false => Host::Unavailable(
                    self.updates
                        .identity
                        .as_ref()
                        .and_then(|id| id.islands_activation_notice())
                        .unwrap_or("Switching panels requires a verified Halcyon package."),
                ),
            };
        }
        // Enabled in the package is not evidence that the live panel
        // accepted the layout. Recheck its capabilities before claiming success.
        if matches!(
            installation,
            Installation::Installed {
                provenance: Provenance::Package,
                enabled: true,
                compatible: Some(true),
                status: Some(CompatibilityStatus::Ready),
                ..
            }
        ) {
            return Host::Failed(
                "Floating groups aren’t responding. Check again or restore the standard COSMIC panel at next sign-in.",
            );
        }
        Host::Unavailable(match installation {
            Installation::Absent => crate::settings::desktop::islands::MISSING,
            Installation::Installed {
                provenance: Provenance::Manual,
                ..
            } => {
                "Not available with a manually installed panel. Install the Halcyon package to use it."
            }
            Installation::Installed {
                status: Some(CompatibilityStatus::PreviousFailure),
                ..
            } => {
                "Islands stopped unexpectedly, so COSMIC’s panel is running."
            }
            Installation::Installed {
                compatible: Some(false),
                ..
            }
            | Installation::Installed {
                status: Some(CompatibilityStatus::UpdateNeeded),
                ..
            } => {
                "The Islands panel doesn’t support this version of COSMIC yet. Update Halcyon, then check again."
            }
            Installation::Installed { enabled: true, .. } => {
                "The Islands panel didn’t start, so the COSMIC panel is in use."
            }
            _ => "The Islands panel isn’t available right now.",
        })
    }

    /// Home, first run and Activity share the same switch as Panel and Dock.
    /// Changing hosts leaves both bars' shapes and applets intact.
    pub(in crate::settings) fn islands_activation_card(&self) -> Element<'_, Message> {
        container(self.islands_panel_switch())
            .id("islands-activation")
            .padding([12, 16])
            .width(Length::Fill)
            .class(cosmic::theme::Container::Card)
            .into()
    }

    /// The next step on Looks while floating groups are offered or unfinished.
    /// A running panel, and a missing optional one, belong on its own page.
    pub(in crate::settings) fn islands_note(&self) -> Option<Element<'_, Message>> {
        let host = self.panel_host();
        let shown = match host {
            Host::Switch => !self.config.islands_offer_dismissed,
            Host::Switching
            | Host::SignIn
            | Host::Restoring
            | Host::Stopped
            | Host::Failed(_) => true,
            Host::Unavailable(_) => matches!(
                self.desktop.islands.installation,
                Installation::Installed { enabled: true, .. }
            ),
            Host::Running | Host::Checking => false,
        };
        shown.then(|| self.host_instructions(host))
    }

    /// Whether the prepared Islands panel can start in this session, as far as
    /// anyone knows before trying.
    pub(in crate::settings) fn can_switch_panel(&self) -> bool {
        self.panel_verified()
            && !self.installation_busy
            && self.updates.islands.waiting.is_none()
            && islands::can_switch(&self.desktop.islands.installation)
    }

    /// Why the panel can only change with the next sign-in, if that is known.
    fn islands_waiting(&self) -> Option<&'static str> {
        let release_changed = matches!(
            self.desktop.islands.installation,
            Installation::Installed {
                enabled: true,
                status: Some(CompatibilityStatus::ReleaseChanged),
                ..
            }
        );
        self.updates
            .islands
            .waiting
            .or(release_changed.then_some(islands::RELEASE_CHANGED))
    }

    pub(in crate::settings) fn islands_panel_switch(&self) -> Element<'_, Message> {
        let host = self.panel_host();
        let (status, tint) = match &host {
            Host::Running => ("Active", READY),
            Host::Switch => ("Off", MUTED),
            Host::SignIn if self.can_switch_panel() => ("Ready to switch", self.settings_accent()),
            Host::SignIn => ("On at next sign-in", self.settings_accent()),
            Host::Restoring => ("Off at next sign-in", self.settings_accent()),
            Host::Checking => ("Checking", MUTED),
            Host::Switching => ("Switching", MUTED),
            Host::Unavailable(_) if self.opened_islands_setup() => {
                if matches!(self.desktop.islands.installation, Installation::Absent) {
                    ("Not installed", WARN)
                } else {
                    ("Unavailable", WARN)
                }
            }
            Host::Unavailable(_) if self.optional_islands_panel() => ("Optional", MUTED),
            Host::Stopped => ("Stopped", WARN),
            Host::Failed(_) | Host::Unavailable(_) => ("Needs attention", WARN),
        };
        // Echo the floating panel groups using the user's accent in either theme.
        let accent = self.settings_accent();
        let segment = |width: u16| {
            container(cosmic::widget::space())
                .width(width)
                .height(6)
                .class(cosmic::theme::Container::custom(move |_| {
                    cosmic::iced::widget::container::Style {
                        background: Some(Background::Color(accent)),
                        border: Border {
                            radius: 4.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                }))
                .into()
        };
        let mark = row::with_children(vec![segment(6), segment(16), segment(6)]).spacing(3);
        let instructions = self.host_instructions(host);
        if self.short_bar_page() {
            // At 854 × 480 the window decorations take another 48 px.
            // Keep the action alongside the status, above the fold.
            let name = if self.compact_bar_choices() {
                "Panel groups"
            } else {
                "Floating panel groups"
            };
            let title = row::with_children(vec![mark.into(), label(name, 15., FG)])
                .spacing(8)
                .align_y(Alignment::Center);
            let heading = column::with_children(vec![title.into(), pill(status, tint)]).spacing(3);
            return container(
                row::with_children(vec![
                    heading.into(),
                    container(instructions).width(Length::Fill).into(),
                ])
                .align_y(Alignment::Center)
                .spacing(18),
            )
            .id("panel-host")
            .width(Length::Fill)
            .into();
        }
        let header = row::with_children(vec![
            mark.into(),
            container(label("Floating panel groups", 17., FG))
                .width(Length::Fill)
                .into(),
            pill(status, tint),
        ])
        .spacing(10)
        .align_y(Alignment::Center);
        container(column::with_children(vec![header.into(), instructions]).spacing(6))
            .id(cosmic::widget::Id::new("panel-host"))
            .width(Length::Fill)
            .into()
    }

    // The applet works independently of the optional panel. Show its
    // installation details only when someone explicitly opens panel setup.
    fn opened_islands_setup(&self) -> bool {
        self.page == Page::ActivityIsland
            && self.search_selected == Some(crate::settings::navigation::ISLANDS_PANEL)
    }

    fn optional_islands_panel(&self) -> bool {
        if self.page != Page::ActivityIsland || self.opened_islands_setup() {
            return false;
        }
        let installation = &self.desktop.islands.installation;
        // A source build can't change the packaged panel. That doesn't
        // stop the applet working on the standard panel.
        matches!(installation, Installation::Absent)
            || (islands::can_enable(installation)
                && self
                    .updates
                    .identity
                    .as_ref()
                    .is_some_and(|id| !id.can_manage_islands()))
    }

    fn host_instructions(&self, host: Host) -> Element<'_, Message> {
        // Updates holds the panel's checks and fixes; the link says so, and
        // lines up with the text above it.
        let help = || -> Element<'_, Message> {
            button::text("Troubleshoot in Updates")
                .id("islands-help".into())
                .padding([4, 0])
                .on_press(Message::AppSettingsPage(AppSettingsPage::Updates))
                .into()
        };
        let installation = &self.desktop.islands.installation;
        let verified = self.panel_verified() && !self.installation_busy;
        let can_disable = verified && islands::can_disable(installation);
        let activity_page = self.page == Page::ActivityIsland;
        let turn_off = || -> Element<'_, Message> {
            button::standard(if matches!(host, Host::Failed(_) | Host::Unavailable(_)) {
                "Restore standard panel"
            } else if activity_page {
                "Turn off groups"
            } else {
                "Turn off"
            })
            .id("disable-islands".into())
            .on_press(update(Panel::Disable))
            .into()
        };
        match host {
            Host::Running => {
                let caption = label(
                    "Turn off to use COSMIC’s panel. Your layout stays saved.",
                    12.,
                    MUTED,
                );
                if can_disable {
                    split(caption, turn_off())
                } else if self.installation_busy || self.updates.identity.is_none() {
                    label("Checking the Islands panel…", 12., MUTED)
                } else {
                    let notice = label("This panel is managed outside Halcyon.", 12., MUTED);
                    if self.page == Page::General {
                        notice
                    } else {
                        split(notice, help())
                    }
                }
            }
            Host::Checking => label("Checking the Islands panel…", 12., MUTED),
            Host::Switching => label(
                if self.updates.islands.phase == Phase::Disabling {
                    "Switching back to the COSMIC panel…"
                } else {
                    "Switching to the Islands panel…"
                },
                12.,
                MUTED,
            ),
            Host::Switch => {
                let hint = if activity_page {
                    "Optional. Separates the panel into groups. Activity Island works on either panel."
                } else if self.page.bar().is_some()
                    && self
                        .desktop
                        .current()
                        .and_then(|d| d.islands().known().map(|s| !s.enabled))
                        == Some(true)
                {
                    "Turn it on, then choose Islands under Shape."
                } else if self.page == Page::Home && self.wizard.is_none() {
                    "Split the panel into floating groups. Your windows stay open."
                } else {
                    "Adds floating groups and wallpaper blending. The panel restarts; your windows stay open."
                };
                let mut buttons = vec![
                    button::standard("Turn on")
                        .id("enable-islands".into())
                        .on_press(update(Panel::Enable))
                        .into(),
                ];
                if self.page == Page::Home && self.wizard.is_none() {
                    buttons.push(
                        button::text("Keep standard panel")
                            .id("keep-standard-panel".into())
                            .on_press(Message::KeepStandardPanel)
                            .into(),
                    );
                }
                split(label(hint, 12., MUTED), actions(buttons))
            }
            Host::SignIn | Host::Restoring => {
                let restoring = host == Host::Restoring;
                let mut buttons = vec![];
                if restoring && verified && islands::can_enable(installation) {
                    buttons.push(
                        button::text("Undo switch")
                            .id("enable-islands".into())
                            .on_press(update(Panel::Enable))
                            .into(),
                    );
                } else if !restoring && can_disable {
                    buttons.push(
                        button::text("Undo switch")
                            .id("disable-islands".into())
                            .on_press(update(Panel::Disable))
                            .into(),
                    );
                }
                let switch = !restoring && self.can_switch_panel();
                buttons.push(if switch {
                    button::standard("Switch now")
                        .id("switch-islands".into())
                        .on_press(update(Panel::Enable))
                        .into()
                } else {
                    button::standard("Sign out…")
                        .id("sign-out-islands".into())
                        .on_press(Message::SignOut)
                        .into()
                });
                // The adjacent status already says which panel will start
                // at sign-in. Keep both actions together at minimum width.
                if self.compact_bar_choices() {
                    return container(actions(buttons))
                        .width(Length::Fill)
                        .align_x(Alignment::End)
                        .into();
                }
                let hint = if switch {
                    "Islands is ready. The panel restarts; your windows stay open."
                } else if let Some(reason) = self.islands_waiting() {
                    reason
                } else if restoring {
                    "Islands is still running. COSMIC returns at your next sign-in."
                } else {
                    "COSMIC is still running. Sign out and back in to start Islands."
                };
                split(label(hint, 12., FG), actions(buttons))
            }
            Host::Stopped => {
                let mut buttons = vec![
                    button::standard("Try again")
                        .id("retry-islands".into())
                        .on_press(update(Panel::Enable))
                        .into(),
                ];
                if can_disable {
                    buttons.push(turn_off());
                }
                split(
                    label(
                        "Islands stopped or couldn’t start, so COSMIC’s panel is running. Your groups stay saved.",
                        12.,
                        FG,
                    ),
                    actions(buttons),
                )
            }
            Host::Failed(reason) => {
                let retry = match &self.updates.islands.phase {
                    Phase::DisableFailed(_) if can_disable => Panel::Disable,
                    Phase::Failed(_) if verified && islands::can_start(installation) => {
                        Panel::Enable
                    }
                    _ => Panel::Recheck,
                };
                let mut buttons = vec![
                    button::standard(if matches!(retry, Panel::Recheck) {
                        "Check again"
                    } else {
                        "Try again"
                    })
                    .id("retry-islands".into())
                    .on_press(update(retry.clone()))
                    .into(),
                ];
                if can_disable && !matches!(retry, Panel::Disable) {
                    buttons.push(turn_off());
                }
                if matches!(retry, Panel::Recheck) && self.page != Page::General {
                    buttons.push(help());
                }
                if self.page == Page::Home && self.wizard.is_none() {
                    // One row, like every note on Looks.
                    split(label(reason, 12., WARN), actions(buttons))
                } else {
                    banner(reason, WARN, buttons)
                }
            }
            Host::Unavailable(_) if self.optional_islands_panel() => split(
                label(
                    "Optional layout. Activity Island works on the standard panel.",
                    13.,
                    MUTED,
                ),
                button::text("Panel setup")
                    .id("activity-panel-setup".into())
                    .on_press(Message::SearchResult(
                        crate::settings::navigation::ISLANDS_PANEL,
                    ))
                    .into(),
            ),
            Host::Unavailable(reason) => {
                let mut buttons = vec![];
                if self.opened_islands_setup() {
                    buttons.push(
                        button::standard("Check again")
                            .id("islands-check-setup".into())
                            .on_press(update(Panel::Recheck))
                            .into(),
                    );
                }
                if can_disable {
                    buttons.push(turn_off());
                }
                if self.page != Page::General {
                    buttons.push(help());
                }
                if buttons.is_empty() {
                    label(reason, 12., MUTED)
                } else {
                    split(label(reason, 12., MUTED), actions(buttons))
                }
            }
        }
    }
}
