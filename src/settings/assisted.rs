//! Widget Builder owns a single optional request. Closing it cancels the
//! process and drops the description. Only a validated design joins history.
use super::*;
use crate::recipes::{
    Recipe,
    assistant::{
        self,
        cli::{self, Agent, Installed},
    },
};
use tokio::sync::oneshot;

#[derive(Clone)]
pub enum Action {
    Toggle,
    Select(Option<Agent>),
    Describe(String),
    Example,
    Draft,
    Stop,
    Copy,
    Paste,
    Received(u64, Result<String, String>),
}
impl std::fmt::Debug for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Widget design assistant")
    }
}

#[derive(Default)]
pub struct Panel {
    pub open: bool,
    pub tools: Vec<Installed>,
    pub opencode: bool,
    pub agent: Option<Agent>,
    pub instruction: String,
    pub status: Option<(bool, String)>,
    ticket: u64,
    pending: Option<Request>,
}
struct Request {
    original: Recipe,
    _cancel: Option<oneshot::Sender<()>>,
}

impl Panel {
    pub fn close(&mut self) {
        *self = Self {
            ticket: self.ticket.wrapping_add(1),
            ..Self::default()
        };
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    fn start(&mut self, original: &Recipe, stop: Option<oneshot::Sender<()>>) -> u64 {
        self.ticket = self.ticket.wrapping_add(1);
        self.pending = Some(Request {
            original: original.clone(),
            _cancel: stop,
        });
        self.status = None;
        self.ticket
    }
    fn complete(
        &mut self,
        ticket: u64,
        draft: &Recipe,
        output: Result<String, String>,
    ) -> Option<Recipe> {
        if self.ticket != ticket {
            return None;
        }
        let original = self.pending.take()?.original;
        let result = if &original == draft {
            output.and_then(|s| assistant::parse(&original, &s))
        } else {
            Err("The layout changed. Try again with your current design.".into())
        };
        match result {
            Ok(proposal) if proposal == original => {
                self.status = Some((false, "This already matches your design.".into()));
                None
            }
            Ok(proposal) => {
                self.status = Some((
                    false,
                    "Preview updated. Refine it, undo, or apply when ready.".into(),
                ));
                self.instruction.clear();
                Some(proposal)
            }
            Err(error) => {
                self.status = Some((true, error));
                None
            }
        }
    }
    pub fn example(kind: crate::recipes::Kind) -> &'static str {
        use crate::recipes::Kind::*;
        match kind {
            Clock => "Time first, date below it and a small 'Deep work' caption.",
            Weather => "Temperature first, then the city and a forecast on wide cards.",
            Calendar => "Put today’s agenda first, followed by the date and a settings button.",
            System => "Show power, CPU and memory. Two columns in the wide view.",
            Music => "A paper finish with album art, track name and playback controls.",
            Focus => "Large timer digits, session dots and controls with a carbon finish.",
            Notes => "Stack the note below its controls with a divider and a paper finish.",
            Devices => "Stack the battery rings below their title in a tidal finish.",
        }
    }
}

