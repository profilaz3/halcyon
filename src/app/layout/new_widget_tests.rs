//! A widget that is switched on lines up with the cards already there, takes
//! the first gap it fits in and leaves every other card alone.
use super::*;
use std::process::Command;

mod arrange;

fn isolated(name: &str) -> bool {
    if std::env::var("HALCYON_NEW_WIDGET_TEST").as_deref() == Ok(name) {
        return false;
    }
    let folder = crate::test_env::TempPath::new("new-widget");
    let root = folder.root();
    for part in ["config", "data", "cache", "state", "runtime", "system/cosmic"] {
        std::fs::create_dir_all(root.join(part)).unwrap();
    }
    let status = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            &format!("app::layout::new_widget_tests::{name}"),
            "--nocapture",
        ])
        .env("HALCYON_NEW_WIDGET_TEST", name)
        .env("DESKTOP_CARDS_CONFIG", root.join("config.json"))
        .env("DESKTOP_CARDS_DESKTOP_ROOT", &root)
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .env("XDG_STATE_HOME", root.join("state"))
        .env("XDG_RUNTIME_DIR", root.join("runtime"))
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .status()
        .unwrap();
    assert!(status.success(), "fixture failed: {}", root.display());
    true
}

/// The desktop on one `screen`, with the usual four cards and `config`.
fn desktop(screen: [f32; 2], mut config: serde_json::Value) -> Cards {
    config["glance"] = serde_json::json!({"enabled": false});
    config["enabled_widgets"] = serde_json::json!(["clock", "weather", "calendar", "devbox"]);
    std::fs::write(Config::path().unwrap(), config.to_string()).unwrap();
    let (mut cards, _) = Cards::init(Core::default(), Config::load());
    std::mem::forget(cards.test_output_ready());
    cards.screen_size = screen;
    publish(&cards);
    cards
}

fn publish(cards: &Cards) {
    crate::layout_state::publish(
        &cards.layout_snapshot(),
        crate::layout_state::next_generation(),
    );
}

/// Turns `widget` on or off as its switch does, in Settings or on the desktop.
fn switch(cards: &mut Cards, widget: Widget, on: bool) {
    let mut config = cards.config.clone();
    config.save_widget(widget, on).unwrap();
    let _ = cards.apply_config(config);
    publish(cards);
}

fn switch_on(cards: &mut Cards, widget: Widget) {
    switch(cards, widget, true);
}

