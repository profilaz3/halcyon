use super::*;
use crate::displays::{
    OutputEvent,
    test_support::{Wire, info, isolated},
};
use cosmic::Application;

#[test]
fn monitor_pinning_settings_save_undo_and_failure() {
    if isolated("settings::display_tests::monitor_pinning_settings_save_undo_and_failure") {
        return;
    }
    let wire = Wire::new();
    let a = wire.output(1);
    let b = wire.output(2);
    let (mut app, _) = Settings::init(Core::default(), Page::WidgetLayout);
    let _ = app.update(Message::DisplayOutput(
        OutputEvent::Created(Some(info(Some("DP-1"), (1920, 1080)))),
        a,
    ));
    let _ = app.update(Message::DisplayOutput(
        OutputEvent::Created(Some(info(Some("DP-2"), (1920, 1080)))),
        b.clone(),
    ));
    let _ = app.update(Message::WidgetDisplay(Some("DP-2".into())));
    assert!(!app.error, "{}", app.status);
    assert_eq!(
        Config::try_load().unwrap().widget_display.as_deref(),
        Some("DP-2")
    );
    assert!(app.last_desktop_change.is_some(), "durable Undo must exist");
    // Unrelated concurrent edits must survive the actual transaction Undo.
    Config::save_changes(serde_json::json!({"clock":{"show_date":false},"future_preference":7}))
        .unwrap();
    let _ = app.update(Message::UndoPreferences);
    let saved = Config::try_load().unwrap();
    assert_eq!(saved.widget_display, None);
    assert!(!saved.clock.show_date);
    let _ = app.update(Message::WidgetDisplay(Some("DP-2".into())));
    let _ = app.update(Message::DisplayOutput(OutputEvent::Removed, b));
    assert!(
        app.displays
            .choices(app.config.widget_display.as_deref())
            .iter()
            .any(|(label, value)| label.contains("not connected")
                && value.as_deref() == Some("DP-2"))
    );
    assert!(app.displays.status(Some("DP-2")).contains("DP-1"));
    // Disconnected choice is retained; an obsolete menu action cannot pick it anew.
    let _ = app.update(Message::WidgetDisplay(Some("missing".into())));
    assert!(app.error);
    assert_eq!(
        Config::try_load().unwrap().widget_display.as_deref(),
        Some("DP-2")
    );
    let path = Config::path().unwrap();
    let before = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    let _ = app.update(Message::WidgetDisplay(None));
    assert!(app.error);
    assert_eq!(app.config.widget_display.as_deref(), Some("DP-2"));
    std::fs::remove_dir(&path).unwrap();
    std::fs::write(&path, before).unwrap();
}

