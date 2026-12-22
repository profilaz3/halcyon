// Included inside settings::tests to share the isolated desktop/native harness.

/// The Activity island on the fixture's panel, so the picture shows it.
fn seed_island(root: &std::path::Path) {
    seed(
        &root.join("cosmic-root/config/cosmic"),
        &[(
            "com.system76.CosmicPanel.Panel",
            "plugins_center",
            "Some([\"io.github.profilaz3.Halcyon.Activity\"])",
        )],
    );
}

const HOME_SIZES: [Size; 2] = [Size::new(820., 600.), Size::new(1280., 800.)];

fn home_themes() -> [(&'static str, cosmic::Theme); 2] {
    [
        ("light", cosmic::Theme::light()),
        ("dark", cosmic::Theme::dark()),
    ]
}

fn size_name(size: Size) -> String {
    format!("{}x{}", size.width as u32, size.height as u32)
}

/// Clicks the window point `at`, as a pointer would.
fn home_click_at(app: &mut Settings, native: &mut crate::native_test::Native, at: cosmic::iced::Point) {
    use cosmic::iced::{Event, mouse};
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
fn home_preview_continues_to_widgets_and_protects_saved_setup() {
    if desktop_test_child(
        "home_preview_continues_to_widgets_and_protects_saved_setup",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    install_starter_pictures(&crate::desktop::wallpaper::bundled_dir(&store));
    Config::save_changes(serde_json::json!({
        "onboarded": true, "enabled_widgets": ["clock"], "glance": {"enabled": false}
    }))
    .unwrap();
    let (mut app, initial) = Settings::init(Core::default(), Page::Home);
    settle_settings(&mut app, initial);
    let before = wizard::widgets::raw().unwrap();
    let mut native = crate::native_test::Native::new(Size::new(820., 552.));
    send_settings(&mut app, Message::Resized(HOME_SIZES[0]));
    send_settings(
        &mut app,
        Message::HomeEdit(home_edit::Input::Theme("sunwake")),
    );
    send_settings(
        &mut app,
        Message::HomeEdit(home_edit::Input::ChooseWidgets("folio")),
    );
    assert!(
        app.wizard.is_none(),
        "ignore a click from a different preview"
    );
    for size in HOME_SIZES {
        native.size = Size::new(size.width, size.height - 48.);
        send_settings(&mut app, Message::Resized(size));
        for key in [
            "home-choose-widgets",
            "home-review",
            "home-compare",
            "home-cancel",
        ] {
            let b = native.bounds(app.settings_view(), key);
            assert!(
                b.y >= 0. && b.y + b.height <= native.size.height,
                "{key} {b:?}"
            );
        }
        native.capture(
            app.settings_view(),
            &cosmic::Theme::dark(),
            &format!("home-setup-{}", size.width),
        );
    }
    native_click(&mut app, &mut native, "home-choose-widgets");
    let setup = app.wizard.as_ref().unwrap();
    assert_eq!(setup.look, Some("sunwake"));
    assert_eq!(setup.step, wizard::Step::Widgets);
    assert!(setup.keep_bars && !setup.widgets.signature);
    assert_eq!(setup.widgets.active(), [Widget::Clock]);
    assert_eq!(before, wizard::widgets::raw().unwrap());
    let setup_click = |app: &mut Settings, native: &mut crate::native_test::Native, key| {
        let point = native.bounds(app.settings_view(), key).center();
        assert!(cosmic::iced::Rectangle::with_size(native.size).contains(point));
        home_click_at(app, native, point);
    };
    setup_click(&mut app, &mut native, "wizard-back");
    assert_eq!(app.wizard.as_ref().unwrap().step, wizard::Step::Look);
    setup_click(&mut app, &mut native, "wizard-layout-match");
    setup_click(&mut app, &mut native, "wizard-next");
    setup_click(&mut app, &mut native, "wizard-leave-ask");
    setup_click(&mut app, &mut native, "wizard-keep");
    assert!(app.setup_kept && app.wizard.is_none());
    send_settings(
        &mut app,
        Message::HomeEdit(home_edit::Input::Theme("folio")),
    );
    native.text_bounds(app.settings_view(), "Resume setup");
    native_click(&mut app, &mut native, "home-choose-widgets");
    let saved = app.wizard.as_ref().unwrap();
    assert_eq!(saved.step, wizard::Step::Widgets);
    assert_eq!(saved.look, Some("sunwake"));
    assert!(saved.widgets.signature && saved.uses_cover_bars());
}

#[test]
fn search_previews_the_named_look_and_back_restores_the_previous_choice() {
    if desktop_test_child(
        "search_previews_the_named_look_and_back_restores_the_previous_choice",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let (mut app, task) = Settings::init(Core::default(), Page::Glance);
    settle_settings(&mut app, task);
    let original = std::fs::read(Config::path().unwrap()).unwrap();
    let mut native = crate::native_test::Native::new(HOME_SIZES[0]);
    send_settings(&mut app, Message::Resized(HOME_SIZES[0]));
    for id in crate::desktop::profiles::STARTER_THEMES {
        let query = id.replace('-', " ");
        send_settings(&mut app, Message::SearchSettings(query.clone()));
        native_send(&mut app, &mut native, Message::SearchFirst);
        assert_eq!(app.page, Page::Home);
        assert_eq!(app.home_edit.shown().map(|look| look.id), Some(id));
        let compare = native.bounds(app.settings_view(), "home-compare");
        let focused = native
            .focused(app.settings_view())
            .expect("comparison has focus");
        assert!(
            compare.contains(focused.center()),
            "{compare:?} {focused:?}"
        );
        for target in ["home-compare", "home-review", "home-cancel"] {
            let b = native.bounds(app.settings_view(), target);
            assert!(
                b.y >= 0. && b.y + b.height <= HOME_SIZES[0].height,
                "{target} {b:?}"
            );
        }
        send_settings(&mut app, Message::Back);
        assert_eq!(app.page, Page::Glance);
        assert_eq!(app.search_query, query);
        send_settings(&mut app, Message::Escape);
        assert!(app.home_edit.look.is_none());
    }
    // Searching again from Home should be reversible, even on the same page.
    send_settings(&mut app, Message::Page(Page::Home));
    for previous in [None, Some("racing-orange")] {
        if let Some(id) = previous {
            send_settings(&mut app, Message::HomeEdit(home_edit::Input::Theme(id)));
        }
        send_settings(&mut app, Message::SearchSettings("violet hour".into()));
        send_settings(&mut app, Message::SearchFirst);
        assert_eq!(app.home_edit.shown().unwrap().id, "violet-hour");
        send_settings(&mut app, Message::Back);
        assert_eq!(app.search_query, "violet hour");
        send_settings(&mut app, Message::Escape);
        assert_eq!(app.home_edit.shown().map(|look| look.id), previous);
    }
    send_settings(&mut app, Message::Escape);
    assert!(app.home_edit.look.is_none());
    assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), original);
}

fn install_starter_pictures(pictures: &std::path::Path) {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/wallpapers");
    std::fs::create_dir_all(pictures).unwrap();
    for id in crate::desktop::profiles::STARTER_THEMES {
        let profile = crate::desktop::profiles::preset(id).unwrap().profile;
        let stem = view::profiles::bundled_name(&profile).unwrap();
        let file = format!("{stem}.jpg");
        std::fs::copy(assets.join(&file), pictures.join(file)).unwrap();
    }
}

// Hover names each part. A single click opens it at either size.
#[test]
fn home_picture_picks_parts_and_opens_their_pages() {
    use crate::desktop::panels::PanelKind;
    let name = "home_picture_picks_parts_and_opens_their_pages";
    if desktop_test_child(
        name,
        DesktopEnv {
            app_config: true,
            fixture: true,
            icons: Icons::Shown,
            ..Default::default()
        },
    ) {
        return;
    }
    let root = isolated_root();
    seed_island(&root);
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let pictures = crate::desktop::wallpaper::bundled_dir(&store);
    assert!(pictures.starts_with(&root));
    install_starter_pictures(&pictures);
    let (mut app, task) = Settings::init(Core::default(), Page::Home);
    settle_settings(&mut app, task);
    for id in crate::desktop::profiles::STARTER_THEMES {
        assert!(!app.profiles.picture_missing(id), "{id}");
    }
    send_settings(&mut app, Message::DesktopEditor(desktop::Message::Refresh));
    // Effects on, so the picture shows them too.
    app.config.rain.enabled = true;
    send_settings(&mut app, Message::Page(Page::Home));
    assert_eq!(app.page, Page::Home);
    assert!(!app.sample_windows);
    send_settings(&mut app, Message::ToggleSampleWindows);
    for size in HOME_SIZES {
        send_settings(&mut app, Message::Service(Ok(ServiceState::default())));
        send_settings(&mut app, Message::Resized(size));
        let mut native = crate::native_test::Native::new(size);
        let tag = size_name(size);
        let start = native.bounds(app.settings_view(), "widgets-start");
        assert!(start.y >= 0. && start.y + start.height <= size.height);
        // Every part in the picture is on screen.
        for page in [
            Page::DesktopWallpaper,
            Page::DesktopPanel,
            Page::DesktopDock,
            Page::ActivityIsland,
            Page::DesktopWindows,
            Page::WeatherEffects,
        ] {
            let id = format!("home-part-{}", page.key());
            let b = native.bounds(app.settings_view(), &id);
            assert!(
                b.width > 4. && b.height > 4. && b.y + b.height <= size.height,
                "{tag} {id}: {b:?}"
            );
        }
        assert!(native.try_bounds(app.settings_view(), "home-panel-blend").is_none());
        assert!(native.try_bounds(app.settings_view(), "home-detail").is_none());
        for id in crate::desktop::profiles::STARTER_THEMES {
            let b = native_reveal(&app, &mut native, &format!("appearance-look-{id}"));
            assert!(
                b.width >= 96.
                    && b.height >= 44.
                    && b.x + b.width <= size.width
                    && b.y + b.height <= size.height,
                "{tag} {id}: {b:?}"
            );
        }
        for id in ["home-style", "home-material", "home-accent"] {
            let b = native_reveal(&app, &mut native, id);
            assert!(
                b.height >= 44. && b.x + b.width <= size.width && b.y + b.height <= size.height,
                "{tag} {id} must be reachable: {b:?}"
            );
        }
        native.scroll(app.settings_view(), "settings-content", 0.);
        for (theme_name, theme) in home_themes() {
            native.capture(
                app.settings_view(),
                &theme,
                &format!("home-{tag}-{theme_name}-none"),
            );
        }
        for part in [Page::DesktopPanel, Page::DesktopDock, Page::WeatherEffects, Page::ActivityIsland] {
            let bounds = native.bounds(app.settings_view(), &format!("home-part-{}", part.key()));
            let mut position = bounds.center();
            if part == Page::DesktopPanel { position.x = bounds.x + bounds.width * 0.12; }
            let (sent, _) = native.event(app.settings_view(), cosmic::iced::Event::Mouse(
                cosmic::iced::mouse::Event::CursorMoved { position }), position);
            for message in sent { send_settings(&mut app, message); }
            assert_eq!(app.home_part, Some(part), "{part:?} at {position:?}");
            assert_eq!(app.page, Page::Home);
            for (theme_name, theme) in home_themes() {
                native.capture(
                    app.settings_view(),
                    &theme,
                    &format!("home-{tag}-{theme_name}-{}", part.key()),
                );
            }
            app.home_part = None;
        }
    }

    let size = Size::new(1280., 800.);
    send_settings(&mut app, Message::Resized(size));
    let mut native = crate::native_test::Native::new(size);
    // One click opens the panel. Its middle
    // holds the island, so the click lands near its start.
    let panel = native_reveal(&app, &mut native, "home-part-desktop-panel");
    let start = cosmic::iced::Point::new(panel.x + panel.width * 0.1, panel.center_y());
    home_click_at(&mut app, &mut native, start);
    assert_eq!(app.page, Page::DesktopPanel);
    assert_eq!(app.desktop.selected, PanelKind::Panel);
    // Coming back starts with nothing picked.
    send_settings(&mut app, Message::Page(Page::Home));
    assert_eq!(app.home_part, None);
    for (id, target) in [("home-style", Page::Themes), ("home-material", Page::Appearance),
        ("home-accent", Page::Themes)] {
        native_click(&mut app, &mut native, id);
        assert_eq!(app.page, target);
        send_settings(&mut app, Message::Page(Page::Home));
    }
    native_click(&mut app, &mut native, "home-looks");
    assert_eq!(app.page, Page::DesktopProfiles);
    send_settings(&mut app, Message::Page(Page::Home));
    let clock = native.bounds(app.settings_view(), "home-part-widget-clock");
    // The sample window must leave the widget itself reachable.
    home_click_at(&mut app, &mut native, clock.center());
    assert_eq!(app.page, Page::Clock);
    send_settings(&mut app, Message::Back);
    assert_eq!(app.page, Page::Home);
    // Empty wallpaper picks Wallpaper.
    let picture = native.bounds(app.settings_view(), "home-part-desktop-wallpaper");
    home_click_at(
        &mut app,
        &mut native,
        cosmic::iced::Point::new(
            picture.x + picture.width * 0.3,
            picture.y + picture.height * 0.8,
        ),
    );
    assert_eq!(app.page, Page::DesktopWallpaper);
    // Specialized settings live in their respective directories.
    for size in HOME_SIZES {
        send_settings(&mut app, Message::Resized(size));
        let mut native = crate::native_test::Native::new(size);
        send_settings(&mut app, Message::Page(Page::AppearanceMenu));
        native_click(&mut app, &mut native, "appearance-looks");
        assert_eq!(app.page, Page::DesktopProfiles);
        send_settings(&mut app, Message::Back);
        assert_eq!(app.page, Page::AppearanceMenu);
        for (root, page) in [
            (Page::DesktopMenu, Page::DesktopMotion),
            (Page::DesktopMenu, Page::EdgeMenu),
            (Page::AppearanceMenu, Page::DesktopAppearance),
            (Page::AppearanceMenu, Page::Appearance),
            (Page::DesktopMenu, Page::DesktopDock),
        ] {
            send_settings(&mut app, Message::Page(root));
            if root == Page::AppearanceMenu {
                native_click(&mut app, &mut native, "visual-tab-more");
            }
            native_click(&mut app, &mut native, page.key());
            assert_eq!(app.page, page, "{size:?}");
            send_settings(&mut app, Message::Back);
            assert_eq!(app.page, root);
        }
    }

}

// Panel, Dock and Activity island: three sidebar entries, each opening on its
// own part. Captured in light and dark at both sizes, with the narrow rail.
#[test]
fn panel_dock_and_island_pages_open_from_the_sidebar() {
    use crate::desktop::panels::PanelKind;
    let name = "panel_dock_and_island_pages_open_from_the_sidebar";
    if desktop_test_child(
        name,
        DesktopEnv {
            app_config: true,
            fixture: true,
            icons: Icons::Shown,
            ..Default::default()
        },
    ) {
        return;
    }
    let root = isolated_root();
    seed_island(&root);
    let mut app = open_isolated_editor(&root);
    send_settings(&mut app, Message::DesktopEditor(desktop::Message::Refresh));
    for size in HOME_SIZES {
        send_settings(&mut app, Message::Resized(size));
        let mut native = crate::native_test::Native::new(size);
        let tag = size_name(size);
        for (page, kind) in [
            (Page::DesktopPanel, PanelKind::Panel),
            (Page::DesktopDock, PanelKind::Dock),
            (Page::ActivityIsland, PanelKind::Panel),
        ] {
            send_settings(&mut app, Message::Page(page));
            assert_eq!(app.page, page);
            assert_eq!(app.desktop.selected, kind, "{page:?}");
            if page == Page::ActivityIsland {
                // Its options moved here from the panel's contents.
                native_reveal(&app, &mut native, "activity-preference-style");
                native.bounds(app.settings_view(), "home-glance-activity-island");
            } else {
                // One bar per page: no switcher between them.
                let text = native.all_text(app.settings_view());
                assert!(
                    !text.iter().any(|t| t == "Dock and panel"),
                    "{page:?}: {text:?}"
                );
            }
            for (theme_name, theme) in home_themes() {
                native.capture(
                    app.settings_view(),
                    &theme,
                    &format!("page-{}-{tag}-{theme_name}", page.key()),
                );
            }
        }
    }
    // The narrow rail names every entry in short.
    send_settings(&mut app, Message::Resized(Size::new(820., 600.)));
    send_settings(&mut app, Message::Page(Page::Home));
    assert!(app.rail());
    let mut native = crate::native_test::Native::new(Size::new(820., 600.));
    let text = native.all_text(app.settings_view());
    for title in ["Home", "Widgets", "Appearance", "Desktop", "Settings"] {
        assert!(text.iter().any(|t| t == title), "{title}: {text:?}");
    }
    for (theme_name, theme) in home_themes() {
        native.capture(
            app.settings_view(),
            &theme,
            &format!("rail-820x600-{theme_name}"),
        );
    }
    // The panel's contents keep a row that leads to the island's page.
    send_settings(&mut app, Message::Page(Page::DesktopPanel));
    send_settings(
        &mut app,
        Message::ObjectTab(crate::settings::navigation::ObjectTab::Content),
    );
    native_click(&mut app, &mut native, "panel-open-island");
    assert_eq!(app.page, Page::ActivityIsland);
}
/// Where a press in a picture would take the user, if anywhere.
fn picture_destination(message: &Message) -> Option<Page> {
    match message {
        Message::Page(page) | Message::HomePart(page) => Some(*page),
        Message::OpenBar(kind) | Message::DesktopEditor(desktop::Message::Select(kind)) => {
            Some(Page::of_bar(*kind))
        }
        _ => None,
    }
}

/// One press and release at each point of a grid over the picture `id`
/// (the part inside the window), with what it sent and the pointer's shape
/// there. Nothing is applied.
fn sweep_picture(
    app: &Settings,
    native: &mut crate::native_test::Native,
    id: &str,
    step: f32,
) -> Vec<(
    cosmic::iced::Point,
    Vec<Message>,
    cosmic::iced::mouse::Interaction,
)> {
    use cosmic::iced::Point;
    let area = native.bounds(app.settings_view(), id);
    let top = area.y.max(0.);
    let bottom = (area.y + area.height).min(native.size.height);
    assert!(bottom - top > 40., "{id} is on screen: {area:?}");
    let mut points = Vec::new();
    let mut y = top + step / 2.;
    while y < bottom {
        let mut x = area.x + step / 2.;
        while x < area.x + area.width {
            points.push(Point::new(x, y));
            x += step;
        }
        y += step;
    }
    native.sweep_clicks(app.settings_view(), points)
}

/// Keyboard focus stops that sit inside the picture `id`.
fn picture_stops(
    app: &Settings,
    native: &mut crate::native_test::Native,
    id: &str,
) -> Vec<cosmic::iced::Rectangle> {
    let area = native.bounds(app.settings_view(), id);
    native
        .focus_stops(app.settings_view())
        .into_iter()
        .filter(|bounds| bounds.width > 0. && area.contains(bounds.center()))
        .collect()
}

/// On `page`, no press anywhere in its picture leads to another menu, and
/// the pointer only turns into a hand over parts that answer a press.
fn assert_picture_stays(
    app: &mut Settings,
    native: &mut crate::native_test::Native,
    page: Page,
    id: &str,
) -> Vec<Page> {
    use cosmic::iced::mouse::Interaction;
    send_settings(app, Message::Page(page));
    assert_eq!(app.page, page);
    // The widget library places the layout preview after the card grid.
    native_reveal(app, native, id);
    let mut own = Vec::new();
    for (at, sent, pointer) in sweep_picture(app, native, id, 14.) {
        for message in &sent {
            if let Some(to) = picture_destination(message) {
                assert!(
                    page.owns(to),
                    "{page:?}: a press at {at:?} in its preview opens {to:?}: {message:?}"
                );
                own.push(to);
            }
        }
        if pointer == Interaction::Pointer {
            assert!(
                !sent.is_empty(),
                "{page:?}: the pointer is a hand at {at:?} over a part that does nothing"
            );
        }
    }
    // A press anywhere in it leaves the page where it was.
    assert_eq!(app.page, page);
    own
}

// A page's preview is for the page's own thing. Parts another sidebar page
// edits (the wallpaper, bars, the window, the island, widgets) are drawn but
// take no press, hover, focus or button role; Home's picture still leads
// everywhere.
#[test]
fn previews_only_act_on_their_own_page() {
    use crate::desktop::panels::{Anchor, PanelKind};
    use cosmic::iced::{Event, Point, mouse};
    let name = "previews_only_act_on_their_own_page";
    if desktop_test_child(
        name,
        DesktopEnv {
            app_config: true,
            fixture: true,
            icons: Icons::Shown,
            ..Default::default()
        },
    ) {
        return;
    }
    let root = isolated_root();
    seed_island(&root);
    // A configured, running desktop offers the window toggle in Home's header.
    Config::save_changes(serde_json::json!({"onboarded": true})).unwrap();
    let mut app = open_isolated_editor(&root);
    send_settings(&mut app, Message::DesktopEditor(desktop::Message::Refresh));
    app.config.rain.enabled = true;
    let size = Size::new(1280., 800.);
    send_settings(&mut app, Message::Resized(size));
    let mut native = crate::native_test::Native::new(size);
    let theme = cosmic::Theme::dark();

    // The playground's local controls can be focused. It must never
    // navigate to other desktop pages or dispatch live applet actions.
    send_settings(&mut app, Message::Page(Page::DesktopWindows));
    assert!(
        native
            .try_bounds(app.settings_view(), "home-glance-desktop-windows")
            .is_none()
    );
    for page in [Page::ActivityIsland] {
        let id = format!("home-glance-{}", page.key());
        let own = assert_picture_stays(&mut app, &mut native, page, &id);
        assert!(
            own.is_empty(),
            "{page:?}: the glance leads nowhere: {own:?}"
        );
        assert!(
            !picture_stops(&app, &mut native, &id).is_empty(),
            "{page:?}: the sample transport takes keyboard focus"
        );
        for part in super::view::home_picture::PARTS {
            assert!(
                native
                    .try_bounds(
                        app.settings_view(),
                        &super::view::home_picture::part_id(part)
                    )
                    .is_none(),
                "{page:?}: {part:?} is not a focus stop"
            );
        }
        // Blank space beside the sample is not a control.
        let glance = native.bounds(app.settings_view(), &id);
        let at = Point::new(glance.x + glance.width * 0.12, glance.center_y());
        assert_eq!(
            native.pointer(app.settings_view(), at),
            mouse::Interaction::None
        );
        native.capture_hover(
            app.settings_view(),
            &theme,
            at,
            &format!("preview-scope-{}-hover-space", page.key()),
        );
    }

    // Sample windows are opt-in. Check the default has no invisible hit
    // target, then enable the window in both the scene and the Home map.
    send_settings(&mut app, Message::Page(Page::Home));
    send_settings(
        &mut app,
        Message::Service(Ok(ServiceState {
            running: true,
            ..Default::default()
        })),
    );
    let window_id = super::view::home_picture::part_id(Page::DesktopWindows);
    assert!(!app.sample_windows);
    assert!(native.try_bounds(app.settings_view(), &window_id).is_none());
    native_click(&mut app, &mut native, "theme-sample-windows");
    assert!(app.sample_windows);

    // Appearance: the sample window belongs to Fonts and icons, a root of
    // its own, so like the wallpaper, bars and widgets it is drawn only.
    let own = assert_picture_stays(&mut app, &mut native, Page::Themes, "desktop-scene");
    assert!(
        own.is_empty(),
        "nothing in Appearance's preview leads away: {own:?}"
    );
    assert!(
        picture_stops(&app, &mut native, "desktop-scene").is_empty(),
        "nothing in Appearance's preview takes focus"
    );
    assert!(
        native
            .try_bounds(app.settings_view(), "scene-part-window")
            .is_none(),
        "the sample window is not a button"
    );
    let scene = native.bounds(app.settings_view(), "desktop-scene");
    let window = scene.center();
    assert_eq!(
        native.pointer(app.settings_view(), window),
        mouse::Interaction::None,
        "no hand over the sample window"
    );
    let corner = Point::new(scene.x + scene.width * 0.08, scene.y + scene.height * 0.55);
    assert_eq!(
        native.pointer(app.settings_view(), corner),
        mouse::Interaction::None
    );
    native.capture_hover(
        app.settings_view(),
        &theme,
        corner,
        "preview-scope-themes-hover-wallpaper",
    );
    native.capture_hover(
        app.settings_view(),
        &theme,
        window,
        "preview-scope-themes-hover-window",
    );

    // Widgets: each widget opens its page; the wallpaper and bars don't.
    let own = assert_picture_stays(&mut app, &mut native, Page::Overview, "desktop-scene");
    assert!(
        own.iter().any(|page| page.sidebar() == Page::Overview),
        "widgets still open their pages: {own:?}"
    );
    let scene = native.bounds(app.settings_view(), "desktop-scene");
    let corner = Point::new(scene.x + scene.width * 0.5, scene.y + scene.height * 0.55);
    native.capture_hover(
        app.settings_view(),
        &theme,
        corner,
        "preview-scope-overview-hover-wallpaper",
    );
    native_click(&mut app, &mut native, "scene-widget-clock");
    assert_eq!(app.page, Page::Clock);

    // Panel: with the dock on the same edge the close-up shows it faintly;
    // it is the Dock page's, so here it is drawn only.
    for kind in [PanelKind::Dock, PanelKind::Panel] {
        send_settings(&mut app, Message::OpenBar(kind));
        send_settings(
            &mut app,
            Message::DesktopEditor(desktop::Message::Anchor(Anchor::Top)),
        );
    }
    assert_picture_stays(&mut app, &mut native, Page::DesktopPanel, "desktop-scene");
    assert_eq!(app.desktop.selected, PanelKind::Panel);
    assert_picture_stays(&mut app, &mut native, Page::DesktopDock, "desktop-scene");
    assert_eq!(app.desktop.selected, PanelKind::Dock);

    // Home is the map: its picture still picks and opens every part.
    send_settings(&mut app, Message::Page(Page::Home));
    let sweep = sweep_picture(&app, &mut native, "home-picture", 14.);
    let picks = |part: Page| {
        sweep
            .iter()
            .filter(|(_, sent, _)| {
                sent.iter()
                    .any(|message| matches!(message, Message::HomePart(to) if *to == part))
            })
            .map(|(at, _, _)| *at)
            .collect::<Vec<_>>()
    };
    for part in [
        Page::DesktopWallpaper,
        Page::DesktopPanel,
        Page::DesktopWindows,
        Page::ActivityIsland,
    ] {
        assert!(!picks(part).is_empty(), "Home picks {part:?}");
    }
    // A press on the wallpaper opens its page directly.
    let wallpaper = picks(Page::DesktopWallpaper)[0];
    {
        for event in [
            mouse::Event::CursorMoved {
                position: wallpaper,
            },
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            for message in native
                .event(app.settings_view(), Event::Mouse(event), wallpaper)
                .0
            {
                send_settings(&mut app, message);
            }
        }
    }
    assert_eq!(app.page, Page::DesktopWallpaper);
}

#[test]
fn signature_layout_is_a_reversible_opt_in_and_resets_on_discard() {
    use crate::desktop::profiles::{Domain, SIGNATURE};
    if desktop_test_child(
        "signature_layout_is_a_reversible_opt_in_and_resets_on_discard",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let root = isolated_root();
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let pictures = crate::desktop::wallpaper::bundled_dir(&store);
    assert!(pictures.starts_with(&root));
    install_starter_pictures(&pictures);
    // Someone trying a second look has both history and a pending draft.
    use crate::desktop::store::{RawValue, Source};
    use crate::desktop::{DesktopPatch, Owner};
    let key = dock_key("spacing");
    let mut patch = DesktopPatch::new();
    patch.set(
        key.clone(),
        store.read_user(&key).unwrap(),
        Some(RawValue::parse("9").unwrap()),
    );
    store
        .apply_action(
            &patch,
            None,
            Owner::DockPanel,
            "Dock spacing",
            Source::Manual,
        )
        .unwrap();
    let mut app = open_isolated_editor(&root);
    send_settings(&mut app, Message::Support(support::Message::Changed));
    assert_eq!(app.changes_today(), 1);
    let path = Config::path().unwrap();
    let before = std::fs::read(&path).unwrap();
    let desktop = fixture_files(&root.join("cosmic-root"));
    let layout = "setup-include-widgetlayout";
    for size in [HOME_SIZES[1], HOME_SIZES[0]] {
        send_settings(&mut app, Message::Resized(size));
        send_settings(&mut app, Message::Page(Page::AppearanceMenu));
        let mut frame = crate::native_test::Native::new(size);
        send_settings(&mut app, Message::TryPreset(SIGNATURE));
        assert_eq!(
            app.profiles.selection(),
            &profiles::Selection::Preset(SIGNATURE)
        );
        assert!(
            !app.profiles
                .selected_domains()
                .contains(&Domain::WidgetLayout)
        );
        assert!(app.profiles.profile().unwrap().widget_layout.is_none());
        frame.capture(
            app.settings_view(),
            &cosmic::Theme::dark(),
            &format!("signature-review-{}", size.width),
        );
        let b = frame.bounds(app.settings_view(), layout);
        assert!(
            b.x >= 0. && b.x + b.width <= size.width && b.y + b.height <= size.height,
            "{b:?} at {size:?}"
        );
        native_click(&mut app, &mut frame, layout);
        assert!(
            app.profiles
                .selected_domains()
                .contains(&Domain::WidgetLayout)
        );
        let plan = app.profiles.plan().unwrap();
        assert!(
            plan.blocking_reasons().is_empty(),
            "{:?}",
            plan.blocking_reasons()
        );
        let preview = app.profiles.preview().unwrap().config.as_ref().unwrap();
        assert!(preview.music.enabled && preview.notes.enabled && !preview.glance.enabled);
        assert_eq!(preview.enabled_widgets, ["devbox"]);
        assert!(preview.widget_positions.contains_key("notes"));
        let entry = frame.bounds(app.settings_view(), "nav-changes");
        let shows_count = frame
            .text_all(app.settings_view(), "1")
            .iter()
            .any(|rect| entry.contains(rect.center()));
        if size.width >= 960. {
            let pending = frame.text_bounds(app.settings_view(), "1 waiting");
            let title = frame.text_bounds(app.settings_view(), "Changes");
            assert!(entry.contains(pending.center()) && title.x + title.width < pending.x);
            assert!(!shows_count, "two numbers crowd the Changes label");
        } else {
            assert!(
                !shows_count,
                "only the waiting indicator belongs on the compact rail"
            );
        }
        frame.capture(
            app.settings_view(),
            &cosmic::Theme::dark(),
            &format!("signature-layout-{}", size.width),
        );
        native_click(&mut app, &mut frame, layout);
        assert!(
            !app.profiles
                .selected_domains()
                .contains(&Domain::WidgetLayout)
        );
        send_settings(&mut app, Message::UndoPreviewStep);
        assert!(
            app.profiles
                .selected_domains()
                .contains(&Domain::WidgetLayout)
        );
        send_settings(&mut app, Message::Back);
        assert_eq!(app.page, Page::AppearanceMenu);
        // Back keeps an unfinished draft. The same switch must still work
        // when the draft is resumed, even after refreshing the profile list.
        app.profiles.refresh();
        send_settings(&mut app, Message::TryPreset(SIGNATURE));
        assert!(
            app.profiles
                .selected_domains()
                .contains(&Domain::WidgetLayout)
        );
        native_click(&mut app, &mut frame, layout);
        assert!(
            !app.profiles
                .selected_domains()
                .contains(&Domain::WidgetLayout)
        );
        native_click(&mut app, &mut frame, layout);
        native_click(&mut app, &mut frame, "profiles-discard");
        assert!(
            !app.profiles
                .selected_domains()
                .contains(&Domain::WidgetLayout)
        );
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert!(fixture_files(&root.join("cosmic-root")) == desktop);
    }
}

#[test]
fn optional_layouts_can_be_previewed_and_removed_without_changing_the_desktop() {
    use crate::config::ClockAlignment;
    if desktop_test_child(
        "optional_layouts_can_be_previewed_and_removed_without_changing_the_desktop",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let root = isolated_root();
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let pictures = crate::desktop::wallpaper::bundled_dir(&store);
    assert!(pictures.starts_with(&root));
    install_starter_pictures(&pictures);
    Config::save_changes(serde_json::json!({
        "clock":{"alignment":"right","center_vertically":false,"show_date":false},
        "widget_positions":{"clock":[0.22,0.73]},
        "enabled_widgets":["weather","clock"],
        "glance":{"enabled":false,"initialized":true}
    }))
    .unwrap();
    let mut app = open_isolated_editor(&root);
    let path = Config::path().unwrap();
    let before = std::fs::read(&path).unwrap();
    let desktop = fixture_files(&root.join("cosmic-root"));
    for size in [Size::new(820., 552.), HOME_SIZES[1]] {
        let mut frame = crate::native_test::Native::new(size);
        send_settings(&mut app, Message::Resized(size));
        for id in ["sunwake", "folio", "b-side", "treeline", "eclipse"] {
            send_settings(&mut app, Message::Page(Page::AppearanceMenu));
            send_settings(&mut app, Message::TryPreset(id));
            let arrangement = profiles::signature::Arrangement::for_theme(id).unwrap();
            assert_eq!(app.profiles.arrangement(), Some(arrangement));
            assert!(!app.profiles.signature_selected());
            let original = app.profiles.profile().unwrap().widget_style.clone();
            let control = "setup-include-widgetlayout";
            let b = frame.bounds(app.settings_view(), control);
            assert!(
                b.x >= 0. && b.x + b.width <= size.width && b.y + b.height <= size.height,
                "{id} {b:?}"
            );
            native_click(&mut app, &mut frame, control);
            assert!(app.profiles.signature_selected(), "{id}");
            assert!(
                app.profiles.plan().unwrap().blocking_reasons().is_empty(),
                "{id}"
            );
            let cfg = app.profiles.preview().unwrap().config.as_ref().unwrap();
            for w in Widget::ALL {
                assert_eq!(
                    cfg.widget_selected(w),
                    arrangement.widgets().contains(&w),
                    "{id} {w:?}"
                );
            }
            assert_eq!(
                cfg.clock.alignment,
                match id {
                    "sunwake" | "eclipse" => ClockAlignment::Left,
                    _ => ClockAlignment::Right,
                }
            );
            assert!(!cfg.clock.show_date);
            assert_eq!(
                cfg.clock.center_vertically,
                matches!(id, "sunwake" | "b-side" | "eclipse")
            );
            frame.capture(
                app.settings_view(),
                &cosmic::Theme::dark(),
                &format!("review-{id}-{}", size.width),
            );
            native_click(&mut app, &mut frame, control);
            assert!(!app.profiles.signature_selected());
            assert_eq!(app.profiles.profile().unwrap().widget_style, original);
            let cfg = app.profiles.preview().unwrap().config.as_ref().unwrap();
            assert_eq!(cfg.widget_positions, app.config.widget_positions);
            assert_eq!(cfg.clock.alignment, ClockAlignment::Right);
            assert!(!cfg.clock.center_vertically);
            send_settings(&mut app, Message::Back);
            assert_eq!(std::fs::read(&path).unwrap(), before);
            assert!(fixture_files(&root.join("cosmic-root")) == desktop);
        }
    }
}

#[test]
fn appearance_previews_a_desktop_theme_without_applying_or_losing_the_way_back() {
    let name = "appearance_previews_a_desktop_theme_without_applying_or_losing_the_way_back";
    if desktop_test_child(
        name,
        DesktopEnv {
            app_config: true,
            fixture: true,
            icons: Icons::Shown,
            ..Default::default()
        },
    ) {
        return;
    }
    let root = isolated_root();
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let pictures = crate::desktop::wallpaper::bundled_dir(&store);
    assert!(pictures.starts_with(&root));
    install_starter_pictures(&pictures);
    let mut app = open_isolated_editor(&root);
    send_settings(&mut app, Message::Page(Page::AppearanceMenu));
    let desktop = root.join("cosmic-root");
    let before = fixture_files(&desktop);
    let config = std::fs::read(Config::path().unwrap()).unwrap();
    for size in [
        Size::new(820., 552.),
        HOME_SIZES[0],
        Size::new(1160., 600.),
        HOME_SIZES[1],
        Size::new(1540., 900.),
    ] {
        send_settings(&mut app, Message::Resized(size));
        let mut frame = crate::native_test::Native::new(size);
        for (label, theme) in home_themes() {
            frame.capture(
                app.settings_view(),
                &theme,
                &format!("appearance-themes-{}-{label}", size_name(size)),
            );
        }
        for id in [
            "visual-tab-wallpaper",
            "studio-preview",
            "visual-style-soft",
            "appearance-looks",
        ] {
            let b = frame.bounds(app.settings_view(), id);
            assert!(
                b.y + b.height <= size.height && b.x + b.width <= size.width,
                "{id} {b:?} at {size:?}"
            );
        }
    }
    let mut frame = crate::native_test::Native::new(HOME_SIZES[0]);
    send_settings(&mut app, Message::Resized(HOME_SIZES[0]));
    native_click(&mut app, &mut frame, "appearance-looks");
    native_click(&mut app, &mut frame, "preset-sunwake");
    assert_eq!(app.page, Page::DesktopProfiles);
    assert_eq!(
        app.profiles.selection(),
        &profiles::Selection::Preset("sunwake")
    );
    assert!(frame.text_all(app.settings_view(), "Notes.txt").is_empty());
    assert!(
        frame
            .try_bounds(app.settings_view(), "looks-sample-windows")
            .is_none()
    );
    native_click(&mut app, &mut frame, "theme-sample-windows");
    frame.bounds(app.settings_view(), "looks-sample-windows");
    native_click(&mut app, &mut frame, "setup-show-current");
    frame.bounds(app.settings_view(), "looks-sample-windows");
    assert!(frame.text_all(app.settings_view(), "Notes.txt").is_empty());
    native_click(&mut app, &mut frame, "theme-sample-windows");
    assert!(
        frame
            .try_bounds(app.settings_view(), "looks-sample-windows")
            .is_none()
    );
    assert!(
        fixture_files(&desktop) == before,
        "Preview changed the desktop"
    );
    assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), config);
    send_settings(&mut app, Message::Back);
    assert_eq!(app.page, Page::AppearanceMenu);
}

#[test]
fn fonts_and_icons_opens_from_appearance_and_search() {
    let name = "fonts_and_icons_opens_from_appearance_and_search";
    if desktop_test_child(
        name,
        DesktopEnv {
            app_config: true,
            fixture: true,
            icons: Icons::Shown,
            ..Default::default()
        },
    ) {
        return;
    }
    let roots: Vec<Page> = Page::SIDEBAR
        .iter()
        .flat_map(|(_, pages)| pages.iter().copied())
        .collect();
    assert!(!roots.contains(&Page::DesktopAppearance));
    assert!(roots.contains(&Page::AppearanceMenu));
    assert_eq!(Page::DesktopAppearance.parent(), Some(Page::AppearanceMenu));
    // One record still covers the system appearance draft.
    assert_eq!(
        Page::DesktopAppearance.undo_group(),
        Page::Themes.undo_group()
    );

    let root = isolated_root();
    let mut app = open_isolated_editor(&root);
    let size = Size::new(1280., 800.);
    send_settings(&mut app, Message::Resized(size));
    send_settings(&mut app, Message::Page(Page::Home));
    let mut native = crate::native_test::Native::new(size);
    let theme = cosmic::Theme::dark();

    native_click(&mut app, &mut native, "nav-appearance-menu");
    for size in HOME_SIZES {
        send_settings(&mut app, Message::Resized(size));
        let mut frame = crate::native_test::Native::new(size);
        native_click(&mut app, &mut frame, "visual-tab-more");
        let tabs = frame.bounds(app.settings_view(), "visual-tabs");
        let first = frame.bounds(app.settings_view(), Page::Appearance.key());
        let wallpaper = frame.bounds(app.settings_view(), Page::DesktopWallpaper.key());
        assert!(first.y > tabs.y + tabs.height && wallpaper.y > first.y);
        let name = if app.rail() {
            "appearance-directory-compact"
        } else {
            "appearance-directory"
        };
        frame.capture(app.settings_view(), &theme, name);
    }
    native_click(&mut app, &mut native, "desktop-appearance");
    assert_eq!(app.page, Page::DesktopAppearance);
    native.capture(app.settings_view(), &theme, "appearance-type");
    native_click(&mut app, &mut native, "colors-accent");
    assert_eq!(app.page, Page::Themes);
    assert_eq!(app.search_selected.map(|hit| hit.anchor()), Some("appearance-accent"));
    send_settings(&mut app, Message::Back);
    assert_eq!(app.page, Page::DesktopAppearance);
    assert_eq!(
        app.nav_model.active_data::<Page>(),
        Some(&Page::AppearanceMenu)
    );
    send_settings(&mut app, Message::Back);
    assert_eq!(app.page, Page::AppearanceMenu);

    // Both the editor and submenu lead to the shared material settings.
    native_click(&mut app, &mut native, "visual-tab-more");
    native_click(&mut app, &mut native, Page::Appearance.key());
    assert_eq!(app.page, Page::Appearance);
    let original = app.config.clone();
    app.config.enabled_widgets = vec!["weather".into(), "calendar".into(), "clock".into()];
    app.config.rain.finishes.set_individual(Widget::Weather, Some(crate::rain::Glass::default()));
    let id = app.config.rain.finishes.insert("Morning", None, 50).unwrap();
    app.config.rain.finishes.links.insert(Widget::Calendar, id);
    app.config.rain.enabled = true;
    app.config.rain.effect = crate::rain::Effect::Lens;
    let description = native.all_text(app.settings_view()).join(" ");
    assert!(description.contains("Shared by Clock") && description.contains("Separate finishes on")
        && description.contains("Weather") && description.contains("Calendar"), "{description}");
    native.capture(app.settings_view(), &theme, "appearance-inheritance");
    app.config = original;
    send_settings(&mut app, Message::Page(Page::DesktopProfiles));
    send_settings(&mut app, Message::ExpandSidebarMenu(Page::AppearanceMenu));
    assert!(native.try_bounds(app.settings_view(), "submenu-desktop-profiles").is_none());
    native_click(&mut app, &mut native, "submenu-appearance");
    assert_eq!(app.page, Page::Appearance);
    send_settings(&mut app, Message::Back);
    assert_eq!(app.page, Page::DesktopProfiles);

    // Search for icons or fonts lands on it, with its entry lit.
    for query in ["icons", "font", "fonts"] {
        let hit = super::navigation::search(query)[0];
        assert_eq!(hit.page, Page::DesktopAppearance, "{query}: {hit:?}");
        // The breadcrumb names its location in the sidebar.
        assert!(
            hit.crumb().contains("Appearance"),
            "{query}: {}",
            hit.crumb()
        );
        send_settings(&mut app, Message::Page(Page::Home));
        send_settings(&mut app, Message::SearchResult(hit));
        assert_eq!(app.page, Page::DesktopAppearance, "{query}");
        assert_eq!(
            app.nav_model.active_data::<Page>(),
            Some(&Page::AppearanceMenu),
            "{query}"
        );
    }

    // Its Icons section leads to Icons on the desktop, and Back returns.
    send_settings(&mut app, Message::Page(Page::DesktopAppearance));
    native_click(&mut app, &mut native, "appearance-open-desktop-icons");
    assert_eq!(app.page, Page::DesktopIcons);
    send_settings(&mut app, Message::Back);
    assert_eq!(app.page, Page::DesktopAppearance);
}

// A saved file with a value this version can't use: Settings opens with
// the rest of it, says what was set aside, and saving still works.
#[test]
fn home_notes_settings_that_were_set_aside_and_saves_still_work() {
    let name = "home_notes_settings_that_were_set_aside_and_saves_still_work";
    if desktop_test_child(
        name,
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let root = isolated_root();
    let path = crate::config::Config::path().unwrap();
    std::fs::write(
        &path,
        serde_json::json!({
            "theme": "amber",
            "onboarded": true,
            "edge_menu": {"style": "carousel", "delay_ms": 5000}
        })
        .to_string(),
    )
    .unwrap();
    let mut app = open_isolated_editor(&root);
    assert_eq!(app.config.theme, "amber");
    assert_eq!(app.config.repaired.len(), 2);
    send_settings(&mut app, Message::Page(Page::Home));
    let mut native = crate::native_test::Native::new(Size::new(1280., 800.));
    assert!(
        native
            .try_bounds(app.settings_view(), "settings-ignored")
            .is_some()
    );
    send_settings(&mut app, Message::ClockFormat(false));
    assert!(!app.error, "{}", app.status);
    assert!(!app.config.clock.format_24h);
    let raw: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(raw["clock"]["format_24h"], false);
    assert_eq!(raw["theme"], "amber");
}

#[test]
fn project_command_settings_validate_save_and_restore_files() {
    if desktop_test_child(
        "project_command_settings_validate_save_and_restore_files",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let (mut app, _) = Settings::init(Core::default(), Page::Projects);
    use crate::project_command::FILES;
    let editor = crate::project_command::Launcher {
        name: "VS Code",
        command: "code {path}",
        icon: "accessories-text-editor-symbolic",
    };
    app.project_launchers.set(vec![FILES, editor]).unwrap();
    assert!(!app.config.project_resume_enabled);
    let _ = app.update(Message::ProjectResumeEnabled(true));
    let _ = app.update(Message::ProjectResumeEditor(editor.command.into()));
    assert!(Config::load().project_resume_enabled);
    assert_eq!(Config::load().project_resume_editor, editor.command);
    assert!(Config::load().project_open_command.is_empty());
    let _ = app.update(Message::ProjectResumeEnabled(false));
    assert!(!Config::load().project_resume_enabled);
    assert_eq!(Config::load().project_resume_editor, editor.command);

    let size = Size::new(1000., 1600.);
    send_settings(&mut app, Message::Resized(size));
    let mut native = crate::native_test::Native::new(size);
    assert!(
        native
            .try_bounds(app.settings_view(), "project-open-command")
            .is_none()
    );
    let choice = native
        .bounds(app.settings_view(), "project-choice-VS Code")
        .center();
    home_click_at(&mut app, &mut native, choice);
    assert_eq!(Config::load().project_open_command, "code {path}");
    native_send(&mut app, &mut native, Message::ChooseProjectLauncher(None));
    let input = native.bounds(app.settings_view(), "project-open-command");
    assert!(
        native
            .focused(app.settings_view())
            .is_some_and(|r| r.intersects(&input))
    );
    let _ = app.update(Message::ProjectCommandInput("code 'unfinished".into()));
    let _ = app.update(Message::SaveProjectCommand);
    assert_eq!(Config::load().project_open_command, "code {path}");
    native_send(&mut app, &mut native, Message::CancelProjectCommand);
    let custom = native.bounds(app.settings_view(), "project-choice-Custom command");
    assert!(
        native
            .focused(app.settings_view())
            .is_some_and(|r| r.intersects(&custom))
    );
    assert!(app.project_command_input.is_none());
    let _ = app.update(Message::ChooseProjectLauncher(None));
    let _ = app.update(Message::ProjectCommandInput(String::new()));
    let _ = app.update(Message::SaveProjectCommand);
    assert_eq!(Config::load().project_open_command, "code {path}");
    let _ = app.update(Message::ProjectCommandInput("my-editor {path}".into()));
    let _ = app.update(Message::SaveProjectCommand);
    assert_eq!(Config::load().project_open_command, "my-editor {path}");
    assert!(
        native
            .try_bounds(app.settings_view(), "project-open-command")
            .is_some()
    );
    let _ = app.update(Message::ChooseProjectLauncher(Some(FILES)));
    assert!(Config::load().project_open_command.is_empty());
    let mut many = vec![FILES, editor];
    for (name, command) in [
        ("Zed", "zed {path}"),
        ("Cursor", "cursor {path}"),
        ("Sublime Text", "subl {path}"),
        ("Terminal", "cosmic-term --working-directory {path}"),
    ] {
        many.push(crate::project_command::Launcher {
            name,
            command,
            ..editor
        });
    }
    app.project_launchers.take();
    app.project_launchers.set(many).unwrap();
    assert!(
        native
            .try_bounds(app.settings_view(), "project-choice-Zed")
            .is_none()
    );
    let more = native
        .bounds(app.settings_view(), "project-more-launchers")
        .center();
    home_click_at(&mut app, &mut native, more);
    let zed = native
        .bounds(app.settings_view(), "project-choice-Zed")
        .center();
    home_click_at(&mut app, &mut native, zed);
    assert_eq!(Config::load().project_open_command, "zed {path}");
    let fewer = native
        .bounds(app.settings_view(), "project-more-launchers")
        .center();
    home_click_at(&mut app, &mut native, fewer);
    assert!(
        native
            .try_bounds(app.settings_view(), "project-choice-Cursor")
            .is_none()
    );
    let saved = native.bounds(app.settings_view(), "project-choice-Zed");
    assert!(native.focus_stops(app.settings_view()).contains(&saved));
}

#[test]
fn per_project_apps_keep_independent_choices_and_reset_to_the_current_default() {
    use crate::data::ProjectIdentity;
    use crate::project_command::{FILES, Launcher};
    if desktop_test_child(
        "per_project_apps_keep_independent_choices_and_reset_to_the_current_default",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let code = Launcher {
        name: "VS Code",
        command: "code {path}",
        icon: "accessories-text-editor-symbolic",
    };
    let lazygit = Launcher {
        name: "Lazygit",
        command: "x-terminal-emulator -e lazygit",
        icon: "utilities-terminal-symbolic",
    };
    Config::save_changes(serde_json::json!({
        "project_roots": ["/work"],
        "enabled_widgets": ["projects"],
        "project_open_command": code.command,
        "onboarded": true,
    }))
    .unwrap();
    let (mut app, _) = Settings::init(Core::default(), Page::Projects);
    app.project_launchers
        .set(vec![FILES, code, lazygit])
        .unwrap();
    let size = Size::new(820., 600.);
    send_settings(&mut app, Message::Resized(size));
    let mut native = crate::native_test::Native::new(size);
    let start = |app: &mut Settings| {
        let _ = app.update(Message::BrowseProjectApps);
        app.project_apps.as_ref().unwrap().request
    };
    let old = start(&mut app);
    send_settings(&mut app, Message::ProjectAppsBack);
    let request = start(&mut app);
    send_settings(
        &mut app,
        Message::ProjectAppsFound(old, Err("stale".into())),
    );
    assert!(app.project_apps.as_ref().unwrap().loading);
    let mut projects: Vec<_> = [
        "team/Atlas",
        "personal/Atlas",
        "Beacon",
        "Garden",
        "Orion",
        "Studio",
    ]
    .into_iter()
    .map(|name| ProjectIdentity {
        title: name.split('/').next_back().unwrap().into(),
        repository_id: format!("/work/{name}/.git"),
        path: format!("/work/{name}"),
    })
    .collect();
    projects.push(ProjectIdentity {
        path: "/branch".into(),
        ..projects[0].clone()
    });
    native_send(
        &mut app,
        &mut native,
        Message::ProjectAppsFound(request, Ok(projects)),
    );
    assert_eq!(app.project_apps.as_ref().unwrap().projects.len(), 6);
    let search = native.bounds(app.settings_view(), "project-app-filter");
    assert!(
        native
            .focused(app.settings_view())
            .is_some_and(|rect| rect.intersects(&search))
    );
    let team = "/work/team/Atlas/.git";
    let personal = "/work/personal/Atlas/.git";
    let first = format!("project-app-{team}");
    let second = format!("project-app-{personal}");
    send_settings(&mut app, Message::FilterProjectApps("TEAM".into()));
    assert!(native.try_bounds(app.settings_view(), &second).is_none());
    use cosmic::iced::{Event, keyboard};
    let enter = Event::Keyboard(keyboard::Event::KeyPressed {
        key: keyboard::Key::Named(keyboard::key::Named::Enter),
        modified_key: keyboard::Key::Named(keyboard::key::Named::Enter),
        physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Enter),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
        text: None,
        repeat: false,
    });
    for message in native.event(app.settings_view(), enter, search.center()).0 {
        native_send(&mut app, &mut native, message);
    }
    assert_eq!(app.selected_project(), Some(team));
    native_click(&mut app, &mut native, "project-choice-Lazygit");
    assert_eq!(Config::load().project_command(team), lazygit.command);
    assert_eq!(Config::load().project_command(personal), code.command);
    native_reveal(&app, &mut native, "project-open-with");
    native.capture(
        app.settings_view(),
        &cosmic::Theme::dark(),
        "project-app-choice",
    );
    native_click(&mut app, &mut native, "project-list-back");
    assert_eq!(app.project_apps.as_ref().unwrap().filter, "TEAM");
    send_settings(&mut app, Message::FilterProjectApps(String::new()));
    native_click(&mut app, &mut native, &second);
    native_click(&mut app, &mut native, "project-choice-File manager");
    assert_eq!(Config::load().project_command(personal), "");
    send_settings(&mut app, Message::ChooseProjectLauncher(None));
    send_settings(&mut app, Message::ProjectCommandInput("broken '".into()));
    send_settings(&mut app, Message::SaveProjectCommand);
    assert_eq!(Config::load().project_command(personal), "");
    let _ = app.escape();
    assert!(app.project_command_input.is_none());
    assert_eq!(app.selected_project(), Some(personal));
    native_send(&mut app, &mut native, Message::ProjectAppsBack);
    native_reveal(&app, &mut native, "project-app-filter");
    native.capture(
        app.settings_view(),
        &cosmic::Theme::dark(),
        "project-app-list",
    );
    native_click(&mut app, &mut native, "project-apps-done");
    send_settings(&mut app, Message::ChooseProjectLauncher(None));
    send_settings(
        &mut app,
        Message::ProjectCommandInput("my-editor {path}".into()),
    );
    send_settings(&mut app, Message::SaveProjectCommand);
    assert_eq!(Config::load().project_command(personal), "");
    assert_eq!(Config::load().project_command(team), lazygit.command);
    // Disconnected projects can still be reset without a successful scan.
    let request = start(&mut app);
    send_settings(
        &mut app,
        Message::ProjectAppsFound(request, Err("offline".into())),
    );
    native_click(&mut app, &mut native, &first);
    native_click(&mut app, &mut native, "project-use-default");
    let prefs = Config::load();
    assert!(!prefs.project_open_commands.contains_key(team));
    assert_eq!(prefs.project_command(team), "my-editor {path}");
    assert_eq!(prefs.project_command(personal), "");
    app.undo_preferences();
    assert_eq!(Config::load().project_command(team), lazygit.command);
    send_settings(&mut app, Message::ChooseProjectLauncher(None));
    send_settings(
        &mut app,
        Message::ProjectCommandInput("zed --new {path}".into()),
    );
    send_settings(&mut app, Message::SaveProjectCommand);
    assert_eq!(Config::load().project_command(team), "zed --new {path}");
    assert_eq!(Config::load().project_open_command, "my-editor {path}");
    let _ = app.escape();
    assert!(app.selected_project().is_none());
    let _ = app.escape();
    assert!(app.project_apps.is_none());
}

#[test]
fn sidebar_submenus_open_real_destinations_and_fit_compact_settings() {
    let name = "sidebar_submenus_open_real_destinations_and_fit_compact_settings";
    if desktop_test_child(
        name,
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    fn pick(app: &mut Settings, native: &mut crate::native_test::Native, id: &str) {
        native.operate(
            app.settings_view(),
            Box::new(navigation::Reveal::target(id)),
        );
        let at = native.bounds(app.settings_view(), id).center();
        assert!(at.y >= 0. && at.y < native.size.height, "{id}: {at:?}");
        use cosmic::iced::{Event, mouse};
        for e in [
            mouse::Event::CursorMoved { position: at },
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            for msg in native.event(app.settings_view(), Event::Mouse(e), at).0 {
                native_send(app, native, msg);
            }
        }
    }

    for size in HOME_SIZES {
        let (mut app, _) = Settings::init(Core::default(), Page::Home);
        send_settings(&mut app, Message::Resized(size));
        let compact = app.rail();
        let mut native = crate::native_test::Native::new(size);
        pick(&mut app, &mut native, "nav-overview");
        assert_eq!(app.sidebar_menu, Some(Page::Overview));
        pick(&mut app, &mut native, "nav-overview");
        assert!(app.sidebar_menu.is_none());
        assert_eq!(app.page, Page::Overview);
        assert!(native.try_bounds(app.settings_view(), "submenu-projects").is_none());
        pick(&mut app, &mut native, "nav-overview");
        pick(&mut app, &mut native, "submenu-projects");
        assert_eq!(app.page, Page::Projects);
        assert_eq!(app.sidebar_menu, (!compact).then_some(Page::Overview));
        let selected = if compact {
            "nav-overview"
        } else {
            "submenu-projects"
        };
        let button = native.bounds(app.settings_view(), selected);
        assert!(
            native
                .focused(app.settings_view())
                .is_some_and(|r| r.intersects(&button))
        );
        pick(
            &mut app,
            &mut native,
            &format!("nav-{}", Page::DesktopMenu.key()),
        );
        assert!(
            native
                .try_bounds(app.settings_view(), "submenu-projects")
                .is_none()
        );
        assert!(native.duplicate_ids(app.settings_view()).is_empty());
        let desktop = native.bounds(app.settings_view(), &format!("nav-{}", Page::DesktopMenu.key()));
        assert!(native.focused(app.settings_view()).is_some_and(|focus| focus.intersects(&desktop)));
        native.capture(
            app.settings_view(),
            &cosmic::Theme::dark(),
            &format!("sidebar-desktop-{}", size.width),
        );
        pick(&mut app, &mut native, "submenu-activity-island");
        assert_eq!(app.page, Page::ActivityIsland);
        pick(&mut app, &mut native, "nav-general");
        pick(&mut app, &mut native, "submenu-privacy");
        assert_eq!(app.app_settings_page, AppSettingsPage::Privacy);
        native_send(&mut app, &mut native, Message::Back);
        assert_eq!(app.app_settings_page, AppSettingsPage::Home);
    }
}

#[test]
fn home_drag_and_hold_to_compare_use_the_actual_arrangement() {
    use cosmic::iced::{Event, Point, mouse};
    if desktop_test_child(
        "home_drag_and_hold_to_compare_use_the_actual_arrangement",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let root = isolated_root();
    seed_island(&root);
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let pictures = crate::desktop::wallpaper::bundled_dir(&store);
    assert!(pictures.starts_with(&root));
    install_starter_pictures(&pictures);
    let (mut app, initial) = Settings::init(Core::default(), Page::Home);
    settle_settings(&mut app, initial);
    let size = Size::new(1280., 800.);
    send_settings(&mut app, Message::Resized(size));
    let mut native = crate::native_test::Native::new(size);
    let point = |app: &mut Settings, native: &mut crate::native_test::Native, at: Point, event| {
        for message in native.event(app.settings_view(), Event::Mouse(event), at).0 {
            send_settings(app, message);
        }
    };
    let left = mouse::Button::Left;
    let clock = native.bounds(app.settings_view(), "home-part-widget-clock");
    let screen = native.bounds(app.settings_view(), "home-part-desktop-wallpaper");
    let start = clock.center();
    assert!(
        native
            .try_bounds(app.settings_view(), "home-part-desktop-windows")
            .is_none()
    );
    send_settings(&mut app, Message::ToggleSampleWindows);
    let example = native.bounds(app.settings_view(), "home-part-desktop-windows");
    assert!(!example.contains(start));
    send_settings(&mut app, Message::ToggleSampleWindows);
    let end = Point::new(
        screen.x + 0.64 * screen.width,
        screen.y + 0.68 * screen.height,
    );
    let before = Config::load().widget_positions.clone();
    for cancel in [1, 2, 0] {
        point(
            &mut app,
            &mut native,
            start,
            mouse::Event::CursorMoved { position: start },
        );
        point(
            &mut app,
            &mut native,
            start,
            mouse::Event::ButtonPressed(left),
        );
        assert!(app.home_edit.grab.is_some(), "{start:?}");
        point(
            &mut app,
            &mut native,
            end,
            mouse::Event::CursorMoved { position: end },
        );
        assert!(app.placement.dragging());
        let moved = native.bounds(app.settings_view(), "home-part-widget-clock");
        assert!(
            moved.position().distance(clock.position()) > 8.,
            "{clock:?} {moved:?}"
        );
        assert_eq!(
            Config::load().widget_positions,
            before,
            "motion is transient"
        );
        if cancel == 1 {
            send_settings(&mut app, Message::Escape);
        } else {
            let drop_at = if cancel == 2 { Point::new(1., 1.) } else { end };
            point(
                &mut app,
                &mut native,
                drop_at,
                mouse::Event::ButtonReleased(left),
            );
        }
        assert_eq!(app.page, Page::Home);
        assert!(!app.placement.dragging() && app.home_edit.grab.is_none());
        if cancel > 0 {
            assert_eq!(Config::load().widget_positions, before);
        }
    }
    let after = Config::load().widget_positions;
    assert_ne!(before, after, "{}", app.status);
    let original = std::fs::read(Config::path().unwrap()).unwrap();
    for id in crate::desktop::profiles::STARTER_THEMES {
        native_click(&mut app, &mut native, &format!("appearance-look-{id}"));
        assert_eq!(app.page, Page::Home);
        assert!(native.try_bounds(app.settings_view(), "home-style").is_none());
        let look = app.home_edit.shown().unwrap();
        assert_eq!(look.id, id);
        assert!(look.image.is_some(), "no preview wallpaper for {id}");
        assert_eq!(look.config.widget_positions, after);
        if id == "violet-hour" {
            assert_eq!(look.config.rain.active_glass().unwrap().mode, crate::rain::GlassMode::Prism);
            let window = look.window.unwrap();
            for color in [
                window.accent,
                window.background,
                window.primary,
                window.secondary,
            ] {
                assert!(
                    color.blue > color.red && color.red > color.green,
                    "{color:?}"
                );
            }
            for draft in &look.bars {
                let Some(crate::desktop::panels::Background::Color([red, green, blue])) = draft.background().known().cloned() else {
                    panic!("Violet Hour should preview the planned bar color")
                };
                assert!(blue > red && red > green);
            }
        }
        if id == "tidal-jade" {
            assert_eq!(
                look.config.rain.active_glass().unwrap().mode,
                crate::rain::GlassMode::Frosted
            );
            let window = look.window.unwrap();
            for color in [
                window.accent,
                window.background,
                window.primary,
                window.secondary,
            ] {
                assert!(
                    color.green > color.red && color.blue > color.red,
                    "{color:?}"
                );
            }
        }
        if matches!(id, "tidal-jade" | "dune-paper") {
            for draft in &look.bars {
                let Some(crate::desktop::panels::Background::Color([red, green, blue])) =
                    draft.background().known().cloned()
                else {
                    panic!("{id} should show the chosen bar tint");
                };
                if id == "tidal-jade" {
                    assert!(green > red && blue > red);
                } else {
                    assert!(red > green && green > blue);
                }
            }
        }
        if matches!(id, "racing-orange" | "dune-paper") {
            let window = look.window.unwrap();
            for color in [
                window.accent,
                window.background,
                window.primary,
                window.secondary,
            ] {
                assert!(
                    color.red > color.green && color.green > color.blue,
                    "{id} must keep warm neutrals even after a teal look: {color:?}"
                );
            }
        }
        native.capture(
            app.settings_view(),
            &cosmic::Theme::dark(),
            &format!("home-preview-{id}"),
        );
        assert!(!app.sample_windows);
        if id == "blue-orbit" {
            // Inert sample windows deliberately expose no accessible controls.
            // Verify the picture itself, excluding the button and its label.
            let picture = native.bounds(app.settings_view(), "home-picture");
            let screenshot = |app: &Settings, native: &mut crate::native_test::Native| {
                native.render(app.settings_view(), &cosmic::Theme::dark())
            };
            let desktop = screenshot(&app, &mut native);
            native_click(&mut app, &mut native, "theme-sample-windows");
            let windows = screenshot(&app, &mut native);
            let width = size.width as usize;
            let changes = desktop
                .chunks_exact(4)
                .zip(windows.chunks_exact(4))
                .enumerate()
                .filter(|(i, (a, b))| {
                    a != b && picture.contains(Point::new((i % width) as f32, (i / width) as f32))
                })
                .count();
            assert!(
                changes > 512,
                "The preview window changed only {changes} pixels"
            );
            native.capture(
                app.settings_view(),
                &cosmic::Theme::dark(),
                "home-preview-windows",
            );
            native_click(&mut app, &mut native, "theme-sample-windows");
            assert!(!app.sample_windows);
            assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), original);
        }
        let press = native
            .bounds(app.settings_view(), "home-compare-target")
            .center();
        point(
            &mut app,
            &mut native,
            press,
            mouse::Event::CursorMoved { position: press },
        );
        point(
            &mut app,
            &mut native,
            press,
            mouse::Event::ButtonPressed(left),
        );
        assert!(app.home_edit.comparing && app.home_edit.shown().is_none());
        native.capture(
            app.settings_view(),
            &cosmic::Theme::dark(),
            "home-compare-current",
        );
        point(
            &mut app,
            &mut native,
            press,
            mouse::Event::ButtonReleased(left),
        );
        assert_eq!(app.home_edit.shown().unwrap().id, id);
        native_click(&mut app, &mut native, "home-cancel");
        assert!(app.home_edit.look.is_none());
        assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), original);
    }
    send_settings(&mut app, Message::UndoDesktop);
    assert_eq!(
        Config::load().widget_positions,
        before,
        "Undo affects just the drop"
    );
    send_settings(&mut app, Message::Resized(Size::new(820., 600.)));
    let mut compact = crate::native_test::Native::new(Size::new(820., 552.));
    native_click(&mut app, &mut compact, "appearance-look-racing-orange");
    let review = compact.bounds(app.settings_view(), "home-review");
    assert!(review.y + review.height <= 552.);
    compact.capture(
        app.settings_view(),
        &cosmic::Theme::light(),
        "home-preview-compact",
    );
    send_settings(&mut app, Message::Escape);
    assert!(app.home_edit.look.is_none());
    send_settings(&mut app, Message::Resized(size));
    native_click(&mut app, &mut native, "appearance-look-racing-orange");
    native_click(&mut app, &mut native, "home-review");
    assert_eq!(app.page, Page::DesktopProfiles);
    assert_eq!(
        *app.profiles.selection(),
        profiles::Selection::Preset("racing-orange")
    );
    assert!(app.home_edit.look.is_none());
}

#[test]
fn island_sample_uses_panel_tint_and_opacity_but_respects_the_dark_override() {
    use crate::activity_island::preferences::IslandStyle;
    use crate::desktop::panels::{Background, PanelKind};
    if desktop_test_child(
        "island_sample_uses_panel_tint_and_opacity_but_respects_the_dark_override",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    use crate::desktop::appearance::{ThemeVariant, theme::theme_key};
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let set_color = |variant, [r, g, b]: [f32; 3]| {
        let path = store.user_path(&theme_key(variant, "background"));
        assert!(path.starts_with(isolated_root()));
        let mut surface = cosmic::Theme::dark().cosmic().background(false).clone();
        surface.base.red = r;
        surface.base.green = g;
        surface.base.blue = b;
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, ron::to_string(&surface).unwrap()).unwrap();
        path
    };
    let purple = [0.26, 0.08, 0.50];
    let sand = [0.91, 0.64, 0.12];
    let dark_path = set_color(ThemeVariant::Dark, purple);
    let light_path = set_color(ThemeVariant::Light, sand);
    let (mut app, initial) = Settings::init(Core::default(), Page::ActivityIsland);
    settle_settings(&mut app, initial);
    assert!(app.desktop.watch_paths().contains(&dark_path));
    assert!(app.desktop.watch_paths().contains(&light_path));
    let before = std::fs::read(Config::path().unwrap()).unwrap();
    let _ = app
        .desktop
        .update(desktop::Message::Select(PanelKind::Panel));
    let mut native = crate::native_test::Native::new(Size::new(540., 286.));
    let plum = Background::Color(purple);
    let gold = Background::Color(sand);
    let mut render = |background, opacity, style| {
        let _ = app.desktop.update(desktop::Message::Background(background));
        let _ = app.desktop.update(desktop::Message::Opacity(opacity));
        app.config.activity_island.style = style;
        app.sync_activity_demo();
        let demo = app.activity_demo.as_ref().unwrap();
        native.render(demo.view(), &cosmic::Theme::light())
    };
    // Count the flat face, away from the album art and glyphs.
    let count = |image: &[u8], expected: [u8; 4]| {
        image
            .chunks_exact(4)
            .filter(|pixel| pixel.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 3))
            .count()
    };
    let violet = render(plum.clone(), 100, IslandStyle::Theme);
    assert!(count(&violet, [66, 20, 128, 255]) > 5000);
    let translucent = render(plum.clone(), 78, IslandStyle::Theme);
    // The software renderer premultiplies RGB. Compare alpha on its own.
    let at_opacity = |image: &[u8]| {
        image
            .chunks_exact(4)
            .filter(|p| p[3].abs_diff(199) <= 2)
            .count()
    };
    assert!(at_opacity(&translucent) > 5000);
    assert!(at_opacity(&violet) < 500);
    let warm = render(gold.clone(), 100, IslandStyle::Theme);
    assert!(count(&warm, [232, 163, 31, 255]) > 5000);
    // The named variants get their colors from the desktop snapshot even
    // when the window is displaying the other variant.
    let dark = render(Background::Dark, 100, IslandStyle::Theme);
    let light = render(Background::Light, 100, IslandStyle::Theme);
    assert!(count(&dark, [66, 20, 128, 255]) > 5000);
    assert!(count(&light, [232, 163, 31, 255]) > 5000);
    let independent = render(plum, 100, IslandStyle::Dark);
    assert!(independent == render(gold, 100, IslandStyle::Dark));
    assert!(count(&independent, [66, 20, 128, 255]) < 500);
    // COSMIC stores this color as 8-bit channels.
    let light_rgb = |app: &Settings| {
        app.desktop
            .bar_colors
            .resolve(&Background::Light)
            .unwrap()
            .map(|v| (v * 255.).round() as u8)
    };
    set_color(ThemeVariant::Light, purple);
    assert_eq!(light_rgb(&app), [232, 163, 31]);
    app.desktop.refresh();
    assert_eq!(light_rgb(&app), [66, 20, 128]);
    assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), before);
}