/// Every card on the desktop, as `[x, y, width, height]`.
fn on_desktop(cards: &Cards) -> Vec<(Widget, [f32; 4])> {
    Widget::ALL
        .into_iter()
        .filter(|widget| cards.config.widget_visible(*widget))
        .map(|widget| (widget, cards.placed_position(widget), cards.widget_size(widget)))
        .filter(|(_, at, _)| *at != OFF_DESKTOP)
        .map(|(widget, [x, y], [w, h])| (widget, [x, y, w, h]))
        .collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

/// One usual gap from `b`, with one edge in line with it.
fn lines_up(a: [f32; 4], b: [f32; 4]) -> bool {
    let gap = crate::layout::WIDGET_GAP;
    (0..2).any(|along| {
        let across = 1 - along;
        let end = |r: [f32; 4], axis: usize| r[axis] + r[axis + 2];
        (near(a[along], end(b, along) + gap) || near(b[along], end(a, along) + gap))
            && (near(a[across], b[across]) || near(end(a, across), end(b, across)))
    })
}

fn unmoved(before: &[(Widget, [f32; 4])], after: &[(Widget, [f32; 4])]) {
    for (widget, was) in before {
        let now = after.iter().find(|(w, _)| w == widget);
        let now = now.unwrap_or_else(|| panic!("{widget:?} is gone")).1;
        assert!(
            (0..4).all(|i| near(was[i], now[i])),
            "{widget:?} moved from {was:?} to {now:?}"
        );
    }
}

const TEN: [Widget; 10] = [
    Widget::Notes,
    Widget::Focus,
    Widget::Countdown,
    Widget::Storage,
    Widget::Tiles,
    Widget::Network,
    Widget::Habits,
    Widget::Briefing,
    Widget::QuickLaunch,
    Widget::Devices,
];

#[test]
fn ten_new_widgets_line_up_and_move_nothing() {
    if isolated("ten_new_widgets_line_up_and_move_nothing") {
        return;
    }
    let mut cards = desktop([2560., 1440.], serde_json::json!({}));
    for widget in TEN {
        let before = on_desktop(&cards);
        switch_on(&mut cards, widget);
        let after = on_desktop(&cards);
        unmoved(&before, &after);
        let (_, new) = after
            .iter()
            .find(|(w, _)| *w == widget)
            .unwrap_or_else(|| panic!("no room for {widget:?}"));
        assert!(
            before.iter().any(|(_, card)| lines_up(*new, *card)),
            "{widget:?} at {new:?} lines up with nothing: {before:?}"
        );
    }
    // The switch and the place are one change: a restart shows the same.
    let shown = on_desktop(&cards);
    cards.config = Config::load();
    unmoved(&shown, &on_desktop(&cards));
}

#[test]
fn a_new_widget_never_moves_one_you_placed() {
    if isolated("a_new_widget_never_moves_one_you_placed") {
        return;
    }
    // Storage stands where Focus would start, and Devices right above the
    // right column, which grows when Projects joins it.
    let screen = [1920., 1080.];
    let column = desktop(screen, serde_json::json!({})).placed_position(Widget::Weather);
    let place = |widget, at| {
        crate::layout::encode(
            at,
            crate::tools::cards::size(widget, &Config::default()),
            screen,
        )
    };
    let above = column[1] - crate::layout::WIDGET_GAP - 160.;
    let mut cards = desktop(
        screen,
        serde_json::json!({
            "storage": {"enabled": true}, "devices": {"enabled": true},
            "widget_positions": {
                "storage": place(Widget::Storage, [820., 88.]),
                "devices": place(Widget::Devices, [column[0], above]),
            },
        }),
    );
    for widget in [Widget::Focus, Widget::Projects] {
        let before = on_desktop(&cards);
        switch_on(&mut cards, widget);
        let after = on_desktop(&cards);
        let placed = |cards: &[(Widget, [f32; 4])]| -> Vec<_> {
            cards
                .iter()
                .filter(|(w, _)| matches!(w, Widget::Storage | Widget::Devices))
                .copied()
                .collect()
        };
        unmoved(&placed(&before), &placed(&after));
        assert!(after.iter().any(|(w, _)| *w == widget), "{widget:?}");
    }
}

#[test]
fn a_widget_that_comes_back_gives_way() {
    if isolated("a_widget_that_comes_back_gives_way") {
        return;
    }
    let mut cards = desktop([1920., 1080.], serde_json::json!({}));
    switch_on(&mut cards, Widget::Focus);
    let first = on_desktop(&cards);
    switch(&mut cards, Widget::Focus, false);
    // Nothing took its place: it is back where it was.
    switch_on(&mut cards, Widget::Focus);
    unmoved(&first, &on_desktop(&cards));
    switch(&mut cards, Widget::Focus, false);
    // Habits stands there now and stays.
    switch_on(&mut cards, Widget::Habits);
    let before = on_desktop(&cards);
    switch_on(&mut cards, Widget::Focus);
    unmoved(&before, &on_desktop(&cards));
}

#[test]
fn a_new_widget_that_grows_later_gives_way_itself() {
    if isolated("a_new_widget_that_grows_later_gives_way_itself") {
        return;
    }
    let mut cards = desktop(
        [1920., 980.],
        serde_json::json!({
            "notes": {"enabled": true},
            "widget_positions": {"clock": [0., 0.], "notes": [0.47, 0.38]},
        }),
    );
    for widget in [Widget::Weather, Widget::Calendar, Widget::Devbox] {
        switch(&mut cards, widget, false);
    }
    for widget in [
        Widget::Focus,
        Widget::Storage,
        Widget::Network,
        Widget::Habits,
        Widget::Countdown,
        Widget::Mixer,
        Widget::Scratchpad,
        Widget::QuickLaunch,
        Widget::Devbox,
    ] {
        let before = on_desktop(&cards);
        switch_on(&mut cards, widget);
        unmoved(&before, &on_desktop(&cards));
    }
    // System monitor learns how many graphics cards there are a moment after
    // it is switched on, and gets a row for each.
    let mut others = on_desktop(&cards);
    let size = cards.widget_size(Widget::Devbox);
    cards.metrics.gpus = vec![Default::default(); 2];
    publish(&cards);
    assert!(cards.widget_size(Widget::Devbox)[1] > size[1]);
    others.retain(|(widget, _)| *widget != Widget::Devbox);
    let grown = on_desktop(&cards);
    unmoved(&others, &grown);
    assert_eq!(grown.len(), others.len() + 1, "{grown:?}");
}

#[test]
fn only_the_new_widget_waits_when_nothing_fits() {
    if isolated("only_the_new_widget_waits_when_nothing_fits") {
        return;
    }
    let mut cards = desktop([1280., 800.], serde_json::json!({}));
    let mut left_out = Vec::new();
    for widget in TEN {
        let before = on_desktop(&cards);
        switch_on(&mut cards, widget);
        let after = on_desktop(&cards);
        unmoved(&before, &after);
        if !after.iter().any(|(w, _)| *w == widget) {
            let taken: Vec<_> = after.iter().map(|(_, rect)| *rect).collect();
            let size = cards.widget_size(widget);
            assert_eq!(
                crate::layout::free_spot([24., 48.], size, &taken, cards.screen_size),
                None,
                "{widget:?} fits"
            );
            left_out.push(widget);
        }
    }
    assert!(!left_out.is_empty() && left_out.len() < TEN.len(), "{left_out:?}");
}
