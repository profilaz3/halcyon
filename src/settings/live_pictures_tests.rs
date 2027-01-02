/// Writes a COSMIC setting as another program would.
fn change_outside(key: &crate::desktop::store::ConfigKey, value: &str) {
    let path = crate::desktop::DesktopStore::from_env().unwrap().user_path(key);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, value).unwrap();
}

#[test]
fn a_change_made_elsewhere_reaches_the_looks_picture() {
    use crate::desktop::panels::{Anchor, PanelKind};
    use crate::desktop::store::ConfigKey;
    use crate::desktop::wallpaper::{BgEntry, BgSource, shared_key};
    if desktop_test_child(
        "a_change_made_elsewhere_reaches_the_looks_picture",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let mut app = looks_desktop(&isolated_root());
    send_settings(&mut app, Message::Page(Page::Home));
    assert!(app.page.shows_desktop());
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let dock = ConfigKey::new("com.system76.CosmicPanel.Dock", 1, "anchor").unwrap();
    let clock = ConfigKey::new("com.system76.CosmicAppletTime", 1, "military_time").unwrap();
    // Every file changed below is one the page watches.
    let mut watched = app.desktop.watch_paths();
    watched.extend_from_slice(app.profiles.home_files());
    for key in [&dock, &clock, &shared_key()] {
        assert!(watched.contains(&store.user_path(key)), "{key:?}");
    }
    let before = app.profiles.home_entry().cloned();
    change_outside(&dock, "Left");
    change_outside(&clock, "true");
    change_outside(
        &shared_key(),
        &ron::to_string(&BgEntry::new(
            "all",
            BgSource::Path(
                concat!(env!("CARGO_MANIFEST_DIR"), "/assets/looks/evening-wallpaper.jpg").into(),
            ),
        ))
        .unwrap(),
    );
    send_settings(&mut app, Message::DesktopChanged);
    let anchor = app.desktop.draft(PanelKind::Dock).unwrap().anchor().known().copied();
    assert_eq!(anchor, Some(Anchor::Left));
    assert_ne!(app.profiles.home_entry().cloned(), before);
    let afternoon = chrono::TimeZone::with_ymd_and_hms(&chrono::Local, 2026, 12, 23, 13, 5, 0);
    assert_eq!(
        app.desktop.catalog.clock.words(afternoon.unwrap(), true),
        "Dec 23, 13:05"
    );
}

/// Times follow COSMIC's format, also when it changes, until one is chosen
/// in Halcyon, and again once that choice is given back.
#[test]
fn times_follow_cosmic_until_a_format_is_chosen_here() {
    use crate::desktop::store::ConfigKey;
    if desktop_test_child(
        "times_follow_cosmic_until_a_format_is_chosen_here",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let mut app = looks_desktop(&isolated_root());
    send_settings(&mut app, Message::Page(Page::Clock));
    let cosmic = ConfigKey::new("com.system76.CosmicAppletTime", 1, "military_time").unwrap();
    let follows = "Follows COSMIC until you change it here";
    let mut native = crate::native_test::Native::new(Size::new(1100., 800.));
    for (value, on) in [("true", true), ("false", false), ("true", true)] {
        change_outside(&cosmic, value);
        send_settings(&mut app, Message::CosmicClockChanged);
        assert_eq!(app.config.clock.is_24h(), on);
        assert_eq!(Config::load().clock.is_24h(), on);
        native_reveal(&app, &mut native, "clock-time-format");
        assert!(native.all_text(app.settings_view()).iter().any(|t| t == follows));
        assert!(native.try_bounds(app.settings_view(), "clock-format-follow").is_none());
    }
    // What COSMIC says is never saved as a choice made here.
    send_settings(&mut app, Message::ClockDate(false));
    let saved = || {
        let text = std::fs::read(Config::path().unwrap()).unwrap();
        serde_json::from_slice::<serde_json::Value>(&text).unwrap()["clock"].clone()
    };
    assert!(saved()["format_24h"].is_null());
    assert!(saved().get("cosmic_24h").is_none());

    send_settings(&mut app, Message::ClockFormat(Some(false)));
    change_outside(&cosmic, "false");
    send_settings(&mut app, Message::CosmicClockChanged);
    change_outside(&cosmic, "true");
    send_settings(&mut app, Message::CosmicClockChanged);
    assert!(!app.config.clock.is_24h() && !Config::load().clock.is_24h());
    assert!(!native.all_text(app.settings_view()).iter().any(|t| t == follows));

    native_reveal(&app, &mut native, "clock-format-follow");
    send_settings(&mut app, Message::ClockFormat(None));
    assert!(app.config.clock.is_24h() && Config::load().clock.is_24h());
}

#[test]
fn widget_pictures_show_the_persons_own_data() {
    if desktop_test_child(
        "widget_pictures_show_the_persons_own_data",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let _root = isolated_root();
    Config::save_changes(serde_json::json!({
        "onboarded": true,
        "glance": {"initialized": true, "enabled": true, "show_clock": true,
            "show_weather": false, "show_calendar": true}
    }))
    .unwrap();
    let size = Size::new(1020., 900.);
    let (mut app, task) = Settings::init(Core::default(), Page::Devices);
    settle_settings(&mut app, task);
    send_settings(&mut app, Message::Resized(size));
    let mut native = crate::native_test::Native::new(size);
    let mut says = |app: &Settings, words: &str| {
        native
            .pictured_text(app.settings_view())
            .iter()
            .any(|text| text.contains(words))
    };

    // Devices: examples until something is connected.
    assert!(says(&app, "Sample"));
    let own = crate::devices::Device {
        id: "bt:AA:BB:CC:DD:EE:09".into(),
        name: "My own keyboard".into(),
        battery: Some(64),
        ..Default::default()
    };
    send_settings(&mut app, Message::Devices(vec![own]));
    assert!(says(&app, "My own keyboard"));
    assert!(!says(&app, "Sample"));
    send_settings(&mut app, Message::Devices(Vec::new()));
    assert!(says(&app, "Sample"));

    // Calendar and Daily overview: the events the desktop saved.
    app.calendar.connection.backend = crate::calendar::Backend::Subscription;
    app.calendar.connection.account = "Calendar links".into();
    send_settings(&mut app, Message::Page(Page::Calendar));
    assert!(!app.samples.own_events() && says(&app, "Sample"));
    let today = chrono::Local::now().date_naive();
    let month = today.format("%Y-%m").to_string();
    let path = crate::calendar::store_cache_path(&month).unwrap();
    assert!(path.starts_with(isolated_root()), "{path:?}");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let saved = crate::data::CalendarData {
        month,
        account: app.calendar.connection.account.clone(),
        connection_revision: app.calendar.connection.revision.clone(),
        calendar_id: app.calendar.connection.calendar_id.clone(),
        updated_at: chrono::Local::now().to_rfc3339(),
        events: vec![crate::data::CalendarEvent {
            title: "Dentist".into(),
            start: today.to_string(),
            end: (today + chrono::Days::new(1)).to_string(),
            all_day: true,
            ..Default::default()
        }],
        ..Default::default()
    };
    std::fs::write(&path, serde_json::to_vec(&saved).unwrap()).unwrap();
    for page in [Page::Glance, Page::Calendar] {
        send_settings(&mut app, Message::Page(page));
        assert_eq!(app.samples.titles(), [["Dentist"], ["Dentist"]], "{page:?}");
        assert!(!says(&app, "Sample"), "{page:?}");
    }
}

#[tokio::test]
async fn the_system_monitor_picture_measures_this_computer() {
    let config = Config::default();
    let mut monitor = crate::app::LiveMonitor::default();
    let first = monitor.read(&config).unwrap();
    // One at a time, however slow a reading is.
    assert!(monitor.read(&config).is_none());
    let reading = first.await;
    let metrics = &reading.as_ref().unwrap().1;
    assert!(metrics.measured && metrics.cpu_sampled && metrics.memory_total > 0.);
    let memory = metrics.memory_total;
    monitor.finish(reading, &config);
    let mut native = crate::native_test::Native::new(Size::new(360., 700.));
    let words = native.all_text(monitor.view(&config));
    assert!(
        words.iter().any(|text| text.contains(&format!("{memory:.0}"))
            || text.contains(&format!("{memory:.1}"))),
        "{memory}: {words:?}"
    );
    assert!(monitor.read(&config).is_some());
}
