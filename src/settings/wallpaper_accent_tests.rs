#[test]
fn wallpaper_suggestions_distinguish_following_from_a_fixed_color() {
    use crate::desktop::wallpaper::{BgColor, BgEntry, BgSource, shared_key};
    use crate::native_test::Native;
    use cosmic::iced::{Event, mouse};
    if desktop_test_child(
        "wallpaper_suggestions_distinguish_following_from_a_fixed_color",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let original = raw_preferences();
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let path = store.user_path(&shared_key());
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let picture = isolated_root().join("bars.png");
    let pixels = ::image::RgbImage::from_fn(360, 180, |x, y| {
        let k = ((x + y / 2) / 90).min(3) as usize;
        ::image::Rgb([[8, 64, 134], [197, 93, 43], [39, 160, 130], [147, 37, 107]][k])
    });
    pixels.save(&picture).unwrap();
    for (w, h, source, n) in [
        (
            820.,
            600.,
            BgSource::Color(BgColor::Single([0.2, 0.4, 0.6])),
            1,
        ),
        (1280., 800., BgSource::Path(picture), 4),
        (820., 600., BgSource::Color(BgColor::Single([0.35; 3])), 0),
    ] {
        let entry = ron::to_string(&BgEntry::new("all", source)).unwrap();
        std::fs::write(&path, &entry).unwrap();
        let (mut app, initial) = Settings::init(Core::default(), Page::DesktopAppearance);
        settle_settings(&mut app, initial);
        send_settings(&mut app, Message::Resized(Size::new(w, h)));
        let mut native = Native::new(Size::new(w, h - 48.));
        let theme = if n == 1 {
            cosmic::Theme::light()
        } else {
            cosmic::Theme::dark()
        };
        if n == 4 {
            native.capture(app.settings_view(), &theme, "wallpaper-colors-entry");
        }
        native_click(&mut app, &mut native, "colors-accent");
        assert_eq!(app.page, Page::Themes);
        let hues = app.profiles.wallpaper_accents().to_vec();
        assert_eq!(hues.len(), n, "{hues:?}");
        assert_eq!(raw_preferences(), original);
        if n == 0 {
            assert!(
                native
                    .try_bounds(app.settings_view(), "theme-color-hue-0")
                    .is_none()
            );
            let hit = navigation::search("keep a wallpaper color")
                .into_iter()
                .next()
                .unwrap();
            assert_eq!(hit, navigation::KEEP_WALLPAPER_COLOR);
            send_settings(&mut app, Message::SearchResult(hit));
            let _ = native_reveal(&app, &mut native, hit.anchor());
            native.text_bounds(app.settings_view(), "Keep a wallpaper color");
            assert!(
                native
                    .try_bounds(app.settings_view(), "theme-color-hue-0")
                    .is_none()
            );
            assert_eq!(raw_preferences(), original);
            continue;
        }
        let id = "theme-color-hue-0";
        // Both the big and small window keep the desktop sample and the
        // palette tiles together. Neither bar link creates a third row.
        let scene = native_reveal(&app, &mut native, "desktop-scene");
        let palette = native.bounds(app.settings_view(), "preset-theme-deep-purple");
        let dock = native.bounds(app.settings_view(), "style-dock-layout");
        let panel = native.bounds(app.settings_view(), "style-panel-layout");
        assert!(scene.x + scene.width <= palette.x);
        assert!(palette.y + palette.height <= dock.y);
        assert!(
            dock.y - (scene.y + scene.height) < 90.,
            "{scene:?} to {dock:?}"
        );
        assert_eq!(dock.y, panel.y);
        assert!(dock.x + dock.width <= panel.x);
        let _ = native_reveal(&app, &mut native, "style-panel-layout");
        // The color palettes above the control are lazily drawn on the
        // first real redraw after scrolling into view.
        let redraw = Event::Window(cosmic::iced::window::Event::RedrawRequested(
            std::time::Instant::now(),
        ));
        for msg in native
            .event(app.settings_view(), redraw, cosmic::iced::Point::ORIGIN)
            .0
        {
            if matches!(msg, Message::GalleryVisible(_)) {
                send_settings(&mut app, msg);
            }
        }
        native.capture(
            app.settings_view(),
            &theme,
            &format!("theme-palette-layout-{n}"),
        );
        let _ = native_reveal(&app, &mut native, "appearance-mode");
        let _ = native_reveal(&app, &mut native, &format!("theme-color-hue-{}", n - 1));
        let rect = native_reveal(&app, &mut native, id);
        let cursor = rect.center();
        let outline = native.bounds(app.settings_view(), "appearance-accent");
        let title = native.text_bounds(app.settings_view(), "Accent color");
        let custom = native.bounds(app.settings_view(), "theme-color-custom");
        assert!(title.x >= outline.x + 8., "{title:?} inside {outline:?}");
        assert!(custom.x + custom.width <= outline.x + outline.width - 8.);
        assert!(custom.y + custom.height <= outline.y + outline.height - 4.);
        native.capture(
            app.settings_view(),
            &theme,
            &format!("wallpaper-accents-{n}"),
        );
        let normal = native.render(app.settings_view(), &theme);
        let hovered = native.render_hover(app.settings_view(), &theme, cursor);
        assert!(normal != hovered);
        native.event(
            app.settings_view(),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            cursor,
        );
        let pressed = native.render_hover(app.settings_view(), &theme, cursor);
        assert!(hovered != pressed, "a press has its own feedback");
        assert_eq!(native.bounds(app.settings_view(), id), rect);
        // Release outside the swatch. A canceled press must have no effect.
        let outside = cosmic::iced::Point::ORIGIN;
        for message in native
            .event(
                app.settings_view(),
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
                outside,
            )
            .0
        {
            send_settings(&mut app, message);
        }
        assert_eq!(raw_preferences(), original);
        native_click(&mut app, &mut native, id);
        assert_eq!(Config::load().appearance.accent, Some(hues[0]));
        assert!(!Config::load().appearance.wallpaper_colors);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), entry);
        native_click(&mut app, &mut native, "settings-undo");
        assert_eq!(raw_preferences(), original);
        native_click(&mut app, &mut native, "theme-color-wallpaper");
        assert!(Config::load().appearance.wallpaper_colors);
        native_click(&mut app, &mut native, "settings-undo");
        assert_eq!(raw_preferences(), original);
    }
}
