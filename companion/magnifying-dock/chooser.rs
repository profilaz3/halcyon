// SPDX-License-Identifier: GPL-3.0-only
//! One bounded page of windows. Cached handles and images belong to the
//! popup. Changing page or closing it invalidates the worker's weak token.
use super::*;
use cosmic::iced::widget::column;
use cosmic::iced::{
    Color,
    keyboard::{self, Key, key::Named},
    mouse::ScrollDelta,
};
use cosmic::widget::{Image, image::Handle};
use std::{ops::Range, sync::Weak, time::Duration};

type Window = ExtForeignToplevelHandleV1;

const GAP: f32 = 8.;
const PADDING: f32 = 12.;
const REFRESH: Duration = Duration::from_millis(1200);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command {
    Previous,
    Next,
    First,
    Last,
    PageBack,
    PageForward,
    Activate,
    Dismiss,
    ToggleHelp,
    Refresh,
    Scroll(f32),
}

pub fn input(event: &iced::Event) -> Option<Command> {
    use Command::*;
    match event {
        iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(key),
            modifiers,
            repeat,
            ..
        }) if modifiers.is_empty() => match key {
            Named::ArrowLeft | Named::ArrowUp => Some(Previous),
            Named::ArrowRight | Named::ArrowDown => Some(Next),
            Named::Home => Some(First),
            Named::End => Some(Last),
            Named::PageUp => Some(PageBack),
            Named::PageDown => Some(PageForward),
            Named::Enter if !repeat => Some(Activate),
            Named::Escape => Some(Dismiss),
            _ => None,
        },
        iced::Event::Mouse(iced::mouse::Event::WheelScrolled { delta }) => {
            let (x, y) = match *delta {
                ScrollDelta::Lines { x, y } => (x, y),
                ScrollDelta::Pixels { x, y } => (x / 56., y / 56.),
            };
            Some(Scroll(if x.abs() > y.abs() { x } else { -y }))
        }
        _ => None,
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Layout {
    pub columns: usize,
    pub width: f32,
    preview_height: f32,
}

impl Layout {
    fn fit((width, height): (i32, i32), horizontal: bool, total: usize) -> Self {
        let available = (width as f32 - if horizontal { 32. } else { 112. }).max(172.);
        let columns = (((available - PADDING * 2. + GAP) / (178. + GAP)) as usize)
            .clamp(1, 3)
            .min(total.max(1));
        let preferred = if columns == 1 {
            300.
        } else {
            PADDING * 2. + 224. * columns as f32 + GAP * (columns - 1) as f32
        };
        let spare = height as f32 - if horizontal { 224. } else { 152. };
        Self {
            columns,
            width: available.min(preferred),
            preview_height: spare.clamp(50., 124.),
        }
    }
}

#[derive(Debug, Clone)]
struct Selection<T> {
    windows: Vec<T>,
    selected: usize,
    columns: usize,
    scroll: f32,
}

impl<T: PartialEq> Selection<T> {
    fn page(&self) -> Range<usize> {
        // Keep the popup steady on the final partial page.
        let len = self.windows.len();
        let first =
            (self.selected / self.columns * self.columns).min(len.saturating_sub(self.columns));
        first..(first + self.columns).min(len)
    }

    fn counter(&self) -> String {
        let page = self.page();
        if page.len() > 1 {
            format!("{}–{} / {}", page.start + 1, page.end, self.windows.len())
        } else {
            format!("{} / {}", page.end, self.windows.len())
        }
    }

    fn replace(&mut self, windows: Vec<T>, columns: usize) {
        self.selected = self
            .windows
            .get(self.selected)
            .and_then(|current| windows.iter().position(|w| w == current))
            .unwrap_or_else(|| self.selected.min(windows.len().saturating_sub(1)));
        self.windows = windows;
        self.columns = columns;
    }

