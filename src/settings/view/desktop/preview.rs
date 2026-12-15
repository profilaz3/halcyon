//! Whole-desktop miniatures of both bars, for Setups and sharing. The Dock
//! and panel page draws its own close-up in `closeup`.
use super::*;
use cosmic::iced::Point;
use cosmic::iced::widget::{pin, stack};

use super::paint::{Bars, Paint};

/// Show the desktop's real handle, respecting its display scope. As
/// with applets, reserve a few pixels so it remains visible at small sizes.
pub(in crate::settings::view) fn edge_handle<'a>(
    config: &crate::config::Config,
    displays: &crate::displays::Registry,
    output: Option<&str>,
    screen: [f32; 2],
    scale: f32,
) -> Option<Element<'a, Message>> {
    use crate::config::edge_menu::Side;
    let menu = &config.edge_menu;
    if !menu.enabled || !menu.handle {
        return None;
    }
    let primary = displays.selected(config.widget_display.as_deref());
    let shown = output.and_then(|name| displays.unique(name));
    let main = match (primary, shown) {
        (Some(left), Some(right)) => left.handle == right.handle,
        _ => {
            output.is_none()
                || config
                    .widget_display
                    .as_deref()
                    .is_none_or(|d| Some(d) == output)
        }
    };
    let key = shown.and_then(|display| displays.key(display));
    if !menu.on_display(main, key.as_deref().or(output)) {
        return None;
    }
    let width = (menu.strip_thickness() as f32 * scale)
        .max(2.)
        .min(screen[0]);
    let [top, bottom] = menu.strip_margins(screen[1]);
    let x = if menu.side == Side::Left {
        0.
    } else {
        screen[0] - width
    };
    let handle = container(crate::app::edge_menu_handle(config).map(|_| Message::Preview))
        .id("preview-edge-handle")
        .width(width)
        .height((screen[1] - (top + bottom) as f32).max(1.));
    Some(pin(handle).position(Point::new(x, top as f32)).into())
}

/// Read the COSMIC values once, including when fitting the bars to a gap.
#[derive(Clone, Copy)]
struct BarDimensions {
    anchor: Anchor,
    thickness: f32,
    margin: Option<f32>,
}

impl BarDimensions {
    fn read(draft: &PanelDraft) -> Self {
        let size = draft.size().known().cloned().unwrap_or(PanelSize::M);
        let padding = draft.padding().known().copied().unwrap_or(4) as f32;
        Self {
            anchor: draft.anchor().known().copied().unwrap_or(Anchor::Bottom),
            thickness: size.thickness() as f32 + padding * 2.,
            margin: draft
                .floating()
                .known()
                .copied()
                .unwrap_or(false)
                .then(|| f32::from(draft.margin().known().copied().unwrap_or(4))),
        }
    }

    fn scaled(self, scale: f32) -> (Anchor, f32, f32) {
        let zoom = (scale * 1.5).max(0.1);
        let thickness = (self.thickness * zoom).clamp(9., 36.);
        let margin = self
            .margin
            .map_or(0., |gap| (gap * zoom).max((scale * 10.).clamp(1.5, 3.)));
        (self.anchor, thickness, margin)
    }
}

fn bar_metrics(draft: &PanelDraft, scale: f32) -> (Anchor, f32, f32) {
    BarDimensions::read(draft).scaled(scale)
}

/// Bars sharing an edge stack at one scale. Each other edge keeps its own
/// scale so a taller panel never resizes an untouched dock at the bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::settings::view) struct BarScale([f32; 4]);

impl From<f32> for BarScale {
    fn from(scale: f32) -> Self {
        Self([scale; 4])
    }
}

impl BarScale {
    fn edge(anchor: Anchor) -> usize {
        match anchor {
            Anchor::Top => 0,
            Anchor::Right => 1,
            Anchor::Bottom => 2,
            Anchor::Left => 3,
        }
    }

    fn for_bar(self, draft: &PanelDraft) -> f32 {
        self.0[Self::edge(draft.anchor().known().copied().unwrap_or(Anchor::Bottom))]
    }
}

