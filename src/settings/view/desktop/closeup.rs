//! The Dock and panel page's picture: a close-up of both bars, each on its
//! own edge of a band of wallpaper. Bars draw near their real size so
//! applets read; whole-desktop miniatures stay in `preview`. The setup
//! wizard draws every bar this way, each with its name.
use super::*;
use crate::activity_island::{APPLET_ID as ACTIVITY, COMPACT_WIDTH};
use super::paint::{self, Bars, Paint};
use cosmic::iced::{Point, Rectangle};
use cosmic::iced::widget::{pin, stack};
use cosmic::widget::responsive;
use dock_islands_core::{Section, Span};

mod editing;
use editing::Editing;

/// Bars draw at about this share of their real size: a large dock's icons
/// land near 29 px. Small bars zoom a little more so their icons stay at
/// 18 px or more; the largest stop at 32 px.
const ZOOM: f32 = 0.6;
/// How far the wallpaper band zooms past fitting the screen's width.
const WALLPAPER_ZOOM: f32 = 1.6;

/// A bar's shape at close-up scale, in frame pixels.
struct Look {
    anchor: Anchor,
    /// Frame pixels per real pixel.
    zoom: f32,
    /// Applet ink on this bar's background.
    ink: Color,
    /// One applet's square slot across the bar.
    cell: f32,
    icon: f32,
    /// Across the bar, padding included.
    thickness: f32,
    /// Gap to the screen edge when floating.
    margin: f32,
    radius: f32,
    spacing: f32,
    padding: f32,
    extend: bool,
    paint: Paint,
}

impl Look {
    fn of(draft: &PanelDraft) -> Self {
        let size = draft.size().known().cloned().unwrap_or(PanelSize::M);
        let padding = draft.padding().known().copied().unwrap_or(4) as f32;
        // The non-symbolic applet icon inside `PanelSize::thickness`.
        let icon = match size {
            PanelSize::XS => 24.,
            PanelSize::S => 32.,
            PanelSize::M => 40.,
            PanelSize::L => 48.,
            PanelSize::XL => 56.,
            PanelSize::Custom(_) => size.thickness() as f32 * 0.75,
        };
        let zoom = (icon * ZOOM).clamp(18., 32.) / icon;
        let icon = (icon * zoom).round();
        let cell = (size.thickness() as f32 * zoom).max(icon + 4.).round();
        let padding = (padding * zoom).round();
        let thickness = cell + padding * 2.;
        let margin = if draft.floating().known().copied().unwrap_or(false) {
            (f32::from(draft.margin().known().copied().unwrap_or(4)) * zoom).max(3.)
        } else {
            0.
        };
        let color = paint::base_color(draft.background().known());
        Self {
            anchor: draft.anchor().known().copied().unwrap_or(Anchor::Bottom),
            zoom,
            ink: crate::desktop_theme::ink(Color::WHITE, color),
            cell,
            icon,
            thickness,
            margin,
            radius: (draft.radius().known().copied().unwrap_or(0) as f32 * zoom)
                .min(thickness / 2.),
            spacing: draft.spacing().known().copied().unwrap_or(0) as f32 * zoom,
            padding,
            extend: draft.extend().known().copied().unwrap_or(true),
            paint: Paint {
                activity: Default::default(),
                color: Color { a: draft.opacity().known().copied().unwrap_or(1.), ..color },
                finish: None,
            },
        }
    }

    fn horizontal(&self) -> bool {
        self.anchor.horizontal()
    }

    /// Room the bar takes from its edge.
    fn depth(&self) -> f32 {
        self.thickness + self.margin
    }

    /// The same bar drawn `factor` times as large, for a dock longer than
    /// the picture. Icons stay 18 px or more.
    fn shrunk(self, factor: f32) -> Self {
        let factor = factor.clamp((18. / self.icon).min(1.), 1.);
        Self {
            zoom: self.zoom * factor,
            cell: (self.cell * factor).round(),
            icon: (self.icon * factor).round(),
            thickness: (self.cell * factor).round() + (self.padding * factor).round() * 2.,
            margin: self.margin * factor,
            radius: self.radius * factor,
            spacing: self.spacing * factor,
            padding: (self.padding * factor).round(),
            ..self
        }
    }
}