    fn navigate(&mut self, command: Command) {
        let len = self.windows.len();
        if len == 0 {
            return;
        }
        let command = match command {
            Command::Scroll(delta) => {
                if !delta.is_finite() || delta == 0. {
                    return;
                }
                if self.scroll.signum() != delta.signum() {
                    self.scroll = 0.;
                }
                self.scroll += delta;
                if self.scroll.abs() < 1. {
                    return;
                }
                let forward = self.scroll > 0.;
                self.scroll = 0.;
                // Passive previews have no selection outline. Every notch
                // should reveal a new page when there is one.
                if len <= self.columns {
                    return;
                }
                if forward {
                    Command::PageForward
                } else {
                    Command::PageBack
                }
            }
            other => other,
        };
        self.selected = match command {
            Command::Previous => (self.selected + len - 1) % len,
            Command::Next => (self.selected + 1) % len,
            Command::First => 0,
            Command::Last => len - 1,
            Command::PageBack => (self.page().start + len - 1) % len,
            Command::PageForward => self.page().end % len,
            _ => self.selected,
        };
    }
}

#[derive(Debug, Clone)]
pub struct Chooser {
    pub(super) passive: bool,
    show_keys: bool,
    selection: Selection<Window>,
    layout: Layout,
    epoch: Arc<()>,
    // An explicit None is a failed capture. Don't retry it on every tick.
    frames: FxHashMap<Window, Option<Handle>>,
    pending: usize,
}

impl Chooser {
    fn visible(&self) -> &[Window] {
        &self.selection.windows[self.selection.page()]
    }

    fn request(&mut self, sender: Option<&Sender<WaylandRequest>>) {
        if self.pending != 0 {
            return;
        }
        let handles: Vec<_> = self
            .visible()
            .iter()
            .filter(|w| !matches!(self.frames.get(*w), Some(None)))
            .cloned()
            .collect();
        if !handles.is_empty()
            && let Some(tx) = sender
        {
            self.pending = handles.len();
            if tx
                .send(WaylandRequest::Screencopy(
                    Arc::downgrade(&self.epoch),
                    handles,
                ))
                .is_err()
            {
                self.pending = 0;
                self.frames.clear();
            }
        }
    }

    fn reset(&mut self, sender: Option<&Sender<WaylandRequest>>) {
        self.epoch = Arc::new(());
        self.pending = 0;
        let visible = &self.selection.windows[self.selection.page()];
        self.frames.retain(|window, _| visible.contains(window));
        self.request(sender);
    }

    pub fn deliver(&mut self, epoch: Weak<()>, window: Window, image: Option<WaylandImage>) {
        if !epoch.ptr_eq(&Arc::downgrade(&self.epoch)) || !self.visible().contains(&window) {
            return;
        }
        self.pending = self.pending.saturating_sub(1);
        self.frames.insert(
            window,
            image.map(|i| Handle::from_rgba(i.width, i.height, i.img)),
        );
    }
}

impl CosmicAppList {
    fn output_size(&self) -> (i32, i32) {
        self.output_list
            .values()
            .find(|info| info.name.as_ref() == Some(&self.core.applet.output_name))
            .and_then(|info| info.logical_size)
            .or_else(|| match self.output_list.len() {
                1 => self.output_list.values().next()?.logical_size,
                _ => None,
            })
            .unwrap_or((600, 480))
    }

    pub(super) fn menu_limits(&self) -> Limits {
        let (width, height) = self.output_size();
        let horizontal = self.core.applet.is_horizontal();
        Limits::NONE
            .min_width(1.)
            .min_height(1.)
            .max_width((width as f32 - if horizontal { 32. } else { 112. }).clamp(172., 300.))
            .max_height((height as f32 - if horizontal { 112. } else { 32. }).clamp(96., 780.))
    }

