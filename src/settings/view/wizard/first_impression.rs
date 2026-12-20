//! The same local artwork and four-step progress at every window size.
use super::*;
use cosmic::iced::{ContentFit, Gradient, Radians, gradient};

pub(super) fn progress(step: Screen) -> Element<'static, Message> {
    let index = step.index().min(4);
    let bars = (0..4).map(|i| {
        container(cosmic::widget::space())
            .width(32.)
            .height(4.)
            .class(cosmic::theme::Container::custom(move |theme| {
                let color = if i < index {
                    theme.cosmic().accent.base.into()
                } else {
                    theme.current_container().component.divider.into()
                };
                cosmic::iced::widget::container::Style {
                    background: Some(Background::Color(color)),
                    border: Border {
                        radius: 2.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            }))
            .into()
    });
    row::with_children(bars).spacing(5).into()
}

/// Short descriptions keep the choice readable in a four-column gallery.
pub(super) fn caption(id: &str) -> &'static str {
    match id {
        "halcyon" => "Weather, stats, music",
        "calm" => "Time, weather, notes",
        "evening" => "Clock and music",
        "focus" => "Clock and focus timer",
        "paper" => "Notes on a light desktop",
        "rose" => "Notes and system monitor",
        "tidal" => "Weather and music",
        "paper-studio" => "Analog clock and notes",
        "carbon" => "Clock and system monitor",
        "rain" => "Rain on glass and music",
        "snow" => "Snowfall and weather",
        "fog" => "Mist, weather and notes",
        other => crate::desktop::profiles::occasion(other),
    }
}

fn ink<'a>(s: &'static str, size: f32, color: Color) -> Element<'a, Message> {
    text::body(s)
        .size(size)
        .line_height(1.35)
        .class(cosmic::theme::Text::Color(color))
        .into()
}

/// The welcome artwork is fixed even if the desktop uses light mode. Keep the
/// primary action legible on midnight and leave high-contrast colors to COSMIC.
fn welcome_action() -> cosmic::theme::Button {
    let style = |fill, focused| cosmic::widget::button::Style {
        background: Some(Background::Color(fill)),
        text_color: Some(Color::from_rgb8(27, 13, 50)),
        border_radius: 20.into(),
        outline_color: Color::WHITE,
        outline_width: if focused { 2. } else { 0. },
        ..Default::default()
    };
    cosmic::theme::Button::Custom {
        active: Box::new(move |focus, _| style(Color::from_rgb8(211, 173, 255), focus)),
        hovered: Box::new(move |focus, _| style(Color::from_rgb8(229, 205, 255), focus)),
        pressed: Box::new(move |focus, _| style(Color::from_rgb8(190, 149, 247), focus)),
        disabled: Box::new(move |_| style(Color::from_rgb8(151, 141, 174), false)),
    }
}