/// What the bar does when you aren't using it, said beside the picture.
fn caption(draft: &PanelDraft) -> Option<&'static str> {
    if !draft.listed() {
        return Some("Turned off");
    }
    match draft.autohide().known() {
        Some(AutoHide::Always) => Some("Hidden until you point at the edge"),
        Some(AutoHide::OnOverlap) => Some("Hides while a window covers it"),
        _ => None,
    }
}

/// A bar that is turned off is only a faint shape. A hidden bar is drawn
/// whole: its note says when it shows.
fn presence(draft: &PanelDraft) -> f32 {
    if draft.listed() { 1. } else { 0.35 }
}

/// One drawn piece of a bar.
#[derive(Clone, Debug, PartialEq)]
enum Item {
    Icon(String),
    /// The panel shows the time as text.
    /// The time, or the name on a menu button.
    Words(String),
    Activity,
}

fn applet_items(draft: &PanelDraft, catalog: &AppletCatalog, region: Region) -> Vec<Item> {
    let horizontal = draft.anchor().known().is_none_or(|anchor| anchor.horizontal());
    let size = draft.size().known().cloned().unwrap_or(PanelSize::M);
    draft
        .applets()
        .known()
        .map(|regions| {
            regions
                .list(region)
                .iter()
                .flat_map(|id| match id.as_str() {
                    ACTIVITY => vec![Item::Activity],
                    _ => match catalog.words(id, &size, horizontal) {
                        Some(words) => vec![Item::Words(words)],
                        None => catalog.icons(id).into_iter().map(Item::Icon).collect(),
                    },
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Only show a "more" icon if even the last title won't fit.
fn icon_run<'a>(
    items: &[Item],
    look: &Look,
    room: f32,
    editing: Option<Editing<'_>>,
    region: Region,
) -> (Element<'a, Message>, f32) {
    let (count, overflow, used) = fit_run(look, items, room);
    let more = Item::Icon("view-more-symbolic".into());
    let icons: Vec<Element<'a, Message>> = items
        .iter()
        .take(count)
        .chain(overflow.then_some(&more))
        .map(|item| {
            let name = match item {
                Item::Words(words) => return clock(look, words),
                Item::Activity => {
                    return super::super::home_picture::island_pill(
                        [item_length(look, item).min(used), look.cell],
                        look.paint.activity,
                        look.ink,
                    );
                }
                Item::Icon(name) => name.as_str(),
            };
            let ink = look.ink;
            let mut glyph = icon::from_name(name).size(look.icon as u16).icon();
            // Symbolic icons take the bar's ink, as on the desktop; app
            // icons keep their colours.
            if name.ends_with("-symbolic") {
                glyph = glyph.class(cosmic::theme::Svg::custom(move |_| {
                    cosmic::iced::widget::svg::Style { color: Some(ink) }
                }));
            }
            container(glyph)
                .width(look.cell)
                .height(look.cell)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .into()
        })
        .collect();
    let icons = match editing {
        Some(editor) => editor.group(icons, count, region, look),
        None => icons,
    };
    (along_bar(icons, look), used)
}

fn along_bar<'a>(icons: Vec<Element<'a, Message>>, look: &Look) -> Element<'a, Message> {
    if look.horizontal() {
        row::with_children(icons)
            .spacing(look.spacing)
            .align_y(Alignment::Center)
            .into()
    } else {
        column::with_children(icons)
            .spacing(look.spacing)
            .align_x(Alignment::Center)
            .into()
    }
}

/// Clock text on this bar.
fn clock_size(look: &Look) -> f32 {
    (look.icon * 0.62).clamp(11., 16.)
}

/// The clock applet's words, upright on a side bar.
fn clock<'a>(look: &Look, words: &str) -> Element<'a, Message> {
    let slot = container(label(words.to_owned(), clock_size(look), look.ink))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center);
    if look.horizontal() {
        slot.height(look.cell).padding([0., look.cell * 0.2]).into()
    } else {
        slot.width(look.cell).padding([look.cell * 0.2, 0.]).into()
    }
}

/// Length of the clock along the bar.
fn clock_length(look: &Look, words: &str) -> f32 {
    let text = if look.horizontal() {
        words.chars().count() as f32 * 0.58
    } else {
        words.lines().count() as f32 * 1.4
    };
    (text * clock_size(look) + look.cell * 0.4).max(look.cell)
}

fn item_length(look: &Look, item: &Item) -> f32 {
    match item {
        Item::Words(words) => clock_length(look, words),
        Item::Activity if look.horizontal() => (COMPACT_WIDTH * look.zoom).max(look.cell),
        _ => look.cell,
    }
}

/// Length of a run of applets along the bar.
fn run_length(look: &Look, names: &[Item]) -> f32 {
    if names.is_empty() {
        return 0.;
    }
    names
        .iter()
        .map(|name| item_length(look, name))
        .sum::<f32>()
        + (names.len() - 1) as f32 * look.spacing
}

/// Visible prefix, overflow and occupied pixels. The applet can collapse
/// its title into a meter when it is the only item in a narrow island.
fn fit_run(look: &Look, names: &[Item], room: f32) -> (usize, bool, f32) {
    let full = run_length(look, names);
    // Scaling a measured span back into pixels can lose a fraction of a pixel.
    if full <= room + 0.5 {
        return (names.len(), false, full);
    }
    if matches!(names, [Item::Activity]) {
        return (1, false, room.max(look.cell).min(full));
    }
    let mut used = look.cell;
    for (index, name) in names.iter().enumerate() {
        let next = used + item_length(look, name) + look.spacing;
        if next > room {
            return (index, true, used);
        }
        used = next;
    }
    (names.len(), false, full)
}

fn surface<'a>(
    content: Element<'a, Message>,
    look: &Look,
    size: [f32; 2],
    alpha: f32,
    outline: Option<Color>,
) -> Element<'a, Message> {
    let paint = look.paint;
    let radius = look.radius;
    let ink = look.ink;
    container(content)
        .width(size[0])
        .height(size[1])
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .clip(true)
        .class(cosmic::theme::Container::custom(move |_| {
            cosmic::iced::widget::container::Style {
                icon_color: Some(Color { a: alpha, ..ink }),
                text_color: Some(Color { a: alpha, ..ink }),
                background: Some(paint.background(alpha)),
                border: Border {
                    color: outline.unwrap_or(Color::from_rgba(1., 1., 1., 0.14 * alpha.min(1.))),
                    width: if outline.is_some() { 2. } else { 1. },
                    radius: radius.into(),
                },
                shadow: cosmic::iced::Shadow {
                    color: Color::from_rgba(0., 0., 0., 0.28 * alpha),
                    offset: cosmic::iced::Vector::new(0., 2.),
                    blur_radius: 10.,
                },
                ..Default::default()
            }
        }))
        .into()
}

