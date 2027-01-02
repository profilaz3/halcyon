// Uses the same isolated config, output and native input harness as Home.
#[test]
fn widget_recovery_tracks_runtime_and_recovers_on_a_second_display() {
    use crate::displays::{
        OutputEvent,
        test_support::{Wire, info},
    };
    use crate::layout_state::{self, Presence};
    if desktop_test_child(
        "widget_recovery_tracks_runtime_and_recovers_on_a_second_display",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let root = isolated_root();
    let cfg = Config::save_changes(serde_json::json!({
        "setup_dismissed":true,"onboarded":true,
        "widgets_visible":true,"enabled_widgets":["clock","weather","calendar","devbox"],
        "glance":{"enabled":false},"music":{"enabled":true},"notes":{"enabled":true},"messages":{"enabled":true},
        "widget_monitors":{"clock":{"display":"DP-2","hide_disconnected":true}}
    }))
    .unwrap();
    let mut snapshot = layout_state::public_preview(&cfg);
    for g in &mut snapshot.widgets {
        g.presence = Some(match g.key.as_str() {
            "music" => Presence::WaitingForMusic,
            "messages" => Presence::NeedsSetup,
            // Weather has no city yet, and no room either.
            "notes" | "weather" => Presence::NoRoom,
            _ => Presence::Shown,
        });
    }
    layout_state::publish(&snapshot, layout_state::next_generation());
    let path = layout_state::path().expect("isolated runtime state");
    assert!(path.starts_with(root) && path.is_file());
    let (mut app, initial) = Settings::init(Core::default(), Page::Overview);
    settle_settings(&mut app, initial);
    let wire = Wire::new();
    let external = wire.output(2);
    for (index, name, output) in [(0, "eDP-1", wire.output(1)), (1, "DP-2", external.clone())] {
        let mut metadata = info(Some(name), (1440, 900));
        metadata.model = if index == 0 { "Laptop" } else { "Studio" }.into();
        metadata.logical_position = Some((index * 1440, 0));
        let _ = app.update(Message::DisplayOutput(
            OutputEvent::Created(Some(metadata)),
            output,
        ));
    }
    let running = |app: &mut Settings, on| {
        send_settings(
            app,
            Message::Service(Ok(ServiceState {
                standalone: false,
                running: on,
                startup: false,
            })),
        );
    };
    running(&mut app, true);
    send_settings(&mut app, Message::Resized(Size::new(820., 600.)));
    let mut native = crate::native_test::Native::new(Size::new(820., 552.));
    send_settings(&mut app, Message::PickWidget(Some(Widget::Clock)));
    native.capture(
        app.settings_view(),
        &cosmic::Theme::dark(),
        "widget-recovery-compact",
    );
    assert!(native.duplicate_ids(app.settings_view()).is_empty());
    let display = native.text_bounds(app.settings_view(), "Display 2");
    assert!(
        display.height <= 20.,
        "A library location fits one line: {display:?}"
    );
    let mut detail = crate::native_test::Native::new(native.size);
    send_settings(&mut app, Message::Page(Page::Clock));
    detail.text_bounds(app.settings_view(), "Running on Display 2 · Studio");
    send_settings(&mut app, Message::Page(Page::Overview));
    // Entering Overview checks the service again. Restore the simulated
    // running service after that isolated check, as on initial entry.
    running(&mut app, true);
    // A widget without room says so on its own tile, before it is picked and
    // also while it still needs its setup.
    assert_eq!(native.text_all(app.settings_view(), "No room").len(), 2);
    // Each widget says beside the grid what keeps it from showing.
    native_click(&mut app, &mut native, "widget-pick-music");
    native.text_bounds(app.settings_view(), "Waiting for a track");
    for (pick, help) in [
        ("widget-pick-notes", "widget-make-room-notes"),
        ("widget-pick-weather", "widget-setup-weather"),
        ("widget-pick-messages", "widget-setup-messages"),
    ] {
        native_click(&mut app, &mut native, pick);
        native.bounds(app.settings_view(), help);
    }
    native_click(&mut app, &mut native, "widget-pick-clock");
    // A process launched by hand also accepts Locate, even when the
    // systemd unit is off. Its stale lock file cannot keep it "running".
    let lock = crate::instance::acquire();
    assert!(matches!(lock, crate::instance::Lock::Held(_)));
    let manual = ServiceState::observed(false, false);
    assert!(manual.standalone && !manual.running);
    send_settings(&mut app, Message::Service(Ok(manual)));
    assert!(!app.widgets_stopped());
    let before = std::fs::read(Config::path().unwrap()).unwrap();
    native_click(&mut app, &mut native, "widget-locate-clock");
    let command: serde_json::Value =
        serde_json::from_slice(&std::fs::read(desktop_command_path().unwrap()).unwrap()).unwrap();
    assert_eq!(command["action"], "locate");
    assert_eq!(command["widget"], "clock");
    drop(lock);
    send_settings(
        &mut app,
        Message::Service(Ok(ServiceState::observed(false, false))),
    );
    assert!(app.widgets_stopped());
    assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), before);
    running(&mut app, true);
    let _ = app.update(Message::DisplayOutput(OutputEvent::Removed, external));
    native.capture(
        app.settings_view(),
        &cosmic::Theme::light(),
        "widget-recovery-disconnected",
    );
    let recover = native.bounds(app.settings_view(), "widget-fallback-clock");
    let caption = native.text_bounds(app.settings_view(), "Recover");
    assert!(
        caption.height <= recover.height && caption.width <= recover.width,
        "{recover:?} {caption:?}"
    );
    native_click(&mut app, &mut native, "widget-fallback-clock");
    let saved = &Config::load().widget_monitors["clock"];
    assert!(!saved.hide_disconnected);
    assert_eq!(saved.display.as_deref(), Some("DP-2"));
    native.bounds(app.settings_view(), "widget-locate-clock");
    send_settings(&mut app, Message::UndoDesktop);
    assert!(Config::load().widget_monitors["clock"].hide_disconnected);
    running(&mut app, false);
    native.bounds(app.settings_view(), "widgets-start");
    assert!(native.try_bounds(app.settings_view(), "widget-start-devbox").is_none());
    assert_eq!(native.text_all(app.settings_view(), "Start widgets").len(), 1);
    assert!(
        native
            .try_bounds(app.settings_view(), "widget-locate-devbox")
            .is_none()
    );
    send_settings(&mut app, Message::Page(Page::Devbox));
    running(&mut app, false);
    native.bounds(app.settings_view(), "widget-start-devbox");
    send_settings(&mut app, Message::Page(Page::Overview));
    running(&mut app, false);
    send_settings(&mut app, Message::PickWidget(Some(Widget::Weather)));
    send_settings(&mut app, Message::Desktop(false));
    native_click(&mut app, &mut native, "library-show-all");
    assert!(Config::load().widgets_visible);
    native_click(&mut app, &mut native, "widget-toggle-projects");
    assert!(Config::load().widget_selected(Widget::Projects));
    native_click(&mut app, &mut native, "widget-setup-weather");
    assert_eq!(app.page, Page::Weather);
    assert!(app.city_editing);
    send_settings(&mut app, Message::Page(Page::Overview));
    send_settings(&mut app, Message::Widget(Widget::Glance, true));
    running(&mut app, true);
    send_settings(&mut app, Message::Resized(Size::new(1280., 800.)));
    let mut wide = crate::native_test::Native::new(Size::new(1280., 800.));
    let help = wide
        .text_bounds(app.settings_view(), "Choose a city")
        .height;
    assert!(help < 25., "{help}");
    native_click(&mut app, &mut wide, "widget-pick-clock");
    wide.capture(
        app.settings_view(),
        &cosmic::Theme::dark(),
        "widget-recovery-grouped",
    );
    assert_eq!(app.config.widget_host(Widget::Clock), Widget::Glance);
    wide.bounds(app.settings_view(), "widget-locate-clock");
    native_click(&mut app, &mut wide, "widget-open-clock");
    running(&mut app, true);
    wide.bounds(app.settings_view(), "widget-locate-clock");
    wide.scroll(app.settings_view(), "settings-content", 0.);
    wide.capture(
        app.settings_view(),
        &cosmic::Theme::light(),
        "widget-recovery-on-page",
    );
}