#[test]
fn island_playground_uses_local_actions_and_scoped_profiles() {
    use crate::activity_island::playground::{Profile, Sample};
    if desktop_test_child(
        "island_playground_uses_local_actions_and_scoped_profiles",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let root = isolated_root();
    seed_island(&root);
    let p = Config::save_activity_preferences(serde_json::json!({
        "notification_text":false,"open_on_hover":false,"lead_minutes":15,
        "replace_popups":true,"messages":false,"style":"dark",
        "app_rules":[{"app":"Mail","rule":"mute"}]
    }))
    .unwrap()
    .activity_island;
    let (mut app, initial) = Settings::init(Core::default(), Page::ActivityIsland);
    settle_settings(&mut app, initial);
    send_settings(&mut app, Message::Resized(Size::new(820., 600.)));
    let mut native = crate::native_test::Native::new(Size::new(820., 552.));
    let saved = std::fs::read(Config::path().unwrap()).unwrap();
    let sample = native.bounds(app.settings_view(), "island-playground");
    let presets = native.bounds(app.settings_view(), "island-profiles");
    let viewport = native.bounds(app.settings_view(), "settings-viewport");
    assert!(sample.y + sample.height <= viewport.y + viewport.height);
    assert!(sample.y + sample.height <= presets.y);
    native.text_bounds(app.settings_view(), "Saves immediately");
    native.capture(
        app.settings_view(),
        &cosmic::Theme::dark(),
        "island-preview-compact",
    );
    native_click(&mut app, &mut native, "island-sample-Shelf");
    native_click(&mut app, &mut native, "activity-shelf-row-1");
    native.text_bounds(app.settings_view(), "Copy folder");
    native_click(&mut app, &mut native, "activity-shelf-more");
    native.bounds(app.settings_view(), "activity-shelf-tools");
    native.capture(
        app.settings_view(),
        &cosmic::Theme::dark(),
        "island-preview-shelf",
    );
    assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), saved);
    native_click(&mut app, &mut native, "island-sample-Music");
    native_click(&mut app, &mut native, "activity-pause");
    native.bounds(app.settings_view(), "activity-play");
    native_click(&mut app, &mut native, "activity-next");
    // With an attached panel the title is also repeated beside the artwork.
    assert!(
        native
            .all_text(app.settings_view())
            .iter()
            .any(|s| s == "Afterglow")
    );
    native_click(&mut app, &mut native, "activity-collapse");
    assert!(!app.activity_demo.as_ref().unwrap().open);
    native_click(&mut app, &mut native, "island-sample-toggle");
    assert!(app.activity_demo.as_ref().unwrap().open);
    send_settings(&mut app, Message::Resized(Size::new(1280., 800.)));
    let mut native = crate::native_test::Native::new(Size::new(1280., 800.));
    for sample in Sample::ALL {
        native_click(
            &mut app,
            &mut native,
            &format!("island-sample-{}", sample.name()),
        );
        assert_eq!(app.activity_demo.as_ref().unwrap().sample, sample);
        assert!(native.duplicate_ids(app.settings_view()).is_empty());
        let text = native.all_text(app.settings_view());
        match sample {
            Sample::Notification => {
                assert!(!text.concat().contains("designs are ready"));
                assert!(text.concat().contains("Sam Rivera"));
                native.capture(
                    app.settings_view(),
                    &cosmic::Theme::dark(),
                    "island-notification-private",
                );
                native_click(&mut app, &mut native, "activity-note-dismiss");
                assert!(app.activity_demo.as_ref().unwrap().dismissed);
                native_click(&mut app, &mut native, "island-replay");
                assert!(!app.activity_demo.as_ref().unwrap().dismissed);
            }
            Sample::Meeting => {
                assert!(text.concat().contains("In 15 min"), "{text:?}");
                native.capture(
                    app.settings_view(),
                    &cosmic::Theme::light(),
                    "island-preview-meeting",
                );
                native_click(&mut app, &mut native, "activity-open-calendar");
                assert!(app.activity_demo.as_ref().unwrap().hint.is_some());
            }
            Sample::Music => native.capture(
                app.settings_view(),
                &cosmic::Theme::dark(),
                "island-preview-music",
            ),
            Sample::Transfer => assert!(text.concat().contains("64%"), "{text:?}"),
            Sample::Shelf => assert!(text.concat().contains("Design notes"), "{text:?}"),
        }
    }
    assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), saved);
    for profile in [Profile::Essential, Profile::Balanced, Profile::Everything] {
        native_click(
            &mut app,
            &mut native,
            &format!("island-profile-{}", profile.name()),
        );
        let now = Config::load().activity_island;
        assert!(profile.matches(&now), "{profile:?} {now:?}");
        assert_eq!(now.app_rules, p.app_rules);
        assert_eq!(now.style, p.style);
        assert!(
            now.replace_popups && !now.messages && !now.notification_text && !now.open_on_hover
        );
        assert_eq!(now.lead_minutes, 15);
        if profile == Profile::Essential {
            native_click(&mut app, &mut native, "island-sample-Meeting");
            native.bounds(app.settings_view(), "island-enable-source");
            native.text_bounds(
                app.settings_view(),
                "Turning this on also changes your saved island settings.",
            );
            assert!(!Config::load().activity_island.calendar);
            native.capture(
                app.settings_view(),
                &cosmic::Theme::dark(),
                "island-preview-off",
            );
            native_click(&mut app, &mut native, "island-enable-source");
            assert!(Config::load().activity_island.calendar);
            native.text_bounds(app.settings_view(), "Custom sources");
            send_settings(&mut app, Message::UndoDesktop);
            assert!(profile.matches(&Config::load().activity_island));
        }
    }
    send_settings(&mut app, Message::UndoDesktop);
    assert!(Profile::Balanced.matches(&Config::load().activity_island));
    native_reveal(&app, &mut native, "activity-app-rules");
    native.capture(
        app.settings_view(),
        &cosmic::Theme::dark(),
        "island-source-controls",
    );
    send_settings(&mut app, Message::Page(Page::Home));
    assert!(app.activity_demo.is_none());
}