/// Space a maximized or tiled window leaves free, in top/right/bottom/left order.
/// A bar that always hides reserves no space for a window.
pub(in crate::settings::view) fn edge_insets(
    drafts: &[&PanelDraft],
    scale: impl Into<BarScale>,
) -> [f32; 4] {
    let bars = drafts
        .iter()
        .copied()
        .filter(|draft| draft.listed() && draft.autohide().known() != Some(&AutoHide::Always))
        .map(BarDimensions::read);
    bar_depths(bars, scale.into())
}

fn bar_depths(bars: impl Iterator<Item = BarDimensions>, scale: BarScale) -> [f32; 4] {
    let mut insets = [0.; 4];
    for bar in bars {
        let edge = BarScale::edge(bar.anchor);
        let (_, thickness, margin) = bar.scaled(scale.0[edge]);
        insets[edge] += thickness + 2. * margin;
    }
    insets
}

/// Miniatures enlarge applets for legibility. On a small monitor this can
/// put the panel over Weather, or the dock over the end of a list. Reduce
/// the enlargement before moving any widgets or changing their drag scale.
pub(in crate::settings::view) fn bar_scale(
    drafts: &[&PanelDraft],
    screen: [f32; 2],
    scale: f32,
    cards: impl Iterator<Item = (Point, [f32; 2])>,
) -> BarScale {
    let mut room = [screen[1], screen[0], screen[1], screen[0]];
    for (at, [width, height]) in cards {
        let gaps = [
            at.y,
            screen[0] - at.x - width,
            screen[1] - at.y - height,
            at.x,
        ];
        for (edge, gap) in room.iter_mut().zip(gaps) {
            *edge = edge.min((gap - 1.).max(0.));
        }
    }
    // Include auto-hidden bars here because the illustration shows them.
    let bars: Vec<_> = drafts
        .iter()
        .copied()
        .filter(|d| d.listed())
        .map(BarDimensions::read)
        .collect();
    let depths = |zoom| bar_depths(bars.iter().copied(), BarScale(zoom));
    let mut large = [scale; 4];
    let desired = depths(large);
    let mut small = std::array::from_fn(|i| {
        if desired[i] <= room[i] {
            scale
        } else {
            scale.min(0.1 / 1.5)
        }
    });
    if small == large {
        return BarScale(large);
    }
    // The icon and margin floors make the depth piecewise linear. Fit all
    // four edges in one pass to within a fraction of a logical pixel.
    for _ in 0..7 {
        let mid = std::array::from_fn(|i| (small[i] + large[i]) * 0.5);
        let depth = depths(mid);
        for i in 0..4 {
            if depth[i] <= room[i] {
                small[i] = mid[i];
            } else {
                large[i] = mid[i];
            }
        }
    }
    BarScale(small)
}

/// The band each listed bar of `drafts` occupies along its edge on the
/// miniature, as `(kind, position, size)`, stacked like [`bars_on_output`]
/// draws them. Used to ring a bar the parts list points at.
pub(in crate::settings::view) fn bar_bands(
    installed_islands: bool,
    catalog: &AppletCatalog,
    drafts: &[&PanelDraft],
    screen: [f32; 2],
    scales: BarScale,
) -> Vec<(PanelKind, Point, [f32; 2])> {
    let mut bars: Vec<&PanelDraft> = drafts.iter().copied().filter(|d| d.listed()).collect();
    bars.sort_by_key(|draft| std::cmp::Reverse(bar_priority(draft)));
    let mut bands = Vec::new();
    for (index, draft) in bars.iter().enumerate() {
        let scale = scales.for_bar(draft);
        let (anchor, thickness, margin) = bar_metrics(draft, scale);
        let offset: f32 = bars[..index]
            .iter()
            .map(|other| bar_metrics(other, scale))
            .filter(|(edge, _, _)| *edge == anchor)
            .map(|(_, thickness, margin)| thickness + margin)
            .sum();
        if !installed_islands || !draft.islands().known().is_some_and(|s| s.enabled) {
            let icons = preview_icons(draft, catalog);
            let (_, at, size) =
                strip_geometry(draft, icons.each_ref().map(Vec::len), screen, scale, offset);
            bands.push((draft.kind(), at, size));
            continue;
        }
        let depth = thickness + 2. * margin;
        let (position, size) = match anchor {
            Anchor::Top => (Point::new(0., offset), [screen[0], depth]),
            Anchor::Bottom => (
                Point::new(0., screen[1] - offset - depth),
                [screen[0], depth],
            ),
            Anchor::Left => (Point::new(offset, 0.), [depth, screen[1]]),
            Anchor::Right => (
                Point::new(screen[0] - offset - depth, 0.),
                [depth, screen[1]],
            ),
        };
        bands.push((draft.kind(), position, size));
    }
    bands
}

