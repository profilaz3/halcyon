//! Saved looks should be identifiable without opening them. Never open a
//! path from an imported profile or prepare a whole desktop to draw a row.
use super::*;
use crate::desktop::appearance::ColorRole;
use crate::desktop::profiles::{Profile, SourceLook};

/// The widget accent can intentionally differ from the COSMIC accent.
pub(in crate::settings::view) fn palette(profile: &Profile) -> (Option<Color>, Option<Color>) {
    let widget = profile
        .widget_style
        .as_ref()
        .and_then(|v| v.pointer("/appearance/accent"))
        .and_then(|rgb| <[u8; 3] as serde::Deserialize>::deserialize(rgb).ok())
        .map(|[r, g, b]| Color::from_rgb8(r, g, b));
    let dark = profile
        .appearance
        .as_ref()
        .and_then(|a| a.dark.as_ref().or(a.light.as_ref()));
    let Some(variant) = dark else {
        return (widget, None);
    };
    let surface = variant
        .background
        .as_ref()
        .and_then(|c| c.color(ColorRole::Background).ok().flatten())
        .map(color);
    let accent = widget.or_else(|| {
        variant
            .accent
            .as_ref()
            .and_then(|c| c.color(ColorRole::Accent).ok().flatten())
            .map(color)
    });
    (accent, surface)
}

/// Use solid colors and the end stops of a gradient directly. Other
/// wallpaper sources stay private, even if files exist at their paths.
fn wallpaper_colors(profile: &Profile) -> Option<(Color, Color)> {
    let source = profile
        .wallpaper
        .as_ref()?
        .background
        .as_ref()?
        .source
        .as_ref()?;
    let rgb = |[r, g, b]: [f32; 3]| Color::from_rgb(r, g, b);
    match source {
        SourceLook::Color(solid) => {
            let color = rgb(solid.srgb().ok()?);
            Some((color, color))
        }
        SourceLook::Gradient(g) => {
            let stop = |c: [f32; 3]| rgb(c.map(crate::desktop::wallpaper::linear_to_srgb));
            Some((
                stop(g.stops.first()?.linear().ok()?),
                stop(g.stops.last()?.linear().ok()?),
            ))
        }
        _ => None,
    }
}

fn thumbnail(profile: &Profile, fallback: Color) -> Element<'static, Message> {
    const W: f32 = 80.;
    const H: f32 = 45.;
    let (accent, surface) = palette(profile);
    let base: Element<'_, Message> = match bundled_name(profile).and_then(bundled_handle) {
        Some(image) => cosmic::widget::image(image)
            .width(W)
            .height(H)
            .content_fit(cosmic::iced::ContentFit::Fill)
            .border_radius(7.)
            .into(),
        None => {
            // A private photo, unknown wallpaper or partial style gets a
            // palette sample. It never borrows the current desktop picture.
            let (left, right) = wallpaper_colors(profile).unwrap_or((
                surface.unwrap_or(Color::from_rgb8(35, 37, 47)),
                accent.unwrap_or(fallback),
            ));
            container(cosmic::widget::space())
                .width(W)
                .height(H)
                .class(cosmic::theme::Container::custom(move |_| {
                    cosmic::iced::widget::container::Style {
                        background: Some(Background::Gradient(
                            cosmic::iced::gradient::Linear::new(2.3)
                                .add_stop(0., left)
                                .add_stop(1., right)
                                .into(),
                        )),
                        border: Border {
                            radius: 7.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                }))
                .into()
        }
    };
    let Some(accent) = accent else { return base };
    let swatch = fill(
        cosmic::widget::space().width(12.).height(12.).into(),
        accent,
        Color::from_rgba(1., 1., 1., 0.8),
        1.5,
        8.,
    );
    stack(vec![
        base,
        pin(swatch).position(Point::new(W - 18., H - 18.)).into(),
    ])
    .width(W)
    .height(H)
    .into()
}

/// A private description stays in the row, out of the search index.
/// Respect a long name without allowing a description to displace its action.
pub(super) fn identity(profile: &Profile, fallback: Color) -> Element<'static, Message> {
    let note = profile
        .description
        .clone()
        .filter(|d| !d.trim().is_empty())
        .unwrap_or_else(|| {
            let mut words = profile.domains().into_iter().map(|domain| match domain {
                Domain::WidgetStyle => looks::part_note(profile, domain),
                _ => domain.title().to_owned(),
            });
            let first = words.by_ref().take(3).collect::<Vec<_>>().join(" · ");
            match words.count() {
                0 => first,
                extra => format!("{first} +{extra}"),
            }
        });
    row::with_children(vec![
        thumbnail(profile, fallback),
        column::with_children(vec![
            line(profile.name.clone(), BODY, FG),
            line(note, CAPTION, MUTED),
        ])
        .spacing(3)
        .width(Length::Fill)
        .into(),
    ])
    .spacing(12)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}
