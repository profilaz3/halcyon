//! Dock and panel on one page: a picture of both that stays put, and one
//! table with a column for each. What only one of them needs is on that
//! bar's own page.
use super::*;
use crate::settings::desktop::PanelStyle;
use crate::settings::navigation;

const NAMES: f32 = 116.;
const GAP: f32 = 16.;
const ROW: f32 = 32.;
/// What a dropdown keeps free before its words; the rest lines up with it.
const INDENT: u16 = 8;

fn on(kind: PanelKind, change: Edit) -> Message {
    edit(change.on(kind))
}

/// A table line: what it sets, then the dock's control and the panel's.
fn cells<'a>(
    title: Element<'a, Message>,
    controls: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut parts = vec![container(title).width(NAMES).into()];
    parts.extend(controls.into_iter().map(|control| {
        container(control)
            .width(Length::FillPortion(1))
            .align_left(Length::FillPortion(1))
            .into()
    }));
    container(
        row::with_children(parts)
            .spacing(GAP)
            .align_y(Alignment::Center),
    )
    .center_y(ROW)
    .into()
}

fn indented<'a>(control: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(control).padding([0, 0, 0, INDENT]).into()
}

/// A dropdown over `options`; a value outside them reads "Custom".
fn pick<'a, T: Clone + PartialEq + Send + Sync + 'static>(
    kind: PanelKind,
    value: &Setting<T>,
    options: Vec<(&'static str, T)>,
    change: fn(T) -> Edit,
) -> Element<'a, Message> {
    let chosen = value
        .known()
        .and_then(|value| options.iter().position(|(_, option)| option == value));
    let (names, values): (Vec<_>, Vec<_>) = options.into_iter().unzip();
    cosmic::widget::dropdown(names, chosen, move |index| {
        on(kind, change(values[index].clone()))
    })
    .placeholder("Custom")
    .into()
}

/// A slider that shows each step in the picture and saves on release.
fn slide<'a>(
    name: &'static str,
    range: std::ops::RangeInclusive<u32>,
    value: u32,
    shown: String,
    kind: PanelKind,
    change: impl Fn(u32) -> Edit + 'a,
) -> Element<'a, Message> {
    let id = format!("bars-{}-{name}", Page::of_bar(kind).title().to_lowercase());
    let control = slider(range, value, move |value| on(kind, change(value)))
        .name(format!("{} {name}", Page::of_bar(kind).title()))
        .on_release(on(kind, Edit::Apply))
        .width(Length::Fill);
    indented(
        row::with_children(vec![
            container(completed_slider(control.into(), on(kind, Edit::Apply)))
                .id(cosmic::widget::Id::new(id))
                .into(),
            container(label(shown, 13., MUTED)).width(38.).into(),
        ])
        .spacing(8)
        .align_y(Alignment::Center),
    )
}