    fn chooser_windows(&self, item: u32) -> (Vec<Window>, Layout) {
        let windows: Vec<_> = self
            .pinned_list
            .iter()
            .chain(&self.active_list)
            .find(|i| i.id == item)
            .into_iter()
            .flat_map(|i| &i.toplevels)
            .filter(|info| self.is_on_current_monitor_and_workspace(info))
            .map(|info| info.foreign_toplevel.clone())
            .collect();
        let layout = Layout::fit(
            self.output_size(),
            self.core.applet.is_horizontal(),
            windows.len(),
        );
        (windows, layout)
    }

    fn chooser(&self, item: u32, passive: bool) -> Option<Chooser> {
        let (windows, layout) = self.chooser_windows(item);
        if windows.is_empty() {
            return None;
        }
        let selected = windows
            .iter()
            .position(|window| self.is_focused(window))
            .unwrap_or(0);
        let mut chooser = Chooser {
            passive,
            show_keys: false,
            selection: Selection {
                windows,
                selected,
                columns: layout.columns,
                scroll: 0.,
            },
            layout,
            epoch: Arc::new(()),
            frames: FxHashMap::default(),
            pending: 0,
        };
        chooser.request(self.wayland_sender.as_ref());
        Some(chooser)
    }

    pub(super) fn open_chooser(
        &mut self,
        item: u32,
        parent: window::Id,
        passive: bool,
    ) -> app::Task<Message> {
        if self.popup.is_some() && self.preview().is_none() {
            return self.close_popups();
        }
        let dismiss = self.dismiss_preview();
        let Some(rect) = self.rectangles.get(&item.into()).copied() else {
            return dismiss;
        };
        let Some(chooser) = self.chooser(item, passive) else {
            return dismiss;
        };
        let id = window::Id::unique();
        self.popup = Some(Popup {
            id,
            dock_item: item,
            popup_type: PopupType::ToplevelList(chooser),
        });
        dismiss.chain(cosmic::surface::surface_task(
            cosmic::surface::action::app_popup(
                |_| Default::default(),
                move |app: &mut Self| {
                    let mut settings = app
                        .core
                        .applet
                        .get_popup_settings(parent, id, None, None, None);
                    settings.grab = !passive;
                    settings.positioner.anchor_rect = iced::Rectangle::<i32> {
                        x: rect.x.round() as i32,
                        y: rect.y.round() as i32,
                        width: rect.width.round() as i32,
                        height: rect.height.round() as i32,
                    };
                    settings.positioner.size_limits = Limits::NONE
                        .min_width(1.)
                        .min_height(1.)
                        .max_width(720.)
                        .max_height(300.);
                    settings
                },
                None,
            ),
        ))
    }

    /// Reconcile actual toplevels on close, workspace changes and output updates.
    pub(super) fn sync_chooser(&mut self) -> app::Task<Message> {
        let Some(Popup {
            dock_item,
            popup_type: PopupType::ToplevelList(_),
            ..
        }) = self.popup.as_ref()
        else {
            return Task::none();
        };
        let (windows, layout) = self.chooser_windows(*dock_item);
        if windows.is_empty() {
            return self.close_popups();
        }
        if let Some(Popup {
            popup_type: PopupType::ToplevelList(chooser),
            ..
        }) = self.popup.as_mut()
        {
            let old = chooser.visible().to_vec();
            chooser.layout = layout;
            chooser.selection.replace(windows, layout.columns);
            if chooser.visible() != old {
                chooser.reset(self.wayland_sender.as_ref());
            }
        }
        Task::none()
    }

    pub(super) fn chooser_timer(&self) -> Subscription<Message> {
        if let Some(Popup {
            id,
            popup_type: PopupType::ToplevelList(chooser),
            ..
        }) = &self.popup
            && chooser.pending == 0
            && chooser.frames.values().any(Option::is_some)
        {
            return Subscription::run_with(*id, |id| {
                let id = *id;
                iced::stream::channel(1, async move |mut out| {
                    use futures::SinkExt;
                    loop {
                        tokio::time::sleep(REFRESH).await;
                        if out
                            .send(Message::Chooser(id, Command::Refresh))
                            .await
                            .is_err()
                        {
                            break;
                        }
                    }
                })
            });
        }
        Subscription::none()
    }