/// Where a piece `size` long sits on `edge`, `along` pixels in from the
/// frame's start and `inset` pixels in from its edge.
fn place(look: &Look, frame: [f32; 2], size: [f32; 2], along: f32, inset: f32) -> Point {
    match look.anchor {
        Anchor::Top => Point::new(along, inset),
        Anchor::Bottom => Point::new(along, frame[1] - size[1] - inset),
        Anchor::Left => Point::new(inset, along),
        Anchor::Right => Point::new(frame[0] - size[0] - inset, along),
    }
}

fn press<'a>(
    body: Element<'a, Message>,
    look: &Look,
    size: [f32; 2],
    accent: Color,
    message: Option<Message>,
) -> Element<'a, Message> {
    match message {
        Some(message) => button::custom(body)
            .class(super::super::home::hotspot(accent, look.radius))
            .padding(0)
            .on_press(message)
            .width(size[0])
            .height(size[1])
            .into(),
        None => body,
    }
}

/// One whole bar: its start, middle and end applets, edge to edge when it
/// extends, otherwise as long as its applets.
fn whole_bar<'a>(
    draft: &PanelDraft,
    catalog: &AppletCatalog,
    frame: [f32; 2],
    inset: f32,
    alpha: f32,
    paint: Paint,
    accent: Color,
    on_press: Option<Message>,
    editing: Option<Editing<'_>>,
) -> Element<'a, Message> {
    let mut look = Look::of(draft);
    look.paint = paint;
    look.ink = crate::desktop_theme::ink(Color::WHITE, paint.color);
    let horizontal = look.horizontal();
    let major = if horizontal { frame[0] } else { frame[1] };
    // A faint bar is only a shape; icons can't fade with it.
    let groups = Region::ALL.map(|region| {
        if alpha < 0.5 {
            Vec::new()
        } else {
            applet_items(draft, catalog, region)
        }
    });
    let natural = |look: &Look| {
        let gap = look.cell * 0.5;
        groups
            .iter()
            .filter(|names| !names.is_empty())
            .map(|names| run_length(look, names) + gap)
            .sum::<f32>()
            - gap
            + look.padding * 2.
    };
    // A dock longer than the picture draws a little smaller to fit whole.
    let room = (major - look.margin * 2.).max(look.thickness);
    // Rounding to whole pixels can leave it a little long; try again.
    for _ in 0..4 {
        if look.extend || natural(&look) <= room || look.icon <= 18. {
            break;
        }
        let factor = room / natural(&look) * 0.98;
        look = look.shrunk(factor);
    }
    let gap = look.cell * 0.5;
    let room = (major - look.margin * 2.).max(look.thickness);
    let natural = natural(&look);
    let length = if look.extend {
        room
    } else {
        natural.max(look.thickness).min(room)
    };
    // Each run keeps to its share of the bar; a long one folds into "more".
    let share = ((length - look.padding * 2.) / 3.).max(look.cell);
    // A compact bar shares its whole length; what is left after earlier runs.
    let mut left = length - look.padding * 2.;
    let mut parts: Vec<Element<'a, Message>> = Vec::new();
    for (index, names) in groups.iter().enumerate() {
        if index > 0 && look.extend {
            parts.push(if horizontal {
                cosmic::widget::space().width(Length::Fill).into()
            } else {
                cosmic::widget::space().height(Length::Fill).into()
            });
        } else if !names.is_empty() && groups[..index].iter().any(|run| !run.is_empty()) {
            parts.push(if horizontal {
                cosmic::widget::space().width(gap).into()
            } else {
                cosmic::widget::space().height(gap).into()
            });
        }
        let (run, used) = icon_run(
            names,
            &look,
            if look.extend { share } else { left },
            editing,
            Region::ALL[index],
        );
        if !names.is_empty() {
            left -= used + gap;
        }
        parts.push(run);
    }
    let content: Element<'a, Message> = if horizontal {
        row::with_children(parts)
            .align_y(Alignment::Center)
            .padding([0., look.padding])
            .width(if look.extend { Length::Fill } else { Length::Shrink })
            .into()
    } else {
        column::with_children(parts)
            .align_x(Alignment::Center)
            .padding([look.padding, 0.])
            .height(if look.extend { Length::Fill } else { Length::Shrink })
            .into()
    };
    let size = if horizontal {
        [length, look.thickness]
    } else {
        [look.thickness, length]
    };
    let along = if look.extend {
        look.margin
    } else {
        ((major - length) / 2.).max(0.)
    };
    let body = surface(content, &look, size, alpha, None);
    pin(press(body, &look, size, accent, on_press))
        .position(place(&look, frame, size, along, look.margin + inset))
        .into()
}