#[test]
fn expanded_preview_returns_to_the_same_home_or_appearance_choice() {
    if desktop_test_child(
        "expanded_preview_returns_to_the_same_home_or_appearance_choice",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let (mut app, task) = Settings::init(Core::default(), Page::Home);
    settle_settings(&mut app, task);
    let original = std::fs::read(Config::path().unwrap()).unwrap();
    for size in HOME_SIZES {
        send_settings(&mut app, Message::Resized(size));
        send_settings(&mut app, Message::Page(Page::Home));
        let mut native = crate::native_test::Native::new(Size::new(size.width, size.height - 48.));
        native_click(&mut app, &mut native, "appearance-look-racing-orange");
        for page in [Page::Home, Page::DesktopProfiles] {
            assert_eq!(app.page, page);
            let selection = app.profiles.selection().clone();
            let domains = app.profiles.selected_domains();
            let revision = crate::desktop::store::revision();
            native_click(&mut app, &mut native, "inspect-desktop");
            assert!(app.inspection_active());
            for id in [
                "home-review",
                "profiles-confirm",
                "profiles-discard",
                "settings-search",
            ] {
                assert!(native.try_bounds(app.settings_view(), id).is_none(), "{id}");
            }
            for id in ["inspect-current", "inspect-compare", "inspect-preview"] {
                let b = native.bounds(app.settings_view(), id);
                assert!(b.x + b.width <= size.width, "{id} {b:?}");
                home_click_at(&mut app, &mut native, b.center());
                assert!(native.duplicate_ids(app.settings_view()).is_empty());
                assert!(native.overflowing_text(app.settings_view()).is_empty());
                if id == "inspect-compare" {
                    // The two sides share named buttons inside the offline
                    // sample cards. A second draw used to lose their state.
                    for (_, theme) in home_themes() {
                        native.render(app.settings_view(), &theme);
                    }
                    send_settings(&mut app, Message::ToggleSampleWindows);
                    native.render(app.settings_view(), &cosmic::Theme::dark());
                    send_settings(&mut app, Message::ToggleSampleWindows);
                }
            }
            for input in [
                Message::KeyboardUndo(false),
                Message::KeyboardUndo(true),
                Message::FocusSearch,
            ] {
                native_send(&mut app, &mut native, input);
                assert!(app.inspection_active() && !app.search_open);
            }
            native_send(
                &mut app,
                &mut native,
                if page == Page::Home {
                    Message::Escape
                } else {
                    Message::Back
                },
            );
            assert!(!app.inspection_active());
            assert_eq!(app.page, page);
            let button = native.bounds(app.settings_view(), "inspect-desktop");
            assert!(
                native
                    .focused(app.settings_view())
                    .is_some_and(|r| button.contains(r.center()))
            );
            assert_eq!(app.profiles.selection(), &selection);
            assert_eq!(app.profiles.selected_domains(), domains);
            assert_eq!(crate::desktop::store::revision(), revision);
            assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), original);
            if page == Page::Home {
                assert_eq!(app.home_edit.shown().unwrap().id, "racing-orange");
                native_click(&mut app, &mut native, "home-review");
            }
        }
        native_click(&mut app, &mut native, "profiles-discard");
    }
}

