mod activate;
mod adaptive;
mod assisted;
mod automation;
mod calendar;
mod calendar_system;
mod canvas;
mod changes;
mod choices;
mod clock_gallery;
mod clock_stage;
mod color_well;
mod colors;
mod design;
mod desktop;
pub(super) use desktop::host::Host;
#[cfg(test)]
pub(in crate::settings) use desktop::{GESTURES, POPUPS_NOTE};
mod desktop_icons;
mod edge_menu;
pub(super) mod explain;
pub(super) mod focus;
mod gallery;
pub(super) mod home;
pub(super) mod home_picture;
mod icon_packs;
mod identities;
pub(super) mod inspect;
mod island;
mod layered;
mod library;
mod looks_page;
mod materials;
mod moments;
mod motion;
mod navigation;
mod pages;
mod personal;
mod preview;
mod privacy;
mod project_apps;
#[cfg(test)]
pub(super) use privacy::{USAGE_CHOICE, USAGE_SHARED};
mod page_motion;
pub(super) mod profiles;
mod rain;
mod recipes;
mod recovery;
mod reveal;
mod sample;
mod scene;
mod setup;
pub(super) mod sharing;
mod shortcuts;
mod sidebar;
pub(super) mod slider_completion;
mod support;
mod surfaces;
mod system_appearance;
mod themes;
mod tiles;
use crate::tip;
mod tools;
mod updates;
mod wallpaper;
#[cfg(test)]
mod widget_gallery;
mod widget_glass;
mod widget_page;
mod widget_status;
mod widget_text;
mod window_rules;
mod windows;
mod wizard;
mod workspaces;
mod wrap;

use super::window_style;
use super::*;
use crate::config::Palette;
pub(super) use automation::time_id as automation_time_id;
use cosmic::Apply;
use cosmic::iced::{Alignment, Background, Border, Color};
use cosmic::widget::{button, column, container, icon, mouse_area, scrollable, text, text_input};
use focus::{slider, toggler};
pub(super) use pages::AppSettingsPage;
pub(super) use slider_completion::completed_slider;
use wrap::row;

const FG: Color = Color::from_rgb(0.94, 0.93, 0.97);
const MUTED: Color = Color::from_rgb(0.65, 0.64, 0.71);
const SURFACE: Color = Color::from_rgb(0.13, 0.13, 0.16);
const BASE: Color = Color::from_rgb(0.09, 0.09, 0.115);
const LINE: Color = Color::from_rgb(0.22, 0.22, 0.27);
/// The smallest size for text that means something: hints, counts and
/// badges. Secondary text goes through this and `BODY`, never below 13 px,
/// so one place can scale them later.
pub(crate) const CAPTION: f32 = 13.;
/// Ordinary row and body text.
pub(crate) const BODY: f32 = 14.;

/// Ink for an option that can't be picked right now.
pub(super) const DIMMED: Color = Color { a: 0.35, ..MUTED };

/// One button owns both halves of a hold. An inner mouse area could take the
/// press, leaving the containing button with no release to dispatch.
fn hold_compare(
    held: bool,
    id: &'static str,
    target: &'static str,
    value: impl Fn(bool) -> Message,
) -> Element<'static, Message> {
    let label = if held { "Current desktop" } else { "Hold to compare" };
    let button = button::custom(
        container(text::body(label).size(14)).id(target).center_x(144.).center_y(32.),
    )
    .padding(0)
    .name("Compare with current desktop")
    .id(id.into())
    .class(cosmic::theme::Button::Standard)
    .on_press_down(value(true))
    // Keyboard and accessible activations have no press-down, so toggle.
    .on_press(value(!held));
    mouse_area(button).on_exit(value(false)).into()
}

pub(super) fn text_style(color: Color) -> cosmic::theme::Text {
    if color == FG {
        cosmic::theme::Text::Default
    } else if color == DIMMED {
        cosmic::theme::Text::Custom(|theme| cosmic::iced::widget::text::Style {
            color: Some(Color {
                a: 0.45,
                ..theme.cosmic().on_bg_color().into()
            }),
            ..Default::default()
        })
    } else if color == MUTED {
        cosmic::theme::Text::Custom(|theme| cosmic::iced::widget::text::Style {
            color: Some(Color {
                a: if theme.theme_type.is_high_contrast() {
                    1.
                } else {
                    0.81
                },
                ..theme.cosmic().on_bg_color().into()
            }),
            ..Default::default()
        })
    } else if color == cosmic::theme::active().cosmic().accent_text_color().into() {
        cosmic::theme::Text::Custom(|theme| cosmic::iced::widget::text::Style {
            color: Some(theme.cosmic().accent_text_color().into()),
            ..Default::default()
        })
    } else if color == desktop::WARN || color == Color::from_rgb8(245, 190, 107) {
        cosmic::theme::Text::Custom(|theme| cosmic::iced::widget::text::Style {
            color: Some(theme.cosmic().warning_text_color().into()),
            ..Default::default()
        })
    } else if color == desktop::ERROR || color == Color::from_rgb8(245, 149, 138) {
        cosmic::theme::Text::Custom(|theme| cosmic::iced::widget::text::Style {
            color: Some(theme.cosmic().destructive_text_color().into()),
            ..Default::default()
        })
    } else {
        cosmic::theme::Text::Color(color)
    }
}
fn surface_color(theme: &cosmic::Theme, color: Color) -> Color {
    if color == SURFACE {
        window_style::card(theme)
    } else if color == BASE {
        theme.cosmic().primary(theme.transparent).base.into()
    } else if color == LINE {
        theme.current_container().component.divider.into()
    } else if color == FG {
        theme.cosmic().on_bg_color().into()
    } else if color == cosmic::theme::active().cosmic().accent_text_color().into() {
        theme.cosmic().accent_text_color().into()
    } else if color == desktop::WARN {
        theme.cosmic().warning_text_color().into()
    } else if color == desktop::ERROR {
        theme.cosmic().destructive_text_color().into()
    } else {
        color
    }
}

