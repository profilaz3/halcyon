//! Shelf rows for Halcyon's own Wayland connection. Each handle offers only
//! its own item or explicit group. The session store remains authoritative.
use super::*;
pub(crate) mod tools;
use crate::activity_island::preferences::IslandStyle;
use cosmic::iced::advanced::text::{Ellipsize, EllipsizeHeightLimit, Wrapping};
use cosmic::iced::{Alignment, Border, mouse};
use std::hash::{DefaultHasher, Hash, Hasher};

pub(crate) const WIDTH: u32 = 332;
const PADDING: f32 = 12.;
const HEADER: f32 = 42.;
const SPACING: f32 = 10.;
const ITEM_HEIGHT: f32 = 50.;

#[derive(Clone, Debug)]
pub(crate) enum Action {
    Close,
    Refresh,
    Loaded(u64, Result<Changed, String>),
    Copy(usize),
    Dragging(bool),
    Tools(tools::Edit),
}

pub(crate) struct List {
    store: PathBuf,
    requested: u64,
    items: Vec<Item>,
    status: &'static str,
    pub dragging: bool,
    cancelled: u64,
    result: Option<String>,
    editor: Option<tools::Editor>,
    request: Option<(u64, bool)>,
}

impl List {
    pub fn session() -> Option<Self> {
        Shelf::session_store().map(Self::new)
    }

    pub fn new(store: PathBuf) -> Self {
        Self {
            store,
            requested: 0,
            items: Vec::new(),
            status: "Opening Shelf…",
            dragging: false,
            cancelled: 0,
            result: None,
            editor: None,
            request: None,
        }
    }

    pub fn watch(&self) -> Subscription<Action> {
        use cosmic::iced::clipboard::dnd::{DndEvent, SourceEvent};
        let store =
            crate::watch::read_only_files(vec![self.store.clone()]).map(|()| Action::Refresh);
        // The row can disappear while a transfer is in flight. Observe the
        // actual source so releasing the pointer always restores normal focus.
        let transfer = cosmic::iced::event::listen_with(|event, _, _| match event {
            cosmic::iced::Event::Dnd(DndEvent::Source(
                SourceEvent::Dropped | SourceEvent::Cancelled | SourceEvent::Finished,
            )) => Some(Action::Dragging(false)),
            _ => None,
        });
        Subscription::batch([store, transfer])
    }

    pub fn cancel_drag<M>(&mut self) -> Task<M> {
        self.dragging = false;
        // Ending the source ourselves can skip the normal Cancelled event.
        // Reset the per-row drag state so the next press is independent.
        self.cancelled += 1;
        cosmic::iced::runtime::dnd::end_dnd()
    }

    pub fn refresh(&mut self) -> impl Future<Output = Action> + use<> {
        self.requested += 1;
        let revision = self.requested;
        let work = change_later(Some(self.store.clone()), Vec::new(), Change::Refresh);
        async move { Action::Loaded(revision, work.await) }
    }

    pub fn loaded(&mut self, revision: u64, result: Result<Changed, String>) -> bool {
        if revision != self.requested {
            return false;
        }
        match result {
            Ok(changed) => {
                self.items = changed.items;
                self.status = "Shelf is empty";
            }
            Err(_) => {
                self.items.clear();
                self.status = "Couldn’t read Shelf";
            }
        }
        true
    }

