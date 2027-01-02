//! Windows exist only while they show something. Each open layer surface
//! holds its own swapchain buffers and renderer, so a hidden widget, the
//! folded-away edge menu and the idle arrange surface close (or shrink)
//! instead of waiting off screen, and a second display is measured by thin
//! strips rather than a window its size.
use super::*;
use crate::config::edge_menu::Side;
use crate::config::monitors::WidgetMonitor;
use crate::displays::WlOutput;
use crate::displays::{
    OutputEvent,
    test_support::{Wire, info, isolated},
};
use cosmic::iced::futures::StreamExt;
use cosmic::iced::keyboard;
use cosmic::iced::platform_specific::runtime::wayland::layer_surface::Action as LayerAction;
use cosmic::iced::runtime::{Action as RuntimeAction, platform_specific, task};
use std::collections::BTreeMap;

/// The layer surfaces the compositor would have open, built by applying
/// every create and destroy in the order the app sends them.
#[derive(Default)]
struct Desk {
    open: BTreeMap<window::Id, SctkLayerSurfaceSettings>,
    destroyed: Vec<window::Id>,
}

impl Desk {
    fn run(&mut self, cards: &mut Cards, task: Task<Message>) {
        let mut pending = vec![task];
        while let Some(task) = pending.pop() {
            let Some(mut stream) = task::into_stream(task) else {
                continue;
            };
            cosmic::iced::futures::executor::block_on(async {
                while let Some(action) = stream.next().await {
                    match action {
                        RuntimeAction::Output(cosmic::Action::App(message)) => {
                            pending.push(cards.update(message))
                        }
                        RuntimeAction::PlatformSpecific(platform_specific::Action::Wayland(
                            platform_specific::wayland::Action::LayerSurface(action),
                        )) => match action {
                            LayerAction::LayerSurface { builder } => {
                                assert!(
                                    !self.open.contains_key(&builder.id),
                                    "{} created twice",
                                    builder.namespace
                                );
                                self.open.insert(builder.id, builder);
                            }
                            LayerAction::Destroy(id) => {
                                self.destroyed.push(id);
                                self.open.remove(&id);
                            }
                            LayerAction::Margin { id, margin } => {
                                if let Some(surface) = self.open.get_mut(&id) {
                                    surface.margin = margin;
                                }
                            }
                            _ => {}
                        },
                        _ => {}
                    }
                }
            });
        }
    }
    fn send(&mut self, cards: &mut Cards, message: Message) {
        let task = cards.update(message);
        self.run(cards, task);
    }
    /// The compositor sizes one of the app's own surfaces (`Cards::ids`).
    fn resize(&mut self, cards: &mut Cards, index: usize, width: f32, height: f32) {
        let id = cards.ids[index];
        self.send(
            cards,
            Message::SurfaceResized(id, cosmic::iced::Size::new(width, height)),
        );
    }
    /// The open windows by name, without the `halcyon-` prefix.
    fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .open
            .values()
            .map(|s| s.namespace.trim_start_matches("halcyon-").to_owned())
            .collect();
        names.sort();
        names
    }
    fn window(&self, cards: &Cards, widget: Widget) -> Option<&SctkLayerSurfaceSettings> {
        self.open.get(&cards.widget_id(widget))
    }
    /// The open windows on one display.
    fn on(&self, output: &WlOutput) -> Vec<&SctkLayerSurfaceSettings> {
        self.open
            .values()
            .filter(|s| matches!(&s.output, IcedOutput::Output(o) if o == output))
            .collect()
    }
    /// The open windows on one display by name, without the `halcyon-` prefix.
    fn names_on(&self, output: &WlOutput) -> Vec<String> {
        let mut names: Vec<String> = self
            .on(output)
            .into_iter()
            .map(|s| s.namespace.trim_start_matches("halcyon-").to_owned())
            .collect();
        names.sort();
        names
    }
    /// The compositor sizes one of the other display's strips: 0 is the one
    /// along the top (its usable width), 1 the one along the left (its usable
    /// height).
    fn resize_probe(&mut self, cards: &mut Cards, strip: usize, width: f32, height: f32) {
        let id = cards.extra_probes[0].ids[strip];
        self.send(
            cards,
            Message::SurfaceResized(id, cosmic::iced::Size::new(width, height)),
        );
    }
}

/// A 1920×1080 display as the compositor reports it: the output, then the
/// arrange strip along the top (the usable width) and the edge strip (the
/// usable height).
fn start(config: Config) -> (Cards, Desk, Wire) {
    // Showing and hiding saves through the file, so it holds the fixture.
    std::fs::write(
        Config::path().unwrap(),
        serde_json::to_vec(&config).unwrap(),
    )
    .unwrap();
    let wire = Wire::new();
    let (mut cards, _) = Cards::init(Core::default(), Config::try_load().unwrap());
    let mut desk = Desk::default();
    desk.send(
        &mut cards,
        Message::OutputChanged(
            OutputEvent::Created(Some(info(Some("DP-1"), (1920, 1080)))),
            wire.output(1),
        ),
    );
    let probe = desk
        .open
        .get(&cards.ids[5])
        .expect("the arrange surface measures the display");
    assert_eq!(probe.size, Some((Some(0), Some(1))), "a strip a pixel tall");
    assert_eq!(probe.anchor, Anchor::TOP | Anchor::LEFT | Anchor::RIGHT);
    assert!(
        desk.open.contains_key(&cards.ids[3]),
        "the edge strip measures the height"
    );
    desk.resize(&mut cards, 5, 1920., 1.);
    assert!(!cards.output_known, "the width alone isn't the display");
    desk.resize(&mut cards, 3, 2., 1080.);
    assert!(cards.output_known);
    assert_eq!(cards.screen_size, [1920., 1080.]);
    (cards, desk, wire)
}

/// Like the measured desktop: Clock and a Focus timer on screen, everything
/// else off, with saved places.
fn clock_and_focus() -> Config {
    let mut config = Config::default();
    config.enabled_widgets = vec!["clock".into()];
    config.glance.enabled = false;
    config.glance.initialized = true;
    config.focus.enabled = true;
    config.notes.enabled = false;
    config.music.enabled = false;
    config.widget_positions.insert("clock".into(), [0.06, 0.12]);
    config.widget_positions.insert("focus".into(), [0.93, 0.75]);
    config.widget_positions.insert("weather".into(), [0.5, 0.5]);
    config
}

#[test]
fn floating_shelf_survives_resize_and_other_apps_but_dismisses_on_lock_and_disable() {
    use crate::activity_island::floating::{Action, List, WIDTH};
    use crate::native_test::Native;
    use cosmic::iced::{
        Size,
        keyboard::{Key, key::Named},
    };
    if isolated(
        "app::surface_lifecycle_tests::floating_shelf_survives_resize_and_other_apps_but_dismisses_on_lock_and_disable",
    ) {
        return;
    }
    let (mut cards, mut desk, _wire) = start(clock_and_focus());
    let store = Config::path().unwrap().with_file_name("shelf.json");
    let targets = serde_json::json!({"items":[{"path":Config::path().unwrap()},{"url":"https://example.org/"}]});
    std::fs::write(&store, serde_json::to_vec(&targets).unwrap()).unwrap();
    let open = |cards: &mut Cards, desk: &mut Desk| {
        let task = cards.open_floating_shelf("DP-1", List::new(store.clone()));
        desk.run(cards, task);
    };
    open(&mut cards, &mut desk);
    let shelf = cards.floating_shelf.as_ref().unwrap();
    let id = shelf.id;
    let size = Size::new(WIDTH as f32, shelf.list.height() as f32);
    let layer = desk.open.get(&id).expect("one independent Shelf layer");
    assert_eq!(layer.namespace, "halcyon-floating-shelf");
    assert_eq!(layer.exclusive_zone, 0);
    assert!(matches!(
        layer.keyboard_interactivity,
        KeyboardInteractivity::OnDemand
    ));
    assert!(
        matches!(&layer.output, IcedOutput::Output(o) if *o == cards.selected_output.as_ref().unwrap().handle)
    );
    desk.send(&mut cards, Message::SurfaceResized(id, size));
    desk.send(&mut cards, Message::Unfocused(id));
    assert!(desk.open.contains_key(&id));
    let mut ui = Native::new(size);
    let first = ui.bounds(cards.view_window(id), "float-shelf-item-0");
    let second = ui.bounds(cards.view_window(id), "float-shelf-item-1");
    assert!(first.y + first.height < second.y && second.y + second.height <= size.height);
    let copy = ui.bounds(cards.view_window(id), "float-shelf-copy-0");
    assert!(first.x + first.width <= copy.x && copy.x + copy.width <= size.width);
    assert!(ui.duplicate_ids(cards.view_window(id)).is_empty());
    open(&mut cards, &mut desk);
    assert_eq!(cards.floating_shelf.as_ref().unwrap().id, id);
    desk.send(
        &mut cards,
        Message::FloatingShelf(id, Action::Dragging(true)),
    );
    desk.send(
        &mut cards,
        Message::KeyInput(id, Key::Named(Named::Escape), keyboard::Modifiers::empty()),
    );
    assert!(desk.open.contains_key(&id), "first Escape cancels the drag");
    desk.send(
        &mut cards,
        Message::KeyInput(id, Key::Named(Named::Escape), keyboard::Modifiers::empty()),
    );
    assert!(cards.floating_shelf.is_none() && !desk.open.contains_key(&id));
    open(&mut cards, &mut desk);
    let next = cards.floating_shelf.as_ref().unwrap().id;
    desk.send(&mut cards, Message::FloatingShelf(id, Action::Close));
    assert!(desk.open.contains_key(&next));
    for (locked, sleeping) in [(true, false), (false, true)] {
        let state = crate::rain::lifecycle::State {
            ready: true,
            locked,
            sleeping,
            ..Default::default()
        };
        desk.send(&mut cards, Message::RainLifecycle(state));
        open(&mut cards, &mut desk);
        assert!(cards.floating_shelf.is_none());
        assert!(!desk.names().iter().any(|n| n == "floating-shelf"));
        desk.send(&mut cards, Message::RainLifecycle(Default::default()));
        open(&mut cards, &mut desk);
        assert!(cards.floating_shelf.is_some());
    }
    let mut cfg = cards.config.clone();
    cfg.activity_island.shelf = false;
    let close = cards.apply_config(cfg);
    desk.run(&mut cards, close);
    open(&mut cards, &mut desk);
    assert!(cards.floating_shelf.is_none());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&std::fs::read(&store).unwrap()).unwrap(),
        targets
    );
}

