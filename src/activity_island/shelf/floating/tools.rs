//! The floating shelf owns keyboard focus, file actions and the markup
//! surface. The panel only passes a selection key for the current session.
use super::super::{
    files::{self, Operation, Product},
    markup::{self, Mark, Tool},
};
use super::*;
use ::image;
use cosmic::iced::{Point, Task as UiTask};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub(crate) enum Edit {
    Open(u64),
    Back,
    Name(String),
    Rename,
    Compress,
    Extract,
    Convert(image::ImageFormat),
    Annotate,
    Loaded(u64, Result<Arc<image::RgbaImage>, String>),
    Pick(Tool),
    Color([u8; 3]),
    Cursor(Point),
    Press,
    Release,
    Undo,
    Clear,
    Save,
    Copy,
    Finished(u64, Result<Product, String>),
}

fn edit(e: Edit) -> Action {
    Action::Tools(e)
}
pub(super) struct Editor {
    item: Item,
    name: String,
    status: Option<String>,
    busy: bool,
    canvas: Option<Canvas>,
}

struct Canvas {
    source: Arc<image::RgbaImage>,
    image: widget::image::Handle,
    tool: Tool,
    color: [u8; 3],
    marks: Vec<Mark>,
    cursor: Option<[f32; 2]>,
    drag: Option<Mark>,
}

impl Canvas {
    fn handle(image: image::RgbaImage) -> widget::image::Handle {
        widget::image::Handle::from_rgba(image.width(), image.height(), image.into_raw())
    }
    fn new(source: Arc<image::RgbaImage>) -> Self {
        Self {
            image: Self::handle((*source).clone()),
            source,
            tool: Tool::Arrow,
            color: markup::COLORS[0],
            marks: Vec::new(),
            cursor: None,
            drag: None,
        }
    }
    fn redraw(&mut self) {
        let mut marks = self.marks.clone();
        marks.extend(self.drag);
        if let Ok(image) = markup::render((*self.source).clone(), &marks) {
            self.image = Self::handle(image);
        }
    }
    fn update(&mut self, action: Edit) {
        match action {
            Edit::Pick(tool) => self.tool = tool,
            Edit::Color(color) => self.color = color,
            Edit::Cursor(point) => {
                let cursor = [
                    (point.x / self.source.width() as f32).clamp(0., 1.),
                    (point.y / self.source.height() as f32).clamp(0., 1.),
                ];
                self.cursor = Some(cursor);
                if let Some(mark) = self.drag.as_mut() {
                    mark.to = cursor;
                    self.redraw();
                }
            }
            Edit::Press => {
                if let Some(at) = self.cursor
                    && self.marks.len() < markup::LIMIT
                {
                    self.drag = Some(Mark {
                        tool: self.tool,
                        from: at,
                        to: at,
                        color: self.color,
                    });
                }
            }
            Edit::Release => {
                if let Some(mark) = self.drag.take().filter(|m| m.visible()) {
                    self.marks.push(mark);
                }
                self.redraw();
            }
            Edit::Undo => {
                self.marks.pop();
                self.drag = None;
                self.redraw();
            }
            Edit::Clear => {
                self.marks.clear();
                self.drag = None;
                self.redraw();
            }
            _ => {}
        }
    }
}

/// Use the session list for authority. A second monitor may have changed
/// its order while a press or a desktop command was in flight.
async fn run(store: PathBuf, item: Item, op: Operation) -> Result<Product, String> {
    let current = change_later(Some(store.clone()), Vec::new(), Change::Refresh).await?;
    if !current.items.contains(&item) {
        return Err("File changed. Open it again from Shelf.".into());
    }
    let product = tokio::task::spawn_blocking(move || files::perform(&item, op))
        .await
        .map_err(|_| "File action stopped")??;
    if let Product::File(path) = &product {
        let add = Change::Add(vec![Target::Path(path.clone())]);
        change_later(Some(store), Vec::new(), add)
            .await
            .map_err(|_| "Saved in the source folder. Couldn’t refresh Shelf.")?;
    }
    Ok(product)
}

