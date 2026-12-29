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