#[test]
fn floating_shelf_follows_the_invoking_display_and_closes_on_unplug() {
    use crate::activity_island::floating::List;
    if isolated(
        "app::surface_lifecycle_tests::floating_shelf_follows_the_invoking_display_and_closes_on_unplug",
    ) {
        return;
    }
    let (mut cards, mut desk, _wire, external) = start_two();
    measure_dp2(&mut cards, &mut desk, DP2_USABLE);
    let store = Config::path().unwrap().with_file_name("shelf.json");
    let show = cards.open_floating_shelf("DP-1", List::new(store.clone()));
    desk.run(&mut cards, show);
    let first = cards.floating_shelf.as_ref().unwrap().id;
    let show = cards.open_floating_shelf("DP-2", List::new(store));
    desk.run(&mut cards, show);
    let second = cards.floating_shelf.as_ref().unwrap().id;
    assert_ne!(first, second);
    assert!(!desk.open.contains_key(&first));
    assert!(matches!(&desk.open[&second].output, IcedOutput::Output(o) if o == &external));
    desk.send(&mut cards, Message::SurfaceClosed(first));
    assert!(cards.floating_shelf.is_some());
    desk.send(
        &mut cards,
        Message::OutputChanged(OutputEvent::Removed, external),
    );
    assert!(cards.floating_shelf.is_none());
    assert!(!desk.open.contains_key(&second));
}

#[test]
fn hidden_widgets_have_no_window_and_showing_one_restores_it_with_its_state() {
    if isolated(
        "app::surface_lifecycle_tests::hidden_widgets_have_no_window_and_showing_one_restores_it_with_its_state",
    ) {
        return;
    }
    let (mut cards, mut desk, _wire) = start(clock_and_focus());
    assert!(cards.custom_layout());
    // Only what draws something: the two widgets, the edge strip that
    // reveals the edge menu, and the arrange strip that measures the width.
    assert_eq!(desk.names(), ["arrange", "clock", "edge", "focus"]);
    for widget in [
        Widget::Weather,
        Widget::Calendar,
        Widget::Devbox,
        Widget::Projects,
        Widget::Glance,
        Widget::Music,
        Widget::Notes,
    ] {
        assert!(
            desk.window(&cards, widget).is_none(),
            "{widget:?} has a window"
        );
        assert!(!cards.card_surface_open(widget) && !cards.tool_surface_open(widget));
    }

    // A running focus round survives its widget being hidden.
    let today = crate::tools::focus::today();
    cards
        .tools
        .focus
        .toggle(crate::tools::focus::now_ms(), &cards.config.focus, &today);
    assert!(cards.tools.focus.running());
    let session = cards.tools.focus.clone();
    let focus_window = desk.window(&cards, Widget::Focus).cloned().unwrap();
    let clock = cards.widget_id(Widget::Clock);

    desk.send(&mut cards, Message::ToggleWidget(Widget::Focus));
    assert!(!cards.config.widget_visible(Widget::Focus));
    assert!(desk.window(&cards, Widget::Focus).is_none());
    assert!(!cards.tool_surface_open(Widget::Focus));
    assert_eq!(cards.tools.focus, session);
    assert!(
        cards.tools_wake().is_some(),
        "the round still wakes the app"
    );

    desk.send(&mut cards, Message::ToggleWidget(Widget::Focus));
    let reopened = desk.window(&cards, Widget::Focus).expect("Focus is back");
    assert_eq!(reopened.size, focus_window.size);
    assert_eq!(
        (reopened.margin.top, reopened.margin.left),
        (focus_window.margin.top, focus_window.margin.left),
        "in its saved place"
    );
    assert_eq!(reopened.input_zone, focus_window.input_zone);
    assert_eq!(cards.tools.focus, session);
    assert!(cards.tools.focus.running());

    // A card opens alone, where it was saved, and closes again; the other
    // windows are never recreated.
    desk.destroyed.clear();
    desk.send(&mut cards, Message::ToggleWidget(Widget::Weather));
    let weather = desk
        .window(&cards, Widget::Weather)
        .expect("Weather opens")
        .clone();
    let place = cards.placed_position(Widget::Weather);
    let (inset, _) = cards.shadow_px();
    assert_eq!(weather.margin.left, place[0].round() as i32 - inset);
    assert_eq!(weather.margin.top, place[1].round() as i32 - inset);
    assert!(!desk.destroyed.contains(&clock));
    assert_eq!(
        desk.names(),
        ["arrange", "clock", "edge", "focus", "weather"]
    );
    desk.send(&mut cards, Message::ToggleWidget(Widget::Weather));
    assert!(desk.window(&cards, Widget::Weather).is_none());
    assert_eq!(
        cards.config.widget_positions.get("weather"),
        Some(&[0.5, 0.5])
    );
    assert!(!desk.destroyed.contains(&clock));

    // Hiding every widget at once closes all of their windows.
    let mut hidden = cards.config.clone();
    hidden.widgets_visible = false;
    let task = cards.update(Message::Preview);
    desk.run(&mut cards, task);
    let task = cards.apply_config(hidden);
    desk.run(&mut cards, task);
    let task = cards.update(Message::Preview);
    desk.run(&mut cards, task);
    assert_eq!(desk.names(), ["arrange", "edge"]);
    assert_eq!(cards.tools.focus, session);
    let mut shown = cards.config.clone();
    shown.widgets_visible = true;
    let task = cards.apply_config(shown);
    desk.run(&mut cards, task);
    let task = cards.update(Message::Preview);
    desk.run(&mut cards, task);
    assert_eq!(desk.names(), ["arrange", "clock", "edge", "focus"]);
    assert!(cards.tools.focus.running());
}

/// A window cannot change its size, so a card that does gets another one.
/// Opening a window is the slowest thing the desktop does, and a card that
/// opens again flickers: the others keep theirs and only move.
#[test]
fn a_card_that_changes_its_size_is_the_only_one_to_open_again() {
    if isolated(
        "app::surface_lifecycle_tests::a_card_that_changes_its_size_is_the_only_one_to_open_again",
    ) {
        return;
    }
    let mut config = clock_and_focus();
    config.enabled_widgets.push("weather".into());
    let (mut cards, mut desk, _wire) = start(config);
    assert!(cards.custom_layout());
    let open = ["arrange", "clock", "edge", "focus", "weather"];
    assert_eq!(desk.names(), open);
    let size = desk.window(&cards, Widget::Weather).unwrap().size;
    let focus = desk.window(&cards, Widget::Focus).unwrap().margin;

    desk.destroyed.clear();
    let mut larger = cards.config.clone();
    larger.widget_sizes.insert("weather".into(), [480., 320.]);
    larger.widget_positions.insert("focus".into(), [0.93, 0.25]);
    let task = cards.apply_config(larger);
    desk.run(&mut cards, task);

    assert_eq!(desk.destroyed, [cards.widget_id(Widget::Weather)]);
    assert_eq!(desk.names(), open);
    assert_ne!(desk.window(&cards, Widget::Weather).unwrap().size, size);
    // A card beside it that moved in the same change is moved all the same.
    let moved = desk.window(&cards, Widget::Focus).unwrap().margin;
    assert_ne!(moved.top, focus.top);
    let place = cards.placed_position(Widget::Focus);
    let (inset, _) = cards.shadow_px();
    assert_eq!(moved.top, place[1].round() as i32 - inset);
    assert_eq!(moved.left, place[0].round() as i32 - inset);
}

