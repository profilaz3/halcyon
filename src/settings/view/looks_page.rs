//! The page Settings opens on: a small live desktop, the choices that change
//! its colors beside it, and every look, widget style or layout below. All of
//! it fits the smallest window, and every choice applies at once with Undo.
use super::activate::{activate, pointed};
use super::desktop::line;
use super::home_picture::Picks;
use super::library::{link_line, pane_rows};
use super::profiles::tile_style;
use super::themes::edit;
use super::*;
use crate::desktop::profiles::{STARTER_THEMES, occasion};
use crate::desktop_theme::Family;
use crate::settings::home_edit::{Input, Tab};
use crate::settings::profiles::{Message as Edit, Selection};

/// Title bar and the paddings around the page and its title.
pub(super) const AROUND: f32 = 92.;
pub(super) const GAP: f32 = 12.;
const TILE_GAP: f32 = 8.;
pub(super) const TITLE: f32 = 36.;
const TABS: f32 = 38.;
/// A control's line: the space at its ends, its name and the gap after it.
const SIDE: f32 = 12.;
const NAME: f32 = 108.;
const BESIDE: f32 = 8.;
/// A row that only some desktops show above the picture.
pub(super) const NOTE: f32 = 40.;
/// The choice that leaves a setting to the widget style in use.
pub(super) const FROM_STYLE: &str = "From the style";

/// The fewest columns, so the largest tiles, that fit without scrolling.
fn columns(count: usize, width: f32, room: f32, aspect: f32) -> usize {
    (3..12)
        .find(|&columns| {
            let rows = count.div_ceil(columns) as f32;
            rows * (tile_width(columns, width) * aspect + TILE_GAP) - TILE_GAP <= room
        })
        .unwrap_or(12)
}

fn tile_width(columns: usize, width: f32) -> f32 {
    ((width - TILE_GAP * (columns - 1) as f32) / columns as f32).floor()
}

fn choose(id: &'static str) -> Message {
    edit(Edit::Select(Selection::Preset(id)))
}

/// One setting on a card: its search anchor, its name and its control.
pub(super) type Control<'a> = (&'static str, &'static str, Element<'a, Message>);

/// The settings of a card, one line each, with their names in one column.
pub(super) fn controls<'a>(rows: Vec<Control<'a>>, line: f32) -> Element<'a, Message> {
    pane_rows(rows.into_iter().map(|row| control_line(row, line)).collect())
}

fn control_line<'a>((id, title, control): Control<'a>, line: f32) -> Element<'a, Message> {
    container(
        row::with_children(vec![
            container(label(title, BODY, FG)).width(NAME).into(),
            container(control).align_right(Length::Fill).into(),
        ])
        .spacing(BESIDE)
        .align_y(Alignment::Center),
    )
    .id(cosmic::widget::Id::new(id))
    .padding([0., SIDE])
    .center_y(line)
    .into()
}

pub(super) fn percent<'a>(
    name: &'static str,
    range: std::ops::RangeInclusive<u8>,
    value: u8,
    save: Message,
    change: impl Fn(u8) -> Message + 'static,
) -> Element<'a, Message> {
    use cosmic::Apply;
    row::with_children(vec![
        cosmic::widget::slider(range, value, change)
        .name(name)
        .on_release(save.clone())
        .width(Length::Fill)
        .apply(|slider| super::slider_completion::completed_slider(slider.into(), save)),
        container(label(format!("{value}%"), CAPTION, MUTED))
            .align_right(40.)
            .into(),
    ])
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn appearance_link<'a>() -> Element<'a, Message> {
    title_action(Page::AppearanceMenu.title(), "looks-appearance")
        .on_press(Message::Page(Page::AppearanceMenu))
        .into()
}

fn title_bar<'a>(title: &'static str, actions: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let actions = row::with_children(actions.into_iter().map(slot))
        .spacing(6)
        .align_y(Alignment::Center);
    adaptive::title(
        container(text::title3(title)).center_y(TITLE).into(),
        container(actions).center_y(TITLE).into(),
    )
}