fn label<'a>(value: impl Into<String>, size: f32, color: Color) -> Element<'a, Message> {
    let value = value.into();
    // A row title is a 14-point label in the foreground color.
    #[cfg(test)]
    if size == 14. && color == FG {
        drawn::note(&value);
    }
    value_text(value, size, color)
}

/// A live reading such as the current hex color or surface opacity.
/// The setting's name is the stable search target beside it.
fn value_text<'a>(value: impl Into<String>, size: f32, color: Color) -> Element<'a, Message> {
    text::body(value.into())
        .size(size)
        .line_height(1.25)
        .class(text_style(color))
        .into()
}
fn frame<'a>(
    content: Element<'a, Message>,
    color: Color,
    border: Color,
    padding: u16,
) -> Element<'a, Message> {
    container(column::with_children(vec![content]).width(Length::Fill))
        .width(Length::Fill)
        .padding(padding)
        .class(cosmic::theme::Container::custom(move |theme| {
            cosmic::iced::widget::container::Style {
                background: Some(Background::Color(surface_color(theme, color))),
                border: Border {
                    color: surface_color(theme, border),
                    width: if border == LINE && !theme.theme_type.is_high_contrast() {
                        0.
                    } else {
                        1.
                    },
                    radius: theme.cosmic().corner_radii.radius_s.into(),
                },
                ..Default::default()
            }
        }))
        .into()
}
/// A setting's title with its explanation behind a "?" (see [`explain`]).
/// Only for text that explains; live state goes through [`detail_state`].
fn detail<'a>(title: impl Into<String>, description: impl Into<String>) -> Element<'a, Message> {
    let title = title.into();
    let heading = label(title.clone(), 14., FG);
    explain::titled(heading, &title, description.into(), CAPTION, 3)
}
/// A title with a line under it that is always shown: current state,
/// values, warnings and the next step.
fn detail_state<'a>(title: impl Into<String>, state: impl Into<String>) -> Element<'a, Message> {
    let state = state.into();
    let mut lines = vec![label(title, BODY, FG)];
    if !state.is_empty() {
        lines.push(label(state, CAPTION, MUTED));
    }
    column::with_children(lines)
        .spacing(3)
        .width(Length::Fill)
        .into()
}
fn split<'a>(left: Element<'a, Message>, right: Element<'a, Message>) -> Element<'a, Message> {
    field(None, None, left, right)
}
/// A row with its control on the right. The control takes keyboard focus
/// when it has none of its own, and `name` is what a screen reader calls
/// it.
fn field<'a>(
    name: Option<String>,
    checked: Option<bool>,
    left: Element<'a, Message>,
    right: Element<'a, Message>,
) -> Element<'a, Message> {
    adaptive::field(left, focus::control(name, checked, right))
}
fn switch<'a>(
    title: &'static str,
    description: &'static str,
    value: bool,
    message: impl Fn(bool) -> Message + 'a,
) -> Element<'a, Message> {
    field(
        Some(title.to_owned()),
        Some(value),
        detail(title, description),
        toggler(value).on_toggle(message).into(),
    )
}
/// A switch whose scope or effect matters even with explanations off.
fn switch_state<'a>(
    title: &'static str,
    state: &'static str,
    value: bool,
    message: impl Fn(bool) -> Message + 'a,
) -> Element<'a, Message> {
    field(
        Some(title.to_owned()),
        Some(value),
        detail_state(title, state),
        toggler(value).on_toggle(message).into(),
    )
}
/// A page title with an optional, always-visible line for context or next steps.
fn heading<'a>(title: &'static str, description: &str) -> Element<'a, Message> {
    #[cfg(test)]
    drawn::note(title);
    let mut lines = vec![text::title3(title).size(28).into()];
    if !description.is_empty() {
        lines.push(label(description, 13., MUTED));
    }
    column::with_children(lines)
        .spacing(4)
        .width(Length::Fill)
        .into()
}
fn separator() -> Element<'static, Message> {
    container(text::body(""))
        .height(1)
        .width(Length::Fill)
        .class(cosmic::theme::Container::custom(|theme| {
            cosmic::iced::widget::container::Style {
                background: Some(Background::Color(surface_color(theme, LINE))),
                ..Default::default()
            }
        }))
        .into()
}
/// The row titles and headings the shared helpers drew on this thread, so a
/// test can check that search finds every one of them.
#[cfg(test)]
pub(super) mod drawn {
    use std::cell::RefCell;
    thread_local!(static TITLES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) });
    pub(in crate::settings) fn note(title: &str) {
        TITLES.with(|titles| titles.borrow_mut().push(title.to_owned()));
    }
    /// Everything noted since the last call.
    pub(in crate::settings) fn take() -> Vec<String> {
        TITLES.with(|titles| std::mem::take(&mut *titles.borrow_mut()))
    }
}
/// A titled native COSMIC list: rows separated by thin dividers, the
/// heading outside the box. Used by the grouped settings pages.
pub(super) fn group<'a>(
    title: Option<&'a str>,
    rows: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut section = cosmic::widget::settings::section::with_column(
        cosmic::widget::list_column().style(surfaces::list()).divider_padding(14),
    );
    if let Some(title) = title {
        #[cfg(test)]
        drawn::note(title);
        section = section.title(title);
    }
    section.extend(rows).into()
}
/// One labelled row of a [`group`]: title (and optional muted description)
/// left, control right.
pub(super) fn group_row<'a>(
    title: impl Into<String>,
    description: impl Into<String>,
    control: Element<'a, Message>,
) -> Element<'a, Message> {
    let title = title.into();
    // A wrapping row keeps segmented controls sized to their labels.
    field(
        Some(title.clone()),
        None,
        detail(title, description),
        row::with_children(vec![control])
            .align_y(Alignment::Center)
            .wrap()
            .into(),
    )
}
/// A [`group_row`] whose line under the title is live state, always shown.
pub(super) fn group_row_state<'a>(
    title: impl Into<String>,
    state: impl Into<String>,
    control: Element<'a, Message>,
) -> Element<'a, Message> {
    let title = title.into();
    field(
        Some(title.clone()),
        None,
        detail_state(title, state),
        row::with_children(vec![control])
            .align_y(Alignment::Center)
            .wrap()
            .into(),
    )
}
fn pill<'a>(value: impl Into<String>, color: Color) -> Element<'a, Message> {
    container(label(value, CAPTION, color))
        .padding([4, 9])
        .class(cosmic::theme::Container::custom(move |theme| {
            cosmic::iced::widget::container::Style {
                background: Some(Background::Color(Color {
                    a: 0.12,
                    ..surface_color(theme, color)
                })),
                border: Border {
                    radius: 20.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        }))
        .into()
}
/// One-of-several choice with COSMIC's selection and focus states.
pub(super) fn segmented<'a>(
    options: Vec<(String, bool, Option<Message>)>,
    accent: Color,
) -> Element<'a, Message> {
    segmented_group(options, accent, None)
}

