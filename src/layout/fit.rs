//! Temporary projection for two crowded side stacks. Never saved as a
//! preference. Keep ordinary placement unless at least one card would
//! disappear, and decline a fit if it would clip a control or hide a card.
use super::{EDGE_GAPS, Point, Size, WIDGET_GAP, minimum_size};
use crate::drawer::{self, Widget};
use std::collections::BTreeMap;

/// Who keeps their spot when two widgets that were [`Placed`] the same way
/// overlap: earlier ones stay, later ones move clear (see [`place`]).
pub(crate) const PLACEMENT_ORDER: [Widget; 24] = [
    Widget::Glance,
    Widget::Clock,
    Widget::Weather,
    Widget::Calendar,
    Widget::Devbox,
    Widget::Projects,
    Widget::Focus,
    Widget::Devices,
    Widget::Messages,
    Widget::Markets,
    Widget::Folder,
    Widget::Tiles,
    Widget::Mixer,
    Widget::Storage,
    Widget::Github,
    Widget::Network,
    Widget::Clipboard,
    Widget::Countdown,
    Widget::Habits,
    Widget::Briefing,
    Widget::QuickLaunch,
    Widget::Scratchpad,
    Widget::Notes,
    Widget::Music,
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Card {
    pub widget: Widget,
    pub at: Point,
    pub size: Size,
    pub placed: Placed,
}

/// Who chose a card's place. Where two cards would overlap, the one further
/// down this list gives way.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Placed {
    /// The person, by dragging it or with a look.
    ByPerson,
    /// Halcyon, when it was switched on. Later ones give way: a new widget
    /// may grow once it has something to show.
    Found(usize),
    /// Nobody: it has no saved place.
    #[default]
    Automatic,
}

impl Card {
    pub(crate) fn rect(&self) -> [f32; 4] {
        [self.at[0], self.at[1], self.size[0], self.size[1]]
    }

    /// A tool nobody placed takes the room the other cards leave. Without
    /// any it waits, and never makes them move.
    fn takes_what_is_left(&self) -> bool {
        self.placed == Placed::Automatic && self.widget.is_tool()
    }
}

/// Which cards give way when two would overlap. The desktop and every
/// picture of it in Settings follow this one rule.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rule {
    /// Someone placed or sized a card, so crowded cards may form two stacks.
    pub arranged: bool,
    /// Every card has a surface of its own. Otherwise the default columns
    /// hold theirs, and only the cards beside them move.
    pub custom: bool,
}

impl Rule {
    pub(crate) fn of(config: &crate::config::Config, screen: Size) -> Self {
        let arranged = config.has_custom_positions();
        Self {
            arranged,
            // The default columns have fixed widths. Small logical outputs
            // use the same bounded individual geometry as arranged widgets.
            custom: arranged || config.multi_monitor() || screen[0] < 800. || screen[1] < 500.,
        }
    }

    pub(crate) fn moves(self, widget: Widget) -> bool {
        self.custom || widget.floating()
    }
}

/// Gives each card its spot on one display, in the order the cards come in.
/// Cards that may not move stay where they are. The others follow as they
/// were [`Placed`], then in placement order: each at its own spot, or the
/// nearest free one. A tool nobody placed lines up in the first gap instead.
/// `None` keeps a card off the desktop until there is room again, rather
/// than on top of another.
pub(crate) fn place(
    cards: impl IntoIterator<Item = Card>,
    screen: Size,
    moves: impl Fn(Widget) -> bool,
) -> Vec<(Widget, Option<Point>)> {
    let cards: Vec<Card> = cards.into_iter().collect();
    let mut order: Vec<usize> = (0..cards.len()).collect();
    order.sort_by_key(|&i| (moves(cards[i].widget), cards[i].placed));
    let mut placed = Vec::new();
    let mut spots: Vec<_> = cards.iter().map(|card| (card.widget, None)).collect();
    for i in order {
        let card = cards[i];
        let own = super::clamp(card.at, card.size, screen);
        let at = if !moves(card.widget) {
            Some(card.at)
        } else if card.takes_what_is_left() && !super::is_clear(own, card.size, &placed) {
            super::first_gap(card.size, &placed, screen)
        } else {
            super::free_spot(card.at, card.size, &placed, screen)
        };
        spots[i].1 = at;
        placed.extend(at.map(|at| Card { at, ..card }.rect()));
    }
    spots
}