#[test]
fn monitor_pinning_native_selector_and_ambiguous_names() {
    if isolated("settings::display_tests::monitor_pinning_native_selector_and_ambiguous_names") {
        return;
    }
    let wire = Wire::new();
    let a = wire.output(1);
    let b = wire.output(2);
    let (mut app, _) = Settings::init(Core::default(), Page::WidgetLayout);
    let _ = app.update(Message::DisplayOutput(
        OutputEvent::Created(Some(info(Some("DP-1"), (1920, 1080)))),
        a.clone(),
    ));
    let _ = app.update(Message::DisplayOutput(
        OutputEvent::Created(Some(info(Some("DP-2"), (1920, 1080)))),
        b.clone(),
    ));
    let mut native = crate::native_test::Native::new(cosmic::iced::Size::new(640., 240.));
    let bounds = native.bounds(app.display_selector(), "widget-display-DP-2");

    assert!(bounds.width > 40. && bounds.x + bounds.width <= 640.);
    let point = bounds.center();
    // Exercise the real selector: a button click must emit and save the choice.
    let mut emitted = false;
    for event in [
        cosmic::iced::mouse::Event::CursorMoved { position: point },
        cosmic::iced::mouse::Event::ButtonPressed(cosmic::iced::mouse::Button::Left),
        cosmic::iced::mouse::Event::ButtonReleased(cosmic::iced::mouse::Button::Left),
    ] {
        let (messages, _) = native.event(
            app.display_selector(),
            cosmic::iced::Event::Mouse(event),
            point,
        );
        for message in messages {
            emitted |= matches!(&message,Message::WidgetDisplay(Some(name)) if name=="DP-2");
            let _ = app.update(message);
        }
    }
    assert!(emitted);
    assert_eq!(
        Config::try_load().unwrap().widget_display.as_deref(),
        Some("DP-2")
    );
    let theme = cosmic::Theme::dark();
    native.capture_hover(
        app.display_selector(),
        &theme,
        point,
        "monitor-selector-connected",
    );
    for (width, height) in [(1024., 760.), (820., 600.)] {
        app.config.setup_dismissed = true;
        let _ = app.update(Message::Resized(cosmic::iced::Size::new(width, height)));
        let mut full = crate::native_test::Native::new(cosmic::iced::Size::new(width, height));
        let first = full.bounds(app.settings_view(), "home-display-1");
        let second = full.bounds(app.settings_view(), "home-display-2");
        assert!(!first.intersects(&second), "{first:?} {second:?}");
        for target in [first, second] {
            assert!(target.width >= 30. && target.height >= 28. && target.x + target.width <= width);
        }
        let button = full.bounds(app.settings_view(), "widget-display-DP-2");
        assert!(
            button.x >= 0.
                && button.y >= 0.
                && button.x + button.width <= width
                && button.y + button.height <= height,
            "{button:?} in {width}x{height}"
        );
        full.capture(
            app.settings_view(),
            &theme,
            &format!("monitor-settings-{}", width as u32),
        );
        let automatic = full.bounds(app.settings_view(), "widget-display-auto");
        let numbered = full.bounds(app.settings_view(), "widget-display-DP-2");
        assert!(
            (automatic.y - numbered.y).abs() <= 1.,
            "{automatic:?} {numbered:?}"
        );
        let scene = full.bounds(app.settings_view(), "desktop-scene");
        let controls = full.bounds(app.settings_view(), "widgets-show-all");
        assert!(
            scene.y + scene.height <= controls.y,
            "{scene:?} {controls:?}"
        );
        // Display selection, every widget and the shared controls all fit
        // without scrolling.
        for id in [
            "home-display-1",
            "home-display-2",
            "widget-display-DP-2",
            "widget-toggle-weather",
            "widget-pick-scratchpad",
            "widgets-show-all",
            "widgets-look-font",
        ] {
            let b = full.bounds(app.settings_view(), id);
            assert!(
                b.x >= 0. && b.x + b.width <= width && b.y >= 0. && b.y + b.height <= height - 48.,
                "{id}: {b:?} must stay above the Undo bar in {width}x{height}"
            );
        }
    }
    let _ = app.update(Message::WidgetDisplay(Some("DP-2".into())));
    let _ = app.update(Message::DisplayOutput(OutputEvent::Removed, b.clone()));
    native.capture(
        app.display_selector(),
        &theme,
        "monitor-selector-disconnected",
    );
    let _ = app.update(Message::DisplayOutput(
        OutputEvent::Created(Some(info(Some("DP-1"), (1920, 1080)))),
        b,
    ));
    assert!(app.displays.unique("DP-1").is_none());
    assert!(
        !app.displays
            .choices(None)
            .iter()
            .any(|(_, v)| v.as_deref() == Some("DP-1"))
    );
    let unnamed = wire.output(3);
    let _ = app.update(Message::DisplayOutput(
        OutputEvent::Created(Some(info(None, (1920, 1080)))),
        unnamed,
    ));
    assert!(app.displays.status(None).contains("cannot be pinned"));
    native.capture(app.display_selector(), &theme, "monitor-selector-ambiguous");
    // Identify counts ambiguous connectors and unnamed outputs. The next
    // display must have the same number on the map, the switch and the label.
    let _ = app.update(Message::DisplayOutput(
        OutputEvent::Created(Some(info(Some("DP-4"), (1600, 900)))),
        wire.output(4),
    ));
    let saved = std::fs::read(Config::path().unwrap()).unwrap();
    let _ = app.update(Message::MonitorPreview("DP-4".into()));
    assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), saved);
    let mut map = crate::native_test::Native::new(cosmic::iced::Size::new(372., 500.));
    let target = map.bounds(app.monitor_overview(), "monitor-preview-DP-4");
    let pin = map.bounds(app.monitor_overview(), "widget-display-DP-4");
    for i in 0..3 {
        let id = format!("monitor-unavailable-{i}");
        let disabled = map.bounds(app.monitor_overview(), &id);
        assert!(!target.intersects(&disabled));
    }
    for expected in [target, pin] {
        assert!(
            map.text_all(app.monitor_overview(), "4")
                .iter()
                .any(|b| expected.contains(b.center()))
        );
    }
    map.capture(app.monitor_overview(), &theme, "monitor-numbering");
    let _ = app.update(Message::IdentifyDisplays);
    assert!(app.identified_displays[3].1.starts_with("4 · "));
    let _ = app.update(Message::IdentifyDisplays);
    assert_eq!(app.identified_displays.len(), 4);
    let _ = app.update(Message::WidgetDisplay(Some("DP-1".into())));
    assert!(app.error);
}

