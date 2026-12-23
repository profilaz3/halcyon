//! Settings: every section in three short cards that fit a small window. The
//! switches people come for are on the page; the rest is one click away.
use super::library::pane_rows;
use super::*;
use crate::settings::navigation;

/// Below this the cards stand under each other.
const TWO: f32 = 560.;
const GAP: f32 = 16.;
const LINE_HEIGHT: f32 = 40.;

fn card<'a>(title: &'static str, rows: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    column::with_children(vec![text::heading(title).into(), pane_rows(rows)])
        .spacing(6)
        .into()
}

/// A setting that changes here, with its state beside the control.
fn control<'a>(
    title: &'static str,
    state: &'static str,
    control: Element<'a, Message>,
) -> Element<'a, Message> {
    #[cfg(test)]
    super::drawn::note(title);
    container(split(
        label(title, BODY, FG),
        row::with_children(vec![label(state, CAPTION, MUTED), control])
            .spacing(10)
            .align_y(Alignment::Center)
            .into(),
    ))
    .padding([0, 12])
    .center_y(LINE_HEIGHT)
    .into()
}

impl Settings {
    pub(super) fn settings_title(&self) -> Element<'_, Message> {
        let section = self.app_settings_page;
        if section == AppSettingsPage::Home {
            return self.title_row(section.title(), self.version_note());
        }
        self.title_row(
            if section == AppSettingsPage::Help && self.support.report.is_some() {
                "Support report"
            } else {
                section.title()
            },
            Vec::new(),
        )
    }

    /// The running version, or the way to what an update brought. Beside the
    /// title, so an update never pushes the sections out of view.
    fn version_note(&self) -> Vec<Element<'_, Message>> {
        if !self.has_unread_notes() {
            return vec![pill(
                concat!("Halcyon ", env!("CARGO_PKG_VERSION")),
                self.settings_accent(),
            )];
        }
        vec![
            label(
                concat!("Updated to ", env!("CARGO_PKG_VERSION")),
                CAPTION,
                MUTED,
            ),
            title_action("Dismiss", "updated-dismiss")
                .on_press(Message::NotesSeen)
                .into(),
            title_action("See what’s new", "updated-whats-new")
                .on_press(Message::AppSettingsPage(AppSettingsPage::WhatsNew))
                .into(),
        ]
    }

    pub(super) fn settings_home(&self) -> Element<'_, Message> {
        let link = |title: &'static str, value: String, id: &str, message: Option<Message>| {
            #[cfg(test)]
            super::drawn::note(title);
            button::custom(
                row::with_children(vec![
                    label(title, BODY, FG),
                    container(desktop::line(value, CAPTION, MUTED))
                        .align_right(Length::Fill)
                        .into(),
                    icon::from_name("go-next-symbolic").size(14).icon().into(),
                ])
                .spacing(8)
                .height(Length::Fill)
                .align_y(Alignment::Center),
            )
            .id(cosmic::widget::Id::new(format!("app-settings-{id}")))
            .class(nav_style(false, self.settings_accent()))
            .padding([0, 12])
            .width(Length::Fill)
            .height(LINE_HEIGHT)
            .on_press_maybe(message)
            .into()
        };
        let section = |section: AppSettingsPage, value: String| {
            link(
                section.title(),
                value,
                section.key(),
                Some(Message::AppSettingsPage(section)),
            )
        };
        let page = |page: Page, value: &str| {
            link(
                page.nav_title(),
                value.to_owned(),
                page.key(),
                Some(Message::Page(page)),
            )
        };
        let paused = self.config.design_problem.is_some();
        let desktop = card(
            "Desktop",
            [
                (Page::DesktopWindows, "Tiling, gaps and workspaces"),
                (Page::DesktopShortcuts, ""),
                (Page::DesktopMotion, "Motion and reading"),
            ]
            .into_iter()
            .filter(|&(target, _)| !paused || self.design_safe(target))
            .map(|(target, value)| page(target, value))
            .collect(),
        );
        if paused {
            return desktop;
        }
        let halcyon = card(
            "Halcyon",
            vec![
                self.startup_row(),
                self.service_row(),
                section(AppSettingsPage::Updates, self.updates_summary_line()),
                section(
                    AppSettingsPage::Interface,
                    self.config.window_style.title().into(),
                ),
                section(
                    AppSettingsPage::Privacy,
                    if self.usage_enabled {
                        "Usage reports on"
                    } else {
                        "Usage reports off"
                    }
                    .into(),
                ),
                section(AppSettingsPage::Help, "Check or report a problem".into()),
            ],
        );
        let waiting = self.recovery_sheet.rows.len() + self.kept_previews().len();
        let changes = match (waiting, self.changes_today()) {
            (0, 0) => String::new(),
            (0, today) => format!("{today} today"),
            (waiting, _) => format!("{waiting} waiting"),
        };
        let back = card(
            "Go back",
            vec![
                page(Page::Changes, &changes),
                link(
                    navigation::BEFORE_HALCYON.label,
                    String::new(),
                    "before",
                    Some(Message::SearchResult(navigation::BEFORE_HALCYON)),
                ),
                link(
                    "Set up again",
                    String::new(),
                    "setup",
                    (!self.busy).then_some(Message::OpenWizard),
                ),
                section(AppSettingsPage::Leave, String::new()),
            ],
        );
        let desktop = column::with_children(vec![desktop, back]).spacing(GAP);
        if self.content_width() >= TWO {
            row::with_children(vec![
                container(halcyon).width(Length::Fill).into(),
                container(desktop).width(Length::Fill).into(),
            ])
            .spacing(GAP)
            .into()
        } else {
            column::with_children(vec![halcyon, desktop.into()])
                .spacing(GAP)
                .into()
        }
    }

    fn startup_row(&self) -> Element<'_, Message> {
        let ready = self.service_known && !self.busy && !preview();
        control(
            "Start when you sign in",
            "",
            container(
                toggler(self.service.startup)
                    .name("Start when you sign in")
                    .on_toggle_maybe(ready.then_some(Message::Startup)),
            )
            .id(cosmic::widget::Id::new("service-startup"))
            .into(),
        )
    }

    /// Whether Halcyon is on, with the way to change it.
    fn service_row(&self) -> Element<'_, Message> {
        const TITLE: &str = "Background service";
        if self.service_known && self.service.standalone {
            return control(
                TITLE,
                "Started by hand",
                cosmic::widget::space().width(0.).height(0.).into(),
            );
        }
        let ready = self.service_known && !self.busy && !preview();
        let running = self.service.running;
        control(
            TITLE,
            if preview() {
                "Not in this preview"
            } else if !self.service_known {
                "Checking…"
            } else if running {
                "Running"
            } else {
                "Stopped"
            },
            button::standard(if running { "Stop" } else { "Start" })
                .id(cosmic::widget::Id::new("service-running"))
                .on_press_maybe(ready.then_some(Message::Background(!running)))
                .into(),
        )
    }
}