/// The first place someone saves takes the cards out of the default columns.
/// Each then needs a window of its own, but a tool had one all along.
#[test]
fn leaving_the_default_columns_keeps_the_windows_of_the_tools() {
    if isolated(
        "app::surface_lifecycle_tests::leaving_the_default_columns_keeps_the_windows_of_the_tools",
    ) {
        return;
    }
    let mut config = clock_and_focus();
    config.enabled_widgets.push("weather".into());
    config.widget_positions.clear();
    let (mut cards, mut desk, _wire) = start(config);
    assert!(!cards.custom_layout());
    let open = ["arrange", "clock", "edge", "focus", "weather"];
    assert_eq!(desk.names(), open);

    desk.destroyed.clear();
    let mut placed = cards.config.clone();
    placed.widget_positions.insert("clock".into(), [0.06, 0.12]);
    let task = cards.apply_config(placed);
    desk.run(&mut cards, task);

    assert!(cards.custom_layout());
    assert_eq!(desk.names(), open);
    let ids = [Widget::Clock, Widget::Weather].map(|widget| cards.widget_id(widget));
    assert_eq!(desk.destroyed.len(), ids.len(), "each opens again once");
    assert!(ids.iter().all(|id| desk.destroyed.contains(id)));
}

#[test]
fn fixed_columns_open_only_the_columns_that_hold_cards() {
    if isolated("app::surface_lifecycle_tests::fixed_columns_open_only_the_columns_that_hold_cards")
    {
        return;
    }
    let mut config = Config::default();
    config.enabled_widgets = vec!["clock".into(), "calendar".into()];
    config.glance.enabled = false;
    config.glance.initialized = true;
    config.focus.enabled = false;
    config.notes.enabled = false;
    config.music.enabled = false;
    config.widget_positions.clear();
    let (mut cards, mut desk, _wire) = start(config);
    assert!(!cards.custom_layout());
    // Devbox and Projects live in the right-hand column (the Weather
    // surface), which holds no card yet.
    assert_eq!(desk.names(), ["arrange", "calendar", "clock", "edge"]);
    desk.send(&mut cards, Message::ToggleWidget(Widget::Devbox));
    assert_eq!(
        desk.names(),
        ["arrange", "calendar", "clock", "edge", "weather"]
    );
    assert!(desk.window(&cards, Widget::Devbox).is_none());
    desk.send(&mut cards, Message::ToggleWidget(Widget::Devbox));
    assert_eq!(desk.names(), ["arrange", "calendar", "clock", "edge"]);
}

#[test]
fn edge_menu_window_exists_only_while_the_menu_is_out() {
    if isolated("app::surface_lifecycle_tests::edge_menu_window_exists_only_while_the_menu_is_out")
    {
        return;
    }
    let mut config = clock_and_focus();
    config.sidebar_slide = false;
    let (mut cards, mut desk, _wire) = start(config);
    let controls = cards.ids[2];
    assert!(!desk.open.contains_key(&controls));
    // Brushing the edge waits out the reveal delay without a window.
    desk.send(&mut cards, Message::Hover(true, true));
    assert!(!desk.open.contains_key(&controls));
    desk.send(&mut cards, Message::Hover(true, false));
    desk.send(&mut cards, Message::ShowControls);
    assert!(desk.open.contains_key(&controls));
    desk.send(&mut cards, Message::Animate);
    assert_eq!(cards.sidebar.margin(), 0);
    desk.send(&mut cards, Message::HideControls);
    desk.send(&mut cards, Message::Animate);
    assert!(!desk.open.contains_key(&controls), "folded away");
    desk.send(&mut cards, Message::ShowControls);
    assert!(desk.open.contains_key(&controls), "and back");
}

#[test]
fn fractional_strip_thickness_never_becomes_the_desktop_height() {
    if isolated(
        "app::surface_lifecycle_tests::fractional_strip_thickness_never_becomes_the_desktop_height",
    ) {
        return;
    }
    let (mut cards, mut desk, _wire) = start(clock_and_focus());
    let output = cards.selected_output.as_ref().unwrap().handle.clone();
    let thin = 2. / 1.5;
    let width = 2561. / 1.5;
    let height = 1358. / 1.5;
    // An output change retires the old measurements.
    desk.send(
        &mut cards,
        Message::OutputChanged(
            OutputEvent::InfoUpdate(info(Some("DP-1"), (1707, 960))),
            output,
        ),
    );
    assert!(!cards.output_known);
    desk.resize(&mut cards, 5, width, thin);
    assert!(!cards.output_known, "the width probe alone is insufficient");
    desk.resize(&mut cards, 3, thin, height);
    assert_eq!(cards.screen_size, [width, height]);
    assert_eq!(cards.layout_snapshot().screen, [width, height]);

    // A second configure, e.g. after a DPI change, can arrive in reverse.
    desk.resize(&mut cards, 3, thin, height + 24.);
    desk.resize(&mut cards, 5, width, thin);
    assert_eq!(cards.screen_size, [width, height + 24.]);
    assert!(
        cards
            .layout_snapshot()
            .widgets
            .iter()
            .any(|g| g.size[1] > 48.)
    );
    desk.resize(&mut cards, 3, thin, 1.);
    assert_eq!(cards.screen_size, [width, height + 24.]);
}

#[test]
fn arranging_covers_the_display_and_the_strip_returns_afterwards() {
    if isolated(
        "app::surface_lifecycle_tests::arranging_covers_the_display_and_the_strip_returns_afterwards",
    ) {
        return;
    }
    let (mut cards, mut desk, _wire) = start(clock_and_focus());
    desk.send(&mut cards, Message::Arrange);
    assert!(cards.layout_editor.active);
    let overlay = desk.open.get(&cards.ids[5]).unwrap();
    assert_eq!(overlay.size, Some((Some(0), Some(0))));
    assert_eq!(
        overlay.anchor,
        Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT
    );
    // Arranging keeps every shown widget's window, so leaving is instant.
    assert!(desk.window(&cards, Widget::Clock).is_some());
    assert!(desk.window(&cards, Widget::Focus).is_some());
    desk.resize(&mut cards, 5, 1920., 1040.);
    assert_eq!(cards.screen_size, [1920., 1040.]);
    let overlay = cards.ids[5];
    desk.send(
        &mut cards,
        Message::SurfaceInput(
            overlay,
            Box::new(Message::LayoutKey(
                keyboard::Key::Named(keyboard::key::Named::Escape),
                false,
            )),
        ),
    );
    assert!(!cards.layout_editor.active);
    let strip = desk.open.get(&cards.ids[5]).unwrap();
    assert_eq!(strip.size, Some((Some(0), Some(1))));
    desk.resize(&mut cards, 5, 1920., 2. / 1.5);
    assert_eq!(
        cards.screen_size,
        [1920., 1040.],
        "a fractional strip keeps the last usable height"
    );
    assert_eq!(desk.names(), ["arrange", "clock", "edge", "focus"]);
}

/// Clock and Focus on the first display (DP-1), Weather on a second (DP-2).
fn weather_on_a_second_display() -> Config {
    let mut config = clock_and_focus();
    config.enabled_widgets = vec!["clock".into(), "weather".into()];
    config.widget_display = Some("DP-1".into());
    config.widget_monitors.insert(
        "weather".into(),
        WidgetMonitor {
            display: Some("DP-2".into()),
            hide_disconnected: false,
        },
    );
    config.widget_positions.insert("weather".into(), [0.8, 0.3]);
    config.widget_sizes.insert("weather".into(), [700., 500.]);
    config
}

/// DP-2's usable area: 2560×1440 less a 32 px panel along the top, a 48 px
/// dock along the bottom, a 64 px dock on the left and a 40 px one on the
/// right, each with an exclusive zone.
const DP2_USABLE: [f32; 2] = [2560. - 64. - 40., 1440. - 32. - 48.];

/// `start`, then a 2560×1440 display joins. Every window moves to a fresh
/// one, so DP-1 is measured again; DP-2 waits for its own strips.
fn start_two() -> (Cards, Desk, Wire, WlOutput) {
    let (mut cards, mut desk, wire) = start(weather_on_a_second_display());
    let external = wire.output(2);
    desk.send(
        &mut cards,
        Message::OutputChanged(
            OutputEvent::Created(Some(info(Some("DP-2"), (2560, 1440)))),
            external.clone(),
        ),
    );
    assert_eq!(cards.extra_probes.len(), 1);
    desk.resize(&mut cards, 5, 1920., 1.);
    desk.resize(&mut cards, 3, 2., 1080.);
    assert!(cards.output_known);
    (cards, desk, wire, external)
}

