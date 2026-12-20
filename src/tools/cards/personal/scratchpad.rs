use super::*;
use crate::widgets::runtime::PadEdit;

impl Pane<'_> {
    pub(super) fn scratchpad(&self) -> Card {
        let p = self.p;
        let board = &self.state.pad;
        let clips = &board.history;
        let title = || card_title("Scratchpad", p);
        if clips.private || board.dropping {
            let (symbol, status) = if clips.private {
                (
                    "system-lock-screen-symbolic",
                    "Hidden while locked or in fullscreen",
                )
            } else {
                ("list-add-symbolic", "Drop to keep a copy here")
            };
            let header = across(vec![ink_icon(symbol, 18, p.accent), title()], 8);
            return container(down(vec![header, label(status, 12., p.muted)], 6))
                .center_y(Length::Fill)
                .into();
        }
        if let Some(draft) = &board.draft {
            let editing = board.editing.is_some();
            let keep = (!draft.trim().is_empty()).then_some(Action::Pad(PadEdit::Keep));
            let input = cosmic::widget::text_input("Type a note or link", draft.clone())
                .id("scratchpad-input".into())
                .on_input(|text| Action::Pad(PadEdit::Write(text)))
                .on_submit_maybe(keep.clone().map(|action| move |_| action.clone()));
            let mut parts = vec![
                self.heading(
                    if editing { "Edit note" } else { "New note" },
                    vec![
                        press(
                            line("Cancel", 13., p.muted),
                            Some(Action::Pad(PadEdit::Cancel)),
                            "Cancel",
                        ),
                        identified(
                            chip(None, if editing { "Save" } else { "Keep" }, keep, p, true),
                            "scratchpad-keep",
                        ),
                    ],
                ),
                input.into(),
            ];
            if self.h > 104. {
                parts.push(line("Only kept in this session", 12., p.muted));
            }
            return container(down(parts, if self.h > 104. { 10 } else { 4 }))
                .center_y(Length::Fill)
                .into();
        }

        let count = clips.items.len();
        let slot = |icon, name: &'static str, action, id| {
            identified(quiet_tool(icon, name, Action::Pad(action), p.accent), id)
        };
        let add = || {
            slot(
                "list-add-symbolic",
                "New note",
                PadEdit::New,
                "scratchpad-new",
            )
        };
        let paste = || {
            slot(
                "edit-paste-symbolic",
                "Paste into Scratchpad",
                PadEdit::Paste,
                "scratchpad-paste",
            )
        };
        let status = board.problem.or(if clips.copy_failed {
            Some("Copy failed")
        } else {
            None
        });
        if count == 0 {
            let mut controls = vec![wide(title())];
            if board.receiving {
                controls.push(line("Pasting…", 12., p.muted));
            } else {
                controls.extend([add(), paste()]);
            }
            let mut body = vec![across(controls, 5), pad()];
            body.push(label(
                status.unwrap_or(if self.h > 108. {
                    "Drop text, a link or an image here."
                } else {
                    "Drop here or paste a copy."
                }),
                13.,
                if status.is_some() { warning() } else { p.muted },
            ));
            if self.h > 108. {
                body.push(line("Clears when Halcyon exits", 12., p.muted));
            }
            body.push(pad());
            return down(body, 4);
        }

        let available = self.h - 34.;
        let capacity = (available / 41.).floor().max(1.) as usize;
        let range = self.page_range(Widget::Scratchpad, count, capacity);
        let description = if board.receiving {
            "Pasting…".to_owned()
        } else if count == 1 {
            "1 item".to_owned()
        } else if capacity == 1 && range.start == 0 {
            format!("Latest of {count}")
        } else if range.start > 0 {
            format!("{}–{} of {count}", range.start + 1, range.end)
        } else {
            format!("{count} items")
        };
        let idle = line(
            status.unwrap_or(&description),
            12.,
            if status.is_some() { warning() } else { p.muted },
        );
        let mut actions = vec![];
        if !board.receiving {
            actions.extend([
                identified(
                    quiet_tool(
                        "edit-clear-all-symbolic",
                        "Clear Scratchpad",
                        Action::Pad(PadEdit::Clear),
                        p.muted,
                    ),
                    "scratchpad-clear",
                ),
                add(),
                paste(),
            ]);
        }
        if count > capacity {
            let next = if range.end == count { 0 } else { range.end };
            actions.push(identified(
                quiet_tool(
                    "go-next-symbolic",
                    "Next items",
                    Action::Page(Widget::Scratchpad, next),
                    p.accent,
                ),
                "scratchpad-next",
            ));
        }
        let mut body = vec![self.quiet_heading("Scratchpad", vec![idle], actions)];
        let h = (available / range.len() as f32).min(62.);
        let mut list = vec![];
        for i in range {
            let (id, clip) = &clips.items[i];
            list.push(self.clip_row(Widget::Scratchpad, *id, clip, i, h));
        }
        body.push(down(list, 0));
        down(body, 6)
    }
}
