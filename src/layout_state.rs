//! Small runtime geometry snapshot shared with the Settings placement preview.
use crate::{
    config::Config,
    drawer::{self, Widget},
    layout,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{
    Mutex,
    atomic::{AtomicU64, Ordering},
};

static GENERATION: AtomicU64 = AtomicU64::new(0);
static PUBLISHED: Mutex<u64> = Mutex::new(0);

pub fn next_generation() -> u64 {
    GENERATION.fetch_add(1, Ordering::Relaxed) + 1
}

/// Published by the desktop alongside geometry. A projection, an older
/// desktop or a disabled card has no live state. No widget contents travel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Presence {
    Shown,
    WaitingForMusic,
    NeedsSetup,
    DisplayUnavailable,
    NoRoom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WidgetGeometry {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presence: Option<Presence>,
    pub key: String,
    pub size: [f32; 2],
    #[serde(default)]
    pub natural_height: Option<f32>,
    #[serde(default)]
    pub natural_size: Option<[f32; 2]>,
    pub position: [f32; 2],
    /// Who chose `position`. Follows from the configuration the snapshot is
    /// projected with, so it never travels.
    #[serde(skip)]
    pub placed: crate::layout::fit::Placed,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisplayState {
    pub output: Option<String>,
    pub ready: bool,
    pub epoch: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    /// Only the in-memory placeholder needs a first-run size budget.
    /// A snapshot read from disk contains real measurements, even when
    /// the publisher predates natural_size.
    #[serde(skip)]
    pub(crate) estimated: bool,
    #[serde(default)]
    pub monitors: std::collections::BTreeMap<String, [f32; 2]>,
    #[serde(default)]
    pub widget_displays: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub display: Option<DisplayState>,
    pub screen: [f32; 2],
    pub widgets: Vec<WidgetGeometry>,
    /// Where `screen` lies on its whole output, when that is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<OutputFrame>,
}
/// The whole output an area widgets use lies on: its logical size, and
/// where the area starts on it. Panels that keep space move the area off
/// the output's corner.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OutputFrame {
    pub size: [f32; 2],
    pub origin: [f32; 2],
}

/// Where the area that layer surfaces may use starts on a `full` output,
/// when panels keep `screen` of it: the panels that keep space say which
/// edges they keep it on. With panels on both opposite edges, the space is
/// shared by their thickness. None when the panels do not explain it.
pub fn usable_origin(
    full: [f32; 2],
    screen: [f32; 2],
    reserved: &[(crate::desktop::panels::Anchor, u32)],
) -> Option<[f32; 2]> {
    use crate::desktop::panels::Anchor;
    let axis = |kept: f32, before: Anchor, after: Anchor| -> Option<f32> {
        if kept < 1. {
            return Some(0.);
        }
        let thickness = |edge| -> f32 {
            reserved
                .iter()
                .filter(|(anchor, _)| *anchor == edge)
                .map(|(_, t)| *t as f32)
                .sum()
        };
        match (thickness(before), thickness(after)) {
            (0., 0.) => None,
            (_, 0.) => Some(kept),
            (0., _) => Some(0.),
            (a, b) => Some((kept * a / (a + b)).round()),
        }
    };
    if screen.iter().zip(full).any(|(s, f)| *s > f + 1.) {
        return None;
    }
    Some([
        axis(full[0] - screen[0], Anchor::Left, Anchor::Right)?,
        axis(full[1] - screen[1], Anchor::Top, Anchor::Bottom)?,
    ])
}
/// The edges the panels keep on the output named `output`, read now.
pub fn reserved_edges(output: &str) -> Vec<(crate::desktop::panels::Anchor, u32)> {
    use crate::desktop::panels::{PanelDraft, PanelKind};
    let Ok(store) = crate::desktop::DesktopStore::from_env() else {
        return Vec::new();
    };
    [PanelKind::Panel, PanelKind::Dock]
        .into_iter()
        .filter_map(|kind| PanelDraft::load(&store, kind).ok()?.reserves(output))
        .collect()
}
/// `screen`, measured on an output of `logical` size, placed on that whole
/// output. The measured area keeps a fractional scale's precision, which
/// the integer logical size rounds away, so it is used on every axis
/// nothing keeps space on. `reserved` is asked only when panels keep space.
pub fn output_frame(
    logical: [f32; 2],
    screen: [f32; 2],
    reserved: impl FnOnce() -> Option<Vec<(crate::desktop::panels::Anchor, u32)>>,
) -> Option<OutputFrame> {
    let same = |i: usize| (logical[i] - screen[i]).abs() < 1.;
    let origin = if same(0) && same(1) {
        [0., 0.]
    } else {
        usable_origin(logical, screen, &reserved()?)?
    };
    Some(OutputFrame {
        size: [0, 1].map(|i| if same(i) { screen[i] } else { logical[i] }),
        origin,
    })
}

pub fn path() -> Option<PathBuf> {
    if std::env::var_os("DESKTOP_CARDS_CONFIG").is_some() {
        Config::path().map(|path| path.with_file_name("layout-state.json"))
    } else {
        crate::paths::runtime_dir().map(|dir| dir.join("layout-state.json"))
    }
}

fn cached() -> Option<Snapshot> {
    let bytes = std::fs::read(path()?).ok()?;
    let state: Snapshot = serde_json::from_slice(&bytes).ok()?;
    state.valid().then(|| {
        let mut state = state;
        // Older publishers measured effective list heights in `size` only.
        // Capture that evidence before an automatic-size projection replaces it.
        for g in &mut state.widgets {
            if is_content_sized(Widget::parse(&g.key).unwrap()) && g.natural_height.is_none() {
                g.natural_height = Some(g.size[1].max(g.natural_size.map_or(0., |s| s[1])));
            }
        }
        state
    })
}

/// A one-pixel measurement strip can round up to two logical pixels
/// at fractional scale. Neither its thickness nor an initial placeholder
/// is a usable screen dimension, including in caches from older versions.
pub(crate) fn usable_dimension(length: f32) -> bool {
    length > 2. && length <= 32768.
}

impl Snapshot {
    fn valid(&self) -> bool {
        self.monitors.len() <= 32
            && self.monitors.iter().all(|(k, s)| {
                crate::displays::valid_name(k) && s.iter().copied().all(usable_dimension)
            })
            && self.widget_displays.len() <= Widget::ALL.len()
            && self
                .widget_displays
                .iter()
                .all(|(k, d)| Widget::parse(k).is_some() && crate::displays::valid_name(d))
            && self.screen.into_iter().all(usable_dimension)
            && self.widgets.len() == Widget::ALL.len()
            && Widget::ALL
                .iter()
                .all(|w| self.widgets.iter().filter(|g| g.key == w.key()).count() == 1)
            && self.widgets.iter().all(|g| {
                g.size
                    .iter()
                    .all(|v| v.is_finite() && *v > 0. && *v <= 32768.)
                    && g.natural_size.is_none_or(crate::layout::valid_size)
                    && g.natural_height
                        .is_none_or(|height| height.is_finite() && height > 0.)
                    && g.position.iter().all(|v| v.is_finite())
            })
    }
}

/// A public reference canvas. Never reads the desktop geometry cache.
pub(crate) fn public_preview(config: &Config) -> Snapshot {
    project(default_positions(fallback(config), config), config)
}

fn fallback(config: &Config) -> Snapshot {
    Snapshot {
        estimated: true,
        monitors: Default::default(),
        widget_displays: Default::default(),
        display: None,
        screen: [1920., 1080.],
        output: None,
        widgets: Widget::ALL
            .into_iter()
            .map(|widget| WidgetGeometry {
                presence: None,
                natural_size: None,
                key: widget.key().into(),
                size: match widget {
                    Widget::Clock => crate::widget_presentation::CLOCK_SIZE,
                    Widget::Calendar => [360., 320.],
                    Widget::Weather => crate::widget_presentation::WEATHER_SIZE,
                    Widget::Devbox => [360., devbox_height(config, 0)],
                    Widget::Projects => [360., 200.],
                    Widget::Glance => [config.glance.auto_width(config.glance_panel()), 220.],
                    tool => crate::tools::cards::size(tool, config),
                },
                natural_height: match widget {
                    Widget::Glance => Some(220.),
                    Widget::Devbox => Some(devbox_height(config, 0)),
                    _ => None,
                },
                position: [0., 0.],
                placed: Default::default(),
            })
            .collect(),
    }
}

fn size_for_tool(state: &Snapshot, widget: Widget) -> [f32; 2] {
    state
        .widgets
        .iter()
        .find(|g| g.key == widget.key())
        .map(|g| g.size)
        .unwrap_or([280., 160.])
}

fn default_positions(mut state: Snapshot, config: &Config) -> Snapshot {
    // Tool recipes can change their automatic dimensions before the running
    // desktop publishes a new snapshot (including a saved Setup preview).
    for geometry in &mut state.widgets {
        if let Some(widget @ (Widget::Music | Widget::Focus | Widget::Markets)) = Widget::parse(&geometry.key) {
            let natural = crate::tools::cards::size(widget, config);
            let natural = [
                natural[0].min((state.screen[0] - 48.).max(1.)),
                natural[1].min((state.screen[1] - 96.).max(1.)),
            ];
            geometry.natural_size = Some(natural);
            if !config.widget_sizes.contains_key(&geometry.key) {
                geometry.size = natural;
            }
        }
    }
    let ordered: Vec<_> = config
        .ordered_right_cards()
        .into_iter()
        .filter(|w| {
            config.widget_visible(*w)
                && (state.widget_displays.is_empty()
                    || state.display.as_ref().and_then(|d| d.output.as_ref())
                        == state.widget_displays.get(w.key()))
        })
        .collect();
    // On first launch no service has measured the widgets yet. The desktop
    // already budgets this column. Use the same rule here so it also fits a
    // short display. Never replace a measured size or a personal viewport.
    if state.estimated && !ordered.is_empty() {
        let column: Vec<_> = ordered
            .iter()
            .filter_map(|&widget| {
                let g = state.widgets.iter().find(|g| g.key == widget.key())?;
                (g.natural_size.is_none() && !config.widget_sizes.contains_key(&g.key)).then(|| {
                    drawer::ColumnCard::automatic(
                        widget,
                        g.natural_height.unwrap_or(g.size[1]),
                        config.location.is_none() && config.recipes.weather.is_none(),
                    )
                })
            })
            .collect();
        let room = (state.screen[1] - 2. * layout::EDGE_GAPS[1]).max(1.);
        if column.len() == ordered.len() {
            for (widget, height) in drawer::fit_column(&column, room) {
                if let Some(g) = state.widgets.iter_mut().find(|g| g.key == widget.key()) {
                    // Repeated previews can move to a taller display. Keep the
                    // original estimate so that the column can expand again.
                    g.natural_height.get_or_insert(g.size[1]);
                    g.size[1] = height.max(1.);
                }
            }
        }
    }
    let size_for = |widget: Widget| {
        state
            .widgets
            .iter()
            .find(|g| g.key == widget.key())
            .unwrap()
            .size
    };
    let total = ordered.iter().map(|w| size_for(*w)[1]).sum::<f32>()
        + ordered.len().saturating_sub(1) as f32 * drawer::CARD_GAP;
    let mut right_y = (state.screen[1] - total) / 2.;
    for widget in ordered {
        let g = state
            .widgets
            .iter_mut()
            .find(|g| g.key == widget.key())
            .unwrap();
        g.position = layout::clamp(
            [state.screen[0] - g.size[0] - 42., right_y],
            g.size,
            state.screen,
        );
        right_y += g.size[1] + drawer::CARD_GAP;
    }
    let focus_height = size_for_tool(&state, Widget::Focus)[1];
    // The calendar sits under the clock on the left; on short screens the
    // centred spot would put it under the clock's date.
    let below_clock = config
        .widget_visible(Widget::Clock)
        .then(|| state.widgets.iter().find(|g| g.key == "clock"))
        .flatten()
        .map_or(0., |clock| 88. + clock.size[1] + drawer::CARD_GAP);
    for g in &mut state.widgets {
        if let Some(tool) = Widget::parse(&g.key).filter(|widget| widget.is_tool()) {
            g.position = layout::tool_position(tool, g.size, focus_height, state.screen);
            continue;
        }
        // Unmeasured calendar content gets the remaining space below the
        // clock, just as it does in the desktop's automatic column.
        if state.estimated
            && g.key == "calendar"
            && g.natural_size.is_none()
            && !config.widget_sizes.contains_key(&g.key)
            && !config.widget_positions.contains_key(&g.key)
            && !config.widget_positions.contains_key("clock")
        {
            let available = state.screen[1] - layout::EDGE_GAPS[1] - below_clock;
            let height = *g.natural_height.get_or_insert(g.size[1]);
            g.size[1] = if below_clock > 0. && available > 0. {
                height.min(available)
            } else {
                height
            };
        }
        let point = match g.key.as_str() {
            "clock" | "glance" => [82., 88.],
            "calendar" => [42., ((state.screen[1] - g.size[1]) / 2.).max(below_clock)],
            _ => g.position,
        };
        if g.key == "glance" && !config.widget_sizes.contains_key("glance") {
            g.size[1] = g
                .natural_height
                .unwrap_or(g.size[1])
                .min((state.screen[1] - point[1] - 48.).max(1.));
            g.position = layout::clamp(point, [g.size[0], 1.], state.screen);
        } else {
            g.position = layout::clamp(point, g.size, state.screen);
        }
    }
    state
}

/// Glance grows below its top edge. Persist that edge against a stable vertical
/// reference instead of normalizing it against the changing agenda height.
pub fn encode_position(
    widget: Widget,
    point: [f32; 2],
    size: [f32; 2],
    screen: [f32; 2],
) -> [f32; 2] {
    layout::encode(
        point,
        if widget == Widget::Glance {
            [size[0], 1.]
        } else {
            size
        },
        screen,
    )
}
pub fn decode_position(
    widget: Widget,
    point: [f32; 2],
    size: [f32; 2],
    screen: [f32; 2],
) -> [f32; 2] {
    layout::decode(
        point,
        if widget == Widget::Glance {
            [size[0], 1.]
        } else {
            size
        },
        screen,
    )
}
/// Moving a busy agenda must remain possible. Its viewport shrinks below the
/// new anchor rather than forcing a full-height widget back to the screen top.
pub fn placement_size(widget: Widget, size: [f32; 2]) -> [f32; 2] {
    if widget == Widget::Glance {
        [size[0], size[1].min(180.)]
    } else {
        size
    }
}

/// Settings discovers outputs independently of the optional widget service.
/// Reuse cached content measurements, but bind geometry and save contexts to
/// the live registry even when no layout-state file has ever been published.
pub fn for_display(
    config: &Config,
    display: Option<&str>,
    automatic: bool,
    displays: &crate::displays::Registry,
) -> Snapshot {
    let mut state = cached().unwrap_or_else(|| fallback(config));
    let live = !displays.outputs().is_empty();
    let mut wholes = std::collections::BTreeMap::new();
    let selected = if live {
        state.monitors = displays
            .outputs()
            .iter()
            .filter_map(|output| {
                let key = displays.key(output)?;
                let logical = output
                    .info
                    .logical_size
                    .filter(|(w, h)| *w > 0 && *h > 0)
                    .map(|(w, h)| [w as f32, h as f32]);
                // The desktop publishes the area widgets may use there,
                // which panels make smaller than the output; widgets are
                // placed in that area, so the preview uses it too. A size
                // that no longer fits the output is from an older mode.
                let published = state.monitors.get(&key).copied().filter(|area| {
                    logical.is_none_or(|whole| {
                        (0..2).all(|i| area[i] <= whole[i] + 1. && area[i] >= whole[i] * 0.5)
                    })
                });
                let size = published.or(logical).unwrap_or([1920., 1080.]);
                if let (Some(whole), Some(name)) = (logical, output.name()) {
                    wholes.insert(key.clone(), (whole, name.to_owned()));
                }
                Some((key, size))
            })
            .collect();
        state.widget_displays = displays.placements(config);
        displays
            .selected(display.or(config.widget_display.as_deref()))
            .and_then(|o| displays.key(o))
    } else {
        display.map(str::to_owned)
    };
    state.output = None;
    if let Some(name) = selected.as_deref()
        && let Some(screen) = state.monitors.get(name)
    {
        state.screen = *screen;
        state.output = wholes.get(name).and_then(|(whole, output)| {
            output_frame(*whole, *screen, || Some(reserved_edges(output)))
        });
        state.display = Some(DisplayState {
            output: Some(name.into()),
            ready: true,
            epoch: state.display.as_ref().map(|d| d.epoch).unwrap_or(0),
        });
    }
    let mut config = if live {
        displays.effective_config(config)
    } else {
        config.on_displays(&state.widget_displays)
    };
    for g in &mut state.widgets {
        if let Some(size) = g.natural_size {
            g.size = size;
        }
    }
    if automatic {
        config.widget_sizes.clear();
        config.widget_positions.clear();
    }
    project(state, &config)
}
pub fn defaults(config: &Config) -> Snapshot {
    let mut state = cached().unwrap_or_else(|| fallback(config));
    for g in &mut state.widgets {
        if let Some(size) = g.natural_size {
            g.size = size;
        }
    }
    let mut automatic = config.clone();
    automatic.widget_sizes.clear();
    default_positions(state, &automatic)
}
pub fn read(config: &Config) -> Snapshot {
    project(defaults(config), config)
}

fn is_content_sized(widget: Widget) -> bool {
    matches!(widget, Widget::Devbox | Widget::Projects | Widget::Calendar)
}

/// Shared automatic geometry for built-in and personal system widgets.
/// The System monitor's title slot, drawn by `app::devbox`.
pub const DEVBOX_TITLE_HEIGHT: f32 = 23.;
/// Each reading's indicator slot while any history graph is on.
pub const DEVBOX_GRAPH_HEIGHT: f32 = 28.;
pub fn devbox_height(config: &crate::config::Config, gpu_count: usize) -> f32 {
    config.recipes.devbox.as_ref().map_or_else(
        || devbox_content_height(&config.devbox, gpu_count),
        crate::recipes::Recipe::natural_height,
    )
}

/// System monitor content without starting a metrics sampler. Runtime supplies
/// its GPU count; before its first snapshot Settings assumes the placeholder GPU.
pub fn devbox_content_height(
    preferences: &crate::config::DevboxPreferences,
    gpu_count: usize,
) -> f32 {
    use crate::config::DevboxSection;
    let history = DevboxSection::ALL
        .into_iter()
        .any(|section| section.graphed(preferences));
    let section_height = 16. + 4. + if history { DEVBOX_GRAPH_HEIGHT } else { 5. };
    let heights: Vec<f32> = preferences
        .ordered_sections()
        .into_iter()
        .filter(|section| section.enabled(preferences))
        .map(|section| {
            if section == DevboxSection::Gpu {
                let count = gpu_count.max(1);
                count as f32 * section_height + count.saturating_sub(1) as f32 * 8.
            } else {
                section_height
            }
        })
        .collect();
    // Frame padding, then the "System" title and the card's gap below it.
    36. + DEVBOX_TITLE_HEIGHT
        + 8.
        + if heights.is_empty() {
            20.
        } else {
            heights.iter().sum::<f32>() + heights.len().saturating_sub(1) as f32 * 8.
        }
}

/// Project a preview from cached geometry without reading the desktop again.
pub fn project(mut state: Snapshot, config: &Config) -> Snapshot {
    for g in &mut state.widgets {
        if let Some(size) = config.widget_sizes.get(&g.key) {
            let widget = Widget::parse(&g.key).unwrap();
            // Explicit card dimensions are a viewport; summaries adapt within it.
            g.size = layout::fitted_size(widget, *size, state.screen, config.markets.height_limit());
        }
    }
    state = default_positions(state, config);
    for g in &mut state.widgets {
        g.placed = config.placed(&g.key, config.widget_positions.get(&g.key));
        if let Some(position) = config.widget_positions.get(&g.key) {
            g.position = decode_position(
                Widget::parse(&g.key).unwrap(),
                *position,
                g.size,
                state.screen,
            );
            if config.widget_sizes.contains_key(&g.key) {
                g.position = layout::clamp(g.position, g.size, state.screen);
            }
            if g.key == "glance" && !config.widget_sizes.contains_key("glance") {
                g.size[1] = g
                    .natural_height
                    .unwrap_or(g.size[1])
                    .min((state.screen[1] - g.position[1] - 48.).max(1.));
            }
        }
    }
    state
}

/// The places a switch saves with the widget it turns on.
pub(crate) struct NewPlaces {
    /// The display they are on, for widgets with a layout of its own there.
    pub display: Option<String>,
    /// The new widget comes last. `None` forgets a place that is taken when
    /// nothing is free.
    pub places: Vec<(Widget, Option<[f32; 2]>)>,
}

/// Finds `widget` a place among the cards already on its display, from the
/// sizes the desktop last measured. `before` is the configuration without the
/// widget, `after` the one with it. Cards already there stay where they are,
/// also those without a saved place. `None` leaves the widget to the
/// automatic layout.
pub(crate) fn place_new(before: &Config, after: &Config, widget: Widget) -> Option<NewPlaces> {
    use layout::fit::{Card, Placed};
    // A stack has one place for all its widgets.
    if after.widget_stacks.iter().any(|stack| stack.members.contains(&widget)) {
        return None;
    }
    let measured = cached()?;
    let display = measured
        .widget_displays
        .get(widget.key())
        .cloned()
        .or_else(|| measured.display.as_ref()?.output.clone());
    let shown = |config: &Config| {
        let mut snapshot = for_display(
            config,
            display.as_deref(),
            false,
            &crate::displays::Registry::default(),
        );
        let cards = layout::fit::on_display(&mut snapshot, config);
        (snapshot, cards)
    };
    let (_, standing) = shown(before);
    let (snapshot, now) = shown(after);
    let in_columns = |card: &Card| !before.has_custom_positions() && !card.widget.floating();
    // The default columns make room for a card of their own, unless that
    // takes the place of another card. Then every card keeps its place.
    let joins_columns = !widget.is_tool() && !before.has_custom_positions();
    let stays = |card: &Card| now.iter().any(|n| n.widget == card.widget && n.at == card.at);
    if joins_columns && standing.iter().all(|card| in_columns(card) || stays(card)) {
        return None;
    }
    let screen = snapshot.screen;
    let mut places: Vec<_> = standing
        .iter()
        .filter(|card| card.placed == Placed::Automatic && (joins_columns || !in_columns(card)))
        .map(|card| {
            let at = encode_position(card.widget, card.at, card.size, screen);
            (card.widget, Some(at))
        })
        .collect();
    let new = snapshot.widgets.iter().find(|g| g.key == widget.key())?;
    let taken: Vec<_> = standing.iter().map(Card::rect).collect();
    let saved = new.placed != Placed::Automatic;
    match layout::new_spot(new.position, saved, new.size, &taken, screen) {
        // Where the person wants it, or the first card on the display.
        Some(at)
            if at == new.position && (new.placed == Placed::ByPerson || taken.is_empty()) => {}
        Some(at) => places.push((
            widget,
            Some(encode_position(widget, at, new.size, screen)),
        )),
        None if saved => places.push((widget, None)),
        None => {}
    }
    (!places.is_empty()).then_some(NewPlaces { display, places })
}

pub fn publish(state: &Snapshot, generation: u64) {
    let Some(path) = path() else {
        return;
    };
    let Ok(mut published) = PUBLISHED.lock() else {
        return;
    };
    publish_ordered(&path, state, generation, &mut published);
}
fn publish_ordered(path: &std::path::Path, state: &Snapshot, generation: u64, published: &mut u64) {
    if generation < *published {
        return;
    }
    let Ok(bytes) = serde_json::to_vec(state) else {
        return;
    };
    if !state.valid() {
        return;
    }
    *published = generation;
    if std::fs::read(path).ok().as_deref() == Some(bytes.as_slice()) {
        return;
    }
    let Some(parent) = path.parent() else {
        return;
    };
    if std::fs::create_dir_all(parent).is_err() {
        return;
    }
    let temporary = path.with_extension(format!("{}-{generation}.tmp", std::process::id()));
    if std::fs::write(&temporary, bytes).is_ok() {
        let _ = std::fs::rename(&temporary, path);
    }
    let _ = std::fs::remove_file(temporary);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_glance_inherits_a_safe_viewport_from_an_automatic_bottom_anchor() {
        let mut config = Config::default();
        config.glance.enabled = true;
        config.widget_positions.insert("glance".into(), [0.5, 0.99]);
        config.widget_sizes.insert("glance".into(), [480., 320.]);
        let state = read(&config);
        let g = state.widgets.iter().find(|g| g.key == "glance").unwrap();
        assert!(g.position[1] + g.size[1] <= state.screen[1] - 48.);
    }

    #[test]
    fn stale_strip_sizes_cannot_replace_a_usable_layout() {
        let mut state = fallback(&Config::default());
        state.screen = [1707.3334, 905.3333];
        assert!(state.valid(), "real fractional dimensions are preserved");
        for thickness in [1., 2. / 1.5, 2.] {
            let mut stale = state.clone();
            stale.screen[1] = thickness;
            assert!(!stale.valid());
            let mut other = state.clone();
            other.monitors.insert("DP-2".into(), [thickness, 960.]);
            assert!(!other.valid());
        }
    }

    #[test]
    fn snapshot_rejects_missing_duplicate_and_nonfinite_geometry() {
        let mut snapshot = fallback(&Config::default());
        assert!(snapshot.valid());
        snapshot.screen[0] = f32::NAN;
        assert!(!snapshot.valid());
        snapshot.screen[0] = 1920.;
        snapshot.widgets[0].key = snapshot.widgets[1].key.clone();
        assert!(!snapshot.valid());
    }
    #[test]
    fn default_preview_uses_the_actual_card_sizes_and_visible_order() {
        let mut config = Config::default();
        config.enabled_widgets = vec!["weather".into(), "projects".into()];
        let state = default_positions(fallback(&Config::default()), &config);
        let weather = state.widgets.iter().find(|g| g.key == "weather").unwrap();
        let projects = state.widgets.iter().find(|g| g.key == "projects").unwrap();
        assert_eq!(
            projects.position[1] - weather.position[1],
            weather.size[1] + drawer::CARD_GAP
        );
        assert_eq!(weather.position[0], projects.position[0]);
    }
    #[test]
    fn first_run_preview_fits_a_short_display_and_expands_again() {
        let mut config = Config::default();
        config.enabled_widgets = ["clock", "calendar", "weather", "devbox", "projects"]
            .map(str::to_owned)
            .into();
        config.glance.enabled = false;
        let mut original = fallback(&config);
        original.screen = [820., 600.];
        let state = project(original.clone(), &config);
        let card = |key: &str| state.widgets.iter().find(|g| g.key == key).unwrap();
        let clock = card("clock");
        let calendar = card("calendar");
        let bottom = state.screen[1] - layout::EDGE_GAPS[1];
        assert!(calendar.position[1] >= clock.position[1] + clock.size[1] + drawer::CARD_GAP);
        assert!(calendar.position[1] + calendar.size[1] <= bottom + 0.01);
        let mut y = layout::EDGE_GAPS[1];
        for widget in config.ordered_right_cards() {
            let g = card(widget.key());
            assert!(
                (g.position[1] - y).abs() < 0.01,
                "{widget:?} at {:?}",
                g.position
            );
            y += g.size[1] + drawer::CARD_GAP;
        }
        assert!((y - drawer::CARD_GAP - bottom).abs() < 0.01);
        let mut again = project(state.clone(), &config);
        for g in &again.widgets {
            assert_eq!(g.size, card(&g.key).size);
            assert_eq!(g.position, card(&g.key).position);
        }
        again.screen = [1280., 800.];
        let taller = project(again, &config);
        for g in original
            .widgets
            .iter()
            .filter(|g| config.enabled_widgets.contains(&g.key))
        {
            assert_eq!(
                taller.widgets.iter().find(|w| w.key == g.key).unwrap().size,
                g.size,
                "{}",
                g.key
            );
        }

        // A legacy desktop sends the actual height in size only. It may
        // change it again while the preview is open, independently of the
        // natural height. Reloads must not reapply the placeholder budget.
        let mut published = state.clone();
        for g in &mut published.widgets {
            if g.key == "devbox" {
                g.size[1] = 171.;
            }
        }
        let bytes = serde_json::to_vec(&published).unwrap();
        let measured: Snapshot = serde_json::from_slice(&bytes).unwrap();
        assert!(!measured.estimated);
        let measured = project(measured, &config);
        let monitor = measured.widgets.iter().find(|g| g.key == "devbox").unwrap();
        assert_eq!(monitor.size, [360., 171.]);

        // The fallback budget must never change a manually chosen viewport.
        config.widget_sizes.insert("devbox".into(), [360., 180.]);
        let custom = project(original, &config);
        assert_eq!(
            custom
                .widgets
                .iter()
                .find(|g| g.key == "devbox")
                .unwrap()
                .size,
            [360., 180.]
        );
    }
    #[test]
    fn glance_anchor_is_independent_of_agenda_height_and_preview_restores_growth() {
        let screen = [1920., 1080.];
        let anchor = [430., 400.];
        let encoded = encode_position(Widget::Glance, anchor, [312., 220.], screen);
        assert_eq!(
            decode_position(Widget::Glance, encoded, [312., 632.], screen),
            anchor
        );
        let mut state = fallback(&Config::default());
        let glance = state
            .widgets
            .iter_mut()
            .find(|g| g.key == "glance")
            .unwrap();
        glance.natural_height = Some(1400.);
        glance.size[1] = 632.;
        let state = default_positions(state, &Config::default());
        let glance = state.widgets.iter().find(|g| g.key == "glance").unwrap();
        assert_eq!(glance.position, [82., 88.]);
        assert_eq!(glance.size[1], 1080. - 88. - 48.);
        assert_eq!(placement_size(Widget::Glance, glance.size), [280., 180.]);
    }
    #[test]
    fn older_snapshot_cannot_overwrite_newer_geometry() {
        let path = std::env::temp_dir().join(format!(
            "desktop-cards-geometry-{}.json",
            std::process::id()
        ));
        let older = fallback(&Config::default());
        let mut newer = older.clone();
        newer.screen = [2560., 1440.];
        let mut generation = 0;
        publish_ordered(&path, &newer, 2, &mut generation);
        publish_ordered(&path, &older, 1, &mut generation);
        let stored: Snapshot = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let _ = std::fs::remove_file(path);
        assert_eq!(stored.screen, newer.screen);
    }
    #[test]
    fn auditfix_ob03_uncached_system_monitor_and_published_lists_keep_saved_viewports() {
        let mut config = Config::default();
        config.widget_sizes.insert("devbox".into(), [360., 180.]);
        let snapshot = project(fallback(&config), &config);
        let system = snapshot.widgets.iter().find(|g| g.key == "devbox").unwrap();
        assert_eq!(devbox_content_height(&config.devbox, 0), 257.);
        assert_eq!(system.size[1], 180.);
        assert_eq!(config.widget_sizes["devbox"], [360., 180.]);
        for w in [Widget::Devbox, Widget::Projects, Widget::Calendar] {
            let mut snapshot = fallback(&config);
            let g = snapshot
                .widgets
                .iter_mut()
                .find(|g| g.key == w.key())
                .unwrap();
            g.natural_height = Some(800.);
            config.widget_sizes.insert(w.key().into(), [360., 180.]);
            snapshot.screen = [1920., 600.];
            let projected = project(snapshot, &config);
            assert_eq!(
                projected
                    .widgets
                    .iter()
                    .find(|g| g.key == w.key())
                    .unwrap()
                    .size[1],
                layout::minimum_size(w)[1]
            );
        }
    }
}

#[cfg(test)]
#[test]
fn tool_recipe_projection_refreshes_cached_geometry_and_keeps_explicit_sizes() {
    let original = Config::default();
    let cached = fallback(&original);
    let mut candidate = original.clone();
    candidate.recipes.music = Some(crate::recipes::Recipe::template(
        crate::recipes::Kind::Music,
        0,
    ));
    candidate.recipes.focus = Some(crate::recipes::Recipe::template(
        crate::recipes::Kind::Focus,
        0,
    ));
    let projected = project(cached.clone(), &candidate);
    for widget in [Widget::Music, Widget::Focus] {
        let geometry = projected
            .widgets
            .iter()
            .find(|g| g.key == widget.key())
            .unwrap();
        assert_eq!(geometry.size, crate::tools::cards::size(widget, &candidate));
    }
    candidate.widget_sizes.insert("music".into(), [480., 230.]);
    let explicit = project(cached, &candidate);
    assert_eq!(
        explicit
            .widgets
            .iter()
            .find(|g| g.key == "music")
            .unwrap()
            .size,
        [480., 230.]
    );
    let reset = project(explicit, &original);
    for widget in [Widget::Music, Widget::Focus] {
        assert_eq!(
            reset
                .widgets
                .iter()
                .find(|g| g.key == widget.key())
                .unwrap()
                .size,
            crate::tools::cards::size(widget, &original)
        );
    }
}