/// The compositor sizes DP-2's strips inside what its panels leave free.
fn measure_dp2(cards: &mut Cards, desk: &mut Desk, usable: [f32; 2]) {
    desk.resize_probe(cards, 0, usable[0], 1.);
    desk.resize_probe(cards, 1, 1., usable[1]);
}

/// A display that isn't drawn on is only measured: two invisible strips a
/// pixel thick, one sized to its usable width and one to its usable height,
/// that never take the pointer or the keyboard.
fn assert_measured_by_strips(desk: &Desk, cards: &Cards, output: &WlOutput) {
    let probe = cards
        .extra_probes
        .iter()
        .find(|p| &p.output.handle == output)
        .expect("the display has a probe");
    let thin = Some(layout::PROBE_THICKNESS);
    let strips = probe
        .ids
        .map(|id| desk.open.get(&id).expect("its strips are open"));
    assert_eq!(strips[0].anchor, Anchor::TOP | Anchor::LEFT | Anchor::RIGHT);
    assert_eq!(
        strips[0].size,
        Some((Some(0), thin)),
        "as wide as the usable area"
    );
    assert_eq!(
        strips[1].anchor,
        Anchor::LEFT | Anchor::TOP | Anchor::BOTTOM
    );
    assert_eq!(
        strips[1].size,
        Some((thin, Some(0))),
        "as tall as the usable area"
    );
    for strip in strips {
        assert_eq!(strip.namespace, "halcyon-display-probe");
        assert!(matches!(&strip.output, IcedOutput::Output(o) if o == output));
        assert_eq!(strip.layer, Layer::Bottom);
        assert_eq!(strip.keyboard_interactivity, KeyboardInteractivity::None);
        assert_eq!(strip.input_zone, Some(Vec::new()));
        // Placed inside what panels and docks leave free, never over them.
        assert_eq!(strip.exclusive_zone, 0);
    }
    // Nothing on the display covers it: every window there is a strip or a
    // widget.
    for surface in desk.on(output) {
        assert!(
            surface.anchor != Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
            "{} covers the display",
            surface.namespace
        );
    }
}

#[test]
fn a_second_display_is_measured_by_two_strips_that_place_its_widgets() {
    if isolated(
        "app::surface_lifecycle_tests::a_second_display_is_measured_by_two_strips_that_place_its_widgets",
    ) {
        return;
    }
    let (mut cards, mut desk, _wire, external) = start_two();
    assert_measured_by_strips(&desk, &cards, &external);
    // Weather would draw nothing until its display is measured: no window.
    assert_eq!(desk.names_on(&external), ["display-probe", "display-probe"]);
    assert!(!cards.widget_available(Widget::Weather));

    desk.resize_probe(&mut cards, 0, DP2_USABLE[0], 1.);
    assert!(
        !cards.widget_available(Widget::Weather),
        "the width alone isn't the display"
    );
    assert!(desk.window(&cards, Widget::Weather).is_none());
    desk.resize_probe(&mut cards, 1, 1., DP2_USABLE[1]);
    assert!(cards.widget_available(Widget::Weather));
    assert_eq!(cards.widget_screen(Widget::Weather), DP2_USABLE);
    assert_eq!(cards.widget_screen(Widget::Clock), [1920., 1080.]);
    assert_eq!(cards.widget_size(Widget::Weather), [700., 500.]);

    // Weather opens on DP-2 at its saved fraction of the usable area, as
    // when a full-size window measured it.
    let place = crate::layout::decode([0.8, 0.3], [700., 500.], DP2_USABLE);
    assert_eq!(cards.placed_position(Widget::Weather), place);
    let weather = desk
        .window(&cards, Widget::Weather)
        .expect("Weather opens once DP-2 is measured");
    assert!(matches!(&weather.output, IcedOutput::Output(o) if *o == external));
    let (inset, _) = cards.shadow_px();
    assert_eq!(weather.margin.left, place[0].round() as i32 - inset);
    assert_eq!(weather.margin.top, place[1].round() as i32 - inset);
    assert_eq!(
        desk.names_on(&external),
        ["display-probe", "display-probe", "weather"]
    );
    assert_eq!(
        desk.names(),
        [
            "arrange",
            "clock",
            "display-probe",
            "display-probe",
            "edge",
            "focus",
            "weather"
        ]
    );
    assert_measured_by_strips(&desk, &cards, &external);

    // The left dock closes: the compositor widens the top strip, and Weather
    // moves into the room. The strips stay as they are.
    let strips = cards.extra_probes[0].ids;
    desk.destroyed.clear();
    let wider = [DP2_USABLE[0] + 64., DP2_USABLE[1]];
    desk.resize_probe(&mut cards, 0, wider[0], 1.);
    assert_eq!(cards.widget_screen(Widget::Weather), wider);
    let moved = crate::layout::decode([0.8, 0.3], [700., 500.], wider);
    assert_eq!(cards.placed_position(Widget::Weather), moved);
    assert!(strips.iter().all(|id| !desk.destroyed.contains(id)));
    assert_eq!(cards.extra_probes[0].ids, strips);
    // The bottom dock hides as well; a reconfigure of the same width changes
    // nothing.
    let taller = [wider[0], DP2_USABLE[1] + 48.];
    desk.resize_probe(&mut cards, 1, 1., taller[1]);
    assert_eq!(cards.widget_screen(Widget::Weather), taller);
    desk.destroyed.clear();
    desk.resize_probe(&mut cards, 0, taller[0], 1.);
    assert!(desk.destroyed.is_empty(), "the same size rebuilds nothing");
    // The saved place is a fraction and never changes with the panels.
    assert_eq!(cards.config.widget_positions["weather"], [0.8, 0.3]);
}

#[test]
fn arranging_a_second_display_covers_it_and_strips_measure_it_again_afterwards() {
    if isolated(
        "app::surface_lifecycle_tests::arranging_a_second_display_covers_it_and_strips_measure_it_again_afterwards",
    ) {
        return;
    }
    let (mut cards, mut desk, _wire, external) = start_two();
    measure_dp2(&mut cards, &mut desk, DP2_USABLE);
    let laptop = cards.selected_output.as_ref().unwrap().handle.clone();

    desk.send(&mut cards, Message::ArrangeDisplay("DP-2".into()));
    // DP-2 is now the display drawn on, measured by its own arrange and edge
    // strips; DP-1, which keeps Clock and Focus, is measured by a probe.
    assert_eq!(cards.selected_output.as_ref().unwrap().handle, external);
    assert!(!cards.output_known);
    desk.resize(&mut cards, 5, DP2_USABLE[0], 1.);
    desk.resize(&mut cards, 3, 2., DP2_USABLE[1]);
    assert!(cards.layout_editor.active);
    let overlay = desk.open.get(&cards.ids[5]).expect("the arrange surface");
    assert!(matches!(&overlay.output, IcedOutput::Output(o) if *o == external));
    assert_eq!(
        overlay.anchor,
        Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT
    );
    assert_eq!(overlay.size, Some((Some(0), Some(0))), "covers DP-2");
    assert_eq!(
        overlay.keyboard_interactivity,
        KeyboardInteractivity::Exclusive
    );
    assert!(
        desk.on(&external)
            .iter()
            .all(|s| s.namespace != "halcyon-display-probe"),
        "DP-2 has no probe while it is arranged"
    );
    desk.resize(&mut cards, 5, DP2_USABLE[0], DP2_USABLE[1]);
    assert_eq!(cards.screen_size, DP2_USABLE);
    assert_measured_by_strips(&desk, &cards, &laptop);
    // Clock and Focus wait for DP-1's measurement, then open there.
    assert_eq!(desk.names_on(&laptop), ["display-probe", "display-probe"]);
    desk.resize_probe(&mut cards, 0, 1920., 1.);
    desk.resize_probe(&mut cards, 1, 1., 1080.);
    assert_eq!(cards.widget_screen(Widget::Clock), [1920., 1080.]);
    assert_eq!(
        desk.names_on(&laptop),
        ["clock", "display-probe", "display-probe", "focus"]
    );
    assert_measured_by_strips(&desk, &cards, &laptop);

    desk.send(&mut cards, Message::LayoutFinish(false));
    assert_eq!(cards.selected_output.as_ref().unwrap().handle, laptop);
    desk.resize(&mut cards, 5, 1920., 1.);
    desk.resize(&mut cards, 3, 2., 1080.);
    assert!(!cards.layout_editor.active);
    assert_measured_by_strips(&desk, &cards, &external);
    measure_dp2(&mut cards, &mut desk, DP2_USABLE);
    assert_eq!(cards.widget_screen(Widget::Weather), DP2_USABLE);
    assert_eq!(
        desk.names_on(&external),
        ["display-probe", "display-probe", "weather"]
    );
    assert_eq!(
        desk.names_on(&laptop),
        ["arrange", "clock", "edge", "focus"]
    );
    let strip = desk.open.get(&cards.ids[5]).unwrap();
    assert_eq!(strip.size, Some((Some(0), Some(layout::PROBE_THICKNESS))));
}