#[test]
fn monitor_pinning_config_validation_and_portable_boundary() {
    if isolated("settings::display_tests::monitor_pinning_config_validation_and_portable_boundary")
    {
        return;
    }
    assert!(
        crate::config::check_config_value(&serde_json::json!({}))
            .unwrap()
            .widget_display
            .is_none()
    );
    for value in [
        serde_json::json!(""),
        serde_json::json!("DP\n1"),
        serde_json::json!("x".repeat(129)),
        serde_json::json!(4),
    ] {
        assert!(
            crate::config::check_config_value(&serde_json::json!({"widget_display":value}))
                .is_err()
        );
    }
    Config::save_changes(serde_json::json!({"widget_display":"DP-2","future_key":{"value":42},"widget_positions":{"weather":[0.7,0.4]}})).unwrap();
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let mut captured = crate::desktop::profiles::capture(&store, "Display regression").unwrap();
    let encoded = serde_json::to_string(&captured.profile).unwrap();
    assert!(!encoded.contains("widget_display"));
    assert!(!encoded.contains("DP-2"));
    let exported = crate::desktop::profiles::export(&captured.profile).unwrap();
    let mut imported = crate::desktop::profiles::import(&exported.bytes).unwrap();
    imported.widget_layout = Some(serde_json::json!({"widget_positions":{"weather":[0.2,0.2]}}));
    let plan = crate::desktop::profiles::plan(
        &store,
        &crate::desktop::profiles::Installed::default(),
        &imported,
        &[crate::desktop::profiles::Domain::WidgetLayout]
            .into_iter()
            .collect(),
    );
    crate::desktop::profiles::apply(&store, &plan).unwrap();
    assert_eq!(
        Config::try_load().unwrap().widget_display.as_deref(),
        Some("DP-2")
    );
    assert_eq!(
        Config::try_load().unwrap().widget_positions["weather"],
        [0.2, 0.2]
    );
    captured.profile.widget_layout = Some(serde_json::json!({"widget_display":"DP-1"}));
    assert!(captured.profile.validate().is_err());
    assert_eq!(
        Config::try_load().unwrap().widget_display.as_deref(),
        Some("DP-2")
    );
}

#[test]
fn home_uses_the_desktop_collision_offsets_at_175_percent() {
    if isolated("settings::display_tests::home_uses_the_desktop_collision_offsets_at_175_percent") {
        return;
    }
    Config::save_changes(serde_json::json!({
        "setup_dismissed":true, "glance":{"enabled":false},
        "enabled_widgets":["weather","devbox"],
        "widget_sizes":{"weather":[346,191],"devbox":[362,303]},
        "placement":{"snap":false},
        "widget_positions":{"weather":[0.95,0.06],"devbox":[0.95,0.8]}
    }))
    .unwrap();
    let saved = Config::load().widget_positions;
    let wire = Wire::new();
    let external = wire.output(1);
    let (mut app, _) = Settings::init(Core::default(), Page::Home);
    let mut original = None;
    for size in [(1920, 1080), (1097, 617), (1920, 1080)] {
        let _ = app.update(Message::DisplayOutput(
            OutputEvent::InfoUpdate(info(Some("DP-2"), size)),
            external.clone(),
        ));
        let rect = |key| {
            let [x, y] = app
                .placement
                .home_position(key, &app.placement.home_offsets())
                .unwrap();
            let [w, h] = app.placement.display_size(key).unwrap();
            [x, y, w, h]
        };
        let a = rect("weather");
        let b = rect("devbox");
        let gap = crate::layout::WIDGET_GAP - 0.01;
        assert!(
            (0..2).any(|axis| a[axis] + a[axis + 2] + gap <= b[axis]
                || b[axis] + b[axis + 2] + gap <= a[axis]),
            "{size:?} {a:?} {b:?}"
        );
        if size.0 == 1920 {
            assert_eq!(*original.get_or_insert((a, b)), (a, b));
        } else {
            assert!((b[0] + b[2] + gap - a[0]).abs() < 1.);
            use super::home_edit::Input;
            use cosmic::iced::Point;
            let at = Point::new((b[0] + 40.) * 0.5, (b[1] + 50.) * 0.5);
            let _ = app.update(Message::HomeEdit(Input::Grab(
                crate::drawer::Widget::Devbox,
                at,
                0.5,
            )));
            let _ = app.update(Message::HomeEdit(Input::Motion(Point::new(
                at.x - 15.,
                at.y,
            ))));
            assert!(app.placement.dragging());
            let [x, y] = app.placement.widget_position("devbox").unwrap();
            assert!(
                (x - b[0] + 30.).abs() < 1. && (y - b[1]).abs() < 1.,
                "{x} {y} {b:?}"
            );
            let _ = app.update(Message::HomeEdit(Input::Cancel));
        }
        assert!(!app.placement.dirty());
    }
    assert_eq!(Config::load().widget_positions, saved);
}