/// The islands of a segmented bar. The layout's positions are shares of
/// the screen, so resolving them over the frame keeps their arrangement.
#[allow(clippy::too_many_arguments)]
fn islands<'a>(
    draft: &PanelDraft,
    catalog: &AppletCatalog,
    frame: [f32; 2],
    inset: f32,
    alpha: f32,
    paint: Paint,
    accent: Color,
    measured: Option<&dock_islands_core::Layout>,
    selected: Option<Section>,
    output: &str,
    on_press: Option<Message>,
    selectable: bool,
    editing: Option<Editing<'_>>,
) -> Vec<Element<'a, Message>> {
    let mut look = Look::of(draft);
    look.paint = paint;
    look.ink = crate::desktop_theme::ink(Color::WHITE, paint.color);
    let horizontal = look.horizontal();
    let major = if horizontal { frame[0] } else { frame[1] };
    // Live measurements belong to the applied applets and size. Once those
    // change, estimate the draft so added or emptied regions show at once.
    let measured = measured.filter(|_| {
        !draft.edited().any(|key| {
            matches!(
                key,
                "plugins_wings"
                    | "plugins_center"
                    | "size"
                    | "padding"
                    | "padding_override"
                    | "spacing"
                    | "anchor"
            )
        })
    });
    let groups = Region::ALL.map(|region| applet_items(draft, catalog, region));
    let natural = measured
        .filter(|l| l.spans.iter().any(Option::is_some))
        .map_or_else(
            || {
                groups.each_ref().map(|names| {
                    if names.is_empty() {
                        0.
                    } else {
                        // Use the same rounded cells, pins and clock as the painted run.
                        f64::from((run_length(&look, names) + look.padding * 2.) / look.zoom)
                    }
                })
            },
            |l| l.spans.map(|span| span.map_or(0., |span| span.length)),
        );
    let settings = draft.islands().known().cloned().unwrap_or_default();
    let room = (major - look.margin * 2.).max(1.);
    let layout = dock_islands_core::resolve(
        &settings,
        output,
        Span {
            start: 0.,
            length: (room / look.zoom) as f64,
        },
        natural,
        32.,
    );
    let mut layers = Vec::new();
    for (i, span) in layout.spans.iter().enumerate() {
        let Some(span) = span else {
            continue;
        };
        let length = ((span.length as f32) * look.zoom).max(look.thickness);
        let size = if horizontal {
            [length, look.thickness]
        } else {
            [look.thickness, length]
        };
        let names: &[Item] = if alpha < 0.5 { &[] } else { &groups[i] };
        let room = length - look.padding * 2.;
        let (run, _) = icon_run(names, &look, room, editing, Region::ALL[i]);
        let outline = (selected == Some(Section::ALL[i])).then_some(accent);
        let body = surface(run, &look, size, alpha, outline);
        let message = on_press.clone().or_else(|| {
            selectable.then(|| {
                edit(Edit::Islands(
                    crate::settings::desktop::islands::Edit::Select(Section::ALL[i]),
                ))
            })
        });
        let along = look.margin + span.start as f32 * look.zoom;
        layers.push(
            pin(press(body, &look, size, accent, message))
                .position(place(&look, frame, size, along, look.margin + inset))
                .into(),
        );
    }
    layers
}