/// The visible geometry when editing began and the underlying preferences.
/// Undo may run after several gestures have already written to disk.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Edit {
    key: &'static str,
    shown_at: Point,
    shown_size: Size,
    saved_at: Option<Point>,
    saved_size: Option<Size>,
}

impl Edit {
    pub(crate) fn new(
        card: Card,
        screen: Size,
        positions: &BTreeMap<String, Point>,
        sizes: &BTreeMap<String, Size>,
    ) -> Self {
        let key = card.widget.key();
        Self {
            key,
            shown_at: crate::layout_state::encode_position(card.widget, card.at, card.size, screen),
            shown_size: card.size,
            saved_at: positions.get(key).copied(),
            saved_size: sizes.get(key).copied(),
        }
    }

    pub(crate) fn show(
        &self,
        positions: &mut BTreeMap<String, Point>,
        sizes: &mut BTreeMap<String, Size>,
    ) {
        positions.insert(self.key.into(), self.shown_at);
        sizes.insert(self.key.into(), self.shown_size);
    }

    /// An unchanged dimension retains its original preference. If a gesture
    /// is undone entirely, automatic placement or sizing stays automatic.
    pub(crate) fn restore(
        &self,
        positions: &mut BTreeMap<String, Point>,
        sizes: &mut BTreeMap<String, Size>,
    ) {
        for (values, shown, saved) in [
            (positions, self.shown_at, self.saved_at),
            (sizes, self.shown_size, self.saved_size),
        ] {
            let Some(value) = values.get_mut(self.key) else {
                continue;
            };
            if let Some(saved) = saved {
                for i in 0..2 {
                    if value[i] == shown[i] {
                        value[i] = saved[i];
                    }
                }
            } else if *value == shown {
                values.remove(self.key);
            }
        }
    }
}

fn ordinary_placement_fits(cards: &[Card], screen: Size) -> bool {
    place(cards.iter().copied(), screen, |_| true)
        .into_iter()
        .zip(cards)
        .all(|((_, at), card)| at.is_some() || card.takes_what_is_left())
}

/// Use the existing height budgeter without ever crossing a card's minimum.
/// Keep as much of each saved vertical position as the rest of its stack allows.
fn stack(
    cards: &mut [Card],
    height: f32,
    group_height: &impl Fn(Widget) -> Option<f32>,
) -> Option<()> {
    if cards.is_empty() {
        return Some(());
    }
    // Don't collapse a deliberate grid or unrelated columns into one stack.
    let start = cards.iter().map(|c| c.at[0]).fold(0., f32::max);
    if cards.iter().any(|c| c.at[0] + c.size[0] <= start) {
        return None;
    }
    cards.sort_by(|a, b| a.at[1].total_cmp(&b.at[1]));
    let column: Vec<_> = cards
        .iter()
        .map(|c| drawer::ColumnCard {
            widget: c.widget,
            wanted: c.size[1].ceil(),
            least: group_height(c.widget)
                .unwrap_or_else(|| minimum_size(c.widget)[1])
                .min(c.size[1])
                .ceil(),
        })
        .collect();
    let gaps = (column.len() - 1) as f32 * WIDGET_GAP;
    let room = height - 2. * EDGE_GAPS[1];
    if column.iter().map(|c| c.least).sum::<f32>() + gaps > room {
        return None;
    }
    let heights = drawer::fit_column(&column, room);
    let mut remaining = gaps;
    for ((card, (_, h)), budget) in cards.iter_mut().zip(heights).zip(column) {
        let height = h.floor().max(budget.least);
        card.size[1] = card.size[1].min(height);
        remaining += height;
    }
    let mut y = EDGE_GAPS[1];
    for card in cards {
        let latest = height - EDGE_GAPS[1] - remaining;
        card.at[1] = card.at[1].round().min(latest).max(y);
        let step = card.size[1].ceil() + WIDGET_GAP;
        remaining -= step;
        y = card.at[1] + step;
    }
    Some(())
}

