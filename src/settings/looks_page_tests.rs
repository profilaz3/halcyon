/// The window sizes Looks has to fit without scrolling, title bar included.
const LOOKS_SIZES: [Size; 3] = [
    Size::new(820., 580.),
    Size::new(964., 536.),
    Size::new(1020., 774.),
];

/// Looks as it opens over a wallpaper of our own.
fn looks_page() -> Settings {
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let pictures = crate::desktop::wallpaper::bundled_dir(&store);
    install_starter_pictures(&pictures);
    let ocean = pictures.join("ocean.jpg");
    std::fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/wallpapers/ocean.jpg"),
        &ocean,
    )
    .unwrap();
    seed_wallpaper(&isolated_root(), ocean);
    looks_over_wallpaper()
}

/// Looks as it opens over the wallpaper the desktop has.
fn looks_over_wallpaper() -> Settings {
    Config::save_changes(serde_json::json!({"onboarded": true})).unwrap();
    let (mut app, task) = Settings::init(Core::default(), Page::Home);
    settle_settings(&mut app, task);
    app
}

fn both_styles() -> [(&'static str, cosmic::Theme); 4] {
    let [dark, light] = [cosmic::Theme::dark(), cosmic::Theme::light()];
    [
        ("softer-dark", window_style::softer(dark.cosmic())),
        ("softer-light", window_style::softer(light.cosmic())),
        ("cosmic-dark", dark),
        ("cosmic-light", light),
    ]
}

#[test]
fn looks_shows_every_choice_without_scrolling() {
    if desktop_test_child(
        "looks_shows_every_choice_without_scrolling",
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
        for tab in home_edit::Tab::ALL {
            send_settings(&mut app, Message::HomeEdit(home_edit::Input::Tab(tab)));
            for id in [
                "looks-accent",
                "looks-finish",
                "looks-see-through",
                "looks-schedule",
                "looks-appearance",
                "home",
            ] {
                let b = native.bounds(app.settings_view(), id);
                assert!(
                    b.y >= 0.
                        && b.y + b.height <= native.size.height
                        && b.x + b.width <= size.width,
                    "{id} on {tab:?} at {size:?}: {b:?}"
                );
            }
            assert!(
                native.duplicate_ids(app.settings_view()).is_empty(),
                "{tab:?}"
            );
            assert!(
                native.overflowing_text(app.settings_view()).is_empty(),
                "{tab:?} {size:?}"
            );
            for (name, theme) in both_styles() {
                native.capture(
                    app.settings_view(),
                    &theme,
                    &format!("looks-{}-{name}-{}", tab.key(), size_name(size)),
                );
            }
        }
    }
}

#[test]
fn a_look_applies_when_chosen_and_undo_brings_the_desktop_back() {
    if desktop_test_child(
        "a_look_applies_when_chosen_and_undo_brings_the_desktop_back",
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
    let mut native = crate::native_test::Native::new(Size::new(size.width, size.height - 48.));
    let before = Config::load();
    native_click(&mut app, &mut native, "appearance-look-sunwake");
    assert_eq!(app.page, Page::Home, "{}", app.status);
    let chosen = Config::load();
    assert_ne!(
        chosen.appearance,
        before.appearance,
        "{} · {:.900}",
        app.status,
        app.profiles.state_key()
    );
    assert_eq!(
        chosen.widget_positions, before.widget_positions,
        "the layout stays"
    );
    assert_eq!(app.look_in_use(), Some("sunwake"));
    // The desktop keeps its window style; a look never sets it.
    assert_eq!(chosen.window_style, before.window_style);
    native_click(&mut app, &mut native, "settings-undo");
    assert_eq!(Config::load().appearance, before.appearance);
    assert_ne!(app.look_in_use(), Some("sunwake"));

    // A widget style, then the settings beside the picture.
    send_settings(
        &mut app,
        Message::HomeEdit(home_edit::Input::Tab(home_edit::Tab::Styles)),
    );
    native_click(&mut app, &mut native, "appearance-look-theme-paper");
    assert_eq!(
        Config::load().appearance.family,
        Some(crate::desktop_theme::Family::Paper),
        "{}",
        app.status
    );
    let frosted = crate::materials::Kind::Frosted;
    send_settings(
        &mut app,
        Message::HomeEdit(home_edit::Input::Finish(Some(frosted))),
    );
    assert_eq!(
        Config::load().materials.widgets().map(|f| f.kind),
        Some(frosted)
    );
    send_settings(&mut app, Message::HomeEdit(home_edit::Input::Opacity(60)));
    send_settings(&mut app, Message::MaterialSave);
    assert_eq!(
        Config::load().materials.widgets().map(|f| f.opacity()),
        Some(60)
    );
    // A finish for the widgets alone is the one these controls change.
    let mut own = Config::load().materials;
    own.widgets = Some(crate::materials::Finish::new(crate::materials::Kind::Clear));
    Config::save_changes(serde_json::json!({"materials": own})).unwrap();
    send_settings(&mut app, Message::Tick);
    send_settings(
        &mut app,
        Message::HomeEdit(home_edit::Input::Finish(Some(frosted))),
    );
    assert_eq!(
        Config::load().materials.widgets().map(|f| f.kind),
        Some(frosted)
    );
}

/// A style can't take colors from a wallpaper that is gone. The first one
/// uses its own; one asked to follow the wallpaper says why it waits and
/// offers its own.
#[test]
fn a_widget_style_applies_when_the_wallpaper_is_gone() {
    if desktop_test_child(
        "a_widget_style_applies_when_the_wallpaper_is_gone",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    use crate::desktop_theme::Family;
    let root = isolated_root();
    let mut app = looks_page();
    let size = LOOKS_SIZES[0];
    send_settings(&mut app, Message::Resized(size));
    let mut native = crate::native_test::Native::new(Size::new(size.width, size.height - 48.));
    assert!(app.profiles.suggestion().is_some(), "Ocean has colors");
    // The picture goes while Halcyon knows its colors.
    seed_wallpaper(&root, root.join("gone.jpg"));
    send_settings(&mut app, Message::Page(Page::General));
    send_settings(&mut app, Message::OpenRoot(Page::Home));
    send_settings(
        &mut app,
        Message::HomeEdit(home_edit::Input::Tab(home_edit::Tab::Styles)),
    );
    native_click(&mut app, &mut native, "appearance-look-theme-paper");
    let config = Config::load();
    assert_eq!(config.appearance.family, Some(Family::Paper), "{}", app.status);
    assert!(!config.appearance.wallpaper_colors);
    let own = "profiles-own-color";
    assert!(native.try_bounds(app.settings_view(), own).is_none());

    // Following the wallpaper is an own choice, which another style keeps.
    let mut appearance = config.appearance;
    appearance.wallpaper_colors = true;
    appearance.color_policy = Some(crate::config::ColorPolicy::Wallpaper);
    Config::save_changes(serde_json::json!({"appearance": appearance})).unwrap();
    send_settings(&mut app, Message::Tick);
    native_click(&mut app, &mut native, "appearance-look-theme-glass");
    assert_eq!(Config::load().appearance.family, Some(Family::Paper));
    for (style, theme) in both_styles() {
        native.capture(
            app.settings_view(),
            &theme,
            &format!("looks-wallpaper-gone-{style}-{}", size_name(size)),
        );
    }
    let _ = native.render(app.settings_view(), &cosmic::Theme::dark());
    assert!(native.overflowing_text(app.settings_view()).is_empty());
    native_click(&mut app, &mut native, own);
    let config = Config::load();
    assert_eq!(config.appearance.family, Some(Family::Glass), "{}", app.status);
    assert!(!config.appearance.wallpaper_colors);
    assert!(native.try_bounds(app.settings_view(), own).is_none());
}

#[test]
fn window_style_changes_only_color_and_corners_and_can_be_undone() {
    if desktop_test_child(
        "window_style_changes_only_color_and_corners_and_can_be_undone",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    use crate::config::WindowStyle;
    let (mut app, task) = Settings::init(Core::default(), Page::General);
    settle_settings(&mut app, task);
    assert_eq!(app.config.window_style, WindowStyle::Softer);
    send_settings(&mut app, Message::WindowStyle(WindowStyle::Cosmic));
    assert_eq!(Config::load().window_style, WindowStyle::Cosmic);
    assert_eq!(
        window_style::current(&app.config),
        cosmic::theme::system_preference()
    );
    send_settings(&mut app, Message::UndoDesktop);
    assert_eq!(Config::load().window_style, WindowStyle::Softer);
    for system in [cosmic::Theme::dark(), cosmic::Theme::light()] {
        let softer = window_style::softer(system.cosmic());
        let (softer, system) = (softer.cosmic(), system.cosmic());
        assert_eq!(softer.is_dark, system.is_dark);
        assert_eq!(softer.accent.base, system.accent.base);
        assert_eq!(softer.spacing, system.spacing);
        assert!(softer.corner_radii.radius_s[0] > system.corner_radii.radius_s[0]);
        assert_ne!(softer.background(false).base, system.background(false).base);
        let window = softer.background(false);
        for (text, base) in [
            (window.on, window.base),
            (window.component.on, window.component.base),
        ] {
            assert!(
                crate::desktop_theme::contrast(text.into(), base.into()) > 7.,
                "{text:?} on {base:?}"
            );
        }
    }
    for contrast in [cosmic::Theme::dark_hc(), cosmic::Theme::light_hc()] {
        assert_eq!(
            window_style::softer(contrast.cosmic()).cosmic(),
            contrast.cosmic()
        );
    }
}

/// Pointing at one look after another fades the picture's wallpaper, and the
/// desktop's own comes back the same way. Reduced motion shows it at once.
#[test]
fn the_picture_fades_from_one_look_to_the_next() {
    if desktop_test_child(
        "the_picture_fades_from_one_look_to_the_next",
        DesktopEnv {
            app_config: true,
            fixture: true,
            icons: Icons::Shown,
            ..Default::default()
        },
    ) {
        return;
    }
    use cosmic::iced::Point;
    let size = LOOKS_SIZES[1];
    let mut app = looks_page();
    send_settings(&mut app, Message::Resized(size));
    let mut native = crate::native_test::Native::new(Size::new(size.width, size.height - 48.));
    let theme = cosmic::Theme::dark();
    app.system_animations = true;
    let place = native.bounds(app.settings_view(), "home-part-desktop-wallpaper");
    // A patch of wallpaper that no widget, bar or clock covers.
    let at = Point::new(place.x + place.width * 0.5, place.y + place.height * 0.35);
    // One frame as the window draws it: its redraw event, then the picture.
    let mut color = |app: &Settings| {
        use cosmic::iced::{Event, window};
        let redraw = window::Event::RedrawRequested(std::time::Instant::now());
        native.event(app.settings_view(), Event::Window(redraw), Point::ORIGIN);
        let frame = native.render(app.settings_view(), &theme);
        let pixel = (at.y as usize * size.width as usize + at.x as usize) * 4;
        [frame[pixel], frame[pixel + 1], frame[pixel + 2]].map(i32::from)
    };
    let far = |a: [i32; 3], b: [i32; 3]| (0..3).map(|i| (a[i] - b[i]).abs()).max().unwrap();
    let settled = |app: &Settings, color: &mut dyn FnMut(&Settings) -> [i32; 3]| {
        color(app);
        std::thread::sleep(std::time::Duration::from_millis(220));
        color(app)
    };
    let mut before = color(&app);
    for look in [Some("sunwake"), Some("eclipse"), None] {
        app.point_at_look(look);
        let first = color(&app);
        let after = settled(&app, &mut color);
        assert!(far(before, after) > 24, "{look:?}: {before:?} {after:?}");
        assert!(
            far(before, first) < far(before, after) / 2,
            "{look:?} jumped: {before:?} {first:?} {after:?}"
        );
        before = after;
    }
    app.system_reduce_motion = true;
    app.point_at_look(Some("sunwake"));
    let first = color(&app);
    assert_eq!(first, settled(&app, &mut color));
}