    pub fn copy<M: 'static>(&self, index: usize) -> Task<M> {
        self.items.get(index).map_or_else(Task::none, |item| {
            cosmic::iced::clipboard::write_data(Files::of(item, true))
        })
    }

    fn list_height(&self) -> f32 {
        let count = self.items.len().clamp(1, VISIBLE) as f32;
        count * ITEM_HEIGHT + (count - 1.) * GAP
    }

    pub fn size(&self) -> [u32; 2] {
        self.editor.as_ref().map_or_else(|| [WIDTH, self.height()], tools::Editor::size)
    }

    pub fn height(&self) -> u32 {
        (2. * PADDING + HEADER + SPACING + self.list_height()) as u32
    }

    pub fn view(&self, id: window::Id, style: IslandStyle) -> Element<'_, Action> {
        let palette = match style {
            IslandStyle::Dark => Palette::dark(),
            IslandStyle::Theme => {
                let theme = cosmic::theme::active();
                let bg = theme.cosmic().background(false);
                Palette::on(bg.base.into(), bg.on.into())
            }
        };
        let accent = palette.readable(accent::SHELF);
        if let Some(editor) = &self.editor {
            return editor.view(palette, accent);
        }
        let title = widget::column([
            line("Shelf", 16., palette.ink),
            line(
                if self.items.is_empty() {
                    "Drop files on the island to add them"
                } else if self.dragging {
                    "Esc to cancel this drag"
                } else {
                    self.result
                        .as_deref()
                        .unwrap_or("Drag a row or copy and paste")
                },
                12.,
                palette.quiet,
            ),
        ])
        .width(Length::Fill);
        let close =
            widget::button::icon(widget::icon::from_name("window-close-symbolic").symbolic(true))
                .id("float-shelf-close".into())
                .name("Close Shelf")
                .icon_size(16)
                .padding(8)
                .class(capsule_button(palette, accent, 1., Role::Quiet))
                .on_press(Action::Close);
        let mut header = widget::row([title.into()]).spacing(8);
        // Web links have different drop semantics. Only offer a batch
        // when every item is a local file or folder.
        if self.items.len() > 1 && self.items.iter().all(|item| item.path().is_some()) {
            let handle = widget::container(
                widget::row([
                    grip(accent),
                    line(format!("Drag all ({})", self.items.len()), 12., palette.ink),
                ])
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .id("float-shelf-all")
            .padding([0, 10])
            .center_y(32.)
            .class(box_style(palette.deep(accent), Color::TRANSPARENT, 16.));
            // Changing the list invalidates a press on the old batch.
            let mut key = DefaultHasher::new();
            for item in &self.items {
                item.target.hash(&mut key);
            }
            let all = handle_source(handle.into(), &self.items, id, palette);
            header = header.push(cosmic::iced::widget::keyed_column([(
                (key.finish(), self.cancelled),
                all,
            )]));
        }
        let header = header
            .push(close)
            .padding([0, 4])
            .height(HEADER)
            .align_y(Alignment::Center);
        let body = if self.items.is_empty() {
            widget::container(line(self.status, 13., palette.quiet))
                .center_x(Length::Fill)
                .center_y(self.list_height())
                .into()
        } else {
            // Keep the press with its target if another monitor reorders the list.
            let entries = self.items.iter().enumerate().map(|(i, item)| {
                let mut key = DefaultHasher::new();
                item.target.hash(&mut key);
                (
                    (key.finish(), self.cancelled),
                    entry(i, item, id, palette, accent),
                )
            });
            let rows = cosmic::iced::widget::keyed_column(entries).spacing(GAP);
            if self.items.len() > VISIBLE {
                widget::scrollable(widget::container(rows).padding([0, 12, 0, 0]))
                    .height(self.list_height())
                    .into()
            } else {
                rows.into()
            }
        };
        widget::container(widget::column([header.into(), body]).spacing(SPACING))
            .id("float-shelf")
            .padding(PADDING)
            .width(Length::Fill)
            .height(Length::Fill)
            .class(box_style(palette.surface, palette.line, 22.))
            .into()
    }
}

fn line<'a>(value: impl Into<String>, size: f32, color: Color) -> Element<'a, Action> {
    widget::text(value.into())
        .size(size)
        .wrapping(Wrapping::None)
        .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
        .class(cosmic::theme::Text::Color(color))
        .into()
}

fn box_style(fill: Color, stroke: Color, radius: f32) -> cosmic::theme::Container<'static> {
    cosmic::theme::Container::custom(move |_| widget::container::Style {
        background: Some(fill.into()),
        border: Border {
            color: stroke,
            width: 1.,
            radius: radius.into(),
        },
        ..Default::default()
    })
}

/// Draw a grab handle even when the icon theme lacks a grip symbol.
fn grip(color: Color) -> Element<'static, Action> {
    let dots = || {
        widget::column::with_children((0..3).map(|_| {
            widget::container(widget::Space::new())
                .width(3.)
                .height(3.)
                .class(box_style(color, color, 1.5))
                .into()
        }))
        .spacing(3)
        .into()
    };
    widget::row([dots(), dots()])
        .spacing(3)
        .align_y(Alignment::Center)
        .into()
}

