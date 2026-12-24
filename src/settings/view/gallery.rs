//! Visual entry points for desktop settings. The samples have no input or timers.
use super::*;
use cosmic::iced::ContentFit;
use cosmic::widget::image::Handle;

mod scenes;
pub(super) use scenes::{effect_scene, schedule_scene};

fn gradient(left: Color, right: Color) -> Background {
    Background::Gradient(cosmic::iced::Gradient::Linear(
        cosmic::iced::gradient::Linear::new(cosmic::iced::Radians(std::f32::consts::FRAC_PI_2))
            .add_stop(0., left)
            .add_stop(1., right),
    ))
}

pub(super) fn cover<'a>(handle: Handle, width: Length, height: f32, radius: f32) -> Element<'a, Message> {
    let art = cosmic::widget::image(handle)
        .width(Length::Fill)
        .height(height)
        .content_fit(ContentFit::Cover)
        .border_radius(radius);
    clipped_picture(art.into(), width, height)
}

/// A container's clip rect alone does not constrain the software image
/// renderer. Give cropped images their own layer, including Fit's square
/// source, so neither the crop nor the original texture can escape.
pub(super) fn clipped_picture<'a>(
    art: Element<'a, Message>,
    width: Length,
    height: f32,
) -> Element<'a, Message> {
    cosmic::iced::widget::stack([
        cosmic::widget::space().width(Length::Fill).height(height).into(),
        art,
    ])
    .width(width)
    .height(height)
    .clip(true)
    .into()
}

/// The backdrop and colors of the bar the preset actually requests. A light
/// deck stays light even if Settings itself is in dark mode.
pub(super) fn starter_palette(preset: &crate::desktop::profiles::Preset) -> Option<[Color; 3]> {
    use crate::desktop::appearance::{ColorRole, ThemeVariant};
    use crate::desktop::panels::Background;
    let profile = &preset.profile;
    let variant = match profile.panel.as_ref()?.background.as_ref()? {
        Background::Light => ThemeVariant::Light,
        Background::Dark => ThemeVariant::Dark,
        _ => return None,
    };
    let palette = profile.appearance.as_ref()?.variant(variant)?;
    let color = super::system_appearance::color;
    Some([
        color(
            palette
                .background
                .as_ref()?
                .color(ColorRole::Background)
                .ok()??,
        ),
        color(palette.outline.as_ref()?.color(ColorRole::Outline).ok()??),
        color(palette.accent.as_ref()?.color(ColorRole::Accent).ok()??),
    ])
}

/// Show the real native bar, outline and highlight together. Titles and
/// material names remain visible independently of the colors.
pub(super) fn palette_dots<'a>(colors: [Color; 3], size: u16) -> Element<'a, Message> {
    row::with_children(
        colors
            .into_iter()
            .map(|color| super::system_appearance::swatch(color, size)),
    )
    .spacing(4)
    .align_y(Alignment::Center)
    .into()
}

