use super::*;
use crate::settings::navigation::PRIVACY;
use crate::settings::shortcuts::Action as ShortcutAction;

const USAGE_DESCRIPTION: &str = "Share usage data";
const USAGE_DETAILS: &str = "usage-details";

/// The same offline explanation is available in setup and Privacy.
pub(in crate::settings) const USAGE_SHARED: &str = concat!(
    "Daily reports never include widget contents.\n",
    "Usage · First run, active days and hours, features, Settings pages used, setup progress and error counts.\n",
    "System · Random installation ID, country, app, Linux and COSMIC versions, update source, GPU vendor, display count and highest resolution."
);
pub(in crate::settings) const USAGE_CHOICE: &str =
    "Saves immediately. Turning this off sends only a preference update.";

impl Settings {
    /// An independent tree: previews, inspection overlays, editable values,
    /// toasts and their accessibility nodes all leave the window together.
    pub(super) fn sharing_view(&self) -> Element<'_, Message> {
        let accent = self.settings_accent();
        let body = column::with_children(vec![
            icon::from_name("security-high-symbolic")
                .size(42)
                .symbolic(true)
                .into(),
            text::title2("Screen sharing mode is on").into(),
            label(
                "Halcyon is hiding private details. Your edits are still here.",
                15.,
                FG,
            ),
            label(
                "Other apps and system notifications may still appear.",
                BODY,
                MUTED,
            ),
            button::suggested("End screen sharing mode")
                .id("sharing-stop".into())
                .on_press(Message::Sharing(crate::screen_sharing::Action::Set(false)))
                .into(),
            label(
                if self.sharing.error {
                    "Couldn’t turn it off. Check your session and try again."
                } else {
                    "Ctrl+Shift+S in Settings"
                },
                CAPTION,
                if self.sharing.error {
                    desktop::WARN
                } else {
                    accent
                },
            ),
        ])
        .align_x(Alignment::Center)
        .spacing(14);
        container(body)
            .padding(20)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into()
    }

    pub(super) fn action_shortcut(&self, action: ShortcutAction) -> Element<'_, Message> {
        let caption = self
            .shortcuts
            .binding_label(action)
            .map(|label| format!("{label}  ·  Edit…"))
            .unwrap_or_else(|| "Set global shortcut…".into());
        button::text(caption)
            .on_press_maybe((!self.native_busy).then_some(Message::ActionShortcut(action)))
            .into()
    }

    fn sharing_options(&self) -> Element<'_, Message> {
        self.search_target("sharing-options", group(None, vec![
            group_row_state(
                "Screen sharing mode",
                "Hide Halcyon widgets, activity details and window previews. Other apps and system notifications stay visible.",
                button::standard("Start mode").id("sharing-start".into())
                    .on_press(Message::Sharing(crate::screen_sharing::Action::Set(true))).into(),
            ),
            group_row_state(
                "Keyboard shortcut", "Ctrl+Shift+S in Settings",
                self.action_shortcut(ShortcutAction::ScreenSharing),
            ),
        ]))
    }
    pub(super) fn usage_details_open(&self) -> bool {
        self.help_open == Some(USAGE_DETAILS)
    }

    pub(super) fn usage_details(&self) -> Element<'_, Message> {
        column::with_children(vec![
            label(USAGE_CHOICE, CAPTION, FG),
            label(USAGE_SHARED, CAPTION, MUTED),
        ])
        .spacing(5)
        .width(Length::Fill)
        .into()
    }

    pub(in crate::settings) fn usage_control(&self) -> Element<'_, Message> {
        let open = self.usage_details_open();
        let hint = if open {
            "Hide usage details"
        } else {
            "What data is shared?"
        };
        let details = button::icon(icon::from_name("dialog-information-symbolic").size(16))
            .id(USAGE_DETAILS.into())
            .name(hint)
            .on_press(Message::ToggleHelp(USAGE_DETAILS));
        let toggle = container(
            toggler(self.usage_enabled)
                .name(PRIVACY.label)
                .description(USAGE_DESCRIPTION)
                .on_toggle_maybe((!self.usage_busy).then_some(Message::ShareUsage)),
        )
        .id(cosmic::widget::Id::new("share-usage-data"));
        let mut controls = vec![split(
            detail_state(PRIVACY.label, USAGE_DESCRIPTION),
            row::with_children(vec![tip::tip(details, hint), toggle.into()])
                .spacing(8)
                .align_y(Alignment::Center)
                .into(),
        )];
        if open && self.wizard.is_none() {
            controls.push(self.usage_details());
        }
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
            self.sharing_options(),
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
