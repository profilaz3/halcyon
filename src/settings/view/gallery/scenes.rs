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

pub(super) fn scene<'a>(page: Page, width: Length, h: f32) -> Option<Element<'a, Message>> {
    let bg = match page {
        Page::DesktopDock => "halcyon-calm",
        Page::DesktopPanel => "halcyon-evening",
        Page::ActivityIsland => "halcyon-rose",
        Page::EdgeMenu => "halcyon-night",
        Page::DesktopWindows => "halcyon-workbench",
        Page::DesktopIcons => "halcyon-paper",
        Page::DesktopMotion => "halcyon-focus",
        _ => return None,
    };
    let art = super::super::profiles::bundled_handle(bg)?;
    let large = matches!(width, Length::Fill);
    let content = match page {
        Page::DesktopDock => {
            let mut apps = vec![
                glyph("com.system76.CosmicFiles", if large { 27 } else { 15 }),
                glyph("com.system76.CosmicTerm", if large { 35 } else { 19 }),
                glyph("com.system76.CosmicSettings", if large { 27 } else { 15 }),
            ];
            if large {
                apps.insert(0, glyph("firefox", 25));
                apps.push(glyph("com.system76.CosmicEdit", 25));
            }
            let dock = plate(
                row::with_children(apps)
                    .spacing(if large { 7 } else { 4 })
                    .padding(if large { 8 } else { 4 })
                    .align_y(Alignment::Center)
                    .into(),
                if large { 16. } else { 9. },
            );
            container(dock)
                .center_x(Length::Fill)
                .align_bottom(h)
                .padding([if large { 14 } else { 7 }, 0])
                .into()
        }
        Page::DesktopPanel => {
            let size = if large { 14 } else { 10 };
            let bar = row::with_children(vec![
                glyph("view-grid-symbolic", size),
                cosmic::widget::space().width(Length::Fill).into(),
                text::body("09:41")
                    .size(if large { 12 } else { 9 })
                    .class(text_style(Color::WHITE))
                    .into(),
                cosmic::widget::space().width(Length::Fill).into(),
                glyph("audio-volume-high-symbolic", size),
            ])
            .spacing(3)
            .align_y(Alignment::Center)
            .padding(if large { 7 } else { 4 });
            container(plate(bar.into(), 12.))
                .padding(if large { 10 } else { 5 })
                .width(Length::Fill)
                .height(h)
                .into()
        }
        Page::ActivityIsland if large => {
            let cover = super::super::profiles::bundled_handle("halcyon-evening")?;
            let title = column::with_children(vec![
                label("Blue Hour", 13., Color::WHITE),
                label("Mira Vale", 11., Color::from_rgb8(201, 205, 226)),
            ])
            .spacing(1);
            let bars = [8., 16., 22., 11., 15., 8.].into_iter().map(|height| {
                super::super::system_appearance::fill(
                    cosmic::widget::space().into(),
                    Color::from_rgb8(224, 204, 254),
                    Color::TRANSPARENT,
                    0.,
                    2.,
                )
                .width(2.5)
                .height(height)
                .into()
            });
            let wave = row::with_children(bars)
                .spacing(3)
                .align_y(Alignment::Center);
            let player = row::with_children(vec![
                super::cover(cover, Length::Fixed(36.), 36., 10.),
                title.into(),
                wave.into(),
            ])
            .padding([8, 13])
            .spacing(12)
            .align_y(Alignment::Center);
            container(plate(player.into(), 22.))
                .center(Length::Fill)
                .into()
        }
        Page::DesktopIcons => {
            let icons = if large {
                vec![
                    glyph("folder-documents", 37),
                    glyph("folder-download", 37),
                    glyph("user-trash", 37),
                ]
            } else {
                vec![glyph("folder-documents", 24), glyph("folder-download", 24)]
            };
            container(row::with_children(icons).spacing(if large { 18 } else { 6 }))
                .center(Length::Fill)
                .into()
        }
        Page::DesktopMotion => {
            let size = if large { 36 } else { 24 };
            let badge = plate(
                container(glyph("preferences-desktop-accessibility-symbolic", size))
                    .padding(if large { 14 } else { 6 })
                    .into(),
                40.,
            );
            container(badge).center(Length::Fill).into()
        }
        _ => canvas(Diagram(page)).width(Length::Fill).height(h).into(),
    };
    Some(
        stack(vec![super::cover(art, width, h, 9.), content])
            .width(width)
            .height(h)
            .clip(true)
            .into(),
    )
}
