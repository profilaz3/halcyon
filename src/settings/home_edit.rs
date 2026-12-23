//! Pointer edits in Home's scaled desktop. Only a drop creates a layout action.
//! Pointing at a look shows it in the picture without changing the desktop.
use super::{Message, Page, Settings, placement, view::profiles};
use crate::{config::Config, desktop::panels::PanelDraft, drawer::Widget};
use cosmic::app::Task;
use cosmic::iced::{Point, Rectangle, mouse};
use cosmic::widget::image::Handle;

#[derive(Clone, Copy, Debug)]
pub enum Input {
    Hover(Option<Page>),
    Grab(Widget, Point, f32),
    Motion(Point),
    Release(Option<Point>),
    Cancel,
    /// The kind of tiles below the picture.
    Tab(Tab),
    /// The pointer came to this tile, or left it.
    Point(&'static str),
    Leave(&'static str),
    Finish(Option<crate::materials::Kind>),
    Opacity(u8),
    Tint(u8),
    /// Names and keeps the desktop as it is now.
    Save,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Looks,
    Styles,
    Layouts,
}
impl Tab {
    pub const ALL: [Self; 3] = [Self::Looks, Self::Styles, Self::Layouts];
    pub fn title(self) -> &'static str {
        match self {
            Self::Looks => "Looks",
            Self::Styles => "Widget styles",
            Self::Layouts => "Layouts",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::Looks => "looks",
            Self::Styles => "styles",
            Self::Layouts => "layouts",
        }
    }
}

pub(super) struct Look {
    pub id: &'static str,
    pub config: Config,
    pub image: Option<Handle>,
    pub bars: Vec<PanelDraft>,
    pub window: Option<crate::desktop::appearance::Preview>,
}

#[derive(Default)]
pub(super) struct State {
    pub tab: Tab,
    pub pointed: Option<&'static str>,
    pub look: Option<Look>,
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
            config,
            image,
            bars,
            window,
        })
    }

    /// Shows a starter look in the picture. Nothing is applied.
    pub(super) fn point_at_look(&mut self, id: Option<&'static str>) {
        self.home_edit.pointed = id;
        self.home_edit.look = id.and_then(|id| self.home_look(id));
    }

    /// A finish or its strength, sent to whatever sets the widgets' finish now.
    pub(super) fn look_surface(&mut self, input: Input) -> Message {
        use crate::materials::Target;
        use crate::settings::AppearanceControl;
        self.material_target = if self.config.materials.widgets.is_some() {
            Target::Widgets
        } else {
            Target::Shared
        };
        let finished = self.config.materials.widgets().is_some();
        match input {
            Input::Finish(kind) => Message::MaterialChoose(kind),
            Input::Opacity(value) if finished => Message::MaterialValue(true, value),
            Input::Tint(value) if finished => Message::MaterialValue(false, value),
            Input::Opacity(value) => {
                Message::AppearanceValue(AppearanceControl::Opacity, value.into())
            }
            Input::Tint(value) => Message::AppearanceValue(AppearanceControl::Tint, value.into()),
            other => Message::HomeEdit(other),
        }
    }

    pub(super) fn cancel_home_grab(&mut self) {
        if self.home_edit.grab.take().is_some() {
            self.gesture_config = None;
            let _ = self.update_placement(placement::Message::CancelDrag);
        }
        self.home_part = None;
        self.point_at_look(None);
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
            }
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
            Input::Tab(tab) => {
                self.point_at_look(None);
                self.home_edit.tab = tab;
            }
            Input::Point(id) if self.home_edit.grab.is_none() => self.point_at_look(Some(id)),
            // The next tile may have spoken first.
            Input::Leave(id) if self.home_edit.pointed == Some(id) => self.point_at_look(None),
            Input::Save => {
                let open = self.handle(Message::Page(Page::DesktopProfiles));
                let name = self.handle(Message::Profiles(super::profiles::Message::Name(Some(
                    super::profiles::NameAction::Capture,
                ))));
                return Task::batch([open, name]);
            }
            _ => {}
        }
        Task::none()
    }
}
