//! The Data tiles card: each tile's label, its value as text, a bar, a dial
//! or a line, and a word when the value may be old or couldn't be read.
use super::{Action, card_title, chip, fill, frame_inset, label, line, mix, press, track, warning};
use crate::config::{Config, Palette};
use crate::tiles::{Reading, Show, State, Tile};
use cosmic::Element;
use cosmic::iced::{Alignment, Color, Length, Point, Radians, Rectangle, mouse, widget::canvas};
use cosmic::widget::{column, container, icon, row};
use std::time::{Duration, SystemTime};

const TITLE: f32 = 26.;
const TITLE_GAP: f32 = 8.;
const TILE_GAP: f32 = 10.;
const TWO_LINES: f32 = 42.;
const GAUGE: f32 = 46.;
const GRAPH: f32 = 28.;

fn height(show: Show) -> f32 {
    match show {
        Show::Text => TWO_LINES,
        Show::Progress { .. } => TWO_LINES + 10.,
        Show::Gauge { .. } => GAUGE,
        Show::Graph => TWO_LINES + 4. + GRAPH,
    }
}

/// The card's size for these tiles: one under another.
pub fn size(tiles: &[Tile]) -> [f32; 2] {
    if tiles.is_empty() {
        return [300., 128.];
    }
    let body: f32 =
        tiles.iter().map(|t| height(t.show)).sum::<f32>() + TILE_GAP * (tiles.len() - 1) as f32;
    [
        300.,
        f32::from(crate::widget_style::PADDING) * 2. + TITLE + TITLE_GAP + body,
    ]
}

/// "5 min", "2 h": how long ago, in the card's few words.
fn age(duration: Duration) -> String {
    let minutes = duration.as_secs() / 60;
    match minutes {
        0 => "under a minute".into(),
        1..=59 => format!("{minutes} min"),
        60..=2879 => format!("{} h", minutes / 60),
        _ => format!("{} days", minutes / 1440),
    }
}

/// What a tile says beside its label, and whether it is a warning.
fn status(tile: &Tile, reading: Option<&Reading>, now: SystemTime) -> Option<(String, bool)> {
    let reading = reading?;
    let old = reading.stale(tile, now);
    match (&reading.value, &reading.problem) {
        (Some(_), Some(problem)) => Some((
            format!("{} · {} old", problem.text(), age(old.unwrap_or_default())),
            true,
        )),
        (Some(_), None) => old.map(|old| (format!("Unchanged for {}", age(old)), false)),
        _ => None,
    }
}

struct Dial {
    fraction: f32,
    color: Color,
    track: Color,
}
impl<M> canvas::Program<M, cosmic::Theme> for Dial {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &cosmic::Renderer,
        _: &cosmic::Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let center = Point::new(bounds.width / 2., bounds.height / 2.);
        let radius = bounds.width.min(bounds.height) / 2. - 4.;
        // Three quarters of a turn, open at the bottom.
        let start = std::f32::consts::PI * 0.75;
        let sweep = std::f32::consts::PI * 1.5;
        let arc = |to: f32| {
            canvas::Path::new(|b| {
                b.arc(canvas::path::Arc {
                    center,
                    radius,
                    start_angle: Radians(start),
                    end_angle: Radians(start + sweep * to),
                })
            })
        };
        let stroke = |color| {
            canvas::Stroke::default()
                .with_width(5.)
                .with_color(color)
                .with_line_cap(canvas::LineCap::Round)
        };
        frame.stroke(&arc(1.), stroke(self.track));
        if self.fraction > 0. {
            frame.stroke(&arc(self.fraction.clamp(0., 1.)), stroke(self.color));
        }
        vec![frame.into_geometry()]
    }
}

