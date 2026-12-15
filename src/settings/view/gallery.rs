//! Visual entry points for desktop settings. The samples have no input or timers.
use super::*;
use cosmic::iced::{ContentFit, Point, Rectangle, Size};
use cosmic::widget::{canvas, image::Handle};
use std::sync::OnceLock;

mod scenes;
pub(super) use scenes::{effect_scene, schedule_scene};

fn gradient(left: Color, right: Color) -> Background {
    Background::Gradient(cosmic::iced::Gradient::Linear(
        cosmic::iced::gradient::Linear::new(cosmic::iced::Radians(std::f32::consts::FRAC_PI_2))
            .add_stop(0., left)
            .add_stop(1., right),
    ))
}

pub(super) const PREVIEW_INSET: f32 = 10.;

pub(super) fn preview_mount(
    content: Element<'_, Message>,
    accent: Color,
    screen: [f32; 2],
    height: f32,
) -> Element<'_, Message> {
    let width = height * screen[0].max(1.) / screen[1].max(1.);
    let mount = container(content)
        .width(Length::Fill)
        .max_width(width + 2. * PREVIEW_INSET)
        .padding(PREVIEW_INSET)
        .class(cosmic::theme::Container::custom(move |theme| {
            let base: Color = theme.current_container().component.base.into();
            let tinted = Color {
                r: base.r * 0.90 + accent.r * 0.10,
                g: base.g * 0.90 + accent.g * 0.10,
                b: base.b * 0.90 + accent.b * 0.10,
                ..base
            };
            cosmic::iced::widget::container::Style {
                background: Some(Background::Gradient(cosmic::iced::Gradient::Linear(
                    cosmic::iced::gradient::Linear::new(cosmic::iced::Radians(0.65))
                        .add_stop(0., tinted)
                        .add_stop(1., base),
                ))),
                border: Border {
                    radius: 14.into(),
                    color: Color { a: 0.20, ..accent },
                    width: 1.,
                },
                ..Default::default()
            }
        }));
    container(mount).center_x(Length::Fill).into()
}

fn photo(page: Page) -> Option<Handle> {
    static LOOK: OnceLock<Handle> = OnceLock::new();
    static WALL: OnceLock<Handle> = OnceLock::new();
    static RAIN: OnceLock<Handle> = OnceLock::new();
    let (cache, png): (_, &'static [u8]) = match page {
        Page::DesktopProfiles => (
            &LOOK,
            include_bytes!("../../../assets/previews/halcyon-rose-thumb.png"),
        ),
        Page::DesktopWallpaper => (
            &WALL,
            include_bytes!("../../../assets/previews/halcyon-evening-thumb.png"),
        ),
        Page::WeatherEffects => (
            &RAIN,
            include_bytes!("../../../assets/previews/halcyon-rain-thumb.png"),
        ),
        _ => return None,
    };
    Some(cache.get_or_init(|| Handle::from_bytes(png)).clone())
}

pub(super) fn cover<'a>(handle: Handle, width: Length, height: f32, radius: f32) -> Element<'a, Message> {
    let art = cosmic::widget::image(handle)
        .width(Length::Fill)
        .height(height)
        .content_fit(ContentFit::Cover)
        .border_radius(radius);
    clipped_picture(art.into(), width, height)
}

/// A container's clip rect alone does not constrain the software image
/// renderer. Give cropped images their own layer, including Fit's square
/// source, so neither the crop nor the original texture can escape.
pub(super) fn clipped_picture<'a>(
    art: Element<'a, Message>,
    width: Length,
    height: f32,
) -> Element<'a, Message> {
    cosmic::iced::widget::stack([
        cosmic::widget::space().width(Length::Fill).height(height).into(),
        art,
    ])
    .width(width)
    .height(height)
    .clip(true)
    .into()
}

