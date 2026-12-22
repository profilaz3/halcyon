//! First run has one path: the setup wizard. Until it is finished, Home
//! offers it in the header beside the widget service state.
use super::desktop::{WARN, banner};
use super::*;

impl Settings {
    /// Home offers setup until it is finished or the reminder is hidden.
    pub(in crate::settings) fn needs_setup(&self) -> bool {
        !self.config.onboarded && !self.config.setup_dismissed
    }

    /// Whether to offer setup on Home and Widgets: setup unfinished, or its
    /// choices kept for later.
    pub(in crate::settings) fn offers_setup(&self) -> bool {
        self.needs_setup() || self.setup_kept
    }

    /// Home already has a heading. Use that space for the setup status and
    /// actions, so neither a draft nor the style controls fall below the gallery.
    pub(super) fn home_setup_header(&self) -> Element<'_, Message> {
        let stopped = self.widgets_stopped();
        let status = match (self.setup_kept, stopped) {
            (true, true) => "Setup saved for later · Widgets stopped",
            (true, false) => "Your setup is saved for later.",
            (false, true) => "Widgets are stopped. Start with your current layout or open setup.",
            (false, false) => "Pick a theme, choose widgets and review your desktop.",
        };
        split(heading("Home", status), self.setup_actions(stopped))
    }

    /// Widgets has its own heading and arrangement controls above this card.
    pub(super) fn setup_card(&self) -> Element<'_, Message> {
        let stopped = self.widgets_stopped();
        let title = if self.setup_kept {
            "Unfinished setup"
        } else {
            "Set up your desktop"
        };
        let hint = if stopped {
            "Start widgets with your current layout or continue setup."
        } else if self.setup_kept {
            "Your choices haven’t been applied."
        } else {
            "Pick a theme, choose widgets and review your desktop."
        };
        let header = split(detail_state(title, hint), self.setup_actions(stopped));
        frame(header, SURFACE, LINE, 12)
    }

    fn setup_actions(&self, stopped: bool) -> Element<'_, Message> {
        let primary = |title| {
            if stopped {
                button::text(title)
            } else {
                button::suggested(title)
            }
        };
        let mut actions = if self.setup_kept {
            vec![
                primary("Resume setup")
                    .id(cosmic::widget::Id::new("setup-resume"))
                    .on_press(Message::ResumeKept(
                        crate::settings::navigation::KeptTarget::SetupChoices,
                    ))
                    .into(),
            ]
        } else {
            vec![
                button::text("Hide reminder")
                    .id(cosmic::widget::Id::new("setup-dismiss"))
                    .on_press(Message::SetupDismissed(true))
                    .into(),
                primary("Open setup")
                    .id(cosmic::widget::Id::new("setup-open"))
                    .on_press(Message::OpenWizard)
                    .into(),
            ]
        };
        if stopped {
            actions.push(self.start_widgets_button());
        }
        row::with_children(actions.into_iter().map(slot))
            .spacing(6)
            .align_y(Alignment::Center)
            .wrap()
            .into()
    }

    /// After an update, App settings names what is new since the notes last seen,
    /// across every release in between. None on a first run: setup records
    /// the running version instead.
    pub(super) fn updated_card(&self) -> Option<Element<'_, Message>> {
        let running = env!("CARGO_PKG_VERSION");
        let seen = self.notes_recorded.as_deref();
        if self.needs_setup() || seen == Some(running) {
            return None;
        }
        let notes: Vec<_> = crate::settings::release_notes::since(seen)
            .into_iter()
            .flat_map(|release| release.notes)
            .collect();
        if notes.is_empty() {
            return None;
        }
        // One line, so the card never pushes the widgets below a small
        // window; See what’s new has the whole list.
        let summary = match notes.len() - 1 {
            0 => notes[0].title.to_string(),
            more => format!("{} · {more} more", notes[0].title),
        };
        let lines = vec![
            label(format!("Halcyon was updated to {running}"), BODY, FG),
            label(summary, CAPTION, MUTED),
        ];
        Some(frame(
            split(
                column::with_children(lines).spacing(4).into(),
                row::with_children(vec![
                    button::text("Dismiss")
                        .id(cosmic::widget::Id::new("updated-dismiss"))
                        .on_press(Message::NotesSeen)
                        .into(),
                    button::suggested("See what’s new")
                        .id(cosmic::widget::Id::new("updated-whats-new"))
                        .on_press(Message::AppSettingsPage(AppSettingsPage::WhatsNew))
                        .into(),
                ])
                .spacing(6)
                .align_y(Alignment::Center)
                .into(),
            ),
            SURFACE,
            LINE,
            12,
        ))
    }

    /// Whether the widgets service is known to be stopped.
    pub(in crate::settings) fn widgets_stopped(&self) -> bool {
        self.service_known && !self.service.running && !self.service.standalone
    }

    pub(super) fn start_widgets_button(&self) -> Element<'static, Message> {
        button::suggested("Start widgets")
            .id(cosmic::widget::Id::new("widgets-start"))
            .on_press_maybe((!self.busy).then_some(Message::Background(true)))
            .into()
    }

    /// On the gallery, give each condition its own remedy. Applying a
    /// look must never restart the service or reveal private widgets.
    pub(super) fn look_widgets_banner(&self) -> Option<Element<'_, Message>> {
        if self.widgets_stopped() {
            return Some(banner(
                "Widgets are stopped. You can still preview a look.",
                WARN,
                vec![
                    self.start_widgets_button(),
                    button::text("Set up…")
                        .id(cosmic::widget::Id::new("widgets-setup"))
                        .on_press(Message::OpenWizard)
                        .into(),
                ],
            ));
        }
        (!self.config.widgets_visible).then(|| {
            banner(
                "Widgets are hidden. Applying a look keeps them hidden.",
                MUTED,
                vec![
                    button::standard("Show widgets")
                        .id("look-show-widgets".into())
                        .on_press_maybe(
                            (!self.busy && !self.native_busy).then_some(Message::Desktop(true)),
                        )
                        .into(),
                ],
            )
        })
    }

    /// Shown on Home while the saved settings hold values this version
    /// couldn't use; they use their defaults and the rest of the file is
    /// kept.
    pub(super) fn ignored_settings_banner(&self) -> Option<Element<'_, Message>> {
        let note = crate::config::repair_note(&self.config.repaired)?;
        Some(
            container(banner(note, WARN, vec![]))
                .id(cosmic::widget::Id::new("settings-ignored"))
                .width(Length::Fill)
                .into(),
        )
    }
}