    pub(super) fn chooser_input(
        &mut self,
        window: window::Id,
        command: Command,
    ) -> app::Task<Message> {
        let Some(Popup {
            id,
            popup_type: PopupType::ToplevelList(chooser),
            ..
        }) = self.popup.as_mut()
        else {
            return Task::none();
        };
        if window != *id {
            return Task::none();
        }
        match command {
            Command::Dismiss => return self.close_popups(),
            Command::ToggleHelp => chooser.show_keys = !chooser.show_keys,
            Command::Activate => {
                if let Some(handle) = chooser
                    .selection
                    .windows
                    .get(chooser.selection.selected)
                    .cloned()
                {
                    return cosmic::Application::update(self, Message::Activate(handle));
                }
            }
            Command::Refresh => chooser.request(self.wayland_sender.as_ref()),
            _ => {
                let old = chooser.selection.page();
                chooser.selection.navigate(command);
                if old != chooser.selection.page() {
                    chooser.reset(self.wayland_sender.as_ref());
                }
            }
        }
        Task::none()
    }

    pub(super) fn chooser_view<'a>(
        &self,
        window: window::Id,
        chooser: &Chooser,
        desktop: &Arc<DesktopEntry>,
        windows: &[&ToplevelInfo],
    ) -> Element<'a, Message> {
        let layout = chooser.layout;
        let name = desktop
            .full_name(&self.locales)
            .filter(|s| !s.trim().is_empty())
            .map(Cow::into_owned)
            .unwrap_or_else(|| desktop.id().to_owned());
        let app_icon = |size| {
            cosmic::widget::icon(
                fde::IconSource::from_unknown(desktop.icon().unwrap_or("application-x-executable"))
                    .as_cosmic_icon(),
            )
            .size(size)
        };
        let single = Ellipsize::End(EllipsizeHeightLimit::Lines(1));
        let compact = layout.width < 280.;
        let help = chooser.show_keys && !compact;
        // Reserve the caption and its gap inside the card so toggling help
        // doesn't move the header away from the pointer on a bottom dock.
        let preview_height = layout.preview_height - if help { 27. } else { 0. };
        let mut header = row![]
            .align_y(Alignment::Center)
            .spacing(if compact { 4 } else { 8 });
        if !compact {
            header = header.push(app_icon(24));
        }
        header = header.push(
            text::heading(self.transfers.label(desktop.id(), name))
                .width(Length::Fill)
                .ellipsize(single),
        );
        if !chooser.passive && !compact {
            let keys = button::icon(from_name("input-keyboard-symbolic"))
                .padding(6)
                .on_press(Message::Chooser(window, Command::ToggleHelp));
            header = if help {
                header.push(keys.selected(true))
            } else {
                header.push(keys.tooltip(fl!("keyboard-shortcuts")))
            };
        }
        if windows.len() > layout.columns {
            header = header
                .push(
                    button::icon(from_name("go-previous-symbolic"))
                        .padding(6)
                        .tooltip(fl!("previous-windows"))
                        .on_press(Message::Chooser(window, Command::PageBack)),
                )
                .push(text::caption(chooser.selection.counter()))
                .push(
                    button::icon(from_name("go-next-symbolic"))
                        .padding(6)
                        .tooltip(fl!("next-windows"))
                        .on_press(Message::Chooser(window, Command::PageForward)),
                );
        }
        if desktop.exec().is_some()
            && (!compact || windows.len() <= layout.columns || layout.width > 206.)
        {
            let new = button::icon(from_name("list-add-symbolic"))
                .padding([6, 8])
                .on_press(new_window(desktop));
            header = if layout.width >= 440. {
                header.push(new.label(fl!("new-window")))
            } else {
                header.push(new.tooltip(fl!("new-window")))
            };
        }

        let mut cards = row![].spacing(GAP).width(Length::Fill);
        for index in chooser.selection.page() {
            let Some(info) = windows.get(index) else {
                continue;
            };
            let handle = &info.foreign_toplevel;
            let title = if info.title.trim().is_empty() {
                fl!("unnamed-window", number = (index + 1).to_string())
            } else {
                info.title.clone()
            };
            let selected = index == chooser.selection.selected && !chooser.passive;
            let active = info.state.contains(&State::Activated);
            let preview: Element<_> = match chooser.frames.get(handle) {
                Some(Some(frame)) => Image::new(frame.clone())
                    .border_radius(6.)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into(),
                _ => app_icon(44).into(),
            };
            let show = Message::Activate(handle.clone());
            let close = Message::CloseToplevel(handle.clone());
            let image = button::custom(
                container(preview)
                    .center_x(Length::Fill)
                    .center_y(preview_height),
            )
            .width(Length::Fill)
            .padding(2)
            .class(Button::AppletMenu)
            .on_press(show.clone());
            let mut label = row![].align_y(Alignment::Center).spacing(6);
            if active {
                label = label.push(
                    container(iced::widget::Space::new().width(7).height(7)).class(
                        theme::Container::custom(|theme| container::Style {
                            background: Some(Background::Color(
                                theme.cosmic().accent_color().into(),
                            )),
                            border: Border {
                                radius: 4.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }),
                    ),
                );
            }
            let title_button = button::custom(
                label.push(
                    text::body(title.clone())
                        .ellipsize(single)
                        .width(Length::Fill),
                ),
            )
            .padding([4, 6])
            .class(Button::AppletMenu)
            .width(Length::Fill)
            .on_press(show);
            let title_button: Element<_> = if title.chars().count() > 18 {
                cosmic::widget::tooltip(
                    title_button,
                    text::caption(title)
                        .width(Length::Shrink)
                        .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(3))),
                    cosmic::widget::tooltip::Position::Top,
                )
                .class(theme::Container::Card)
                .gap(4)
                .into()
            } else {
                title_button.into()
            };
            let caption = row![
                title_button,
                button::icon(from_name("window-close-symbolic"))
                    .padding(6)
                    .tooltip(fl!("close-window"))
                    .on_press(close.clone())
            ]
            .align_y(Alignment::Center);
            let card = container(column![image, caption].spacing(4))
                .padding(5)
                .width(Length::Fill)
                .class(theme::Container::custom(move |theme| {
                    let c = theme.cosmic();
                    let color: Color = if selected {
                        c.accent_color().into()
                    } else {
                        c.primary_container_color().into()
                    };
                    container::Style {
                        background: Some(Background::Color(if selected {
                            color.scale_alpha(0.13)
                        } else {
                            color
                        })),
                        border: Border {
                            radius: c.radius_s().into(),
                            color: color.scale_alpha(0.85),
                            width: if selected { 1.5 } else { 0. },
                        },
                        ..Default::default()
                    }
                }));
            cards = cards.push(mouse_area(card).on_middle_press(close));
        }
        let mut content = column![header, cards];
        if help {
            content = content.push(
                row![
                    text::caption(fl!("keyboard-choose")),
                    horizontal_space(),
                    text::caption(fl!("keyboard-open")),
                    horizontal_space(),
                    text::caption(fl!("keyboard-cancel")),
                ]
                .padding([0, 4])
                .width(Length::Fill),
            );
        }
        self.core
            .applet
            .popup_container(content.width(layout.width).padding(PADDING).spacing(10))
            .limits(
                Limits::NONE
                    .min_width(1.)
                    .min_height(1.)
                    .max_width(layout.width)
                    .max_height(300.),
            )
            .into()
    }
}