/// The backdrop and colors of the bar the preset actually requests. A light
/// deck stays light even if Settings itself is in dark mode.
pub(super) fn starter_palette(preset: &crate::desktop::profiles::Preset) -> Option<[Color; 3]> {
    use crate::desktop::appearance::{ColorRole, ThemeVariant};
    use crate::desktop::panels::Background;
    let profile = &preset.profile;
    let variant = match profile.panel.as_ref()?.background.as_ref()? {
        Background::Light => ThemeVariant::Light,
        Background::Dark => ThemeVariant::Dark,
        _ => return None,
    };
    let palette = profile.appearance.as_ref()?.variant(variant)?;
    let color = super::system_appearance::color;
    Some([
        color(
            palette
                .background
                .as_ref()?
                .color(ColorRole::Background)
                .ok()??,
        ),
        color(palette.outline.as_ref()?.color(ColorRole::Outline).ok()??),
        color(palette.accent.as_ref()?.color(ColorRole::Accent).ok()??),
    ])
}

/// Show the real native bar, outline and highlight together. Titles and
/// material names remain visible independently of the colors.
pub(super) fn palette_dots<'a>(colors: [Color; 3], size: u16) -> Element<'a, Message> {
    row::with_children(
        colors
            .into_iter()
            .map(|color| super::system_appearance::swatch(color, size)),
    )
    .spacing(4)
    .align_y(Alignment::Center)
    .into()
}

