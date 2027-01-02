
/// The picture and what belongs to it stay in view while the pictures to
/// choose from scroll beside them, on Wallpaper and on Weather effects.
#[test]
fn the_wallpaper_pages_keep_their_picture_in_view() {
    if desktop_test_child(
        "the_wallpaper_pages_keep_their_picture_in_view",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let mut app = looks_page();
    for size in LOOKS_SIZES {
        send_settings(&mut app, Message::Resized(size));
        let mut native = crate::native_test::Native::new(Size::new(size.width, size.height - 48.));
        for (page, name) in [
            (Page::DesktopWallpaper, "wallpaper"),
            (Page::WeatherEffects, "effects"),
        ] {
            send_settings(&mut app, Message::Page(page));
            drive_wallpaper(&mut app);
            for (style, theme) in both_styles() {
                native.capture(
                    app.settings_view(),
                    &theme,
                    &format!("{name}-page-{style}-{}", size_name(size)),
                );
            }
            let _ = native.render(app.settings_view(), &cosmic::Theme::dark());
            let view = || app.settings_view();
            let room = native.bounds(view(), "settings-viewport");
            let start = native.bounds(view(), "page-start");
            let side = native.bounds(view(), "wallpaper-side");
            let scene = native.bounds(view(), "desktop-scene");
            assert!(
                side.y >= room.y && side.y + side.height <= room.y + room.height,
                "{name} {size:?}: {side:?} in {room:?}"
            );
            assert!(scene.x >= start.x + 340., "{name} {size:?}: {scene:?}");
            assert!(native.duplicate_ids(view()).is_empty(), "{name}");
            let cut = native.overflowing_text(view());
            assert!(cut.is_empty(), "{name} {size:?}: {cut:?}");
            native.scroll(view(), "settings-content", 4000.);
            let kept = native.bounds(view(), "wallpaper-side");
            assert!(
                kept.y >= room.y && kept.y + kept.height <= room.y + room.height,
                "{name} {size:?}: {kept:?} left {room:?}"
            );
            native.scroll(view(), "settings-content", 0.);
        }
        // Enough pictures to compare before any scrolling: three rows of
        // them at the size the window opens at.
        send_settings(&mut app, Message::Page(Page::DesktopWallpaper));
        let room = native.bounds(app.settings_view(), "settings-viewport");
        let names = native.placed_text(app.settings_view());
        let whole = crate::desktop::wallpaper::BUNDLED
            .iter()
            .filter(|(_, title)| {
                names.iter().any(|(text, at)| {
                    text == title && at.y >= room.y && at.y + at.height <= room.y + room.height
                })
            })
            .count();
        assert!(whole >= 12, "{size:?}: only {whole} pictures in view");
    }
}

/// The pictures to choose from fill the room beside the picture: no column
/// wraps for want of a pixel. COSMIC draws its border inside the window, so a
/// page is two pixels narrower than the window says.
#[test]
fn wallpapers_fill_the_room_beside_the_picture() {
    if desktop_test_child(
        "wallpapers_fill_the_room_beside_the_picture",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let mut app = looks_page();
    send_settings(&mut app, Message::Page(Page::DesktopWallpaper));
    drive_wallpaper(&mut app);
    for width in [820., 900., 964., 1020., 1100., 1280.] {
        send_settings(&mut app, Message::Resized(Size::new(width, 774.)));
        let mut native = crate::native_test::Native::new(Size::new(width - 2., 724.));
        let side = native.bounds(app.settings_view(), "wallpaper-side");
        let names = native.placed_text(app.settings_view());
        // One of them has the app's name, which the sidebar shows too.
        let tiles: Vec<cosmic::iced::Rectangle> = names
            .into_iter()
            .filter(|(text, at)| {
                (app.sidebar_width()..side.x).contains(&at.x)
                    && crate::desktop::wallpaper::BUNDLED
                        .iter()
                        .any(|(_, title)| title == text)
            })
            .map(|(_, at)| at)
            .collect();
        let top = tiles.iter().map(|at| at.y).fold(f32::MAX, f32::min);
        let mut row: Vec<f32> = tiles
            .iter()
            .filter(|at| (at.y - top).abs() < 1.)
            .map(|at| at.x)
            .collect();
        row.sort_by(f32::total_cmp);
        let pitch = row[1] - row[0];
        let left = side.x - row[row.len() - 1] - pitch;
        assert!(
            left < pitch,
            "{width}: {} in a row, {left} px left for tiles of {pitch}",
            row.len()
        );
    }
}

/// A choice reaches the desktop as it is made, and Undo beside the title
/// takes it back.
#[test]
fn a_wallpaper_applies_from_its_page_and_undo_is_beside_the_title() {
    if desktop_test_child(
        "a_wallpaper_applies_from_its_page_and_undo_is_beside_the_title",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let mut app = looks_page();
    let size = LOOKS_SIZES[1];
    send_settings(&mut app, Message::Resized(size));
    send_settings(&mut app, Message::Page(Page::DesktopWallpaper));
    drive_wallpaper(&mut app);
    let mut native = crate::native_test::Native::new(Size::new(size.width, size.height - 48.));
    assert!(
        native
            .try_bounds(app.settings_view(), "settings-undo")
            .is_none()
    );
    let before = app.wallpaper.current().cloned();
    send_settings(
        &mut app,
        Message::Wallpaper(wallpaper::Message::Select(wallpaper::Pick::Bundled(
            "treeline".into(),
        ))),
    );
    drive_wallpaper(&mut app);
    assert_ne!(app.wallpaper.current().cloned(), before);
    let undo = native.bounds(app.settings_view(), "settings-undo");
    // The menu names the page too.
    let title = native
        .text_all(app.settings_view(), "Wallpaper")
        .into_iter()
        .find(|bounds| bounds.x > app.sidebar_width())
        .expect("the page has a title");
    assert!(
        (undo.center_y() - title.center_y()).abs() < 4.,
        "{undo:?} beside {title:?}"
    );
    native_click(&mut app, &mut native, "settings-undo");
    drive_wallpaper(&mut app);
    assert_eq!(app.wallpaper.current().cloned(), before);

    // Fit adds one line for the color around the picture, and the picker
    // under it only once it is asked for.
    native_click(&mut app, &mut native, "wallpaper-fit");
    drive_wallpaper(&mut app);
    let title = native.text_bounds(app.settings_view(), "Letterbox color");
    let color = native.bounds(app.settings_view(), "wallpaper-fit-color");
    assert!(
        (title.center_y() - color.center_y()).abs() < 4.,
        "{title:?} {color:?}"
    );
    assert!(native.text_all(app.settings_view(), "Black").is_empty());
    for (style, theme) in both_styles() {
        native.capture(
            app.settings_view(),
            &theme,
            &format!("wallpaper-letterbox-{style}"),
        );
    }
    native_click(&mut app, &mut native, "wallpaper-fit-color");
    native.text_bounds(app.settings_view(), "Palette background");
    assert!(native.duplicate_ids(app.settings_view()).is_empty());
}