impl Settings {
    pub(super) fn update_assisted(&mut self, action: Action) -> Task<Message> {
        if self.page != Page::Builder {
            self.assisted.close();
            return Task::none();
        }
        let panel = &mut self.assisted;
        let draft = &self.recipe_editor.draft;
        match action {
            Action::Toggle if panel.open => panel.close(),
            Action::Toggle => {
                panel.open = true;
                (panel.tools, panel.opencode) = cli::detect();
                panel.agent = panel.tools.first().map(|t| t.agent);
            }
            _ if !panel.open => {}
            Action::Stop => {
                panel.pending = None;
                panel.status = Some((false, "Request cancelled.".into()));
            }
            Action::Received(ticket, result) if panel.ticket == ticket && panel.busy() => {
                if self.native_busy {
                    panel.pending = None;
                    panel.status = Some((
                        true,
                        "Your design is saving. Try again when it finishes.".into(),
                    ));
                } else if let Some(proposal) = panel.complete(ticket, draft, result) {
                    self.update_recipe(recipes::Message::Proposed(Box::new(proposal)));
                }
            }
            _ if panel.busy() || self.native_busy => {}
            Action::Select(agent)
                if agent.is_none() || panel.tools.iter().any(|t| Some(t.agent) == agent) =>
            {
                panel.agent = agent;
                panel.status = None;
            }
            Action::Describe(s) => {
                panel.instruction = s
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(assistant::MAX_DESCRIPTION)
                    .collect();
                panel.status = None;
            }
            Action::Example => {
                panel.instruction = Panel::example(draft.kind).to_owned();
                panel.status = None;
            }
            Action::Copy | Action::Draft if panel.instruction.trim().is_empty() => {}
            Action::Copy => {
                let prompt = assistant::prompt(draft, &panel.instruction);
                panel.status = Some((
                    false,
                    "Paste into your assistant. Copy its JSON answer, then choose Paste design."
                        .into(),
                ));
                return cosmic::iced::clipboard::write(prompt);
            }
            Action::Paste => {
                let ticket = panel.start(draft, None);
                return cosmic::iced::clipboard::read().map(move |contents| {
                    let result = contents.ok_or_else(|| "Copy the JSON design first.".into());
                    cosmic::Action::App(Message::Assisted(Action::Received(ticket, result)))
                });
            }
            Action::Draft => {
                if let Some(tool) = panel
                    .tools
                    .iter()
                    .find(|t| Some(t.agent) == panel.agent)
                    .cloned()
                {
                    let prompt = assistant::prompt(draft, &panel.instruction);
                    let (tx, rx) = oneshot::channel();
                    let ticket = panel.start(draft, Some(tx));
                    return cosmic::task::future(async move {
                        Message::Assisted(Action::Received(ticket, tool.run(prompt, rx).await))
                    });
                }
            }
            _ => {}
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recipes::Kind;

    #[test]
    fn cancelled_stale_and_changed_drafts_are_not_overwritten() {
        let mut panel = Panel::default();
        let draft = Recipe::starter(Kind::Clock);
        let answer = || Ok(r#"{"name":"Simple","parts":["face"]}"#.to_string());
        let old = panel.start(&draft, None);
        panel.close();
        let current = panel.start(&draft, None);
        assert!(panel.complete(old, &draft, answer()).is_none());
        assert!(panel.busy());
        let changed = Recipe::starter(Kind::Clock);
        assert!(panel.complete(current, &changed, answer()).is_none());
        assert!(panel.status.unwrap().0);
    }

    #[test]
    fn preview_is_undoable_private_and_reachable_in_compact_builder() {
        if crate::displays::test_support::isolated(
            "settings::assisted::tests::preview_is_undoable_private_and_reachable_in_compact_builder",
        ) {
            return;
        }
        use crate::settings::tests::{native_reveal, send_settings};
        std::fs::write(
            Config::path().unwrap(),
            br#"{"onboarded":true,"setup_dismissed":true}"#,
        )
        .unwrap();
        let (mut app, _) = Settings::init(Core::default(), Page::Builder);
        send_settings(
            &mut app,
            Message::Recipe(recipes::Message::New(Kind::System)),
        );
        let before = app.recipe_editor.draft.clone();
        let stored = std::fs::read(Config::path().unwrap()).unwrap();
        send_settings(&mut app, Message::Assisted(Action::Toggle));
        send_settings(&mut app, Message::Assisted(Action::Example));
        assert!(app.assisted.open);
        assert!(!app.assisted.instruction.is_empty());
        for size in [Size::new(820., 590.), Size::new(1220., 880.)] {
            send_settings(&mut app, Message::Resized(size));
            let mut ui = crate::native_test::Native::new(Size::new(size.width, size.height - 48.));
            for id in [
                "builder-assistant",
                "assistant-request",
                "assistant-example",
                "assistant-copy",
                "assistant-paste",
            ] {
                native_reveal(&app, &mut ui, id);
            }
            assert!(ui.duplicate_ids(app.settings_view()).is_empty());
            ui.capture(
                app.settings_view(),
                &cosmic::Theme::dark(),
                &format!("assistant-{}", size.width),
            );
        }
        let ticket = app.assisted.start(&before, None);
        let response = r#"{"name":"Pulse","parts":["power","cpu","memory"],"wide":"split"}"#;
        send_settings(
            &mut app,
            Message::Assisted(Action::Received(ticket, Ok(response.to_owned()))),
        );
        assert!(app.recipe_editor.dirty());
        assert_eq!(app.recipe_editor.draft.name, "Pulse");
        assert_eq!(app.recipe_editor.draft.id, before.id);
        assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), stored);
        assert!(app.recipe_editor.undo_step());
        assert_eq!(app.recipe_editor.draft, before);
        send_settings(
            &mut app,
            Message::Assisted(Action::Describe("do not save this".into())),
        );
        send_settings(&mut app, Message::Page(Page::Home));
        assert!(app.assisted.instruction.is_empty());
        assert!(!app.assisted.open);
    }
}