#[test]
fn unplugging_a_second_display_closes_its_strips_and_plugging_it_back_opens_new_ones() {
    if isolated(
        "app::surface_lifecycle_tests::unplugging_a_second_display_closes_its_strips_and_plugging_it_back_opens_new_ones",
    ) {
        return;
    }
    let (mut cards, mut desk, wire, external) = start_two();
    measure_dp2(&mut cards, &mut desk, DP2_USABLE);
    let place = cards.placed_position(Widget::Weather);
    let strips = cards.extra_probes[0].ids;

    desk.send(
        &mut cards,
        Message::OutputChanged(OutputEvent::Removed, external.clone()),
    );
    assert!(cards.extra_probes.is_empty());
    for id in strips {
        assert!(desk.destroyed.contains(&id) && !desk.open.contains_key(&id));
    }
    assert!(desk.on(&external).is_empty());
    desk.resize(&mut cards, 5, 1920., 1.);
    desk.resize(&mut cards, 3, 2., 1080.);
    // Weather waits on DP-1 while DP-2 is away.
    assert_eq!(
        desk.names(),
        ["arrange", "clock", "edge", "focus", "weather"]
    );
    assert_eq!(cards.widget_screen(Widget::Weather), [1920., 1080.]);

    let replacement = wire.output(3);
    desk.send(
        &mut cards,
        Message::OutputChanged(
            OutputEvent::Created(Some(info(Some("DP-2"), (2560, 1440)))),
            replacement.clone(),
        ),
    );
    desk.resize(&mut cards, 5, 1920., 1.);
    desk.resize(&mut cards, 3, 2., 1080.);
    assert_eq!(cards.extra_probes.len(), 1);
    let fresh = cards.extra_probes[0].ids;
    assert!(fresh.iter().all(|id| !strips.contains(id)), "new strips");
    assert_measured_by_strips(&desk, &cards, &replacement);
    assert_eq!(
        desk.names_on(&replacement),
        ["display-probe", "display-probe"]
    );
    measure_dp2(&mut cards, &mut desk, DP2_USABLE);
    assert_eq!(
        desk.names_on(&replacement),
        ["display-probe", "display-probe", "weather"]
    );
    assert_eq!(cards.widget_screen(Widget::Weather), DP2_USABLE);
    assert_eq!(
        cards.placed_position(Widget::Weather),
        place,
        "back in its place"
    );
    assert_eq!(
        desk.names()
            .iter()
            .filter(|n| *n == "display-probe")
            .count(),
        2,
        "the old strips are gone"
    );
}

/// The edge menu set to Off: no strip and no hover area at the edge, only an
/// invisible probe that still measures the display, and the menu still opens
/// from `halcyon --toggle drawer`. Turning it back on brings the strip live.
#[test]
fn edge_menu_off_leaves_nothing_at_the_edge_and_the_toggle_still_opens_it() {
    if isolated(
        "app::surface_lifecycle_tests::edge_menu_off_leaves_nothing_at_the_edge_and_the_toggle_still_opens_it",
    ) {
        return;
    }
    let mut config = clock_and_focus();
    config.sidebar_slide = false;
    config.edge_menu.enabled = false;
    let (mut cards, mut desk, _wire) = start(config);
    assert_eq!(desk.names(), ["arrange", "clock", "focus", "height-probe"]);
    let probe = &desk.open[&cards.ids[3]];
    assert_eq!(probe.input_zone, Some(vec![]), "takes no pointer input");
    assert_eq!(probe.layer, Layer::Bottom);
    assert!(!cards.is_edge_strip(cards.ids[3]));
    assert_eq!(cards.screen_size, [1920., 1080.], "and still measures");
    // `halcyon --toggle drawer` opens it all the same.
    desk.send(&mut cards, Message::DrawerToggle);
    assert!(cards.sidebar.visible);
    assert!(desk.open.contains_key(&cards.ids[2]));
    desk.send(&mut cards, Message::DrawerToggle);
    desk.send(&mut cards, Message::Animate);
    assert!(!desk.open.contains_key(&cards.ids[2]));
    // Back on, live: the strip replaces the probe on the right.
    let mut config = cards.config.clone();
    config.edge_menu.enabled = true;
    let task = cards.apply_config(config);
    desk.run(&mut cards, task);
    assert_eq!(desk.names(), ["arrange", "clock", "edge", "focus"]);
    let strip = &desk.open[&cards.ids[3]];
    assert_eq!(strip.anchor, Anchor::RIGHT | Anchor::TOP | Anchor::BOTTOM);
    assert_eq!(strip.input_zone, None);
    assert!(cards.is_edge_strip(cards.ids[3]));
}

/// Side, position and length move the strip and the menu, live.
#[test]
fn edge_menu_side_position_and_length_place_the_strip_and_the_menu() {
    if isolated(
        "app::surface_lifecycle_tests::edge_menu_side_position_and_length_place_the_strip_and_the_menu",
    ) {
        return;
    }
    let mut config = clock_and_focus();
    config.sidebar_slide = false;
    let (mut cards, mut desk, _wire) = start(config);
    let set = |cards: &mut Cards, desk: &mut Desk, change: &dyn Fn(&mut Config)| {
        let mut config = cards.config.clone();
        change(&mut config);
        let task = cards.apply_config(config);
        desk.run(cards, task);
    };
    // The left edge: the full strip and the menu both move there.
    set(&mut cards, &mut desk, &|c| c.edge_menu.side = Side::Left);
    let strip = &desk.open[&cards.ids[3]];
    assert_eq!(strip.namespace, "halcyon-edge");
    assert_eq!(strip.anchor, Anchor::LEFT | Anchor::TOP | Anchor::BOTTOM);
    desk.send(&mut cards, Message::ShowControls);
    desk.send(&mut cards, Message::Animate);
    let menu = &desk.open[&cards.ids[2]];
    assert_eq!(menu.anchor, Anchor::LEFT, "centred on the left edge");
    assert_eq!((menu.margin.left, menu.margin.right), (0, 0));
    // An open menu follows a change at once.
    set(&mut cards, &mut desk, &|c| c.edge_menu.side = Side::Right);
    assert_eq!(desk.open[&cards.ids[2]].anchor, Anchor::RIGHT);
    desk.send(&mut cards, Message::HideControls);
    desk.send(&mut cards, Message::Animate);
    // Part of the edge, at the top: a strip of its own, held off the bottom.
    set(&mut cards, &mut desk, &|c| {
        c.edge_menu.length = 40;
        c.edge_menu.position = 0;
    });
    assert_eq!(
        desk.names(),
        ["arrange", "clock", "edge", "focus", "height-probe"]
    );
    let part = cards.edge.part.expect("a strip over part of the edge");
    let strip = &desk.open[&part.id];
    assert_eq!(strip.namespace, "halcyon-edge");
    assert_eq!(strip.anchor, Anchor::RIGHT | Anchor::TOP | Anchor::BOTTOM);
    assert_eq!((strip.margin.top, strip.margin.bottom), (0, 648));
    assert!(cards.is_edge_strip(part.id));
    assert_eq!(desk.open[&cards.ids[3]].input_zone, Some(vec![]));
    // The menu opens beside it, hanging from the top.
    desk.send(&mut cards, Message::ShowControls);
    desk.send(&mut cards, Message::Animate);
    let menu = &desk.open[&cards.ids[2]];
    assert_eq!(menu.anchor, Anchor::RIGHT | Anchor::TOP);
    assert_eq!(menu.margin.top, 0);
    desk.send(&mut cards, Message::HideControls);
    desk.send(&mut cards, Message::Animate);
    // At the bottom: the same strip moves without being replaced.
    set(&mut cards, &mut desk, &|c| c.edge_menu.position = 100);
    assert_eq!(cards.edge.part.map(|p| p.id), Some(part.id));
    let strip = &desk.open[&part.id];
    assert_eq!((strip.margin.top, strip.margin.bottom), (648, 0));
    desk.send(&mut cards, Message::ShowControls);
    desk.send(&mut cards, Message::Animate);
    let menu = &desk.open[&cards.ids[2]];
    assert_eq!(menu.anchor, Anchor::RIGHT | Anchor::TOP);
    assert_eq!(
        menu.margin.top,
        1080 - drawer::SIDEBAR_HEIGHT as i32,
        "kept on screen"
    );
    desk.send(&mut cards, Message::HideControls);
    desk.send(&mut cards, Message::Animate);
    // Full length again: the partial strip goes and the full one is back.
    set(&mut cards, &mut desk, &|c| c.edge_menu.length = 100);
    assert!(cards.edge.part.is_none());
    assert!(!desk.open.contains_key(&part.id));
    assert_eq!(desk.names(), ["arrange", "clock", "edge", "focus"]);
}

