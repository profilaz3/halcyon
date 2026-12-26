// Included inside settings::tests to share the isolated desktop/native harness.
// Curated Looks: what the preview draws for each part, the parts picker and
// Apply/Undo of only the chosen parts.
use crate::desktop::profiles::Domain;

/// A live desktop with a standard panel (Islands installed but off), a dock,
/// the bundled wallpapers and the app's own config, as most people have
/// before trying a look.
fn looks_desktop(root: &std::path::Path) -> Settings {
    let mut app = open_isolated_editor(root);
    let store = app.desktop.store().unwrap().clone();
    let fixture = store.fixture_root().unwrap().to_path_buf();
    crate::desktop::islands::fixture_installed(&fixture);
    let bundled = crate::desktop::wallpaper::bundled_dir(&store);
    std::fs::create_dir_all(&bundled).unwrap();
    for (name, _) in crate::desktop::wallpaper::BUNDLED {
        let _ = std::fs::copy(
            crate::desktop::wallpaper::bundled_path(
                &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/wallpapers"),
                name,
            ),
            crate::desktop::wallpaper::bundled_path(&bundled, name),
        );
    }
    let key = crate::desktop::islands::key(crate::desktop::panels::PanelKind::Panel);
    let off = dock_islands_core::Settings {
        enabled: false,
        ..Default::default()
    };
    seed(
        &root.join("cosmic-root/config/cosmic"),
        &[
            (key.namespace(), key.key(), &ron::to_string(&off).unwrap()),
            (
                "com.system76.CosmicPanel.Panel",
                "plugins_wings",
                "Some(([\"com.system76.CosmicAppletWorkspaces\"],[\"com.system76.CosmicAppletAudio\"]))",
            ),
            (
                "com.system76.CosmicPanel.Panel",
                "plugins_center",
                "Some([\"com.system76.CosmicAppletTime\"])",
            ),
        ],
    );
    app.desktop = Default::default();
    app.desktop.islands.installation = crate::desktop::islands::Installation::discover(&store);
    assert!(app.desktop.islands.installation.installed());
    app.profiles = Box::default();
    app.profiles.open();
    app.profiles.open_home();
    send_settings(&mut app, Message::Page(Page::DesktopProfiles));
    looks_drive(&mut app);
    app
}

/// Runs the background work (backdrops, theme colors) the fixture never
/// launches as tasks.
fn looks_drive(app: &mut Settings) {
    for _ in 0..32 {
        let backdrops = app.profiles.take_jobs();
        let themes = app.profiles.take_theme_jobs();
        let art = app.profiles.take_icon_art_jobs();
        if backdrops.is_empty() && themes.is_empty() && art.is_empty() {
            return;
        }
        for job in art {
            app.profiles.update(profiles::Message::IconArt(job.run()));
        }
        for job in themes {
            app.profiles.update(job.run());
        }
        for job in backdrops {
            app.profiles.update(job.run());
        }
    }
}

fn looks_send(app: &mut Settings, message: profiles::Message) {
    send_settings(app, Message::Profiles(message));
    looks_drive(app);
}

fn looks_select(app: &mut Settings, id: &'static str) {
    looks_send(
        app,
        profiles::Message::Select(profiles::Selection::Preset(id)),
    );
}

/// Keeps exactly `parts` of the selected look.
fn looks_only(app: &mut Settings, parts: &[Domain]) {
    for domain in app.profiles.profile().unwrap().domains() {
        looks_send(
            app,
            profiles::Message::Include(domain, parts.contains(&domain)),
        );
    }
}

fn looks_capture(app: &Settings, native: &mut crate::native_test::Native, name: &str) {
    native.scroll(app.settings_view(), "settings-content", 0.);
    for (theme, tone) in [
        (cosmic::Theme::dark(), "dark"),
        (cosmic::Theme::light(), "light"),
    ] {
        native.capture(
            app.settings_view(),
            &theme,
            &format!("looks-{name}-{}-{tone}", native.size.width),
        );
    }
}

#[test]
fn looks_compact_gallery_can_open_a_card_after_scrolling() {
    let name = "looks_compact_gallery_can_open_a_card_after_scrolling";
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
    for (card, id) in [
        ("preset-violet-hour", "violet-hour"),
        ("preset-tidal", "tidal"),
    ] {
        let mut app = looks_desktop(&isolated_root());
        send_settings(&mut app, Message::Resized(Size::new(1280., 560.)));
        let mut native = crate::native_test::Native::new(Size::new(1280., 512.));
        let y = native.bounds(app.settings_view(), card).y;
        assert!(y > native.size.height);
        native.scroll(app.settings_view(), "settings-content", y - 230.);
        native_click(&mut app, &mut native, card);
        assert_eq!(app.profiles.selection(), &profiles::Selection::Preset(id));
        assert!(app.profiles.review_open());
    }
}

#[test]
fn looks_compact_gallery_aligns_long_theme_names() {
    let name = "looks_compact_gallery_aligns_long_theme_names";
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
    let mut app = looks_desktop(&isolated_root());
    for size in [Size::new(820., 600.), Size::new(1280., 696.)] {
        send_settings(&mut app, Message::Resized(size));
        let mut native = crate::native_test::Native::new(Size::new(size.width, size.height - 48.));
        let first = native.bounds(app.settings_view(), "preset-lemon-coast");
        native.scroll(app.settings_view(), "settings-content", first.y - 70.);
        native.capture(
            app.settings_view(),
            &cosmic::Theme::dark(),
            &format!("looks-compact-grid-{}", size.width),
        );
        for id in ["racing-orange", "tidal-jade", "dune-paper", "violet-hour"] {
            let bounds = native.bounds(app.settings_view(), &format!("preset-{id}"));
            assert_eq!(bounds.height, first.height, "{id} at {size:?}");
        }
    }
}

