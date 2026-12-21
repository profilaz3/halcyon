//! The same two switches apply to widgets across outputs. The samples use
//! the shared surface color and the desktop edge renderer.
use super::*;
use crate::config::living::{self, Effect};

fn sample(name: &'static str, palette: Palette, width: f32) -> Element<'static, Message> {
    let glyph = icon::from_name(name)
        .icon()
        .size(16)
        .class(cosmic::theme::Svg::custom(move |_| {
            cosmic::iced::widget::svg::Style {
                color: Some(palette.foreground),
            }
        }));
    container(glyph)
        .center_x(width)
        .center_y(36.)
        .class(cosmic::theme::Container::custom(move |theme| {
            cosmic::iced::widget::container::Style {
                background: Some(palette.background.into()),
                border: Border {
                    color: palette
                        .foreground
                        .scale_alpha(if theme.theme_type.is_high_contrast() {
                            0.7
                        } else {
                            0.15
                        }),
                    width: 1.,
                    radius: 9.into(),
                },
                ..Default::default()
            }
        }))
        .into()
}

impl Settings {
    pub(super) fn living_themes(&self) -> Element<'_, Message> {
        let palette = self.config.surface_palette();
        let paused = self.config.appearance.contrast_assist;
        let row = |effect: Effect, anchor: &'static str, note: &'static str| {
            let enabled = effect.enabled(&self.config);
            let note = if enabled && paused {
                "Paused while Easier to read is on."
            } else if enabled && effect == Effect::Pointer && self.system_reduce_motion {
                "Paused while Reduce motion is on."
            } else if enabled && effect == Effect::Pointer && !self.config.material_motion {
                "Paused while Liquid motion is off."
            } else {
                note
            };
            let mut left = detail_state(effect.label(), note);
            if self.content_width() >= 540. {
                let picture = match effect {
                    Effect::Warmth => row::with_children(vec![
                        sample("weather-clear-symbolic", palette, 34.),
                        sample("weather-clear-night-symbolic", living::warm(palette), 34.),
                    ])
                    .spacing(4)
                    .into(),
                    Effect::Pointer => crate::materials::sheen(
                        sample("input-mouse-symbolic", palette, 72.),
                        false,
                        (!self.system_reduce_motion && self.config.pointer_highlight())
                            .then_some((palette.accent, 9.)),
                    ),
                };
                left = row::with_children(vec![picture, left])
                    .spacing(12)
                    .align_y(Alignment::Center)
                    .into();
            }
            self.search_target(
                anchor,
                field(
                    Some(effect.label().into()),
                    Some(enabled),
                    left,
                    container(
                        toggler(enabled)
                            .on_toggle(move |value| Message::LivingTheme(effect, value)),
                    )
                    .id(cosmic::widget::Id::new(format!("{anchor}-switch")))
                    .width(52)
                    .into(),
                ),
            )
        };
        let controls = group(
            Some("Living themes"),
            vec![
                row(
                    Effect::Warmth,
                    "living-warmth",
                    if self.config.moments.active.is_some() {
                        "Warm widget backgrounds while Night is active."
                    } else {
                        "Warm widget backgrounds from 19:00 to 07:00 local time."
                    },
                ),
                row(
                    Effect::Pointer,
                    "living-pointer",
                    "Light the edges of a widget as you move over it.",
                ),
            ],
        );
        self.search_target("living-themes", controls)
    }
}