/// Opens Home with `config` on one display and returns where its picture
/// draws each of `widgets`, or `None` for one it leaves out.
fn home_cards(
    config: serde_json::Value,
    size: (i32, i32),
    widgets: &[&str],
) -> Vec<Option<[f32; 4]>> {
    Config::save_changes(config).unwrap();
    let wire = Wire::new();
    let (mut app, _) = Settings::init(Core::default(), Page::Home);
    let _ = app.update(Message::DisplayOutput(
        OutputEvent::InfoUpdate(info(Some("DP-2"), size)),
        wire.output(1),
    ));
    let cards = app.placement.home_offsets();
    widgets
        .iter()
        .map(|key| {
            let [x, y] = app.placement.home_position(key, &cards)?;
            let [w, h] = app.placement.display_size(key).unwrap();
            Some([x, y, w, h])
        })
        .collect()
}

fn assert_apart(cards: &[Option<[f32; 4]>]) {
    let cards: Vec<_> = cards.iter().flatten().collect();
    for (i, a) in cards.iter().enumerate() {
        for b in &cards[i + 1..] {
            assert!(
                (0..2).any(|axis| a[axis] + a[axis + 2] <= b[axis] + 0.01
                    || b[axis] + b[axis + 2] <= a[axis] + 0.01),
                "{a:?} {b:?}"
            );
        }
    }
}

#[test]
fn home_draws_widgets_nobody_arranged_where_the_desktop_puts_them() {
    if isolated(
        "settings::display_tests::home_draws_widgets_nobody_arranged_where_the_desktop_puts_them",
    ) {
        return;
    }
    let widgets = ["weather", "devbox", "focus", "storage", "network"];
    let cards = home_cards(
        serde_json::json!({
            "setup_dismissed":true, "glance":{"enabled":false},
            "enabled_widgets":["weather","devbox"],
            "focus":{"enabled":true}, "storage":{"enabled":true}, "network":{"enabled":true},
        }),
        (1920, 1080),
        &widgets,
    );
    assert!(cards.iter().all(Option::is_some), "{cards:?}");
    assert_apart(&cards);
}

#[test]
fn home_leaves_out_widgets_the_desktop_has_no_room_for() {
    if isolated("settings::display_tests::home_leaves_out_widgets_the_desktop_has_no_room_for") {
        return;
    }
    let tools = [
        "focus",
        "devices",
        "markets",
        "folder",
        "tiles",
        "mixer",
        "storage",
        "github",
        "network",
        "clipboard",
        "countdown",
        "habits",
    ];
    let mut config = serde_json::json!({
        "setup_dismissed":true, "glance":{"enabled":false}, "enabled_widgets":["weather","devbox"],
    });
    for tool in tools {
        config[tool] = serde_json::json!({"enabled":true});
    }
    // Nothing arranged yet, then one widget put somewhere.
    for positions in [
        serde_json::json!({}),
        serde_json::json!({"focus":[0.5,0.5]}),
    ] {
        config["widget_positions"] = positions;
        let cards = home_cards(config.clone(), (1280, 720), &tools);
        assert!(cards.iter().any(Option::is_some));
        assert!(cards.iter().any(Option::is_none), "{cards:?}");
        assert_apart(&cards);
    }
}

