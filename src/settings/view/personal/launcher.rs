use super::*;
use crate::settings::tools::personal::launch::{EditorMode, Input};
use crate::settings::view::desktop::line;
use crate::widgets::desk::{MAX_SHORTCUTS, Shortcut};

fn change(i: Input) -> Message {
    edit(Edit::Launcher(i))
}
fn glyph(item: &Shortcut) -> Element<'static, Message> {
    icon::from_name(item.icon().to_owned())
        .fallback(Some(icon::IconFallback::Names(vec![
            "application-x-executable".into(),
        ])))
        .size(22)
        .icon()
        .into()
}
fn entry(item: &Shortcut, trailing: Element<'static, Message>) -> Element<'static, Message> {
    row::with_children(vec![
        glyph(item),
        container(
            column::with_children(vec![
                line(&item.name, 14., FG),
                line(item.description(), 12., MUTED),
            ])
            .spacing(3),
        )
        .width(Length::Fill)
        .into(),
        trailing,
    ])
    .spacing(10)
    .align_y(Alignment::Center)
    .into()
}

impl Settings {
    pub(super) fn shortcut_form(&self) -> Element<'_, Message> {
        let list = &self.config.quick_launch.items;
        let editor = &self.tools.personal.launcher;
        let mut rows = vec![];
        let full = list.len() >= MAX_SHORTCUTS;
        if !full {
            rows.push(actions(vec![
                button::suggested("Add app")
                    .id("launch-apps".into())
                    .on_press(change(Input::Apps))
                    .into(),
                button::standard("Folder…")
                    .id("launch-folder".into())
                    .on_press_maybe((!editor.picking).then_some(change(Input::Folder)))
                    .into(),
                button::standard("Link or path")
                    .id("launch-link".into())
                    .on_press(change(Input::Link))
                    .into(),
            ]));
            match editor.mode {
                EditorMode::Browse => {
                    let search = text_input("Search installed apps", &editor.search)
                        .id("launch-search".into())
                        .on_input(|s| change(Input::Filter(s)))
                        .width(Length::Fill);
                    rows.push(
                        row::with_children(vec![
                            search.into(),
                            button::text("Done")
                                .id("launch-done".into())
                                .on_press(change(Input::Cancel))
                                .into(),
                        ])
                        .spacing(8)
                        .align_y(Alignment::Center)
                        .into(),
                    );
                    if let Some(apps) = &editor.apps {
                        let query = editor.search.trim().to_lowercase();
                        let available = |app: &&Shortcut| {
                            !list.iter().any(|s| s.same_destination(app))
                                && (query.is_empty()
                                    || app.name.to_lowercase().contains(&query)
                                    || app.description().to_lowercase().contains(&query))
                        };
                        let mut matches = apps.iter().filter(available).peekable();
                        if matches.peek().is_none() {
                            rows.push(label("No other matching apps", 13., MUTED));
                        }
                        for (i, app) in matches.by_ref().take(5).enumerate() {
                            let add = button::icon(icon::from_name("list-add-symbolic").size(16))
                                .name(format!("Add {}", app.name))
                                .id(format!("launch-add-{i}").into())
                                .on_press(change(Input::Add(app.clone())))
                                .into();
                            rows.push(entry(app, add));
                        }
                        if matches.peek().is_some() {
                            rows.push(label("Type a name to narrow the list.", 12., MUTED));
                        }
                    } else {
                        rows.push(label("Looking for apps…", 13., MUTED));
                    }
                }
                EditorMode::Location => {
                    rows.push(labelled(
                        "Web address or folder",
                        input(
                            "launch-address",
                            "https://example.org or ~/Documents",
                            &editor.address,
                            |s| Edit::Launcher(Input::Address(s)),
                            Edit::Launcher(Input::Save),
                        ),
                    ));
                    rows.push(labelled(
                        "Name · optional",
                        input(
                            "launch-label",
                            "Use the site or folder name",
                            &editor.label,
                            |s| Edit::Launcher(Input::Label(s)),
                            Edit::Launcher(Input::Save),
                        ),
                    ));
                    rows.push(actions(vec![
                        button::suggested("Add shortcut")
                            .id("launch-save".into())
                            .on_press_maybe(
                                (!editor.address.trim().is_empty()).then_some(change(Input::Save)),
                            )
                            .into(),
                        button::text("Cancel")
                            .on_press(change(Input::Cancel))
                            .into(),
                    ]));
                }
                EditorMode::Closed => {}
            }
        }
        rows.extend(self.editor_problem(Widget::QuickLaunch));
        if list.is_empty() {
            rows.push(label(
                "Choose up to 16 shortcuts. Only this computer will have your list.",
                13.,
                MUTED,
            ));
        } else {
            rows.push(label(
                format!("Pinned · {} of {MAX_SHORTCUTS}", list.len()),
                12.,
                MUTED,
            ));
        }
        for (i, item) in list.iter().enumerate() {
            let act = |symbol: &'static str, title: &'static str, action: Option<Input>| {
                button::icon(icon::from_name(symbol).size(16))
                    .name(format!("{title} {}", item.name))
                    .id(format!("launch-{symbol}-{i}").into())
                    .on_press_maybe(action.map(change))
                    .into()
            };
            let controls = actions(vec![
                act(
                    "go-up-symbolic",
                    "Move up",
                    (i > 0).then_some(Input::Move(item.clone(), true)),
                ),
                act(
                    "go-down-symbolic",
                    "Move down",
                    (i + 1 < list.len()).then_some(Input::Move(item.clone(), false)),
                ),
                act(
                    "window-close-symbolic",
                    "Remove",
                    Some(Input::Remove(item.clone())),
                ),
            ]);
            rows.push(entry(item, controls));
        }
        group(Some("Shortcuts"), rows)
    }
}
