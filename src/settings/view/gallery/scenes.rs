//! Small illustrations for desktop destinations. Reuse the bundled thumbnail
//! handles. There are no desktop queries and no user app names in these scenes.
use super::*;
use cosmic::iced::widget::stack;

fn plate<'a>(content: Element<'a, Message>, radius: f32) -> Element<'a, Message> {
    container(content)
        .class(cosmic::theme::Container::custom(move |_| {
            cosmic::iced::widget::container::Style {
                background: Some(gradient(
                    Color::from_rgba(0.11, 0.14, 0.22, 0.88),
                    Color::from_rgba(0.04, 0.05, 0.09, 0.77),
                )),
                text_color: Some(Color::WHITE),
                icon_color: Some(Color::WHITE),
                border: Border {
                    color: Color::from_rgba(1., 1., 1., 0.27),
                    width: 1.,
                    radius: radius.into(),
                },
                ..Default::default()
            }
        }))
        .into()
}

fn glyph<'a>(name: &'static str, size: u16) -> Element<'a, Message> {
    let image = icon::from_name(name).size(size).icon();
    if name.ends_with("-symbolic") {
        // Symbolic icons belong to a dark plate, including in light Settings.
        image
            .class(cosmic::theme::Svg::custom(|_| {
                cosmic::iced::widget::svg::Style {
                    color: Some(Color::WHITE),
                }
            }))
            .into()
    } else {
        image.into()
    }
}

/// The live shader only runs in the main preview. These are native stills
/// from rain::tests::capture_weather_stills, all on the same landscape.
pub(in crate::settings::view) fn effect_scene(
    effect: Option<crate::rain::Effect>,
    height: f32,
) -> Element<'static, Message> {
    use crate::rain::Effect;
    use cosmic::widget::image::Handle;
    use std::sync::OnceLock;
    macro_rules! photo {
        ($name:literal) => {{
            static STILL: OnceLock<Handle> = OnceLock::new();
            STILL
                .get_or_init(|| {
                    Handle::from_bytes(
                        &include_bytes!(concat!(
                            "../../../../assets/previews/effect-",
                            $name,
                            ".jpg"
                        ))[..],
                    )
                })
                .clone()
        }};
    }
    let (art, symbol) = match effect {
        None => (photo!("none"), None),
        Some(Effect::Rain) => (photo!("rain"), Some(glyph("weather-showers-symbolic", 16))),
        Some(Effect::Snow) => (photo!("snow"), Some(glyph("weather-snow-symbolic", 16))),
        Some(Effect::Fog) => (photo!("fog"), Some(glyph("weather-fog-symbolic", 16))),
        Some(Effect::Clouds) => (
            photo!("clouds"),
            Some(glyph("weather-overcast-symbolic", 16)),
        ),
        // At thumbnail size a refracted landscape can resemble the original.
        // Only the unchanged image should have no symbol.
        Some(Effect::Lens) => (
            photo!("lens"),
            Some(
                icon::from_svg_bytes(
                    &include_bytes!("../../../../assets/previews/liquid-lens.svg")[..],
                )
                .icon()
                .size(16)
                .into(),
            ),
        ),
    };
    let photo = super::cover(art, Length::Fill, height, 6.);
    let Some(symbol) = symbol else { return photo };
    let badge = plate(container(symbol).padding(4).into(), 8.);
    stack([photo, container(badge).padding(4).into()])
        .width(Length::Fill)
        .height(height)
        .clip(true)
        .into()
}

/// Illustrate the trigger without implying a rule is already enabled.
pub(in crate::settings::view) fn schedule_scene(
    kind: crate::settings::automation::Kind,
    h24: bool,
) -> Element<'static, Message> {
    use crate::settings::automation::Kind;
    let (name, mark) = match kind {
        Kind::Solar => ("halcyon-rose", glyph("weather-clear-symbolic", 24)),
        Kind::Schedule => (
            "halcyon-evening",
            label(if h24 { "19:00" } else { "7:00 PM" }, 19., Color::WHITE),
        ),
        Kind::Display => ("halcyon-focus", glyph("video-display-symbolic", 24)),
    };
    let badge = plate(container(mark).padding([7, 11]).into(), 12.);
    let badge = container(badge).center(Length::Fill);
    const HEIGHT: f32 = 74.;
    match super::super::profiles::bundled_handle(name) {
        Some(art) => stack(vec![
            super::cover(art, Length::Fill, HEIGHT, 9.),
            badge.into(),
        ])
        .width(Length::Fill)
        .height(HEIGHT)
        .clip(true)
        .into(),
        None => badge.height(HEIGHT).into(),
    }
}