fn handle_source<'a>(
    handle: Element<'a, Action>,
    items: &[Item],
    id: window::Id,
    palette: Palette,
) -> Element<'a, Action> {
    drag_source(
        cosmic::iced::widget::mouse_area(handle).interaction(mouse::Interaction::Grab),
        items,
        palette,
    )
    .window(id)
    .on_start(Some(Action::Dragging(true)))
    .into()
}

fn entry(
    index: usize,
    item: &Item,
    id: window::Id,
    p: Palette,
    accent: Color,
) -> Element<'_, Action> {
    let lines = widget::column([
        line(&item.name, 13., p.ink),
        line(item.detail(), 11., p.quiet),
    ])
    .width(Length::Fill);
    let handle = widget::row([grip(p.quiet), tinted(item.icon(), 22, accent), lines.into()])
        .align_y(Alignment::Center)
        .spacing(9)
        .width(Length::Fill);
    let handle = widget::container(handle)
        .id(widget::Id::new(format!("float-shelf-item-{index}")))
        .padding([0, 4, 0, 10])
        .center_y(ITEM_HEIGHT);
    let drag = handle_source(handle.into(), std::slice::from_ref(item), id, p);
    let copy = widget::button::icon(widget::icon::from_name("edit-copy-symbolic").symbolic(true))
        .id(widget::Id::new(format!("float-shelf-copy-{index}")))
        .name(format!("Copy {}", item.name))
        .icon_size(16)
        .padding(8)
        .class(capsule_button(p, accent, 1., Role::Ghost))
        .on_press(Action::Copy(index));
    let copy = widget::tooltip(
        copy,
        widget::text("Copy").size(12),
        widget::tooltip::Position::Left,
    );
    let mut buttons = widget::row([drag, copy.into()]).align_y(Alignment::Center);
    if item.path().is_some() {
        let tools = widget::button::icon(widget::icon::from_name("view-more-symbolic").symbolic(true))
            .id(format!("float-shelf-tools-{index}").into())
            .name(format!("File tools for {}", item.name))
            .icon_size(16)
            .padding(8)
            .class(capsule_button(p, accent, 1., Role::Ghost))
            .on_press(Action::Tools(tools::Edit::Open(item.selection())));
        buttons = buttons.push(widget::tooltip(tools, widget::text("File tools").size(12), widget::tooltip::Position::Left));
    }
    widget::container(buttons)
        .padding([0, 6, 0, 0])
        .width(Length::Fill)
        .height(ITEM_HEIGHT)
        .class(box_style(p.raised, Color::TRANSPARENT, 13.))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_test::Native;
    use cosmic::iced::Size;

    #[test]
    fn floating_shelf_bounds_and_mixed_batches_follow_the_current_list() {
        let mut list = List::new(PathBuf::new());
        let id = window::Id::unique();
        list.requested = 2;
        let changed = |items| Ok(Changed { items, added: 0 });
        let files = (0..MAX_ITEMS)
            .map(|i| {
                Item::new(Target::Path(
                    format!("/tmp/Notes for project {i}.txt").into(),
                ))
            })
            .collect();
        list.loaded(2, changed(files));
        list.loaded(1, changed(Vec::new()));
        let height = list.height();
        let mut ui = Native::new(Size::new(WIDTH as f32, height as f32));
        let view = || list.view(id, IslandStyle::Dark);
        let handle = ui.bounds(view(), "float-shelf-all");
        let close = ui.bounds(view(), "float-shelf-close");
        assert!(handle.x + handle.width < close.x && close.x + close.width <= WIDTH as f32);
        let last = ui.bounds(view(), "float-shelf-item-3");
        assert!(last.y + last.height <= height as f32);
        assert!(ui.duplicate_ids(view()).is_empty());
        ui.capture(view(), &cosmic::Theme::dark(), "shelf-maximum");
        list.items[0] = Item::new(Target::Url("https://example.org/".into()));
        assert!(
            ui.try_bounds(list.view(id, IslandStyle::Theme), "float-shelf-all")
                .is_none()
        );
        list.loaded(2, changed(Vec::new()));
        assert!(list.height() < height);
        assert!(
            ui.try_bounds(list.view(id, IslandStyle::Dark), "float-shelf-item-0")
                .is_none()
        );
    }
}
