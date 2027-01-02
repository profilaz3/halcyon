//! What every widget shows while it has nothing to list: its icon, one short
//! sentence and at most one button, in the middle of the room it has.
use super::*;

const ICON: f32 = 24.;
const SENTENCE: f32 = 14.;
const GAP: f32 = 8.;
/// A chip: one line of its text and its padding.
const BUTTON: f32 = crate::widget_style::SECONDARY * 1.25 + 10.;

/// How tall the sentence is at `width`, as drawn.
fn sentence_height(sentence: &str, width: f32) -> f32 {
    note_lines(sentence, SENTENCE, width) as f32 * SENTENCE * 1.25
}

/// The room the whole empty state takes at `width`.
pub(crate) fn height(sentence: &str, button: bool, width: f32) -> f32 {
    ICON + GAP + sentence_height(sentence, width) + if button { GAP + BUTTON } else { 0. }
}

/// The empty state of `widget` in `room`, the space inside the card. With
/// too little of it, the icon goes first, then the sentence: the button
/// alone still says what to do. A button without a message, as in a
/// preview, looks the same and does nothing.
pub(crate) fn empty<'a, M: Clone + 'a>(
    widget: Widget,
    sentence: &str,
    button: Option<(&str, Option<M>)>,
    room: [f32; 2],
    p: Palette,
) -> Element<'a, M> {
    let full = height(sentence, button.is_some(), room[0]);
    let mut parts: Vec<Element<'a, M>> = Vec::new();
    if full <= room[1] {
        parts.push(ink_icon(widget.icon(), ICON as u16, p.accent));
    }
    if button.is_none() || full - ICON - GAP <= room[1] {
        parts.push(
            text::body(sentence.to_owned())
                .size(SENTENCE)
                .line_height(1.25)
                .font(crate::widget_style::label_font(SENTENCE))
                .wrapping(advanced_text::Wrapping::WordOrGlyph)
                .align_x(Alignment::Center)
                .class(cosmic::theme::Text::Color(p.foreground))
                .into(),
        );
    }
    if let Some((title, message)) = button {
        parts.push(
            container(press(chip_face(None, title, p, true, true), message, title))
                .id(cosmic::widget::Id::new(format!("{}-action", widget.key())))
                .into(),
        );
    }
    container(
        column::with_children(parts)
            .spacing(GAP)
            .align_x(Alignment::Center),
    )
    .center_x(Length::Fill)
    .center_y(Length::Fill)
    .into()
}