#[test]
fn weather_setup_opens_the_city_field_in_new_and_running_settings() {
    if desktop_test_child(
        "weather_setup_opens_the_city_field_in_new_and_running_settings",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    weather_fixture();
    Config::save_changes(json!({ "location": null, "onboarded": true })).unwrap();
    let before = std::fs::read(Config::path().unwrap()).unwrap();
    let size = Size::new(820., 552.);
    for entry in [Page::Weather, Page::Home] {
        let (mut app, initial) = Settings::init(Core::default(), entry);
        let _ = app.update(Message::Resized(size));
        let mut native = crate::native_test::Native::new(size);
        settle_settings(&mut app, initial);
        if entry == Page::Home {
            std::fs::write(settings_command_path().unwrap(), r#"{"page":"weather"}"#).unwrap();
            native_send(&mut app, &mut native, Message::Tick);
        } else {
            assert!(app.focus_first_city);
            native_send(&mut app, &mut native, Message::FocusFirstCity);
        }
        assert!(!app.focus_first_city);
        assert_eq!(app.page, Page::Weather);
        let field = native.bounds(app.settings_view(), "weather-city");
        let viewport = native.bounds(app.settings_view(), "settings-viewport");
        assert!(
            field.y >= viewport.y && field.y + field.height <= viewport.y + viewport.height,
            "{entry:?} {field:?} outside {viewport:?}"
        );
        assert!(
            native
                .focused(app.settings_view())
                .is_some_and(|b| b.intersects(&field)),
            "{entry:?} {:?}",
            native.focused(app.settings_view())
        );
        let scene = native.bounds(app.settings_view(), "desktop-scene");
        assert!(!field.intersects(&scene), "{field:?} beside {scene:?}");
        assert!(
            native
                .try_bounds(app.settings_view(), "widget-setup-weather")
                .is_none()
        );
        // A compositor can reset scroll offsets after the initial focus.
        // The field must remain visible at the top even then.
        native.scroll(app.settings_view(), "settings-content", 0.);
        let reset = native.bounds(app.settings_view(), "weather-city");
        assert!(reset.y >= viewport.y && reset.y + reset.height <= viewport.y + viewport.height);
        native.capture(
            app.settings_view(),
            &cosmic::Theme::dark(),
            "widget-weather-city",
        );
        if entry == Page::Home {
            send_settings(&mut app, Message::Back);
            assert_eq!(app.page, Page::Home);
        }
        assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), before);
    }
    // A queued frame must not refocus a page the user already left.
    let (mut departing, _) = Settings::init(Core::default(), Page::Weather);
    assert!(departing.focus_first_city);
    let _ = departing.update(Message::Page(Page::Home));
    assert!(!departing.focus_first_city);
    let _ = departing.update(Message::FocusFirstCity);
    assert_eq!(departing.page, Page::Home);
    Config::save_changes(json!({ "location": weather_city() })).unwrap();
    let (mut configured, initial) = Settings::init(Core::default(), Page::Weather);
    let mut native = crate::native_test::Native::new(size);
    settle_settings(&mut configured, initial);
    assert!(!configured.focus_first_city);
    assert!(
        native
            .try_bounds(configured.settings_view(), "weather-city")
            .is_none()
    );
    assert!(!configured.city_editing);
}