impl Settings {
    pub(in crate::settings::view) fn bars_title(&self) -> Element<'_, Message> {
        split(
            text::title3("Dock and panel").into(),
            row::with_children(self.title_undo().into_iter().map(slot).collect::<Vec<_>>()).into(),
        )
    }

    pub(in crate::settings::view) fn bars_page(&self) -> Element<'_, Message> {
        if let Some(wait) = self.bars_unready() {
            return wait;
        }
        let drafts: Vec<&PanelDraft> = PanelKind::ALL
            .into_iter()
            .filter_map(|kind| self.desktop.draft(kind))
            .filter(|draft| draft.installed())
            .collect();
        let mut parts = self.bars_recovery();
        for kind in PanelKind::ALL {
            parts.extend(self.bar_notices(kind));
        }
        if self.islands_wanted() {
            parts.extend(self.islands_note());
        }
        if !drafts.is_empty() {
            parts.push(self.bars_table(&drafts));
        }
        let links = [
            ("Dock options", Page::DesktopDock),
            ("Panel options", Page::DesktopPanel),
            ("Activity Island", Page::ActivityIsland),
            ("Edge menu", Page::EdgeMenu),
        ]
        .map(|(title, page)| self.bars_link(title, page));
        parts.push(row::with_children(links).spacing(10).into());
        container(column::with_children(parts.into_iter().map(slot)).spacing(10))
            .id(cosmic::widget::Id::new("bars"))
            .width(Length::Fill)
            .into()
    }

    /// Whether Islands need a step before a bar shows the way it is set.
    fn islands_wanted(&self) -> bool {
        PanelKind::ALL
            .into_iter()
            .filter_map(|kind| self.desktop.draft(kind))
            .any(|draft| {
                draft
                    .islands()
                    .known()
                    .is_some_and(|islands| islands.enabled)
            })
            || matches!(
                self.panel_host(),
                host::Host::SignIn
                    | host::Host::Restoring
                    | host::Host::Switching
                    | host::Host::Failed(_)
            )
    }

    fn bars_link(&self, title: &'static str, page: Page) -> Element<'_, Message> {
        button::custom(
            row::with_children(vec![
                container(label(title, BODY, FG)).width(Length::Fill).into(),
                icon::from_name("go-next-symbolic").size(14).icon().into(),
            ])
            .align_y(Alignment::Center),
        )
        .id(cosmic::widget::Id::new(format!("bars-{}", page.key())))
        .name(title)
        .padding([8, 14])
        .width(Length::FillPortion(1))
        .class(super::super::home_picture::surface(
            false,
            self.settings_accent(),
        ))
        .on_press(Message::Page(page))
        .into()
    }

    fn bars_table(&self, drafts: &[&PanelDraft]) -> Element<'_, Message> {
        let line = |title: &'static str,
                    control: &dyn Fn(&PanelDraft) -> Element<'static, Message>|
         -> Element<'_, Message> {
            cells(
                label(title, BODY, FG),
                drafts.iter().map(|draft| control(draft)).collect(),
            )
        };
        let raw = |setting: &str| indented(kept(setting));
        let mut rows = vec![cells(
            cosmic::widget::space().into(),
            drafts
                .iter()
                .map(|draft| indented(text::heading(Page::of_bar(draft.kind()).title())))
                .collect(),
        )];
        rows.push(cells(
            label("Islands", BODY, FG),
            drafts
                .iter()
                .map(|draft| indented(self.bars_islands(draft)))
                .collect(),
        ));
        rows.push(line("Visibility", &|draft| match draft.autohide() {
            Setting::Unsupported(value) => raw(&value),
            value => pick(
                draft.kind(),
                &value,
                AutoHide::ALL
                    .into_iter()
                    .map(|mode| (mode.title(), mode))
                    .collect(),
                Edit::AutoHide,
            ),
        }));
        rows.push(line("Screen edge", &|draft| match draft.anchor() {
            Setting::Unsupported(value) => raw(&value),
            value => pick(
                draft.kind(),
                &value,
                Anchor::ALL
                    .into_iter()
                    .map(|edge| (edge.title(), edge))
                    .collect(),
                Edit::Anchor,
            ),
        }));
        rows.push(line("Size", &|draft| match draft.size() {
            Setting::Unsupported(value) => raw(&value),
            Setting::Known(size) => {
                let sizes = PanelSize::CHOICES;
                // A size of its own sits at the nearest step.
                let step = sizes
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, choice)| choice.thickness().abs_diff(size.thickness()))
                    .map_or(0, |(step, _)| step as u32);
                let shown = match &size {
                    PanelSize::Custom(px) => format!("{px} px"),
                    size => size.title(),
                };
                slide(
                    "size",
                    0..=sizes.len() as u32 - 1,
                    step,
                    shown,
                    draft.kind(),
                    move |step| Edit::Resize(sizes[step as usize].clone()),
                )
            }
        }));
        rows.push(line("See-through", &|draft| match draft.opacity() {
            Setting::Unsupported(value) => raw(&value),
            Setting::Known(opacity) => {
                let clear = 100 - (opacity * 100.).round().clamp(0., 100.) as u32;
                slide(
                    "see-through",
                    0..=100,
                    clear,
                    format!("{clear}%"),
                    draft.kind(),
                    |value| Edit::Opacity(100 - value.min(100) as u8),
                )
            }
        }));
        rows.push(line("Applets", &|draft| {
            let (id, name) = match draft.kind() {
                PanelKind::Dock => ("bars-dock-applets", "Choose dock applets"),
                PanelKind::Panel => ("bars-panel-applets", "Choose panel applets"),
            };
            indented(
                button::text("Choose…")
                    .id(cosmic::widget::Id::new(id))
                    .name(name)
                    .padding([4, 0])
                    .on_press(Message::SearchResult(navigation::bar_applets(draft.kind()))),
            )
        }));
        let mut body = Vec::new();
        for (index, row) in rows.into_iter().enumerate() {
            if index > 0 {
                body.push(separator());
            }
            body.push(row);
        }
        container(frame(
            container(column::with_children(body))
                .padding([2, 14])
                .into(),
            SURFACE,
            LINE,
            0,
        ))
        .id(cosmic::widget::Id::new("bars-table"))
        .into()
    }

    /// Off goes back to the plain shape the bar had. Without the optional
    /// panel the switch would do nothing, so it leads to its setup instead.
    fn bars_islands(&self, draft: &PanelDraft) -> Element<'_, Message> {
        let kind = draft.kind();
        match draft.islands() {
            Setting::Unsupported(value) => kept(&value),
            Setting::Known(_) if !self.desktop.islands.installation.installed() => {
                button::text("Set up…")
                    .id(cosmic::widget::Id::new(match kind {
                        PanelKind::Dock => "bars-dock-islands-setup",
                        PanelKind::Panel => "bars-panel-islands-setup",
                    }))
                    .padding([4, 0])
                    .on_press(Message::SearchResult(navigation::ISLANDS_PANEL))
                    .into()
            }
            Setting::Known(islands) => {
                let plain = if draft.extend().known() == Some(&false) {
                    PanelStyle::Compact
                } else {
                    PanelStyle::FullWidth
                };
                let title = Page::of_bar(kind).title();
                container(focus::control(
                    Some(format!("{title} Islands")),
                    Some(islands.enabled),
                    toggler(islands.enabled)
                        .on_toggle(move |enabled| {
                            on(
                                kind,
                                Edit::PanelStyle(if enabled { PanelStyle::Islands } else { plain }),
                            )
                        })
                        .into(),
                ))
                .id(cosmic::widget::Id::new(format!(
                    "bars-{}-islands",
                    title.to_lowercase()
                )))
                .into()
            }
        }
    }
}