/// Some single-instance apps implement "New Window" only as a desktop action.
pub(super) fn new_window(desktop: &Arc<DesktopEntry>) -> Message {
    let action = desktop
        .actions()
        .into_iter()
        .flatten()
        .find(|a| {
            a.eq_ignore_ascii_case("new-window")
                && desktop
                    .action_entry(a, "Exec")
                    .is_some_and(|exec| !exec.trim().is_empty())
        })
        .map(str::to_owned);
    Message::Exec(Arc::clone(desktop), action, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selection() -> Selection<i32> {
        Selection {
            windows: vec![1, 2, 3, 4, 5],
            selected: 0,
            columns: 3,
            scroll: 0.,
        }
    }

    #[test]
    fn pages_are_bounded_and_the_last_page_keeps_its_width() {
        let mut s = selection();
        assert_eq!(s.page(), 0..3);
        assert_eq!(s.counter(), "1–3 / 5");
        s.navigate(Command::PageForward);
        assert_eq!(s.counter(), "3–5 / 5");
        assert_eq!((s.selected, s.page()), (3, 2..5));
        s.navigate(Command::PageBack);
        assert_eq!(s.page(), 0..3);
        s.navigate(Command::First);
        s.navigate(Command::Previous);
        assert_eq!((s.selected, s.page()), (4, 2..5));
        s.navigate(Command::Next);
        assert_eq!((s.selected, s.page()), (0, 0..3));
    }

    #[test]
    fn preserve_the_window_not_its_index_and_clamp_on_close() {
        let mut s = selection();
        s.navigate(Command::Last);
        s.replace(vec![5, 2, 1], 2);
        assert_eq!(s.selected, 0);
        s.replace(vec![2, 1], 1);
        assert_eq!(s.windows[s.selected], 2);
        s.navigate(Command::Last);
        s.replace(vec![2], 1);
        assert_eq!(s.selected, 0);
        s.replace(vec![], 1);
        s.navigate(Command::Previous);
        assert!(s.page().is_empty());
    }

    #[test]
    fn scroll_accumulates_and_reversals_reset_momentum() {
        let mut s = selection();
        for delta in [f32::INFINITY, f32::NAN, 0.75, -0.25, 0.5] {
            s.navigate(Command::Scroll(delta));
            assert_eq!(s.selected, 0);
        }
        s.navigate(Command::Scroll(0.5));
        assert_eq!(s.page(), 2..5);
        s.navigate(Command::Scroll(-1.));
        assert_eq!(s.page(), 0..3);
        s.replace(vec![1, 2, 3], 3);
        let current = s.selected;
        s.navigate(Command::Scroll(1.));
        assert_eq!(s.selected, current);
    }

    #[test]
    fn launch_uses_the_apps_explicit_new_window_action_when_available() {
        for (exec, expected) in [
            ("Exec=studio --new", Some("New-Window")),
            ("Exec=", None),
            ("", None),
        ] {
            let desktop = DesktopEntry::from_str::<&str>(
                "/usr/share/applications/org.example.Studio.desktop",
                &format!("[Desktop Entry]\nType=Application\nName=Studio\nExec=studio\nActions=outline;New-Window;\n[Desktop Action outline]\nName=Outline\nExec=studio --outline\n[Desktop Action New-Window]\nName=New Window\n{exec}\n"),
                None,
            ).unwrap();
            let Message::Exec(_, action, None) = new_window(&Arc::new(desktop)) else {
                panic!("expected the launch action");
            };
            assert_eq!(action.as_deref(), expected);
        }
    }

    #[test]
    fn narrow_wide_and_side_docks_stay_within_the_display() {
        for horizontal in [true, false] {
            for width in [320, 480, 600, 820, 1920] {
                let fit = Layout::fit((width, 480), horizontal, 10);
                assert!(fit.width <= width as f32 - if horizontal { 32. } else { 112. });
                assert!((1..=3).contains(&fit.columns));
            }
        }
        assert_eq!(Layout::fit((1920, 1080), true, 2).columns, 2);
        assert_eq!(Layout::fit((1920, 1080), true, 12).columns, 3);
    }
}
