//! What a setting does, kept off the page until it is wanted.
//!
//! Text that only explains a setting shows as a tooltip while the pointer
//! rests on the setting's title, and screen readers read it with the title.
//! Show explanations puts it under every title instead. Live state never
//! goes here; it stays visible through `detail_state`.
//!
//! The view functions that draw rows are free functions with no access to
//! `Settings`, so each frame records whether explanations are shown before
//! the page is built.
use super::*;
use std::cell::Cell;

thread_local! {
    static SHOWN: Cell<bool> = const { Cell::new(true) };
}

/// Sets whether the next built page shows explanations under their titles.
/// Called once per frame before any row is built.
pub(super) fn begin(shown: bool) {
    SHOWN.set(shown);
}

/// A title with its explanation as a tooltip, or under it when the frame
/// says so.
pub(super) fn titled<'a>(title: Element<'a, Message>, description: String) -> Element<'a, Message> {
    let mut lines = Vec::with_capacity(2);
    if description.is_empty() {
        lines.push(title);
    } else if SHOWN.get() {
        lines.push(title);
        lines.push(label(description, CAPTION, MUTED));
    } else {
        lines.push(super::tip::explained(title, &description));
    }
    column::with_children(lines)
        .spacing(3)
        .width(Length::Fill)
        .into()
}
