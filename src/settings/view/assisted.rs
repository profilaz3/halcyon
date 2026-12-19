use super::*;
use crate::settings::assisted::{Action, Panel};

fn request(action: Action) -> Message {
    Message::Assisted(action)
}

impl Settings {
    pub(super) fn assisted_toggle(&self) -> Element<'_, Message> {
        button::standard(if self.assisted.open {
            "Close assistant"
        } else {
            "Design with AI"
        })
        .id("builder-assistant".into())
        .on_press(request(Action::Toggle))
        .into()
    }

    pub(super) fn assisted_view(&self) -> Element<'_, Message> {
        let panel = &self.assisted;
        let kind = self.recipe_editor.draft.kind;
        let busy = panel.busy();
        let ready = !self.native_busy && !busy;
        let mut rows = vec![];
        let mut choices = panel
            .tools
            .iter()
            .map(|tool| {
                (
                    tool.agent.title().into(),
                    panel.agent == Some(tool.agent),
                    ready.then(|| request(Action::Select(Some(tool.agent)))),
                )
            })
            .collect::<Vec<_>>();
        choices.push((
            if panel.opencode {
                "OpenCode / other"
            } else {
                "Copy and paste"
            }
            .into(),
            panel.agent.is_none(),
            ready.then(|| request(Action::Select(None))),
        ));
        if choices.len() > 1 {
            rows.push(group_row(
                format!("Design a {}", kind.title().to_lowercase()),
                "",
                segmented(choices, self.settings_accent()),
            ));
        }
        let example = Panel::example(kind);
        let input = text_input(example, &panel.instruction)
            .id("assistant-request".into())
            .width(Length::Fill);
        let input = if ready {
            input.on_input(|value| request(Action::Describe(value)))
        } else {
            input
        };
        let try_one = button::text("Example")
            .id("assistant-example".into())
            .on_press_maybe(ready.then(|| request(Action::Example)));
        rows.push(
            row::with_children(vec![input.into(), try_one.into()])
                .align_y(Alignment::Center)
                .spacing(8)
                .into(),
        );
        let help = if let Some(agent) = panel.agent {
            format!(
                "{} gets your request and the layout of the native parts. Its configured service may use the internet and account credits.",
                agent.title()
            )
        } else if panel.opencode {
            "Copy the prompt into OpenCode or another assistant. Paste its JSON answer here to preview it.".into()
        } else {
            "Copy the prompt into any assistant, then paste its JSON answer here. To draft directly, install and sign in to Codex or Claude Code.".into()
        };
        rows.push(label(help, 13., MUTED));
        let can_send = ready && !panel.instruction.trim().is_empty();
        if busy {
            rows.push(group_row(
                "Drafting…",
                "You can cancel at any time.",
                button::standard("Cancel")
                    .id("assistant-stop".into())
                    .on_press(request(Action::Stop))
                    .into(),
            ));
        } else {
            let mut actions = Vec::new();
            if panel.agent.is_some() {
                actions.push(
                    button::suggested("Draft design")
                        .id("assistant-draft".into())
                        .on_press_maybe(can_send.then(|| request(Action::Draft)))
                        .into(),
                );
            }
            actions.push(
                button::standard("Copy prompt")
                    .id("assistant-copy".into())
                    .on_press_maybe(can_send.then(|| request(Action::Copy)))
                    .into(),
            );
            actions.push(
                button::standard("Paste design")
                    .id("assistant-paste".into())
                    .on_press_maybe(ready.then(|| request(Action::Paste)))
                    .into(),
            );
            rows.push(row::with_children(actions).spacing(8).wrap().into());
        }
        if let Some((problem, status)) = &panel.status {
            rows.push(if *problem {
                self.error_line(status)
            } else {
                label(status, 13., self.settings_accent())
            });
        }
        group(None, rows)
    }
}