fn segmented_group<'a>(
    options: Vec<(String, bool, Option<Message>)>,
    accent: Color,
    group_id: Option<&str>,
) -> Element<'a, Message> {
    let buttons: Vec<Element<'a, Message>> = options
        .into_iter()
        .map(|(title, selected, message)| {
            let id = match &message {
                Some(Message::DesktopEditor(crate::settings::desktop::Message::RadiusChoice(
                    radius,
                ))) => cosmic::widget::Id::new(format!("native-bar-radius-{radius}")),
                Some(Message::DesktopEditor(crate::settings::desktop::Message::Islands(
                    crate::settings::desktop::islands::Edit::Enabled(true),
                ))) => cosmic::widget::Id::new("native-islands-style"),
                Some(Message::Rain(crate::settings::rain::Edit::GlassTab(tab))) => {
                    cosmic::widget::Id::new(format!("widget-glass-tab-{tab:?}").to_lowercase())
                }
                Some(Message::Rain(crate::settings::rain::Edit::Adjust(effect))) => {
                    cosmic::widget::Id::new(format!("rain-adjusting-{effect:?}").to_lowercase())
                }
                Some(Message::Corners(step)) => {
                    cosmic::widget::Id::new(format!("corners-{}", step.key()))
                }
                Some(Message::DesktopEditor(crate::settings::desktop::Message::Background(
                    crate::desktop::panels::Background::ThemeDefault,
                ))) => cosmic::widget::Id::new("native-background-match"),
                _ => group_id.map_or_else(cosmic::widget::Id::unique, |prefix| {
                    cosmic::widget::Id::new(format!("{prefix}-{}", title.to_lowercase()))
                }),
            };
            // An option that can't be picked right now is dimmed.
            let ink = if selected {
                FG
            } else if message.is_none() {
                DIMMED
            } else {
                MUTED
            };
            let corner = choices::corner(message.as_ref());
            button::custom(choices::option(&title, ink, corner))
                .id(id)
                .name(if selected && corner.is_some() {
                    format!("{title}, selected")
                } else {
                    title
                })
                .class(nav_style(selected, accent))
                .selected(selected)
                .padding([6, if corner.is_some() { 8 } else { 12 }])
                .on_press_maybe(message)
                .into()
        })
        .collect();
    container(row::with_children(buttons).spacing(2).wrap())
        .padding(3)
        .class(cosmic::theme::Container::custom(|theme| {
            cosmic::iced::widget::container::Style {
                background: Some(Background::Color(surface_color(theme, BASE))),
                border: Border {
                    radius: 12.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        }))
        .into()
}
/// Standard COSMIC selection, hover and keyboard focus colors.
fn chip_style(on: bool, accent: Color) -> cosmic::theme::Button {
    nav_style(on, accent)
}
/// Pointer state lights one edge of a tile. Pressing flattens it into
/// the native pressed color. No timer, pointer tracking or layout shift.
fn tactile_button(
    style: impl Fn(&cosmic::Theme, bool) -> cosmic::widget::button::Style + Copy + 'static,
) -> cosmic::theme::Button {
    cosmic::theme::Button::Custom {
        active: Box::new(move |focused, theme| style(theme, focused)),
        hovered: Box::new(move |focused, theme| {
            let component = &theme.current_container().component;
            let base: Color = component.hover.into();
            let accent: Color = theme.cosmic().accent.base.into();
            let light = Color {
                r: base.r + (accent.r - base.r) * 0.13,
                g: base.g + (accent.g - base.g) * 0.13,
                b: base.b + (accent.b - base.b) * 0.13,
                ..base
            };
            let background = if theme.theme_type.is_high_contrast() {
                Background::Color(base)
            } else {
                Background::Gradient(cosmic::iced::Gradient::Linear(
                    cosmic::iced::gradient::Linear::new(1.2)
                        .add_stop(0., light)
                        .add_stop(1., base),
                ))
            };
            cosmic::widget::button::Style {
                background: Some(background),
                ..style(theme, focused)
            }
        }),
        pressed: Box::new(move |focused, theme| cosmic::widget::button::Style {
            background: Some(Background::Color(theme.current_container().component.pressed.into())),
            ..style(theme, focused)
        }),
        disabled: Box::new(move |theme| style(theme, false)),
    }
}

/// An action in a page title: plain text in COSMIC, a tinted pill in Softer.
fn title_action(title: &'static str, id: &'static str) -> cosmic::widget::Button<'static, Message> {
    button::custom(
        text::body(title).class(cosmic::theme::Text::Custom(|theme| {
            cosmic::iced::widget::text::Style {
                color: Some(theme.cosmic().accent_text_color().into()),
                ..Default::default()
            }
        })),
    )
    .name(title)
    .id(cosmic::widget::Id::new(id))
    .padding([6, 14])
    .class(tactile_button(|theme, focused| cosmic::widget::button::Style {
        background: window_style::is_softer(theme).then(|| surfaces::selected(theme)),
        border_radius: theme.cosmic().corner_radii.radius_xl.into(),
        outline_width: if focused { 2. } else { 0. },
        outline_color: theme.cosmic().accent.base.into(),
        ..Default::default()
    }))
}

