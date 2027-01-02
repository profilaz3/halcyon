//! Explain the next step in the same terms on the widget list and its page.
//! This only reads the last service, output and geometry observations.
use super::*;
use crate::layout_state::Presence;

pub(super) struct Status {
    pub text: String,
    action: Option<(&'static str, &'static str, Message)>,
}

impl Status {
    fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            action: None,
        }
    }
    fn action(mut self, id: &'static str, label: &'static str, message: Message) -> Self {
        self.action = Some((id, label, message));
        self
    }
    /// Whether something about this one widget keeps it from showing.
    pub(super) fn needs_help(&self) -> bool {
        self.action.as_ref().is_some_and(|(id, _, _)| {
            !matches!(*id, "show-all-for" | "locate" | "arrange-here" | "make-room")
        })
    }
    pub fn button(&self, widget: Widget, busy: bool) -> Element<'static, Message> {
        let Some((id, verb, message)) = &self.action else {
            return cosmic::widget::space().width(0.).height(0.).into();
        };
        button::text(*verb)
            .padding([6, 8])
            .id(cosmic::widget::Id::new(format!(
                "widget-{id}-{}",
                widget.key()
            )))
            .on_press_maybe((!busy).then(|| message.clone()))
            .into()
    }
}

impl Settings {
    pub(super) fn widget_readiness(&self, widget: Widget) -> &'static str {
        use crate::settings::wizard::follow_up::Task;
        if widget == Widget::Notes && self.tools.unsaved() {
            return "Unsaved note";
        }
        Task::missing(widget, &self.config, self.calendar.connection.connected())
            .map_or("", Task::title)
    }

    /// What the widgets last said about `host` on the desktop.
    fn presence(&self, host: Widget) -> Option<Presence> {
        self.placement
            .preview_snapshot()
            .widgets
            .iter()
            .find(|g| g.key == host.key())
            .and_then(|g| g.presence)
    }
    /// Whether `widget` is on but has no free place on its display. That may
    /// be so before it is set up, which its status asks for first.
    pub(super) fn needs_room(&self, widget: Widget) -> bool {
        self.config.widget_visible(widget)
            && !self.widgets_stopped()
            && self.presence(self.config.widget_host(widget)) == Some(Presence::NoRoom)
    }

    pub(super) fn widget_status(&self, widget: Widget) -> Status {
        let c = &self.config;
        let host = c.widget_host(widget);
        let target = crate::settings::navigation::widget_page(widget);
        let own = self.page == target;
        // Group membership is already explicit in the nested list and
        // on the page switch. Keep this line for the actual state.
        if !c.widget_selected(widget) {
            return Status::new("Hidden");
        }
        if !c.widgets_visible {
            return Status::new("All widgets are hidden").action(
                "show-all-for",
                "Show all",
                Message::Desktop(true),
            );
        }
        let setup = self.widget_readiness(widget);
        if !setup.is_empty() && widget != Widget::Notes {
            // The editor already puts the missing input next to its control.
            // Keep the prompt on the list, where it leads to that editor.
            if own {
                return Status::new("");
            }
            let help = Status::new(setup);
            return if widget == Widget::Weather {
                help.action(
                    "setup",
                    "Set up",
                    Message::SearchResult(crate::settings::navigation::city_hit()),
                )
            } else {
                help.action("setup", "Set up", Message::Page(target))
            };
        }
        if self.widgets_stopped() {
            // Overview already has one action for the common service.
            // Individual editors still need a way to start it directly.
            if self.page == Page::Overview {
                return Status::new("Ready to show");
            }
            return Status::new("Widgets stopped").action(
                "start",
                "Start",
                Message::Background(true),
            );
        }
        let snapshot = self.placement.preview_snapshot();
        let presence = self.presence(host);
        let output = self.displays.widget(c, host);
        let live = !self.displays.outputs().is_empty();
        let hidden = c
            .widget_monitors
            .get(host.key())
            .is_some_and(|pref| pref.hide_disconnected);
        if hidden
            && ((live && output.is_none())
                || (!live && presence == Some(Presence::DisplayUnavailable)))
        {
            let why = self.displays.selected(None).map_or_else(
                || "Display disconnected".to_owned(),
                |fallback| {
                    format!(
                        "Display disconnected · Use {} until it returns",
                        fallback.display_name()
                    )
                },
            );
            return Status::new(&why).action(
                "fallback",
                "Recover",
                Message::WidgetMonitorHide(host, false),
            );
        }
        if self.service_unavailable {
            return Status::new("Can’t check widget service").action(
                "retry",
                "Retry",
                Message::RefreshService,
            );
        }
        if !self.service_known {
            return Status::new("Checking widgets");
        }
        match presence {
            Some(Presence::WaitingForMusic) => return Status::new("Waiting for a track"),
            Some(Presence::NeedsSetup) => {
                let cause = match widget {
                    Widget::Messages => "Check KDE Connect",
                    Widget::Markets => "Connect your data provider",
                    Widget::Folder => "Check the selected folder",
                    _ => "Needs setup",
                };
                let status = Status::new(cause);
                return if own {
                    status
                } else {
                    status.action("setup", "Set up", Message::Page(target))
                };
            }
            Some(Presence::NoRoom) => {
                return Status::new("No room on this display").action(
                    "make-room",
                    "Arrange",
                    Message::ArrangeWidget(host),
                );
            }
            Some(Presence::DisplayUnavailable) if !live => {
                return Status::new("Waiting for display");
            }
            _ => {}
        }
        // The library already numbers the displays. Leave the full model and
        // status on the widget page, where they have room.
        let in_library = self.page == Page::Overview;
        let screen = output
            .map(|out| {
                if self.displays.outputs().len() > 1 {
                    let number = self
                        .displays
                        .outputs()
                        .iter()
                        .position(|o| o.handle == out.handle)
                        .unwrap_or_default()
                        + 1;
                    if in_library {
                        format!("Display {number}")
                    } else {
                        format!("Display {number} · {}", out.display_name())
                    }
                } else {
                    out.display_name()
                }
            })
            .or_else(|| {
                let name = snapshot
                    .widget_displays
                    .get(host.key())
                    .map(String::as_str)
                    .or_else(|| snapshot.display.as_ref().and_then(|d| d.output.as_deref()))?;
                Some(self.displays.display_name(name))
            });
        let title = if widget == Widget::Notes && !setup.is_empty() {
            setup
        } else if presence == Some(Presence::Shown) {
            "Running"
        } else if widget == Widget::Music {
            "Appears with a track"
        } else {
            "Enabled"
        };
        let group = c.widget_stacks.iter().find(|s| s.members.contains(&host))
            .and_then(|stack| {
                let pages = stack.pages_in(snapshot, |w| c.widget_visible(w));
                let index = pages.iter().position(|w| *w == host)?;
                (pages.len() >= 2).then_some((index + 1, pages.len()))
            });
        let title = match group {
            Some((page, total)) if setup.is_empty() => format!("Stack · {page} of {total}"),
            _ => title.to_owned(),
        };
        let text = match screen {
            // With one display its name says nothing.
            Some(_) if in_library && self.displays.outputs().len() < 2 => title,
            Some(name)
                if in_library
                    && group.is_none()
                    && setup.is_empty()
                    && presence == Some(Presence::Shown) =>
            {
                name
            }
            Some(name) => format!("{title} on {name}"),
            None => title,
        };
        let state = Status::new(text);
        if presence == Some(Presence::DisplayUnavailable) || self.canvas_visible() {
            state
        } else if desktop_command_path().is_none() {
            state.action("arrange-here", "Arrange", Message::EditWidgetLayout(host))
        } else {
            let action = if group.is_some() { "Find stack" } else { "Find it" };
            state.action("locate", action, Message::LocateWidget(widget))
        }
    }
}
