//! First run has one path: the setup wizard. Until it is finished, Home
//! offers it in one card; a stopped widgets service says so with a way out.
use super::desktop::{WARN, banner};
use super::*;

impl Settings {
    /// Home offers setup until it is finished or put off with “Set up later”.
    pub(in crate::settings) fn needs_setup(&self) -> bool {
        !self.config.onboarded && !self.config.setup_dismissed
    }

    /// Whether Home shows the setup card: setup not done yet, or its
    /// choices kept for later.
    pub(in crate::settings) fn offers_setup(&self) -> bool {
        self.needs_setup() || self.setup_kept
    }

    /// The one way into first-run setup from Home. Choices kept with Set up
    /// later come back here too, not only in Changes.
    pub(super) fn setup_card(&self) -> Element<'_, Message> {
        let offer_start = self.page == Page::Overview && self.widgets_stopped();
        let (text, mut actions) = if self.setup_kept {
            (
                detail_state(
                    "Finish setting up your desktop",
                    if offer_start {
                        "Widgets are stopped. Your setup choices are saved."
                    } else {
                        "Your setup choices are kept. Nothing changes until you apply."
                    },
                ),
                vec![
                    button::suggested("Resume setup")
                        .id(cosmic::widget::Id::new("setup-resume"))
                        .on_press(Message::ResumeKept(
                            crate::settings::navigation::KeptTarget::SetupChoices,
                        ))
                        .into(),
                ],
            )
        } else {
            (
                detail_state(
                    "Set up your desktop",
                    if offer_start {
                        "Widgets are stopped. Start them now or open setup to choose your desktop layout."
                    } else {
                        "Pick a look, your dock and panel, and widgets in four short steps. Nothing changes until you apply."
                    },
                ),
                vec![
                    button::text("Set up later")
                        .id(cosmic::widget::Id::new("setup-dismiss"))
                        .on_press(Message::SetupDismissed(true))
                        .into(),
                    (if offer_start {
                        button::text("Open setup")
                    } else {
                        button::suggested("Open setup")
                    })
                    .id(cosmic::widget::Id::new("setup-open"))
                    .on_press(Message::OpenWizard)
                    .into(),
                ],
            )
        };
        if offer_start {
            actions.push(self.start_widgets_button());
        }
        let header = split(
            text,
            row::with_children(actions).spacing(6).align_y(Alignment::Center).into(),
        );
        let content = if self.page == Page::Home && !self.setup_kept {
            column::with_children(vec![header, self.widget_style_link("setup-widget-style")])
                .spacing(8)
                .into()
        } else {
            header
        };
        frame(
            content,
            SURFACE,
            LINE,
            12,
        )
    }

    /// After an update, Home names what is new since the notes last seen,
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
            more => format!("{}, and {more} more", notes[0].title),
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

    /// Shown on Widgets and Looks while the widgets service is stopped.
    /// `offer_setup` adds Set up… where Home's setup card isn't already shown.
    pub(super) fn widgets_stopped_banner(&self, offer_setup: bool) -> Option<Element<'_, Message>> {
        if !self.widgets_stopped() {
            return None;
        }
        let mut actions = vec![self.start_widgets_button()];
        if offer_setup {
            actions.push(
                button::text("Set up…")
                    .id(cosmic::widget::Id::new("widgets-setup"))
                    .on_press(Message::OpenWizard)
                    .into(),
            );
        }
        Some(banner(
            "Widgets aren’t running. Start them to see your desktop widgets.",
            WARN,
            actions,
        ))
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
