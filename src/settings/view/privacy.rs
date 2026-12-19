use super::*;

/// Keep both the report and the opt-out visible beside the switch, including
/// during setup. The detailed field list lives in docs/PRIVACY.md.
pub(in crate::settings) const USAGE_SHARED: &str = concat!(
    "Daily reports never include widget contents.\n",
    "Usage · First run, active days and hours, features, Settings pages used, setup progress and error counts.\n",
    "System · Random installation ID, country, app, Linux and COSMIC versions, update source, GPU vendor, display count and highest resolution."
);
pub(in crate::settings) const USAGE_CHOICE: &str =
    "Saves immediately. Turning this off sends only a preference update.";

impl Settings {
    pub(in crate::settings) fn usage_control(&self) -> Element<'_, Message> {
        // What is shared is consent text: always on screen, never behind "?".
        let mut controls = vec![split(
            label("Share usage data", BODY, FG),
            container(
                toggler(self.usage_enabled)
                    .name("Share usage data")
                    .on_toggle_maybe((!self.usage_busy).then_some(Message::ShareUsage)),
            )
            .id(cosmic::widget::Id::new("share-usage-data"))
            .into(),
        )];
        // Use the entire width for disclosure, and keep its switch aligned
        // to the title when the text spans several lines.
        controls.push(label(USAGE_CHOICE, CAPTION, FG));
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
        column::with_children(controls).spacing(5).into()
    }
    pub(in crate::settings) fn privacy_section(&self) -> Element<'_, Message> {
        column::with_children(vec![
            group(
                None,
                vec![
                    self.usage_control(),
                    group_row(
                        "Privacy policy",
                        "",
                        button::text("Open policy ↗")
                            .on_press(Message::OpenPrivacy)
                            .into(),
                    ),
                ],
            ),
            group(
                None,
                vec![detail_state(
                    "Connected services",
                    "Weather sends searches and coordinates to Open-Meteo. Markets sends symbols to your quote provider. These connections work even when usage sharing is off.",
                )],
            ),
        ])
        .spacing(16)
        .into()
    }
}