/// The light edge of the wing sits low on the right. Keep it in the frame on
/// short, wide buttons and put the label in the quiet space to its left.
fn wing_banner<'a>(
    art: Handle,
    width: f32,
    height: f32,
    name: &str,
    description: Option<&'static str>,
    missing: bool,
) -> Element<'a, Message> {
    let mut line = row::with_children(Vec::with_capacity(2))
        .push(
            text::body(name.to_owned())
                .size(if height >= 80. { 23 } else { 17 })
                .font(cosmic::font::semibold())
                .class(cosmic::theme::Text::Color(Color::WHITE)),
        )
        .spacing(6)
        .align_y(Alignment::Center);
    if missing {
        line = line.push(icon::from_name("dialog-warning-symbolic").size(13).icon());
    }
    let copy = column::with_capacity(2)
        .push(line)
        .push_maybe(description.map(|label| {
            text::body(label)
                .size(if height >= 80. { 14 } else { 12 })
                .class(cosmic::theme::Text::Color(Color::from_rgb8(219, 198, 255)))
        }));
    let navy = Color::from_rgb8(3, 2, 24);
    let label = container(copy)
        .width(Length::Fill)
        .center_y(height)
        .padding([0, if height >= 80. { 18 } else { 12 }])
        .class(cosmic::theme::Container::custom(move |_| {
            let gradient = cosmic::iced::gradient::Linear::new(cosmic::iced::Radians(
                std::f32::consts::FRAC_PI_2,
            ))
            .add_stop(0., navy)
            .add_stop(0.35, Color { a: 0.9, ..navy })
            .add_stop(0.62, Color { a: 0., ..navy });
            cosmic::iced::widget::container::Style {
                background: Some(Background::Gradient(cosmic::iced::Gradient::Linear(
                    gradient,
                ))),
                icon_color: Some(Color::WHITE),
                border: Border {
                    radius: 8.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        }));
    // A wide gallery needs more than a small thumbnail. Reuse the welcome
    // texture, which is already decoded once and has the same crop.
    let picture_width = (width * 0.84).clamp(height * 2.3, height * 4.4);
    let art = if picture_width > 320. {
        super::wizard::backdrop(true).unwrap_or(art)
    } else {
        art
    };
    let image = container(cover(art, Length::Fixed(picture_width), height, 8.))
        .align_right(Length::Fill)
        .class(cosmic::theme::Container::custom(move |_| {
            cosmic::iced::widget::container::Style {
                background: Some(Background::Color(navy)),
                border: Border {
                    radius: 8.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        }));
    cosmic::iced::widget::stack([image.into(), label.into()])
        .height(height)
        .width(Length::Fill)
        .clip(true)
        .into()
}

/// A name printed over the lower edge of the wallpaper. The opaque end of
/// the gradient follows the chosen bar surface, independent of the image.
pub(super) fn postcard<'a>(
    preset: &'a crate::desktop::profiles::Preset,
    art: Handle,
    width: f32,
    height: f32,
    missing: bool,
    description: Option<&'static str>,
) -> Element<'a, Message> {
    if preset.id == crate::desktop::profiles::SIGNATURE && width >= height * 2.3 {
        return wing_banner(
            art,
            width,
            height,
            &preset.profile.name,
            description,
            missing,
        );
    }
    let palette = starter_palette(preset);
    let [ground, _, _] = palette.unwrap_or([Color::from_rgb8(16, 19, 26); 3]);
    let light = ground.r + ground.g + ground.b > 1.5;
    let ink = if light {
        Color::from_rgb8(21, 24, 32)
    } else {
        Color::WHITE
    };
    let small = width < 143. || height < 68.;
    let title = text::body(preset.profile.name.clone())
        .size(if small { 13 } else { 15 })
        .font(cosmic::font::semibold())
        .class(cosmic::theme::Text::Color(ink));
    let mut caption = row::with_children(Vec::with_capacity(2))
        .push(title)
        .spacing(5)
        .align_y(Alignment::Center);
    if missing {
        caption = caption.push(icon::from_name("dialog-warning-symbolic").size(13).icon());
    }
    if width >= 196.
        && description.is_some()
        && !missing
        && let Some(colors) = palette
    {
        caption = caption
            .push(cosmic::widget::space().width(Length::Fill))
            .push(palette_dots(colors, 12));
    }
    let mut copy = column::with_capacity(2).push(caption).spacing(1);
    if let Some(description) = description {
        copy = copy.push(
            text::body(description)
                .size(12)
                .class(cosmic::theme::Text::Color(ink)),
        );
    }
    let overlay = container(copy)
        .padding(if small { [4, 6] } else { [7, 10] })
        .align_bottom(height)
        .width(Length::Fill)
        .class(cosmic::theme::Container::custom(move |theme| {
            let alpha = |a| Color { a, ..ground };
            let band = if description.is_some() {
                44.
            } else if small {
                22.
            } else {
                28.
            };
            let start = (1. - band / height).clamp(0.32, 0.85);
            let gradient =
                cosmic::iced::gradient::Linear::new(cosmic::iced::Radians(std::f32::consts::PI))
                    .add_stop(0., alpha(0.))
                    .add_stop((start - 0.34).max(0.01), alpha(0.))
                    .add_stop(
                        start,
                        alpha(if theme.theme_type.is_high_contrast() {
                            1.
                        } else {
                            0.86
                        }),
                    )
                    .add_stop(1., ground);
            cosmic::iced::widget::container::Style {
                background: Some(Background::Gradient(cosmic::iced::Gradient::Linear(
                    gradient,
                ))),
                icon_color: Some(ink),
                border: Border {
                    radius: 8.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        }));
    cosmic::iced::widget::stack([cover(art, Length::Fill, height, 8.), overlay.into()])
        .width(Length::Fill)
        .height(height)
        .clip(true)
        .into()
}