impl Settings {
    pub(super) fn wizard_illustration<'a>(&'a self, wizard: &'a Wizard) -> Element<'a, Message> {
        let restored = wizard.step == Screen::Done;
        let resumed = wizard.has_changes();
        let (primary_text, primary_id, primary_action) = if restored {
            ("Close setup", "wizard-close", Step::KeepForLater)
        } else {
            (
                if resumed { "Continue" } else { "Browse themes" },
                "wizard-start",
                Step::Start,
            )
        };
        let (other_text, other_id, other_action) = if restored {
            (
                "Change choices",
                "wizard-change-choices",
                Step::Show(Screen::Ready),
            )
        } else if resumed {
            ("Forget choices", "wizard-cancel", Step::Cancel)
        } else {
            ("Set up later", "wizard-leave", Step::Leave)
        };
        let compact = self.window.width < 980. || self.window.height < 690.;
        let inset = if compact { 28 } else { 48 };
        let edge = if compact { 18 } else { 36 };
        let width = (self.window.width - 2. * edge as f32).clamp(460., 1240.);
        // Let the native titlebar and the window insets breathe, even at 820×600.
        // A new desktop gets an actual theme cover, including the panel,
        // widgets and dock. Keep the whole image inside the frame.
        let show_theme = !restored && !resumed;
        let aspect = if show_theme { 16. / 9. } else { 2. };
        let height = (width / aspect)
            .min(self.window.height - 100.)
            .clamp(315., 698.);
        let width = width.min(height * aspect);
        let navy = Color::from_rgb8(4, 3, 25);
        let picture = if show_theme {
            super::super::profiles::starter_cover("halcyon-wing")
        } else {
            backdrop(true)
        };
        let art: Element<_> = match picture {
            Some(handle) => cosmic::widget::image(handle)
                .content_fit(ContentFit::Cover)
                .width(Length::Fill)
                .height(height)
                .border_radius(22.)
                .into(),
            None => cosmic::widget::space().into(),
        };
        let background = container(art)
            .width(Length::Fill)
            .height(height)
            .clip(true);
        let mut primary = button::suggested(primary_text);
        if !cosmic::theme::active().theme_type.is_high_contrast() {
            primary = primary.class(welcome_action());
        }
        let mut choices = vec![
            primary
                .id(cosmic::widget::Id::new(primary_id))
                .padding([7, if compact { 14 } else { 18 }])
                .on_press_maybe((!self.native_busy).then_some(go(primary_action)))
                .into(),
        ];
        if show_theme {
            choices.push(
                button::custom(ink("Keep my desktop", 14., Color::WHITE))
                    .name("Keep my desktop")
                    .id("wizard-keep-desktop".into())
                    .class(cosmic::theme::Button::Text)
                    .padding([9, 8])
                    .on_press_maybe((!self.native_busy).then_some(go(Step::KeepDesktop)))
                    .into(),
            );
        }
        let other = button::custom(ink(other_text, 14., Color::WHITE))
            .name(other_text)
            .id(cosmic::widget::Id::new(other_id))
            .class(cosmic::theme::Button::Text)
            .padding([7, 8])
            .on_press(go(other_action));
        let actions = column::with_children(vec![
            row::with_children(choices)
                .spacing(6)
                .align_y(Alignment::Center)
                .wrap()
                .into(),
            other.into(),
        ])
        .spacing(2);
        let lead = if restored {
            "Edit your choices now or come back later."
        } else if resumed {
            "Pick up where you left off."
        } else {
            "Try a new look or keep your desktop and choose a few widgets."
        };
        let (title, size) = if restored {
            (
                "Your desktop is back as it was",
                if compact { 30 } else { 40 },
            )
        } else {
            ("Halcyon", if compact { 52 } else { 68 })
        };
        let note = if restored {
            let name = self
                .profiles
                .presets()
                .iter()
                .find(|p| Some(p.id) == wizard.look)
                .map_or("My current desktop", |p| p.profile.name.as_str());
            format!("Saved choice · {name}")
        } else {
            "Preview before applying.".to_owned()
        };
        let mark: Option<Element<'_, Message>> = (!restored && height >= 406.).then(|| {
            container(super::super::surfaces::brand_mark(if compact {
                48.
            } else {
                64.
            }))
            .padding([0, 0, if compact { 10 } else { 14 }, 0])
            .into()
        });
        let copy = column::with_capacity(8)
            .push_maybe(mark)
            .extend(vec![
                ink(
                    if restored {
                        "Setup undone"
                    } else if resumed {
                        "Welcome back to"
                    } else {
                        "Welcome to"
                    },
                    if compact { 19. } else { 24. },
                    Color::from_rgb8(211, 173, 255),
                ),
                text::title1(title)
                    .font(cosmic::font::bold())
                    .size(size)
                    .line_height(if restored { 1.15 } else { 1.05 })
                    .class(cosmic::theme::Text::Color(Color::WHITE))
                    .into(),
                cosmic::widget::space().height(16.).into(),
                ink(
                    lead,
                    if compact { 16. } else { 18. },
                    Color::from_rgb8(237, 231, 255),
                ),
                cosmic::widget::space()
                    .height(if compact { 14. } else { 28. })
                    .into(),
                actions.into(),
                cosmic::widget::space()
                    .height(if compact { 3. } else { 10. })
                    .into(),
                text::body(note)
                    .size(13.)
                    .line_height(1.35)
                    .class(cosmic::theme::Text::Color(Color::from_rgb8(195, 188, 222)))
                    .into(),
            ])
            .width((width * 0.45 - inset as f32).clamp(302., 390.));
        let front = container(copy)
            .width(Length::Fill)
            .padding([0, inset])
            .center_y(height)
            .class(cosmic::theme::Container::custom(move |theme| {
                let stop = if theme.theme_type.is_high_contrast() {
                    0.48
                } else {
                    0.36
                };
                let veil = gradient::Linear::new(Radians(std::f32::consts::FRAC_PI_2))
                    .add_stop(0., navy)
                    .add_stop(stop - 0.10, Color { a: 0.93, ..navy })
                    .add_stop(stop + 0.025, Color { a: 0.60, ..navy })
                    .add_stop(0.63, Color { a: 0., ..navy });
                cosmic::iced::widget::container::Style {
                    background: Some(Background::Gradient(Gradient::Linear(veil))),
                    border: Border {
                        radius: 22.into(),
                        width: 1.,
                        color: Color::from_rgba(0.75, 0.85, 1., 0.18),
                    },
                    ..Default::default()
                }
            }));
        let card = super::super::layered::illustrated(background.into(), front.into(), height);
        container(
            container(card)
                .id(if restored {
                    "wizard-restored-art"
                } else {
                    "wizard-welcome-art"
                })
                .width(Length::Fill)
                .max_width(width)
                .class(cosmic::theme::Container::custom(move |_| {
                    cosmic::iced::widget::container::Style {
                        background: Some(Background::Color(navy)),
                        border: Border {
                            radius: 22.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                })),
        )
        .padding([0, edge])
        .center(Length::Fill)
        .into()
    }
}
