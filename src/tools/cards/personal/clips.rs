//! One visual language for ephemeral copies. The two histories, privacy
//! settings and actions remain independent.
use super::*;
use crate::widgets::runtime::PadEdit;

impl Pane<'_> {
    pub(super) fn clip_row(
        &self,
        widget: Widget,
        id: u64,
        clip: &clipboard::Clip,
        index: usize,
        h: f32,
    ) -> Card {
        let p = self.p;
        let pad = widget == Widget::Scratchpad;
        let (show, last, key, copy, remove) = if pad {
            (
                self.config.scratchpad.show_preview,
                self.state.pad.history.copied,
                "scratchpad",
                Action::Pad(PadEdit::Copy(id)),
                Action::Pad(PadEdit::Forget(id)),
            )
        } else {
            (
                self.config.clipboard.show_preview,
                self.state.clips.copied,
                "clip",
                Action::Copy(id),
                Action::Remove(id),
            )
        };
        let copied = last == Some(id);
        let side = (h - 6.).clamp(24., 34.);
        let contents = |active| {
            let (glyph, kind) = match clip {
                clipboard::Clip::Png { preview, .. } if show => (
                    cosmic::widget::image(preview.clone())
                        .width(side - 4.)
                        .height(side - 4.)
                        .into(),
                    "Image",
                ),
                clipboard::Clip::Png { .. } => {
                    (ink_icon("image-x-generic-symbolic", 17, p.accent), "Image")
                }
                clipboard::Clip::Text(s)
                    if s.starts_with("http://") || s.starts_with("https://") =>
                {
                    (graphs::link(p.accent), "Link")
                }
                _ => (graphs::note(p.accent), "Text"),
            };
            let glyph = if copied {
                ink_icon("emblem-ok-symbolic", 18, p.accent)
            } else if active {
                ink_icon("edit-copy-symbolic", 17, p.accent)
            } else {
                glyph
            };
            let tile = tinted(
                container(glyph).center_x(side).center_y(side).into(),
                Color {
                    a: if copied { 0.23 } else { 0.13 },
                    ..p.accent
                },
                p.accent,
                [0, 0],
                side * 0.3,
            );
            let title = if show {
                clip.label()
            } else {
                format!("{kind} {}", index + 1)
            };
            let row = across(vec![tile, wide(line(title, 14., p.foreground))], 11);
            (container(row).center_y(h).into(), kind)
        };
        let (idle, _) = contents(false);
        let (row, kind) = contents(true);
        let copy = cosmic::widget::button::custom(row)
            .name(format!("Copy {kind} {}", index + 1))
            .padding(0)
            .width(Length::Fill)
            .class(quiet_button(p, 10.))
            .on_press(copy)
            .into();
        let mut actions = vec![wide(identified(copy, format!("{key}-copy-{id}")))];
        if pad && show && clip.editable_note().is_some() {
            actions.push(identified(
                quiet_tool(
                    "edit-symbolic",
                    "Edit note",
                    Action::Pad(PadEdit::Edit(id)),
                    p.accent,
                ),
                format!("scratchpad-edit-{id}"),
            ));
        }
        actions.push(identified(
            quiet_tool("window-close-symbolic", "Remove item", remove, p.muted),
            if pad {
                format!("scratchpad-forget-{id}")
            } else {
                format!("clip-remove-{id}")
            },
        ));
        reveal(idle, across(actions, 3))
    }
}
