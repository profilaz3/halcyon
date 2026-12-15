//! Use the active COSMIC palette on every route. A slight reflected accent
//! groups controls without a backdrop capture, shader or animation in Settings.
use super::*;
use cosmic::iced::{Gradient, Radians, gradient, widget::container::Style};
use std::sync::OnceLock;

fn mix(a: Color, b: Color, amount: f32) -> Color {
    Color {
        r: a.r + (b.r - a.r) * amount,
        g: a.g + (b.g - a.g) * amount,
        b: a.b + (b.b - a.b) * amount,
        ..a
    }
}

fn wash(base: Color, tint: Color, strength: f32, angle: f32) -> Background {
    Background::Gradient(Gradient::Linear(
        gradient::Linear::new(Radians(angle))
            .add_stop(0., mix(base, tint, strength))
            .add_stop(0.72, base),
    ))
}

/// List items still get their own icons, dividers, minimum hit areas and
/// accessibility nodes from the native list column.
pub(super) fn list<'a>() -> cosmic::theme::Container<'a> {
    cosmic::theme::Container::custom(|theme| {
        let component = &theme.current_container().component;
        let base = component.base.into();
        let on = component.on.into();
        let high = theme.theme_type.is_high_contrast();
        Style {
            background: Some(if high {
                Background::Color(base)
            } else {
                // Keep every tile in a row against the same neutral ground.
                wash(
                    base,
                    theme.cosmic().accent.base.into(),
                    0.054,
                    std::f32::consts::PI,
                )
            }),
            text_color: Some(on),
            icon_color: Some(on),
            border: Border {
                radius: theme.cosmic().corner_radii.radius_m.into(),
                color: if high { on } else { Color { a: 0.08, ..on } },
                width: 1.,
            },
            ..Default::default()
        }
    })
}

pub(super) fn sidebar<'a>() -> cosmic::theme::Container<'a> {
    cosmic::theme::Container::custom(|theme| {
        let primary = theme.cosmic().primary(theme.transparent);
        let base: Color = primary.base.into();
        Style {
            icon_color: Some(primary.on.into()),
            text_color: Some(primary.on.into()),
            background: Some(if theme.theme_type.is_high_contrast() {
                Background::Color(base)
            } else {
                wash(base, theme.cosmic().accent.base.into(), 0.075, 0.78)
            }),
            border: Border {
                radius: theme.cosmic().corner_radii.radius_m.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    })
}

pub(super) fn selected(theme: &cosmic::Theme) -> Background {
    let base: Color = theme.current_container().component.base.into();
    let accent = theme.cosmic().accent.base.into();
    if theme.theme_type.is_high_contrast() {
        Background::Color(base)
    } else {
        wash(mix(base, accent, 0.12), accent, 0.13, 0.78)
    }
}

pub(super) fn sidebar_title() -> Element<'static, Message> {
    use cosmic::widget::image::Handle;
    static LOGO: OnceLock<Handle> = OnceLock::new();
    let handle = LOGO.get_or_init(|| {
        Handle::from_bytes(
            &include_bytes!("../../../packaging/icons/64/io.github.profilaz3.Halcyon.png")[..],
        )
    });
    container(
        row::with_children(vec![
            cosmic::widget::image(handle.clone())
                .width(34.)
                .height(34.)
                .into(),
            text::title3("Settings").size(21).into(),
        ])
        .spacing(9)
        .align_y(Alignment::Center),
    )
    .padding([10, 8, 4, 8])
    .into()
}