pub(super) fn nav_style(selected: bool, _accent: Color) -> cosmic::theme::Button {
    tactile_button(move |theme, focused| {
        let component = &theme.current_container().component;
        cosmic::widget::button::Style {
            background: Some(if selected {
                surfaces::selected(theme)
            } else {
                Background::Color(Color::TRANSPARENT)
            }),
            border_width: if selected { 1. } else { 0. },
            border_color: if theme.theme_type.is_high_contrast() {
                component.on.into()
            } else {
                Color { a: 0.20, ..theme.cosmic().accent.base.into() }
            },
            border_radius: theme.cosmic().corner_radii.radius_s.into(),
            outline_width: if focused { 2. } else { 0. },
            outline_color: theme.cosmic().accent.base.into(),
            ..Default::default()
        }
    })
}

/// A good status, drawn in the theme's success colour.
pub(super) const HEALTHY: Color = Color::from_rgb(0.45, 0.80, 0.55);
/// A dot's colour in `theme`: the named colours take the theme's own text
/// colours, which stand out at least 3:1 from the page. A dot never says
/// anything alone; whatever shows one also says it in words.
pub(super) fn dot_color(theme: &cosmic::Theme, color: Color) -> Color {
    if color == HEALTHY {
        theme.cosmic().success_text_color().into()
    } else if color == MUTED {
        Color {
            a: 0.6,
            ..theme.cosmic().on_bg_color().into()
        }
    } else {
        surface_color(theme, color)
    }
}
/// A small filled dot.
pub(super) fn dot<'a>(color: Color, size: f32) -> Element<'a, Message> {
    container(cosmic::iced::widget::space().width(size).height(size))
        .class(cosmic::theme::Container::custom(move |theme| {
            cosmic::iced::widget::container::Style {
                background: Some(Background::Color(dot_color(theme, color))),
                border: Border {
                    radius: (size / 2.).into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        }))
        .into()
}

impl Settings {
    /// A control's title. Controls explain themselves through their label
    /// and, where needed, a one-line description; there are no help bubbles.
    fn help(
        &self,
        _key: &'static str,
        title: &'static str,
        _explanation: &'static str,
    ) -> Element<'_, Message> {
        label(title, 14., FG)
    }
    /// The one way to fold extra content away: a full-width row with a
    /// chevron; the content opens inside the same card.
    fn disclosure<'a>(
        &'a self,
        key: &'static str,
        title: &'static str,
        content: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let open = self.open_sections.contains(key);
        // One child, so the closed section adds no gap under its title.
        pages::section(vec![
            column::with_children(vec![
                button::custom(split(
                    label(title, 14., FG),
                    icon::from_name(if open {
                        "go-up-symbolic"
                    } else {
                        "go-down-symbolic"
                    })
                    .size(16)
                    .icon()
                    .into(),
                ))
                .id(cosmic::widget::Id::new(key))
                .class(nav_style(false, self.settings_accent()))
                .width(Length::Fill)
                // Same inset as the rows inside cards, so labels line up.
                .padding([4, 10])
                .on_press(Message::ToggleSection(key))
                .into(),
                reveal::reveal(
                    container(content).padding([10, 0, 0, 0]).into(),
                    open,
                    self.config.settings_animations && self.system_animations,
                ),
            ])
            .into(),
        ])
    }
    /// At the supported minimum the sidebar becomes an icon and label rail.
    pub(super) fn rail(&self) -> bool {
        self.window.width < 960.
    }
    /// Opening a submenu brings the full sidebar back even at compact widths.
    /// Only the collapsed rail needs a search field in the content pane.
    pub(super) fn collapsed_rail(&self) -> bool {
        self.rail() && self.sidebar_menu.is_none()
    }
    pub(in crate::settings) fn sidebar_width(&self) -> f32 {
        if self.rail() {
            if self.sidebar_menu.is_some() { 196. } else { 84. }
        } else {
            (self.window.width * 0.2).clamp(176., 196.)
        }
    }
    fn content_width(&self) -> f32 {
        (self.window.width - self.sidebar_width() - 40.).max(240.)
    }
    fn inspector_height(&self) -> f32 {
        (self.window.height - 200.).max(260.)
    }
    /// The tallest a picture above a page's controls may be: about a third
    /// of the window, so the first controls under it are in view even in
    /// an 820 × 600 window.
    pub(in crate::settings) fn preview_cap(&self) -> f32 {
        (self.window.height / 3.).max(160.)
    }
    fn stage_width(&self) -> f32 {
        let width = self.content_width();
        let scene = self.canvas_visible()
            || matches!(
                self.page,
                Page::Overview | Page::DesktopProfiles | Page::DesktopWallpaper
            );
        if scene && width >= 584. {
            width - (width * 0.40).clamp(248., 420.) - 16.
        } else if matches!(
            self.page,
            Page::Themes | Page::DesktopDock | Page::DesktopPanel
        ) && width >= 576.
        {
            (width - 16.) / 2.
        } else if !scene && width >= 600. {
            (width * 0.34).clamp(224., 340.)
        } else {
            width
        }
    }
    fn stage_height(&self) -> f32 {
        if self.canvas_visible()
            || matches!(
                self.page,
                Page::Overview | Page::Themes | Page::DesktopProfiles | Page::DesktopWallpaper
            )
        {
            (self.stage_width() * 0.625).clamp(180., self.inspector_height() - 48.)
        } else {
            (self.stage_width() * 0.625).clamp(130., 210.)
        }
    }
    fn inspector_layout<'a>(
        &'a self,
        stage: Element<'a, Message>,
        controls: Element<'a, Message>,
        id: &'static str,
    ) -> Element<'a, Message> {
        let pattern = match id {
            "desktop" => adaptive::Pattern::Workspace,
            "widget" | "calendar" | "dock" => adaptive::Pattern::Balanced,
            "setup" | "mix" | "package" | "canvas" | "wallpaper" => adaptive::Pattern::Scene,
            "content" | "notes" | "projects" => adaptive::Pattern::Form,
            _ => adaptive::Pattern::Controls,
        };
        // The page is the only scroll owner; a composition pins its picture.
        adaptive::page(
            container(stage)
                .id(cosmic::widget::Id::new(format!("{id}-stage")))
                .width(Length::Fill)
                .into(),
            container(controls)
                .width(Length::Fill)
                .id(cosmic::widget::Id::new(format!("{id}-inspector")))
                .into(),
            match pattern {
                adaptive::Pattern::Balanced => [280., 280.],
                adaptive::Pattern::Scene => [320., 248.],
                adaptive::Pattern::Workspace => [360., 200.],
                adaptive::Pattern::Form => [360., 224.],
                _ => [
                    224.,
                    if matches!(id, "theme" | "fonts") && self.color_well.is_some() {
                        // 300 px picker, 28 px card padding, 48 px enclosing
                        // section padding and the 8 px scroll gutter.
                        384.
                    } else {
                        360.
                    },
                ],
            },
            pattern,
        )
    }
    pub(super) fn settings_accent(&self) -> Color {
        cosmic::theme::active().cosmic().accent_text_color().into()
    }
    pub(super) fn settings_view(&self) -> Element<'_, Message> {
        let page = if self.sharing.enabled {
            self.sharing_view()
        } else {
            column::with_children(vec![self.settings_content()])
                .push_maybe(self.restart_strip())
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        };
        slider_completion::route_arrows(page, self.sharing.enabled)
    }

    fn settings_content(&self) -> Element<'_, Message> {
        // Setup and recovery explain every step in full.
        explain::begin(explain::Frame {
            show: self.config.show_explanations
                || self.wizard.is_some()
                || self.config.design_problem.is_some(),
            open: self
                .explained
                .and_then(|(page, key)| (page == self.page).then_some(key)),
        });
        if let Some(viewer) = self.inspection_view() {
            return viewer;
        }
        if let Some(wizard) = &self.wizard
            && self.config.design_problem.is_none()
        {
            return self.wizard_view(wizard);
        }
        let accent = self.settings_accent();
        let sidebar = self.sidebar(accent);
        let searching = !self.search_query.trim().is_empty() || self.search_open;
        // Tool cards use the same finish scope here and on the desktop.
        let _card = super::navigation::widget_of(self.page).map(crate::widget_style::for_card);
        let page = match self.page {
            Page::Overview | Page::WidgetLayout | Page::Widgets | Page::Desktop => {
                self.overview_page()
            }
            Page::PendingChanges => self.pending_changes_page(),
            Page::Changes => self.changes_page(),
            Page::Appearance => self.appearance_page(),
            Page::Glance => self.glance_page(),
            Page::Calendar => self.calendar_page(),
            Page::Weather => self.weather_page(),
            Page::Devbox => self.devbox_page(),
            Page::Clock => self.clock_page(),
            Page::Projects => self.projects_page(),
            Page::Music => self.music_page(),
            Page::Notes => self.notes_page(),
            Page::Focus => self.focus_page(),
            Page::Devices => self.devices_page(),
            Page::Messages => self.messages_page(),
            Page::Folder => self.folder_page(),
            Page::Markets => self.markets_page(),
            Page::Tiles => self.tiles_page(),
            Page::Mixer => self.personal_page(Widget::Mixer),
            Page::Storage => self.personal_page(Widget::Storage),
            Page::Github => self.personal_page(Widget::Github),
            Page::Network => self.personal_page(Widget::Network),
            Page::Clipboard => self.personal_page(Widget::Clipboard),
            Page::Countdown => self.personal_page(Widget::Countdown),
            Page::Habits => self.personal_page(Widget::Habits),
            Page::Briefing => self.personal_page(Widget::Briefing),
            Page::QuickLaunch => self.personal_page(Widget::QuickLaunch),
            Page::Scratchpad => self.personal_page(Widget::Scratchpad),
            Page::General => self.general_page(),
            Page::Home => self.home_page(),
            Page::AppearanceMenu => self.appearance_editor(),
            Page::DesktopMenu => self.settings_directory(),
            Page::Bars => self.bars_page(),
            Page::DesktopDock | Page::DesktopPanel => self.desktop_dock_page(),
            Page::ActivityIsland => self.activity_island_page(),
            // On a short viewport the sample window scrolls with the controls
            // so the basic controls stay visible.
            Page::DesktopAppearance if !self.appearance_pinned() => column::with_children(vec![
                self.system_appearance_header(),
                self.system_appearance_page(),
            ])
            .spacing(20)
            .into(),
            Page::DesktopAppearance => self.system_appearance_page(),
            // Like System appearance: the header scrolls with the content
            // on a short viewport.
            // Wallpaper & colors is one page: the title and large preview
            // scroll with the gallery and color controls.
            Page::DesktopWallpaper => self.wallpaper_page(),
            Page::WeatherEffects => self.weather_effects_page(),
            Page::DesktopIcons => self.desktop_icons_page(),
            Page::DesktopProfiles => self.profiles_page(),
            Page::Themes => self.themes_page(),
            // Windows and Workspaces share one page: windows first.
            Page::DesktopWindows => column::with_children(vec![
                self.windows_page(),
                container(self.workspaces_section(true))
                    .id(cosmic::widget::Id::new("windows-workspaces"))
                    .into(),
                group(
                    None,
                    vec![self.subpage_row(
                        "Apps that don’t tile",
                        "They open as normal windows when tiling is on",
                        Page::DesktopWindowRules,
                        "windows-open-rules",
                    )],
                ),
            ])
            .spacing(16)
            .into(),
            Page::DesktopWorkspaces => self.workspaces_page(),
            Page::DesktopMotion => self.motion_page(),
            Page::DesktopWindowRules => self.window_rules_page(),
            Page::DesktopShortcuts => self.shortcuts_page(),
            Page::DesktopAutomation => self.automation_page(),
            Page::Moments => self.automation_page(),
            Page::AdaptiveLooks => self.automation_page(),
            Page::Builder => self.recipe_page(),
            Page::EdgeMenu => self.edge_menu_page(),
        };
        // An unreadable widget design pauses only the pages that could
        // write it; navigation and COSMIC-only pages keep working.
        let design_problem = self.config.design_problem.is_some();
        let page = if design_problem && !Self::design_safe(self.page) {
            self.design_recovery_view()
        } else {
            page
        };
        // What stays in view while its settings scroll.
        let pinned: Option<Element<'_, Message>> = if searching {
            None
        } else if self.page == Page::DesktopAppearance && self.appearance_pinned() {
            Some(
                column::with_children(vec![
                    container(self.system_appearance_header())
                        .width(Length::Fill)
                        .padding([14, 22, 12, 22])
                        .into(),
                    separator(),
                ])
                .into(),
            )
        } else if self.page.pins_bars() {
            let mut parts = Vec::new();
            if self.page.bar().is_some() && !self.inline_bar_title() {
                parts.push(self.desktop_dock_header());
            }
            parts.extend(self.bars_picture());
            Some(
                container(column::with_children(parts.into_iter().map(slot)).spacing(10))
                    .width(Length::Fill)
                    .padding([6, 20, 8, 20])
                    .into(),
            )
        } else {
            None
        };
        // Text fields in the pinned libcosmic can paint beyond the top of
        // the scrolling layer. Back and tabs already contribute an opaque
        // header, as the title does on pages with Undo beside it, so only
        // reserve the full guard on pages without any.
        let strip = !searching && pinned.is_none();
        let guard = if self.page.undo_on_top() && !self.canvas_visible() {
            12
        } else if self.up_link().is_some() || !self.page.destinations().is_empty() {
            6
        } else if matches!(self.page, Page::AppearanceMenu | Page::DesktopMenu) {
            14
        } else {
            36
        };
        let mut page_parts = Vec::new();
        if design_problem && Self::design_safe(self.page) {
            page_parts.push(self.design_banner());
        }
        if let Some(hit) = self.search_selected {
            page_parts.push(pill(
                format!(
                    "Found: {}{}",
                    hit.label,
                    if hit.advanced {
                        " · Advanced is open below"
                    } else {
                        ""
                    }
                ),
                accent,
            ));
        }
        if !searching
            && matches!(
                self.page,
                Page::Home
                    | Page::AppearanceMenu
                    | Page::Themes
                    | Page::DesktopProfiles
                    | Page::AdaptiveLooks
            )
            && !self.profiles.conflicts().is_empty()
        {
            page_parts.push(self.preview_conflicts());
        }
        // libcosmic reuses widget state by name and position, and a named widget
        // replaced by an unnamed one panics. A new name for each distinct screen
        // state rebuilds its tree instead of mismatching it.
        page_parts.push(
            container(
                container(page)
                    .id(cosmic::widget::Id::new(self.screen_key()))
                    .width(Length::Fill),
            )
            .id(cosmic::widget::Id::new("page-start"))
            .width(Length::Fill)
            .into(),
        );
        let page = if searching {
            self.search_results_page()
        } else {
            column::with_children(page_parts).spacing(12).into()
        };
        let scrolling = scrollable(container(page).width(Length::Fill).padding(if self.page.pins_bars() && pinned.is_some() {
            [2, 20, 8, 20]
        } else if pinned.is_some() {
            [16, 22, 24, 22]
        } else if strip {
            [0, 20, 20, 20]
        } else {
            [12, 20, 20, 20]
        }))
        .id(cosmic::widget::Id::new("settings-content"))
        .on_scroll(|viewport| Message::ContentScrolled(viewport.absolute_offset().y))
        .width(Length::Fill)
        .height(Length::Fill);
        let scrolling = container(scrolling)
            .id(cosmic::widget::Id::new("settings-viewport"))
            .width(Length::Fill)
            .height(Length::Fill);
        // Fixed parts are drawn over the scroll area (see `layered`).
        let content: Element<'_, Message> = if let Some(pinned) = pinned {
            layered::layered(
                vec![
                    layered::opaque(column::with_children(vec![pinned])),
                    scrolling.into(),
                ],
                1,
            )
        } else if strip {
            layered::layered(
                vec![
                    layered::opaque(cosmic::iced::widget::space().height(guard)),
                    scrolling.into(),
                ],
                1,
            )
        } else {
            scrolling.into()
        };
        // A question about Undo takes the footer on any page.
        let undo_question = self.undo_review.is_some() || self.undo_elsewhere_shown().is_some();
        let status: Element<'_, Message> = if searching || undo_question {
            self.simple_status()
        } else if self.canvas_visible() {
            self.canvas_actions()
        } else if self.page == Page::Builder {
            self.recipe_actions()
        } else if self.page.edits_wallpaper() {
            self.wallpaper_actions()
        } else if matches!(
            self.page,
            Page::Home | Page::AppearanceMenu | Page::DesktopProfiles | Page::Themes
        ) {
            self.profiles_actions()
        } else {
            self.simple_status()
        };
        let status = container(status)
            .id(cosmic::widget::Id::new(self.status_key()))
            .width(Length::Fill)
            .into();
        row::with_children(vec![
            sidebar,
            layered::layered(
                vec![
                    layered::opaque(column::with_children(vec![self.navigation_header()])),
                    layered::layered(
                        vec![
                            self.moving_page(content, searching),
                            layered::opaque(column::with_children(vec![separator(), status])),
                        ],
                        0,
                    ),
                ],
                1,
            ),
        ])
        .height(Length::Fill)
        .apply(container)
        // Opaque like the title bar (Settings::view), the fixed header and
        // the footer, so they read as one surface.
        .class(cosmic::theme::Container::custom(|theme: &cosmic::Theme| {
            let base: Color = theme.cosmic().background(theme.transparent).base.into();
            cosmic::iced::widget::container::Style {
                background: Some(Background::Color(Color { a: 1., ..base })),
                ..Default::default()
            }
        }))
        .into()
    }

    /// Names the current screen's shape, so a change of shape starts a new tree.
    fn screen_key(&self) -> String {
        format!(
            "screen-{}-{:?}-{:?}-{}-{}-{}-{}-{}-{}-{}-{}-{}-{:?}",
            self.page.key(),
            self.object_tab,
            self.app_settings_page,
            self.arranging,
            self.profiles.mix.is_some(),
            self.profiles.package.is_some(),
            self.profiles.review_open(),
            self.needs_setup(),
            self.profiles.name.is_some(),
            self.profiles.conflicts().len(),
            self.profiles.mix.as_ref().is_some_and(|mix| mix.choosing),
            self.profiles.saved_collection,
            // Both bars share one screen there, so an edit keeps its tree.
            (self.page != Page::Bars).then_some(self.desktop.selected),
        )
    }
    fn status_key(&self) -> String {
        format!(
            "status-{}-{}-{}-{}-{}-{}",
            self.page.key(),
            self.canvas_visible(),
            self.native_busy,
            self.undo_review.is_some(),
            self.kept_note.is_some(),
            self.undo_elsewhere_shown().is_some(),
        )
    }

    /// Four stable roots. Everything else stays within its owning root.
    /// Entries come from the shared nav model so selection, search and Back
    /// keep one source of truth.
    fn sidebar(&self, _accent: Color) -> Element<'_, Message> {
        // Keep the icon and label together in the compact navigation.
        const RAIL_LINE: f32 = 14.;
        let rail = self.collapsed_rail();
        let kept = self.kept_previews();
        let entry = |id: cosmic::widget::segmented_button::Entity| -> Element<'_, Message> {
            // The Changes entry has no place in the model.
            let active = self.nav_model.is_active(id) && self.page.sidebar() != Page::PINNED;
            let page = self.nav_model.data::<Page>(id).copied();
            let waiting = page.is_some_and(|page| kept.iter().any(|item| item.root.menu() == page));
            let name = match page {
                Some(page) if rail => page.rail_title(),
                _ => self.nav_model.text(id).unwrap_or_default(),
            };
            let title = text::body(name.to_owned())
                .size(if rail { 12 } else { 15 })
                .line_height(cosmic::iced::widget::text::LineHeight::Absolute(
                    (if rail { RAIL_LINE } else { 21. }).into(),
                ))
                .class(if active {
                    cosmic::theme::Text::Custom(|theme| cosmic::iced::widget::text::Style {
                        color: Some(theme.cosmic().accent_text_color().into()),
                        ..Default::default()
                    })
                } else {
                    cosmic::theme::Text::Default
                });
            let mark: Element<'_, Message> = if waiting {
                dot(self.settings_accent(), 7.)
            } else {
                cosmic::iced::widget::space().width(0).into()
            };
            let icon: Element<'_, Message> = match self.nav_model.icon(id) {
                Some(icon) => icon.clone().into(),
                None => cosmic::iced::widget::space().width(0).into(),
            };
            let content: Element<'_, Message> = if rail {
                column::with_children(vec![
                    row::with_children(vec![icon, mark])
                        .spacing(2)
                        .align_y(Alignment::Start)
                        .into(),
                    title.into(),
                ])
                .spacing(2)
                .width(Length::Fill)
                .align_x(Alignment::Center)
                .into()
            } else {
                row::with_children(vec![
                    icon,
                    container(title).width(Length::Fill).into(),
                    mark,
                ])
                .spacing(12)
                .align_y(Alignment::Center)
                .into()
            };
            let entry = button::custom(content).name(name);
            let entry = if page.is_some_and(Page::has_submenu) {
                entry.description(if self.sidebar_menu == page { "Collapse submenu" } else { "Open submenu" })
            } else {
                entry
            };
            entry
                .id(cosmic::widget::Id::new(format!(
                    "nav-{}",
                    page.map(Page::key).unwrap_or_default()
                )))
                .class(nav_style(active, self.settings_accent()))
                .selected(active)
                .padding(if rail { [3, 2] } else { [9, 12] })
                .width(Length::Fill)
                .on_press(Message::NavSelected(id))
                .into()
        };
        let mut groups: Vec<Element<'_, Message>> = if rail {
            vec![
                button::custom(
                    column::with_children(vec![
                        icon::from_name("system-search-symbolic")
                            .size(18)
                            .icon()
                            .into(),
                        text::body("Search")
                            .size(12)
                            .line_height(cosmic::iced::widget::text::LineHeight::Absolute(
                                RAIL_LINE.into(),
                            ))
                            .into(),
                    ])
                    .spacing(2)
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
                )
                .id(cosmic::widget::Id::new("rail-search"))
                .class(nav_style(self.search_open, self.settings_accent()))
                .selected(self.search_open)
                .padding([3, 2])
                .width(Length::Fill)
                .on_press(Message::FocusSearch)
                .into(),
            ]
        } else {
            let mut search = cosmic::widget::text_input::search_input("Search", &self.search_query)
                .id(super::navigation::search_id())
                .on_input(Message::SearchSettings)
                .on_submit(|_| Message::SearchFirst)
                .width(Length::Fill);
            if !self.search_query.is_empty() {
                search = search.on_clear(Message::SearchSettings(String::new()));
            }
            vec![
                surfaces::sidebar_title(),
                container(search).padding([0, 2, 12, 2]).into(),
            ]
        };
        let mut submenu_ids = Vec::new();
        for (_, pages) in Page::SIDEBAR {
            let items: Vec<Element<'_, Message>> = pages
                .iter()
                .filter_map(|page| {
                    self.nav_model
                        .iter()
                        .find(|&id| self.nav_model.data::<Page>(id) == Some(page))
                        .map(|id| {
                            let mut rows = vec![entry(id)];
                            if self.sidebar_menu == Some(*page) {
                                let mut children = Vec::new();
                                for (key, title, selected, message) in self.sidebar_links(*page) {
                                    let id = cosmic::widget::Id::new(format!("submenu-{key}"));
                                    submenu_ids.push(id.clone());
                                    children.push(
                                        button::custom(text::body(title).size(14))
                                            .id(id)
                                            .name(title)
                                            .selected(selected)
                                            .class(nav_style(selected, self.settings_accent()))
                                            .width(Length::Fill)
                                            .padding([6, 9])
                                            .on_press(message)
                                            .into(),
                                    );
                                }
                                rows.push(
                                    container(column::with_children(children).spacing(2))
                                        .padding([2, 0, 6, 32])
                                        .width(Length::Fill)
                                        .into(),
                                );
                            }
                            column::with_children(rows).into()
                        })
                })
                .collect();
            groups.push(
                column::with_children(items)
                    .spacing(if rail { 0 } else { 4 })
                    .into(),
            );
        }
        if !kept.is_empty() {
            groups.push(if rail {
                button::custom(
                    column::with_children(vec![
                        pill(kept.len().to_string(), self.settings_accent()),
                        text::body("Not applied").size(CAPTION).into(),
                    ])
                    .spacing(2)
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
                )
                .id(cosmic::widget::Id::new("rail-not-applied"))
                .class(nav_style(false, self.settings_accent()))
                .padding([6, 0])
                .width(Length::Fill)
                .on_press(Message::Page(Page::Changes))
                .into()
            } else {
                let mut rows = vec![
                    container(label("NOT APPLIED", CAPTION, MUTED))
                        .padding([0, 14, 2, 14])
                        .into(),
                ];
                rows.extend(kept.iter().map(|item| {
                    button::custom(
                        row::with_children(vec![
                            container(label(item.title.clone(), 13., FG))
                                .width(Length::Fill)
                                .into(),
                            if item.conflict {
                                icon::from_name("dialog-warning-symbolic")
                                    .size(14)
                                    .icon()
                                    .into()
                            } else {
                                cosmic::iced::widget::space().width(0).into()
                            },
                        ])
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .id(cosmic::widget::Id::new(format!("kept-{}", item.title)))
                    .class(nav_style(false, self.settings_accent()))
                    .padding([6, 12])
                    .width(Length::Fill)
                    .on_press(Message::ResumeKept(item.target.clone()))
                    .into()
                }));
                column::with_children(rows).spacing(2).into()
            });
        }
        // Changes comes last in the same list, so at large scaling it
        // scrolls with the rest instead of covering the selected entry. The
        // rail keeps every root and Changes inside an 820×600 window.
        let list = column::with_children(vec![
            column::with_children(groups)
                .spacing(if rail { 4 } else { 14 })
                .into(),
            self.changes_entry(rail),
        ])
        .spacing(if rail { 4 } else { 14 });
        let content = container(
            scrollable(
                container(list)
                    .padding(if rail { [6, 6, 6, 6] } else { [12, 8, 12, 8] })
                    .width(Length::Fill),
            )
            .id(cosmic::widget::Id::new(super::navigation::SIDEBAR))
            .height(Length::Fill),
        )
        .width(self.sidebar_width())
        .height(Length::Fill)
        .class(surfaces::sidebar())
        .into();
        let mut entries: Vec<_> = self
            .nav_model
            .iter()
            .filter_map(|entity| {
                self.nav_model.data::<Page>(entity).map(|page| {
                    (
                        cosmic::widget::Id::new(format!("nav-{}", page.key())),
                        Message::OpenRoot(*page),
                    )
                })
            })
            .collect();
        // Arrows continue from the last group into Changes.
        entries.push((
            cosmic::widget::Id::new("nav-changes"),
            Message::OpenRoot(Page::PINNED),
        ));
        sidebar::navigation(content, entries, submenu_ids, self.sidebar_menu)
    }

    /// The System appearance header stays pinned only while it leaves room
    /// for the first controls below it.
    pub(super) fn appearance_pinned(&self) -> bool {
        false // Visual previews scroll with their controls at every window size.
    }

    /// Without glass, a widget card is a plain fill: how solid it is and
    /// how strong its outline. Corners and fonts have their own homes.
    fn legacy_widget_style(&self) -> Element<'_, Message> {
        let appearance = &self.appearance_draft;
        pages::section(vec![
            self.style_slider(
                "Opacity",
                format!("{}%", appearance.opacity),
                crate::config::MIN_CARD_OPACITY as u16..=100,
                appearance.opacity as u16,
                AppearanceControl::Opacity,
            ),
            self.style_slider(
                "Outline",
                format!("{}%", appearance.border_opacity),
                0..=50,
                appearance.border_opacity as u16,
                AppearanceControl::Border,
            ),
        ])
    }
    fn style_slider(
        &self,
        title: &'static str,
        value_label: String,
        range: std::ops::RangeInclusive<u16>,
        value: u16,
        control: AppearanceControl,
    ) -> Element<'_, Message> {
        column::with_children(vec![
            split(
                label(title, 12., FG),
                label(value_label, CAPTION, self.settings_accent()),
            ),
            slider(range, value, move |value| {
                Message::AppearanceValue(control.clone(), value)
            })
            .step(1u16)
            .on_release(Message::SaveAppearance)
            .width(Length::Fill)
            .apply(|control| completed_slider(control.into(), Message::SaveAppearance)),
        ])
        .spacing(7)
        .into()
    }
}

/// libcosmic matches named siblings by name but keeps their old index, so a
/// conditional named button in front of another named one leaves a row with
/// fewer states than children, and a wrapping row then panics in layout. An
/// unnamed slot is matched by position instead. A container is no slot: it
/// reports its content's name as its own. A one-child column has none.
pub(super) fn slot(action: Element<'_, Message>) -> Element<'_, Message> {
    column::with_children(vec![action]).into()
}