/// cosmic-panel's `get_priority`: on a shared edge, higher priority sits
/// closer to the screen edge.
pub(super) fn bar_priority(draft: &PanelDraft) -> u32 {
    let mut priority = 0;
    if draft.extend().known().copied().unwrap_or(true) {
        priority += 10000;
    }
    if draft
        .autohide()
        .known()
        .is_none_or(|mode| *mode == AutoHide::Never)
    {
        priority += 1000;
    }
    if draft.margin().known().copied().unwrap_or(0) == 0 {
        priority += 200;
    }
    if !draft.floating().known().copied().unwrap_or(false) {
        priority += 100;
    }
    if draft.kind() == PanelKind::Panel {
        priority += 10;
    }
    priority
}

/// Sizes and positions in the long axis of an ordinary preview bar.
struct Strip {
    length: f32,
    starts: [f32; 3],
    shown: [usize; 3],
    icon: u16,
    spacing: u16,
}

impl Strip {
    fn new(counts: [usize; 3], thickness: f32, available: f32, spacing: u16, extend: bool) -> Self {
        let available = available.max(1.);
        let icon = (thickness * 0.6).clamp(7., 22.).min(available) as u16;
        let pad = (thickness * 0.25)
            .clamp(2., 8.)
            .min((available - f32::from(icon)) / 2.);
        let gap = (thickness * 0.3).clamp(3., 8.);
        let widths = |shown: [usize; 3]| {
            shown.map(|n| {
                n as f32 * f32::from(icon) + n.saturating_sub(1) as f32 * f32::from(spacing)
            })
        };
        let natural = |shown: [usize; 3]| {
            widths(shown).iter().sum::<f32>()
                + shown.iter().filter(|n| **n > 0).count().saturating_sub(1) as f32 * gap
                + 2. * pad
        };
        let mut shown = counts;
        while natural(shown) > available {
            let Some(n) = shown.iter_mut().filter(|n| **n > 0).max()
            else {
                break;
            };
            *n -= 1;
        }
        let length = if extend {
            available
        } else {
            natural(shown).max(thickness).min(available)
        };
        let [left, middle, right] = widths(shown);
        let starts = if extend {
            let lo = pad + left + if left > 0. { gap } else { 0. };
            let hi = length - pad - right - middle - if right > 0. { gap } else { 0. };
            [
                pad,
                ((length - middle) / 2.).clamp(lo, hi.max(lo)),
                length - pad - right,
            ]
        } else {
            let mut at = (length - natural(shown)) / 2. + pad;
            widths(shown).map(|w| {
                let start = at;
                if w > 0. {
                    at += w + gap;
                }
                start
            })
        };
        Self {
            length,
            starts,
            shown,
            icon,
            spacing,
        }
    }
}

fn preview_icons(draft: &PanelDraft, catalog: &AppletCatalog) -> [Vec<String>; 3] {
    Region::ALL.map(|region| {
        draft
            .applets()
            .known()
            .into_iter()
            .flat_map(|regions| regions.list(region).iter())
            .flat_map(|id| catalog.icons(id))
            .collect()
    })
}

fn strip_geometry(
    draft: &PanelDraft,
    counts: [usize; 3],
    screen: [f32; 2],
    scale: f32,
    offset: f32,
) -> (Strip, Point, [f32; 2]) {
    let (anchor, thickness, margin) = bar_metrics(draft, scale);
    let major = if anchor.horizontal() {
        screen[0]
    } else {
        screen[1]
    };
    let zoom = (scale * 1.5).max(0.2);
    let spacing =
        (draft.spacing().known().copied().unwrap_or(0) as f32 * zoom + 2.).min(10.) as u16;
    let strip = Strip::new(
        counts,
        thickness,
        major - 2. * margin,
        spacing,
        draft.extend().known().copied().unwrap_or(true),
    );
    let along = (major - strip.length) / 2.;
    let inset = margin + offset;
    let at = match anchor {
        Anchor::Top => Point::new(along, inset),
        Anchor::Bottom => Point::new(along, screen[1] - thickness - inset),
        Anchor::Left => Point::new(inset, along),
        Anchor::Right => Point::new(screen[0] - thickness - inset, along),
    };
    let size = if anchor.horizontal() {
        [strip.length, thickness]
    } else {
        [thickness, strip.length]
    };
    (strip, at, size)
}

