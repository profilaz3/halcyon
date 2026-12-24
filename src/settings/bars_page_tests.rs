fn bars_page() -> Settings {
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    install_starter_pictures(&crate::desktop::wallpaper::bundled_dir(&store));
    Config::save_changes(serde_json::json!({"onboarded": true})).unwrap();
    let (mut app, task) = Settings::init(Core::default(), Page::Bars);
    settle_settings(&mut app, task);
    app
}

#[test]
fn dock_and_panel_fit_one_page_with_both_in_the_picture() {
    if desktop_test_child(
        "dock_and_panel_fit_one_page_with_both_in_the_picture",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let mut app = bars_page();
    for size in LOOKS_SIZES {
        send_settings(&mut app, Message::Resized(size));
        let mut native = crate::native_test::Native::new(Size::new(size.width, size.height - 48.));
        for (name, theme) in both_styles() {
            native.capture(
                app.settings_view(),
                &theme,
                &format!("bars-{name}-{}", size_name(size)),
            );
        }
        let page = native.bounds(app.settings_view(), "page-start");
        let room = native.bounds(app.settings_view(), "settings-viewport");
        assert!(
            page.y >= room.y && page.y + page.height + 8. <= room.y + room.height,
            "{size:?}: {page:?} in {room:?}"
        );
        assert!(native.duplicate_ids(app.settings_view()).is_empty());
        assert!(
            native.overflowing_text(app.settings_view()).is_empty(),
            "{size:?}"
        );
    }
}

/// Presses the left button at `along` (0 to 1) of the control's width.
fn press_along(app: &mut Settings, native: &mut crate::native_test::Native, id: &str, along: f32) {
    use cosmic::iced::{Event, Point, mouse};
    let b = native_reveal(app, native, id);
    let at = Point::new(b.x + b.width * along, b.center_y());
    for event in [
        mouse::Event::CursorMoved { position: at },
        mouse::Event::ButtonPressed(mouse::Button::Left),
        mouse::Event::ButtonReleased(mouse::Button::Left),
    ] {
        for message in native.event(app.settings_view(), Event::Mouse(event), at).0 {
            send_settings(app, message);
        }
    }
}

#[test]
fn each_column_changes_its_own_bar_and_undo_brings_it_back() {
    if desktop_test_child(
        "each_column_changes_its_own_bar_and_undo_brings_it_back",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    use crate::desktop::panels::{Anchor, PanelDraft, PanelKind, PanelSize};
    let mut app = looks_desktop(&isolated_root());
    send_settings(&mut app, Message::Page(Page::Bars));
    let size = LOOKS_SIZES[1];
    send_settings(&mut app, Message::Resized(size));
    let mut native = crate::native_test::Native::new(Size::new(size.width, size.height - 48.));
    // Read back from the files, not from the open editor.
    let saved = |app: &Settings, kind: PanelKind| {
        PanelDraft::load(app.desktop.store().unwrap(), kind).unwrap()
    };
    for (kind, other, column) in [
        (PanelKind::Dock, PanelKind::Panel, "dock"),
        (PanelKind::Panel, PanelKind::Dock, "panel"),
    ] {
        let untouched = saved(&app, other);
        let before = saved(&app, kind);
        press_along(&mut app, &mut native, &format!("bars-{column}-size"), 0.995);
        assert_eq!(
            saved(&app, kind).size().known(),
            PanelSize::CHOICES.last(),
            "{column}: {}",
            app.status
        );
        press_along(
            &mut app,
            &mut native,
            &format!("bars-{column}-see-through"),
            0.5,
        );
        let opacity = *saved(&app, kind).opacity().known().unwrap();
        assert!((opacity - 0.5).abs() < 0.03, "{column}: {opacity}");
        // Named the way its slider shows it.
        let words = app.page_undo().map(|(_, name)| name).unwrap_or_default();
        assert!(
            words.starts_with("See-through: ") && words.ends_with('%'),
            "{column}: {words}"
        );
        native_click(&mut app, &mut native, &format!("bars-{column}-islands"));
        assert_ne!(
            saved(&app, kind).islands().known().unwrap().enabled,
            before.islands().known().unwrap().enabled,
            "{column}: {}",
            app.status
        );
        assert_eq!(
            saved(&app, other),
            untouched,
            "{column} changed the other bar"
        );
        assert_eq!(app.page, Page::Bars);
        for _ in 0..3 {
            native_click(&mut app, &mut native, "settings-undo");
        }
        assert_eq!(saved(&app, kind), before, "{column}: {}", app.status);
    }

    // A change made while another is being saved still reaches its own bar.
    crate::test_env::native_worker(&isolated_root().join("cosmic-root"), true);
    use crate::settings::desktop::Message as Edit;
    let change = |kind, edge| Message::DesktopEditor(Edit::Anchor(edge).on(kind));
    let dock = app.update(change(PanelKind::Dock, Anchor::Left));
    let save = app.update(Message::DesktopEditor(Edit::Apply));
    assert!(app.native_busy);
    let panel = app.update(change(PanelKind::Panel, Anchor::Bottom));
    assert!(!app.native_deferred.is_empty());
    settle_settings(&mut app, Task::batch([dock, save, panel]));
    assert_eq!(
        saved(&app, PanelKind::Dock).anchor().known(),
        Some(&Anchor::Left)
    );
    assert_eq!(
        saved(&app, PanelKind::Panel).anchor().known(),
        Some(&Anchor::Bottom),
        "{}",
        app.status
    );
}

#[test]
fn the_picture_opens_each_bar_and_stays_in_view_there() {
    if desktop_test_child(
        "the_picture_opens_each_bar_and_stays_in_view_there",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    use crate::desktop::panels::PanelKind;
    let mut app = looks_desktop(&isolated_root());
    let size = LOOKS_SIZES[1];
    send_settings(&mut app, Message::Resized(size));
    let mut native = crate::native_test::Native::new(Size::new(size.width, size.height - 48.));
    for (kind, along, applets, items) in [
        (PanelKind::Panel, 0.08, "bars-panel-applets", "panel-items"),
        (PanelKind::Dock, 0.92, "bars-dock-applets", "dock-items"),
    ] {
        send_settings(&mut app, Message::Page(Page::Bars));
        let picture = native.bounds(app.settings_view(), "desktop-scene");
        let at = cosmic::iced::Point::new(picture.center_x(), picture.y + picture.height * along);
        use cosmic::iced::{Event, mouse};
        for event in [
            mouse::Event::CursorMoved { position: at },
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            for message in native.event(app.settings_view(), Event::Mouse(event), at).0 {
                send_settings(&mut app, message);
            }
        }
        assert_eq!(app.page, Page::of_bar(kind));
        native.capture(
            app.settings_view(),
            &window_style::current(&app.config),
            &format!("bars-own-{items}"),
        );
        // Far down the page the picture is still there.
        native.operate(
            app.settings_view(),
            Box::new(navigation::Reveal::target(items)),
        );
        let room = native.bounds(app.settings_view(), "settings-viewport");
        let list = native.bounds(app.settings_view(), items);
        assert!(
            list.y >= room.y && list.y < room.center_y(),
            "{list:?} in {room:?}"
        );
        let still = native.bounds(app.settings_view(), "desktop-scene");
        assert!(
            still.y >= 0. && still.y + still.height <= room.y,
            "{still:?}"
        );
        native.capture(
            app.settings_view(),
            &window_style::current(&app.config),
            &format!("bars-scrolled-{items}"),
        );
        send_settings(&mut app, Message::Back);
        assert_eq!(app.page, Page::Bars);
        native_click(&mut app, &mut native, applets);
        assert_eq!(app.page, Page::of_bar(kind));
        assert_eq!(app.desktop.selected, kind);
        send_settings(&mut app, Message::Back);
        assert_eq!(app.page, Page::Bars);
    }
}
