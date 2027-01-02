use super::{card_title, empty, file_name, frame, ink_icon, line, quiet_button};
use crate::{
    config::Config,
    folder::{Listing, layout},
};
use cosmic::{
    Element,
    iced::{Alignment, Length},
    widget::{button, column, container, image, row},
};
use std::path::Path;

/// Uses whole rows only. A missing thumbnail reserves the same space as an image.
pub fn folder<'a, M: Clone + 'static>(
    listing: &Listing,
    config: &Config,
    size: [f32; 2],
    open: impl Fn(&Path) -> Option<M>,
    choose: Option<M>,
) -> Element<'a, M> {
    folder_in(
        listing,
        config,
        size,
        None,
        open,
        |_| None,
        None,
        None,
        choose,
    )
}

/// The card showing `shown`, a folder inside the chosen one (the chosen
/// folder itself when `None`). A subfolder opens in the card through
/// `into` when it gives a message, else like a file through `open`; `back`
/// goes up a level, and is given only below the chosen folder. `more` opens
/// every entry when the card has no room for them all.
#[allow(clippy::too_many_arguments)]
pub fn folder_in<'a, M: Clone + 'static>(
    listing: &Listing,
    config: &Config,
    size: [f32; 2],
    shown: Option<&Path>,
    open: impl Fn(&Path) -> Option<M>,
    into: impl Fn(&Path) -> Option<M>,
    back: Option<M>,
    more: Option<M>,
    choose: Option<M>,
) -> Element<'a, M> {
    let _card = crate::widget_style::for_card(crate::drawer::Widget::Folder);
    let _style = crate::widget_style::scope(config);
    let palette = config.palette();
    let (cols, rows) = layout(size);
    let inset = 2. * f32::from(super::PADDING);
    let inside = [size[0] - inset, size[1] - inset];
    let nothing = |sentence: &str, button, room| {
        empty(crate::drawer::Widget::Folder, sentence, button, room, palette)
    };
    let choice = |choose| Some(("Choose folder", choose));
    let Some(path) = shown.or(config.folder.path.as_deref()) else {
        let sentence = "Choose a folder to see its recent files";
        return frame(nothing(sentence, choice(choose), inside), config, size[1]);
    };
    let current =
        path == listing.source && listing.show_hidden == config.folder.show_hidden;
    let title = path
        .file_name()
        .map_or_else(|| "Folder".into(), |n| n.to_string_lossy().into_owned());
    let mut head = Vec::new();
    if let Some(back) = back {
        head.push(crate::tip::widget_tip(
            button::custom(
                container(ink_icon("go-previous-symbolic", 16, palette.foreground))
                    .center_x(26.)
                    .center_y(26.),
            )
            .class(quiet_button(palette, 8.))
            .padding(0)
            .id(cosmic::widget::Id::new("folder-back"))
            .name("Back")
            .on_press(back),
            "Back",
        ));
    }
    head.push(
        container(card_title(title, palette))
            .width(Length::Fill)
            .into(),
    );
    // What the card has no room for, so a folder never looks emptier than it is.
    let hidden = listing
        .count
        .saturating_sub(listing.entries.len().min(cols * rows));
    if current && listing.problem.is_none() && hidden > 0 {
        head.push(match more {
            Some(more) => button::custom(line(format!("{hidden} more →"), 12., palette.accent))
                .class(cosmic::theme::Button::Text)
                .padding([2, 4])
                .on_press(more)
                .into(),
            None => line(format!("{hidden} more"), 12., palette.muted),
        });
    }
    // A folder that can't be read offers another one below instead.
    if !(current && listing.problem.is_some()) {
        let control = button::custom(
            container(ink_icon("folder-open-symbolic", 17, palette.accent))
                .center_x(28.)
                .center_y(28.),
        )
        .padding(0)
        .name("Open folder")
        .class(quiet_button(palette, 9.))
        .on_press_maybe(open(path));
        head.push(crate::tip::widget_tip(control, "Open folder"));
    }
    let head = row::with_children(head)
        .spacing(6)
        .height(28.)
        .align_y(Alignment::Center);
    let mut body = vec![head.into()];
    let count = listing.entries.len().min(cols * rows).div_ceil(cols).max(1);
    let available = (size[1] - 64.) / count as f32 - 4.;
    let cell_h = if cols > 1 {
        available.clamp(76., 104.)
    } else {
        available.clamp(30., 47.)
    };
    let message = if !current {
        Some(("Reading folder…", None))
    } else if let Some(problem) = &listing.problem {
        Some((problem.as_str(), choice(choose)))
    } else if listing.count == 0 {
        Some(("This folder is empty", None))
    } else {
        None
    };
    if let Some((sentence, button)) = message {
        body.push(nothing(sentence, button, [inside[0], inside[1] - 32.]));
    } else {
        for chunk in listing
            .entries
            .iter()
            .take(cols * rows)
            .collect::<Vec<_>>()
            .chunks(cols)
        {
            let mut entries = Vec::new();
            for entry in chunk {
                let name = entry
                    .path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                let glyph = if entry.directory {
                    "folder-symbolic"
                } else {
                    match entry
                        .path
                        .extension()
                        .and_then(|v| v.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase()
                        .as_str()
                    {
                        "png" | "jpg" | "jpeg" | "webp" | "svg" => "image-x-generic-symbolic",
                        "mp3" | "flac" | "wav" | "ogg" => "audio-x-generic-symbolic",
                        "mp4" | "mkv" | "webm" => "video-x-generic-symbolic",
                        "zip" | "gz" | "tar" | "xz" => "package-x-generic-symbolic",
                        _ => "text-x-generic-symbolic",
                    }
                };
                let visual: Element<'a, M> = if cols > 1
                    && let Some(h) = entry.thumbnail.clone()
                {
                    image(h)
                        .content_fit(cosmic::iced::ContentFit::Contain)
                        .width(Length::Fill)
                        .height(48.)
                        .into()
                } else {
                    container(ink_icon(
                        glyph,
                        if cols > 1 { 36 } else { 18 },
                        if entry.directory {
                            palette.accent
                        } else {
                            palette.muted
                        },
                    ))
                    .center_x(if cols > 1 {
                        Length::Fill
                    } else {
                        Length::Fixed(22.)
                    })
                    .height(if cols > 1 { 48. } else { 22. })
                    .align_y(Alignment::Center)
                    .into()
                };
                let label = file_name(
                    name.clone(),
                    if cols > 1 { 13. } else { 14. },
                    palette.foreground,
                );
                let face: Element<'a, M> = if cols > 1 {
                    column::with_children(vec![visual, label])
                        .spacing(4)
                        .align_x(Alignment::Center)
                        .into()
                } else {
                    row::with_children(vec![visual, label])
                        .spacing(8)
                        .align_y(Alignment::Center)
                        .into()
                };
                entries.push(
                    button::custom(container(face).center_y(Length::Fill).width(Length::Fill))
                        .class(tile_style(palette, cols > 1))
                        .name(name)
                        .width(Length::FillPortion(1))
                        .height(cell_h)
                        .padding([4, 8])
                        .on_press_maybe(if entry.directory {
                            into(&entry.path).or_else(|| open(&entry.path))
                        } else {
                            open(&entry.path)
                        })
                        .into(),
                );
            }
            for _ in chunk.len()..cols {
                entries.push(
                    container(cosmic::widget::Space::new())
                        .width(Length::FillPortion(1))
                        .into(),
                );
            }
            body.push(row::with_children(entries).spacing(6).into());
        }
    }
    frame(
        column::with_children(body).spacing(4).into(),
        config,
        size[1],
    )
}

fn tile_style(p: crate::config::Palette, wide: bool) -> cosmic::theme::Button {
    let style = move |hover: bool, focused: bool| button::Style {
        background: Some(cosmic::iced::Background::Color(cosmic::iced::Color {
            a: if hover {
                0.14
            } else if wide {
                0.045
            } else {
                0.
            },
            ..if hover { p.accent } else { p.foreground }
        })),
        border_radius: 9.0.into(),
        border_color: p.accent,
        border_width: if focused { 1.5 } else { 0. },
        ..Default::default()
    };
    cosmic::theme::Button::Custom {
        active: Box::new(move |focus, _| style(false, focus)),
        hovered: Box::new(move |focus, _| style(true, focus)),
        pressed: Box::new(move |focus, _| style(true, focus)),
        disabled: Box::new(move |_| style(false, false)),
    }
}