impl List {
    pub fn request_tools(&mut self, key: u64, annotate: bool) {
        self.request = Some((key, annotate));
    }
    pub fn requested_tools(&self) -> bool {
        self.request.is_some()
    }
    pub fn editing(&self) -> bool {
        self.editor.is_some()
    }
    pub fn back() -> Action {
        edit(Edit::Back)
    }
    pub fn tools_ready(&mut self) -> UiTask<Action> {
        if let Some((key, annotate)) = self.request.take() {
            let _ = self.tools(Edit::Open(key));
            if annotate {
                return self.tools(Edit::Annotate);
            }
        }
        UiTask::none()
    }
    pub fn tools(&mut self, action: Edit) -> UiTask<Action> {
        if let Edit::Open(key) = action {
            if self.editor.is_some() {
                return UiTask::none();
            }
            let Some(item) = self
                .items
                .iter()
                .find(|i| i.path().is_some() && i.selection() == key)
                .cloned()
            else {
                self.result = Some("File no longer available".into());
                return UiTask::none();
            };
            self.result = None;
            self.editor = Some(Editor {
                name: item.name.clone(),
                item,
                status: None,
                busy: false,
                canvas: None,
            });
            return UiTask::none();
        }
        let Some(panel) = &mut self.editor else {
            return UiTask::none();
        };
        let key = panel.item.selection();
        match action {
            Edit::Loaded(id, result) if id == key && panel.busy => {
                panel.busy = false;
                panel.status = None;
                match result {
                    Ok(image) => panel.canvas = Some(Canvas::new(image)),
                    Err(error) => panel.status = Some(error),
                }
                return UiTask::none();
            }
            Edit::Finished(id, result) if id == key && panel.busy => {
                panel.busy = false;
                match result {
                    Ok(Product::Clipboard(pixels)) => {
                        panel.status = Some("Image copied".into());
                        return cosmic::iced::clipboard::write_data(Picture(pixels));
                    }
                    Ok(Product::File(path)) => {
                        self.editor = None;
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        self.result = Some(format!("Saved {name}"));
                        return UiTask::done(Action::Refresh);
                    }
                    Err(error) => panel.status = Some(error),
                }
                return UiTask::none();
            }
            _ if panel.busy => return UiTask::none(),
            _ => {}
        }
        let operation = match action {
            Edit::Back => {
                if panel.canvas.take().is_none() {
                    self.editor = None;
                } else {
                    panel.status = None;
                }
                return UiTask::none();
            }
            Edit::Name(name) => {
                panel.name = name.chars().filter(|c| !c.is_control()).take(256).collect();
                panel.status = None;
                return UiTask::none();
            }
            Edit::Rename if panel.name != panel.item.name => Operation::Rename(panel.name.clone()),
            Edit::Compress => Operation::Compress,
            Edit::Extract => Operation::Extract,
            Edit::Convert(format) => Operation::Convert(format),
            Edit::Annotate => {
                panel.busy = true;
                panel.status = Some("Opening image…".into());
                let item = panel.item.clone();
                return UiTask::perform(
                    async move {
                        tokio::task::spawn_blocking(move || files::preview(&item))
                            .await
                            .unwrap_or_else(|_| Err("Could not open image".into()))
                    },
                    move |result| edit(Edit::Loaded(key, result)),
                );
            }
            Edit::Copy => Operation::Copy(
                panel
                    .canvas
                    .as_ref()
                    .map_or_else(Vec::new, |c| c.marks.clone()),
            ),
            Edit::Save if panel.canvas.as_ref().is_some_and(|c| !c.marks.is_empty()) => {
                Operation::Annotate(panel.canvas.as_ref().unwrap().marks.clone())
            }
            other => {
                if let Some(canvas) = &mut panel.canvas {
                    if !matches!(other, Edit::Cursor(_)) {
                        panel.status = None;
                    }
                    canvas.update(other);
                }
                return UiTask::none();
            }
        };
        panel.status = Some("Working…".into());
        panel.busy = true;
        UiTask::perform(
            run(self.store.clone(), panel.item.clone(), operation),
            move |result| edit(Edit::Finished(key, result)),
        )
    }
}