/// Takes a single output's visible cards in placement order. All results
/// are derived from the original positions, never from a previous fit.
pub(crate) fn side_stacks(
    cards: Vec<Card>,
    screen: Size,
    group_height: impl Fn(Widget) -> Option<f32>,
) -> Option<Vec<Card>> {
    if cards.len() < 2 || ordinary_placement_fits(&cards, screen) {
        return None;
    }
    let [width, height] = screen.map(f32::floor);
    let (mut left, mut right): (Vec<_>, Vec<_>) = cards
        .into_iter()
        .partition(|c| c.at[0] + c.size[0] * 0.5 <= width * 0.5);
    stack(&mut left, height, &group_height)?;
    stack(&mut right, height, &group_height)?;
    // Keep the two sides apart, shifting only cards that cross the gap.
    let widest = |side: &[Card]| side.iter().map(|c| c.size[0].ceil()).fold(0., f32::max);
    let gap = if left.is_empty() || right.is_empty() {
        0.
    } else {
        WIDGET_GAP
    };
    let lo = EDGE_GAPS[0] + widest(&left);
    let hi = width - EDGE_GAPS[0] - widest(&right) - gap;
    if lo > hi {
        return None;
    }
    let split = ((width - gap) / 2.).round().clamp(lo, hi);
    for c in &mut left {
        c.at[0] = c.at[0].min(split - c.size[0].ceil()).max(EDGE_GAPS[0]);
    }
    for c in &mut right {
        c.at[0] = c.at[0]
            .max(split + gap)
            .min(width - EDGE_GAPS[0] - c.size[0].ceil());
    }
    left.extend(right);
    Some(left)
}

/// Project a read-only Settings scene. Only the cards on this display can
/// take space from each other. The placement editor keeps the fit separate
/// from the maps it can save.
pub(crate) fn preview(
    snapshot: &crate::layout_state::Snapshot,
    visible: impl Fn(Widget) -> bool,
    group_heights: &BTreeMap<Widget, f32>,
) -> Vec<Card> {
    let cards = preview_cards(snapshot, visible);
    side_stacks(cards, snapshot.screen, |w| group_heights.get(&w).copied()).unwrap_or_default()
}

/// Draw the same layout as the desktop. The placement editor only asks for
/// the optional fit. A picture also needs the offsets ordinary placement
/// chose for cards whose preferred locations are already taken, and leaves
/// out the cards the desktop has no room for.
pub(crate) fn scene(
    snapshot: &crate::layout_state::Snapshot,
    visible: impl Fn(Widget) -> bool,
    group_heights: &BTreeMap<Widget, f32>,
    rule: Rule,
) -> Vec<Card> {
    let cards = preview_cards(snapshot, visible);
    let screen = snapshot.screen;
    if rule.arranged
        && let Some(fitted) = side_stacks(cards.clone(), screen, |w| group_heights.get(&w).copied())
    {
        return fitted;
    }
    let spots = place(cards.iter().copied(), screen, |w| rule.moves(w));
    cards
        .iter()
        .zip(spots)
        .filter_map(|(card, (_, at))| Some(Card { at: at?, ..*card }))
        .collect()
}

/// The cards `config` shows on the display of `snapshot`, where the desktop
/// draws them. Leaves only that display's widgets in `snapshot`, with each
/// stack as one card.
pub(crate) fn on_display(
    snapshot: &mut crate::layout_state::Snapshot,
    config: &crate::config::Config,
) -> Vec<Card> {
    let visible = |widget| config.widget_visible(widget);
    let heights = crate::config::stacks::project(snapshot, &config.widget_stacks, visible);
    if let Some(output) = snapshot.display.as_ref().and_then(|d| d.output.as_ref()) {
        snapshot.widgets.retain(|widget| {
            snapshot.widget_displays.get(&widget.key).map_or_else(
                || {
                    snapshot.widget_displays.is_empty()
                        || !config
                            .widget_monitors
                            .get(&widget.key)
                            .is_some_and(|p| p.hide_disconnected)
                },
                |assigned| assigned == output,
            )
        });
    }
    let rule = Rule::of(config, snapshot.screen);
    scene(snapshot, visible, &heights, rule)
}