/// One bar drawn to scale on the miniature screen, `offset` pixels in from
/// its edge when another bar shares that edge.
fn preview_bar<'a>(
    style: Bars,
    draft: &PanelDraft,
    catalog: &AppletCatalog,
    selected: bool,
    screen: [f32; 2],
    scale: f32,
    offset: f32,
    accent: Color,
    on_press: Option<Message>,
    output: &str,
) -> Element<'a, Message> {
    let paint = style.draft(draft);
    if style.installed && draft.islands().known().is_some_and(|s| s.enabled) {
        return preview_islands(
            paint, draft, catalog, screen, scale, offset, accent, on_press, None, None, output, false,
        );
    }
    let (anchor, thickness, _) = bar_metrics(draft, scale);
    let horizontal = anchor.horizontal();
    let zoom = (scale * 1.5).max(0.2);
    let presence = if draft.autohide().known() == Some(&AutoHide::Always) {
            0.45
        } else {
            1.
        };
    let radius = (draft.radius().known().copied().unwrap_or(0) as f32 * zoom).min(thickness / 2.);
    let background = paint.color;
    let groups = preview_icons(draft, catalog);
    let (strip, position, [width, height]) = strip_geometry(
        draft,
        groups.each_ref().map(Vec::len),
        screen,
        scale,
        offset,
    );
    let mut runs = vec![cosmic::widget::space().width(width).height(height).into()];
    for (i, names) in groups.into_iter().enumerate() {
        let count = strip.shown[i];
        if count == 0 {
            continue;
        }
        let overflow = names.len() > count;
        let icons: Vec<Element<'a, Message>> = names
            .into_iter()
            .take(count)
            .enumerate()
            .map(|(k, name)| {
                let name = if overflow && k + 1 == count {
                    "view-more-symbolic".into()
                } else {
                    name
                };
                icon::from_name(name).size(strip.icon).icon().into()
            })
            .collect();
        let cross = (thickness - f32::from(strip.icon)) / 2.;
        let (run, at): (Element<'a, Message>, Point) = if horizontal {
            (
                row::with_children(icons).spacing(strip.spacing).into(),
                Point::new(strip.starts[i], cross),
            )
        } else {
            (
                column::with_children(icons).spacing(strip.spacing).into(),
                Point::new(cross, strip.starts[i]),
            )
        };
        runs.push(pin(run).position(at).into());
    }
    let content = stack(runs).width(width).height(height);
    let border = if selected {
        Color { a: 0.95, ..accent }
    } else {
        Color::from_rgba(1., 1., 1., 0.10)
    };
    let bar = container(content)
        .width(width)
        .height(height)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .clip(true)
        .class(cosmic::theme::Container::custom(move |_| {
            cosmic::iced::widget::container::Style {
                icon_color: Some(crate::desktop_theme::ink(Color::WHITE, background)),
                text_color: Some(crate::desktop_theme::ink(Color::WHITE, background)),
                background: Some(paint.background(presence)),
                border: Border {
                    color: border,
                    width: if selected { 1.5 } else { 1. },
                    radius: radius.into(),
                },
                ..Default::default()
            }
        }));
    match on_press {
        Some(message) => pin(cosmic::widget::tooltip(
            button::custom(bar)
                .class(super::super::home::hotspot(accent, radius))
                .padding(0)
                .on_press(message)
                .width(width)
                .height(height),
            text::body(match draft.kind() {
                PanelKind::Dock => "Dock",
                PanelKind::Panel => "Panel",
            }),
            cosmic::widget::tooltip::Position::Bottom,
        ))
        .position(position)
        .into(),
        None => pin(bar).position(position).into(),
    }
}