/// A visible handle makes the strip as thick as the setting, a change of
/// thickness replaces it live (the partial strip too), and with the menu
/// off there is still no strip at all.
#[test]
fn edge_handle_sets_the_strip_thickness_and_off_still_leaves_no_strip() {
    if isolated(
        "app::surface_lifecycle_tests::edge_handle_sets_the_strip_thickness_and_off_still_leaves_no_strip",
    ) {
        return;
    }
    let mut config = clock_and_focus();
    config.sidebar_slide = false;
    let (mut cards, mut desk, _wire) = start(config);
    let set = |cards: &mut Cards, desk: &mut Desk, change: &dyn Fn(&mut Config)| {
        let mut config = cards.config.clone();
        change(&mut config);
        let task = cards.apply_config(config);
        desk.run(cards, task);
    };
    // Hidden, as before: two pixels at the edge.
    assert_eq!(desk.open[&cards.ids[3]].size, Some((Some(2), Some(0))));
    set(&mut cards, &mut desk, &|c| {
        c.edge_menu.handle = true;
        c.edge_menu.handle_size = 8;
    });
    let strip = &desk.open[&cards.ids[3]];
    assert_eq!(strip.namespace, "halcyon-edge");
    assert_eq!(
        strip.size,
        Some((Some(8), Some(0))),
        "as thick as the handle"
    );
    assert_eq!(strip.input_zone, None, "and takes the pointer");
    assert!(cards.is_edge_strip(cards.ids[3]));
    set(&mut cards, &mut desk, &|c| c.edge_menu.handle_size = 4);
    assert_eq!(desk.open[&cards.ids[3]].size, Some((Some(4), Some(0))));
    assert_eq!(desk.names(), ["arrange", "clock", "edge", "focus"]);
    // Part of the edge: the strip of its own is as thick.
    set(&mut cards, &mut desk, &|c| c.edge_menu.length = 40);
    let part = cards.edge.part.expect("a strip over part of the edge");
    assert_eq!(desk.open[&part.id].size, Some((Some(4), Some(0))));
    set(&mut cards, &mut desk, &|c| c.edge_menu.handle_size = 10);
    let part = cards.edge.part.expect("still a strip");
    assert_eq!(desk.open[&part.id].size, Some((Some(10), Some(0))));
    // Hidden again: back to two pixels.
    set(&mut cards, &mut desk, &|c| {
        c.edge_menu.handle = false;
        c.edge_menu.length = 100;
    });
    assert_eq!(desk.open[&cards.ids[3]].size, Some((Some(2), Some(0))));
    // Off: nothing at the edge, handle or not.
    set(&mut cards, &mut desk, &|c| {
        c.edge_menu.handle = true;
        c.edge_menu.enabled = false;
    });
    assert_eq!(desk.names(), ["arrange", "clock", "focus", "height-probe"]);
    assert!(cards.edge.part.is_none());
    assert!(!cards.is_edge_strip(cards.ids[3]));
}

/// Which displays show the menu: the main one by default, every display,
/// or the chosen ones. A strip on another display opens the menu there.
#[test]
fn edge_menu_displays_choose_which_outputs_get_a_strip() {
    use crate::config::edge_menu::Displays;
    if isolated("app::surface_lifecycle_tests::edge_menu_displays_choose_which_outputs_get_a_strip")
    {
        return;
    }
    let (mut cards, mut desk, _wire, external) = start_two();
    measure_dp2(&mut cards, &mut desk, DP2_USABLE);
    let set = |cards: &mut Cards, desk: &mut Desk, change: &dyn Fn(&mut Config)| {
        let mut config = cards.config.clone();
        change(&mut config);
        let task = cards.apply_config(config);
        desk.run(cards, task);
    };
    let edges_on = |desk: &Desk, output: &WlOutput| {
        desk.names_on(output)
            .iter()
            .filter(|name| *name == "edge")
            .count()
    };
    // The main display only, as before.
    assert_eq!(cards.config.edge_menu.displays, Displays::Main);
    assert_eq!(edges_on(&desk, &external), 0);
    assert!(cards.is_edge_strip(cards.ids[3]));
    // Every display: DP-2 gets a strip of its own.
    set(&mut cards, &mut desk, &|c| {
        c.edge_menu.displays = Displays::All;
        c.edge_menu.handle = true;
        c.edge_menu.handle_size = 6;
    });
    assert_eq!(edges_on(&desk, &external), 1);
    let other = cards.edge.others[0].clone();
    assert_eq!(desk.open[&other.id].size, Some((Some(6), Some(0))));
    assert!(
        cards.is_edge_strip(cards.ids[3]),
        "and the main one keeps its"
    );
    // The pointer on DP-2's strip opens the menu there.
    desk.send(&mut cards, Message::EdgeHover(other.id, true));
    desk.send(&mut cards, Message::ShowControls);
    desk.send(&mut cards, Message::Animate);
    let menu = &desk.open[&cards.ids[2]];
    assert!(
        matches!(&menu.output, IcedOutput::Output(o) if *o == external),
        "the menu opens on DP-2"
    );
    desk.send(&mut cards, Message::HideControls);
    desk.send(&mut cards, Message::Animate);
    // Chosen: only DP-2. The main display keeps only its probe.
    let key = cards
        .displays
        .outputs()
        .iter()
        .find(|o| o.handle == external)
        .and_then(|o| cards.displays.key(o))
        .expect("DP-2 has a key");
    set(&mut cards, &mut desk, &|c| {
        c.edge_menu.displays = Displays::Chosen;
        c.edge_menu.outputs = vec![key.clone()];
    });
    assert_eq!(edges_on(&desk, &external), 1);
    assert!(!cards.is_edge_strip(cards.ids[3]));
    assert_eq!(desk.open[&cards.ids[3]].namespace, "halcyon-height-probe");
    // Main again: DP-2's strip goes.
    set(&mut cards, &mut desk, &|c| {
        c.edge_menu.displays = Displays::Main
    });
    assert_eq!(edges_on(&desk, &external), 0);
    assert!(cards.edge.others.is_empty());
    assert!(cards.is_edge_strip(cards.ids[3]));
}

#[test]
fn an_open_edge_menu_tracks_its_display_through_resize_and_disconnect() {
    if isolated(
        "app::surface_lifecycle_tests::an_open_edge_menu_tracks_its_display_through_resize_and_disconnect",
    ) {
        return;
    }
    let mut config = Config::default();
    config.edge_menu.displays = crate::config::edge_menu::Displays::All;
    let (mut cards, mut desk, wire) = start(config);
    let external = wire.output(2);
    desk.send(
        &mut cards,
        Message::OutputChanged(
            OutputEvent::Created(Some(info(Some("DP-2"), (1920, 1080)))),
            external.clone(),
        ),
    );
    let strip = cards.edge.others[0].id;
    desk.send(&mut cards, Message::EdgeHover(strip, true));
    desk.send(&mut cards, Message::ShowControls);
    assert!(cards.controls_open);
    desk.send(
        &mut cards,
        Message::OutputChanged(
            OutputEvent::InfoUpdate(info(Some("DP-2"), (800, 400))),
            external.clone(),
        ),
    );
    assert_eq!(cards.edge.others[0].id, strip);
    assert_eq!(cards.edge_screen_height(), 400.);
    assert!(cards.controls_height() <= 400);
    desk.send(
        &mut cards,
        Message::OutputChanged(OutputEvent::Removed, external),
    );
    assert!(!cards.controls_open);
    assert!(!cards.sidebar.edge_hovered);
    assert!(cards.edge.menu_output.is_none());
    desk.send(&mut cards, Message::DrawerToggle);
    assert!(cards.controls_open);
    let primary = &cards.selected_output.as_ref().unwrap().handle;
    assert!(matches!(&desk.open[&cards.ids[2]].output, IcedOutput::Output(o) if o == primary));
}

fn side_stacks_config() -> Config {
    let mut config = clock_and_focus();
    config.focus.enabled = false;
    config.enabled_widgets.clear();
    for (widget, at, size) in [
        (Widget::Clock, [0.05, 0.05], [490., 200.]),
        (Widget::Calendar, [0.05, 0.74], [372., 305.]),
        (Widget::Weather, [0.95, 0.06], [377., 195.]),
        (Widget::Devbox, [0.95, 0.8], [377., 301.]),
    ] {
        config.enabled_widgets.push(widget.key().to_string());
        config.widget_positions.insert(widget.key().into(), at);
        config.widget_sizes.insert(widget.key().into(), size);
    }
    config.placement.snap = false;
    config
}