#[test]
fn sharing_preserves_an_editor_draft_and_reuses_the_global_binding() {
    if desktop_test_child(
        "sharing_preserves_an_editor_draft_and_reuses_the_global_binding",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    use crate::screen_sharing::{self, Action};
    use shortcuts::{Action as Shortcut, Message as Keys};
    let mut app = open_isolated_editor(&isolated_root());
    let size = Size::new(820., 600.);
    send_settings(&mut app, Message::Resized(size));
    send_settings(&mut app, Message::Page(Page::General));
    send_settings(&mut app, Message::AppSettingsPage(AppSettingsPage::Privacy));
    let mut native = crate::native_test::Native::new(size);
    native.text_bounds(app.settings_view(), "Screen sharing mode");
    native.capture(
        app.settings_view(),
        &cosmic::Theme::dark(),
        "sharing-options",
    );
    let action = Shortcut::ScreenSharing;
    send_settings(&mut app, Message::ActionShortcut(action));
    assert_eq!(app.page, Page::DesktopShortcuts);
    assert_eq!(
        app.shortcuts.form.as_ref().unwrap().command,
        screen_sharing::COMMAND
    );
    send_settings(
        &mut app,
        Message::Shortcuts(Keys::Combo("Super+Alt+S".into())),
    );
    send_settings(&mut app, Message::Shortcuts(Keys::Save));
    send_settings(&mut app, Message::Shortcuts(Keys::Apply));
    let label = app
        .shortcuts
        .binding_label(action)
        .expect("existing binding");
    assert!(
        label.contains("Super") && !label.contains("Draft"),
        "{label}"
    );
    send_settings(&mut app, Message::Page(Page::General));
    send_settings(&mut app, Message::AppSettingsPage(AppSettingsPage::Privacy));
    native.text_bounds(app.settings_view(), &format!("{label}  ·  Edit…"));
    send_settings(&mut app, Message::ActionShortcut(action));
    assert!(app.shortcuts.form.as_ref().unwrap().editing.is_some());
    send_settings(
        &mut app,
        Message::Shortcuts(Keys::Name("Private launch command".into())),
    );
    send_settings(&mut app, Message::Shortcuts(Keys::Record));
    assert!(app.shortcuts.recording());
    let saved = std::fs::read(Config::path().unwrap()).unwrap();
    app.native_busy = true;
    send_settings(&mut app, Message::Sharing(Action::Toggle));
    assert!(app.sharing.enabled && screen_sharing::active());
    assert!(!app.shortcuts.recording() && !app.shortcuts_inhibit);
    app.native_busy = false;
    native.text_bounds(app.settings_view(), "Screen sharing mode is on");
    assert!(
        !native
            .all_text(app.settings_view())
            .join(" ")
            .contains("Private")
    );
    let display = window::Id::unique();
    app.identified_displays
        .push((display, "Private screen".into()));
    assert!(native.all_text(app.view_window(display)).is_empty());
    native_click_text(&mut app, &mut native, "End screen sharing mode");
    assert!(!app.sharing.enabled && !screen_sharing::active());
    assert_eq!(app.page, Page::DesktopShortcuts);
    assert_eq!(
        app.shortcuts.form.as_ref().unwrap().name,
        "Private launch command"
    );
    assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), saved);
}