fn preview_islands<'a>(
    paint: Paint,
    draft: &PanelDraft,
    catalog: &AppletCatalog,
    screen: [f32; 2],
    scale: f32,
    offset: f32,
    accent: Color,
    on_press: Option<Message>,
    measured: Option<&dock_islands_core::Layout>,
    selected: Option<dock_islands_core::Section>,
    output: &str,
    select_sections: bool,
) -> Element<'a, Message> {
    use dock_islands_core::{Section, Span};
    // Live measurements belong to the applied applets and size. Once those
    // change, estimate the draft so added/empty regions preview immediately.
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
    let settings = draft.islands().known().cloned().unwrap_or_default();
    let (anchor, thickness, margin) = bar_metrics(draft, scale);
    let horizontal = anchor.horizontal();
    let major = if horizontal { screen[0] } else { screen[1] };
    let logical = measured
        .filter(|l| l.bounds.length > 0.)
        .map_or(major as f64 / scale as f64, |l| l.bounds.length);
    let natural = measured
        .filter(|l| l.spans.iter().any(Option::is_some))
        .map_or_else(
            || crate::settings::desktop::islands::preview_lengths(draft, catalog),
            |l| l.spans.map(|span| span.map_or(0., |span| span.length)),
        );
    let layout = dock_islands_core::resolve(
        &settings,
        output,
        Span {
            start: 0.,
            length: logical,
        },
        natural,
        32.,
    );
    let ratio = (major - margin * 2.) as f64 / logical.max(1.);
    // The positions and lengths above use desktop proportions. Keep the
    // cross-axis proportional too; the general bar preview exaggerates it
    // and would turn small one-applet islands into tall vertical pills.
    let thickness = thickness.min(
        layout
            .spans
            .iter()
            .flatten()
            .map(|span| (span.length * ratio) as f32)
            .fold(thickness, f32::min),
    );
    let regions = draft.applets().known().cloned().unwrap_or_default();
    let color = paint.color;
    let mut layers = Vec::new();
    for (i, span) in layout.spans.iter().enumerate() {
        let Some(span) = span else {
            continue;
        };
        let length = (span.length * ratio) as f32;
        let (w, h) = if horizontal {
            (length, thickness)
        } else {
            (thickness, length)
        };
        let major_length = if horizontal { w } else { h };
        let spacing = (4. * scale).clamp(0.5, 2.);
        let ids: Vec<String> = regions
            .list(Region::ALL[i])
            .iter()
            .flat_map(|id| catalog.icons(id))
            .collect();
        let (icon_size, capacity) = island_icons(major_length, thickness, spacing, ids.len());
        let icons: Vec<Element<'a, Message>> = ids
            .iter()
            .take(capacity)
            .enumerate()
            .map(|(n, name)| {
                let name = if ids.len() > capacity && n + 1 == capacity {
                    "view-more-symbolic".to_string()
                } else {
                    name.clone()
                };
                icon::from_name(name).size(icon_size).icon().into()
            })
            .collect();
        let content: Element<'a, Message> = if horizontal {
            row::with_children(icons)
                .spacing(spacing)
                .align_y(Alignment::Center)
                .into()
        } else {
            column::with_children(icons)
                .spacing(spacing)
                .align_x(Alignment::Center)
                .into()
        };
        let is_selected = selected == Some(Section::ALL[i]);
        let radius =
            (draft.radius().known().copied().unwrap_or(12) as f32 * scale * 2.).min(thickness / 2.);
        let bg = container(content)
            .width(w)
            .height(h)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .clip(true)
            .class(cosmic::theme::Container::custom(move |_| {
                cosmic::iced::widget::container::Style {
                    icon_color: Some(crate::desktop_theme::ink(Color::WHITE, color)),
                    text_color: Some(crate::desktop_theme::ink(Color::WHITE, color)),
                    background: Some(paint.background(1.)),
                    border: Border {
                        color: if is_selected {
                            accent
                        } else {
                            Color::from_rgba(1., 1., 1., 0.18)
                        },
                        width: if is_selected { 2. } else { 1. },
                        radius: radius.into(),
                    },
                    ..Default::default()
                }
            }));
        let along = margin + (span.start * ratio) as f32;
        let pos = match anchor {
            Anchor::Top => Point::new(along, margin + offset),
            Anchor::Bottom => Point::new(along, screen[1] - h - margin - offset),
            Anchor::Left => Point::new(margin + offset, along),
            Anchor::Right => Point::new(screen[0] - w - margin - offset, along),
        };
        let message = on_press.clone().or_else(|| {
            select_sections.then(|| {
                edit(Edit::Islands(
                    crate::settings::desktop::islands::Edit::Select(Section::ALL[i]),
                ))
            })
        });
        let island: Element<'a, Message> = match message {
            Some(message) => button::custom(bg)
                .padding(0)
                .class(super::super::home::hotspot(accent, radius))
                .on_press(message)
                .width(w)
                .height(h)
                .into(),
            None => bg.into(),
        };
        layers.push(pin(island).position(pos).into());
    }
    stack(layers).width(screen[0]).height(screen[1]).into()
}