#[test]
fn home_switches_displays_without_changing_widget_assignments() {
    if isolated(
        "settings::display_tests::home_switches_displays_without_changing_widget_assignments",
    ) {
        return;
    }
    use crate::drawer::Widget;
    use cosmic::iced::{Event, Size, mouse};
    Config::save_changes(serde_json::json!({
        "setup_dismissed": true, "glance":{"enabled":false},
        "enabled_widgets":["weather","calendar"],
        "widget_display":"eDP-1",
        "widget_monitors":{"weather":{"display":"DP-2","hide_disconnected":true}}
    }))
    .unwrap();
    let saved = Config::load();
    let wire = Wire::new();
    let a = wire.output(1);
    let b = wire.output(2);
    let (mut app, _) = Settings::init(Core::default(), Page::Home);
    let mut external = info(Some("DP-2"), (1920, 1080));
    external.logical_position = Some((1280, 0));
    external.model = "Studio".into();
    let _ = app.update(Message::DisplayOutput(
        OutputEvent::InfoUpdate(external.clone()),
        b.clone(),
    ));
    let _ = app.update(Message::DisplayOutput(
        OutputEvent::InfoUpdate(info(Some("eDP-1"), (1280, 720))),
        a,
    ));
    assert_eq!(app.current_preview().unwrap().0, 1);
    assert!(app.placement.on_preview(Widget::Calendar));
    assert!(!app.placement.on_preview(Widget::Weather));
    for size in [Size::new(640., 480.), Size::new(1280., 820.)] {
        let _ = app.update(Message::Resized(size));
        let mut native = crate::native_test::Native::new(size);
        let button = native.bounds(app.settings_view(), "home-display-2");
        assert!(
            button.width >= 28. && button.height >= 28. && button.x + button.width <= size.width,
            "{button:?}"
        );
        let point = button.center();
        for event in [
            mouse::Event::CursorMoved { position: point },
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            for message in native
                .event(app.settings_view(), Event::Mouse(event), point)
                .0
            {
                let _ = app.update(message);
            }
        }
        assert_eq!(app.current_preview().unwrap().0, 2);
        assert!(!app.placement.on_preview(Widget::Calendar));
        assert!(app.placement.on_preview(Widget::Weather));
        let _ = app.update(Message::DisplayOutput(OutputEvent::Removed, b.clone()));
        let note = format!(
            "Display disconnected. Previewing on {}.",
            app.current_preview().unwrap().1.display_name()
        );
        native.text_bounds(app.settings_view(), &note);
        assert!(app.placement.on_preview(Widget::Calendar));
        assert!(!app.placement.on_preview(Widget::Weather));
        let _ = app.update(Message::DisplayOutput(
            OutputEvent::InfoUpdate(external.clone()),
            b.clone(),
        ));
        assert_eq!(app.current_preview().unwrap().0, 2);
        assert!(app.placement.on_preview(Widget::Weather));
        let _ = app.update(Message::MonitorPreview("eDP-1".into()));
        assert!(native.text_all(app.settings_view(), &note).is_empty());
    }
    let after = Config::load();
    assert_eq!(after.widget_display, saved.widget_display);
    assert_eq!(after.widget_monitors, saved.widget_monitors);
    assert_eq!(after.monitor_layouts, saved.monitor_layouts);
}