/// The part of the wallpaper behind `frame`: a band across the middle of the
/// screen, zoomed past its width so the bars and the desktop share one scale.
fn wallpaper_band(
    handle: &cosmic::widget::image::Handle,
    screen: [f32; 2],
    frame: [f32; 2],
) -> Option<cosmic::iced::Rectangle<u32>> {
    let cosmic::widget::image::Handle::Rgba { width, height, .. } = handle else {
        return None;
    };
    let image = [*width as f32, *height as f32];
    let [sw, sh] = [screen[0].max(1.), screen[1].max(1.)];
    // The visible part of the screen, matching the frame's shape.
    let mut seen = [
        sw / WALLPAPER_ZOOM,
        sw / WALLPAPER_ZOOM * frame[1] / frame[0],
    ];
    if seen[1] > sh {
        seen = [sh * frame[0] / frame[1], sh];
    }
    if seen[0] > sw {
        seen = [sw, sw * frame[1] / frame[0]];
    }
    let corner = [(sw - seen[0]) / 2., (sh - seen[1]) / 2.];
    // The desktop covers the screen with the wallpaper, centred.
    let cover = (sw / image[0]).max(sh / image[1]);
    let shift = [(image[0] * cover - sw) / 2., (image[1] * cover - sh) / 2.];
    let x = ((corner[0] + shift[0]) / cover).max(0.);
    let y = ((corner[1] + shift[1]) / cover).max(0.);
    let w = (seen[0] / cover).min(image[0] - x).max(1.);
    let h = (seen[1] / cover).min(image[1] - y).max(1.);
    Some(cosmic::iced::Rectangle {
        x: x as u32,
        y: y as u32,
        width: w as u32,
        height: h as u32,
    })
}

impl Settings {
    fn bar_paint(&self, draft: &PanelDraft) -> Paint {
        Bars::current(
            &self.config,
            self.desktop.islands.installation.installed(),
            self.desktop.bar_colors,
        )
        .draft(draft)
    }

    /// The same for every shape, size and edge, so a change never moves the
    /// control that made it.
    fn bar_closeup_height(&self) -> f32 {
        (self.window.height * 0.24)
            .clamp(120., 192.)
            .min(self.preview_cap())
    }

