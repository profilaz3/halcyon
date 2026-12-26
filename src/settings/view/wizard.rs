//! First-run setup with native, opaque theme-aware cards and controls.
//! Illustrations are local samples; the existing wizard owns apply and rollback.
use super::*;
mod first_impression;
mod widget_pages;
use crate::desktop::panels::{AutoHide, PanelDraft, PanelKind};
use crate::desktop::profiles::Preset;
use crate::settings::wizard::service::Change;
use crate::settings::wizard::widgets::Plan;
use crate::settings::wizard::{Bars, Message as Step, Shape, Step as Screen, Wizard};
use cosmic::widget::image::Handle;

const INK: Color = Color::from_rgb(0.95, 0.95, 1.);
const SOFT: Color = Color::from_rgb(0.72, 0.72, 0.84);
const LAVENDER: Color = Color::from_rgb(0.69, 0.63, 1.);
const PRIMARY: Color = Color::from_rgb(0.60, 0.53, 0.98);
const TILE: Color = Color::from_rgba(1., 1., 1., 0.05);
const EDGE: Color = Color::from_rgba(1., 1., 1., 0.12);
/// Keep the action row close to the preview on large and portrait screens.
const CARD_HEIGHT: f32 = 824.;
/// One caption under every step's preview.
const CAPTION: &str = "Preview with your choices";
const DANGER: Color = Color::from_rgb(0.96, 0.58, 0.54);

fn go(message: Step) -> Message {
    Message::Wizard(message)
}

/// A wizard background, decoded once.
pub(super) fn backdrop(welcome: bool) -> Option<Handle> {
    static WELCOME: std::sync::OnceLock<Option<Handle>> = std::sync::OnceLock::new();
    static BACKDROP: std::sync::OnceLock<Option<Handle>> = std::sync::OnceLock::new();
    let (cache, bytes): (_, &[u8]) = if welcome {
        (
            &WELCOME,
            include_bytes!("../../../assets/previews/halcyon-wing-welcome.jpg"),
        )
    } else {
        (
            &BACKDROP,
            include_bytes!("../../../assets/wizard/backdrop.jpg"),
        )
    };
    cache
        .get_or_init(|| {
            let image =
                image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg).ok()?;
            // Keep the first upload within Iced's synchronous image budget.
            // A welcome screen must not wait for a pointer event to appear.
            let rgba = image.thumbnail(912, 570).into_rgba8();
            Some(Handle::from_rgba(
                rgba.width(),
                rgba.height(),
                rgba.into_raw(),
            ))
        })
        .clone()
}

/// The Bars step's Why? beside an unavailable Islands choice.
const ISLANDS_WHY: u64 = 0x5157_4953_4c41_4e44;

fn words<'a>(value: impl Into<String>, size: f32, color: Color) -> Element<'a, Message> {
    text::body(value.into())
        .size(size)
        .line_height(1.3)
        .class(super::text_style(if color == INK {
            FG
        } else if color == SOFT {
            MUTED
        } else if color == LAVENDER {
            cosmic::theme::active().cosmic().accent_text_color().into()
        } else if color == DANGER {
            super::desktop::ERROR
        } else {
            color
        }))
        .into()
}

fn heading<'a>(value: &'static str, size: f32) -> Element<'a, Message> {
    text::title1(value)
        .size(size)
        .line_height(1.15)
        .font(cosmic::font::bold())
        .class(cosmic::theme::Text::Default)
        .into()
}

fn fill_box<'a>(
    content: Element<'a, Message>,
    color: Color,
    border: Color,
    radius: f32,
) -> cosmic::widget::Container<'a, Message, cosmic::Theme> {
    container(content).class(cosmic::theme::Container::custom(move |theme| {
        let color = if color == TILE {
            theme.current_container().component.base.into()
        } else if color == PRIMARY || color == LAVENDER {
            theme.cosmic().accent.base.into()
        } else {
            color
        };
        let border = if border == EDGE {
            theme.current_container().component.divider.into()
        } else {
            border
        };
        cosmic::iced::widget::container::Style {
            background: Some(Background::Color(color)),
            border: Border {
                radius: radius.into(),
                width: if border.a > 0. { 1. } else { 0. },
                color: border,
            },
            ..Default::default()
        }
    }))
}

/// A plain drawn shape of `w` × `h`.
fn shape<'a>(w: f32, h: f32, radius: f32, color: Color) -> Element<'a, Message> {
    fill_box(
        cosmic::iced::widget::space().into(),
        color,
        Color::TRANSPARENT,
        radius,
    )
    .width(w)
    .height(h)
    .into()
}

fn button_style(
    _background: Color,
    _hover: Color,
    border: Color,
    _radius: f32,
) -> cosmic::theme::Button {
    super::profiles::tile_style(
        border == LAVENDER,
        cosmic::theme::active().cosmic().accent_color().into(),
    )
}

fn primary<'a>(
    label: &'static str,
    id: &'static str,
    message: Option<Message>,
) -> Element<'a, Message> {
    button::suggested(label)
        .id(cosmic::widget::Id::new(id))
        .on_press_maybe(message)
        .into()
}

fn secondary<'a>(label: &'static str, id: &'static str, message: Message) -> Element<'a, Message> {
    button::standard(label)
        .id(cosmic::widget::Id::new(id))
        .on_press(message)
        .into()
}

fn quiet<'a>(label: &'static str, id: &'static str, message: Message) -> Element<'a, Message> {
    button::text(label)
        .id(cosmic::widget::Id::new(id))
        .on_press(message)
        .into()
}