#[test]
fn side_stacks_restore_after_scaling_and_arrange_does_not_save_the_fit() {
    if isolated(
        "app::surface_lifecycle_tests::side_stacks_restore_after_scaling_and_arrange_does_not_save_the_fit",
    ) {
        return;
    }
    let config = side_stacks_config();
    let widgets = [
        Widget::Clock,
        Widget::Calendar,
        Widget::Weather,
        Widget::Devbox,
    ];
    let (mut cards, mut desk, _wire) = start(config);
    let saved = std::fs::read(Config::path().unwrap()).unwrap();
    let original = widgets.map(|w| (cards.placed_position(w), cards.widget_size(w)));
    for [width, height] in [[1097.1428, 617.1429], [960., 540.]] {
        desk.resize(&mut cards, 5, width, 1.3333334);
        desk.resize(&mut cards, 3, 1., height);
        assert_eq!(cards.fitted_cards.len(), 4);
        for widget in widgets {
            let point = cards.placed_position(widget);
            let size = cards.widget_size(widget);
            assert!(point[0] >= 24. && point[1] >= 48., "{widget:?} {point:?}");
            assert!(point[0] + size[0] <= width - 24.);
            assert!(point[1] + size[1] <= height - 48.);
            assert!(desk.window(&cards, widget).is_some());
        }
    }
    desk.send(&mut cards, Message::Arrange);
    assert!(cards.layout_editor.active);
    desk.send(&mut cards, Message::LayoutFinish(true));
    assert!(!cards.layout_editor.active);
    assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), saved);
    desk.resize(&mut cards, 3, 1., 1080.);
    desk.resize(&mut cards, 5, 1920., 1.);
    assert!(cards.fitted_cards.is_empty());
    assert_eq!(
        widgets.map(|w| (cards.placed_position(w), cards.widget_size(w))),
        original
    );
}

#[test]
fn side_stacks_drag_saves_only_the_moved_card() {
    use cosmic::iced::{Point, mouse};
    if isolated("app::surface_lifecycle_tests::side_stacks_drag_saves_only_the_moved_card") {
        return;
    }
    let (mut cards, mut desk, _wire) = start(side_stacks_config());
    let before = Config::load();
    desk.resize(&mut cards, 5, 960., 1.);
    desk.resize(&mut cards, 3, 1., 540.);
    let at = cards.placed_position(Widget::Calendar);
    let size = cards.widget_size(Widget::Calendar);
    assert!(size[1] < before.widget_sizes["calendar"][1]);
    desk.send(&mut cards, Message::Arrange);
    let id = cards.ids[5];
    let pointer = |x| {
        Message::Pointer(
            id,
            mouse::Event::CursorMoved {
                position: Point::new(at[0] + x, at[1] + 30.),
            },
        )
    };
    desk.send(&mut cards, pointer(40.));
    desk.send(&mut cards, Message::LayoutPress(Widget::Calendar));
    desk.send(&mut cards, pointer(90.));
    desk.send(
        &mut cards,
        Message::Pointer(id, mouse::Event::ButtonReleased(mouse::Button::Left)),
    );
    desk.send(&mut cards, Message::LayoutFinish(true));
    let after = Config::load();
    assert_eq!(before.widget_sizes, after.widget_sizes);
    let mut positions = before.widget_positions;
    assert_ne!(positions["calendar"], after.widget_positions["calendar"]);
    positions.insert("calendar".into(), after.widget_positions["calendar"]);
    assert_eq!(positions, after.widget_positions);
    assert!((cards.placed_position(Widget::Calendar)[0] - at[0] - 50.).abs() <= 1.);
}

#[test]
fn side_stacks_undo_restores_saved_axes_and_automatic_sizes_on_disk() {
    if isolated(
        "app::surface_lifecycle_tests::side_stacks_undo_restores_saved_axes_and_automatic_sizes_on_disk",
    ) {
        return;
    }
    let mut config = side_stacks_config();
    config.widget_sizes.remove("clock");
    let (mut cards, mut desk, _wire) = start(config);
    let before = Config::load();
    desk.resize(&mut cards, 5, 960., 1.);
    desk.resize(&mut cards, 3, 1., 540.);
    let fitted = cards.widget_size(Widget::Calendar);
    assert!(fitted[1] < before.widget_sizes["calendar"][1]);
    desk.send(&mut cards, Message::Arrange);
    desk.send(&mut cards, Message::LayoutSelect(Widget::Calendar));
    desk.send(&mut cards, Message::LayoutResize([1, 0]));
    let wider = Config::load();
    assert!(wider.widget_sizes["calendar"][0] > before.widget_sizes["calendar"][0]);
    assert_eq!(
        wider.widget_sizes["calendar"][1],
        before.widget_sizes["calendar"][1]
    );
    desk.send(&mut cards, Message::LayoutResize([0, -1]));
    assert!(Config::load().widget_sizes["calendar"][1] < fitted[1]);
    desk.send(&mut cards, Message::LayoutUndo);
    assert_eq!(Config::load().widget_sizes, wider.widget_sizes);
    desk.send(&mut cards, Message::LayoutUndo);
    assert_eq!(Config::load().widget_sizes, before.widget_sizes);
    assert_eq!(Config::load().widget_positions, before.widget_positions);
    desk.send(&mut cards, Message::LayoutSelect(Widget::Clock));
    desk.send(&mut cards, Message::LayoutResize([-1, 0]));
    assert!(Config::load().widget_sizes.contains_key("clock"));
    desk.send(&mut cards, Message::LayoutUndo);
    desk.send(&mut cards, Message::LayoutFinish(true));
    let restored = Config::load();
    assert_eq!(restored.widget_sizes, before.widget_sizes);
    assert_eq!(restored.widget_positions, before.widget_positions);
    assert_eq!(cards.widget_size(Widget::Calendar), fitted);
}

#[test]
fn sharing_retires_widgets_and_private_windows_without_rewriting_the_desktop() {
    if isolated(
        "app::surface_lifecycle_tests::sharing_retires_widgets_and_private_windows_without_rewriting_the_desktop",
    ) {
        return;
    }
    use crate::activity_island::floating::List;
    use crate::native_test::Native;
    use crate::screen_sharing::{self, Action};
    let config = clock_and_focus();
    let (mut cards, mut desk, _wire) = start(config);
    let before = desk.names();
    let config = Config::path().unwrap();
    let saved = std::fs::read(&config).unwrap();
    assert!(!cards.sharing.enabled);
    let store = config.with_file_name("shelf.json");
    std::fs::write(
        &store,
        r#"{"items":[{"url":"https://example.org/private-record"}]}"#,
    )
    .unwrap();
    let task = cards.open_floating_shelf("DP-1", List::new(store));
    desk.run(&mut cards, task);
    let shelf = cards.floating_shelf.as_ref().unwrap().id;
    let mut ui = Native::new(cosmic::iced::Size::new(536., 64.));
    desk.send(&mut cards, Message::Sharing(Action::Set(true)));
    assert!(screen_sharing::active());
    assert!(cards.floating_shelf.is_none());
    assert!(
        ui.try_bounds(cards.view_window(shelf), "float-shelf-item-0")
            .is_none()
    );
    assert!(desk.window(&cards, Widget::Clock).is_none());
    assert!(desk.window(&cards, Widget::Focus).is_none());
    assert!(
        desk.open
            .values()
            .all(|s| s.namespace == "halcyon-screen-sharing"
                || s.input_zone.as_ref().is_some_and(Vec::is_empty))
    );
    let bar = cards.sharing_bar.unwrap().0;
    desk.send(
        &mut cards,
        Message::SurfaceResized(bar, cosmic::iced::Size::new(536., 64.)),
    );
    assert!(desk.open.contains_key(&bar));
    for id in ["sharing-timer", "sharing-media", "sharing-end"] {
        let b = ui.bounds(cards.view_window(bar), id);
        assert!(
            b.width > 15. && b.x + b.width <= 536. && b.y + b.height <= 64.,
            "{id}: {b:?}"
        );
    }
    ui.capture(
        cards.view_window(bar),
        &cosmic::Theme::dark(),
        "sharing-controls",
    );
    let snapshot = cards.activity_snapshot();
    assert_eq!(snapshot.quiet, Some(true));
    assert!(snapshot.calendar.is_none() && snapshot.messages.is_none() && snapshot.music.is_none());
    assert!(snapshot.preferences.app_rules.is_empty());
    for action in [
        Message::DrawerToggle,
        Message::Peek(None),
        Message::ToggleWidget(Widget::Clock),
        Message::ReadingDetails(Widget::Calendar),
        Message::Arrange,
    ] {
        desk.send(&mut cards, action);
    }
    assert!(cards.peek.is_none() && cards.reading_window.is_none() && !cards.controls_open);
    assert!(!cards.layout_editor.active);
    desk.send(
        &mut cards,
        Message::SharingControl(sharing::Control::Timer(None)),
    );
    let timer = cards.activity.timer;
    assert!(timer.unwrap().running());
    desk.send(
        &mut cards,
        Message::SharingControl(sharing::Control::Timer(timer)),
    );
    assert!(cards.activity.timer.unwrap().paused());
    // A stale press cannot undo the pause.
    desk.send(
        &mut cards,
        Message::SharingControl(sharing::Control::Timer(timer)),
    );
    assert!(cards.activity.timer.unwrap().paused());
    assert!(!screen_sharing::set(false).unwrap());
    desk.send(&mut cards, Message::Sharing(Action::Refresh));
    assert!(cards.sharing_bar.is_none());
    assert_eq!(desk.names(), before);
    assert!(cards.activity.timer.unwrap().paused());
    assert_eq!(std::fs::read(config).unwrap(), saved);
}