impl Settings {
    pub(super) fn home_page(&self) -> Element<'_, Message> {
        let width = self.content_width();
        let mut room = self.window.height - AROUND;
        room -= TITLE;
        // Rare and answered once, so the page may scroll while it is there.
        let mut parts: Vec<_> = self.crash_card().into_iter().collect();
        for note in self.looks_notes() {
            parts.push(note);
            room -= NOTE + GAP;
        }
        let height = (room * 0.4).clamp(186., 216.);
        let [w, h] = self.placement.whole_screen();
        let picture = (height * w.max(1.) / h.max(1.)).min(width * 0.5).round();
        parts.push(
            row::with_children(vec![
                container(self.home_scene(
                    height,
                    self.home_part,
                    if self.home_edit.look.is_some() {
                        Picks::Preview
                    } else {
                        Picks::Select
                    },
                ))
                .id(cosmic::widget::Id::new("home-picture"))
                .width(picture)
                .into(),
                container(self.look_controls(width - picture - GAP - 2., height))
                    .width(Length::Fill)
                    .into(),
            ])
            .spacing(GAP + 2.)
            .into(),
        );
        room -= height + GAP + TABS + GAP;
        parts.push(self.looks_tabs());
        parts.push(self.looks_grid(width, room));
        let body = column::with_children(parts.into_iter().map(slot)).spacing(GAP);
        container(activate(body.into()))
            .id(cosmic::widget::Id::new("home"))
            .width(Length::Fill)
            .into()
    }

    /// Undo beside the title; its tip names the change. It stays pressable
    /// while a write finishes: it waits its turn, and refuses if that write
    /// makes it stale.
    pub(super) fn title_undo(&self) -> Option<Element<'_, Message>> {
        let (id, name) = self.page_undo()?;
        let undo = title_action("Undo", "settings-undo")
            .on_press(Message::UndoDesktopShown(Some(id)));
        Some(super::tip::tip(undo, &format!("Undo {name}")))
    }

    /// The title of a page that shows it beside Back, where it stays while
    /// the page scrolls.
    pub(super) fn page_title(&self) -> Option<Element<'_, Message>> {
        use super::windows::store_pill;
        if self.canvas_visible() {
            return None;
        }
        if self.config.design_problem.is_some() && !self.design_safe(self.page) {
            // Appearance works without the design, so Looks still leads there.
            let actions = if self.page == Page::Home {
                vec![appearance_link()]
            } else {
                Vec::new()
            };
            return Some(self.title_row(self.page.title(), actions));
        }
        let store = match self.page {
            Page::Home => return Some(self.looks_title()),
            Page::Themes => return Some(self.themes_title()),
            Page::DesktopProfiles => return Some(self.profiles_title()),
            Page::DesktopAutomation | Page::Moments | Page::AdaptiveLooks => {
                return Some(self.automation_title());
            }
            Page::Overview => return Some(self.widgets_title()),
            Page::Builder => {
                return Some(self.title_row("Widget builder", vec![self.assisted_toggle()]));
            }
            Page::ActivityIsland => return Some(self.activity_island_title()),
            Page::EdgeMenu => return Some(self.edge_menu_title()),
            Page::DesktopWallpaper => return Some(self.wallpaper_title()),
            Page::WeatherEffects => return Some(self.weather_effects_title()),
            Page::General => return Some(self.settings_title()),
            Page::DesktopShortcuts => return Some(self.shortcuts_title()),
            Page::Changes => return Some(self.changes_title()),
            Page::PendingChanges => {
                return Some(self.title_row("Unfinished changes", Vec::new()));
            }
            Page::DesktopAppearance => self.system_appearance.store(),
            Page::DesktopDock | Page::DesktopPanel => self.desktop.store(),
            Page::DesktopIcons => self.desktop_icons.store(),
            Page::DesktopWindows => self.windows.store(),
            Page::DesktopWorkspaces => self.workspaces.store(),
            Page::DesktopWindowRules => self.window_rules.store(),
            _ => return Some(self.title_row(self.page.title(), Vec::new())),
        };
        let pill = store_pill(store, self.settings_accent());
        Some(self.title_row(self.page.title(), vec![pill]))
    }

    pub(super) fn search_title(&self) -> Element<'_, Message> {
        title_bar("Find a setting", Vec::new())
    }

    /// A page's title, its actions at the right and Undo before them.
    pub(super) fn title_row<'a>(
        &'a self,
        title: &'static str,
        actions: Vec<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        title_bar(title, self.title_undo().into_iter().chain(actions).collect())
    }

    fn looks_title(&self) -> Element<'_, Message> {
        self.title_row(
            "Pick a look",
            vec![
                title_action("Save this look", "looks-save")
                    .on_press_maybe(
                        (self.profiles.writable() && !self.native_busy)
                            .then_some(Message::HomeEdit(Input::Save)),
                    )
                    .into(),
            ],
        )
    }

    /// What needs attention before a look can show on the desktop.
    fn looks_notes(&self) -> Vec<Element<'_, Message>> {
        let mut notes = Vec::new();
        if self.offers_setup() {
            notes.push(container(self.setup_note()).center_y(NOTE).into());
        } else if self.widgets_stopped() {
            notes.push(self.stopped_note());
        }
        // Setup asks about the panel too.
        if !self.offers_setup() {
            notes.extend(
                self.islands_note()
                    .map(|note| container(note).center_y(NOTE).into()),
            );
        }
        if self.displays.outputs().len() > 1 {
            notes.push(container(self.preview_switcher()).center_y(NOTE).into());
        } else if self.preview_missing()
            && let Some((_, output)) = self.current_preview()
        {
            let note = format!(
                "Display disconnected. Previewing on {}.",
                output.display_name()
            );
            notes.push(container(label(note, BODY, MUTED)).center_y(NOTE).into());
        }
        notes.extend(self.ignored_settings_banner());
        notes
    }

    pub(super) fn stopped_note(&self) -> Element<'_, Message> {
        container(split(
            label(
                "Widgets are stopped, so changes show only here.",
                BODY,
                MUTED,
            ),
            self.start_widgets_button(),
        ))
        .center_y(NOTE)
        .into()
    }

    /// The settings most often changed on a look, then the pages with the
    /// rest, in the picture's height.
    fn look_controls(&self, width: f32, height: f32) -> Element<'_, Message> {
        const ROWS: f32 = 5.;
        let line = (height / ROWS).floor() - 1.;
        let [background, see_through, _] = self.background_controls();
        let link = |title, value: &str, page, id: &str| {
            link_line(
                title,
                value,
                Message::Page(page),
                id.into(),
                self.settings_accent(),
                line,
            )
        };
        let daily = self
            .automation
            .settings()
            .is_ok_and(|settings| settings.enabled && !settings.rules.is_empty());
        pane_rows(vec![
            control_line(self.accent_control(width), line),
            control_line(background, line),
            control_line(see_through, line),
            link(
                Page::DesktopAutomation.title(),
                if daily { "On" } else { "Off" },
                Page::DesktopAutomation,
                "looks-schedule",
            ),
            link(
                Page::AppearanceMenu.title(),
                "Corners, outline, tint",
                Page::AppearanceMenu,
                "looks-appearance",
            ),
        ])
    }

    /// The accent, for a list of controls this wide.
    pub(super) fn accent_control(&self, width: f32) -> Control<'_> {
        let room = width - 2. * SIDE - NAME - BESIDE;
        ("looks-accent", "Accent color", self.accent_dots(room))
    }

    /// What is behind the widgets' text, how much shows through it and how
    /// much of the accent it takes.
    pub(super) fn background_controls(&self) -> [Control<'_>; 3] {
        use crate::materials::Kind;
        let finish = self.material_draft.or(self.config.materials.widgets());
        let draft = &self.appearance_draft;
        let (opacity, tint) = finish.map_or((draft.opacity, draft.widget_tint), |finish| {
            (finish.opacity(), finish.tint)
        });
        let save = if finish.is_some() {
            Message::MaterialSave
        } else {
            Message::SaveAppearance
        };
        let names = std::iter::once(FROM_STYLE)
            .chain(Kind::ALL.into_iter().map(Kind::title))
            .collect::<Vec<_>>();
        let chosen = finish
            .and_then(|finish| Kind::ALL.iter().position(|kind| *kind == finish.kind))
            .map_or(0, |index| index + 1);
        [
            (
                "looks-finish",
                "Background",
                cosmic::widget::dropdown(names, Some(chosen), |index| {
                    Message::HomeEdit(Input::Finish(
                        index
                            .checked_sub(1)
                            .and_then(|index| Kind::ALL.get(index).copied()),
                    ))
                })
                .into(),
            ),
            (
                "looks-see-through",
                "See-through",
                percent("See-through", 0..=100, 100 - opacity, save.clone(), |value| {
                    Message::HomeEdit(Input::Opacity(100 - value))
                }),
            ),
            (
                "looks-tint",
                "Tint",
                percent("Tint", 0..=100, tint, save, |value| {
                    Message::HomeEdit(Input::Tint(value))
                }),
            ),
        ]
    }

    fn looks_tabs(&self) -> Element<'_, Message> {
        let tabs = segmented(
            Tab::ALL
                .into_iter()
                .map(|tab| {
                    (
                        tab.title().to_owned(),
                        self.home_edit.tab == tab,
                        Some(Message::HomeEdit(Input::Tab(tab))),
                    )
                })
                .collect(),
            self.settings_accent(),
        );
        let (name, note) = self
            .home_edit
            .pointed
            .or_else(|| self.look_in_use())
            .and_then(|id| self.look_words(id))
            .unwrap_or_else(|| {
                let hint = match self.home_edit.tab {
                    Tab::Looks => "Point at a look to see it above",
                    Tab::Styles | Tab::Layouts => "",
                };
                (String::new(), hint.into())
            });
        container(
            row::with_children(vec![
                tabs,
                cosmic::widget::space().width(Length::Fill).into(),
                line(name, BODY, FG),
                line(note, CAPTION, MUTED),
                button::text("All looks")
                    .id("home-looks".into())
                    .on_press(Message::Page(Page::DesktopProfiles))
                    .into(),
            ])
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .center_y(TABS)
        .into()
    }

    /// The tile of the open tab that matches the desktop now.
    pub(in crate::settings) fn look_in_use(&self) -> Option<&'static str> {
        match self.home_edit.tab {
            Tab::Styles => Some(
                self.config
                    .appearance
                    .family
                    .unwrap_or(Family::Soft)
                    .preset(),
            ),
            Tab::Looks | Tab::Layouts => match self.profiles.last_applied()? {
                Selection::Preset(id) => Some(id),
                _ => None,
            },
        }
    }

    fn look_words(&self, id: &'static str) -> Option<(String, String)> {
        if let Some(family) = Family::ALL.into_iter().find(|family| family.preset() == id) {
            return Some((family.title().into(), family.description().into()));
        }
        let preset = self
            .profiles
            .presets()
            .iter()
            .find(|preset| preset.id == id)?;
        let note = if self.profiles.picture_missing(id) {
            super::profiles::PICTURE_MISSING
        } else {
            occasion(id)
        };
        Some((preset.profile.name.clone(), note.into()))
    }

    fn looks_grid(&self, width: f32, room: f32) -> Element<'_, Message> {
        let ids: Vec<&'static str> = match self.home_edit.tab {
            Tab::Looks => STARTER_THEMES.to_vec(),
            Tab::Styles => Family::FEATURED
                .into_iter()
                .chain(Family::ALL.into_iter().filter(|f| f.picture().is_none()))
                .map(Family::preset)
                .collect(),
            Tab::Layouts => super::profiles::layout_ids(),
        };
        // Drawn style samples are a little taller than a screen.
        let aspect = if self.home_edit.tab == Tab::Styles {
            0.62
        } else {
            9. / 16.
        };
        let columns = columns(ids.len(), width, room, aspect);
        let tile = tile_width(columns, width);
        let current = self.look_in_use();
        let tiles = ids.into_iter().filter_map(|id| {
            self.choice_tile(id, tile, (tile * aspect).floor(), current == Some(id))
        });
        container(
            cosmic::iced::widget::Grid::with_children(tiles)
                .columns(columns)
                .height(Length::Shrink)
                .spacing(TILE_GAP),
        )
        .id(cosmic::widget::Id::new(format!(
            "looks-{}",
            self.home_edit.tab.key()
        )))
        .into()
    }

    /// A picture to choose. Its name shows beside the tabs while the pointer
    /// is on it, and the desktop above previews it when it can.
    fn choice_tile(
        &self,
        id: &'static str,
        width: f32,
        height: f32,
        current: bool,
    ) -> Option<Element<'_, Message>> {
        let (name, note) = self.look_words(id)?;
        let picture = self.choice_picture(id, width - 4., height - 4.)?;
        let tile = button::custom(picture)
            .name(name)
            .description(note)
            .selected(current)
            .id(cosmic::widget::Id::new(format!("appearance-look-{id}")))
            .padding(2)
            .width(Length::Fill)
            .class(tile_style(current, self.settings_accent()))
            .on_press(choose(id));
        Some(pointed(tile.into(), id, self.home_edit.pointed == Some(id)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_action_that_cannot_be_used_looks_dimmed() {
        use cosmic::iced::Size;
        let cosmic = cosmic::Theme::dark();
        let softer = crate::settings::window_style::softer(cosmic.cosmic());
        for theme in [softer, cosmic] {
            let mut native = crate::native_test::Native::new(Size::new(160., 40.));
            let mut brightest = |usable: bool| {
                let action = title_action("Open now", "action")
                    .on_press_maybe(usable.then_some(Message::Back));
                let frame = native.render(action.into(), &theme);
                let light = |p: &[u8]| p[..3].iter().copied().map(u16::from).sum::<u16>();
                frame.chunks(4).map(light).max().unwrap()
            };
            let (on, off) = (brightest(true), brightest(false));
            assert!(f32::from(off) < f32::from(on) * 0.8, "{on} {off}");
        }
    }
}
