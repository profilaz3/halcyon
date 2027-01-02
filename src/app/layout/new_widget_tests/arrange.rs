//! Arrange shows the desktop as it is. A card without room is not drawn on
//! top of the others: it waits, named in the bar below, until there is room.
use super::*;
use crate::native_test::Native;

const SMALL: [f32; 2] = [1280., 800.];

/// The usual four cards and nine tools, more than a small `screen` holds.
fn crowded(screen: [f32; 2]) -> Cards {
    let on = serde_json::json!({"enabled": true});
    desktop(
        screen,
        serde_json::json!({
            "notes": on, "focus": on, "devices": on, "storage": on, "network": on,
            "clipboard": on, "countdown": on, "habits": on, "mixer": on,
        }),
    )
}

/// Every card on the desktop, on the whole pixels its surface lands on.
fn seen(cards: &Cards) -> Vec<(Widget, [f32; 4])> {
    on_desktop(cards)
        .into_iter()
        .map(|(widget, [x, y, w, h])| {
            let [x, y] = cards.arrange_origin(widget, [x, y]);
            (widget, [x, y, w, h])
        })
        .collect()
}

/// Every card Arrange draws.
fn drawn(cards: &Cards) -> Vec<(Widget, [f32; 4])> {
    Widget::ALL
        .into_iter()
        .filter(|widget| cards.arrange_slot(*widget))
        .map(|widget| {
            let motion::BoxOnScreen { at, size } = cards.arrange_box(widget);
            (widget, [at[0], at[1], size[0], size[1]])
        })
        .collect()
}

fn widgets(cards: &[(Widget, [f32; 4])]) -> Vec<Widget> {
    cards.iter().map(|(widget, _)| *widget).collect()
}

fn tools(cards: &[(Widget, [f32; 4])]) -> Vec<(Widget, [f32; 4])> {
    cards.iter().copied().filter(|(widget, _)| widget.is_tool()).collect()
}

/// The cards that are switched on and that Arrange does not draw.
fn waiting(cards: &Cards) -> Vec<Widget> {
    Widget::ALL
        .into_iter()
        .filter(|widget| cards.config.widget_visible(*widget) && !cards.arrange_slot(*widget))
        .collect()
}

fn apart(cards: &[(Widget, [f32; 4])]) {
    for (i, (one, a)) in cards.iter().enumerate() {
        for (other, b) in &cards[i + 1..] {
            let over = |axis: usize| (a[axis] + a[axis + 2]).min(b[axis] + b[axis + 2]) - a[axis].max(b[axis]);
            assert!(
                over(0) < 1. || over(1) < 1.,
                "{one:?} at {a:?} and {other:?} at {b:?} cover each other"
            );
        }
    }
}

fn texts(cards: &Cards) -> Vec<String> {
    Native::new(cosmic::iced::Size::new(cards.screen_size[0], cards.screen_size[1]))
        .placed_text(cards.layout_view())
        .into_iter()
        .map(|(text, _)| text)
        .collect()
}

#[test]
fn arrange_shows_what_the_desktop_shows() {
    if isolated("arrange::arrange_shows_what_the_desktop_shows") {
        return;
    }
    let mut cards = crowded(SMALL);
    let before = seen(&cards);
    let on = Widget::ALL.into_iter().filter(|w| cards.config.widget_visible(*w)).count();
    assert!(before.len() < on, "the screen holds every card");
    let _ = cards.arrange();
    let shown = drawn(&cards);
    assert_eq!(widgets(&shown), widgets(&before));
    unmoved(&before, &shown);
    apart(&shown);
}

#[test]
fn a_card_comes_back_once_there_is_room() {
    if isolated("arrange::a_card_comes_back_once_there_is_room") {
        return;
    }
    let mut cards = crowded(SMALL);
    let _ = cards.arrange();
    let before = drawn(&cards);
    assert!(!waiting(&cards).is_empty());
    let _ = cards.update(Message::LayoutShow(Widget::Devbox, false));
    let after = drawn(&cards);
    apart(&after);
    assert!(
        after.iter().any(|(widget, _)| !widgets(&before).contains(widget)),
        "the room System monitor leaves stays empty: {after:?}"
    );
    let _ = cards.update(Message::LayoutUndo);
    assert_eq!(widgets(&drawn(&cards)), widgets(&before));
}

#[test]
fn a_resize_on_a_full_desktop_leaves_the_other_tools_alone() {
    if isolated("arrange::a_resize_on_a_full_desktop_leaves_the_other_tools_alone") {
        return;
    }
    // A resize saves the places of the cards around it as well. A card
    // without room has none to save, and must not push others off later.
    let mut cards = crowded(SMALL);
    let others = |cards: &Cards| -> Vec<_> {
        tools(&seen(cards)).into_iter().filter(|(widget, _)| *widget != Widget::Focus).collect()
    };
    let before = others(&cards);
    assert!(!before.is_empty());
    let width = cards.widget_size(Widget::Focus)[0];
    let _ = cards.arrange();
    let without = waiting(&cards);
    assert!(!without.is_empty());
    let _ = cards.update(Message::LayoutSelect(Widget::Focus));
    let _ = cards.update(Message::LayoutResize([1, 0]));
    let _ = cards.finish_arrange(true);
    assert!(cards.widget_size(Widget::Focus)[0] > width, "Focus did not grow");
    let after = others(&cards);
    assert_eq!(widgets(&after), widgets(&before));
    unmoved(&before, &after);
    let saved = Config::load().widget_positions;
    for widget in without {
        assert!(!saved.contains_key(widget.key()), "{widget:?} got a place");
    }
}

