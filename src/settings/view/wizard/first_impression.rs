//! The same local artwork and four-step progress at every window size.
use super::*;
use cosmic::iced::widget::stack;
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

/// Short descriptions keep the choice readable in a three-column gallery.
pub(super) fn caption(id: &str) -> &'static str {
    match id {
        "halcyon" => "Weather, system and music",
        "calm" => "Time, weather and notes",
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
        "racing-orange" => "Keeps layout · Graphite",
        "tidal-jade" => "Keeps layout · Frosted glass",
        "dune-paper" => "Keeps layout · Paper and copper",
        "violet-hour" => "Keeps layout · Prism glass",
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

impl Settings {
    pub(super) fn wizard_illustration<'a>(&'a self, wizard: &'a Wizard) -> Element<'a, Message> {
        let restored = wizard.step == Screen::Done;
        let resumed = wizard.has_changes();
        let (primary_text, primary_id, primary_action) = if restored {
            ("Close setup", "wizard-close", Step::KeepForLater)
        } else {
            (
                if resumed { "Continue" } else { "Get started" },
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
        let height = (width * 0.5)
            .min(self.window.height - 100.)
            .clamp(315., 620.);
        let navy = Color::from_rgb8(13, 20, 41);
        let art: Element<_> = match backdrop(true) {
            Some(handle) => cosmic::widget::image(handle)
                .content_fit(ContentFit::Fill)
                .width(Length::Fill)
                .height(height)
                .border_radius(22.)
                .into(),
            None => cosmic::widget::space().into(),
        };
        let background = row::with_children(vec![
            cosmic::widget::space().width(Length::FillPortion(1)).into(),
            stack([
                cosmic::widget::space()
                    .width(Length::Fill)
                    .height(height)
                    .into(),
                art,
            ])
            .width(Length::FillPortion(4))
            .height(height)
            .clip(true)
            .into(),
        ]);
        let actions = row::with_children(vec![
            button::suggested(primary_text)
                .id(cosmic::widget::Id::new(primary_id))
                .padding([7, 21])
                .on_press_maybe((!self.native_busy).then_some(go(primary_action)))
                .into(),
            button::custom(ink(other_text, 14., Color::WHITE))
                .name(other_text)
                .id(cosmic::widget::Id::new(other_id))
                .class(cosmic::theme::Button::Text)
                .padding([10, 12])
                .on_press(go(other_action))
                .into(),
        ])
        .spacing(10)
        .align_y(Alignment::Center)
        .wrap();
        let lead = if restored {
            "You can change your choices now or pick up where you left off later."
        } else if resumed {
            "Continue setting up your desktop from where you left off."
        } else {
            "Widgets, looks and wallpaper effects for your COSMIC desktop."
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
            "Four steps. Preview before applying.".to_owned()
        };
        let copy = column::with_children(vec![
            ink(
                if restored {
                    "Setup undone"
                } else if resumed {
                    "Welcome back to"
                } else {
                    "Welcome to"
                },
                if compact { 19. } else { 24. },
                Color::from_rgb8(184, 209, 250),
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
                Color::from_rgb8(228, 236, 255),
            ),
            cosmic::widget::space()
                .height(if compact { 24. } else { 36. })
                .into(),
            actions.into(),
            cosmic::widget::space().height(12.).into(),
            text::body(note)
                .size(13.)
                .line_height(1.35)
                .class(cosmic::theme::Text::Color(Color::from_rgb8(180, 197, 228)))
                .into(),
        ])
        .width((width * 0.42 - inset as f32).clamp(265., 370.));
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
                    .add_stop(0., Color::from_rgb8(12, 18, 34))
                    .add_stop(stop, navy)
                    .add_stop(0.52, Color { a: 0.58, ..navy })
                    .add_stop(0.69, Color { a: 0., ..navy });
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
        let card = stack([background.into(), front.into()])
            .clip(true)
            .height(height)
            .width(Length::Fill);
        container(
            container(card)
                .id(if restored {
                    "wizard-restored-art"
                } else {
                    "wizard-welcome-art"
                })
                .width(Length::Fill)
                .max_width(height * 2.)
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