    pub(super) fn bar_closeup(&self) -> Element<'_, Message> {
        let accent = self.settings_accent();
        let screen = self.placement.screen();
        let editor = &self.desktop;
        let height = self.bar_closeup_height();
        responsive(move |available| {
            let frame = [available.width.max(1.), height];
            // The bar this page is about; the page of both has none.
            let subject = editor.current().filter(|_| self.page.bar().is_some());
            let mut layers: Vec<Element<'_, Message>> = vec![
                cosmic::widget::space()
                    .width(frame[0])
                    .height(frame[1])
                    .into(),
            ];
            // The already decoded wallpaper: no image work starts here.
            let band = self
                .home_preview()
                .and_then(|handle| Some((handle, wallpaper_band(handle, screen, frame)?)));
            match band {
                Some((handle, crop)) => layers.push(
                    cosmic::widget::image(handle.clone())
                        .crop(crop)
                        .width(frame[0])
                        .height(frame[1])
                        .content_fit(cosmic::iced::ContentFit::Cover)
                        .border_radius(10.)
                        .into(),
                ),
                None => layers.extend(self.home_backdrop(frame)),
            }
            // On a shared edge the bar nearer the screen edge has priority,
            // like cosmic-panel.
            let applets = subject
                .filter(|draft| draft.listed())
                .map(|draft| draft.applets());
            let editing = applets
                .as_ref()
                .and_then(|applets| applets.known())
                .filter(|_| {
                    !self.native_busy
                        && !editor.arranging()
                        && editor.writable()
                        && editor.recovery().is_none()
                })
                .map(|regions| Editing {
                    editor,
                    regions,
                    accent,
                });
            let mut bars: Vec<&PanelDraft> = PanelKind::ALL
                .into_iter()
                .filter_map(|kind| editor.draft(kind))
                .filter(|draft| draft.installed())
                .collect();
            bars.sort_by_key(|draft| std::cmp::Reverse(super::preview::bar_priority(draft)));
            let mut insets: Vec<(Anchor, f32)> = Vec::new();
            let mut drawn: Vec<Element<'_, Message>> = Vec::new();
            for draft in bars {
                let subject = subject.is_some_and(|subject| subject.kind() == draft.kind());
                let alpha = presence(draft);
                let other = Look::of(draft);
                let inset: f32 = insets
                    .iter()
                    .filter(|(edge, _)| *edge == other.anchor)
                    .map(|(_, depth)| depth)
                    .sum();
                let islands_on = editor.islands.installation.installed()
                    && draft.islands().known().is_some_and(|s| s.enabled);
                // Where both show side by side each opens its own page. On a
                // bar's page the other one is drawn only, never a way there.
                let on_press = (self.page == Page::Bars)
                    .then(|| Message::Page(Page::of_bar(draft.kind())));
                // A bar on another edge with priority shortens this one.
                let across: Vec<_> = insets
                    .iter()
                    .copied()
                    .filter(|(edge, _)| {
                        matches!(edge, Anchor::Top | Anchor::Bottom) != other.horizontal()
                    })
                    .collect();
                let area = free(frame, &across);
                let room = [area.width, area.height];
                let mut bar: Vec<Element<'_, Message>> = Vec::new();
                if islands_on {
                    bar.extend(islands(
                        draft,
                        &editor.catalog,
                        room,
                        inset,
                        alpha,
                        self.bar_paint(draft),
                        accent,
                        subject
                            .then_some(editor.islands.geometry.as_ref())
                            .flatten(),
                        subject.then_some(editor.islands.selected).flatten(),
                        &editor.island_output(),
                        on_press,
                        subject,
                        editing.filter(|_| subject),
                    ));
                } else {
                    bar.push(whole_bar(
                        draft,
                        &editor.catalog,
                        room,
                        inset,
                        alpha,
                        self.bar_paint(draft),
                        accent,
                        on_press,
                        editing.filter(|_| subject),
                    ));
                }
                drawn.push(
                    pin(stack(bar).width(room[0]).height(room[1]))
                        .position(area.position())
                        .into(),
                );
                if draft.listed() {
                    insets.push((other.anchor, other.depth()));
                }
            }
            // Where two edges meet, the bar with priority is on top.
            drawn.reverse();
            layers.extend(drawn);
            // The page of both says this in its table instead.
            if let Some(subject) = subject {
                let look = Look::of(subject);
                let free = free(frame, &insets);
                let hint = caption(subject).or_else(|| {
                    subject
                        .applets()
                        .known()
                        .is_some_and(|regions| editor.catalog.unpinned_list(regions))
                        .then_some("Open and pinned apps appear here")
                });
                if let Some(editor) = editing {
                    layers.push(editor.controls(&look, free, hint));
                } else if let Some(words) = hint {
                    layers.push(note(words, &look, free));
                }
            }
            container(stack(layers).width(frame[0]).height(frame[1]).clip(true))
                .width(Length::Fill)
                .height(frame[1])
                .class(cosmic::theme::Container::custom(|_| {
                    cosmic::iced::widget::container::Style {
                        border: Border {
                            radius: 10.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                }))
                .into()
        })
        .width(Length::Fill)
        .height(height)
        .into()
    }
}