/// With a single display its name says nothing, so a widget's page only says
/// that the widget is running.
#[test]
fn a_widgets_page_names_the_display_only_when_there_are_two() {
    use crate::displays::{
        OutputEvent,
        test_support::{Wire, info},
    };
    use crate::layout_state::{self, Presence};
    if desktop_test_child(
        "a_widgets_page_names_the_display_only_when_there_are_two",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let cfg = Config::save_changes(serde_json::json!({
        "setup_dismissed":true,"onboarded":true,
        "widgets_visible":true,"enabled_widgets":["clock"],
        "glance":{"enabled":false}
    }))
    .unwrap();
    let mut snapshot = layout_state::public_preview(&cfg);
    for geometry in &mut snapshot.widgets {
        geometry.presence = Some(Presence::Shown);
    }
    layout_state::publish(&snapshot, layout_state::next_generation());
    let (mut app, initial) = Settings::init(Core::default(), Page::Overview);
    settle_settings(&mut app, initial);
    let wire = Wire::new();
    let _ = app.update(Message::DisplayOutput(
        OutputEvent::Created(Some(info(Some("eDP-1"), (1440, 900)))),
        wire.output(1),
    ));
    send_settings(&mut app, Message::Resized(Size::new(1280., 800.)));
    send_settings(&mut app, Message::Page(Page::Clock));
    send_settings(
        &mut app,
        Message::Service(Ok(ServiceState {
            standalone: false,
            running: true,
            startup: false,
        })),
    );
    let mut native = crate::native_test::Native::new(Size::new(1280., 752.));
    native.text_bounds(app.settings_view(), "Running");
    assert!(native.text_all(app.settings_view(), "Running on Built-in display").is_empty());
}