/// The light edge of the wing sits low on the right. Keep it in the frame on
/// short, wide buttons and put the label in the quiet space to its left.
fn wing_banner<'a>(
    art: Handle,
    width: f32,
    height: f32,
    name: &str,
    description: Option<&'static str>,
    missing: bool,
) -> Element<'a, Message> {
    let mut line = row::with_children(Vec::with_capacity(2))
        .push(
            text::body(name.to_owned())
                .size(if height >= 80. { 23 } else { 17 })
                .font(cosmic::font::semibold())
                .class(cosmic::theme::Text::Color(Color::WHITE)),
        )
        .spacing(6)
        .align_y(Alignment::Center);
    if missing {
        line = line.push(icon::from_name("dialog-warning-symbolic").size(13).icon());
    }
    let copy = column::with_capacity(2)
        .push(line)
        .push_maybe(description.map(|label| {
            text::body(label)
                .size(if height >= 80. { 14 } else { 12 })
                .class(cosmic::theme::Text::Color(Color::from_rgb8(219, 198, 255)))
        }));
    let navy = Color::from_rgb8(3, 2, 24);
    let label = container(copy)
        .width(Length::Fill)
        .center_y(height)
        .padding([0, if height >= 80. { 18 } else { 12 }])
        .class(cosmic::theme::Container::custom(move |_| {
            let gradient = cosmic::iced::gradient::Linear::new(cosmic::iced::Radians(
                std::f32::consts::FRAC_PI_2,
            ))
            .add_stop(0., navy)
            .add_stop(0.35, Color { a: 0.9, ..navy })
            .add_stop(0.62, Color { a: 0., ..navy });
            cosmic::iced::widget::container::Style {
                background: Some(Background::Gradient(cosmic::iced::Gradient::Linear(
                    gradient,
                ))),
                icon_color: Some(Color::WHITE),
                border: Border {
                    radius: 8.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        }));
    // A wide gallery needs more than a small thumbnail. Reuse the welcome
    // texture, which is already decoded once and has the same crop.
    let picture_width = (width * 0.84).clamp(height * 2.3, height * 4.4);
    let art = if picture_width > 320. {
        super::wizard::backdrop(true).unwrap_or(art)
    } else {
        art
    };
    let image = container(cover(art, Length::Fixed(picture_width), height, 8.))
        .align_right(Length::Fill)
        .class(cosmic::theme::Container::custom(move |_| {
            cosmic::iced::widget::container::Style {
                background: Some(Background::Color(navy)),
                border: Border {
                    radius: 8.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        }));
    cosmic::iced::widget::stack([image.into(), label.into()])
        .height(height)
        .width(Length::Fill)
        .clip(true)
        .into()
}

/// A name printed over the lower edge of the wallpaper. The opaque end of
/// the gradient follows the chosen bar surface, independent of the image.
pub(super) fn postcard<'a>(
    preset: &'a crate::desktop::profiles::Preset,
    art: Handle,
    width: f32,
    height: f32,
    missing: bool,
    description: Option<&'static str>,
) -> Element<'a, Message> {
    if preset.id == crate::desktop::profiles::SIGNATURE && width >= height * 2.3 {
        return wing_banner(
            art,
            width,
            height,
            &preset.profile.name,
            description,
            missing,
        );
    }
    let palette = starter_palette(preset);
    let [ground, _, _] = palette.unwrap_or([Color::from_rgb8(16, 19, 26); 3]);
    let light = ground.r + ground.g + ground.b > 1.5;
    let ink = if light {
        Color::from_rgb8(21, 24, 32)
    } else {
        Color::WHITE
    };
    let small = width < 143. || height < 68.;
    let title = text::body(preset.profile.name.clone())
        .size(if small { 13 } else { 15 })
        .font(cosmic::font::semibold())
        .class(cosmic::theme::Text::Color(ink));
    let mut caption = row::with_children(Vec::with_capacity(2))
        .push(title)
        .spacing(5)
        .align_y(Alignment::Center);
    if missing {
        caption = caption.push(icon::from_name("dialog-warning-symbolic").size(13).icon());
    }
    if width >= 196.
        && description.is_some()
        && !missing
        && let Some(colors) = palette
    {
        caption = caption
            .push(cosmic::widget::space().width(Length::Fill))
            .push(palette_dots(colors, 12));
    }
    let mut copy = column::with_capacity(2).push(caption).spacing(1);
    if let Some(description) = description {
        copy = copy.push(
            text::body(description)
                .size(12)
                .class(cosmic::theme::Text::Color(ink)),
        );
    }
    let overlay = container(copy)
        .padding(if small { [4, 6] } else { [7, 10] })
        .align_bottom(height)
        .width(Length::Fill)
        .class(cosmic::theme::Container::custom(move |theme| {
            let alpha = |a| Color { a, ..ground };
            let band = if description.is_some() {
                44.
            } else if small {
                22.
            } else {
                28.
            };
            let start = (1. - band / height).clamp(0.32, 0.85);
            let gradient =
                cosmic::iced::gradient::Linear::new(cosmic::iced::Radians(std::f32::consts::PI))
                    .add_stop(0., alpha(0.))
                    .add_stop((start - 0.34).max(0.01), alpha(0.))
                    .add_stop(
                        start,
                        alpha(if theme.theme_type.is_high_contrast() {
                            1.
                        } else {
                            0.86
                        }),
                    )
                    .add_stop(1., ground);
            cosmic::iced::widget::container::Style {
                background: Some(Background::Gradient(cosmic::iced::Gradient::Linear(
                    gradient,
                ))),
                icon_color: Some(ink),
                border: Border {
                    radius: 8.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        }));
    cosmic::iced::widget::stack([cover(art, Length::Fill, height, 8.), overlay.into()])
        .width(Length::Fill)
        .height(height)
        .clip(true)
        .into()
}

/// An illustration on a colored field, separate from the native label and focus ring.
pub(super) fn specimen<'a>(page: Page, width: impl Into<Length>, h: f32) -> Element<'a, Message> {
    let w = width.into();
    if let Some(handle) = photo(page) {
        return cover(handle, w, h, 9.);
    }
    if let Some(scene) = scenes::scene(page, w, h) {
        return scene;
    }
    let (left, right) = match page {
        Page::Appearance => ([45, 53, 99], [129, 106, 167]),
        Page::DesktopAppearance => ([67, 46, 44], [134, 84, 70]),
        Page::DesktopPanel | Page::DesktopWindows => ([35, 53, 75], [64, 99, 133]),
        Page::ActivityIsland | Page::DesktopMotion => ([59, 48, 84], [97, 81, 131]),
        _ => ([34, 65, 65], [56, 104, 98]),
    };
    let rgb = |[r, g, b]: [u8; 3]| Color::from_rgb8(r, g, b);
    let visual: Element<_> = match page {
        Page::DesktopAppearance => text::body("Aa")
            .size(h * 0.58)
            .class(cosmic::theme::Text::Color(Color::WHITE))
            .into(),
        Page::DesktopMotion => icon::from_name("preferences-desktop-accessibility-symbolic")
            .size((h * 0.48) as u16)
            .icon()
            .into(),
        _ => canvas(Diagram(page)).width(w).height(h).into(),
    };
    container(visual)
        .width(w)
        .height(h)
        .center_x(w)
        .center_y(h)
        .class(cosmic::theme::Container::custom(move |_| {
            cosmic::iced::widget::container::Style {
                icon_color: Some(Color::WHITE),
                background: Some(gradient(rgb(left), rgb(right))),
                border: Border {
                    radius: 9.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        }))
        .into()
}

struct Diagram(Page);
#[derive(Default)]
struct DiagramState {
    page: std::cell::Cell<Option<Page>>,
    geometry: canvas::Cache,
}

impl canvas::Program<Message, cosmic::Theme> for Diagram {
    type State = DiagramState;
    fn draw(
        &self,
        state: &DiagramState,
        renderer: &cosmic::Renderer,
        _: &cosmic::Theme,
        bounds: Rectangle,
        _: cosmic::iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        if state.page.replace(Some(self.0)) != Some(self.0) {
            state.geometry.clear();
        }
        vec![state.geometry.draw(renderer, bounds.size(), |frame| {
            self.paint(frame, bounds.size())
        })]
    }
}
impl Diagram {
    fn paint(&self, frame: &mut canvas::Frame, bounds: Size) {
        let scale = (bounds.width / 98.).min(bounds.height / 62.);
        frame.translate(cosmic::iced::Vector::new(
            (bounds.width - 98. * scale) / 2.,
            (bounds.height - 62. * scale) / 2.,
        ));
        frame.scale(scale);
        let ink = Color::from_rgba(0.04, 0.06, 0.10, 0.88);
        let white = Color::from_rgba(0.94, 0.96, 1., 0.88);
        let glass = Color::from_rgba(0.86, 0.90, 1., 0.25);
        let mut rect = |x, y, w, h, r: f32, c| {
            let shape =
                canvas::Path::rounded_rectangle(Point::new(x, y), Size::new(w, h), r.into());
            frame.fill(&shape, c);
        };
        match self.0 {
            Page::Appearance => {
                rect(16., 9., 37., 35., 7., Color::from_rgb8(127, 198, 222));
                rect(44., 24., 36., 30., 7., Color::from_rgb8(201, 154, 194));
                let lens = canvas::Path::rounded_rectangle(
                    Point::new(26., 15.),
                    Size::new(45., 32.),
                    7.into(),
                );
                frame.fill(&lens, Color::from_rgba(0.87, 0.93, 1., 0.27));
                frame.stroke(
                    &lens,
                    canvas::Stroke::default().with_width(1.2).with_color(white),
                );
            }
            Page::DesktopPanel => {
                rect(10., 12., 78., 40., 5., glass);
                rect(10., 12., 78., 10., 4., ink);
                rect(15., 16., 12., 2., 1., white);
                for x in [65., 72., 79.] {
                    rect(x, 15., 4., 4., 2., white);
                }
            }
            Page::DesktopDock => {
                rect(13., 9., 72., 40., 5., glass);
                rect(16., 35., 66., 17., 7., ink);
                for (i, c) in [
                    Color::from_rgb8(116, 192, 224),
                    Color::from_rgb8(228, 169, 130),
                    Color::from_rgb8(168, 158, 232),
                    Color::from_rgb8(123, 194, 164),
                ]
                .into_iter()
                .enumerate()
                {
                    rect(22. + 14. * i as f32, 39., 10., 9., 2.5, c);
                }
            }
            Page::ActivityIsland => {
                rect(10., 18., 78., 26., 13., ink);
                rect(16., 24., 14., 14., 4., Color::from_rgb8(203, 151, 199));
                rect(36., 27., 15., 2.5, 1., white);
                rect(36., 33., 10., 2., 1., glass);
                for (i, h) in [5., 11., 15., 8.].into_iter().enumerate() {
                    rect(62. + 4. * i as f32, 31. - h / 2., 2.5, h, 1.25, white);
                }
            }
            Page::EdgeMenu => {
                rect(12., 8., 74., 46., 5., glass);
                rect(54., 11., 30., 40., 4., ink);
                for y in [17., 27., 37.] {
                    rect(58., y, 5., 5., 2., white);
                    rect(66., y + 1., 12., 2., 1., white);
                }
            }
            Page::DesktopWindows => {
                rect(13., 12., 47., 30., 4., glass);
                rect(33., 20., 50., 32., 4., ink);
                rect(38., 25., 21., 2., 1., white);
                rect(38., 32., 15., 15., 2., glass);
                rect(56., 32., 22., 15., 2., glass);
            }
            Page::DesktopIcons => {
                for (x, y) in [(17., 13.), (52., 29.)] {
                    rect(x, y, 13., 7., 2., white);
                    rect(x, y + 4., 28., 16., 3., Color::from_rgb8(164, 215, 201));
                }
            }
            _ => {}
        }
    }
}

impl Settings {
    /// A small copy of the welcome artwork keeps the decoded texture under 1.2 MiB.
    fn style_poster(&self, width: f32, height: f32) -> Element<'_, Message> {
        static ART: OnceLock<Handle> = OnceLock::new();
        let handle = ART.get_or_init(|| {
            Handle::from_bytes(
                include_bytes!("../../../assets/previews/appearance-banner.jpg").as_slice(),
            )
        });
        let art_height = (width * 0.62).min(height - 61.);
        let art = cover(handle.clone(), Length::Fill, art_height, 11.);
        let navy = Color::from_rgb8(15, 22, 43);
        let compact = width < 340. || height < 252.;
        let title = row::with_children(vec![
            text::body("Edit theme")
                .size(if compact { 21 } else { 28 })
                .font(cosmic::font::semibold())
                .class(cosmic::theme::Text::Color(Color::WHITE))
                .into(),
            icon::from_name("go-next-symbolic").size(16).icon().into(),
        ])
        .align_y(Alignment::Center)
        .spacing(7);
        let words = column::with_children(vec![
            title.into(),
            text::body("Match your widgets, dock and panel")
                .size(if compact { 13 } else { 15 })
                .class(cosmic::theme::Text::Color(Color::from_rgb8(211, 219, 239)))
                .into(),
        ])
        .spacing(4);
        let caption = container(words)
            .width(Length::Fill)
            .align_bottom(height)
            .padding(if compact { 14 } else { 22 })
            .class(cosmic::theme::Container::custom(move |_| {
                let fade = Color { a: 0., ..navy };
                let end = (art_height / height).min(0.86);
                let gradient = cosmic::iced::gradient::Linear::new(cosmic::iced::Radians(
                    std::f32::consts::PI,
                ))
                .add_stop(0., fade)
                .add_stop((end - 0.26).max(0.03), fade)
                .add_stop(end, navy)
                .add_stop(1., navy);
                cosmic::iced::widget::container::Style {
                    icon_color: Some(Color::WHITE),
                    background: Some(Background::Gradient(cosmic::iced::Gradient::Linear(
                        gradient,
                    ))),
                    border: Border {
                        radius: 11.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            }));
        button::custom(
            cosmic::iced::widget::stack([art, caption.into()])
                .width(Length::Fill)
                .height(height),
        )
        .id(cosmic::widget::Id::new(Page::Themes.key()))
        .name("Edit theme")
        .padding(2)
        .width(Length::FillPortion(2))
        .class(super::home_picture::surface(false, self.settings_accent()))
        .on_press(Message::Page(Page::Themes))
        .into()
    }

    /// The Home and Appearance shortcuts share the artwork and hit targets.
    /// Home previews on the current page. Appearance goes straight to review.
    pub(super) fn theme_shortcut(
        &self,
        id: &'static str,
        width: f32,
        height: f32,
        details: bool,
    ) -> Option<Element<'_, Message>> {
        use crate::desktop::profiles::{built_in_looks, occasion};
        let preset = built_in_looks().iter().find(|p| p.id == id)?;
        let art = super::profiles::bundled_name(&preset.profile)
            .and_then(super::profiles::bundled_handle)?;
        let selected = self.page == Page::Home
            && self
                .home_edit
                .look
                .as_ref()
                .is_some_and(|look| look.id == id);
        let missing = self.profiles.picture_missing(id);
        let note = if missing {
            super::profiles::PICTURE_MISSING
        } else {
            occasion(id)
        };
        let description = match crate::settings::profiles::signature::Arrangement::for_theme(id) {
            Some(layout) => format!("{note}. Optional layout with {}.", layout.names(" and ")),
            None => format!("{note}. Keeps your layout."),
        };
        let picture = postcard(
            preset,
            art,
            width - 4.,
            height - 4.,
            missing,
            details.then_some(note),
        );
        Some(
            button::custom(picture)
                .name(format!("Preview {}", preset.profile.name))
                .description(description)
                .selected(selected)
                .id(cosmic::widget::Id::new(format!("appearance-look-{id}")))
                .width(Length::Fill)
                .padding(2)
                .class(super::profiles::tile_style(
                    selected,
                    self.settings_accent(),
                ))
                .on_press(self.look_action(id))
                .into(),
        )
    }

    /// The six themes with an optional arrangement, beside the editor.
    fn featured_themes(&self) -> Element<'_, Message> {
        use crate::desktop::profiles::STARTER_THEMES;
        let area = self.content_width();
        let height = (area * 0.36)
            .min(self.window.height - 368.)
            .clamp(210., 392.);
        let gap = if height < 260. { 7. } else { 10. };
        let width = (area - 12.) * 0.6;
        let tile_width = (width - gap) * 0.5;
        let tile_height = (height - 2. * gap) / 3.;
        let cards = STARTER_THEMES
            .into_iter()
            .filter(|id| crate::settings::profiles::signature::Arrangement::for_theme(id).is_some())
            .filter_map(|id| self.theme_shortcut(id, tile_width, tile_height, tile_height >= 94.));
        let themes = cosmic::iced::widget::Grid::with_children(cards)
            .columns(2)
            .spacing(gap)
            .height(Length::Shrink);
        let choices = container(themes).width(Length::FillPortion(3));
        row::with_children(vec![
            self.style_poster((area - 12.) * 0.4 - 4., height - 4.),
            choices.into(),
        ])
        .spacing(12)
        .into()
    }

    pub(super) fn settings_directory(&self) -> Element<'_, Message> {
        let appearance = self.page == Page::AppearanceMenu;
        let groups: &[(&str, &[(Page, &str)])] = if appearance {
            &[("", crate::settings::navigation::APPEARANCE_PAGES)]
        } else {
            crate::settings::navigation::DESKTOP_GROUPS
        };
        let wide = self.content_width() >= 790.;
        let title = if appearance {
            split(
                heading(
                    "Appearance",
                    "Preview a theme with your layout or try its suggested widgets.",
                ),
                button::standard("Browse & save looks")
                    .leading_icon(icon::from_name("image-x-generic-symbolic").size(16))
                    .id("appearance-looks".into())
                    .on_press(Message::Page(Page::DesktopProfiles)).into(),
            )
        } else {
            heading("Desktop", "")
        };
        let mut sections = vec![title];
        if appearance {
            sections.push(self.featured_themes());
        }
        for &(heading, pages) in groups {
            if !heading.is_empty() {
                sections.push(text::heading(heading).into());
            }
            let cols = if !appearance && self.content_width() >= 960. && pages.len() == 4 {
                4
            } else if wide && pages.len() == 3 {
                3
            } else if self.content_width() >= 610. || (appearance && self.content_width() >= 520.) {
                2
            } else {
                1
            };
            for pair in pages.chunks(cols) {
                let cards = pair.iter().map(|&(page, caption)| -> Element<'_, Message> {
                    let title = if page == Page::DesktopAppearance { page.title() } else { page.nav_title() };
                    let body: Element<_> = if cols >= 3 {
                        column::with_children(vec![
                            specimen(page, Length::Fill, 108.),
                            row::with_children(vec![
                                detail_state(title, caption),
                                icon::from_name("go-next-symbolic").size(14).icon().into(),
                            ])
                            .align_y(Alignment::Center)
                            .into(),
                        ])
                        .spacing(12)
                        .into()
                    } else {
                        row::with_children(vec![
                            specimen(
                                page,
                                if self.rail() { 76. } else { 110. },
                                if self.rail() { 58. } else { 70. },
                            ),
                            detail_state(title, caption),
                            icon::from_name("go-next-symbolic").size(14).icon().into(),
                        ])
                        .spacing(12)
                        .align_y(Alignment::Center)
                        .into()
                    };
                    button::custom(body)
                        .padding(12)
                        .width(Length::Fill)
                        .id(cosmic::widget::Id::new(page.key()))
                        .name(title)
                        .class(super::home_picture::surface(false, self.settings_accent()))
                        .on_press(Message::Page(page))
                        .into()
                });
                sections.push(
                    row::with_children(cards.collect::<Vec<_>>())
                        .spacing(12)
                        .into(),
                );
            }
        }
        column::with_children(sections).spacing(12).into()
    }
}