/// Light words on a dark pill, readable on any wallpaper.
fn chip<'a>(words: impl Into<String>) -> cosmic::widget::Container<'a, Message, cosmic::Theme> {
    container(label(words.into(), 12., Color::WHITE))
        .padding([4, 10])
        .class(cosmic::theme::Container::custom(|_| {
            cosmic::iced::widget::container::Style {
                background: Some(Background::Color(Color::from_rgba(0.05, 0.05, 0.07, 0.72))),
                border: Border {
                    radius: 12.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        }))
}

/// The part of the picture no bar covers.
fn free(frame: [f32; 2], insets: &[(Anchor, f32)]) -> Rectangle {
    let mut free = Rectangle::with_size(cosmic::iced::Size::new(frame[0], frame[1]));
    for &(edge, depth) in insets {
        match edge {
            Anchor::Top => free.y += depth,
            Anchor::Left => free.x += depth,
            Anchor::Bottom | Anchor::Right => {}
        }
        if matches!(edge, Anchor::Top | Anchor::Bottom) {
            free.height = (free.height - depth).max(0.);
        } else {
            free.width = (free.width - depth).max(0.);
        }
    }
    free
}

/// A small chip on the far side from the bar.
fn note<'a>(words: &'static str, look: &Look, free: Rectangle) -> Element<'a, Message> {
    let chip = chip(words);
    let at = editing::opposite(look.anchor, free, 260., CHIP_HEIGHT);
    pin(container(chip).width(260.).align_x(match look.anchor {
        Anchor::Bottom | Anchor::Left => Alignment::End,
        _ => Alignment::Start,
    }))
    .position(at)
    .into()
}

/// What a bar is called in the setup wizard's picture, with what it does
/// when you aren't using it.
fn named(draft: &PanelDraft) -> String {
    let name = match draft.kind() {
        PanelKind::Dock => "Dock",
        PanelKind::Panel => "Panel",
    };
    match caption(draft) {
        Some(words) => format!("{name}: {}", words.to_lowercase()),
        None => name.to_string(),
    }
}

impl Settings {
    /// A single horizontal bar needs room for its caption and a little
    /// wallpaper. Keep a longer strip for a side dock or panel.
    pub(in crate::settings::view) fn single_bar_sample_height(&self, draft: &PanelDraft) -> f32 {
        let look = Look::of(draft);
        if look.horizontal() {
            (look.depth().max(look.thickness) + CHIP_HEIGHT + 24.).max(96.)
        } else {
            self.preview_cap().clamp(162., 248.)
        }
    }

