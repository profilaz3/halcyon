//! Accessibility: the supported app-motion preference and its limits,
//! easier reading, and where the keyboard shortcuts are.
use super::desktop::WARN;
use super::*;
use crate::settings::motion::Message as Edit;

impl Settings {
    pub(super) fn motion_page(&self) -> Element<'_, Message> {
        let editor = &self.motion;
        let unavailable = matches!(editor.current(), Some(Err(_)));
        let apps: Element<'_, Message> = match (editor.current(), editor.shown()) {
            (Some(Err(_)), _) => label("Not available", 13., MUTED),
            (_, Some(on)) => toggler(!on)
                .on_toggle_maybe(
                    editor
                        .can_change()
                        .then_some(|reduce: bool| Message::Motion(Edit::Animations(!reduce))),
                )
                .into(),
            _ => label("Reading…", 13., MUTED),
        };
        // Why it can't be used stays in view; what it does waits on the title.
        let mut motion = vec![if unavailable {
            group_row_state("Reduce motion", "Your system doesn't offer this yet", apps)
        } else {
            group_row(
                "Reduce motion",
                "Less animation in Halcyon, most apps and web browsers",
                apps,
            )
        }];
        if editor.read_only().is_some() {
            motion.push(label("Changes are off in this preview", 12., WARN));
        }
        // Opens the dock's folded section at the setting itself.
        motion.push(self.link_row(
            "Dock and panel hide timing",
            "How fast they hide and slide back in",
            Message::SearchResult(crate::settings::navigation::DOCK_HIDE_TIMING),
            "accessibility-dock".into(),
        ));
        column::with_children(vec![
            group(Some("Motion"), motion),
            group(
                Some("Reading"),
                vec![
                    // The same switch as Appearance › Easier to read.
                    group_row(
                        "Easier-to-read widgets",
                        "Stronger text contrast on widget cards",
                        container(
                            toggler(self.config.appearance.contrast_assist)
                                .on_toggle(Message::ContrastAssist),
                        )
                        .id(cosmic::widget::Id::new("accessibility-readability-toggle"))
                        .into(),
                    ),
                    self.link_row(
                        "Colors & fonts",
                        "Text and icons across your desktop",
                        Message::Page(Page::DesktopAppearance),
                        "accessibility-fonts".into(),
                    ),
                    // The same switch as Halcyon › Interface, where people
                    // who need the words look first.
                    group_row(
                        "Show explanations",
                        "What each setting does, under its name",
                        container(
                            toggler(self.config.show_explanations)
                                .on_toggle(Message::ShowExplanations),
                        )
                        .id(cosmic::widget::Id::new("accessibility-explanations-toggle"))
                        .into(),
                    ),
                ],
            ),
            group(Some("Keys in this window"), keyboard_rows()),
            group(
                None,
                vec![
                    self.link_row(
                        "Arrange in this window",
                        "Move and resize widgets from a list, without dragging",
                        Message::ArrangeInWindow,
                        "accessibility-arrange".into(),
                    ),
                    button::custom(
                        row::with_children(vec![
                            detail(
                                "More in COSMIC Settings",
                                "Screen reader, zoom, high contrast and more",
                            ),
                            label("↗", 16., MUTED),
                        ])
                        .spacing(12)
                        .align_y(Alignment::Center),
                    )
                    .class(nav_style(false, self.settings_accent()))
                    .padding([4, 0])
                    .width(Length::Fill)
                    .on_press(Message::OpenDesktop("accessibility"))
                    .into(),
                ],
            ),
        ])
        .spacing(16)
        .into()
    }
}

/// The keys that work everywhere in Settings, each with what it does.
pub(super) const KEYS: [(&[&str], &str, &str); 5] = [
    (&["Ctrl", "F"], "Search settings", "Find a setting by name"),
    (&["Ctrl", "Z"], "Undo", "Put back the last change"),
    (&["Alt", "←"], "Go back", "Return to the page you were on"),
    (
        &["Tab"],
        "Move between controls",
        "Shift+Tab moves the other way",
    ),
    (
        &["Esc"],
        "Close",
        "Closes the open color panel, list or search",
    ),
];

fn keyboard_rows<'a>() -> Vec<Element<'a, Message>> {
    KEYS.iter()
        .map(|(caps, title, description)| {
            let caps: Vec<_> = caps
                .iter()
                .map(|cap| super::shortcuts::keycap(*cap, false))
                .collect();
            group_row(
                *title,
                *description,
                row::with_children(caps)
                    .spacing(3)
                    .align_y(Alignment::Center)
                    .into(),
            )
        })
        .collect()
}