#[test]
fn reset_lays_the_cards_out_as_the_desktop_does() {
    if isolated("arrange::reset_lays_the_cards_out_as_the_desktop_does") {
        return;
    }
    let mut cards = crowded([1600., 1000.]);
    let before = seen(&cards);
    let _ = cards.arrange();
    let _ = cards.update(Message::LayoutDefaults);
    let shown = drawn(&cards);
    apart(&shown);
    assert_eq!(widgets(&shown), widgets(&before));
    unmoved(&before, &shown);
    let _ = cards.finish_arrange(true);
    assert!(Config::load().widget_positions.is_empty(), "Reset saved places");
}

#[test]
fn the_bar_names_the_cards_without_room() {
    if isolated("arrange::the_bar_names_the_cards_without_room") {
        return;
    }
    let mut cards = crowded(SMALL);
    let _ = cards.arrange();
    let without = waiting(&cards);
    let shown = texts(&cards);
    assert!(shown.iter().any(|text| text == "No room:"), "{shown:?}");
    for widget in &without {
        assert!(shown.iter().any(|text| text == widget.title()), "{widget:?}: {shown:?}");
    }
    let _ = cards.update(Message::LayoutSelect(without[0]));
    let note = format!(
        "No room for {}. Make it smaller, or move or hide another widget.",
        without[0].title()
    );
    let shown = texts(&cards);
    assert!(shown.contains(&note), "{shown:?}");
}

/// Nobody has placed these cards. The desktop lays them out anew when one
/// goes, so Arrange shows that before Done, not after it.
fn closes_the_gap(mut cards: Cards) {
    let _ = cards.arrange();
    let before = drawn(&cards);
    let _ = cards.update(Message::LayoutShow(Widget::Devbox, false));
    let shown = drawn(&cards);
    apart(&shown);
    let weather = |cards: &[(Widget, [f32; 4])]| {
        cards.iter().find(|(widget, _)| *widget == Widget::Weather).unwrap().1
    };
    assert!(weather(&shown)[1] > weather(&before)[1] + 1., "Weather stays where it was");
    let _ = cards.finish_arrange(true);
    let after = seen(&cards);
    assert_eq!(widgets(&after), widgets(&shown));
    unmoved(&shown, &after);
    assert!(Config::load().widget_positions.is_empty(), "hiding a card saved places");
}

#[test]
fn hiding_a_card_closes_the_gap_as_the_desktop_does() {
    if isolated("arrange::hiding_a_card_closes_the_gap_as_the_desktop_does") {
        return;
    }
    closes_the_gap(desktop([1600., 1000.], serde_json::json!({})));
}

#[test]
fn hiding_a_card_on_a_crowded_desktop_shows_where_the_others_go() {
    if isolated("arrange::hiding_a_card_on_a_crowded_desktop_shows_where_the_others_go") {
        return;
    }
    closes_the_gap(crowded([1600., 1000.]));
}

#[test]
fn undo_puts_a_hidden_card_and_its_neighbors_back() {
    if isolated("arrange::undo_puts_a_hidden_card_and_its_neighbors_back") {
        return;
    }
    let mut cards = desktop([1600., 1000.], serde_json::json!({}));
    let _ = cards.arrange();
    let before = drawn(&cards);
    let _ = cards.update(Message::LayoutShow(Widget::Devbox, false));
    let _ = cards.update(Message::LayoutUndo);
    let back = drawn(&cards);
    assert_eq!(widgets(&back), widgets(&before));
    unmoved(&before, &back);
    let _ = cards.finish_arrange(true);
    unmoved(&before, &seen(&cards));
    assert!(Config::load().widget_positions.is_empty(), "Undo saved places");
}

#[test]
fn a_card_someone_placed_stays_when_another_goes() {
    if isolated("arrange::a_card_someone_placed_stays_when_another_goes") {
        return;
    }
    let mut cards = desktop([1600., 1000.], serde_json::json!({}));
    let _ = cards.arrange();
    let _ = cards.update(Message::LayoutSelect(Widget::Weather));
    let _ = cards.update(Message::LayoutKey(
        cosmic::iced::keyboard::Key::Named(cosmic::iced::keyboard::key::Named::ArrowLeft),
        true,
    ));
    let placed = drawn(&cards);
    let weather: Vec<_> =
        placed.into_iter().filter(|(widget, _)| *widget == Widget::Weather).collect();
    let _ = cards.update(Message::LayoutShow(Widget::Devbox, false));
    unmoved(&weather, &drawn(&cards));
    let _ = cards.finish_arrange(true);
    unmoved(&weather, &seen(&cards));
}