    /// Named, read-only close-ups of the chosen bars on this wallpaper.
    /// Both Setup and Materials show the draft before it is saved.
    pub(in crate::settings::view) fn bars_sample<'a>(
        &'a self,
        drafts: Vec<PanelDraft>,
        style: Bars,
        wallpaper: Option<cosmic::widget::image::Handle>,
        height: f32,
    ) -> Element<'a, Message> {
        let accent = self.settings_accent();
        let screen = self.placement.screen();
        let editor = &self.desktop;
        let installed = style.installed;
        responsive(move |available| {
            let frame = [available.width.max(1.), height];
            let mut layers: Vec<Element<'_, Message>> = vec![
                cosmic::widget::space()
                    .width(frame[0])
                    .height(frame[1])
                    .into(),
            ];
            let band = wallpaper
                .as_ref()
                .and_then(|handle| Some((handle, wallpaper_band(handle, screen, frame)?)));
            match band {
                Some((handle, crop)) => layers.push(
                    cosmic::widget::image(handle.clone())
                        .crop(crop)
                        .width(frame[0])
                        .height(frame[1])
                        .content_fit(cosmic::iced::ContentFit::Cover)
                        .border_radius(10.)
                        .into(),
                ),
                None => layers.extend(self.home_backdrop(frame)),
            }
            // Bars sharing an edge stack outward by priority, like
            // cosmic-panel; a bar that is turned off is a faint shape.
            let mut bars: Vec<&PanelDraft> = drafts.iter().collect();
            bars.sort_by_key(|draft| std::cmp::Reverse(super::preview::bar_priority(draft)));
            let mut insets: Vec<(Anchor, f32, usize)> = Vec::new();
            let mut chips: Vec<Element<'_, Message>> = Vec::new();
            for draft in bars {
                let look = Look::of(draft);
                let at = insets.iter().position(|(edge, _, _)| *edge == look.anchor);
                let (inset, shared) = at.map_or((0., 0), |i| (insets[i].1, insets[i].2));
                let alpha = presence(draft);
                let islands_on = installed && draft.islands().known().is_some_and(|s| s.enabled);
                if islands_on {
                    layers.extend(islands(
                        draft,
                        &editor.catalog,
                        frame,
                        inset,
                        alpha,
                        style.draft(draft),
                        accent,
                        None,
                        None,
                        &editor.island_output(),
                        None,
                        false,
                        None,
                    ));
                } else {
                    layers.push(whole_bar(
                        draft,
                        &editor.catalog,
                        frame,
                        inset,
                        alpha,
                        style.draft(draft),
                        accent,
                        None,
                        None,
                    ));
                }
                let depth = if draft.listed() { look.depth() } else { 0. };
                match at {
                    Some(i) => {
                        insets[i].1 += depth;
                        insets[i].2 += 1;
                    }
                    None => insets.push((look.anchor, depth, 1)),
                }
                // Beside the bar, toward the middle of the picture. A second
                // bar on the same edge names itself at the other end.
                let off = inset + look.depth().max(look.thickness) + 8.;
                let centred = !look.extend && shared == 0;
                let along = match (centred, shared) {
                    (true, _) => Alignment::Center,
                    (false, 0) => Alignment::Start,
                    _ => Alignment::End,
                };
                let tag = chip(named(draft));
                let tag: Element<'_, Message> = if look.horizontal() {
                    let y = match look.anchor {
                        Anchor::Top => off,
                        _ => frame[1] - off - CHIP_HEIGHT,
                    };
                    pin(container(tag)
                        .width(frame[0])
                        .padding([0., 12.])
                        .align_x(along))
                    .position(Point::new(0., y))
                    .into()
                } else {
                    let x = match look.anchor {
                        Anchor::Left => off,
                        _ => 0.,
                    };
                    let width = (frame[0] - off).max(1.);
                    pin(container(tag)
                        .width(width)
                        .height(frame[1])
                        .padding([12., 0.])
                        .align_x(if look.anchor == Anchor::Left {
                            Alignment::Start
                        } else {
                            Alignment::End
                        })
                        .align_y(along))
                    .position(Point::new(x, 0.))
                    .into()
                };
                chips.push(tag);
            }
            layers.extend(chips);
            container(stack(layers).width(frame[0]).height(frame[1]).clip(true))
                .width(Length::Fill)
                .height(frame[1])
                .into()
        })
        .width(Length::Fill)
        .height(height)
        .into()
    }
}

/// A chip's height: 12 px words and its padding.
const CHIP_HEIGHT: f32 = 24.;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_activity_as_a_meter_in_a_narrow_slot_and_count_titles_before_overflow() {
        let draft = crate::settings::view::sharing::bar(
            PanelKind::Panel,
            &Default::default(),
            Color::BLACK,
        );
        let mut look = Look::of(&draft);
        look.anchor = Anchor::Top;
        let items = [
            Item::Activity,
            Item::Icon("icon".into()),
            Item::Words("Dec 23, 1:05 PM".into()),
        ];
        let full = run_length(&look, &items);
        assert_eq!(fit_run(&look, &items, full - 0.1), (3, false, full));
        let short = look.cell * 2. + look.spacing;
        assert_eq!(fit_run(&look, &items[..1], short), (1, false, short));
        assert_eq!(fit_run(&look, &items, short), (0, true, look.cell));
        let room = item_length(&look, &Item::Activity) + look.spacing + look.cell;
        let (visible, overflow, used) = fit_run(&look, &items, room + 0.1);
        assert_eq!((visible, overflow), (1, true));
        assert!((used - room).abs() < 0.1);
        look.anchor = Anchor::Left;
        assert_eq!(item_length(&look, &Item::Activity), look.cell);
    }
}
