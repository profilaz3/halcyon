//! Islands and Blend into wallpaper both need the Islands panel. This is the
//! single place that says whether it is running and, if not, the one next step.
//! Full diagnostics live in App settings › Updates.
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
    /// The helper is preparing it for the next sign-in.
    Switching,
    /// One click away: switch at the next sign-in.
    Switch,
    /// Prepared; it starts after signing out and back in.
    SignIn,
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
        if self.desktop.islands.compatible {
            return Host::Running;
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
                status: Some(CompatibilityStatus::LogoutRequired),
                ..
            }
        ) {
            return Host::SignIn;
        }
        if let Phase::Failed(error) = &state.phase {
            return Host::Failed(error.label());
        }
        if islands::can_enable(installation) {
            return match self.panel_verified() {
                true => Host::Switch,
                false => Host::Unavailable(
                    self.updates
                        .identity
                        .as_ref()
                        .and_then(|id| id.islands_activation_notice())
                        .unwrap_or("The Islands panel doesn’t match this Halcyon. Update or reinstall Halcyon."),
                ),
            };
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
                compatible: Some(false),
                ..
            }
            | Installation::Installed {
                status: Some(CompatibilityStatus::UpdateNeeded),
                ..
            } => {
                "The Islands panel doesn’t support this version of COSMIC yet. Update Halcyon, then sign out and back in."
            }
            Installation::Installed { enabled: true, .. } => {
                "The Islands panel didn’t start, so the COSMIC panel is in use."
            }
            _ => "The Islands panel isn’t available right now.",
        })
    }

    /// The one next step toward the Islands panel, or None once it runs.
    /// `lead` says what asked for it, e.g. "Islands use".
    pub(super) fn host_step(&self, lead: &str) -> Option<Element<'_, Message>> {
        self.host_instructions(&format!("{lead} the Islands panel instead of the COSMIC one. It takes over the next time you sign in."))
    }

    /// The same activation state and actions on both entry pages. The applet
    /// has its own placement state, independent of which panel is running.
    pub(in crate::settings) fn islands_activation_card(&self) -> Element<'_, Message> {
        let host = self.panel_host();
        let (status, tint) = match &host {
            Host::Running => ("Active", READY),
            Host::Switch => ("Available", self.settings_accent()),
            Host::SignIn => ("Sign-in needed", self.settings_accent()),
            Host::Checking => ("Checking", MUTED),
            Host::Switching => ("Preparing", MUTED),
            Host::Unavailable(_) if self.opened_islands_setup() => {
                if matches!(self.desktop.islands.installation, Installation::Absent) {
                    ("Not installed", WARN)
                } else {
                    ("Unavailable", WARN)
                }
            }
            Host::Unavailable(_) if self.page == Page::ActivityIsland => ("Optional", MUTED),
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
        let mut header = row::with_children(vec![
            mark.into(),
            container(label("Islands panel", 17., FG))
                .width(Length::Fill)
                .into(),
            pill(status, tint),
        ])
        .spacing(10)
        .align_y(Alignment::Center);
        if matches!(host, Host::Running) && self.page == Page::Home && self.wizard.is_none() {
            header = header
                .push(button::text("Panel layout").on_press(Message::Page(Page::DesktopPanel)))
                .push(
                    button::text("Activity island").on_press(Message::Page(Page::ActivityIsland)),
                );
        }
        let mut body = column::with_children(vec![header.into()]).spacing(8);
        if let Some(step) = self.host_instructions("Use the Islands panel for floating groups. Activity island also works on the standard top panel.") {
            body = body.push(step);
        }
        container(body)
            .id("islands-activation")
            .padding([12, 16])
            .width(Length::Fill)
            .class(cosmic::theme::Container::Card)
            .into()
    }

    // The applet works independently of the optional panel. Show its
    // installation details only when someone explicitly opens panel setup.
    fn opened_islands_setup(&self) -> bool {
        self.page == Page::ActivityIsland
            && self.search_selected == Some(crate::settings::navigation::ISLANDS_PANEL)
    }

    fn host_instructions(&self, switch_hint: &str) -> Option<Element<'_, Message>> {
        // Updates holds the panel's checks and fixes; the link says so, and
        // lines up with the text above it.
        let help = || -> Element<'_, Message> {
            button::text("Troubleshoot in Updates")
                .id("islands-help".into())
                .padding([4, 0])
                .on_press(Message::AppSettingsPage(AppSettingsPage::Updates))
                .into()
        };
        let rows: Vec<Element<'_, Message>> = match self.panel_host() {
            Host::Running => return None,
            Host::Checking => vec![label("Checking the Islands panel…", 12., MUTED)],
            Host::Switching => vec![label(
                if self.updates.islands.phase == Phase::Disabling {
                    "Restoring the COSMIC panel for your next sign-in…"
                } else {
                    "Getting the Islands panel ready…"
                },
                12.,
                MUTED,
            )],
            Host::Switch => vec![
                label(switch_hint.to_owned(), 12., MUTED),
                actions({
                    let mut buttons = vec![
                        (if self.wizard.is_some() {
                            button::suggested("Finish and switch at next sign-in")
                        } else if self.page == Page::ActivityIsland {
                            button::standard("Switch at next sign-in")
                        } else {
                            button::suggested("Switch at next sign-in")
                        })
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
                    buttons
                }),
            ],
            Host::SignIn => {
                let mut buttons = vec![
                    button::suggested("Sign out now")
                        .id("sign-out-islands".into())
                        .on_press(Message::SignOut)
                        .into(),
                ];
                if islands::can_disable(&self.desktop.islands.installation) && self.panel_verified()
                {
                    buttons.push(
                        button::text("Undo")
                            .id("disable-islands".into())
                            .on_press(update(Panel::Disable))
                            .into(),
                    );
                }
                vec![
                    row::with_children(vec![
                        dot(READY, 8.),
                        label("Ready. Sign out and back in to see it.", 12., FG),
                    ])
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .into(),
                    actions(buttons),
                ]
            }
            Host::Failed(reason) => {
                let installation = &self.desktop.islands.installation;
                let retry = match &self.updates.islands.phase {
                    Phase::DisableFailed(_)
                        if self.panel_verified() && islands::can_disable(installation) =>
                    {
                        Panel::Disable
                    }
                    Phase::Failed(_)
                        if self.panel_verified() && islands::can_enable(installation) =>
                    {
                        Panel::Enable
                    }
                    _ => Panel::Recheck,
                };
                vec![banner(
                    reason,
                    WARN,
                    vec![
                        button::standard("Try again")
                            .id("retry-islands".into())
                            .on_press(update(retry))
                            .into(),
                    ],
                )]
            }
            Host::Unavailable(reason) if self.opened_islands_setup() => vec![
                label(reason, 12., FG),
                actions(vec![
                    button::standard("Check again")
                        .id("islands-check-setup".into())
                        .on_press(update(Panel::Recheck))
                        .into(),
                    help(),
                ]),
            ],
            Host::Unavailable(_) if self.page == Page::ActivityIsland => vec![split(
                label("Activity island works on the standard top panel. Floating groups need the Islands panel.", 12., MUTED),
                help(),
            )],
            Host::Unavailable(reason) => vec![label(reason, 12., MUTED), actions(vec![help()])],
        };
        Some(
            container(column::with_children(rows).spacing(8))
                .id(cosmic::widget::Id::new("panel-host"))
                .width(Length::Fill)
                .into(),
        )
    }
}