struct Line<'a> {
    values: &'a std::collections::VecDeque<f64>,
    color: Color,
}
impl<M> canvas::Program<M, cosmic::Theme> for Line<'_> {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &cosmic::Renderer,
        _: &cosmic::Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        if self.values.len() < 2 {
            // The first reading: a dot where the line will start from.
            if !self.values.is_empty() {
                let at = Point::new(bounds.width - 3., bounds.height / 2.);
                frame.fill(&canvas::Path::circle(at, 2.4), self.color);
            }
            return vec![frame.into_geometry()];
        }
        let low = self.values.iter().copied().fold(f64::INFINITY, f64::min);
        let high = self
            .values
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        let spread = high - low;
        let step = (bounds.width - 6.).max(0.) / (crate::tiles::HISTORY - 1) as f32;
        // The newest reading sits at the right edge; older ones lead to it.
        let first = crate::tiles::HISTORY - self.values.len();
        let points: Vec<Point> = self
            .values
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let y = if spread > 0. {
                    (1. - (v - low) / spread) as f32
                } else {
                    0.5
                };
                Point::new(
                    3. + (first + i) as f32 * step,
                    3. + y * (bounds.height - 6.).max(0.),
                )
            })
            .collect();
        let path = canvas::Path::new(|b| {
            b.move_to(points[0]);
            for &point in &points[1..] {
                b.line_to(point);
            }
        });
        frame.fill(
            &canvas::Path::circle(points[points.len() - 1], 2.4),
            self.color,
        );
        frame.stroke(
            &path,
            canvas::Stroke::default()
                .with_width(1.8)
                .with_color(self.color),
        );
        vec![frame.into_geometry()]
    }
}

fn value_line<'a, M: 'a>(tile: &Tile, reading: Option<&Reading>, p: Palette) -> Element<'a, M> {
    let Some(reading) = reading else {
        return line("Reading…", 14., p.muted);
    };
    match (&reading.value, &reading.problem) {
        (Some(value), _) => {
            let size = if value.number().is_some() { 20. } else { 17. };
            let mut parts = vec![line(value.text(), size, p.foreground)];
            if !tile.unit.is_empty() {
                parts.push(label(tile.unit.clone(), 13., p.muted));
            }
            row::with_children(parts)
                .spacing(4)
                .align_y(Alignment::Center)
                .height(Length::Fixed(26.))
                .into()
        }
        (None, Some(problem)) => container(line(problem.text(), 14., warning()))
            .height(Length::Fixed(26.))
            .align_y(Alignment::Center)
            .into(),
        (None, None) => container(line("Reading…", 14., p.muted))
            .height(Length::Fixed(26.))
            .align_y(Alignment::Center)
            .into(),
    }
}

fn tile_view<'a, M: 'a>(
    tile: &'a Tile,
    reading: Option<&'a Reading>,
    p: Palette,
    now: SystemTime,
    show_updated: bool,
    available: f32,
) -> Element<'a, M> {
    let mut top = vec![
        container(line(tile.label.clone(), 13., p.muted))
            .width(Length::Fill)
            .into(),
    ];
    if let Some((words, warn)) = status(tile, reading, now) {
        top.push(line(words, 12., if warn { warning() } else { p.muted }));
    } else if show_updated && let Some(at) = reading.and_then(|r| r.read_at) {
        let age = age(now.duration_since(at).unwrap_or_default());
        top.push(line(format!("{age} ago"), 12., p.muted));
    }
    let top = row::with_children(top)
        .spacing(6)
        .height(Length::Fixed(16.))
        .align_y(Alignment::Center);
    let lines = column::with_children(vec![top.into(), value_line(tile, reading, p)]);
    let number = reading.and_then(|r| r.value.as_ref()?.number());
    let accent = p.accent;
    let quiet = mix(p.accent, p.background, 0.12);
    match tile.show {
        Show::Text => lines.into(),
        Show::Progress { max } => column::with_children(vec![
            lines.into(),
            container(track(number.map_or(0., |n| (n / max) as f32), accent, p))
                .padding([6, 0, 0, 0])
                .into(),
        ])
        .into(),
        Show::Gauge { min, max } => row::with_children(vec![
            canvas::Canvas::new(Dial {
                fraction: number.map_or(0., |n| ((n - min) / (max - min)) as f32),
                color: accent,
                track: quiet,
            })
            .width(Length::Fixed(GAUGE))
            .height(Length::Fixed(GAUGE))
            .into(),
            container(lines).width(Length::Fill).into(),
        ])
        .spacing(10)
        .align_y(Alignment::Center)
        .height(Length::Fixed(GAUGE))
        .into(),
        Show::Graph if available < TWO_LINES + 14. => lines.into(),
        Show::Graph => {
            let plot_height = (available - TWO_LINES - 4.).min(GRAPH + 20.);
            let graph: Element<'a, M> = match reading {
                Some(r) => canvas::Canvas::new(Line {
                    values: &r.history,
                    color: accent,
                })
                .width(Length::Fill)
                .height(Length::Fixed(plot_height))
                .into(),
                None => container(fill()).height(Length::Fixed(plot_height)).into(),
            };
            column::with_children(vec![lines.into(), graph])
                .spacing(4)
                .into()
        }
    }
}

