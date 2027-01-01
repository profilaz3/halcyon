//! A larger view of the same draft. Only the originating screen has an Apply
//! action. A comparison owns neither desktop state nor a copy of the draft.
use super::home_picture::Picks;
use super::*;
use crate::settings::profiles::Selection;
use crate::settings::wizard::Step;
use cosmic::widget::image::Handle;
use cosmic::widget::responsive;
use tokio::sync::watch;

mod divider;

const OPEN: &str = "inspect-desktop";
const BACK: &str = "inspect-back";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Current,
    Compare,
    Preview,
}

#[derive(Clone, Debug)]
pub enum Action {
    Open,
    Show(Mode),
    Close,
    Picture(watch::Receiver<bool>, Option<Handle>),
}

#[derive(PartialEq, Eq)]
enum Origin {
    Setup(Step, Option<&'static str>),
    Appearance(Selection),
}

pub(in crate::settings) struct Inspection {
    origin: Origin,
    mode: Mode,
    picture: Option<Handle>,
    loading: Option<watch::Sender<bool>>,
}

fn send(action: Action) -> Message {
    Message::Inspect(action)
}

/// A direct pointer shortcut to the same, keyboard-reachable Preview button.
pub(super) fn expandable(picture: Element<'_, Message>) -> Element<'_, Message> {
    mouse_area(picture)
        .on_press(send(Action::Open))
        .interaction(cosmic::iced::mouse::Interaction::Pointer)
        .into()
}

/// Desktop pictures include the space reserved by bars. Keep both the card
/// and its glass on the same output. A signature arrangement may already
/// have translated its positions and consumed the output frame.
pub(super) fn on_display(layout: &mut crate::layout_state::Snapshot, config: &Config) {
    let heights = crate::settings::placement::stacks::project(layout, &config.widget_stacks, |w| {
        config.widget_visible(w)
    });
    if let Some(output) = layout.display.as_ref().and_then(|d| d.output.as_ref()) {
        layout.widgets.retain(|widget| {
            layout.widget_displays.get(&widget.key).map_or_else(
                || {
                    layout.widget_displays.is_empty()
                        || !config
                            .widget_monitors
                            .get(&widget.key)
                            .is_some_and(|p| p.hide_disconnected)
                },
                |assigned| assigned == output,
            )
        });
    }
    let scene = crate::layout::fit::scene(
        layout,
        |w| config.widget_visible(w),
        &heights,
        crate::layout::fit::Rule::of(config, layout.screen),
    );
    layout.widgets.retain_mut(|g| {
        if let Some(card) = scene.iter().find(|card| card.widget.key() == g.key) {
            g.position = card.at;
            g.size = card.size;
            true
        } else {
            Widget::parse(&g.key).is_none_or(|w| !config.widget_visible(w))
        }
    });
    if layout.output.is_some() {
        crate::settings::profiles::signature::Area::new(layout, [0.; 4]).preview(layout);
    }
}

pub(super) fn setup_button<'a>() -> Element<'a, Message> {
    button::custom(
        row::with_children(vec![
            icon::from_name("view-fullscreen-symbolic")
                .size(15)
                .icon()
                .into(),
            label("Preview", 13., FG),
        ])
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .id(OPEN.into())
    .class(cosmic::theme::Button::Standard)
    .name("Expand desktop preview")
    .padding([3, 10])
    .on_press(send(Action::Open))
    .into()
}

pub(super) fn actions(windows: Option<Element<'_, Message>>) -> Element<'_, Message> {
    let expand = button::icon(icon::from_name("view-fullscreen-symbolic").size(16))
        .id(OPEN.into())
        .name("Expand desktop preview")
        .on_press(send(Action::Open));
    let mut actions = Vec::from_iter(windows);
    actions.push(super::tip::tip(expand, "Expand desktop preview"));
    row::with_children(actions)
        .spacing(4)
        .align_y(Alignment::Center)
        .into()
}

impl Settings {
    fn inspection_origin(&self) -> Option<Origin> {
        if self.config.design_problem.is_some() {
            return None;
        }
        if let Some(wizard) = &self.wizard {
            return (!wizard.leaving
                && match wizard.step {
                    Step::Look => wizard.look.is_some(),
                    Step::Bars | Step::Widgets | Step::Ready | Step::Weather => true,
                    Step::Welcome | Step::Arrange | Step::Done => false,
                })
            .then_some(Origin::Setup(wizard.step, wizard.look));
        }
        match self.page {
            Page::DesktopProfiles => {
                self.profiles.preview()?;
                self.profiles.profile()?;
                Some(Origin::Appearance(self.profiles.selection().clone()))
            }
            _ => None,
        }
    }

    pub(super) fn can_inspect(&self) -> bool {
        self.inspection_origin().is_some()
    }

    fn active_inspection(&self) -> Option<&Inspection> {
        self.inspection
            .as_ref()
            .filter(|viewer| self.inspection_origin().as_ref() == Some(&viewer.origin))
    }

    pub(in crate::settings) fn inspection_active(&self) -> bool {
        self.active_inspection().is_some()
    }

    fn inspection_screen(&self) -> [f32; 2] {
        let snapshot = self.wizard.as_ref().map_or_else(
            || self.placement.preview_snapshot(),
            |wizard| wizard.preview_snapshot(),
        );
        snapshot.output.map_or(snapshot.screen, |frame| frame.size)
    }

    /// Only the enlarged view needs more detail than a gallery thumbnail.
    /// Appearance already decodes its own backdrop using the reviewed plan.
    fn load_inspection_picture(&self, viewer: &mut Inspection) -> Option<Task<Message>> {
        use crate::desktop::wallpaper::{self, BgEntry, BgSource, media::worker};
        let id = match viewer.origin {
            Origin::Setup(_, Some(id)) => id,
            _ => return None,
        };
        if self.profiles.picture_missing(id) {
            return None;
        }
        let preset = self.profiles.presets().iter().find(|p| p.id == id)?;
        let name = profiles::bundled_name(&preset.profile)?;
        let path = wallpaper::bundled_path(&self.profiles.bundled_dir(), name);
        let entry = BgEntry::new("all", BgSource::Path(path));
        // Decode once on open. Allow some headroom for resizing a small
        // window, but cap the upload at roughly 1920 × 1080 even on 4K.
        let base = crate::settings::clock_stage::backdrop_size(self.inspection_screen());
        let scale = (self.window.width / base[0] as f32)
            .min(self.window.height / base[1] as f32)
            .clamp(1.25, 2.);
        let size = base.map(|dimension| (dimension as f32 * scale).round() as u32);
        let (owner, cancel) = watch::channel(false);
        viewer.loading = Some(owner);
        Some(cosmic::task::future(async move {
            let image = worker::wallpaper(entry, size, cancel.clone())
                .await
                .map(|p| Handle::from_rgba(p.width, p.height, p.rgba));
            send(Action::Picture(cancel, image))
        }))
    }

    pub(super) fn inspected_wallpaper(&self) -> Option<&Handle> {
        self.active_inspection()?.picture.as_ref()
    }

    pub(in crate::settings) fn inspect(&mut self, action: Action) -> Task<Message> {
        match action {
            Action::Open if !self.inspection_active() => {
                if let Some(origin) = self.inspection_origin() {
                    let current = match origin {
                        Origin::Appearance(_) => self.profiles.showing_now(),
                        Origin::Setup(..) => false,
                    };
                    let mut viewer = Inspection {
                        origin,
                        mode: if current {
                            Mode::Current
                        } else {
                            Mode::Preview
                        },
                        picture: None,
                        loading: None,
                    };
                    let load = self.load_inspection_picture(&mut viewer);
                    self.inspection = Some(viewer);
                    return Task::batch(std::iter::once(Self::focus_button(BACK)).chain(load));
                }
            }
            Action::Close => {
                if self.inspection.take().is_some() {
                    return Self::focus_button(OPEN);
                }
            }
            Action::Show(mode) if self.inspection_active() => {
                if let Some(viewer) = self.inspection.as_mut() {
                    viewer.mode = mode;
                }
            }
            Action::Picture(cancel, picture) => {
                // Closing drops the only sender. Even a result queued just
                // before closing can never paint a subsequently opened look.
                if cancel.has_changed().is_ok()
                    && let Some(viewer) = self.inspection.as_mut()
                {
                    viewer.loading = None;
                    viewer.picture = picture;
                }
            }
            _ => {}
        }
        Task::none()
    }

    fn inspected_scene(&self, height: f32, current: bool) -> Element<'_, Message> {
        if let Some(wizard) = &self.wizard {
            return if current {
                self.home_scene(height, None, Picks::Current)
            } else {
                self.wizard_widget_preview(wizard, height)
            };
        }
        let Some(proposed) = self.profiles.preview() else {
            return label("Reading your desktop…", 14., MUTED);
        };
        let scene = if current {
            profiles::comparison_current(proposed, self.profiles.plan())
        } else {
            proposed.clone()
        };
        self.profile_scene(scene, height, current, false)
    }

    /// Keep the consequential caveat from the review visible at full size.
    /// Refer to the actual plan, including exclusions, instead of the cover.
    fn preview_hint(&self) -> &'static str {
        if let Some(wizard) = &self.wizard {
            if wizard
                .look
                .is_some_and(|id| self.profiles.picture_missing(id))
            {
                return "Picture unavailable · Keeping your current wallpaper";
            }
            if wizard.bars.islands
                && let Some(hint) = self.islands_preview_hint()
            {
                return hint;
            }
            if wizard
                .widgets
                .active()
                .contains(&crate::drawer::Widget::Weather)
                && wizard.city.is_none()
                && self.config.location.is_none()
            {
                return "Choose a city in the Widgets step for a local forecast";
            }
        } else {
            if self.page == Page::DesktopProfiles
                && let Some(hint) = self.look_panel_hint()
            {
                return hint;
            }
            if self.widgets_stopped() {
                return "Widgets are stopped";
            }
            if !self.config.widgets_visible {
                return "Applying a look keeps widgets hidden";
            }
        }
        "Your desktop hasn’t changed"
    }

    pub(in crate::settings) fn inspection_view(&self) -> Option<Element<'_, Message>> {
        let viewer = self.active_inspection()?;
        let mode = viewer.mode;
        let (title, windows) = match &viewer.origin {
            Origin::Setup(_, id) => {
                let name = self
                    .profiles
                    .presets()
                    .iter()
                    .find(|preset| Some(preset.id) == *id)
                    .map_or("Your setup", |p| p.profile.name.as_str());
                (name, false)
            }
            Origin::Appearance(_) => (
                self.profiles
                    .profile()
                    .map_or("Appearance", |p| p.name.as_str()),
                self.can_toggle_look_windows(),
            ),
        };
        let back = button::standard("Back")
            .leading_icon(icon::from_name("go-previous-symbolic").size(16))
            .name("Back to your choices")
            .id(BACK.into())
            .on_press(send(Action::Close));
        let mut controls = vec![
            back.into(),
            container(
                text::title4(title.to_owned())
                    .size(17)
                    .wrapping(cosmic::iced::widget::text::Wrapping::None),
            )
            .clip(true)
            .width(Length::Fill)
            .into(),
        ];
        let mut modes = Vec::new();
        for (item, name, id) in [
            (Mode::Current, "Current", "inspect-current"),
            (Mode::Compare, "Compare", "inspect-compare"),
            (Mode::Preview, "Preview", "inspect-preview"),
        ] {
            let active = item == mode;
            modes.push(
                button::custom(label(name, 14., FG))
                    .class(nav_style(active, self.settings_accent()))
                    .selected(active)
                    .name(if active {
                        format!("{name}, selected")
                    } else {
                        name.to_owned()
                    })
                    .id(id.into())
                    .padding([8, 12])
                    .on_press(send(Action::Show(item)))
                    .into(),
            );
        }
        controls.push(
            row::with_children(modes)
                .align_y(Alignment::Center)
                .spacing(4)
                .into(),
        );
        if windows {
            controls.push(self.sample_windows_button());
        }
        let bar = row::with_children(controls)
            .align_y(Alignment::Center)
            .spacing(12);
        let screen = self.inspection_screen();
        let scene = responsive(move |available| {
            let scale =
                (available.width / screen[0].max(1.)).min(available.height / screen[1].max(1.));
            let [width, height] = screen.map(|v| (scale * v).max(1.));
            let picture = match mode {
                Mode::Compare => divider::split(
                    self.inspected_scene(height, true),
                    self.inspected_scene(height, false),
                ),
                _ => self.inspected_scene(height, mode == Mode::Current),
            };
            container(container(picture).width(width).height(height).clip(true))
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .into()
        });
        let current = if self.widgets_stopped() {
            "Saved layout · Widgets are stopped"
        } else if !self.config.widgets_visible {
            "Saved layout · Widgets are hidden"
        } else {
            "Current layout"
        };
        let hint = if mode == Mode::Compare {
            row::with_children(vec![
                container(label(current, 13., MUTED))
                    .width(Length::Fill)
                    .into(),
                label("Drag the divider or use ← →", 13., MUTED),
                container(label("Preview · Sample data", 13., MUTED))
                    .width(Length::Fill)
                    .align_x(Alignment::End)
                    .into(),
            ])
            .align_y(Alignment::Center)
            .into()
        } else {
            let caption = if mode == Mode::Current {
                current
            } else {
                self.preview_hint()
            };
            container(label(format!("Sample data · {caption}"), 13., MUTED))
                .center_x(Length::Fill)
                .into()
        };
        let body = column::with_children(vec![
            bar.into(),
            container(scene)
                .id("inspect-picture")
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
            hint,
        ])
        .spacing(10)
        .padding([12, 16])
        .width(Length::Fill)
        .height(Length::Fill);
        Some(activate::activate(body.into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout_state::{DisplayState, OutputFrame, Snapshot, WidgetGeometry};

    #[test]
    fn the_preview_keeps_widgets_nobody_arranged_apart() {
        let mut config = Config::default();
        config.focus.enabled = true;
        config.storage.enabled = true;
        let widget = |key: &str| WidgetGeometry {
            key: key.into(),
            position: [490., 88.],
            size: [300., 200.],
            natural_size: None,
            natural_height: None,
            presence: None,
        };
        let mut layout = Snapshot {
            estimated: false,
            monitors: Default::default(),
            widget_displays: Default::default(),
            display: None,
            screen: [1280., 860.],
            widgets: vec![widget("focus"), widget("storage")],
            output: None,
        };
        let expected = crate::layout::free_spot(
            [490., 88.],
            [300., 200.],
            &[[490., 88., 300., 200.]],
            layout.screen,
        )
        .unwrap();
        on_display(&mut layout, &config);
        assert_eq!(layout.widgets[0].position, [490., 88.]);
        assert_eq!(layout.widgets[1].position, expected);
    }

    #[test]
    fn the_preview_moves_the_same_later_card_as_the_desktop() {
        let mut config = Config::default();
        config.enabled_widgets = vec!["clock".into(), "weather".into()];
        config.widget_positions.insert("clock".into(), [0.4, 0.4]);
        let widget = |key: &str| WidgetGeometry {
            key: key.into(),
            position: [400., 240.],
            size: [300., 120.],
            natural_size: None, natural_height: None, presence: None,
        };
        let mut layout = Snapshot {
            estimated: false,
            monitors: Default::default(),
            widget_displays: Default::default(),
            display: None,
            screen: [1280., 860.],
            widgets: vec![widget("weather"), widget("clock")],
            output: None,
        };
        let expected = crate::layout::free_spot(
            [400., 240.], [300., 120.], &[[400., 240., 300., 120.]], layout.screen,
        ).unwrap();
        on_display(&mut layout, &config);
        assert_eq!(layout.widgets[1].position, [400., 240.]);
        assert_eq!(layout.widgets[0].position, expected);
        assert_ne!(layout.widgets[0].position, layout.widgets[1].position);
    }

    #[test]
    fn an_output_origin_is_added_once_and_other_displays_stay_private() {
        let widget = |key: &str| WidgetGeometry {
            key: key.into(),
            position: [20., 10.],
            size: [300., 120.],
            natural_size: None,
            natural_height: None,
            presence: None,
        };
        let mut layout = Snapshot {
            estimated: false,
            monitors: Default::default(),
            widget_displays: [
                ("notes".into(), "side".into()),
                ("music".into(), "primary".into()),
            ]
            .into(),
            display: Some(DisplayState {
                output: Some("side".into()),
                ready: true,
                epoch: 1,
            }),
            screen: [1024., 1872.],
            widgets: vec![widget("notes"), widget("music")],
            output: Some(OutputFrame {
                size: [1080., 1920.],
                origin: [56., 48.],
            }),
        };
        for _ in 0..2 {
            on_display(&mut layout, &Config::default());
            assert_eq!(layout.screen, [1080., 1920.]);
            assert_eq!(layout.widgets.len(), 1);
            assert_eq!(layout.widgets[0].key, "notes");
            assert_eq!(layout.widgets[0].position, [76., 58.]);
        }
    }
}