#[test]
fn multi_monitor_settings_assignment_preview_undo_and_layout() {
    if isolated(
        "settings::display_tests::multi_monitor_settings_assignment_preview_undo_and_layout",
    ) {
        return;
    }
    use crate::drawer::Widget;
    Config::save_changes(serde_json::json!({"setup_dismissed":true,"glance":{"enabled":false},"enabled_widgets":["weather","calendar"]})).unwrap();
    let wire = Wire::new();
    let a = wire.output(1);
    let b = wire.output(2);
    let (mut app, _) = Settings::init(Core::default(), Page::WidgetLayout);
    let mut ia = info(Some("eDP-1"), (1280, 720));
    ia.model = "Laptop".into();
    let mut ib = info(Some("DP-2"), (1920, 1080));
    ib.model = "External".into();
    ib.logical_position = Some((1280, 0));
    ib.scale_factor = 2;
    let _ = app.update(Message::DisplayOutput(OutputEvent::Created(Some(ia)), a));
    let _ = app.update(Message::DisplayOutput(
        OutputEvent::Created(Some(ib)),
        b.clone(),
    ));
    let mut native = crate::native_test::Native::new(cosmic::iced::Size::new(760., 300.));
    let bounds = native.bounds(
        app.widget_display_controls(Widget::Weather),
        "widget-monitor-weather-DP-2",
    );
    let point = bounds.center();
    let mut clicked = false;
    for event in [
        cosmic::iced::mouse::Event::CursorMoved { position: point },
        cosmic::iced::mouse::Event::ButtonPressed(cosmic::iced::mouse::Button::Left),
        cosmic::iced::mouse::Event::ButtonReleased(cosmic::iced::mouse::Button::Left),
    ] {
        let (messages, _) = native.event(
            app.widget_display_controls(Widget::Weather),
            cosmic::iced::Event::Mouse(event),
            point,
        );
        for message in messages {
            clicked |= matches!(message, Message::WidgetMonitor(Widget::Weather, _));
            let _ = app.update(message);
        }
    }
    assert!(clicked);
    assert!(!app.error, "{}", app.status);
    assert_eq!(
        Config::try_load().unwrap().widget_monitors["weather"]
            .display
            .as_deref(),
        Some("DP-2")
    );
    let _ = app.update(Message::UndoPreferences);
    assert!(
        Config::try_load()
            .unwrap()
            .widget_monitors
            .get("weather")
            .is_none_or(|w| w.display.is_none())
    );
    let _ = app.update(Message::WidgetMonitor(Widget::Weather, Some("DP-2".into())));
    let mut snapshot = crate::layout_state::read(&app.config);
    snapshot.monitors = [
        ("eDP-1".into(), [1280., 720.]),
        ("DP-2".into(), [1920., 1080.]),
    ]
    .into();
    snapshot.widget_displays = Widget::ALL
        .into_iter()
        .map(|w| {
            (
                w.key().into(),
                if w == Widget::Weather {
                    "DP-2"
                } else {
                    "eDP-1"
                }
                .into(),
            )
        })
        .collect();
    snapshot.display = Some(crate::layout_state::DisplayState {
        output: Some("eDP-1".into()),
        ready: true,
        epoch: 1,
    });
    crate::layout_state::publish(&snapshot, crate::layout_state::next_generation());
    let _ = app.update(Message::MonitorPreview("DP-2".into()));
    assert_eq!(app.placement.screen(), [1920., 1080.]);
    let before_layout = Config::try_load().unwrap().monitor_layouts;
    let _ = app.update(Message::Canvas(canvas::Message::Start));
    assert!(app.canvas.is_some(), "{}", app.status);
    let _ = app.update(Message::Placement(placement::Message::Select(
        "weather".into(),
    )));
    let _ = app.update(Message::Placement(placement::Message::Nudge(
        [-1, 0],
        false,
    )));
    assert!(app.canvas_dirty());
    assert_eq!(Config::try_load().unwrap().monitor_layouts, before_layout);
    let id = app.canvas.as_ref().unwrap().id;
    let _ = app.update(Message::Canvas(canvas::Message::Apply(id)));
    assert!(!app.error, "{}", app.status);
    assert!(app.canvas.is_none());
    let saved = Config::try_load().unwrap();
    assert!(saved.monitor_layouts["weather"].contains_key("DP-2"));
    assert!(!saved.widget_positions.contains_key("weather"));
    let _ = app.update(Message::UndoPreferences);
    let saved = Config::try_load().unwrap();
    assert!(
        saved
            .monitor_layouts
            .get("weather")
            .is_none_or(|m| !m.contains_key("DP-2"))
    );
    for (width, height) in [(820., 600.), (1280., 720.)] {
        let _ = app.update(Message::Resized(cosmic::iced::Size::new(width, height)));
        let mut capture = crate::native_test::Native::new(cosmic::iced::Size::new(width, height));
        capture.capture(
            app.settings_view(),
            &cosmic::theme::active(),
            &format!("multi-monitor-layout-{}", width as u32),
        );
    }
    // A disconnected hidden widget still has an accessible assignment control.
    let _ = app.update(Message::WidgetMonitorHide(Widget::Weather, true));
    let _ = app.update(Message::DisplayOutput(OutputEvent::Removed, b));
    // A hidden widget remains reachable from My widgets → Weather, even
    // though there is no card to click on the layout canvas.
    let _ = app.update(Message::Page(Page::Weather));
    let bounds = native.bounds(app.settings_view(), "widget-monitor-weather-default");
    assert!(bounds.width > 0. && bounds.height > 0.);
    app.placement.select("weather");
    let _ = native.render(app.placement_inspector(), &cosmic::theme::active());
}
