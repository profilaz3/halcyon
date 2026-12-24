use super::*;
use crate::settings::support::{CrashStage, GUIDES, Health, Message as Edit, NEEDS_ACCOUNT};

fn action<'a>(title: &'static str, message: Edit) -> Element<'a, Message> {
    button::text(title)
        .on_press(Message::Support(message))
        .into()
}
// Keep the account requirement on the same line as the GitHub action when
// the surrounding row wraps. Copying and saving a report work offline.
fn with_account_note<'a>(link: Element<'a, Message>) -> Element<'a, Message> {
    row::with_children(vec![link, label(NEEDS_ACCOUNT, 12., MUTED)])
        .spacing(4)
        .align_y(Alignment::Center)
        .into()
}

impl Settings {
    /// Offered once after a crash, on Looks and Help, until it's answered.
    pub(super) fn crash_card(&self) -> Option<Element<'_, Message>> {
        let card = &self.support.crash;
        let report = card.report.as_ref()?;
        let button_id = |id| cosmic::widget::Id::new(id);
        let (title, text) = match card.stage {
            CrashStage::Sent => ("Report sent", "Thank you. It helps us fix this crash."),
            CrashStage::Failed => (
                report.part.stopped(),
                "Couldn’t send the report. Check your connection and try again.",
            ),
            CrashStage::Offered | CrashStage::Sending => (
                report.part.stopped(),
                "Send an anonymous report so we can fix it.",
            ),
        };
        let buttons = if card.stage == CrashStage::Sent {
            vec![
                button::standard("Close")
                    .id(button_id("crash-dismiss"))
                    .on_press(Message::Support(Edit::DismissCrash))
                    .into(),
            ]
        } else {
            let sending = card.stage == CrashStage::Sending;
            vec![
                button::suggested(if sending { "Sending…" } else { "Send report" })
                    .id(button_id("crash-send"))
                    .on_press_maybe((!sending).then_some(Message::Support(Edit::SendCrash)))
                    .into(),
                button::text(if card.details {
                    "Hide details"
                } else {
                    "What’s in it?"
                })
                .id(button_id("crash-details"))
                .on_press(Message::Support(Edit::CrashDetails(!card.details)))
                .into(),
                button::text("Don’t send")
                    .id(button_id("crash-dismiss"))
                    .on_press_maybe((!sending).then_some(Message::Support(Edit::DismissCrash)))
                    .into(),
            ]
        };
        let mut lines = vec![
            label(title, 15., FG),
            label(text, 13., MUTED),
            row::with_children(buttons)
                .spacing(8)
                .align_y(Alignment::Center)
                .wrap()
                .into(),
        ];
        if card.details {
            lines.extend(report.lines().into_iter().map(|(name, value)| {
                row::with_children(vec![
                    container(label(name, 13., MUTED)).width(150).into(),
                    container(label(value, 13., FG)).width(Length::Fill).into(),
                ])
                .spacing(8)
                .into()
            }));
            lines.push(label(
                "Nothing else is sent: no error message, name, file or ID.",
                12.,
                MUTED,
            ));
        }
        Some(
            container(pages::section(lines))
                .id(button_id("crash-card"))
                .into(),
        )
    }

    pub(super) fn help_page(&self) -> Element<'_, Message> {
        if let Some(report) = &self.support.report {
            return column::with_children(vec![
                pages::section(vec![label(report.clone(), 14., FG)]),
                label(crate::settings::support::issue_hint(report), 14., MUTED),
                row::with_children(vec![
                    button::suggested("Copy report")
                        .id(cosmic::widget::Id::new("help-copy-report"))
                        .on_press(Message::Support(Edit::Copy))
                        .into(),
                    button::standard("Save report…")
                        .on_press(Message::Support(Edit::Save))
                        .into(),
                    with_account_note(
                        button::text("Draft on GitHub ↗")
                            .id(cosmic::widget::Id::new("help-open-issue"))
                            .on_press(Message::Support(Edit::ReportProblem))
                            .into(),
                    ),
                ])
                .spacing(8)
                .align_y(Alignment::Center)
                .wrap()
                .into(),
                label(self.support.notice.unwrap_or(""), 12., MUTED),
            ])
            .spacing(16)
            .into();
        }
        let snapshot = self.help_snapshot();
        let mut items: Vec<Element<'_, Message>> = self.crash_card().into_iter().collect();
        items.push(group(
            None,
            vec![group_row_state(
                "Report a problem",
                "The preview stays on this device.",
                button::standard("Preview report")
                    .id(cosmic::widget::Id::new("help-preview-report"))
                    .on_press(Message::Support(Edit::Preview(true)))
                    .into(),
            )],
        ));
        items.push(
            row::with_children(
                GUIDES
                    .iter()
                    .map(|&(title, url, account)| {
                        let link = action(title, Edit::Guide(url));
                        if account {
                            with_account_note(link)
                        } else {
                            link
                        }
                    })
                    .collect::<Vec<_>>(),
            )
            .spacing(8)
            .align_y(Alignment::Center)
            .wrap()
            .into(),
        );
        let accent = self.settings_accent();
        let mut rows = Vec::new();
        for c in &snapshot.components {
            let color = match c.health {
                Health::Healthy => super::HEALTHY,
                Health::Attention => super::desktop::WARN,
                _ => MUTED,
            };
            let mut parts = vec![dot(color, 8.), detail_state(c.name, c.state)];
            if c.health == Health::Healthy {
                rows.push(
                    container(
                        row::with_children(parts)
                            .spacing(12)
                            .align_y(Alignment::Center),
                    )
                    .padding([4, 0])
                    .into(),
                );
            } else {
                parts.push(icon::from_name("go-next-symbolic").size(16).icon().into());
                rows.push(
                    button::custom(
                        row::with_children(parts)
                            .spacing(12)
                            .align_y(Alignment::Center),
                    )
                    .class(nav_style(false, accent))
                    .padding([4, 0])
                    .width(Length::Fill)
                    .on_press(Message::Support(Edit::Open(c.action)))
                    .into(),
                );
            }
        }
        items.push(split(
            text::heading("How things are running").into(),
            button::standard(if self.support.loading {
                "Checking…"
            } else {
                "Check again"
            })
            .on_press_maybe((!self.support.loading).then_some(Message::Support(Edit::Refresh)))
            .into(),
        ));
        items.push(group(None, rows));
        column::with_children(items).spacing(16).into()
    }
}
