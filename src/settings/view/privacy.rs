use super::*;

/// Everything a daily report carries, in the words shown beside the switch.
/// docs/PRIVACY.md lists the same fields with their exact values.
pub(in crate::settings) const USAGE_SHARED: &str = "The app version, your country, which days you use it, which main features are on, which Settings pages you open, how many hours it runs, crashes, failed updates and image timeouts, how far setup gets, your Linux distribution and COSMIC version, graphics maker, number of displays and largest screen resolution. Never what's in your widgets.";

impl Settings {
    pub(in crate::settings) fn usage_control(&self) -> Element<'_, Message> {
        // What is shared is consent text: always on screen, never behind "?".
        let mut controls = vec![split(
            label("Share usage data", BODY, FG),
            container(
                toggler(self.usage_enabled)
                    .on_toggle_maybe((!self.usage_busy).then_some(Message::ShareUsage)),
            )
            .id(cosmic::widget::Id::new("share-usage-data"))
            .into(),
        )];
        // Use the entire width for disclosure, and keep its switch aligned
        // to the title when the text spans several lines.
        controls.push(label(USAGE_SHARED, CAPTION, MUTED));
        if self.usage_busy {
            controls.push(label("Saving…", 12., MUTED));
        }
        if let Some(error) = &self.usage_error {
            controls.push(label(
                format!("Your choice wasn't saved: {error}. Please try again."),
                12.,
                Color::from_rgb(1., 0.55, 0.5),
            ));
        }
        column::with_children(controls).spacing(8).into()
    }
    pub(in crate::settings) fn privacy_section(&self) -> Element<'_, Message> {
        column::with_children(vec![
            group(
                Some("Sharing"),
                vec![
                    self.usage_control(),
                    group_row(
                        "Privacy policy",
                        "",
                        button::text("Read it ↗")
                            .on_press(Message::OpenPrivacy)
                            .into(),
                    ),
                ],
            ),
            group(
                Some("Outside usage reports"),
                vec![detail_state(
                    "Widget contents and accounts",
                    "Usage reports exclude their contents. Connected services receive the information they need, such as a city for weather or stock symbols for quotes.",
                )],
            ),
        ])
        .spacing(16)
        .into()
    }
}