/// A segmented choice whose options keep stable ids.
fn picker<'a>(
    options: Vec<(&'static str, bool, Option<Message>, String)>,
    accent: Color,
) -> Element<'a, Message> {
    let buttons: Vec<Element<'a, Message>> = options
        .into_iter()
        .map(|(title, selected, message, id)| {
            let ink = if selected {
                FG
            } else if message.is_none() {
                DIMMED
            } else {
                MUTED
            };
            let corner = choices::corner(message.as_ref());
            button::custom(choices::option(title, ink, corner))
                .name(title)
                .id(cosmic::widget::Id::new(id))
                .class(nav_style(selected, accent))
                .selected(selected)
                .padding([6, if corner.is_some() { 5 } else { 10 }])
                .on_press_maybe(message)
                .into()
        })
        .collect();
    container(row::with_children(buttons).spacing(2))
        .padding(3)
        .class(cosmic::theme::Container::custom(|theme| {
            cosmic::iced::widget::container::Style {
                background: Some(Background::Color(surface_color(theme, BASE))),
                border: Border {
                    radius: 12.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        }))
        .into()
}

/// The dock as setup would leave it, in the Dock page's words.
fn wizard_dock_summary(bars: Bars) -> String {
    let mut parts = vec![format!("{} corners", bars.dock_shape.title())];
    if bars.floating {
        parts.push("Floating".into());
    }
    parts.push(bars.visibility.title().into());
    parts.join(" · ")
}

impl Settings {
    /// Whether applying this setup starts the Islands panel (ADR 0060).
    pub(super) fn setup_starts_islands(&self) -> bool {
        self.wizard.as_ref().is_some_and(Wizard::chose_islands)
    }

    /// What the floating groups still need, before applying and after it.
    fn wizard_host_summary(&self, applied: bool) -> &'static str {
        match self.panel_host() {
            Host::Running => {
                "The Islands panel is running. Your floating groups can appear in this session."
            }
            Host::SignIn if !self.can_switch_panel() => {
                "Sign out and back in once to see your floating panel groups."
            }
            Host::SignIn if applied => "Islands is ready. Switch to it on this page.",
            Host::Restoring => "The standard panel returns at your next sign-in.",
            Host::Switch | Host::Stopped if applied => {
                "Islands isn’t running. Start it on this page."
            }
            Host::SignIn | Host::Switch | Host::Stopped if self.setup_starts_islands() => {
                "Applying starts Islands. Your windows stay open."
            }
            Host::SignIn | Host::Switch | Host::Stopped => {
                "Islands isn’t running. You can start it after setup."
            }
            Host::Checking => "Checking whether the Islands panel is ready…",
            Host::Switching => "Switching the panel…",
            Host::Failed(_) | Host::Unavailable(_) => {
                "Check the Islands panel in Halcyon’s Updates page."
            }
        }
    }

    /// The panel as setup would leave it.
    fn wizard_panel_summary(&self, wizard: &Wizard) -> String {
        let bars = wizard.bars;
        format!(
            "{} · {} corners",
            if bars.islands {
                "Floating panel groups"
            } else {
                wizard.panel_span
            },
            bars.panel_shape.title()
        )
    }

    /// Why Islands can't be picked here, in one line; Why? names the fix.
    fn wizard_islands_unavailable(&self) -> Element<'_, Message> {
        use crate::desktop::islands::Installation;
        let installation = &self.desktop.islands.installation;
        let missing = !installation.installed() && !matches!(installation, Installation::Pending);
        let caption = if missing {
            "The Islands panel isn’t installed."
        } else {
            "Checking for the Islands panel…"
        };
        let mut line = vec![words(caption, 12., SOFT)];
        if missing {
            line.push(
                button::text("Why?")
                    .id(cosmic::widget::Id::new("wizard-islands-why"))
                    .padding([2, 0])
                    .on_press(Message::Explain(ISLANDS_WHY))
                    .into(),
            );
        }
        let mut parts = vec![
            row::with_children(line)
                .spacing(8)
                .align_y(Alignment::Center)
                .into(),
        ];
        if missing && self.explained == Some((self.page, ISLANDS_WHY)) {
            parts.push(words(crate::settings::desktop::islands::MISSING, 12., SOFT));
        }
        column::with_children(parts).spacing(4).into()
    }

    /// Keep the preview at the display aspect ratio as the sheet grows.
    /// The inspector shares its widths with the Scene layout.
    fn wizard_preview_height(&self, screen: [f32; 2]) -> f32 {
        let inner = self.wizard_inner_width();
        let left = if inner < 300. + 340. + 16. {
            inner
        } else {
            inner - (inner * 0.40).clamp(340., 420.) - 16.
        };
        (left * screen[1] / screen[0].max(1.))
            .min((self.window.height - 300.).clamp(150., 420.))
            .floor()
    }

    /// Vertical padding inside and outside the setup sheet.
    fn wizard_padding(&self) -> (u16, u16) {
        if self.window.height < 680. {
            (8, 6)
        } else {
            (16, 16)
        }
    }

    /// Window resize events include the COSMIC title bar. The sheet is also
    /// capped when maximized, so its content gets only the remaining space.
    fn wizard_inner_height(&self) -> f32 {
        let (inner, outer) = self.wizard_padding();
        let sheet = (self.window.height - 48. - 2. * f32::from(outer)).min(CARD_HEIGHT);
        sheet - 2. * f32::from(inner)
    }

    fn compact_theme_picker(&self) -> bool {
        self.wizard_inner_height() < 465.
    }

    fn wizard_card_width(&self) -> f32 {
        // Match the welcome illustration on a roomy desktop. At laptop
        // sizes retain space for the existing three- and four-column grid.
        (self.window.width - 180.).clamp(1100., 1240.)
    }

    fn wizard_inner_width(&self) -> f32 {
        (self.window.width - 48.).min(self.wizard_card_width()) - 44. - 18.
    }

    pub(super) fn wizard_view<'a>(&'a self, wizard: &'a Wizard) -> Element<'a, Message> {
        // A clean Undo needs only confirmation and a choice. Keep failures
        // and pending leave decisions in the regular card with their actions.
        let restored = wizard.step == Screen::Done
            && wizard.undone
            && wizard.error.is_none()
            && matches!(wizard.service_change, Change::Idle)
            && !wizard.leaving;
        let illustrated = wizard.step == Screen::Welcome || restored;
        let tint = if illustrated {
            Some(Color::from_rgb8(92, 114, 207))
        } else {
            wizard.look.and_then(|id| {
                let preset = self.profiles.presets().iter().find(|p| p.id == id)?;
                super::profiles::profile_palette(&preset.profile).0
            })
        };
        let view: Element<'a, Message> = container(if illustrated {
            self.wizard_illustration(wizard)
        } else {
            self.wizard_card(wizard)
        })
        .class(super::surfaces::setup_surround(tint))
        .width(Length::Fill)
        .height(Length::Fill)
        .into();
        view.map(move |message| match message {
            Message::Wizard(action) => go(wizard.rendered(action)),
            other => other,
        })
    }

    fn wizard_card<'a>(&'a self, wizard: &'a Wizard) -> Element<'a, Message> {
        let step = wizard.step;
        let busy = wizard.service_change.busy();
        let retry_service = wizard.service_change.failure().is_some();
        let ready = step == Screen::Done
            && !wizard.undone
            && wizard.error.is_none()
            && matches!(wizard.service_change, Change::Idle)
            && (!wizard.bars.islands || self.panel_host() == Host::Running)
            && (super::super::preview()
                || (self.service_known && (self.service.running || self.service.standalone))
                || !crate::drawer::Widget::ALL
                    .into_iter()
                    .any(|w| self.config.widget_visible(w)));
        let mut placement_error = None;
        let compact_review = step == Screen::Ready && self.wizard_inner_height() < 536.;
        let body = match step {
            Screen::Look => self.wizard_looks(wizard),
            Screen::Bars => self.wizard_bars(wizard),
            Screen::Widgets | Screen::Weather | Screen::Arrange | Screen::Ready => {
                // Geometry, fit warnings and the picture all use the same plan as Apply.
                let plan = wizard.widget_plan(&self.config);
                placement_error = plan.error.clone();
                if step == Screen::Ready {
                    self.wizard_ready(wizard, compact_review, plan)
                } else {
                    self.wizard_widgets(wizard, step == Screen::Arrange, plan)
                }
            }
            Screen::Done if wizard.undone => column::with_children(vec![
                self.home_scene(
                    self.wizard_preview_height(self.placement.preview_snapshot().screen)
                        .min((self.window.height - 320.).max(152.)),
                    None,
                    super::home_picture::Picks::Current,
                ),
                words("Layout preview · Sample content", 12., SOFT),
            ])
            .spacing(8)
            .align_x(Alignment::Center)
            .width(Length::Fill)
            .into(),
            Screen::Done => self.wizard_done(wizard),
            Screen::Welcome => cosmic::iced::widget::space().into(),
        };
        // COSMIC can tile a 1280 × 800 desktop into an 852 × 532 window.
        // Keep the disclosure and setup hints above the fixed footer.
        let compact_heading = compact_review
            || (step == Screen::Look && self.compact_theme_picker())
            || (step.index() == Screen::Widgets.index() && self.wizard_inner_height() < 520.);
        let title = heading(
            match step {
                Screen::Look => "Choose a theme",
                Screen::Bars => "Dock and panel",
                Screen::Widgets | Screen::Arrange | Screen::Weather => "Your widgets",
                Screen::Ready => "Review",
                Screen::Done if wizard.undone && busy => "Restoring your widgets…",
                Screen::Done if wizard.undone => "Your previous layout is back",
                Screen::Done if busy => "Starting your widgets…",
                Screen::Done if ready => "Your desktop is ready",
                Screen::Done => "Your layout is saved",
                Screen::Welcome => "Welcome",
            },
            if compact_heading { 22. } else { 26. },
        );
        let progress = container(words(
            if step == Screen::Done && wizard.undone {
                "Undo setup".to_string()
            } else if step == Screen::Done && !ready {
                "Setup saved".to_string()
            } else if step == Screen::Done {
                "Setup finished".to_string()
            } else {
                format!("Step {} of {}", step.index(), Screen::COUNT)
            },
            13.,
            LAVENDER,
        ))
        .id(cosmic::widget::Id::new("wizard-progress"));
        let expand = if self.can_inspect() {
            super::inspect::setup_button()
        } else {
            cosmic::widget::space().width(0).height(0).into()
        };
        let mut parts = if compact_heading {
            let title = if compact_review {
                row::with_children(vec![title, words("You can undo setup.", 13., SOFT)])
                    .align_y(Alignment::Center)
                    .spacing(12)
                    .into()
            } else {
                title
            };
            vec![
                row::with_children(vec![
                    container(title).width(Length::Fill).into(),
                    expand,
                    progress.into(),
                    first_impression::progress(step),
                ])
                .align_y(Alignment::Center)
                .spacing(14)
                .into(),
            ]
        } else {
            vec![
                row::with_children(vec![
                    progress.width(Length::Fill).into(),
                    expand,
                    first_impression::progress(step),
                ])
                .spacing(12)
                .align_y(Alignment::Center)
                .into(),
                title,
                words(
                    match step {
                        Screen::Look
                            if wizard.arrangement().is_some()
                                && !wizard.offers_signature_layout() =>
                        {
                            "This screen fits the colors and wallpaper. Choose your own widgets next."
                        }
                        Screen::Look if wizard.arrangement().is_some() => {
                            "Keep your layout or start with the pictured widgets, dock and panel. You can edit them next."
                        }
                        Screen::Look => {
                            "Choose colors and a wallpaper. You'll pick your widgets next."
                        }
                        Screen::Bars => {
                            "Changes to the dock and panel take effect when you finish setup."
                        }
                        Screen::Arrange => "Drag widgets or use the arrows to change their order.",
                        Screen::Widgets | Screen::Weather => {
                            "Select a widget to add or remove it. Your desktop stays as it is until you apply."
                        }
                        Screen::Ready => "You can undo this setup after applying it.",
                        Screen::Done if wizard.undone => {
                            "Your choices are saved. Edit them now or come back later."
                        }
                        Screen::Done if retry_service && self.widgets_stopped() => {
                            "Try again below or start your widgets later from Home."
                        }
                        Screen::Done if retry_service => {
                            "You can try again without changing your layout."
                        }
                        Screen::Done
                            if !ready
                                && wizard.bars.islands
                                && self.panel_host() != Host::Running =>
                        {
                            self.wizard_host_summary(true)
                        }
                        Screen::Done => "Undo setup restores your previous desktop.",
                        Screen::Welcome => "Make yourself at home.",
                    },
                    14.,
                    SOFT,
                ),
            ]
        };
        parts.extend([
            cosmic::iced::widget::space().height(6.).into(),
            self.moving_setup(
                scrollable(container(body).width(Length::Fill).padding([
                    0,
                    18,
                    if matches!(step, Screen::Ready | Screen::Bars | Screen::Done) {
                        0
                    } else {
                        12
                    },
                    0,
                ]))
                .id(cosmic::widget::Id::new("wizard-body"))
                .height(Length::Fill)
                .into(),
                step,
            ),
        ]);
        // The reason a step cannot apply stays beside its action, outside the
        // scrollable preview. Give the person a way to correct it, keeping the draft.
        // On Choose widgets, Next stays disabled until the widgets fit;
        // elsewhere the action goes back to Choose widgets.
        let crowded = step == Screen::Widgets && placement_error.is_some();
        let placement_note = placement_error.as_ref().map(|error| {
            let fix = match step {
                _ if wizard.widgets.signature => "Remove a widget or choose a larger display.",
                Screen::Widgets if wizard.widgets.grouped() => "Remove a widget to continue.",
                Screen::Widgets => "Remove a widget or turn on Combine to continue.",
                _ => "Choose fewer widgets or another display.",
            };
            format!("{error} {fix}")
        });
        if let Some(error) = wizard
            .error
            .as_deref()
            .or(placement_note.as_deref())
            .or_else(|| wizard.service_change.failure().map(|failure| failure.shown))
        {
            let mut alert: Vec<Element<'_, Message>> = Vec::new();
            if retry_service {
                alert.push(icon::from_name("dialog-warning-symbolic").size(18).into());
            }
            alert.push(
                container(words(error, if retry_service { 14. } else { 13. }, DANGER))
                    .id(cosmic::widget::Id::new("wizard-step-error"))
                    .width(Length::Fill)
                    .into(),
            );
            // The technical text stays under Details.
            let details = wizard.error_details();
            if let Some(details) = details {
                let open = self.error_details.as_deref() == Some(details);
                alert.push(
                    button::text(if open { "Hide details" } else { "Details" })
                        .id(cosmic::widget::Id::new("wizard-error-details"))
                        .class(cosmic::theme::Button::Text)
                        .padding([2, 4])
                        .on_press(Message::ToggleErrorDetails)
                        .into(),
                );
            }
            if let Change::Failed(request, _) = &wizard.service_change {
                alert.push(
                    button::standard("Try again")
                        .id(crate::settings::wizard::service::RETRY_BUTTON.into())
                        .on_press_maybe(
                            (!self.native_busy).then_some(Message::RetrySetupService(request.id)),
                        )
                        .into(),
                );
            }
            // Expanding Details must not move the button under the pointer.
            if let Some(details) =
                details.filter(|text| self.error_details.as_deref() == Some(*text))
            {
                parts.push(scrollable(words(details, 12., SOFT)).height(56.).into());
            }
            let row = row::with_children(alert).spacing(8).align_y(Alignment::Center);
            parts.push(if retry_service {
                container(row)
                    .class(super::surfaces::list())
                    .padding([7, 12])
                    .width(Length::Fill)
                    .into()
            } else {
                row.into()
            });
        }
        if wizard.leaving {
            parts.push(
                container(
                    row::with_children(vec![
                        container(words("Your desktop stays as it is either way.", 13., INK))
                            .width(Length::Fill)
                            .into(),
                        quiet("Stay", "wizard-stay", go(Step::AskLeave(false))),
                        secondary("Forget choices", "wizard-cancel", go(Step::Cancel)),
                        primary(
                            "Keep choices for later",
                            "wizard-keep",
                            Some(go(Step::KeepForLater)),
                        ),
                    ])
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .wrap(),
                )
                .width(Length::Fill)
                .into(),
            );
        }
        let (left, right): (Vec<Element<'a, Message>>, Element<'a, Message>) = match step {
            // Closing keeps the choices for later, as Set up later does.
            Screen::Done if wizard.undone => (
                vec![
                    button::standard("Change choices")
                        .id("wizard-change-choices".into())
                        .on_press_maybe((!busy).then_some(go(Step::Show(Screen::Ready))))
                        .into(),
                ],
                primary(
                    "Close setup",
                    "wizard-close",
                    (!self.native_busy).then_some(go(Step::KeepForLater)),
                ),
            ),
            Screen::Done => {
                let mut left = Vec::new();
                if wizard.has_changes() {
                    left.push(
                        button::standard("Undo setup")
                            .id("wizard-undo".into())
                            .on_press_maybe(
                                (!busy && !self.native_busy).then_some(go(Step::UndoSetup)),
                            )
                            .into(),
                    );
                }
                (
                    left,
                    primary(
                        "Done",
                        "wizard-finish",
                        (!self.native_busy).then_some(go(Step::Finish)),
                    ),
                )
            }
            Screen::Ready => (
                vec![
                    secondary("Back", "wizard-back", go(Step::Back)),
                    quiet("Set up later", "wizard-leave-ask", go(Step::AskLeave(true))),
                ],
                primary(
                    "Apply and finish",
                    "wizard-apply",
                    (!self.native_busy && placement_error.is_none()).then_some(go(Step::ApplyAll)),
                ),
            ),
            _ => (
                {
                    let mut actions = Vec::new();
                    if !wizard.bars_from_widgets()
                        && (!wizard.returning || placement_error.is_some())
                    {
                        actions.push(secondary("Back", "wizard-back", go(Step::Back)));
                    }
                    actions.push(quiet(
                        "Set up later",
                        "wizard-leave-ask",
                        go(Step::AskLeave(true)),
                    ));
                    actions
                },
                button::suggested(match step {
                    _ if placement_error.is_some() && !crowded => "Choose widgets",
                    _ if wizard.bars_from_widgets() => "Back to widgets",
                    _ if wizard.returning => "Back to review",
                    Screen::Look | Screen::Bars => "Choose widgets",
                    _ => "Review setup",
                })
                .id(cosmic::widget::Id::new("wizard-next"))
                .description(placement_note.clone().unwrap_or_default())
                .on_press_maybe((!self.native_busy && !crowded).then_some(go(
                    if placement_error.is_some() {
                        Step::Show(Screen::Widgets)
                    } else {
                        Step::Next
                    },
                )))
                .into(),
            ),
        };
        // Retain a stable slot for each footer region. Inserting a second
        // button next to the primary action must not transfer its focus or ID.
        let options = match step {
            Screen::Look => self.wizard_theme_options(wizard),
            Screen::Widgets | Screen::Arrange | Screen::Weather => container(secondary(
                "Dock and panel",
                "wizard-customize-bars",
                go(Step::Show(Screen::Bars)),
            ))
            .padding([0, 10])
            .into(),
            _ => cosmic::widget::space().width(0).into(),
        };
        parts.push(cosmic::iced::widget::space().height(6.).into());
        parts.push(
            row::with_children(vec![
                container(
                    row::with_children(left)
                        .spacing(8)
                        .align_y(Alignment::Center),
                )
                .id("wizard-back-actions")
                .width(Length::FillPortion(2))
                .into(),
                container(options).id("wizard-options").into(),
                container(right)
                    .id("wizard-primary")
                    .align_x(Alignment::End)
                    .into(),
            ])
            // In line with the content, which leaves room for its scrollbar.
            .padding([0, 18, 0, 0])
            .align_y(Alignment::Center)
            .into(),
        );
        // A shared, centered frame keeps Next in one place from the
        // first choice through Review, even on a maximized window.
        let (inner, outer) = self.wizard_padding();
        let card = container(column::with_children(parts).spacing(4))
            .id("wizard-sheet")
            .class(super::surfaces::setup_sheet())
            .padding([inner, 22])
            .width(Length::Fill)
            .max_width(self.wizard_card_width())
            .height(Length::Fill)
            .max_height(CARD_HEIGHT);
        container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding([outer, 24])
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into()
    }

    fn wizard_theme_options<'a>(&'a self, wizard: &'a Wizard) -> Element<'a, Message> {
        let options = if wizard.offers_signature_layout() {
            let matching = wizard.uses_cover_bars() && wizard.widgets.signature;
            let keeping = !wizard.uses_cover_bars() && !wizard.widgets.signature;
            picker(
                vec![
                    (
                        "Keep my layout",
                        keeping,
                        Some(go(Step::MatchTheme(false))),
                        "wizard-layout-keep".into(),
                    ),
                    (
                        "Use full theme",
                        matching,
                        Some(go(Step::MatchTheme(true))),
                        "wizard-layout-match".into(),
                    ),
                ],
                self.settings_accent(),
            )
        } else {
            let selection = self
                .profiles
                .presets()
                .iter()
                .find(|p| Some(p.id) == wizard.look)
                .map_or("My current desktop", |p| p.profile.name.as_str());
            words(format!("Selected · {selection}"), 13., SOFT)
        };
        container(options)
            .padding([0, 14])
            .id("wizard-selected-look")
            .into()
    }

    fn wizard_current_thumbnail<'a>(&'a self, height: f32) -> Element<'a, Message> {
        match self.home_preview() {
            Some(handle) => super::gallery::cover(handle.clone(), Length::Fill, height, 7.),
            None => fill_box(
                container(icon::from_name("video-display-symbolic").size(32).icon())
                    .width(Length::Fill)
                    .height(height)
                    .center_x(Length::Fill)
                    .center_y(height)
                    .into(),
                TILE,
                EDGE,
                8.,
            )
            .width(Length::Fill)
            .into(),
        }
    }

    fn wizard_looks<'a>(&'a self, wizard: &'a Wizard) -> Element<'a, Message> {
        use crate::desktop::profiles::STARTER_THEMES;
        let presets = self.profiles.presets();
        let width = self.wizard_inner_width();
        let gap = if self.window.height < 620. { 6. } else { 10. };
        // My desktop and all fourteen complete themes share one grid. Reserve
        // the heading and footer first, including on a short laptop screen.
        let columns = if width < 630. { 4 } else { 5 };
        let rows = (STARTER_THEMES.len() + 1).div_ceil(columns) as f32;
        let tile_width = (width + gap) / columns as f32 - gap;
        let (chrome, caption, padding) = if self.compact_theme_picker() {
            (90., 27., 3)
        } else {
            (142., 35., 4)
        };
        let row_height = (self.wizard_inner_height() - chrome + gap) / rows - gap;
        let cover_height = ((tile_width - 2. * f32::from(padding)) * 9. / 16.)
            .min(row_height - caption)
            .clamp(41., 130.);
        let setup_columns = ((width + gap) / 170.).floor().clamp(1., 4.) as usize;
        let setup_height = ((width + gap) / setup_columns as f32 - gap - 8.) * 9. / 16.;

        let tile = |preset: Option<&'a Preset>, full: bool| -> Element<'a, Message> {
            let height = if full { cover_height } else { setup_height };
            let selected = wizard.look == preset.map(|p| p.id);
            let (id, name, description, picture, action) = match preset {
                Some(p) => (
                    p.id,
                    p.profile.name.as_str(),
                    if self.profiles.picture_missing(p.id) {
                        super::profiles::PICTURE_MISSING
                    } else {
                        first_impression::caption(p.id)
                    },
                    self.preset_thumbnail(p, height),
                    Step::Look(p.id),
                ),
                None => (
                    "current",
                    "My desktop",
                    "Keep my colors, wallpaper and layout",
                    self.wizard_current_thumbnail(height),
                    Step::KeepCurrent,
                ),
            };
            let title = text::body(name.to_string())
                .size(if tile_width < 160. { 13 } else { 14 })
                .font(cosmic::font::semibold());
            let mut caption = column::with_capacity(2).push(
                row::with_children(vec![
                    container(title).width(Length::Fill).into(),
                    choices::picked(selected),
                ])
                .align_y(Alignment::Center)
                .spacing(3),
            );
            if !full || description == super::profiles::PICTURE_MISSING {
                caption = caption.push(words(description, 12., SOFT));
            }
            let body = column::with_children(vec![
                picture,
                container(caption.spacing(2))
                    .padding(if padding == 3 {
                        [1, 4, 0, 4]
                    } else {
                        [4, 5, 2, 5]
                    })
                    .into(),
            ]);
            button::custom(body)
                .name(name.to_owned())
                .description(description)
                .id(cosmic::widget::Id::new(format!("wizard-look-{id}")))
                .class(super::profiles::tile_style(
                    selected,
                    self.settings_accent(),
                ))
                .selected(selected)
                .padding(padding)
                .width(Length::Fill)
                .on_press(go(action))
                .into()
        };
        let themes = STARTER_THEMES
            .iter()
            .filter_map(|id| presets.iter().find(|p| p.id == *id))
            .map(|p| tile(Some(p), true));
        let gallery = row::with_children(std::iter::once(tile(None, true)).chain(themes))
            .spacing(gap)
            .grid(columns);

        // Keep older setups available alongside, without mixing their
        // automatic widget choices into the opt-in theme layouts.
        const FIRST: [&str; 3] = ["halcyon", "calm", "evening"];
        let older = FIRST
            .iter()
            .filter_map(|id| presets.iter().find(|p| p.id == *id))
            .chain(presets.iter().filter(|p| {
                !FIRST.contains(&p.id)
                    && !STARTER_THEMES.contains(&p.id)
                    && p.id != crate::desktop::profiles::CLEAN
                    && !p.profile.appearance_only
            }))
            .map(|p| tile(Some(p), false));
        let setups = row::with_children(older).spacing(gap).grid(setup_columns);
        column::with_children(vec![
            gallery.into(),
            row::with_children(vec![
                text::heading("More setups").size(16).into(),
                words("These include a widget layout.", 13., SOFT),
            ])
            .align_y(Alignment::Center)
            .spacing(12)
            .into(),
            setups.into(),
        ])
        .spacing(14)
        .into()
    }

    /// Keep the bars, or change them with the same rows as Settings, beside
    /// a preview of the chosen look with the panel and dock drawn on it.
    fn wizard_bars<'a>(&'a self, wizard: &'a Wizard) -> Element<'a, Message> {
        let bars = wizard.bars;
        let keep = wizard.keep_bars && !wizard.has_bar_choices();
        let starter = wizard
            .look
            .is_some_and(|id| crate::desktop::profiles::STARTER_THEMES.contains(&id));
        let preset = wizard
            .look
            .and_then(|id| self.profiles.presets().iter().find(|p| p.id == id))
            .filter(|p| p.profile.panel.is_some() || p.profile.dock.is_some());
        let source = preset.map(|p| p.profile.name.as_str());
        let accent = self.settings_accent();
        let config = self.wizard_preview_config(wizard);
        let custom = if wizard.offers_cover_bars() {
            "Match theme bars"
        } else if starter {
            "Match theme colors"
        } else if source.is_some() {
            "Use look and edit"
        } else {
            "Customize"
        };
        let mut controls = vec![self.wizard_bar_choices(wizard, preset, &config, keep, custom)];
        if keep {
            controls.push(group(
                None,
                vec![
                    detail("Panel", self.wizard_panel_summary(wizard)),
                    detail("Dock", wizard_dock_summary(bars)),
                ],
            ));
            controls.push(words(
                match source {
                    Some(name) if starter => format!(
                        "Match the colors and transparency of {name} without changing the layout."
                    ),
                    Some(name) => format!("Start with the dock and panel from {name}."),
                    None => "You can change both later in Desktop.".to_owned(),
                },
                12.,
                SOFT,
            ));
        } else {
            let shapes = |current: Shape, part: &'static str, message: fn(Shape) -> Step| {
                let options = picker(
                    Shape::ALL
                        .into_iter()
                        .map(|candidate| {
                            (
                                candidate.title(),
                                current == candidate,
                                Some(go(message(candidate))),
                                format!("wizard-{part}-{}", candidate.title().to_lowercase()),
                            )
                        })
                        .collect(),
                    accent,
                );
                row::with_children(vec![
                    container(detail("Corners", "")).width(Length::Fill).into(),
                    focus::control(Some("Corners".into()), None, options),
                ])
                .align_y(Alignment::Center)
                .spacing(6)
                .into()
            };
            let islands_ready = wizard.islands_available;
            // The same names as the Panel and Dock pages: Shape, Floating
            // and Visibility, each with that page's choices.
            controls.push(group(
                Some("Panel"),
                vec![
                    group_row(
                        "Shape",
                        if islands_ready && self.panel_host() != Host::Running {
                            "Floating groups need the Islands panel"
                        } else {
                            ""
                        },
                        picker(
                            vec![
                                (
                                    wizard.panel_span,
                                    !bars.islands,
                                    Some(go(Step::Islands(false))),
                                    "wizard-panel-bar".into(),
                                ),
                                (
                                    "Floating panel groups",
                                    bars.islands,
                                    islands_ready.then_some(go(Step::Islands(true))),
                                    "wizard-panel-islands".into(),
                                ),
                            ],
                            accent,
                        ),
                    ),
                    shapes(bars.panel_shape, "panel", Step::PanelShape),
                ],
            ));
            if !islands_ready {
                controls.push(self.wizard_islands_unavailable());
            }
            controls.push(group(
                Some("Dock"),
                vec![
                    shapes(bars.dock_shape, "dock", Step::DockShape),
                    group_row(
                        "Floating",
                        "",
                        picker(
                            vec![
                                (
                                    "On",
                                    bars.floating,
                                    Some(go(Step::Floating(true))),
                                    "wizard-dock-floating".into(),
                                ),
                                (
                                    "Off",
                                    !bars.floating,
                                    Some(go(Step::Floating(false))),
                                    "wizard-dock-attached".into(),
                                ),
                            ],
                            accent,
                        ),
                    ),
                    picker(
                        AutoHide::ALL
                            .into_iter()
                            .map(|mode| {
                                let id = match mode {
                                    AutoHide::Never => "wizard-dock-shown",
                                    AutoHide::OnOverlap => "wizard-dock-hides",
                                    AutoHide::Always => "wizard-dock-auto",
                                };
                                (
                                    mode.title(),
                                    bars.visibility == mode,
                                    Some(go(Step::Visibility(mode))),
                                    id.into(),
                                )
                            })
                            .collect(),
                        accent,
                    ),
                ],
            ));
            if bars.islands {
                controls.push(words(self.wizard_host_summary(false), 12., SOFT));
            }
        }
        super::adaptive::columns(
            column::with_children(vec![
                super::inspect::expandable(self.wizard_bars_preview(wizard, &config)),
                words(
                    match (keep, source) {
                        (true, _) => "Current layout".to_owned(),
                        (false, Some(name)) => format!("{name} · {CAPTION}"),
                        _ => CAPTION.to_owned(),
                    },
                    12.,
                    SOFT,
                ),
            ])
            .spacing(8)
            .align_x(Alignment::Center)
            .into(),
            column::with_children(controls)
                .spacing(if self.window.height <= 660. { 6 } else { 12 })
                .into(),
            [300., 340.],
            true,
        )
    }

    /// The dock and panel as the wizard's choices would leave them: the
    /// desktop's own bars, the chosen look's bar style on top, then this
    /// step's choices. Kept bars stay exactly as they are.
    pub(in crate::settings) fn wizard_bar_drafts(&self, wizard: &Wizard) -> Vec<PanelDraft> {
        let preset = wizard
            .look
            .and_then(|id| self.profiles.presets().iter().find(|p| p.id == id));
        PanelKind::ALL
            .into_iter()
            .filter_map(|kind| {
                let draft = self.desktop.draft(kind)?.clone();
                let mut bar = wizard.preview_bar(draft, preset);
                if !wizard.keep_bars
                    && let Some(preset) = preset
                {
                    // Resolve the actual variant for this picture only. Persisting
                    // RGB instead would break COSMIC's choice of applet ink.
                    super::profiles::preview_bar_color(&mut bar, &preset.profile);
                }
                Some(bar)
            })
            .collect()
    }

    /// Apply stages the fitted style and leaves widget selection and
    /// placement to the wizard. Keep the same split in its pictures.
    fn wizard_preview_config(&self, wizard: &Wizard) -> Config {
        let Some(mut preset) = wizard
            .look
            .and_then(|id| self.profiles.presets().iter().find(|p| p.id == id).cloned())
        else {
            return self.config.clone();
        };
        preset.profile.widget_layout = None;
        if crate::desktop::profiles::STARTER_THEMES.contains(&preset.id) {
            crate::desktop::profiles::fit_starter_glass(&mut preset, &self.config);
        }
        if let Some(layout) = wizard.clock_layout() {
            layout.align_clock(&mut preset.profile, true);
        }
        let mut config = super::profiles::preset_config(&self.config, &preset);
        if self.profiles.picture_missing(preset.id) {
            config.appearance.wallpaper_light = self.config.appearance.wallpaper_light;
        }
        config
    }

    /// The wallpaper setup shows: the chosen look's, else the desktop's.
    pub(in crate::settings) fn wizard_wallpaper(&self, wizard: &Wizard) -> Option<Handle> {
        wizard
            .look
            .filter(|id| !self.profiles.picture_missing(id))
            .and_then(|id| {
                self.inspected_wallpaper()
                    .cloned()
                    .or_else(|| super::profiles::look_image(id))
                    .or_else(|| {
                        let preset = self.profiles.presets().iter().find(|p| p.id == id)?;
                        super::profiles::bundled_name(&preset.profile)
                            .and_then(super::profiles::bundled_handle)
                    })
            })
            .or_else(|| self.home_preview().cloned())
            .or_else(|| backdrop(false))
    }

    fn wizard_bar_style(&self, wizard: &Wizard, config: &Config) -> super::desktop::paint::Bars {
        let installed = wizard.islands_available;
        if wizard.keep_bars || wizard.look.is_none() {
            super::desktop::paint::Bars::current(&self.config, installed, self.desktop.bar_colors)
        } else {
            super::desktop::paint::Bars::new(config, installed)
        }
    }

    fn wizard_bar_choices<'a>(
        &'a self,
        wizard: &Wizard,
        preset: Option<&Preset>,
        config: &Config,
        keep: bool,
        custom: &'static str,
    ) -> Element<'a, Message> {
        use super::desktop::{miniature, paint};
        let installed = wizard.islands_available;
        let inline = self.window.height < 740.;
        let height = if inline { 26. } else { 54. };
        let wallpaper = self.wizard_wallpaper(wizard);
        // The wallpaper is always the same on this step. Only the bars change.
        let choice = |title, id, current: bool| {
            let picture = if !current && preset.is_none() {
                container(
                    icon::from_name("preferences-system-symbolic")
                        .size(22)
                        .icon(),
                )
                .center_x(Length::Fill)
                .center_y(height)
                .into()
            } else {
                let paint = if current {
                    paint::Bars::current(&self.config, installed, self.desktop.bar_colors)
                } else {
                    paint::Bars::new(config, installed)
                };
                let bars = PanelKind::ALL.into_iter().filter_map(|kind| {
                    let draft = self.desktop.draft(kind)?;
                    if current {
                        return Some(miniature::Bar::from_draft(draft, paint));
                    }
                    let mut bar = if keep {
                        wizard.look_bar(draft.clone(), preset)
                    } else {
                        wizard.preview_bar(draft.clone(), preset)
                    };
                    if let Some(preset) = preset {
                        super::profiles::preview_bar_color(&mut bar, &preset.profile);
                    }
                    Some(miniature::Bar::from_draft(&bar, paint))
                });
                miniature::scene(wallpaper.clone(), height, bars)
            };
            let width = if inline {
                Length::Fixed(40.)
            } else {
                Length::Fill
            };
            choices::illustrated(
                title,
                id,
                keep == current,
                Some(go(Step::KeepBars(current))),
                container(picture).width(width).into(),
                if inline && current {
                    Length::FillPortion(3)
                } else if inline {
                    Length::FillPortion(4)
                } else {
                    Length::Fill
                },
                inline,
            )
        };
        row::with_children(vec![
            choice("Keep mine", "wizard-bars-keep", true),
            choice(custom, "wizard-bars-custom", false),
        ])
        .spacing(6)
        .into()
    }

    /// The dock and panel close up on the chosen look's wallpaper, as they
    /// will look, each named so the picture reads at a glance.
    fn wizard_bars_preview<'a>(
        &'a self,
        wizard: &'a Wizard,
        config: &Config,
    ) -> Element<'a, Message> {
        let style = self.wizard_bar_style(wizard, config);
        let picture = self.bars_sample(
            self.wizard_bar_drafts(wizard),
            style,
            self.wizard_wallpaper(wizard),
            self.wizard_preview_height(wizard.preview_snapshot().screen),
        );
        container(fill_box(picture, Color::TRANSPARENT, EDGE, 12.).clip(true))
            .id(cosmic::widget::Id::new("wizard-bars-preview"))
            .width(Length::Fill)
            .into()
    }

    /// What the city search found, under the Weather city row.
    fn wizard_city_results(&self) -> Option<Element<'_, Message>> {
        let state = &self.city_search;
        let mut parts = Vec::new();
        if state.searching || state.deadline.is_some() {
            parts.push(words("Searching cities…", 13., SOFT));
        } else if let Some(error) = &state.error {
            parts.push(words(error.clone(), 13., DANGER));
        } else if !self.cities.is_empty() {
            for (index, city) in self.cities.iter().enumerate() {
                let selected = self
                    .wizard
                    .as_ref()
                    .and_then(|wizard| wizard.city.as_ref())
                    .or(self.config.location.as_ref())
                    .is_some_and(|location| {
                        location.latitude == city.latitude && location.longitude == city.longitude
                    });
                parts.push(
                    button::custom(
                        row::with_children(vec![
                            column::with_children(vec![
                                words(city.name.clone(), 14., INK),
                                words(city.region(), 12., SOFT),
                            ])
                            .width(Length::Fill)
                            .into(),
                            words(if selected { "✓" } else { "Choose" }, 13., LAVENDER),
                        ])
                        .align_y(Alignment::Center),
                    )
                    .name(format!("{}, {}", city.name, city.region()))
                    .id(cosmic::widget::Id::new(format!("wizard-city-{index}")))
                    .class(button_style(
                        TILE,
                        Color::from_rgba(1., 1., 1., 0.09),
                        if selected { LAVENDER } else { EDGE },
                        10.,
                    ))
                    .padding([8, 12])
                    .width(Length::Fill)
                    .on_press(Message::ChooseCity(index))
                    .into(),
                );
            }
        } else if state.searched {
            parts.push(words("No cities found. Try a nearby town.", 13., SOFT));
        }
        (!parts.is_empty()).then(|| column::with_children(parts).spacing(8).into())
    }

    /// Choose and Order are two views of one step. Neither adds a step.
    fn wizard_widget_tabs<'a>(&self, step: Screen) -> Element<'a, Message> {
        segmented(
            vec![
                (
                    "Choose".into(),
                    step != Screen::Arrange,
                    Some(go(Step::Show(Screen::Widgets))),
                ),
                (
                    "Order".into(),
                    step == Screen::Arrange,
                    Some(go(Step::Show(Screen::Arrange))),
                ),
            ],
            self.settings_accent(),
        )
    }

    /// The ending names what happened, offers one Undo and what can come next.
    fn wizard_done<'a>(&'a self, wizard: &'a Wizard) -> Element<'a, Message> {
        let mut parts: Vec<Element<'a, Message>> = Vec::new();
        let applied = wizard.applied.as_ref();
        let lines: Vec<Element<'a, Message>> = if applied.is_some_and(|applied| applied.changed) {
            applied
                .map(|a| a.lines.as_slice())
                .unwrap_or_default()
                .iter()
                .map(|line| {
                    row::with_children(vec![
                        icon::from_name("object-select-symbolic").size(16).into(),
                        words(line.clone(), 14., INK),
                    ])
                    .spacing(10)
                    .align_y(Alignment::Center)
                    .into()
                })
                .collect()
        } else {
            vec![words("Your desktop stays as it was.", 14., INK)]
        };
        let changes = group(Some("What changed"), lines);
        if applied.is_some() && wizard.bars.islands && !wizard.undone {
            // A panel that still needs a step comes before what is done.
            let card = self.islands_activation_card();
            parts.extend(if self.panel_host() == Host::Running {
                [changes, card]
            } else {
                [card, changes]
            });
        } else {
            parts.push(changes);
        }
        let plan = wizard.widget_plan(&self.config);
        let height = self
            .wizard_preview_height(plan.snapshot.screen)
            .min((self.window.height - 366.).max(152.));
        let mut preview = vec![
            self.wizard_planned_preview(wizard, plan, height),
            words("Layout preview · Sample content", 12., SOFT),
        ];
        if applied.is_some_and(|applied| applied.changed) {
            // Keep the way back in view even after a long list of changes.
            preview.push(group(
                None,
                vec![group_row(
                    "Changed your mind later?",
                    "Use Changes to undo setup or restore your desktop from before Halcyon.",
                    button::standard("Show Changes")
                        .id("wizard-done-changes".into())
                        .on_press_maybe(
                            (!self.native_busy).then_some(Message::FinishSetupTo(Page::Changes)),
                        )
                        .into(),
                )],
            ));
        }
        let mut pending: Vec<Element<'a, Message>> = crate::settings::wizard::follow_up::Task::ALL
            .into_iter()
            .filter(|task| {
                applied.is_some()
                    && !wizard.undone
                    && task.needed(&self.config, self.calendar.connection.connected())
            })
            .map(|task| {
                group_row(
                    task.title(),
                    task.description(),
                    button::standard(task.action())
                        .id(format!("wizard-done-{}", task.widget().key()).into())
                        .on_press_maybe(
                            (!self.native_busy).then_some(Message::FinishSetupTo(task.page())),
                        )
                        .into(),
                )
            })
            .collect();
        // The wizard applies one default layout. Additional workspace
        // layouts are opt-in, after the setup transaction has finished.
        if applied.is_some()
            && !wizard.undone
            && !wizard.widgets.active().is_empty()
            && !self.config.workspace_identities.enabled
        {
            pending.push(group_row(
                "Workspace identities",
                "Give Work and Personal their own layouts or hide widgets while gaming.",
                button::standard("Workspaces")
                    .id("wizard-done-workspaces".into())
                    .on_press_maybe(
                        (!self.native_busy)
                            .then_some(Message::FinishSetupTo(Page::DesktopWorkspaces)),
                    )
                    .into(),
            ));
        }
        if !pending.is_empty() {
            parts.push(group(Some("Later, if you like"), pending));
        }
        super::adaptive::columns(
            column::with_children(preview)
                .spacing(8)
                .align_x(Alignment::Center)
                .into(),
            container(column::with_children(parts).spacing(8))
                .id(cosmic::widget::Id::new("wizard-done"))
                .width(Length::Fill)
                .into(),
            [300., 340.],
            true,
        )
    }

    fn wizard_ready<'a>(
        &'a self,
        wizard: &'a Wizard,
        compact: bool,
        plan: Plan,
    ) -> Element<'a, Message> {
        let bars = wizard.bars;
        let look = wizard
            .look
            .and_then(|id| {
                self.profiles
                    .presets()
                    .iter()
                    .find(|preset| preset.id == id)
                    .map(|preset| match crate::desktop::profiles::colors_line(id) {
                        Some(colors) => format!("{}\n{colors}", preset.profile.name),
                        None => preset.profile.name.clone(),
                    })
            })
            .unwrap_or_else(|| "My current desktop".into());
        let panel = format!(
            "Panel · {}\nDock · {}",
            self.wizard_panel_summary(wizard),
            wizard_dock_summary(bars)
        );
        let city = wizard
            .city
            .as_ref()
            .or(self.config.location.as_ref())
            .map_or_else(|| "Not set".to_string(), |location| location.name.clone());
        let summary = |name: &'static str, value: String, target: Screen| -> Element<'a, Message> {
            group_row(
                name,
                value,
                button::custom(
                    container(text::body("Change").size(14.))
                        .padding([0, cosmic::theme::spacing().space_s])
                        .center_y(cosmic::theme::spacing().space_l),
                )
                .name(format!("Change {name}"))
                .id(format!("wizard-review-{}", target.key()).into())
                .class(cosmic::theme::Button::Standard)
                .padding(0)
                .on_press(go(Step::Show(target)))
                .into(),
            )
        };
        let mut choices = vec![
            summary(wizard.look_label(), look, Screen::Look),
            summary(
                "Widgets",
                if wizard.widgets.active().is_empty() {
                    "None".into()
                } else {
                    wizard.widgets.names(wizard.widgets.active()).join(", ")
                },
                Screen::Widgets,
            ),
        ];
        if wizard.widgets.selected(Widget::Weather) {
            choices.push(summary(
                "Weather city",
                if wizard.city.is_none() && self.config.location.is_none() {
                    "No city selected · Sample forecast".into()
                } else {
                    city
                },
                Screen::Weather,
            ));
        }
        choices.push(summary(
            "Dock and panel",
            if wizard.keep_bars && !wizard.has_bar_choices() {
                "Keep as they are".into()
            } else {
                panel
            },
            Screen::Bars,
        ));
        if crate::settings::wizard::new_edge_menu(&self.config) {
            choices.push(group_row(
                "Show edge menu handle",
                "Open shortcuts from the right edge",
                container(
                    toggler(wizard.show_edge_handle)
                        .name("Show edge menu handle")
                        .on_toggle(|on| go(Step::ShowEdgeHandle(on))),
                )
                .id(cosmic::widget::Id::new("wizard-edge-handle"))
                .into(),
            ));
        }
        let mut parts = vec![group(Some("Your choices"), choices)];
        if wizard.chose_islands() && self.panel_host() != Host::Running {
            parts.push(
                container(words(self.wizard_host_summary(false), 12., SOFT))
                    .id("wizard-review-host")
                    .into(),
            );
        }
        if wizard.widgets.selected(Widget::Music)
            && let Some(hint) = self.music_preview_hint()
        {
            parts.push(
                container(words(hint, 12., SOFT))
                    .id("wizard-review-music")
                    .into(),
            );
        }
        let mut running = Vec::new();
        if !wizard.widgets.active().is_empty() {
            running.push(group_row(
                "Start Halcyon at sign-in",
                "",
                container(
                    toggler(wizard.startup)
                        .name("Start Halcyon at sign-in")
                        .on_toggle(|on| go(Step::Startup(on))),
                )
                .id(cosmic::widget::Id::new("wizard-startup"))
                .into(),
            ));
        }
        running.push(self.usage_control());
        // The privacy switch used to sit below the fixed Apply button
        // on a small laptop. Give it a permanent home beneath the preview.
        let privacy = group(Some("Sign-in and privacy"), running);
        let pending = crate::settings::wizard::follow_up::Task::ALL
            .into_iter()
            // The editable city row already explains missing weather.
            .filter(|task| {
                *task != crate::settings::wizard::follow_up::Task::Weather
                    && task.needed(&plan.config, self.calendar.connection.connected())
            })
            .map(|task| task.title())
            .collect::<Vec<_>>();
        if !pending.is_empty() {
            parts.push(
                container(words(
                    format!("Optional in Widgets · {}", pending.join(" · ")),
                    12.,
                    SOFT,
                ))
                .id(cosmic::widget::Id::new("wizard-followups"))
                .into(),
            );
        }
        // Keep both switches in place while the explanation replaces the
        // miniature. The header can still open the full desktop preview.
        let chrome = if compact { 90. } else { 142. };
        let height = self
            .wizard_preview_height(plan.snapshot.screen)
            .min(self.wizard_inner_height() - chrome - 144.)
            .max(174.);
        let preview = if self.usage_details_open() {
            // Let long lines grow naturally, including under text scaling.
            container(
                row::with_children(vec![
                    cosmic::widget::space().height(height).into(),
                    self.usage_details(),
                ])
                .align_y(Alignment::Center),
            )
            .padding([0, 12])
            .class(super::surfaces::list())
            .width(Length::Fill)
            .into()
        } else {
            self.wizard_planned_preview(wizard, plan, height)
        };
        super::adaptive::columns(
            column::with_children(vec![preview, privacy])
                .spacing(8)
                .align_x(Alignment::Center)
                .width(Length::Fill)
                .into(),
            column::with_children(parts).spacing(8).into(),
            [300., 340.],
            true,
        )
    }
}