/// The listed bars of `drafts` on a miniature screen. Bars sharing an edge
/// stack outward by priority, like cosmic-panel; `selected` is drawn last,
/// above the other, and outlined. With `on_press`, each bar is a link.
pub(in crate::settings::view) fn bars<'a>(
    style: Bars,
    drafts: Vec<&PanelDraft>,
    catalog: &AppletCatalog,
    selected: Option<PanelKind>,
    screen: [f32; 2],
    scale: impl Into<BarScale>,
    accent: Color,
    on_press: Option<fn(PanelKind) -> Message>,
) -> Vec<Element<'a, Message>> {
    bars_on_output(
        style,
        drafts,
        catalog,
        selected,
        screen,
        scale,
        accent,
        &|kind| on_press.map(|message| message(kind)),
        "",
    )
}

/// [`bars`] on one output. `on_press` says what a press on each bar sends;
/// a bar it gives nothing for is drawn only.
pub(in crate::settings::view) fn bars_on_output<'a>(
    style: Bars,
    drafts: Vec<&PanelDraft>,
    catalog: &AppletCatalog,
    selected: Option<PanelKind>,
    screen: [f32; 2],
    scale: impl Into<BarScale>,
    accent: Color,
    on_press: &dyn Fn(PanelKind) -> Option<Message>,
    output: &str,
) -> Vec<Element<'a, Message>> {
    let mut bars: Vec<&PanelDraft> = drafts.into_iter().filter(|draft| draft.listed()).collect();
    bars.sort_by_key(|draft| std::cmp::Reverse(bar_priority(draft)));
    let mut offsets = Vec::new();
    let scales = scale.into();
    for (index, draft) in bars.iter().enumerate() {
        let scale = scales.for_bar(draft);
        let (anchor, _, _) = bar_metrics(draft, scale);
        let offset: f32 = bars[..index]
            .iter()
            .map(|other| bar_metrics(other, scale))
            .filter(|(edge, _, _)| *edge == anchor)
            .map(|(_, thickness, margin)| thickness + margin)
            .sum();
        offsets.push((*draft, offset, scale));
    }
    offsets.sort_by_key(|(draft, _, _)| Some(draft.kind()) == selected);
    offsets
        .into_iter()
        .map(|(draft, offset, scale)| {
            preview_bar(
                style,
                draft,
                catalog,
                Some(draft.kind()) == selected,
                screen,
                scale,
                offset,
                accent,
                on_press(draft.kind()),
                output,
            )
        })
        .collect()
}

/// At miniature scales the bar thickness is exaggerated. Fit icons to
/// the actual span before reserving an ellipsis for genuine overflow.
fn island_icons(length: f32, thickness: f32, spacing: f32, count: usize) -> (u16, usize) {
    let room = (length - 4.).max(1.);
    let fit = (room + spacing) / count.max(1) as f32 - spacing;
    let size = (thickness * 0.58).min(fit).clamp(7., 20.).min(room) as u16;
    let capacity = ((room + spacing) / (f32::from(size) + spacing))
        .floor()
        .max(1.) as usize;
    (size, capacity)
}

#[cfg(test)]
mod tests {
    use super::{Anchor, PanelKind, Point, Strip, bar_scale, edge_insets};

