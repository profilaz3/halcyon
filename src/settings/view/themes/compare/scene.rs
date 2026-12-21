use super::*;
use crate::desktop_theme::tone;

/// Representative widget sizes in desktop coordinates. The preview only
/// scales at the outside of each sample. Measurements, artwork and readings
/// all come from the desktop renderer, with no input handlers attached.
pub(super) fn desktop(
    c: &Config,
    wallpaper: Option<Handle>,
    width: f32,
) -> Element<'static, Message> {
    let scale = width / 1040.;
    let height = 585. * scale;
    let family = c.appearance.family.unwrap_or(Family::Soft);
    let seed = c.appearance.accent.unwrap_or_else(|| family.accent());
    let bar = family.spec().bar;
    let surface = tone::color(family.surface(seed));
    let background = Color {
        a: bar.opacity,
        ..surface
    };
    let p = c.surface_palette();
    let ink = crate::desktop_theme::ink(p.foreground, surface);
    let panel = |child: Element<'static, Message>| -> Element<'static, Message> {
        fill(
            child,
            background,
            Color { a: 0.24, ..ink },
            0.9 * scale,
            bar.radius as f32 * scale,
        )
        .padding([9. * scale, 16. * scale])
        .into()
    };
    let text = |value: &'static str| -> Element<'static, Message> {
        text::body(value)
            .size(16. * scale)
            .class(cosmic::theme::Text::Color(ink))
            .into()
    };
    let glyph = |name: &'static str| -> Element<'static, Message> {
        icon::from_name(name)
            .symbolic(true)
            .size(20)
            .icon()
            .size((18. * scale).round().max(4.) as u16)
            .class(cosmic::theme::Svg::custom(move |_| {
                cosmic::iced::widget::svg::Style { color: Some(ink) }
            }))
            .into()
    };
    let strip = |pieces| {
        panel(
            row::with_children(pieces)
                .align_y(Alignment::Center)
                .spacing(10. * scale)
                .into(),
        )
    };
    let at = |x: f32, y: f32, child: Element<'static, Message>| -> Element<'static, Message> {
        pin(child).position(Point::new(x * scale, y * scale)).into()
    };
    let now = chrono::Local::now();
    let card = |kind, w, h| card_at(kind, [w * scale, h * scale], c, scale, Some(now));
    let clock = if family == Family::Orbit {
        at(110., 76., card(Widget::Clock, 202., 202.))
    } else {
        at(37., 82., card(Widget::Clock, 347., 195.))
    };
    let mut layers = vec![
        picture(wallpaper, width, height, 12., surface),
        at(
            22.,
            18.,
            strip(vec![glyph("view-grid-symbolic"), text("Workspaces")]),
        ),
        at(
            441.,
            18.,
            strip(vec![glyph("alarm-symbolic"), text("Focus   14:52")]),
        ),
        at(
            865.,
            18.,
            strip(vec![
                glyph("network-wireless-signal-excellent-symbolic"),
                glyph("audio-volume-high-symbolic"),
                glyph("battery-full-symbolic"),
                text("87%"),
            ]),
        ),
        clock,
        at(37., 294., card(Widget::Weather, 347., 187.)),
        at(673., 82., card(Widget::Devbox, 330., 399.)),
    ];
    let icons = [
        "com.system76.CosmicFiles",
        "com.system76.CosmicTerm",
        "com.system76.CosmicEdit",
        "com.system76.CosmicViewer",
        "com.system76.CosmicPlayer",
        "com.system76.CosmicSettings",
    ]
    .map(|name| {
        icon::from_name(name)
            .size(36)
            .icon()
            .size((36. * scale).round().max(4.) as u16)
            .into()
    });
    let dock: Element<'static, Message> = panel(
        row::with_children(Vec::from(icons))
            .spacing(17. * scale)
            .into(),
    );
    layers.push(
        container(dock)
            .width(width)
            .height(height)
            .align_x(Alignment::Center)
            .align_y(Alignment::End)
            .padding([0., 0., 22. * scale, 0.])
            .into(),
    );
    stack(layers).width(width).height(height).clip(true).into()
}
