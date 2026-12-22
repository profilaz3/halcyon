//! Pointer edits in Home's scaled desktop. Only a drop creates a layout action.
//! A theme preview can open Looks or continue into guided setup.
use super::{Message, Page, Settings, placement, view::profiles};
use crate::{config::Config, desktop::panels::PanelDraft, drawer::Widget};
use cosmic::app::Task;
use cosmic::iced::{Point, Rectangle, mouse};
use cosmic::widget::image::Handle;

#[derive(Clone, Copy, Debug)]
pub enum Input {
    Hover(Option<Page>),
    Select(Widget),
    Grab(Widget, Point, f32),
    Motion(Point),
    Release(Option<Point>),
    Cancel,
    Theme(&'static str),
    ChooseWidgets(&'static str),
    Hold(bool),
    Close,
}

pub(super) struct Look {
    pub id: &'static str,
    pub name: String,
    pub config: Config,
    pub image: Option<Handle>,
    pub bars: Vec<PanelDraft>,
    pub window: Option<crate::desktop::appearance::Preview>,
}

#[derive(Default)]
pub(super) struct State {
    pub look: Option<Look>,
    pub selected: Option<Widget>,
    pub comparing: bool,
    pub grab: Option<Grab>,
}

#[derive(Clone, Copy)]
pub(super) struct Grab {
    pub widget: Widget,
    pub start: Option<[f32; 2]>,
    at: Point,
    scale: f32,
    moved: bool,
}

impl State {
    pub fn shown(&self) -> Option<&Look> {
        self.look.as_ref().filter(|_| !self.comparing)
    }
}

/// Hit regions are collected in paint order from the same rectangles as the
/// buttons. Keyboard and assistive activation continue to use the buttons.
pub(super) struct Map {
    pub regions: Vec<(Page, Rectangle)>,
    pub scale: f32,
    pub hover: Option<Page>,
    pub grabbed: bool,
}

impl Map {
    pub fn event(
        &self,
        event: &cosmic::iced::Event,
        cursor: mouse::Cursor,
        bounds: Rectangle,
        viewport: Rectangle,
    ) -> Option<(Input, bool)> {
        use cosmic::iced::Event;
        let at = cursor
            .position_over(bounds)
            .filter(|p| viewport.contains(*p))
            .map(|p| Point::new(p.x - bounds.x, p.y - bounds.y));
        let hit = at.and_then(|p| {
            self.regions
                .iter()
                .rev()
                .find(|(_, r)| r.contains(p))
                .map(|(page, _)| *page)
        });
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) if self.grabbed => {
                at.map(|point| (Input::Motion(point), true))
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if self.grabbed => {
                Some((Input::Release(at), true))
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let widget = super::navigation::widget_of(hit?)?;
                Some((Input::Grab(widget, at?, self.scale), true))
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if hit != self.hover => {
                Some((Input::Hover(hit), false))
            }
            Event::Mouse(mouse::Event::CursorLeft) if self.hover.is_some() => {
                Some((Input::Hover(None), false))
            }
            _ => None,
        }
    }
}

impl Settings {
    fn home_look(&self, id: &'static str) -> Option<Look> {
        use crate::desktop::profiles::{STARTER_THEMES, built_in_looks, fit_starter_glass};
        if !STARTER_THEMES.contains(&id) {
            return None;
        }
        let mut preset = built_in_looks().iter().find(|p| p.id == id)?.clone();
        // Respect a weather effect and the user's own pane links just as Apply does.
        fit_starter_glass(&mut preset, &self.config);
        let mut config = profiles::preset_config(&self.config, &preset);
        let image = profiles::bundled_name(&preset.profile)
            .filter(|_| !self.profiles.picture_missing(id))
            .and_then(profiles::bundled_handle);
        if image.is_none() {
            config.appearance.wallpaper_light = self.config.appearance.wallpaper_light;
        }
        let mut bars = Vec::new();
        for kind in crate::desktop::panels::PanelKind::ALL {
            let Some(mut draft) = self.desktop.draft(kind).cloned() else {
                continue;
            };
            let style = match kind {
                crate::desktop::panels::PanelKind::Panel => &preset.profile.panel,
                crate::desktop::panels::PanelKind::Dock => &preset.profile.dock,
            };
            if let Some(style) = style {
                if let Some(background) = &style.background {
                    draft.set_background(background.clone());
                    profiles::preview_bar_color(&mut draft, &preset.profile);
                }
                if let Some(opacity) = style.opacity {
                    draft.set_opacity_percent((opacity * 100.).round() as u8);
                }
            }
            bars.push(draft);
        }
        // Project the active variant only. A starter never switches modes.
        let window = self.system_appearance.draft().cloned().map(|mut draft| {
            use crate::desktop::appearance::{Control, Value};
            let variant = draft.active_variant();
            if let Some(values) = preset
                .profile
                .appearance
                .as_ref()
                .and_then(|a| a.variant(variant))
                .and_then(|look| look.values(variant).ok())
            {
                draft.set(Control::Variant(variant), Value::Variant(Box::new(values)));
            }
            draft.preview(variant)
        });
        Some(Look {
            id,
            name: preset.profile.name,
            config,
            image,
            bars,
            window,
        })
    }

    /// Rebuild the temporary picture from the current desktop. No look is applied.
    pub(super) fn preview_home_look(&mut self, id: Option<&'static str>) {
        self.cancel_home_grab();
        self.home_edit.look = id.and_then(|id| self.home_look(id));
    }

    pub(super) fn cancel_home_grab(&mut self) {
        if self.home_edit.grab.take().is_some() {
            self.gesture_config = None;
            let _ = self.update_placement(placement::Message::CancelDrag);
        }
        self.home_part = None;
        self.home_edit.comparing = false;
    }

    fn home_motion(&mut self, at: Point) {
        let Some(mut grab) = self.home_edit.grab else {
            return;
        };
        if !grab.moved {
            // Absorb normal jitter on clicks and touchpads, measured in UI px.
            if grab.at.distance(at) < 5. {
                return;
            }
            grab.moved = true;
            self.home_edit.grab = Some(grab);
            if self.canvas.is_some() || self.placement.dirty() || self.busy {
                self.failed("Finish your layout changes before moving a widget here.".to_owned());
                return;
            }
            // The editor grabs at the saved anchor. Translate this initial
            // press from the visible card so it follows the pointer exactly.
            let mut press = grab.at;
            if let (Some([x, y]), Some([left, top])) = (
                self.placement.widget_position(grab.widget.key()),
                grab.start,
            ) {
                press.x += (x - left) * grab.scale;
                press.y += (y - top) * grab.scale;
            }
            let _ = self.update_placement(placement::Message::Pointer(press, grab.scale));
            let _ = self.update_placement(placement::Message::Press(grab.widget.key().into()));
        }
        if self.placement.dragging() {
            let _ = self.update_placement(placement::Message::Pointer(at, grab.scale));
        }
    }

    pub(super) fn update_home(&mut self, input: Input) -> Task<Message> {
        if self.page != Page::Home || !self.search_query.trim().is_empty() {
            self.cancel_home_grab();
            return Task::none();
        }
        match input {
            Input::Hover(page) if self.home_edit.grab.is_none() => {
                self.home_part = page;
                if let Some(widget) = page.and_then(super::navigation::widget_of) {
                    self.home_edit.selected = Some(widget);
                }
            }
            Input::Select(widget) => self.home_edit.selected = Some(widget),
            Input::Grab(widget, at, scale)
                if self.home_edit.look.is_none() && scale > 0. && scale.is_finite() =>
            {
                self.home_part = Some(super::navigation::widget_page(widget));
                self.home_edit.grab = Some(Grab {
                    widget,
                    start: self
                        .placement
                        .home_position(widget.key(), &self.placement.home_offsets()),
                    at,
                    scale,
                    moved: false,
                });
            }
            Input::Motion(at) => self.home_motion(at),
            Input::Release(Some(at)) => {
                self.home_motion(at);
                let Some(grab) = self.home_edit.grab.take() else {
                    return Task::none();
                };
                self.home_part = None;
                if !grab.moved {
                    return self.handle(Message::Page(super::navigation::widget_page(grab.widget)));
                }
                if !self.placement.dragging() {
                    return Task::none();
                }
                if self.busy || !self.config.widget_visible(grab.widget) {
                    return self.update_placement(placement::Message::CancelDrag);
                }
                let task = self.update_placement(placement::Message::Save);
                if self.error {
                    self.placement.cancel();
                    self.placement.refresh(&self.config);
                }
                return task;
            }
            Input::Release(None) | Input::Cancel => self.cancel_home_grab(),
            Input::Theme(id) => {
                self.preview_home_look(Some(id));
                return cosmic::iced::widget::scrollable::snap_to(
                    cosmic::widget::Id::new("settings-content"),
                    cosmic::iced::widget::scrollable::RelativeOffset {
                        x: None,
                        y: Some(0.),
                    },
                );
            }
            Input::ChooseWidgets(id) => {
                // Ignore a delayed click from an older preview. A saved setup
                // takes priority, including one created in another window.
                if self.wizard.is_some() || self.home_edit.shown().map(|look| look.id) != Some(id) {
                    return Task::none();
                }
                let pending = self.setup_kept
                    || crate::desktop::DesktopStore::from_env()
                        .is_ok_and(|store| super::wizard::Wizard::pending(&store));
                self.preview_home_look(None);
                let open = self.handle(Message::OpenWizard);
                if pending {
                    return open;
                }
                let choose = self.update_wizard(super::wizard::Message::StartWithTheme(id));
                return Task::batch([open, choose]);
            }
            Input::Hold(on) => self.home_edit.comparing = on && self.home_edit.look.is_some(),
            Input::Close => self.preview_home_look(None),
            _ => {}
        }
        Task::none()
    }
}