#[test]
fn looks_compact_constellation_tiles_keep_the_other_parts_and_plan_in_sync() {
    let name = "looks_compact_constellation_tiles_keep_the_other_parts_and_plan_in_sync";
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
    let marker = root.join("cosmic-root/system/cosmic/com.system76.CosmicThemeBundle.cosmic-dark.Package/v1/package_id");
    std::fs::create_dir_all(marker.parent().unwrap()).unwrap();
    std::fs::write(marker, r#""cosmic-dark""#).unwrap();
    let mut app = looks_desktop(&root);
    send_settings(&mut app, Message::Resized(Size::new(820., 600.)));
    let mut native = crate::native_test::Native::new(Size::new(820., 552.));
    looks_select(&mut app, crate::desktop::profiles::SIGNATURE);
    let pick = |app: &mut Settings, native: &mut crate::native_test::Native, id| {
        native_click(app, native, id);
        looks_drive(app);
    };
    let keep = "looks-keep-constellation";
    app.profiles.installed.constellations = false;
    assert!(native.try_bounds(app.settings_view(), keep).is_none());
    app.profiles.installed.constellations = true;
    looks_capture(&app, &mut native, "choose-constellation");
    let viewport = native.bounds(app.settings_view(), "settings-viewport");
    for id in [
        "cover-match",
        "setup-include-widgetlayout",
        "setup-include-bar-shapes",
    ] {
        let button = native.bounds(app.settings_view(), id);
        assert!(
            button.y + button.height <= viewport.y + viewport.height,
            "{id} must fit above Apply: {button:?} in {viewport:?}"
        );
    }
    let labels = native.a11y(app.settings_view());
    for title in [
        "My Constellation",
        "Choose a Constellation in COSMIC Settings",
    ] {
        assert!(
            labels
                .iter()
                .any(|(_, name, _)| name.as_deref() == Some(title)),
            "{title}"
        );
    }
    pick(&mut app, &mut native, "setup-include-dock");
    pick(&mut app, &mut native, keep);
    let domains = app.profiles.selected_domains();
    assert!(!domains.contains(&Domain::Appearance));
    assert!(!domains.contains(&Domain::Wallpaper));
    assert!(!domains.contains(&Domain::Dock));
    assert!(domains.contains(&Domain::Panel));
    assert!(!domains.contains(&Domain::WidgetLayout));
    assert_eq!(app.apply_label(), "Apply 2 of 7 parts");
    assert!(app.profiles.plan().unwrap().patch().keys().all(|key| {
        !key.namespace().starts_with("com.system76.CosmicTheme")
            && key.namespace() != "com.system76.CosmicBackground"
    }));
    pick(&mut app, &mut native, "setup-include-widgetlayout");
    assert_eq!(app.apply_label(), "Apply 3 of 7 parts");
    pick(&mut app, &mut native, "looks-theme-colors");
    assert_eq!(app.apply_label(), "Apply 5 of 7 parts");
    let domains = app.profiles.selected_domains();
    assert!(domains.contains(&Domain::Appearance));
    assert!(domains.contains(&Domain::Wallpaper));
    assert!(!domains.contains(&Domain::Dock));
    assert!(domains.contains(&Domain::WidgetLayout));
}

#[test]
fn looks_recheck_a_pack_without_losing_parts_or_emptying_the_panel() {
    use crate::desktop::profiles::{AppearanceLook, Applets, PanelLook, Profile, ProfileLibrary};
    let name = "looks_recheck_a_pack_without_losing_parts_or_emptying_the_panel";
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
    let mut app = looks_desktop(&root);
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let fixture = store.fixture_root().unwrap();
    let mut look = Profile::new("Studio tools").unwrap();
    let mut font = cosmic::config::CosmicTk::default().interface_font;
    font.family = "Studio Sans".into();
    look.appearance = Some(AppearanceLook {
        interface_font: Some(font),
        icon_theme: Some("Studio Icons".into()),
        ..Default::default()
    });
    look.panel = Some(PanelLook {
        applets: Some(Applets {
            start: vec![],
            center: vec!["org.example.Mixer".into()],
            end: vec![],
        }),
        margin: Some(9),
        ..Default::default()
    });
    look.dock = Some(PanelLook {
        margin: Some(3),
        ..Default::default()
    });
    let library = ProfileLibrary::new(&store);
    let id = library.create(&look).unwrap();
    let original = library.load(&id).unwrap();
    app.profiles.refresh();
    looks_send(
        &mut app,
        profiles::Message::Select(profiles::Selection::Saved(id.clone())),
    );
    looks_send(&mut app, profiles::Message::Include(Domain::Dock, false));
    let missing = |app: &Settings| {
        app.profiles
            .plan()
            .unwrap()
            .domains
            .iter()
            .filter(|p| p.recheck_components)
            .count()
    };
    let changes_applets = |app: &Settings| {
        app.profiles
            .plan()
            .unwrap()
            .patch()
            .keys()
            .any(|k| k.key().starts_with("plugins_"))
    };
    assert_eq!(missing(&app), 2);
    assert!(!changes_applets(&app));
    send_settings(&mut app, Message::Resized(Size::new(820., 600.)));
    let mut native = crate::native_test::Native::new(Size::new(820., 552.));
    native_reveal(&app, &mut native, "look-check-components");
    looks_capture(&app, &mut native, "pack-dependencies");
    assert!(
        app.profiles
            .plan()
            .unwrap()
            .domains
            .iter()
            .flat_map(|part| &part.warnings)
            .any(|warning| warning.contains("org.example.Mixer"))
    );
    native_click(&mut app, &mut native, "look-find-icons");
    assert_eq!(app.page, Page::DesktopAppearance);
    assert_eq!(app.search_selected, Some(navigation::GET_MORE_ICONS));
    native_reveal(&app, &mut native, navigation::GET_MORE_ICONS.anchor());
    native.capture(
        app.settings_view(),
        &cosmic::Theme::dark(),
        "pack-find-icons",
    );
    send_settings(&mut app, Message::Back);
    looks_drive(&mut app);
    assert_eq!(app.page, Page::DesktopProfiles);
    assert!(!app.profiles.included(Domain::Dock));
    let applets = fixture.join("applications");
    std::fs::create_dir_all(&applets).unwrap();
    std::fs::write(
        applets.join("org.example.Mixer.desktop"),
        "[Desktop Entry]\nName=Mixer\nX-CosmicApplet=true\n",
    )
    .unwrap();
    let icons = fixture.join("icons/Studio Icons");
    std::fs::create_dir_all(&icons).unwrap();
    std::fs::write(
        icons.join("index.theme"),
        "[Icon Theme]\nName=Studio Icons\nDirectories=scalable\n",
    )
    .unwrap();
    std::fs::write(fixture.join("fonts"), "interface\tStudio Sans\t400\n").unwrap();
    native_click(&mut app, &mut native, "look-check-components");
    looks_drive(&mut app);
    assert_eq!(missing(&app), 0);
    assert!(
        changes_applets(&app),
        "{:?}",
        app.profiles.plan().unwrap().domains
    );
    assert!(!app.profiles.included(Domain::Dock));
    assert_eq!(library.load(&id).unwrap(), original);
    assert!(
        native
            .try_bounds(app.settings_view(), "look-check-components")
            .is_none()
    );
    assert!(
        native
            .try_bounds(app.settings_view(), "look-find-icons")
            .is_none()
    );
    looks_capture(&app, &mut native, "pack-ready");
}

#[test]
fn looks_hidden_widgets_wait_for_an_explicit_choice_in_the_gallery() {
    let name = "looks_hidden_widgets_wait_for_an_explicit_choice_in_the_gallery";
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
    let mut app = looks_desktop(&isolated_root());
    send_settings(&mut app, Message::Resized(Size::new(820., 600.)));
    let mut native = crate::native_test::Native::new(Size::new(820., 552.));
    assert!(observes_widgets(Page::DesktopProfiles) && observes_widgets(Page::ActivityIsland));
    send_settings(&mut app, Message::Desktop(false));
    send_settings(&mut app, Message::Service(Ok(ServiceState::default())));
    native.bounds(app.settings_view(), "widgets-start");
    assert!(
        native
            .try_bounds(app.settings_view(), "look-show-widgets")
            .is_none()
    );
    send_settings(
        &mut app,
        Message::Service(Ok(ServiceState {
            running: true,
            ..Default::default()
        })),
    );
    looks_select(&mut app, "racing-orange");
    native_click(&mut app, &mut native, "cover-match");
    looks_drive(&mut app);
    assert!(
        native
            .try_bounds(app.settings_view(), "look-show-widgets")
            .is_none()
    );
    looks_send(&mut app, profiles::Message::Apply);
    assert!(!app.error, "{}", app.status);
    assert!(!Config::load().widgets_visible);
    let show = native.bounds(app.settings_view(), "look-show-widgets");
    let viewport = native.bounds(app.settings_view(), "settings-viewport");
    assert!(show.y >= viewport.y && show.y + show.height <= viewport.y + viewport.height);
    looks_capture(&app, &mut native, "applied-hidden");
    native_click(&mut app, &mut native, "look-show-widgets");
    assert!(Config::load().widgets_visible);
    assert!(
        native
            .try_bounds(app.settings_view(), "look-show-widgets")
            .is_none()
    );
}

#[test]
fn looks_opened_directly_picks_up_islands_after_the_package_probe() {
    use crate::desktop::panels::PanelKind;
    use cosmic::{Application, app::Core};
    if desktop_test_child(
        "looks_opened_directly_picks_up_islands_after_the_package_probe",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let root = isolated_root();
    drop(looks_desktop(&root));
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let fixture = store.fixture_root().unwrap();
    crate::test_env::native_worker(fixture, true);
    let key = crate::desktop::islands::key(PanelKind::Panel);
    let before = store.read_user(&key).unwrap();
    let registration = fixture.join("islands-installation.json");
    let installed = std::fs::read(&registration).unwrap();
    // The gallery is fitted before the first asynchronous presence result.
    let (mut app, initial) = Settings::init(Core::default(), Page::DesktopProfiles);
    assert!(!app.profiles.islands());
    settle_settings(&mut app, initial);
    assert!(app.desktop.islands.installation.installed());
    assert!(app.profiles.islands());
    looks_select(&mut app, "halcyon-wing");
    let size = [1280., 696.];
    looks_send(&mut app, profiles::Message::MatchCover(Some(size)));
    assert!(app.profiles.centers_panel());
    assert!(app.profiles.plan().unwrap().patch().get(&key).is_some());
    // Rechecking a removed component updates availability without
    // discarding a review or changing any of the user's files.
    std::fs::remove_file(&registration).unwrap();
    send_settings(&mut app, Message::RecheckInstallation);
    assert!(!app.profiles.islands());
    assert!(app.profiles.signature_selected());
    assert!(app.profiles.plan().unwrap().patch().get(&key).is_none());
    std::fs::write(&registration, installed).unwrap();
    send_settings(&mut app, Message::RecheckInstallation);
    assert!(app.profiles.offers_cover_islands());
    assert!(app.profiles.centers_panel());
    assert!(app.profiles.matches_cover());
    assert_eq!(store.read_user(&key).unwrap(), before);
}

#[test]
fn looks_calendar_setup_returns_to_the_same_unapplied_review() {
    if desktop_test_child(
        "looks_calendar_setup_returns_to_the_same_unapplied_review",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let root = isolated_root();
    let mut app = looks_desktop(&root);
    let original = std::fs::read(Config::path().unwrap()).unwrap();
    send_settings(&mut app, Message::Resized(Size::new(820., 600.)));
    let mut native = crate::native_test::Native::new(Size::new(820., 552.));
    looks_select(&mut app, "sunwake");
    let setup = "review-calendar";
    assert!(native.try_bounds(app.settings_view(), setup).is_none());
    native_click(&mut app, &mut native, "cover-match");
    looks_drive(&mut app);
    let staged = app.profiles.profile().unwrap().widget_layout.clone();
    assert!(staged.is_some());
    assert!(native.duplicate_ids(app.settings_view()).is_empty());
    let area = native.bounds(app.settings_view(), "settings-viewport");
    let action = native.bounds(app.settings_view(), setup);
    assert!(action.y + action.height <= area.y + area.height);
    looks_capture(&app, &mut native, "cover-calendar");
    native_click(&mut app, &mut native, setup);
    assert_eq!(app.page, Page::Calendar);
    send_settings(&mut app, Message::Back);
    looks_drive(&mut app);
    assert_eq!(app.page, Page::DesktopProfiles);
    assert!(app.profiles.matches_cover());
    assert_eq!(app.profiles.profile().unwrap().widget_layout, staged);
    assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), original);
    app.calendar.connection.backend = crate::calendar::Backend::Subscription;
    app.calendar.connection.account = "Work".into();
    assert!(native.try_bounds(app.settings_view(), setup).is_none());
}

#[test]
fn looks_match_cover_keeps_the_stack_at_the_edge_after_the_bars_float() {
    if desktop_test_child(
        "looks_match_cover_keeps_the_stack_at_the_edge_after_the_bars_float",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let root = isolated_root();
    let dock = "com.system76.CosmicPanel.Dock";
    let panel = "com.system76.CosmicPanel.Panel";
    seed(
        &root.join("cosmic-root/config/cosmic"),
        &[
            (dock, "anchor", "Bottom"),
            (dock, "size", "M"),
            (dock, "anchor_gap", "true"),
            (dock, "margin", "4"),
            (dock, "padding", "4"),
            (dock, "exclusive_zone", "true"),
            (dock, "autohide", "Never"),
            (panel, "size", "XS"),
            (panel, "anchor_gap", "false"),
            (panel, "padding", "2"),
            (panel, "exclusive_zone", "true"),
            (panel, "autohide", "Never"),
        ],
    );
    let mut app = looks_desktop(&root);
    let mut snapshot = crate::layout_state::public_preview(&app.config);
    // Measured on 1280 × 800. The current 36 + 68 px bars become
    // 40 + 73 px on Apply. The renderer places System before either tool.
    snapshot.screen = [1280., 696.];
    snapshot.output = None;
    snapshot.estimated = false;
    let actual = [1280., 687.];
    looks_select(&mut app, "halcyon-wing");
    assert_eq!(
        app.profiles.signature_area(&snapshot, false).size,
        snapshot.screen
    );
    let size = app.profiles.signature_area(&snapshot, true).size;
    looks_send(&mut app, profiles::Message::MatchCover(Some(size)));
    let config = app.profiles.preview().unwrap().config.as_ref().unwrap();
    let mut placed = Vec::new();
    for key in ["devbox", "music", "notes"] {
        let size = config.widget_sizes[key];
        let target = crate::layout::decode(config.widget_positions[key], size, actual);
        assert!(target[0] > 890.);
        assert_eq!(
            crate::layout::free_spot(target, size, &placed, actual),
            Some(target),
            "{key} was pushed into the middle"
        );
        placed.push([target[0], target[1], size[0], size[1]]);
    }
    assert_eq!(app.profiles.signature_area(&snapshot, false).size, actual);
}

#[test]
fn looks_match_cover_respects_later_panel_edits_until_the_cover_is_chosen_again() {
    use crate::desktop::panels::{PanelDraft, PanelKind};
    use dock_islands_core::{BASIS, Settings as Groups};
    if desktop_test_child(
        "looks_match_cover_respects_later_panel_edits_until_the_cover_is_chosen_again",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let root = isolated_root();
    let mut app = looks_desktop(&root);
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let key = crate::desktop::islands::key(PanelKind::Panel);
    let save = |groups: &Groups| {
        seed(
            &root.join("cosmic-root/config/cosmic"),
            &[(key.namespace(), key.key(), &ron::to_string(groups).unwrap())],
        )
    };
    let mut groups = Groups {
        enabled: true,
        gap: 17,
        ..Default::default()
    };
    groups.outputs.insert("DP-9".into(), Default::default());
    save(&groups);
    let size = Size::new(1280., 800.);
    send_settings(&mut app, Message::Resized(size));
    let mut native = crate::native_test::Native::new(size);
    looks_select(&mut app, "sunwake");
    native_click(&mut app, &mut native, "cover-match");
    looks_drive(&mut app);
    assert!(app.profiles.matches_cover());
    assert!(app.profiles.plan().unwrap().patch().get(&key).is_none());

    // This previously equal position was moved in Panel while the review
    // was saved. Rechecking the look alone must not move it back.
    groups.default_layout.together.position = 4100;
    save(&groups);
    app.profiles.refresh();
    looks_drive(&mut app);
    let plan = app.profiles.plan().unwrap();
    assert!(plan.patch().get(&key).is_none());
    assert!(!plan.domains.iter().any(|part| part.center_panel));
    assert!(!app.profiles.matches_cover());
    let labels = native.all_text(app.settings_view());
    assert!(!labels.iter().any(|s| s == "Centered Islands"));
    assert!(labels.iter().any(|s| s == "Keeps your groups"));

    // An explicit second click should work immediately. Retain the gap,
    // item order and other monitor even when changing the default position.
    native_click(&mut app, &mut native, "cover-match");
    looks_drive(&mut app);
    assert!(app.profiles.matches_cover());
    assert!(app.profiles.plan().unwrap().patch().get(&key).is_some());
    looks_send(&mut app, profiles::Message::Apply);
    assert!(!app.error, "{}", app.status);
    groups.default_layout.together.position = BASIS / 2;
    let panel = PanelDraft::load(&store, PanelKind::Panel).unwrap();
    assert_eq!(panel.islands().known(), Some(&groups));
}

#[test]
fn looks_match_cover_keeps_applets_displays_and_host_independent() {
    looks_match_cover_and_undo(
        "looks_match_cover_keeps_applets_displays_and_host_independent",
        Then::OpenSetup,
    );
}

#[test]
fn looks_match_cover_undo_dismisses_panel_setup_without_leaving_the_gallery() {
    looks_match_cover_and_undo(
        "looks_match_cover_undo_dismisses_panel_setup_without_leaving_the_gallery",
        Then::Undo,
    );
}

#[test]
fn looks_match_cover_starts_the_islands_panel_unless_someone_went_back() {
    looks_match_cover_and_undo(
        "looks_match_cover_starts_the_islands_panel_unless_someone_went_back",
        Then::Start,
    );
}

/// What follows a look whose floating groups the running panel can't show.
#[derive(Clone, Copy, PartialEq)]
enum Then {
    OpenSetup,
    Undo,
    Start,
}

fn looks_match_cover_and_undo(name: &str, then: Then) {
    use crate::settings::updates::islands::Phase;
    use crate::desktop::islands::{CompatibilityStatus, Installation, Provenance};
    use crate::desktop::panels::{PanelDraft, PanelKind};
    use crate::settings::updates::{Identity, UpdateChannel};
    use dock_islands_core::{Placement, Settings as Groups};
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
    let mut app = looks_desktop(&root);
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let key = crate::desktop::islands::key(PanelKind::Panel);
    let mut groups = Groups {
        gap: 27,
        placement: Placement::Separate,
        ..Default::default()
    };
    groups.outputs.insert("DP-2".into(), Default::default());
    seed(
        &root.join("cosmic-root/config/cosmic"),
        &[(
            key.namespace(),
            key.key(),
            &ron::to_string(&groups).unwrap(),
        )],
    );
    let registration = store
        .fixture_root()
        .unwrap()
        .join("islands-installation.json");
    let disabled = br#"{"format":"halcyon-islands-installation","version":1,"installation":"installed","provenance":"package","enabled":false,"compatible":null,"status_version":2,"status":"Islands disabled"}"#;
    std::fs::write(&registration, disabled).unwrap();
    app.desktop.islands.installation = Installation::discover(&store);
    assert!(matches!(
        app.desktop.islands.installation,
        Installation::Installed {
            provenance: Provenance::Package,
            enabled: false,
            status: Some(CompatibilityStatus::Disabled),
            ..
        }
    ));
    app.updates.identity = Some(Identity {
        channel: UpdateChannel::Apt,
        architecture: Some("amd64".into()),
        installed_version: Some(env!("CARGO_PKG_VERSION").into()),
        evidence: Some("verified".into()),
        islands_match: crate::installation::IslandsMatch::Ready,
        ..Identity::default()
    });
    app.installation_busy = false;
    let app_config = Config::path().unwrap();
    let original = std::fs::read(&app_config).unwrap();
    let panel = || PanelDraft::load(&store, PanelKind::Panel).unwrap();
    let original_applets = panel().applets();
    let size = Size::new(820., 600.);
    send_settings(&mut app, Message::Resized(size));
    let mut native = crate::native_test::Native::new(Size::new(820., 552.));
    let click = |app: &mut Settings, frame: &mut crate::native_test::Native, id| {
        native_click(app, frame, id);
        looks_drive(app);
    };
    looks_select(&mut app, "racing-orange");
    assert!(!app.profiles.cover_bars_selected() && !app.profiles.signature_selected());
    assert!(app.profiles.plan().unwrap().patch().get(&key).is_none());
    looks_capture(&app, &mut native, "cover-kept");
    click(&mut app, &mut native, "cover-match");
    assert!(app.profiles.cover_bars_selected() && app.profiles.signature_selected());
    assert!(app.profiles.plan().unwrap().patch().get(&key).is_some());
    assert!(native.duplicate_ids(app.settings_view()).is_empty());
    let setup = native.bounds(app.settings_view(), "review-islands-setup");
    let viewport = native.bounds(app.settings_view(), "settings-viewport");
    assert!(setup.y + setup.height <= viewport.y + viewport.height);
    let city = native.bounds(app.settings_view(), "review-weather-city");
    assert!(
        city.y >= setup.y + setup.height && city.y + city.height <= viewport.y + viewport.height,
        "{setup:?}, {city:?} in {viewport:?}"
    );
    looks_capture(&app, &mut native, "cover-match");
    click(&mut app, &mut native, "review-weather-city");
    assert_eq!(app.page, Page::Weather);
    assert_eq!(app.search_selected, Some(navigation::WEATHER_LOCATION));
    native_reveal(&app, &mut native, "weather-city");
    send_settings(&mut app, Message::Back);
    looks_drive(&mut app);
    assert_eq!(app.page, Page::DesktopProfiles);
    assert!(app.profiles.matches_cover());
    assert_eq!(std::fs::read(&app_config).unwrap(), original);
    click(&mut app, &mut native, "review-islands-setup");
    assert_eq!(app.page, Page::ActivityIsland);
    assert_eq!(app.search_selected, Some(navigation::ISLANDS_PANEL));
    send_settings(&mut app, Message::Back);
    looks_drive(&mut app);
    assert_eq!(app.page, Page::DesktopProfiles);
    assert!(app.profiles.cover_bars_selected() && app.profiles.signature_selected());
    send_settings(&mut app, Message::UndoPreviewStep);
    looks_drive(&mut app);
    assert!(!app.profiles.cover_bars_selected() && !app.profiles.signature_selected());
    click(&mut app, &mut native, "setup-include-widgetlayout");
    assert!(app.profiles.signature_selected() && !app.profiles.cover_bars_selected());
    assert!(app.profiles.plan().unwrap().patch().get(&key).is_none());
    click(&mut app, &mut native, "setup-include-bar-shapes");
    assert!(app.profiles.cover_bars_selected() && app.profiles.signature_selected());
    click(&mut app, &mut native, "cover-keep");
    assert!(!app.profiles.cover_bars_selected() && !app.profiles.signature_selected());
    assert!(
        native
            .try_bounds(app.settings_view(), "review-weather-city")
            .is_none()
    );
    // Match just the dock, then include the panel for its colors. Neither
    // operation may opt that panel into the cover arrangement.
    click(&mut app, &mut native, "setup-include-panel");
    click(&mut app, &mut native, "cover-match");
    assert!(app.profiles.matches_cover());
    click(&mut app, &mut native, "setup-include-panel");
    assert!(!app.profiles.matches_cover());
    assert!(app.profiles.plan().unwrap().patch().get(&key).is_none());
    click(&mut app, &mut native, "cover-keep");
    assert_eq!(std::fs::read(&app_config).unwrap(), original);
    assert_eq!(panel().islands().known(), Some(&groups));
    click(&mut app, &mut native, "cover-match");
    assert!(
        app.profiles.can_apply(),
        "{:?}",
        app.profiles.plan().unwrap().blocking_reasons()
    );
    looks_send(&mut app, profiles::Message::Apply);
    assert!(!app.error, "{}", app.status);
    let applied = panel().islands().known().unwrap().clone();
    assert!(applied.enabled);
    assert_eq!(applied.placement, Placement::Together);
    assert_eq!(applied.gap, groups.gap);
    assert_eq!(applied.outputs, groups.outputs);
    assert_eq!(panel().applets(), original_applets);
    assert_eq!(std::fs::read(&registration).unwrap(), disabled);
    assert_eq!(Config::load().enabled_widgets, ["weather"]);
    native.bounds(app.settings_view(), "saved-islands-setup");
    if then == Then::Start {
        // The switch itself is dropped; the phase shows what was asked for.
        let mut changed = |dismissed| {
            app.save(serde_json::json!({"islands_offer_dismissed": dismissed}));
            DRAW_REAL_SERVICE.with(|real| real.set(true));
            drop(app.profile_outcome(profiles::Outcome::Changed));
            DRAW_REAL_SERVICE.with(|real| real.set(false));
            (
                app.updates.islands.phase.clone(),
                app.profiles.waits_for_islands(),
            )
        };
        assert_eq!(changed(true), (Phase::Idle, true));
        assert_eq!(changed(false), (Phase::Enabling, false));
        return;
    }
    if then == Then::OpenSetup {
        looks_capture(&app, &mut native, "cover-saved");
        click(&mut app, &mut native, "saved-islands-setup");
        assert_eq!(app.page, Page::ActivityIsland);
        assert_eq!(app.search_selected, Some(navigation::ISLANDS_PANEL));
        // Cancelling a pending switch dismisses the Home offer. Undoing
        // the theme must keep that newer choice and nothing from the look.
        app.save(serde_json::json!({"islands_offer_dismissed": true}));
        assert!(!app.error, "{}", app.status);
    }
    app.refresh_latest_change();
    send_settings(&mut app, Message::UndoDesktop);
    assert!(!app.error, "{}", app.status);
    assert_eq!(std::fs::read(&registration).unwrap(), disabled);
    let restored = std::fs::read(&app_config).unwrap();
    if then == Then::OpenSetup {
        let mut expected: serde_json::Value = serde_json::from_slice(&original).unwrap();
        expected["islands_offer_dismissed"] = true.into();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&restored).unwrap(),
            expected
        );
    } else {
        assert_eq!(restored, original);
    }
    assert_eq!(panel().islands().known(), Some(&groups));
    assert!(
        !matches!(
            &app.profiles.notice,
            Some(desktop::Notice::Warning(note)) if note == crate::desktop::profiles::ISLANDS_LATER
        ),
        "Undo must retire the saved-layout prompt"
    );
    assert!(
        native
            .try_bounds(app.settings_view(), "saved-islands-setup")
            .is_none()
    );
}

#[test]
fn looks_keep_constellation_preserves_native_theme_and_wallpaper_through_undo() {
    let name = "looks_keep_constellation_preserves_native_theme_and_wallpaper_through_undo";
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
    let marker = root.join("cosmic-root/system/cosmic/com.system76.CosmicThemeBundle.cosmic-dark.Package/v1/package_id");
    std::fs::create_dir_all(marker.parent().unwrap()).unwrap();
    std::fs::write(marker, r#""cosmic-dark""#).unwrap();
    let mut app = looks_desktop(&root);
    assert!(app.profiles.installed.constellations);
    let store = crate::desktop::actions::history_store().unwrap();
    let name_key = crate::desktop::appearance::theme::theme_key(
        crate::desktop::appearance::ThemeVariant::Dark,
        "name",
    );
    let name_path = store.user_path(&name_key);
    std::fs::create_dir_all(name_path.parent().unwrap()).unwrap();
    std::fs::write(name_path, r#""My Night Sky""#).unwrap();
    let native = || {
        let root = store.user_root();
        [
            "com.system76.CosmicTheme.Dark",
            "com.system76.CosmicTheme.Light",
            "com.system76.CosmicTheme.Dark.Builder",
            "com.system76.CosmicTheme.Light.Builder",
            "com.system76.CosmicTheme.Mode",
            "com.system76.CosmicBackground",
        ]
        .map(|ns| {
            let dir = root.join(ns);
            dir.is_dir()
                .then(|| crate::desktop::store::tests::tree(&dir))
        })
    };
    let before = native();
    looks_select(&mut app, "carbon");
    looks_send(
        &mut app,
        profiles::Message::Parts(profiles::Parts::KeepConstellation),
    );
    assert_eq!(
        app.profiles.constellation_name.as_deref(),
        Some("My Night Sky")
    );
    assert!(!app.profiles.included(Domain::Appearance));
    assert!(!app.profiles.included(Domain::Wallpaper));
    assert!(app.profiles.included(Domain::WidgetLayout));
    let plan = app.profiles.plan().unwrap();
    assert!(plan.patch().keys().all(
        |key| !key.namespace().starts_with("com.system76.CosmicTheme")
            && key.namespace() != "com.system76.CosmicBackground"
    ));
    looks_send(&mut app, profiles::Message::Apply);
    assert!(!app.error, "{}", app.status);
    let applied = store.latest_change().unwrap().expect("look applied");
    assert_eq!(native(), before);
    app.refresh_latest_change();
    send_settings(&mut app, Message::UndoDesktop);
    assert!(!app.error, "{}", app.status);
    assert_ne!(
        store.latest_change().unwrap().map(|c| c.id),
        Some(applied.id)
    );
    assert_eq!(native(), before);
}

#[test]
fn looks_apply_label_counts_the_parts_kept_on() {
    let name = "looks_apply_label_counts_the_parts_kept_on";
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
    let mut app = looks_desktop(&root);
    looks_select(&mut app, "carbon");
    let total = app.profiles.profile().unwrap().domains().len();
    assert!(total >= 8, "a look is a whole desktop: {total}");
    assert_eq!(app.apply_label(), format!("Apply all {total} parts"));
    looks_send(
        &mut app,
        profiles::Message::Parts(profiles::Parts::OnlyColors),
    );
    assert_eq!(app.apply_label(), format!("Apply 2 of {total} parts"));
    looks_send(
        &mut app,
        profiles::Message::Parts(profiles::Parts::KeepLayout),
    );
    assert_eq!(
        app.apply_label(),
        format!("Apply {} of {total} parts", total - 3)
    );
    looks_send(
        &mut app,
        profiles::Message::Include(Domain::Wallpaper, false),
    );
    assert_eq!(
        app.apply_label(),
        format!("Apply {} of {total} parts", total - 4)
    );
    // The chips name each part and its state; the quick choices are there.
    let mut native = crate::native_test::Native::new(Size::new(1280., 800.));
    for id in [
        "looks-parts-everything",
        "looks-parts-colors",
        "looks-parts-layout",
        "setup-include-panel",
        "setup-include-appearance",
        "setup-include-windows",
        "setup-include-desktopicons",
    ] {
        assert!(native.try_bounds(app.settings_view(), id).is_some(), "{id}");
    }
    assert!(native.duplicate_ids(app.settings_view()).is_empty());
}

/// The rows of the rendered picture between `from` and `to` (fractions of
/// its height), as RGBA bytes.
fn looks_band(
    native: &mut crate::native_test::Native,
    app: &Settings,
    id: &str,
    from: f32,
    to: f32,
) -> Vec<u8> {
    native.scroll(app.settings_view(), "settings-content", 0.);
    let area = native.bounds(app.settings_view(), id);
    let pixels = native.render(app.settings_view(), &cosmic::Theme::dark());
    let width = native.size.width.round() as usize;
    let (x0, x1) = (
        area.x.round() as usize,
        (area.x + area.width).round() as usize,
    );
    let (y0, y1) = (
        (area.y + area.height * from).round() as usize,
        (area.y + area.height * to).round() as usize,
    );
    let mut band = Vec::new();
    for y in y0..y1 {
        band.extend_from_slice(&pixels[(y * width + x0) * 4..(y * width + x1) * 4]);
    }
    band
}

#[test]
fn looks_picture_draws_only_the_chosen_parts() {
    let name = "looks_picture_draws_only_the_chosen_parts";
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
    let mut app = looks_desktop(&root);
    send_settings(&mut app, Message::Resized(Size::new(1280., 800.)));
    let mut native = crate::native_test::Native::new(Size::new(1280., 800.));
    looks_select(&mut app, "halcyon");
    // The top panel band and the bottom dock band of the picture.
    let (top, bottom) = ((0.0, 0.08), (0.9, 1.0));
    looks_send(&mut app, profiles::Message::Compare(true));
    let now_top = looks_band(&mut native, &app, "profile-scene-current", top.0, top.1);
    let now_bottom = looks_band(
        &mut native,
        &app,
        "profile-scene-current",
        bottom.0,
        bottom.1,
    );
    looks_send(&mut app, profiles::Message::Compare(false));
    // Only the panel: the top band changes (islands appear), the dock does not.
    looks_only(&mut app, &[Domain::Panel]);
    let panel = app.profiles.preview().unwrap();
    let islands = panel
        .bars
        .iter()
        .find(|bar| bar.kind() == crate::desktop::panels::PanelKind::Panel)
        .unwrap()
        .islands();
    assert!(
        islands.known().unwrap().enabled,
        "islands come with the panel"
    );
    assert_ne!(
        looks_band(&mut native, &app, "profile-scene-candidate", top.0, top.1),
        now_top
    );
    assert_eq!(
        looks_band(
            &mut native,
            &app,
            "profile-scene-candidate",
            bottom.0,
            bottom.1
        ),
        now_bottom
    );
    // Only the dock: the panel band is the one on the desktop now.
    looks_only(&mut app, &[Domain::Dock]);
    let preview = app.profiles.preview().unwrap();
    let islands = preview
        .bars
        .iter()
        .find(|bar| bar.kind() == crate::desktop::panels::PanelKind::Panel)
        .unwrap()
        .islands();
    assert!(
        !islands.known().unwrap().enabled,
        "the panel stays standard"
    );
    assert_eq!(
        looks_band(&mut native, &app, "profile-scene-candidate", top.0, top.1),
        now_top
    );
    // Holding the picture shows the desktop now, whatever is chosen.
    looks_only(&mut app, &[Domain::Panel, Domain::Dock]);
    looks_send(&mut app, profiles::Message::Hold(true));
    assert_eq!(
        looks_band(&mut native, &app, "profile-scene-current", top.0, top.1),
        now_top
    );
    looks_send(&mut app, profiles::Message::Hold(false));
    // Choosing parts never writes.
    assert!(app.profiles.latest().is_none());
}

#[test]
fn looks_screenshots_gallery_parts_islands_and_compare() {
    let name = "looks_screenshots_gallery_parts_islands_and_compare";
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
    let mut app = looks_desktop(&root);
    for size in [Size::new(1280., 800.), Size::new(820., 800.)] {
        send_settings(&mut app, Message::Resized(size));
        let mut native = crate::native_test::Native::new(size);
        looks_send(
            &mut app,
            profiles::Message::Select(profiles::Selection::Current),
        );
        looks_capture(&app, &mut native, "gallery");
        looks_select(&mut app, "halcyon");
        looks_capture(&app, &mut native, "all-parts");
        looks_send(
            &mut app,
            profiles::Message::Parts(profiles::Parts::OnlyColors),
        );
        looks_capture(&app, &mut native, "only-colors");
        looks_only(&mut app, &[Domain::Panel]);
        looks_capture(&app, &mut native, "islands-with-panel");
        looks_only(&mut app, &[Domain::Dock, Domain::Appearance]);
        looks_capture(&app, &mut native, "islands-without-panel");
        looks_send(
            &mut app,
            profiles::Message::Parts(profiles::Parts::Everything),
        );
        looks_send(&mut app, profiles::Message::Highlight(Some(Domain::Panel)));
        looks_capture(&app, &mut native, "highlight-panel");
        looks_send(&mut app, profiles::Message::Highlight(None));
        looks_send(&mut app, profiles::Message::Compare(true));
        looks_capture(&app, &mut native, "compare-now");
        looks_send(&mut app, profiles::Message::Compare(false));
        looks_select(&mut app, "snow");
        looks_capture(&app, &mut native, "snow");
        looks_select(&mut app, "carbon");
        looks_capture(&app, &mut native, "carbon");
    }
}

fn studio_send(app: &mut Settings, edit: profiles::studio::Edit) {
    looks_send(app, profiles::Message::Studio(edit));
}

/// Captures the studio scrolled to `y`, in both tones.
fn studio_capture(app: &Settings, native: &mut crate::native_test::Native, name: &str, y: f32) {
    assert!(
        native.duplicate_ids(app.settings_view()).is_empty(),
        "{name}: {:?}",
        native.duplicate_ids(app.settings_view())
    );
    native.scroll(app.settings_view(), "settings-content", y);
    for (theme, tone) in [
        (cosmic::Theme::dark(), "dark"),
        (cosmic::Theme::light(), "light"),
    ] {
        native.capture(
            app.settings_view(),
            &theme,
            &format!("studio-{name}-{}-{tone}", native.size.width),
        );
    }
}

#[test]
fn looks_screenshots_studio() {
    use profiles::studio::{Edit as Studio, Element as Part, Pick, Start};
    let name = "looks_screenshots_studio";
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
    let mut app = looks_desktop(&root);
    let desktop = app.profiles.store().unwrap().user_root().to_path_buf();
    let before = crate::desktop::store::tests::tree(&desktop);
    for size in [Size::new(1280., 800.), Size::new(820., 800.)] {
        send_settings(&mut app, Message::Resized(size));
        let mut native = crate::native_test::Native::new(size);
        let tiles = if size.width > 1000. { 470. } else { 380. };
        looks_send(
            &mut app,
            profiles::Message::Select(profiles::Selection::Current),
        );
        studio_send(&mut app, Studio::Start(Start::Desktop));
        studio_send(&mut app, Studio::Name("Evening harbor".into()));
        studio_send(
            &mut app,
            Studio::Description("Warm evening light, soft corners".into()),
        );
        studio_send(
            &mut app,
            Studio::Pick(Part::Wallpaper, Pick::Wallpaper("halcyon-evening")),
        );
        studio_send(&mut app, Studio::Pick(Part::Weather, Pick::Weather("snow")));
        studio_send(&mut app, Studio::Pick(Part::Windows, Pick::Corners(1)));
        studio_capture(&app, &mut native, "draft", 0.);
        looks_send(&mut app, profiles::Message::Highlight(Some(Domain::Dock)));
        studio_capture(&app, &mut native, "tiles", tiles);
        looks_send(&mut app, profiles::Message::Highlight(None));
        studio_send(&mut app, Studio::Open(Some(Part::Wallpaper)));
        studio_capture(&app, &mut native, "wallpaper-picker", tiles);
        studio_send(&mut app, Studio::Open(Some(Part::Panel)));
        studio_capture(&app, &mut native, "panel-picker", tiles);
        studio_send(&mut app, Studio::Open(Some(Part::Colors)));
        studio_capture(&app, &mut native, "colors-picker", tiles);
        studio_send(&mut app, Studio::Open(None));
        studio_send(&mut app, Studio::Save);
        studio_capture(&app, &mut native, "saved", 0.);
        studio_send(&mut app, Studio::Menu(true));
        studio_capture(&app, &mut native, "menu", 0.);
        studio_send(&mut app, Studio::Delete(false));
        studio_capture(&app, &mut native, "delete", 0.);
        studio_send(&mut app, Studio::Delete(false));
        studio_send(&mut app, Studio::MakeBuiltIn);
        studio_capture(&app, &mut native, "built-in", 0.);
        let mut personal = app.profiles.studio.as_ref().unwrap().profile.clone();
        personal.wallpaper = Some(
            serde_json::from_value(serde_json::json!({
                "background": {"source": {"image": "/home/someone/cat.jpg"}, "fit": "fill"}
            }))
            .unwrap(),
        );
        app.profiles.studio.as_mut().unwrap().profile = personal;
        studio_send(&mut app, Studio::MakeBuiltIn);
        studio_capture(&app, &mut native, "built-in-refused", 0.);
        studio_send(&mut app, Studio::Review(true));
        studio_capture(&app, &mut native, "review", tiles);
        studio_send(&mut app, Studio::Close);
        assert!(app.profiles.studio.is_none());
    }
    assert_eq!(
        crate::desktop::store::tests::tree(&desktop),
        before,
        "the studio never wrote the desktop"
    );
}

#[test]
fn looks_screenshots_icon_shape_and_tint() {
    use crate::desktop::icon_packs::overlay::Shape;
    use profiles::studio::{Edit as Studio, Element as Part, Pick, Start};
    let name = "looks_screenshots_icon_shape_and_tint";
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
    let mut app = looks_desktop(&root);
    let size = Size::new(1280., 800.);
    send_settings(&mut app, Message::Resized(size));
    let mut native = crate::native_test::Native::new(size);
    // Calm: circle app icons and accent folders, in the picture and its
    // icons label.
    looks_select(&mut app, "calm");
    let style = app.profiles.preview().unwrap().icons.clone().unwrap();
    assert_eq!(style.shape, Shape::Circle);
    assert!(style.tint);
    looks_capture(&app, &mut native, "icons-calm");
    // Left out, Appearance shows the desktop's own icons.
    looks_send(
        &mut app,
        profiles::Message::Include(Domain::Appearance, false),
    );
    let kept = app.profiles.preview().unwrap().icons.clone().unwrap();
    assert_eq!(kept.shape, Shape::Original);
    looks_capture(&app, &mut native, "icons-calm-appearance-kept");
    looks_send(
        &mut app,
        profiles::Message::Include(Domain::Appearance, true),
    );

    // The studio's Icons tile and picker with a squircle and accent folders.
    looks_send(
        &mut app,
        profiles::Message::Select(profiles::Selection::Current),
    );
    studio_send(&mut app, Studio::Start(Start::Desktop));
    studio_send(&mut app, Studio::Name("Shaped harbor".into()));
    studio_send(
        &mut app,
        Studio::Pick(Part::Icons, Pick::IconShape(Shape::Squircle)),
    );
    studio_send(&mut app, Studio::Pick(Part::Icons, Pick::FolderTint(true)));
    let draft = &app.profiles.studio.as_ref().unwrap().profile;
    let look = draft.appearance.as_ref().unwrap();
    assert_eq!(look.icon_shape, Some(Shape::Squircle));
    assert_eq!(look.folder_tint, Some(true));
    looks_send(
        &mut app,
        profiles::Message::Highlight(Some(Domain::Appearance)),
    );
    studio_capture(&app, &mut native, "icons-tile", 470.);
    looks_send(&mut app, profiles::Message::Highlight(None));
    studio_send(&mut app, Studio::Open(Some(Part::Icons)));
    studio_capture(&app, &mut native, "icons-picker", 470.);
    studio_capture(&app, &mut native, "icons-picker-shapes", 900.);
    studio_send(&mut app, Studio::Close);
}

/// A panel that is there but refuses the look's layout (it is restarting).
struct RefusingPanel;
impl crate::desktop::profiles::IslandsPanel for RefusingPanel {
    fn activate(&mut self, _: String, _: dock_islands_core::Settings) -> Result<(), String> {
        Err("The Islands panel component disconnected".into())
    }
}

/// Applies the Halcyon look's panel through `connect` and checks the
/// look counts as applied: Undo is offered, it is remembered, the plan is
/// current again, and the panel problem is only a note.
fn looks_apply_with_panel(
    name: &str,
    connect: fn(
        &crate::desktop::DesktopStore,
    ) -> Result<Box<dyn crate::desktop::profiles::IslandsPanel>, String>,
) {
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
    let _panel = crate::desktop::profiles::fake_islands(connect);
    let root = isolated_root();
    let mut app = looks_desktop(&root);
    looks_select(&mut app, "halcyon");
    looks_only(&mut app, &[Domain::Panel, Domain::Appearance]);
    assert!(
        app.profiles
            .plan()
            .unwrap()
            .patch()
            .keys()
            .any(|k| k.namespace() == dock_islands_core::NAMESPACE),
        "the look brings an Islands layout"
    );
    looks_send(&mut app, profiles::Message::Apply);
    assert!(
        matches!(
            &app.profiles.notice,
            Some(crate::settings::desktop::Notice::Warning(note))
                if note == crate::desktop::profiles::ISLANDS_LATER
        ),
        "{:?}",
        app.profiles.notice
    );
    assert!(app.profiles.can_undo(), "Undo is offered after the write");
    assert_eq!(
        app.profiles.last_applied(),
        Some(profiles::Selection::Preset("halcyon")),
        "the look is remembered as applied"
    );
    // Nothing left to apply: the plan was made again from the new desktop.
    looks_select(&mut app, "halcyon");
    looks_only(&mut app, &[Domain::Panel, Domain::Appearance]);
    assert!(!app.profiles.can_apply(), "{:?}", app.profiles.plan());
}

#[test]
fn looks_apply_succeeds_with_a_note_when_the_panel_refuses_the_layout() {
    looks_apply_with_panel(
        "looks_apply_succeeds_with_a_note_when_the_panel_refuses_the_layout",
        |_| Ok(Box::new(RefusingPanel)),
    );
}

#[test]
fn looks_apply_notes_a_layout_the_panel_could_not_be_reached_for() {
    looks_apply_with_panel(
        "looks_apply_notes_a_layout_the_panel_could_not_be_reached_for",
        |_| Err("The Islands panel component is not running".into()),
    );
}

/// Applies a look's wallpaper with automatic wallpaper colors on, then
/// takes it back with `undo` (the header's Undo or Changes' put back). The
/// colors Undo restored are kept: the desktop has no "Automatic wallpaper
/// colors" change of its own to make afterwards.
fn looks_undo_keeps_restored_colors(name: &str, undo: fn(&mut Settings, String)) {
    use crate::desktop::wallpaper::automatic;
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
    let mut app = looks_desktop(&root);
    let store = crate::desktop::actions::history_store().unwrap();
    // A bundled picture, not cosmic-bg's fallback under /usr/share, which
    // a machine without COSMIC (CI) does not have.
    let ridge = crate::desktop::wallpaper::bundled_path(
        &crate::desktop::wallpaper::bundled_dir(&store),
        "halcyon-ridge",
    );
    assert!(ridge.is_file());
    seed(
        &root.join("cosmic-root/config/cosmic"),
        &[(
            "com.system76.CosmicBackground",
            "all",
            &ron::to_string(&crate::desktop::wallpaper::BgEntry::new(
                "all",
                crate::desktop::wallpaper::BgSource::Path(ridge),
            ))
            .unwrap(),
        )],
    );
    crate::config::patch_config(store.app_config().unwrap(), |value| {
        value["appearance"]["wallpaper_colors"] = true.into();
        Ok(())
    })
    .unwrap();
    if let Some(prepared) = automatic::prepare(&store).unwrap() {
        automatic::commit(&store, prepared).unwrap();
    }
    assert!(automatic::prepare(&store).unwrap().is_none());
    let wallpaper_before = crate::desktop::wallpaper::WallpaperDraft::load(&store)
        .map(|draft| format!("{:?}", draft))
        .unwrap();
    // A whole look: its own colors with its wallpaper.
    looks_select(&mut app, "carbon");
    looks_send(&mut app, profiles::Message::Apply);
    let applied = store.latest_change().unwrap().unwrap();
    assert_ne!(
        crate::desktop::wallpaper::WallpaperDraft::load(&store)
            .map(|draft| format!("{:?}", draft))
            .unwrap(),
        wallpaper_before,
        "the look changes the wallpaper"
    );
    assert!(automatic::prepare(&store).unwrap().is_none());
    undo(&mut app, applied.id.clone());
    assert!(!app.error, "{}", app.status);
    assert_ne!(
        store.latest_change().unwrap().map(|change| change.id),
        Some(applied.id),
        "the look was taken back"
    );
    assert_eq!(
        crate::desktop::wallpaper::WallpaperDraft::load(&store)
            .map(|draft| format!("{:?}", draft))
            .unwrap(),
        wallpaper_before
    );
    assert!(
        automatic::prepare(&store).unwrap().is_none(),
        "Undo acknowledges the colors it restored"
    );
}

#[test]
fn looks_header_undo_keeps_the_restored_colors() {
    looks_undo_keeps_restored_colors("looks_header_undo_keeps_the_restored_colors", |app, _| {
        app.refresh_latest_change();
        send_settings(app, Message::UndoDesktop);
    });
}

#[test]
fn looks_changes_put_back_keeps_the_restored_colors() {
    looks_undo_keeps_restored_colors(
        "looks_changes_put_back_keeps_the_restored_colors",
        |app, id| send_settings(app, Message::PutBackChange(id)),
    );
}

/// Captures the page at each offset in both Settings themes.
fn ready_capture(app: &Settings, native: &mut crate::native_test::Native, name: &str, y: f32) {
    native.scroll(app.settings_view(), "settings-content", y);
    for (theme, tone) in [
        (cosmic::Theme::dark(), "dark"),
        (cosmic::Theme::light(), "light"),
    ] {
        native.capture(
            app.settings_view(),
            &theme,
            &format!("ready-{name}-{}-{tone}", native.size.width),
        );
    }
}

/// The ready-made themes on Themes and their looks on Looks: each tile is
/// there, its preview draws its colors, and applying it, through the page
/// as people do, leaves the desktop wearing exactly the saved theme, in
/// dark and light mode.
#[test]
fn looks_ready_made_themes_and_looks_preview_and_apply_exactly() {
    use crate::desktop::profiles::themes::{
        self,
        tests::{SAVED, recorded},
    };
    let name = "looks_ready_made_themes_and_looks_preview_and_apply_exactly";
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
    let mut app = looks_desktop(&root);
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let size = Size::new(1280., 800.);
    send_settings(&mut app, Message::Resized(size));
    let mut native = crate::native_test::Native::new(size);
    let mode = |dark: bool| {
        seed(
            &root.join("cosmic-root/config/cosmic"),
            &[(
                "com.system76.CosmicTheme.Mode",
                "is_dark",
                if dark { "true" } else { "false" },
            )],
        );
    };
    send_settings(&mut app, Message::Page(Page::Themes));
    looks_drive(&mut app);
    for (id, _) in SAVED {
        assert!(
            native
                .try_bounds(app.settings_view(), &format!("preset-{id}"))
                .is_some(),
            "{id} has a tile on Themes"
        );
    }
    ready_capture(&app, &mut native, "themes-page", 0.);
    ready_capture(&app, &mut native, "themes-page-row", 330.);
    for (id, saved) in SAVED {
        let saved = crate::desktop::profiles::import(saved.as_bytes()).unwrap();
        let short = id.trim_start_matches("theme-");
        for dark in [true, false] {
            mode(dark);
            send_settings(&mut app, Message::Page(Page::Themes));
            looks_drive(&mut app);
            looks_select(&mut app, id);
            let tone = if dark { "dark" } else { "light" };
            // The preview draws the theme's own colors.
            let preview = app.profiles.preview().unwrap();
            let config = preview.config.as_ref().unwrap();
            assert_eq!(config.appearance.family, themes::family(&saved));
            assert_eq!(
                themes::LookColor::applied(&config.appearance),
                themes::LookColor::of(
                    &themes::named().iter().find(|p| p.id == id).unwrap().profile
                )
                .unwrap()
            );
            ready_capture(
                &app,
                &mut native,
                &format!("theme-{short}-{tone}-selected"),
                0.,
            );
            send_settings(&mut app, Message::Profiles(profiles::Message::Apply));
            looks_drive(&mut app);
            // Choosing it brings its colors; the dock and panel keep their
            // shape.
            let shapeless = |p: &crate::desktop::profiles::Profile| {
                let mut p = p.clone();
                themes::keep_bar_shape(&mut p);
                recorded(&p)
            };
            let captured = themes::capture(&store, "Applied").unwrap().profile;
            assert_eq!(
                shapeless(&captured),
                shapeless(&saved),
                "{id} in {tone} mode"
            );
            // With its own dock and panel, asked for, the desktop wears
            // exactly the saved theme.
            looks_send(&mut app, profiles::Message::UseStyleBars(id));
            send_settings(&mut app, Message::Profiles(profiles::Message::Apply));
            looks_drive(&mut app);
            let captured = themes::capture(&store, "Applied").unwrap().profile;
            assert_eq!(recorded(&captured), recorded(&saved), "{id} in {tone} mode");
            assert_eq!(
                themes::applied_named(&app.config.appearance).map(|p| p.id),
                Some(id)
            );
            send_settings(&mut app, Message::Page(Page::Themes));
            looks_drive(&mut app);
            ready_capture(
                &app,
                &mut native,
                &format!("theme-{short}-{tone}-applied"),
                0.,
            );
        }
    }
    // Looks: the gallery lists both, and each look wears its saved theme.
    mode(true);
    send_settings(&mut app, Message::Page(Page::DesktopProfiles));
    looks_send(
        &mut app,
        profiles::Message::Select(profiles::Selection::Current),
    );
    for id in ["deep-purple", "rainy-lake"] {
        let bounds = native_reveal(&app, &mut native, &format!("preset-{id}"));
        assert!(bounds.height > 0., "{id} has a tile on Looks");
    }
    for (theme, tone) in [
        (cosmic::Theme::dark(), "dark"),
        (cosmic::Theme::light(), "light"),
    ] {
        native.capture(
            app.settings_view(),
            &theme,
            &format!("ready-looks-gallery-{}-{tone}", size.width),
        );
    }
    for id in ["rainy-lake", "deep-purple"] {
        let saved = SAVED
            .iter()
            .find(|(theme, _)| *theme == format!("theme-{id}"))
            .map(|(_, text)| crate::desktop::profiles::import(text.as_bytes()).unwrap())
            .unwrap();
        // Looks are fitted to the preferences on each visit (a look without
        // weather turns a running effect off).
        app.profiles.open();
        looks_select(&mut app, id);
        let preview = app.profiles.preview().unwrap();
        let config = preview.config.as_ref().unwrap();
        assert_eq!(config.appearance.family, themes::family(&saved));
        looks_capture(&app, &mut native, &format!("ready-{id}"));
        send_settings(&mut app, Message::Profiles(profiles::Message::Apply));
        looks_drive(&mut app);
        let captured = themes::capture(&store, "Applied").unwrap().profile;
        assert_eq!(recorded(&captured), recorded(&saved), "the {id} look");
        assert_eq!(app.config.rain.enabled, id == "rainy-lake", "{id}");
    }
}

/// Spine's vertical panel over Islands: the review offers one explicit
/// choice that turns Islands off for the panel and applies, and Undo brings
/// Islands back.
fn looks_with_cold_icons(root: &std::path::Path) -> Settings {
    // Exercise the first apply after an upgrade, before any adjusted icons
    // have been generated. Their completion also has to write the panel.
    let icons = root.join("cosmic-root/icons/Cosmic");
    std::fs::create_dir_all(&icons).unwrap();
    std::fs::write(
        icons.join("index.theme"),
        "[Icon Theme]\nName=Cosmic\nDirectories=scalable\n",
    )
    .unwrap();
    looks_desktop(root)
}

#[test]
fn looks_cold_icons_keep_a_following_selection_out_of_the_commit() {
    use profiles::{Message as Edit, Selection};
    if desktop_test_child(
        "looks_cold_icons_keep_a_following_selection_out_of_the_commit",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let root = isolated_root();
    let mut app = looks_with_cold_icons(&root);
    looks_select(&mut app, "calm");
    let plan = app.profiles.plan().unwrap();
    let build = plan.icon_build().unwrap().clone();
    let label = plan.label();
    assert!(!build.ready());
    let store = app.profiles.store().unwrap().clone();
    crate::test_env::native_worker(store.fixture_root().unwrap(), true);
    let apply = app.update(Message::Profiles(Edit::Apply));
    assert!(app.native_busy);
    let next = Selection::Preset("evening");
    let select = app.update(Message::Profiles(Edit::Select(next.clone())));
    settle_settings(&mut app, Task::batch([apply, select]));
    assert!(!app.native_busy && build.ready());
    assert_eq!(store.latest_change().unwrap().unwrap().label, label);
    assert_eq!(app.profiles.selection(), &next);
    assert!(app.profiles.review_open());
}

#[test]
fn spine_offers_to_turn_off_islands_and_apply() {
    use crate::desktop::panels::{Anchor, PanelDraft, PanelKind};
    let name = "spine_offers_to_turn_off_islands_and_apply";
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
    let mut app = looks_with_cold_icons(&root);
    let key = crate::desktop::islands::key(PanelKind::Panel);
    let on = dock_islands_core::Settings {
        enabled: true,
        ..Default::default()
    };
    seed(
        &root.join("cosmic-root/config/cosmic"),
        &[(key.namespace(), key.key(), &ron::to_string(&on).unwrap())],
    );
    looks_select(&mut app, "spine");
    let plan = app.profiles.plan().unwrap();
    assert!(!plan.can_apply());
    assert!(plan.domains.iter().any(|part| part.islands_conflict));
    let check = |app: &mut Settings, size: Size| {
        send_settings(app, Message::Resized(size));
        let mut native = crate::native_test::Native::new(Size::new(size.width, size.height - 48.));
        looks_capture(app, &mut native, "spine-islands");
        let offer = native.bounds(app.settings_view(), "looks-islands-off");
        let viewport = native.bounds(app.settings_view(), "settings-viewport");
        assert!(
            offer.y >= viewport.y && offer.y + offer.height <= viewport.y + viewport.height,
            "Side panel choice must be visible at {size:?}: {offer:?} in {viewport:?}"
        );
        assert!(
            native
                .text_bounds(app.settings_view(), "Apply with a side panel")
                .width
                > 0.
        );
        native
    };
    let mut wide = check(&mut app, Size::new(1280., 800.));
    let store = app.profiles.store().unwrap().clone();
    let islands = |store: &crate::desktop::DesktopStore| {
        PanelDraft::load(store, PanelKind::Panel)
            .unwrap()
            .islands()
            .known()
            .map(|islands| islands.enabled)
    };
    assert_eq!(islands(&store), Some(true));
    native_click(&mut app, &mut wide, "look-leave-out-panel");
    looks_drive(&mut app);
    assert!(!app.profiles.included(Domain::Panel));
    assert!(app.profiles.can_apply());
    assert!(!app.profiles.can_apply_with_side_bars());
    // A delayed action from the previous review cannot apply the new choice.
    looks_send(&mut app, profiles::Message::ApplyWithoutIslands);
    assert!(app.profiles.review_open());
    assert_eq!(islands(&store), Some(true));
    looks_send(&mut app, profiles::Message::Include(Domain::Panel, true));
    let mut native = check(&mut app, Size::new(820., 600.));
    crate::test_env::native_worker(store.fixture_root().unwrap(), true);
    native_click(&mut app, &mut native, "looks-islands-off");
    let panel = PanelDraft::load(&store, PanelKind::Panel).unwrap();
    assert_eq!(
        panel.anchor().known(),
        Some(&Anchor::Left),
        "The first Apply must complete through the worker: {:?}",
        app.profiles.notice
    );
    assert_eq!(islands(&store), Some(false));
    looks_send(&mut app, profiles::Message::Undo);
    assert_eq!(islands(&store), Some(true));
    assert_ne!(
        PanelDraft::load(&store, PanelKind::Panel)
            .unwrap()
            .anchor()
            .known(),
        Some(&Anchor::Left)
    );
}

#[test]
fn looks_saved_picture_has_one_warning_with_both_recovery_actions() {
    use crate::desktop::profiles::{ProfileLibrary, preset};
    use crate::desktop::wallpaper::{bundled_dir, bundled_path};
    if desktop_test_child(
        "looks_saved_picture_has_one_warning_with_both_recovery_actions",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let root = isolated_root();
    let mut app = looks_desktop(&root);
    let store = app.profiles.store().unwrap().clone();
    let mut look = preset("calm").unwrap().profile;
    look.name = "My saved look".into();
    let picture = crate::settings::view::profiles::bundled_name(&look).unwrap();
    let path = bundled_path(&bundled_dir(&store), picture);
    let data = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    let library = ProfileLibrary::new(&store);
    let id = library.create(&look).unwrap();
    app.profiles.refresh();
    looks_send(
        &mut app,
        profiles::Message::Select(profiles::Selection::Saved(id.clone())),
    );
    looks_send(&mut app, profiles::Message::Include(Domain::Dock, false));
    let size = Size::new(820., 600.);
    send_settings(&mut app, Message::Resized(size));
    let mut native = crate::native_test::Native::new(Size::new(size.width, size.height - 48.));
    let viewport = native.bounds(app.settings_view(), "settings-viewport");
    for action in ["look-get-pictures", "look-leave-out-wallpaper"] {
        let rect = native.bounds(app.settings_view(), action);
        assert!(rect.y >= viewport.y && rect.y + rect.height <= viewport.y + viewport.height);
    }
    assert!(!app.profiles.can_apply());
    looks_capture(&app, &mut native, "saved-picture");
    std::fs::write(path, data).unwrap();
    send_settings(
        &mut app,
        Message::CommandDone("Built-in pictures checked".into(), Ok(())),
    );
    looks_drive(&mut app);
    assert!(app.profiles.can_apply(), "{:?}", app.profiles.notice);
    assert!(!app.profiles.included(Domain::Dock));
    assert_eq!(app.profiles.selection(), &profiles::Selection::Saved(id));
    assert!(
        native
            .try_bounds(app.settings_view(), "look-get-pictures")
            .is_none()
    );
}

/// A look whose picture isn't installed says so on its tile, and its
/// review offers to check again. Once the artwork is there the look uses it.
#[test]
fn looks_without_their_picture_offer_to_check_again() {
    let name = "looks_without_their_picture_offer_to_check_again";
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
    use cosmic::iced::{Event, mouse};
    let root = isolated_root();
    let mut app = open_isolated_editor(&root);
    let size = Size::new(1280., 800.);
    send_settings(&mut app, Message::Resized(size));
    send_settings(&mut app, Message::Page(Page::DesktopProfiles));
    looks_drive(&mut app);
    assert!(app.profiles.picture_missing("calm"));
    let mut native = crate::native_test::Native::new(size);
    native_reveal(&app, &mut native, "preset-calm");
    assert!(
        !native
            .text_all(
                app.settings_view(),
                crate::settings::view::profiles::PICTURE_MISSING
            )
            .is_empty()
    );
    looks_select(&mut app, "calm");
    assert!(
        !app.profiles
            .profile()
            .unwrap()
            .domains()
            .contains(&Domain::Wallpaper)
    );
    let button = native_reveal(&app, &mut native, "look-get-pictures");
    assert!(
        !native
            .text_all(app.settings_view(), "Check again")
            .is_empty()
    );
    let mut sent = Vec::new();
    for event in [
        mouse::Event::CursorMoved {
            position: button.center(),
        },
        mouse::Event::ButtonPressed(mouse::Button::Left),
        mouse::Event::ButtonReleased(mouse::Button::Left),
    ] {
        sent.extend(
            native
                .event(app.settings_view(), Event::Mouse(event), button.center())
                .0,
        );
    }
    assert!(
        matches!(sent.as_slice(), [Message::CheckPictures]),
        "{sent:?}"
    );
    looks_capture(&app, &mut native, "looks-get-the-pictures");
    looks_send(&mut app, profiles::Message::Include(Domain::Panel, false));
    // The package supplies the pictures before the next check.
    let store = app.desktop.store().unwrap().clone();
    let bundled = crate::desktop::wallpaper::bundled_dir(&store);
    std::fs::create_dir_all(&bundled).unwrap();
    for (name, _) in crate::desktop::wallpaper::BUNDLED {
        let _ = std::fs::copy(
            crate::desktop::wallpaper::bundled_path(
                &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/wallpapers"),
                name,
            ),
            crate::desktop::wallpaper::bundled_path(&bundled, name),
        );
    }
    send_settings(
        &mut app,
        Message::CommandDone("Built-in pictures checked".into(), Ok(())),
    );
    looks_drive(&mut app);
    assert!(!app.profiles.picture_missing("calm"));
    assert!(
        !app.profiles.included(Domain::Panel),
        "getting a picture reselected the panel"
    );
    assert_eq!(
        app.profiles.selection(),
        &profiles::Selection::Preset("calm")
    );
    assert!(
        app.profiles
            .profile()
            .unwrap()
            .domains()
            .contains(&Domain::Wallpaper)
    );
    assert!(
        native
            .try_bounds(app.settings_view(), "look-get-pictures")
            .is_none()
    );
}

#[test]
fn looks_picture_repair_keeps_the_chosen_layout_and_review_history() {
    if desktop_test_child(
        "looks_picture_repair_keeps_the_chosen_layout_and_review_history",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    use crate::desktop::{profiles::SIGNATURE, wallpaper};
    use profiles::Message as Edit;
    let root = isolated_root();
    let mut app = open_isolated_editor(&root);
    send_settings(&mut app, Message::Page(Page::DesktopProfiles));
    looks_drive(&mut app);
    looks_select(&mut app, SIGNATURE);
    assert!(app.profiles.picture_missing(SIGNATURE));
    looks_send(&mut app, Edit::SignatureLayout(Some([1440., 800.])));
    looks_send(&mut app, Edit::Include(Domain::Dock, false));
    let before = app.profiles.selected_domains();
    let arrangement = app
        .profiles
        .profile()
        .unwrap()
        .widget_layout
        .clone()
        .unwrap();
    let store = app.desktop.store().unwrap().clone();
    let pictures = wallpaper::bundled_dir(&store);
    std::fs::create_dir_all(&pictures).unwrap();
    let installed = wallpaper::bundled_path(&pictures, SIGNATURE);
    std::fs::copy(
        wallpaper::bundled_path(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/wallpapers"),
            SIGNATURE,
        ),
        &installed,
    )
    .unwrap();
    app.profiles.refit(&app.config);
    looks_drive(&mut app);
    assert!(!app.profiles.picture_missing(SIGNATURE));
    let mut expected = before;
    expected.insert(Domain::Wallpaper);
    assert_eq!(app.profiles.selected_domains(), expected);
    assert_eq!(
        app.profiles.profile().unwrap().widget_layout.as_ref(),
        Some(&arrangement)
    );
    assert!(app.profiles.undo_step());
    assert!(app.profiles.included(Domain::Dock));
    assert!(app.profiles.signature_selected());
    assert!(app.profiles.selected_domains().contains(&Domain::Wallpaper));
}

/// Carry the native widget cache across pages containing repeated previews.
#[test]
fn appearance_navigation_preserves_valid_widget_state() {
    let name = "appearance_navigation_preserves_valid_widget_state";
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
    Config::save_changes(serde_json::json!({
        "enabled_widgets": ["music", "focus"],
        "recipes": {
            "music": crate::recipes::Recipe::template(crate::recipes::Kind::Music, 0),
            "focus": crate::recipes::Recipe::template(crate::recipes::Kind::Focus, 0)
        }
    }))
    .unwrap();
    let mut app = looks_desktop(&root);
    let size = Size::new(1280., 900.);
    send_settings(&mut app, Message::Resized(size));
    for backend in ["tiny-skia", "wgpu"] {
        let mut native = crate::native_test::Native::with_backend(size, backend);
        for page in [
            Page::Overview,
            Page::Themes,
            Page::DesktopProfiles,
            Page::Themes,
        ] {
            send_settings(&mut app, Message::Page(page));
            looks_drive(&mut app);
            native.render(app.settings_view(), &cosmic::Theme::dark());
            native.event(
                app.settings_view(),
                cosmic::iced::Event::Window(cosmic::iced::window::Event::RedrawRequested(
                    std::time::Instant::now(),
                )),
                cosmic::iced::Point::ORIGIN,
            );
            native.focus_stops(app.settings_view());
        }
    }
}

/// Appearance starts with looks, names what looks, themes and styles each
/// change, calls the time of day page by its name, and on a fresh install
/// marks Soft, the style the widgets are drawn in, as Current.
#[test]
fn appearance_starts_with_widget_styles_and_keeps_whole_looks_reachable() {
    let name = "appearance_starts_with_widget_styles_and_keeps_whole_looks_reachable";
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
    let mut app = looks_desktop(&root);
    assert_eq!(app.config.appearance.family, None);
    let size = Size::new(1280., 900.);
    send_settings(&mut app, Message::Resized(size));
    send_settings(&mut app, Message::Page(Page::Themes));
    looks_drive(&mut app);
    let mut native = crate::native_test::Native::new(size);
    // A style is visible immediately. The native bar editors follow the
    // preview, and whole-desktop replacements are still available below.
    let viewport = native.bounds(app.settings_view(), "settings-viewport");
    let soft = native.bounds(app.settings_view(), "preset-theme-soft");
    assert!(soft.y >= viewport.y && soft.y + soft.height <= viewport.y + viewport.height);
    let dock = native.bounds(app.settings_view(), "style-dock-layout");
    let look = native.bounds(app.settings_view(), "appearance-look-halcyon");
    assert!(soft.y < dock.y && dock.y < look.y);
    let text = native.all_text(app.settings_view());
    for line in [
        "A whole new desktop at once: wallpaper, style, widgets, dock and panel",
        "Colors for widgets, windows, the dock and panel",
        "Styles change widget shapes, fonts and finishes. Your layout stays in place.",
        "Time of day",
    ] {
        assert!(text.iter().any(|t| t == line), "{line}: {text:?}");
    }
    assert!(!text.iter().any(|t| t == "Style by time of day"));
    // Nothing chosen yet: Soft is what the widgets look like.
    let current = native.text_bounds(app.settings_view(), "Current");
    assert!(soft.contains(current.center()), "{current:?} in {soft:?}");
    looks_capture(&app, &mut native, "appearance-looks-first");
    // Choosing a style keeps the dock and panel's shape, says so, and
    // offers the style's own, which applies as one more change.
    use crate::desktop::panels::{PanelDraft, PanelKind};
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let floating = || {
        PanelDraft::load(&store, PanelKind::Dock)
            .unwrap()
            .floating()
    };
    let before = floating();
    looks_select(&mut app, "theme-soft");
    send_settings(&mut app, Message::Profiles(profiles::Message::Apply));
    looks_drive(&mut app);
    assert_eq!(
        app.config.appearance.family,
        Some(crate::desktop_theme::Family::Soft)
    );
    assert_eq!(floating(), before);
    send_settings(&mut app, Message::Page(Page::Themes));
    looks_drive(&mut app);
    native_reveal(&app, &mut native, "appearance-style-bars");
    assert!(
        !native
            .text_all(app.settings_view(), "Use this style’s dock and panel")
            .is_empty()
    );
    looks_capture(&app, &mut native, "appearance-style-bars");
    looks_send(&mut app, profiles::Message::UseStyleBars("theme-soft"));
    send_settings(&mut app, Message::Profiles(profiles::Message::Apply));
    looks_drive(&mut app);
    assert_eq!(floating().known(), Some(&true));
    send_settings(&mut app, Message::Page(Page::Themes));
    looks_drive(&mut app);
    assert!(
        native
            .try_bounds(app.settings_view(), "appearance-style-bars")
            .is_none()
    );
    // A look's picture opens it in Looks.
    native_click(&mut app, &mut native, "appearance-look-halcyon");
    assert_eq!(app.page, Page::DesktopProfiles);
    assert_eq!(
        app.profiles.selection(),
        &profiles::Selection::Preset("halcyon")
    );
    // Search keeps them apart: a theme is a set of colors.
    let hits = navigation::search("theme");
    let themes = hits.iter().position(|hit| hit.label == "Themes");
    assert!(themes.is_some_and(|at| at < 3), "{hits:?}");
    assert!(
        hits.iter()
            .position(|hit| hit.label == "Widget style")
            .is_none_or(|at| Some(at) > themes),
        "{hits:?}"
    );
    assert!(
        navigation::search("glass tinted")
            .iter()
            .any(|hit| hit.label == "Widget style")
    );
}

#[test]
fn visual_editor_edits_the_picture_and_keeps_the_desktop_until_review() {
    use crate::rain::GlassMode;
    use profiles::studio::Edit as Studio;
    use visual::{Action as V, Change as Paint, Dial, Tab};
    if desktop_test_child(
        "visual_editor_edits_the_picture_and_keeps_the_desktop_until_review",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let root = isolated_root();
    let mut app = looks_desktop(&root);
    let original = fixture_files(&root.join("cosmic-root"));
    let disk = std::fs::read(Config::path().unwrap()).unwrap();
    let size = Size::new(1280., 800.);
    send_settings(&mut app, Message::Resized(size));
    send_settings(&mut app, Message::Page(Page::Themes));
    looks_drive(&mut app);
    let backend = if std::env::var_os("HALCYON_RAIN_GPU_TEST").is_some() {
        "wgpu"
    } else {
        "tiny-skia"
    };
    let mut native = crate::native_test::Native::with_backend(Size::new(1280., 752.), backend);
    native_click(&mut app, &mut native, "theme-visual-editor");
    looks_drive(&mut app);
    assert_eq!(app.page, Page::DesktopProfiles);
    assert!(app.visual.open);
    let config = |app: &Settings| app.profiles.preview().unwrap().config.clone().unwrap();
    let before = config(&app);
    let card = Widget::ALL
        .into_iter()
        .find(|w| {
            native
                .try_bounds(app.settings_view(), &format!("visual-card-{}", w.key()))
                .is_some()
        })
        .expect("clickable desktop card");
    native_click(
        &mut app,
        &mut native,
        &format!("visual-card-{}", card.key()),
    );
    assert_eq!(app.visual.target, Some(card));
    assert!(
        native
            .try_bounds(app.settings_view(), "visual-liquid-glass")
            .is_none()
    );
    native_click(&mut app, &mut native, "visual-smoked-glass");
    looks_drive(&mut app);
    let first = config(&app);
    let own = |app: &Settings| config(app).rain.finishes.individual(card).unwrap();
    assert_eq!(own(&app).mode, GlassMode::SmokedGlass);
    let mut rest = first.rain.clone();
    rest.finishes
        .set_individual(card, before.rain.finishes.individual(card));
    assert_eq!(rest, before.rain);
    send_settings(&mut app, Message::Visual(V::Tab(Tab::Surface)));
    native_reveal(&app, &mut native, "visual-background");
    let borderless = Paint::Surface(Some(crate::desktop_theme::Surface::Transparent));
    send_settings(&mut app, Message::Visual(V::Set(borderless)));
    looks_drive(&mut app);
    let bare = config(&app);
    assert!(bare.borderless_widgets(), "{:?}", app.profiles.notice);
    assert_eq!(bare.palette().background.a, 0.);
    assert!(visual::glass(&bare, Some(card)).is_none());
    assert_eq!(bare.rain, first.rain);
    studio_capture(&app, &mut native, "visual-borderless", 0.);
    native_reveal(&app, &mut native, "visual-borderless-contrast");
    send_settings(
        &mut app,
        Message::Visual(V::Set(Paint::ContrastAssist(true))),
    );
    looks_drive(&mut app);
    let assisted = config(&app);
    assert!(!assisted.borderless_widgets());
    assert!(assisted.palette().background.a > 0.);
    assert_eq!(assisted.appearance.surface, bare.appearance.surface);
    studio_send(&mut app, Studio::Undo);
    assert_eq!(config(&app).appearance, bare.appearance);
    studio_send(&mut app, Studio::Undo);
    assert_eq!(config(&app).appearance, first.appearance);
    assert_eq!(visual::glass(&config(&app), Some(card)), Some(own(&app)));
    send_settings(&mut app, Message::Visual(V::Tab(Tab::Glass)));
    for value in [5, 11, 18] {
        send_settings(
            &mut app,
            Message::Visual(V::Try(Paint::Set(Dial::Blur, value, Some(card)))),
        );
        assert_eq!(config(&app).rain, first.rain);
    }
    send_settings(&mut app, Message::Visual(V::Commit));
    looks_drive(&mut app);
    assert_eq!(own(&app).blur, 18);
    studio_send(&mut app, Studio::Undo);
    assert_eq!(config(&app).rain, first.rain);
    studio_send(&mut app, Studio::Redo);
    assert_eq!(own(&app).blur, 18);
    studio_capture(&app, &mut native, "visual", 0.);
    use cosmic::iced::{Event, mouse};
    let press = native.bounds(app.settings_view(), "visual-hold").center();
    let point = |app: &mut Settings, native: &mut crate::native_test::Native, event| {
        for message in native.event(app.settings_view(), Event::Mouse(event), press).0 {
            send_settings(app, message);
        }
    };
    point(&mut app, &mut native, mouse::Event::CursorMoved { position: press });
    point(&mut app, &mut native, mouse::Event::ButtonPressed(mouse::Button::Left));
    assert!(app.visual.compare);
    assert!(
        native
            .try_bounds(app.settings_view(), "profile-scene-current")
            .is_some()
    );
    point(&mut app, &mut native, mouse::Event::ButtonReleased(mouse::Button::Left));
    assert!(!app.visual.compare);
    send_settings(&mut app, Message::Visual(V::Compare(true)));
    send_settings(&mut app, Message::Visual(V::CancelGesture));
    assert!(!app.visual.compare);
    let visits = [
        Paint::Family(crate::desktop_theme::Family::Soda),
        Paint::Set(Dial::Radius, 19, None),
        Paint::Set(Dial::Opacity, 73, None),
        Paint::Set(Dial::Outline, 31, None),
        Paint::Set(Dial::Tint, 58, None),
        Paint::Shadow(Some(crate::desktop_theme::Shadow::Glow)),
        Paint::Font(false, Some("Noto Sans".to_string())),
        Paint::Accent([144, 199, 225]),
    ];
    for change in visits {
        send_settings(&mut app, Message::Visual(V::Set(change)));
        looks_drive(&mut app);
        assert!(
            !matches!(app.profiles.notice, Some(desktop::Notice::Error(_))),
            "{:?}",
            app.profiles.notice
        );
    }
    let edited = config(&app);
    assert_eq!(edited.appearance.corner_radius, 19);
    assert_eq!(edited.appearance.opacity, 73);
    assert_eq!(
        edited.appearance.widget_shadow,
        Some(crate::desktop_theme::Shadow::Glow)
    );
    assert_eq!(edited.widget_font.as_deref(), Some("Noto Sans"));
    assert_eq!(edited.appearance.accent, Some([144, 199, 225]));
    for width in [820., 1280.] {
        let height = if width == 820. { 600. } else { 800. };
        let mut ui =
            crate::native_test::Native::with_backend(Size::new(width, height - 48.), backend);
        send_settings(&mut app, Message::Resized(Size::new(width, height)));
        for (tab, id, tag) in [
            (Tab::Surface, "visual-outline", "cards"),
            (Tab::Type, "visual-tabs", "fonts"),
            (Tab::Glass, "visual-curve", "glass"),
        ] {
            send_settings(&mut app, Message::Visual(V::Tab(tab)));
            studio_capture(&app, &mut ui, &format!("visual-{tag}"), 0.);
            native_reveal(&app, &mut ui, id);
        }
    }
    assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), disk);
    assert_eq!(fixture_files(&root.join("cosmic-root")), original);
    studio_send(
        &mut app,
        Studio::Pick(
            profiles::studio::Element::Wallpaper,
            profiles::studio::Pick::Wallpaper("halcyon-paper"),
        ),
    );
    let palette = app.profiles.visible_palette().expect("candidate wallpaper");
    let expected =
        crate::desktop::wallpaper::automatic::recommended_for(palette, edited.appearance.family)
            .unwrap();
    let light = crate::desktop::wallpaper::automatic::light(palette);
    send_settings(&mut app, Message::Visual(V::Generate));
    looks_drive(&mut app);
    let matched = config(&app);
    assert_eq!(matched.appearance.accent, Some(expected));
    assert!(matched.appearance.wallpaper_colors);
    assert_eq!(matched.appearance.wallpaper_light, light);
    assert_eq!(matched.appearance.widget_tint, if light { 60 } else { 78 });
    studio_send(&mut app, Studio::Name("Soft evening".into()));
    studio_send(&mut app, Studio::Save);
    assert!(app.profiles.studio.as_ref().unwrap().saved().is_some());
    assert_eq!(own(&app).blur, 18);
    studio_send(&mut app, Studio::Review(true));
    assert!(app.profiles.studio.as_ref().unwrap().reviewing);
    studio_send(&mut app, Studio::Review(false));
    assert!(app.visual.open);
    send_settings(&mut app, Message::Escape);
    assert!(!app.visual.open);
    assert_eq!(config(&app).rain, edited.rain);
    assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), disk);
}

#[test]
fn appearance_edits_only_touched_fields_and_keeps_its_own_draft() {
    use profiles::studio::{Edit as Studio, Start};
    use visual::{Action as V, Change as Paint};

    if desktop_test_child(
        "appearance_edits_only_touched_fields_and_keeps_its_own_draft",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let root = isolated_root();
    let mut app = looks_desktop(&root);
    studio_send(&mut app, Studio::Start(Start::Plain));
    studio_send(&mut app, Studio::Name("A separate Look".into()));
    let original = fixture_files(&root.join("cosmic-root"));
    let disk = std::fs::read(Config::path().unwrap()).unwrap();
    let size = Size::new(644., 484.);
    send_settings(&mut app, Message::Resized(size));
    send_settings(&mut app, Message::Page(Page::AppearanceMenu));
    looks_drive(&mut app);
    assert!(app.profiles.studio.is_none());
    let mut frame = crate::native_test::Native::new(size);
    let tab = |app: &mut Settings, frame: &mut crate::native_test::Native, tab: &str| {
        native_click(app, frame, &format!("visual-tab-{tab}"));
        frame.bounds(app.settings_view(), "studio-preview");
    };
    for name in ["wallpaper", "surface", "colors", "glass", "more", "style"] {
        tab(&mut app, &mut frame, name);
    }
    assert!(app.profiles.studio.is_none(), "Browsing must be read-only");
    native_click(&mut app, &mut frame, "visual-style-outline");
    looks_drive(&mut app);
    assert_eq!(
        app.profiles
            .preview()
            .unwrap()
            .config
            .as_ref()
            .unwrap()
            .appearance
            .family,
        Some(crate::desktop_theme::Family::Outline),
        "{:?}",
        app.profiles.notice
    );
    let look = app.profiles.profile().unwrap();
    assert_eq!(look.name, "Desktop appearance");
    assert_eq!(look.domains().len(), 1);
    let style = look.widget_style.as_ref().unwrap();
    assert_eq!(style.as_object().unwrap().len(), 1);
    assert!(style.get("appearance").is_some());
    frame.capture(
        app.settings_view(),
        &cosmic::Theme::dark(),
        "appearance-compact-draft",
    );
    tab(&mut app, &mut frame, "surface");
    let material = crate::materials::Kind::Liquid;
    send_settings(
        &mut app,
        Message::Visual(V::Set(Paint::Material(Some(material)))),
    );
    looks_drive(&mut app);
    let config = app.profiles.preview().unwrap().config.as_ref().unwrap();
    assert_eq!(config.materials.widgets.unwrap().kind, material);
    assert!(
        app.profiles
            .profile()
            .unwrap()
            .widget_style
            .as_ref()
            .unwrap()
            .pointer("/materials/shared")
            .is_none()
    );
    tab(&mut app, &mut frame, "wallpaper");
    native_click(&mut app, &mut frame, "visual-wallpaper-halcyon-ridge");
    looks_drive(&mut app);
    assert!(app.profiles.profile().unwrap().wallpaper.is_some());
    native_click(&mut app, &mut frame, "preview-undo");
    looks_drive(&mut app);
    assert!(app.profiles.profile().unwrap().wallpaper.is_none());
    let saved = app.profiles.profile().unwrap().clone();
    send_settings(&mut app, Message::Page(Page::DesktopProfiles));
    assert_eq!(app.profiles.profile().unwrap().name, "A separate Look");
    send_settings(&mut app, Message::Page(Page::AppearanceMenu));
    looks_drive(&mut app);
    assert_eq!(app.profiles.profile(), Some(&saved));
    native_click(&mut app, &mut frame, "studio-review");
    assert!(app.profiles.studio.as_ref().unwrap().reviewing);
    assert!(
        frame
            .try_bounds(app.settings_view(), "looks-sample-windows")
            .is_none()
    );
    send_settings(&mut app, Message::Back);
    assert!(!app.profiles.studio.as_ref().unwrap().reviewing);
    native_click(&mut app, &mut frame, "studio-close");
    assert!(app.profiles.studio.is_none());
    assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), disk);
    assert_eq!(fixture_files(&root.join("cosmic-root")), original);
}