fn preview_cards(snapshot: &crate::layout_state::Snapshot, visible: impl Fn(Widget) -> bool) -> Vec<Card> {
    PLACEMENT_ORDER
        .into_iter()
        .filter(|w| visible(*w))
        .filter_map(|widget| {
            let g = snapshot.widgets.iter().find(|g| g.key == widget.key())?;
            Some(Card {
                widget,
                at: g.position,
                size: g.size,
                placed: g.placed,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use Widget::*;

    fn example(screen: Size) -> Vec<Card> {
        [
            (Clock, [0.05, 0.05], [490., 200.]),
            (Weather, [0.95, 0.06], [377., 195.]),
            (Calendar, [0.05, 0.74], [372., 305.]),
            (Devbox, [0.95, 0.80], [377., 301.]),
        ]
        .into_iter()
        .map(|(widget, anchor, size)| Card {
            widget,
            at: crate::layout::decode(anchor, size, screen),
            size,
            placed: Placed::ByPerson,
        })
        .collect()
    }

    #[test]
    fn side_stacks_keep_card_order_and_fit_inside_fractional_outputs() {
        for screen in [[960., 540.], [1097.1428, 617.1429]] {
            let original = example(screen);
            let cards = side_stacks(original.clone(), screen, |_| None).unwrap();
            assert_eq!(
                cards.iter().map(|c| c.widget).collect::<Vec<_>>(),
                vec![Clock, Calendar, Weather, Devbox]
            );
            for (i, card) in cards.iter().enumerate() {
                let prior = original.iter().find(|p| p.widget == card.widget).unwrap();
                for axis in 0..2 {
                    assert!(card.size[axis] >= minimum_size(card.widget)[axis]);
                    assert!(card.size[axis] <= prior.size[axis]);
                    assert!(card.at[axis] >= EDGE_GAPS[axis]);
                    assert!(card.at[axis] + card.size[axis] <= screen[axis] - EDGE_GAPS[axis]);
                }
                for other in &cards[..i] {
                    let rect = |c: &Card| [c.at[0], c.at[1], c.size[0], c.size[1]];
                    assert!(!crate::layout::crowds(rect(card), rect(other), WIDGET_GAP));
                }
                if screen[1] > 600. {
                    assert_eq!(card.size, prior.size, "there is room at 175%");
                }
            }
        }
    }

    #[test]
    fn a_saved_place_is_kept_and_an_unplaced_tool_takes_the_first_gap() {
        let screen = [1000., 800.];
        let card = |widget, at, placed| Card {
            widget,
            at,
            size: [300., 200.],
            placed,
        };
        // Focus comes first in placement order, but somebody put Notes there.
        let focus = card(Focus, [30., 60.], Placed::Automatic);
        let notes = card(Notes, [24., 48.], Placed::ByPerson);
        let gap = [324. + WIDGET_GAP, 48.];
        assert_eq!(
            place([focus, notes], screen, |_| true),
            [(Focus, Some(gap)), (Notes, Some([24., 48.]))]
        );
        // Without any room the tool waits, and the placed card still stays.
        let full = Card {
            size: [900., 700.],
            ..notes
        };
        assert_eq!(
            place([focus, full], screen, |_| true),
            [(Focus, None), (Notes, Some([24., 48.]))]
        );
        assert!(ordinary_placement_fits(&[focus, full], screen));
        // Focus is earlier in placement order, but Halcyon put it there
        // later than Notes, or a person placed Notes.
        let found = card(Focus, [30., 60.], Placed::Found(1));
        for placed in [Placed::Found(0), Placed::ByPerson] {
            let spots = place([found, Card { placed, ..notes }], screen, |_| true);
            assert_eq!(spots[1], (Notes, Some(notes.at)));
            assert_ne!(spots[0].1, Some(found.at));
        }
    }

    #[test]
    fn side_stacks_leave_ordinary_or_impossible_layouts_alone() {
        for screen in [[1920., 1080.], [1280., 720.], [960., 420.], [800., 540.]] {
            assert!(side_stacks(example(screen), screen, |_| None).is_none(), "{screen:?}");
        }
        let mut grid = example([960., 540.]);
        grid.push(Card {
            widget: Focus,
            at: [23., 89.],
            size: [280., 160.],
            placed: Placed::ByPerson,
        });
        assert!(side_stacks(grid, [960., 540.], |_| None).is_none());
    }
}