#[test]
fn sharing_keeps_arrange_draft_releases_keyboard_and_handles_restart() {
    if isolated(
        "app::surface_lifecycle_tests::sharing_keeps_arrange_draft_releases_keyboard_and_handles_restart",
    ) {
        return;
    }
    use crate::screen_sharing::{self, Action};
    assert!(screen_sharing::set(true).unwrap());
    let (mut cards, mut desk, _wire) = start(clock_and_focus());
    assert!(cards.sharing.enabled && cards.sharing_bar.is_some());
    let bar = cards.sharing_bar.unwrap().0;
    desk.send(
        &mut cards,
        Message::SurfaceResized(bar, cosmic::iced::Size::new(536., 64.)),
    );
    assert!(desk.open.contains_key(&bar));
    assert!(desk.window(&cards, Widget::Focus).is_none());
    desk.send(&mut cards, Message::Sharing(Action::Set(false)));
    assert!(desk.window(&cards, Widget::Focus).is_some());
    desk.send(&mut cards, Message::Arrange);
    assert!(cards.layout_editor.active);
    let original = cards.placed_position(Widget::Focus);
    desk.send(&mut cards, Message::Sharing(Action::Set(true)));
    assert!(cards.layout_editor.active);
    assert!(
        desk.open
            .values()
            .all(|s| matches!(s.keyboard_interactivity, KeyboardInteractivity::None))
    );
    desk.send(&mut cards, Message::LayoutFinish(false));
    assert!(cards.layout_editor.active);
    desk.send(&mut cards, Message::Sharing(Action::Set(false)));
    assert_eq!(cards.placed_position(Widget::Focus), original);
    assert!(matches!(
        desk.open[&cards.ids[5]].keyboard_interactivity,
        KeyboardInteractivity::Exclusive
    ));
}

#[test]
fn sharing_suspends_shelf_edits_and_clipboard_collection_without_losing_either() {
    if isolated(
        "app::surface_lifecycle_tests::sharing_suspends_shelf_edits_and_clipboard_collection_without_losing_either",
    ) {
        return;
    }
    use crate::activity_island::floating::{Action as ShelfAction, List, tools::Edit};
    use crate::native_test::Native;
    use crate::screen_sharing::Action;
    use crate::widgets::{clipboard, runtime::Event as Personal};
    use cosmic::iced::{Event, Point, Size, mouse};

    let mut config = clock_and_focus();
    config.clipboard.enabled = true;
    config.clipboard.capture = true;
    config.scratchpad.enabled = true;
    config.scratchpad.show_preview = true;
    let (mut cards, mut desk, _wire) = start(config);
    let session = cards.tools.personal.session(Widget::Clipboard).unwrap();
    let clip = |ticket, value: &'static str| {
        Message::Personal((
            session,
            Personal::Clipboard(
                ticket,
                clipboard::Event::Item(clipboard::Clip::Text(value.into())),
            ),
        ))
    };
    desk.send(
        &mut cards,
        Message::Personal((session, Personal::Private(false))),
    );
    let ticket = cards.tools.personal.clips.generation;
    desk.send(&mut cards, clip(ticket, "Already saved"));
    let listening = |cards: &Cards| cards.tools.personal.clips.listening(cards.sharing.enabled);
    assert!(listening(&cards));
    assert_eq!(cards.tools.personal.clips.items.len(), 1);
    cards.tools.personal.pad.draft = Some("Private draft".into());
    cards.interacting_tool = Some(Widget::Scratchpad);

    let store = Config::path().unwrap().with_file_name("shelf.json");
    let item = serde_json::json!({"items":[{"path":Config::path().unwrap()}]});
    std::fs::write(&store, serde_json::to_vec(&item).unwrap()).unwrap();
    let task = cards.open_floating_shelf("DP-1", List::new(store));
    desk.run(&mut cards, task);
    let old = cards.floating_shelf.as_ref().unwrap().id;
    let press = |cards: &Cards, id, button: &str| {
        let [w, h] = cards.floating_shelf.as_ref().unwrap().list.size();
        let mut ui = Native::new(Size::new(w as f32, h as f32));
        let at: Point = ui.bounds(cards.view_window(id), button).center();
        [
            mouse::Event::CursorMoved { position: at },
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ]
        .into_iter()
        .flat_map(|event| ui.event(cards.view_window(id), Event::Mouse(event), at).0)
        .collect::<Vec<_>>()
    };
    for event in press(&cards, old, "float-shelf-tools-0") {
        desk.send(&mut cards, event);
    }
    assert!(cards.floating_shelf.as_ref().unwrap().list.editing());
    desk.send(
        &mut cards,
        Message::FloatingShelf(old, ShelfAction::Tools(Edit::Name("A new name".into()))),
    );
    desk.send(&mut cards, Message::Sharing(Action::Set(true)));
    assert!(!desk.open.contains_key(&old));
    assert!(!listening(&cards));
    assert!(cards.interacting_tool.is_none());
    let newer = cards.tools.personal.clips.generation;
    assert_ne!(ticket, newer);
    desk.send(&mut cards, clip(ticket, "Late"));
    desk.send(&mut cards, clip(newer, "During sharing"));
    desk.send(&mut cards, Message::SurfaceClosed(old));
    desk.send(&mut cards, Message::FloatingShelf(old, ShelfAction::Close));
    desk.send(&mut cards, Message::Sharing(Action::Set(false)));
    desk.send(&mut cards, clip(ticket, "Late after resume"));
    assert!(listening(&cards));
    assert_eq!(cards.tools.personal.clips.items.len(), 1);
    assert_eq!(
        cards.tools.personal.pad.draft.as_deref(),
        Some("Private draft")
    );
    let new = cards.floating_shelf.as_ref().unwrap().id;
    assert_ne!(old, new);
    assert!(desk.open.contains_key(&new));
    // Rename is active only with a nonempty name different from the old one.
    // Inspect the message without executing it.
    assert!(
        press(&cards, new, "file-rename")
            .into_iter()
            .any(|event| matches!(
                event,
                Message::FloatingShelf(_, ShelfAction::Tools(Edit::Rename))
            ))
    );
}

#[test]
fn sharing_controls_fit_narrow_outputs_and_discard_stale_player_results() {
    if isolated(
        "app::surface_lifecycle_tests::sharing_controls_fit_narrow_outputs_and_discard_stale_player_results",
    ) {
        return;
    }
    use crate::activity_island::timer::{MAX_MS, Timer};
    use crate::native_test::Native;
    use crate::screen_sharing::Action;
    use sharing::Playback;
    let (mut cards, mut desk, _wire) = start(clock_and_focus());
    desk.send(&mut cards, Message::Sharing(Action::Set(true)));
    let bar = cards.sharing_bar.unwrap().0;
    cards.config.clock.format_24h = Some(false);
    cards.activity.timer = Some(Timer::start(MAX_MS, Local::now().timestamp_millis()));
    desk.send(
        &mut cards,
        Message::SharingPlayback(bar, Playback::Unavailable),
    );
    assert_eq!(cards.sharing_playback, Playback::Unavailable);
    for width in [240., 320., 372., 428., 490., 500., 536.] {
        cards.screen_size[0] = width;
        let mut ui = Native::with_text_size(cosmic::iced::Size::new(width, 64.), "tiny-skia", 21.);
        let view = || cards.view_window(bar);
        let mut right = 0.;
        for (id, threshold) in [
            ("sharing-timer", 372.),
            ("sharing-media", 428.),
            ("sharing-end", 0.),
        ] {
            let b = ui.try_bounds(view(), id);
            assert_eq!(b.is_some(), width >= threshold, "{id} at {width}");
            let Some(b) = b else { continue };
            let min = if id == "sharing-end" { 78. } else { 28. };
            assert!(
                b.width >= min
                    && b.x >= right
                    && b.x + b.width <= width
                    && b.y >= 0.
                    && b.y + b.height <= 64.,
                "{id} at {width}: {b:?}"
            );
            right = b.x + b.width;
        }
        ui.capture(
            view(),
            &cosmic::Theme::dark(),
            &format!("sharing-error-{width}"),
        );
    }
    desk.send(&mut cards, Message::Sharing(Action::Set(false)));
    desk.send(&mut cards, Message::Sharing(Action::Set(true)));
    assert_ne!(cards.sharing_bar.unwrap().0, bar);
    desk.send(
        &mut cards,
        Message::SharingPlayback(bar, Playback::Updated(true)),
    );
    assert_eq!(cards.sharing_playback, Playback::Idle);
    desk.send(&mut cards, Message::Sharing(Action::Set(false)));
}
