fn widgets_page() -> Settings {
    let mut app = looks_desktop(&isolated_root());
    send_settings(&mut app, Message::Page(Page::Overview));
    send_settings(
        &mut app,
        Message::Service(Ok(ServiceState {
            standalone: false,
            running: true,
            startup: false,
        })),
    );
    app
}

#[test]
fn every_widget_fits_the_page_beside_its_settings() {
    if desktop_test_child(
        "every_widget_fits_the_page_beside_its_settings",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let mut app = widgets_page();
    for size in LOOKS_SIZES {
        send_settings(&mut app, Message::Resized(size));
        let mut native = crate::native_test::Native::new(Size::new(size.width, size.height - 48.));
        for (shown, pick) in [("all", None), ("clock", Some(Widget::Clock)), ("markets", Some(Widget::Markets))] {
            send_settings(&mut app, Message::PickWidget(pick));
            for (name, theme) in both_styles().into_iter().filter(|_| shown != "markets") {
                native.capture(
                    app.settings_view(),
                    &theme,
                    &format!("widgets-{shown}-{name}-{}", size_name(size)),
                );
            }
            let page = native.bounds(app.settings_view(), "page-start");
            let room = native.bounds(app.settings_view(), "settings-viewport");
            assert!(
                page.y >= room.y && page.y + page.height + 8. <= room.y + room.height,
                "{shown} {size:?}: {page:?} in {room:?}"
            );
            // Tiles don't depend on the pane, so one look at them is enough.
            for widget in Widget::ALL.into_iter().filter(|_| pick.is_none()) {
                let tile =
                    native.bounds(app.settings_view(), &format!("widget-pick-{}", widget.key()));
                let badge =
                    native.bounds(app.settings_view(), &format!("widget-toggle-{}", widget.key()));
                assert!(tile.contains(badge.center()), "{widget:?}: {badge:?} in {tile:?}");
                let name: cosmic::Element<'_, Message> =
                    cosmic::widget::text::body(widget.title()).size(12.).into();
                let whole = native.text_bounds(name, widget.title()).width;
                assert!(whole <= tile.width - 2., "{widget:?} {whole} in {tile:?}");
            }
            assert!(native.duplicate_ids(app.settings_view()).is_empty());
            let cut = native.overflowing_text(app.settings_view());
            assert!(cut.is_empty(), "{shown} {size:?}: {cut:?}");
        }
    }
}

#[test]
fn a_tile_shows_its_widget_and_its_badge_adds_or_removes_it() {
    if desktop_test_child(
        "a_tile_shows_its_widget_and_its_badge_adds_or_removes_it",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let mut app = widgets_page();
    let size = LOOKS_SIZES[1];
    send_settings(&mut app, Message::Resized(size));
    let mut native = crate::native_test::Native::new(Size::new(size.width, size.height - 48.));
    let saved = |widget| Config::load().widget_selected(widget);
    let before = saved(Widget::Notes);
    let place = native.bounds(app.settings_view(), "widget-pick-notes");

    // The picture only shows the widget. Nothing is saved.
    native_click(&mut app, &mut native, "widget-pick-notes");
    assert_eq!(app.page, Page::Overview);
    assert_eq!(app.picked_widget, Some(Widget::Notes));
    assert_eq!(saved(Widget::Notes), before);
    native.bounds(app.settings_view(), "widget-shown-notes");
    assert!(
        native
            .try_bounds(app.settings_view(), "widgets-show-all")
            .is_none()
    );

    // The badge changes the desktop and leaves every tile where it was.
    native_click(&mut app, &mut native, "widget-toggle-notes");
    assert_eq!(saved(Widget::Notes), !before, "{}", app.status);
    assert_eq!(app.picked_widget, Some(Widget::Notes));
    let after = native.bounds(app.settings_view(), "widget-pick-notes");
    assert_eq!((after.x, after.width), (place.x, place.width));
    native_click(&mut app, &mut native, "settings-undo");
    assert_eq!(saved(Widget::Notes), before, "{}", app.status);

    // Another widget's badge keeps the one shown.
    let other = saved(Widget::Mixer);
    native_click(&mut app, &mut native, "widget-toggle-mixer");
    assert_eq!(saved(Widget::Mixer), !other);
    assert_eq!(app.picked_widget, Some(Widget::Notes));

    // Settings opens the widget's page, and Back returns to it here.
    native_click(&mut app, &mut native, "widget-open-notes");
    assert_eq!(app.page, Page::Notes);
    native_click(&mut app, &mut native, "settings-back");
    assert_eq!(app.page, Page::Overview);
    assert_eq!(app.picked_widget, Some(Widget::Notes));
    native_click(&mut app, &mut native, "widget-pane-back");
    assert_eq!(app.picked_widget, None);
    native.bounds(app.settings_view(), "widgets-show-all");
}

/// Widgets in the menu shows all widgets, also when one was picked before.
#[test]
fn widgets_in_the_menu_shows_all_widgets_again() {
    if desktop_test_child(
        "widgets_in_the_menu_shows_all_widgets_again",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let mut app = widgets_page();
    let size = LOOKS_SIZES[1];
    send_settings(&mut app, Message::Resized(size));
    let mut native = crate::native_test::Native::new(Size::new(size.width, size.height - 48.));
    for from in [Page::Home, Page::Overview] {
        native_click(&mut app, &mut native, "widget-pick-notes");
        native.bounds(app.settings_view(), "widget-shown-notes");
        if from != Page::Overview {
            send_settings(&mut app, Message::OpenRoot(from));
        }
        send_settings(&mut app, Message::OpenRoot(Page::Overview));
        native.bounds(app.settings_view(), "widgets-show-all");
    }
}

/// The picture, the switch and what the widget is doing stay in view on each
/// page while its settings scroll beside them.
#[test]
fn a_widget_page_keeps_its_picture_beside_its_settings_at_820() {
    widget_pages_keep_their_picture("a_widget_page_keeps_its_picture_beside_its_settings_at_820", 0);
}
#[test]
fn a_widget_page_keeps_its_picture_beside_its_settings_at_964() {
    widget_pages_keep_their_picture("a_widget_page_keeps_its_picture_beside_its_settings_at_964", 1);
}
#[test]
fn a_widget_page_keeps_its_picture_beside_its_settings_at_1020() {
    widget_pages_keep_their_picture("a_widget_page_keeps_its_picture_beside_its_settings_at_1020", 2);
}
fn widget_pages_keep_their_picture(test: &str, size: usize) {
    if desktop_test_child(
        test,
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let mut app = widgets_page();
    let size = LOOKS_SIZES[size];
    send_settings(&mut app, Message::Resized(size));
    let mut native = crate::native_test::Native::new(Size::new(size.width, size.height - 48.));
    for widget in Widget::ALL {
        let page = crate::settings::navigation::widget_page(widget);
        send_settings(&mut app, Message::Page(page));
        for on in [true, false] {
            if app.config.widget_selected(widget) != on {
                send_settings(&mut app, Message::Widget(widget, on));
            }
            let styles = match widget {
                Widget::Clock | Widget::Music if on => 4,
                _ => usize::from(on),
            };
            for (name, theme) in both_styles().into_iter().take(styles) {
                native.capture(
                    app.settings_view(),
                    &theme,
                    &format!("own-{}-{name}-{}", widget.key(), size_name(size)),
                );
            }
            let _ = native.render(app.settings_view(), &cosmic::Theme::dark());
            let view = || app.settings_view();
            let room = native.bounds(view(), "settings-viewport");
            let start = native.bounds(view(), "page-start");
            let side = native.bounds(view(), "widget-side");
            let state = native.bounds(view(), "widget-state");
            let scene = native.bounds(view(), "desktop-scene");
            assert!(
                side.y >= room.y && side.y + side.height <= room.y + room.height,
                "{widget:?} {on} {size:?}: {side:?} in {room:?}"
            );
            assert!(scene.x >= start.x + 340., "{widget:?} {size:?}: {scene:?}");
            assert!(state.y >= scene.y + scene.height, "{widget:?}: {state:?}");
            assert!(native.duplicate_ids(view()).is_empty(), "{widget:?}");
            let cut = native.overflowing_text(view());
            assert!(cut.is_empty(), "{widget:?} {on} {size:?}: {cut:?}");
            native.scroll(view(), "settings-content", 4000.);
            let scrolled = native.bounds(view(), "page-start").y < start.y;
            assert!(
                scrolled || start.height <= room.height,
                "{widget:?} {size:?} must reach its last settings"
            );
            let kept = native.bounds(view(), "widget-side");
            assert!(
                kept.y >= room.y && kept.y + kept.height <= room.y + room.height,
                "{widget:?} {size:?}: {kept:?} left {room:?}"
            );
            native.scroll(view(), "settings-content", 0.);
        }
    }
}