/// The card. `add` is what the empty card's button asks for; without it the
/// empty card only says where tiles are added.
pub fn tiles<'a, M: Clone + 'static>(
    state: &'a State,
    tiles: &'a [Tile],
    config: &Config,
    size: Option<[f32; 2]>,
    add: Option<M>,
) -> Element<'a, M> {
    tiles_at(state, tiles, config, size, add, 0, None)
}

/// Page boundaries are computed from the actual row heights. Keep the first
/// visible reading on screen when the card is resized or changes column count.
pub(crate) fn tiles_at<'a, M: Clone + 'static>(
    state: &'a State,
    tiles: &'a [Tile],
    config: &Config,
    size: Option<[f32; 2]>,
    add: Option<M>,
    first: usize,
    on: Option<fn(Action) -> M>,
) -> Element<'a, M> {
    let _scope = crate::widget_style::scope(config);
    let p = config.palette();
    let [width, height] = size.unwrap_or_else(|| self::size(tiles));
    let compact = height < 154.;
    let inset = if compact {
        [10, 14]
    } else {
        [super::PADDING; 2]
    };
    let gap = if compact { 4. } else { TITLE_GAP };
    let header_h = if compact { 22. } else { TITLE };
    let columns = if width >= 528. && tiles.len() > 1 {
        2
    } else {
        1
    };
    let available = (height - f32::from(inset[0]) * 2. - header_h - gap).max(1.);
    let row_h = |chunk: &[Tile]| {
        chunk
            .iter()
            .map(|t| self::height(t.show).min(available))
            .fold(0., f32::max)
    };
    let mut pages = vec![(0, 0.)];
    for (r, chunk) in tiles.chunks(columns).enumerate() {
        let h = row_h(chunk);
        let (_, used) = pages.last_mut().unwrap();
        if *used == 0. {
            *used = h;
        } else if *used + TILE_GAP + h > available + 0.5 {
            pages.push((r * columns, h));
        } else {
            *used += TILE_GAP + h;
        }
    }
    let page = pages
        .partition_point(|(start, _)| *start <= first)
        .saturating_sub(1);
    let (start, needed) = pages[page];
    let end = pages
        .get(page + 1)
        .map_or(tiles.len(), |(offset, _)| *offset);
    let mut head = vec![
        container(card_title("Data tiles", p))
            .width(Length::Fill)
            .into(),
    ];
    if pages.len() > 1 {
        let next = if end == tiles.len() { 0 } else { end };
        let counter = row::with_children(vec![
            line(format!("{}/{}", page + 1, pages.len()), 12., p.muted),
            icon::from_name("go-next-symbolic").size(14).icon().into(),
        ])
        .align_y(Alignment::Center)
        .spacing(5);
        let counter = container(counter).padding([0, 6]).center_y(header_h).into();
        head.push(
            container(press(
                counter,
                on.map(|on| on(Action::TilePage(next))),
                "Next readings",
            ))
            .id("tiles-next")
            .into(),
        );
    } else if tiles.len() > 1 {
        head.push(line(format!("{} readings", tiles.len()), 12., p.muted));
    }
    let mut body = vec![
        row::with_children(head)
            .height(header_h)
            .align_y(Alignment::Center)
            .into(),
    ];
    if tiles.is_empty() {
        body.push(line("Track a reading from JSON or a URL.", 13., p.muted));
        body.push(match add {
            Some(message) => chip(None, "Add a tile", Some(message), p, true),
            None => line("Add tiles in Settings › Data tiles.", 13., p.muted),
        });
    } else {
        let current = state.tiles.as_slice() == tiles;
        let now = SystemTime::now();
        let rows = (end - start).div_ceil(columns);
        let extra = ((available - needed) / rows as f32).clamp(0., 28.);
        let list = tiles[start..end]
            .chunks(columns)
            .enumerate()
            .map(|(r, chunk)| {
                let mut cells = Vec::new();
                let h = row_h(chunk) + extra;
                for (c, tile) in chunk.iter().enumerate() {
                    let index = start + r * columns + c;
                    let reading = current.then(|| state.reading(index)).flatten();
                    cells.push(
                        container(tile_view(
                            tile,
                            reading,
                            p,
                            now,
                            config.tiles.show_updated,
                            h,
                        ))
                        .width(Length::Fill)
                        .center_y(h)
                        .into(),
                    );
                }
                if chunk.len() < columns {
                    cells.push(fill());
                }
                row::with_children(cells)
                    .spacing(18)
                    .width(Length::Fill)
                    .into()
            });
        body.push(
            column::with_children(list)
                .spacing(TILE_GAP)
                .width(Length::Fill)
                .into(),
        );
    }
    frame_inset(
        column::with_children(body).spacing(gap).into(),
        config,
        height,
        None,
        inset,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_test::Native;
    use cosmic::iced::{Event, Size};
    #[test]
    fn data_tiles_keep_whole_readings_and_cycle_at_small_heights() {
        let (tiles, state) = crate::tiles::sample();
        let config = Config::default();
        for size in [[240., 110.], [340., 204.], [540., 175.]] {
            let mut ui = Native::new(Size::new(size[0], size[1]));
            let mut first = 0;
            let mut seen = vec![];
            for _ in 0..=tiles.len() {
                let render = || {
                    tiles_at(
                        &state,
                        &tiles,
                        &config,
                        Some(size),
                        None,
                        first,
                        Some(std::convert::identity),
                    )
                };
                let layout = ui.placed_text(render());
                for (word, rect) in layout {
                    assert!(
                        rect.y >= 0. && rect.y + rect.height <= size[1] + 0.5,
                        "{word} {rect:?} at {size:?}"
                    );
                    if tiles.iter().any(|t| t.label == word) {
                        seen.push(word);
                    }
                }
                let Some(next) = ui.try_bounds(render(), "tiles-next") else {
                    break;
                };
                let mut clicks = vec![];
                for event in [
                    mouse::Event::ButtonPressed(mouse::Button::Left),
                    mouse::Event::ButtonReleased(mouse::Button::Left),
                ] {
                    clicks.extend(ui.event(render(), Event::Mouse(event), next.center()).0);
                }
                let [Action::TilePage(offset)] = clicks.as_slice() else {
                    panic!("missing next action")
                };
                first = *offset;
                if first == 0 {
                    break;
                }
            }
            assert_eq!(first, 0);
            assert_eq!(
                seen,
                tiles.iter().map(|t| t.label.clone()).collect::<Vec<_>>()
            );
        }
    }
}
