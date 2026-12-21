//! Escape closes the innermost open thing in Settings, one per press: a
//! colour panel, then a font list, then an explanation, then the search.
//! Drags, the canvas and the Clock stage listen for Escape themselves while
//! they are active, so this steps aside for them.
use super::{Message, Settings, color_well};
use cosmic::app::Task;
use cosmic::iced::{Event, event::Status, keyboard, window};
use cosmic::widget::color_picker::ColorPickerUpdate;

/// The search field consumes Escape while dropping focus. Close its
/// results on that same press. Other text fields keep their normal Escape.
pub(super) fn captured_search_key(event: Event, status: Status, _: window::Id) -> Option<Message> {
    match event {
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::Escape),
            repeat: false,
            ..
        }) if status == Status::Captured => Some(Message::Escape),
        _ => None,
    }
}

/// What one Escape press closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Closes {
    ColorPanel,
    FontList,
    Explanation,
    Search,
    Sidebar,
    ProjectCommand,
    ProjectApps,
    HomeEdit,
    StyleTrial,
    VisualEditor,
}

impl Settings {
    /// True while a drag or an arrangement owns Escape.
    fn escape_owned_elsewhere(&self) -> bool {
        self.reorder.source.is_some()
            || self.devbox_reorder.source.is_some()
            || self.desktop.drag.active()
            || self.desktop.arranging()
            || self.clock_stage.dragging()
            || self.placement_active()
    }

    /// The innermost open thing, if Escape has anything to close here.
    pub(super) fn escape_closes(&self) -> Option<Closes> {
        if self.escape_owned_elsewhere() {
            None
        } else if self.color_well.is_some() {
            Some(Closes::ColorPanel)
        } else if self.font_menu.is_some() {
            Some(Closes::FontList)
        } else if self.explained.is_some_and(|(page, _)| page == self.page) {
            Some(Closes::Explanation)
        } else if self.search_open || !self.search_query.is_empty() {
            Some(Closes::Search)
        } else if self.home_edit.grab.is_some() || self.home_edit.look.is_some() {
            Some(Closes::HomeEdit)
        } else if self.sidebar_menu.is_some() {
            Some(Closes::Sidebar)
        } else if self.style_trial.is_some() {
            Some(Closes::StyleTrial)
        } else if self.page == super::Page::DesktopProfiles && self.visual.open
            && self.profiles.studio.as_ref().is_some_and(|d| !d.reviewing && d.picking.is_none()) {
            Some(Closes::VisualEditor)
        } else if self.page == super::Page::Projects && self.project_command_input.is_some() {
            Some(Closes::ProjectCommand)
        } else if self.page == super::Page::Projects && self.project_apps.is_some() {
            Some(Closes::ProjectApps)
        } else {
            None
        }
    }

    pub(super) fn escape(&mut self) -> Task<Message> {
        match self.escape_closes() {
            Some(Closes::ColorPanel) => self.handle(Message::ColorWell(
                color_well::Message::Picker(ColorPickerUpdate::Cancel),
            )),
            Some(Closes::FontList) => self.handle(Message::FontMenu(None)),
            Some(Closes::Explanation) => {
                self.explained = None;
                Task::none()
            }
            Some(Closes::Search) => {
                self.search_open = false;
                self.handle(Message::SearchSettings(String::new()))
            }
            Some(Closes::HomeEdit) => self.update_home(super::home_edit::Input::Close),
            Some(Closes::Sidebar) => self.handle(Message::CloseSidebarMenu),
            Some(Closes::VisualEditor) => self.update_visual(super::visual::Action::Close),
            Some(Closes::StyleTrial) => self.handle(Message::CompareStyle(None)),
            Some(Closes::ProjectCommand) => self.handle(Message::CancelProjectCommand),
            Some(Closes::ProjectApps) => self.handle(Message::ProjectAppsBack),
            None => Task::none(),
        }
    }
}