    #[test]
    fn miniature_bars_leave_room_for_the_cards_and_keep_their_size_when_clear() {
        use crate::settings::view::sharing;
        let screen = [410., 300.];
        let scale = 0.5;
        let [mut panel, mut dock] = [PanelKind::Panel, PanelKind::Dock]
            .map(|kind| sharing::bar(kind, &Default::default(), cosmic::iced::Color::BLACK));
        for bar in [&mut panel, &mut dock] {
            bar.set_floating(true);
            bar.set_margin(6);
            bar.set_padding(8);
        }
        panel.set_anchor(Anchor::Top);
        dock.set_anchor(Anchor::Bottom);
        let cards = [(Point::new(214., 24.), [175., 252.])];
        let bars = [&panel, &dock];
        assert!(edge_insets(&bars, scale)[0] > 24.);
        let fitted = bar_scale(&bars, screen, scale, cards.into_iter());
        let [top, _, bottom, _] = edge_insets(&bars, fitted);
        assert!((16.0..=23.).contains(&top));
        assert!((16.0..=23.).contains(&bottom));
        assert_eq!(
            bar_scale(&bars, screen, scale, std::iter::empty()),
            scale.into()
        );

        // Move the card up to the panel. The bottom dock has plenty of
        // room and must keep its original size during a panel-only change.
        let cards_at_top = [(Point::new(214., 12.), [175., 120.])];
        let near_top = bar_scale(&bars, screen, scale, cards_at_top.into_iter());
        assert!(near_top.for_bar(&panel) < scale);
        assert_eq!(near_top.for_bar(&dock), scale);

        panel.set_anchor(Anchor::Right);
        let side = [&panel];
        let fitted = bar_scale(&side, screen, scale, cards.into_iter());
        assert!(edge_insets(&side, fitted)[1] <= 20.);
    }

    #[test]
    fn island_docks_show_the_pinned_apps_at_compact_and_full_sizes() {
        use crate::desktop::applets::AppletCatalog;
        use crate::desktop::panels::{MAGNIFYING_APP_LIST, PanelSize, Regions, STOCK_APP_LIST};
        use crate::settings::{desktop::islands::preview_lengths, view::sharing};
        let mut dock = sharing::bar(
            PanelKind::Dock,
            &Default::default(),
            cosmic::iced::Color::BLACK,
        );
        dock.set_size(PanelSize::M);
        dock.set_padding(4);
        dock.set_spacing(0);
        let empty = AppletCatalog::default();
        let pinned = empty.clone().with_pinned(vec!["app".into(); 6]);
        for list in [STOCK_APP_LIST, MAGNIFYING_APP_LIST] {
            dock.set_applets(&Regions {
                center: vec![
                    "com.system76.CosmicPanelWorkspacesButton".into(),
                    "com.system76.CosmicPanelAppButton".into(),
                    list.into(),
                ],
                ..Default::default()
            });
            let lengths = preview_lengths(&dock, &pinned);
            let width = PanelSize::M.thickness() as f64;
            assert_eq!(lengths, [0., 8. * width + 8., 0.]);
            assert_eq!(preview_lengths(&dock, &empty)[1], 3. * width + 8.);
            for scale in [0.2, 0.32, 0.53] {
                let length = lengths[1] as f32 * scale;
                let (_, height, _) = super::bar_metrics(&dock, scale);
                let spacing = (4. * scale).clamp(0.5, 2.);
                let (size, capacity) = super::island_icons(length, height, spacing, 8);
                assert!(capacity >= 8);
                assert!(f32::from(size) * 8. + 7. * spacing <= length);
            }
        }
        let (size, capacity) = super::island_icons(65., 20., 1., 24);
        assert_eq!(size, 7);
        assert!(capacity < 24);
    }

    #[test]
    fn compact_preview_fits_icons_with_equal_end_padding() {
        for counts in [[0, 9, 0], [3, 0, 4], [2, 5, 1], [0, 0, 1], [0, 200, 0]] {
            let strip = Strip::new(counts, 24., 240., 2, false);
            let mut occupied = (0..3).filter(|i| strip.shown[*i] > 0);
            let first = occupied.next().unwrap();
            let last = occupied.last().unwrap_or(first);
            let end = strip.starts[last]
                + (strip.shown[last] * strip.icon as usize
                    + (strip.shown[last] - 1) * strip.spacing as usize) as f32;
            assert!((strip.starts[first] - (strip.length - end)).abs() < 0.01);
            assert!(strip.length <= 240.);
        }
        let panel = Strip::new([2, 1, 6], 24., 480., 2, true);
        assert_eq!(panel.starts[1] + f32::from(panel.icon) / 2., 240.);
    }
}
