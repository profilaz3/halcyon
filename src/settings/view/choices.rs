//! Picture choices keep the native button as the sole interactive element.
//! Small labels double as accessible names. A tick distinguishes selection
//! even when the active accent and the rest of the theme are very close.
use super::*;

/// The selected option's mark: a check in a filled accent circle.
pub(super) fn picked<'a>(selected: bool) -> Element<'a, Message> {
    if !selected {
        return cosmic::iced::widget::space().width(18.).height(18.).into();
    }
    // Keep the mark visible even with an incomplete system icon theme.
    const CHECK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12">
        <path d="m2 6 3 3 5-6" fill="none" stroke="black" stroke-width="1.8"
              stroke-linecap="round" stroke-linejoin="round"/>
    </svg>"#;
    container(
        icon::from_svg_bytes(CHECK)
            .icon()
            .size(12)
            .class(cosmic::theme::Svg::custom(|theme| {
                cosmic::iced::widget::svg::Style {
                    color: Some(theme.cosmic().on_accent_color().into()),
                }
            })),
    )
    .width(18.)
    .height(18.)
    .center_x(18.)
    .center_y(18.)
    .class(cosmic::theme::Container::custom(|theme| {
        cosmic::iced::widget::container::Style {
            background: Some(Background::Color(theme.cosmic().accent.base.into())),
            border: Border {
                radius: 9.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }))
    .into()
}

pub(super) fn tile<'a>(
    title: &str,
    id: &'static str,
    selected: bool,
    message: Option<Message>,
    picture: Element<'a, Message>,
    width: impl Into<Length>,
) -> Element<'a, Message> {
    illustrated(title, id, selected, message, picture, width, false)
}

/// At minimum height, keep the picture beside its label so the final
/// control still fits above the action bar.
pub(super) fn illustrated<'a>(
    title: &str,
    id: &'static str,
    selected: bool,
    message: Option<Message>,
    picture: Element<'a, Message>,
    width: impl Into<Length>,
    inline: bool,
) -> Element<'a, Message> {
    let mut caption = Vec::with_capacity(2);
    if selected {
        caption.push(
            icon::from_name("object-select-symbolic")
                .size(13)
                .icon()
                .into(),
        );
    }
    caption.push(label(
        title,
        12.,
        if message.is_some() || selected {
            FG
        } else {
            DIMMED
        },
    ));
    let caption = row::with_children(caption)
        .spacing(3)
        .align_y(Alignment::Center);
    let body: Element<'a, Message> = if inline {
        row::with_children(vec![picture, caption.into()])
            .spacing(7)
            .align_y(Alignment::Center)
            .into()
    } else {
        column::with_children(vec![
            picture,
            container(caption).center_x(Length::Fill).into(),
        ])
        .spacing(4)
        .align_x(Alignment::Center)
        .into()
    };
    picture_button(title, id, selected, message, body, width)
}

pub(super) fn picture_button<'a>(
    title: &str,
    id: &'static str,
    selected: bool,
    message: Option<Message>,
    body: Element<'a, Message>,
    width: impl Into<Length>,
) -> Element<'a, Message> {
    let accent = cosmic::theme::active().cosmic().accent_text_color().into();
    button::custom(body)
        .id(cosmic::widget::Id::new(id))
        // libcosmic currently draws .selected() without exposing a selected
        // state on custom buttons. Keep the state audible as well as visible.
        .name(if selected {
            format!("{title}, selected")
        } else {
            title.to_owned()
        })
        .class(profiles::tile_style(selected, accent))
        .selected(selected)
        .padding([4, 4, 5, 4])
        .width(width)
        .on_press_maybe(message)
        .into()
}

pub(super) fn strip<'a>(
    buttons: impl IntoIterator<Item = Element<'a, Message>>,
) -> Element<'a, Message> {
    row::with_children(buttons).spacing(6).wrap().into()
}

/// Corners have different units on windows, cards and bars. Map them
/// back to the same four silhouettes before drawing a small inline sample.
pub(super) fn corner(message: Option<&Message>) -> Option<crate::settings::corners::Step> {
    use crate::settings::{corners::Step, desktop, wizard};
    Some(match message? {
        Message::Corners(step) => *step,
        Message::WidgetCorners(radius) => Step::of_radius((*radius).into()),
        Message::DesktopEditor(desktop::Message::RadiusChoice(radius)) => Step::of_radius(*radius),
        Message::Wizard(wizard::Message::PanelShape(shape) | wizard::Message::DockShape(shape)) => {
            Step::of_radius(shape.radius())
        }
        _ => return None,
    })
}

pub(super) fn option<'a>(
    title: &str,
    ink: Color,
    step: Option<crate::settings::corners::Step>,
) -> Element<'a, Message> {
    use crate::settings::corners::Step;
    let title = label(title, 12., ink);
    let Some(step) = step else { return title };
    let radius = match step {
        Step::Square => 0.,
        Step::Rounded => 2.5,
        Step::VeryRound => 5.,
        Step::Pill => 7.,
    };
    let sample = container(cosmic::widget::space())
        .width(20.)
        .height(14.)
        .class(cosmic::theme::Container::custom(move |theme| {
            let ink: Color = theme.cosmic().on_bg_color().into();
            cosmic::iced::widget::container::Style {
                background: Some(Color { a: 0.14, ..ink }.into()),
                border: Border {
                    radius: radius.into(),
                    width: 1.4,
                    color: ink,
                },
                ..Default::default()
            }
        }));
    row::with_children(vec![sample.into(), title])
        .spacing(4)
        .align_y(Alignment::Center)
        .into()
}

/// A monitor and the bar on the edge it will occupy. The shape of the
/// indicator carries the meaning even in a monochrome or high contrast theme.
pub(super) fn edge(
    edge: crate::desktop::panels::Anchor,
    selected: bool,
) -> Element<'static, Message> {
    use crate::desktop::panels::Anchor;
    let (x, y) = match edge {
        Anchor::Top => (Alignment::Center, Alignment::Start),
        Anchor::Bottom => (Alignment::Center, Alignment::End),
        Anchor::Left => (Alignment::Start, Alignment::Center),
        Anchor::Right => (Alignment::End, Alignment::Center),
    };
    let bar = container(cosmic::widget::space())
        .width(if edge.horizontal() { 32. } else { 5. })
        .height(if edge.horizontal() { 5. } else { 18. })
        .class(cosmic::theme::Container::custom(move |theme| {
            let color = if selected {
                theme.cosmic().accent_text_color()
            } else {
                theme.cosmic().on_bg_color()
            };
            cosmic::iced::widget::container::Style {
                background: Some(Background::Color(color.into())),
                border: Border::default().rounded(2.),
                ..Default::default()
            }
        }));
    container(bar)
        .width(44.)
        .height(30.)
        .padding(5)
        .align_x(x)
        .align_y(y)
        .class(cosmic::theme::Container::custom(move |theme| {
            let ink: Color = theme.cosmic().on_bg_color().into();
            cosmic::iced::widget::container::Style {
                background: Some(Color { a: 0.06, ..ink }.into()),
                border: Border {
                    radius: 5.into(),
                    color: Color {
                        a: if theme.theme_type.is_high_contrast() {
                            1.
                        } else {
                            0.5
                        },
                        ..ink
                    },
                    width: 1.4,
                },
                ..Default::default()
            }
        }))
        .into()
}