impl Editor {
    fn image(&self) -> bool {
        !self.item.folder && self.item.path().is_some_and(files::picture)
    }
    fn archive(&self) -> bool {
        !self.item.folder && self.item.path().and_then(files::archive_name).is_some()
    }
    pub(super) fn size(&self) -> [u32; 2] {
        if self.canvas.is_some() {
            [530, 523]
        } else {
            [384, 209 + if self.image() { 88 } else { 0 }]
        }
    }
    pub(super) fn view(&self, p: Palette, accent: Color) -> Element<'_, Action> {
        let action = |id: &'static str,
                      title: &'static str,
                      press: Edit,
                      primary: bool,
                      enabled: bool|
         -> Element<'static, Action> {
            widget::button::custom(
                widget::container(line(
                    title,
                    13.,
                    if !enabled || self.busy {
                        p.quiet
                    } else if primary {
                        p.on_accent(accent)
                    } else {
                        p.ink
                    },
                ))
                .center_x(Length::Shrink)
                .center_y(30.),
            )
            .id(id.into())
            .name(title)
            .padding([0, 11])
            .class(capsule_button(
                p,
                accent,
                1.,
                if primary { Role::Primary } else { Role::Quiet },
            ))
            .on_press_maybe((enabled && !self.busy).then_some(edit(press)))
            .into()
        };
        let title = widget::column([
            line(
                if self.canvas.is_some() {
                    "Annotate"
                } else {
                    "File tools"
                },
                16.,
                p.ink,
            ),
            line(self.item.name.clone(), 12., p.quiet),
        ])
        .width(Length::Fill)
        .spacing(1);
        let back =
            widget::button::icon(widget::icon::from_name("go-previous-symbolic").symbolic(true))
                .id("file-back".into())
                .name("Back")
                .icon_size(16)
                .padding(8)
                .class(capsule_button(p, accent, 1., Role::Quiet))
                .on_press_maybe((!self.busy).then_some(edit(Edit::Back)));
        let close =
            widget::button::icon(widget::icon::from_name("window-close-symbolic").symbolic(true))
                .id("file-close".into())
                .name("Close Shelf")
                .icon_size(16)
                .padding(8)
                .class(capsule_button(p, accent, 1., Role::Ghost))
                .on_press(Action::Close);
        let mut content = widget::column([widget::row([back.into(), title.into(), close.into()])
            .align_y(Alignment::Center)
            .spacing(8)
            .height(42.)
            .into()])
        .width(Length::Fill)
        .height(Length::Fill)
        .spacing(11);
        let hint;
        if let Some(c) = &self.canvas {
            let mut tools = widget::row([]).align_y(Alignment::Center).spacing(5);
            for (tool, id, name) in [
                (Tool::Arrow, "mark-arrow", "Arrow"),
                (Tool::Frame, "mark-frame", "Box"),
                (Tool::Highlight, "mark-highlight", "Highlight"),
                (Tool::Cover, "mark-cover", "Cover"),
            ] {
                tools = tools.push(action(id, name, Edit::Pick(tool), c.tool == tool, true));
            }
            tools = tools.push(widget::Space::new().width(Length::Fill));
            for (i, (color @ [r, g, b], title)) in markup::COLORS
                .into_iter()
                .zip(["Red", "Yellow", "Blue", "White"])
                .enumerate()
            {
                let border = if c.color == color {
                    p.ink
                } else {
                    Color::TRANSPARENT
                };
                let dot = widget::container(widget::Space::new())
                    .width(21.)
                    .height(21.)
                    .class(box_style(Color::from_rgb8(r, g, b), border, 12.));
                tools = tools.push(
                    widget::button::custom(dot)
                        .name(title)
                        .padding(3)
                        .id(format!("mark-color-{i}").into())
                        .class(capsule_button(
                            p,
                            accent,
                            1.,
                            if c.color == color {
                                Role::Quiet
                            } else {
                                Role::Ghost
                            },
                        ))
                        .on_press(edit(Edit::Color(color))),
                );
            }
            content = content.push(tools);
            let picture = widget::image(c.image.clone())
                .width(c.source.width() as f32)
                .height(c.source.height() as f32);
            let surface = widget::mouse_area(picture)
                .interaction(mouse::Interaction::Crosshair)
                .on_move(|p| edit(Edit::Cursor(p)))
                .on_press(edit(Edit::Press))
                .on_release(edit(Edit::Release))
                .on_exit(edit(Edit::Release));
            content = content.push(
                widget::container(surface)
                    .id("mark-surface")
                    .center_x(Length::Fill)
                    .center_y(markup::HEIGHT as f32)
                    .class(box_style(p.raised, p.line, 9.)),
            );
            let has = !c.marks.is_empty();
            content = content.push(
                widget::row([
                    action("mark-undo", "Undo", Edit::Undo, false, has),
                    action("mark-clear", "Clear", Edit::Clear, false, has),
                    widget::Space::new().width(Length::Fill).into(),
                    action("mark-copy", "Copy image", Edit::Copy, false, true),
                    action("mark-save", "Save a copy", Edit::Save, true, has),
                ])
                .spacing(6)
                .align_y(Alignment::Center),
            );
            hint = if c.marks.len() >= markup::LIMIT {
                "Undo a mark to add another."
            } else {
                "Drag across the picture. Save creates a new PNG."
            };
        } else {
            let rename = self.name != self.item.name && files::valid_name(&self.name);
            let input = widget::text_input("File name", &self.name)
                .id("file-name".into())
                .style(super::super::super::entry_style(p, accent))
                .on_submit_maybe((rename && !self.busy).then_some(|_| edit(Edit::Rename)))
                .on_input(|name| edit(Edit::Name(name)));
            content = content.push(
                widget::row([
                    input.into(),
                    action("file-rename", "Rename", Edit::Rename, false, rename),
                ])
                .align_y(Alignment::Center)
                .spacing(8),
            );
            let mut actions = widget::row([action(
                "file-compress",
                "Compress",
                Edit::Compress,
                false,
                true,
            )])
            .spacing(6);
            if self.archive() {
                actions = actions.push(action(
                    "file-extract",
                    "Extract here",
                    Edit::Extract,
                    true,
                    true,
                ));
            }
            if self.image() {
                actions = actions
                    .push(action("file-copy", "Copy image", Edit::Copy, false, true))
                    .push(action("file-edit", "Annotate", Edit::Annotate, true, true));
            }
            content = content.push(actions);
            if self.image() {
                let current = self
                    .item
                    .path()
                    .and_then(|path| image::ImageFormat::from_path(path).ok());
                let mut convert = widget::row([]).spacing(6);
                for (format, id, name) in [
                    (image::ImageFormat::Png, "file-png", "PNG"),
                    (image::ImageFormat::Jpeg, "file-jpeg", "JPEG"),
                    (image::ImageFormat::WebP, "file-webp", "WebP"),
                ] {
                    if current != Some(format) {
                        convert =
                            convert.push(action(id, name, Edit::Convert(format), false, true));
                    }
                }
                content = content
                    .push(line("Convert a copy", 13., p.quiet))
                    .push(convert);
            }
            hint = if self.name != self.item.name {
                "Rename changes the original file name."
            } else if self.archive() {
                "Extract creates a new folder beside the archive."
            } else {
                "Compress creates a .tar.gz in the same folder."
            };
        }
        content = content
            .push(widget::Space::new().height(Length::Fill))
            .push(line(
                self.status.as_deref().unwrap_or(hint),
                12.,
                if self.status.is_some() {
                    accent
                } else {
                    p.quiet
                },
            ));
        widget::container(content)
            .padding(16)
            .id("float-shelf-tools")
            .width(Length::Fill)
            .height(Length::Fill)
            .class(box_style(p.surface, p.line, 20.))
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_test::Native;
    use cosmic::iced::Size;
    #[test]
    fn shelf_file_tools_and_annotation_surface_fit_their_own_windows() {
        let mut list = List::new(PathBuf::new());
        let id = window::Id::unique();
        list.items
            .push(Item::new(Target::Path("/tmp/Evening light.jpg".into())));
        let key = list.items[0].selection();
        let _ = list.tools(Edit::Open(key));
        let draw = |list: &List, name: &str, ids: &[&str]| {
            let [width, height] = list.size().map(|v| v as f32);
            let mut ui = Native::new(Size::new(width, height));
            let view = || list.view(id, IslandStyle::Dark);
            assert!(ui.duplicate_ids(view()).is_empty());
            for key in ids {
                let b = ui.bounds(view(), key);
                assert!(
                    b.width > 6.
                        && b.height > 8.
                        && b.x >= 0.
                        && b.y >= 0.
                        && b.x + b.width <= width
                        && b.y + b.height <= height,
                    "{key} {b:?}"
                );
            }
            ui.capture(view(), &cosmic::Theme::dark(), name);
        };
        draw(
            &list,
            "shelf-file-tools",
            &[
                "file-name",
                "file-rename",
                "file-compress",
                "file-edit",
                "file-copy",
                "file-png",
                "file-webp",
            ],
        );
        let image = image::open(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/wallpapers/halcyon-rose.jpg"),
        )
        .unwrap()
        .resize_to_fill(
            markup::WIDTH,
            markup::HEIGHT,
            image::imageops::FilterType::Triangle,
        )
        .into_rgba8();
        list.editor.as_mut().unwrap().busy = true;
        let _ = list.tools(Edit::Loaded(key, Ok(Arc::new(image))));
        for action in [
            Edit::Cursor(Point::new(355., 79.)),
            Edit::Press,
            Edit::Cursor(Point::new(250., 154.)),
            Edit::Release,
        ] {
            let _ = list.tools(action);
        }
        assert_eq!(
            list.editor
                .as_ref()
                .unwrap()
                .canvas
                .as_ref()
                .unwrap()
                .marks
                .len(),
            1
        );
        draw(
            &list,
            "shelf-markup",
            &[
                "mark-arrow",
                "mark-color-3",
                "mark-undo",
                "mark-save",
                "mark-surface",
            ],
        );
        let _ = list.tools(Edit::Undo);
        assert!(
            list.editor
                .as_ref()
                .unwrap()
                .canvas
                .as_ref()
                .unwrap()
                .marks
                .is_empty()
        );
        let _ = list.tools(Edit::Back);
        let _ = list.tools(Edit::Back);
        assert!(!list.editing());
    }
}
