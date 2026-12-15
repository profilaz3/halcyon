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
    app.profiles = profiles::ProfilesEditor::default();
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
        let icons = app.profiles.take_icon_jobs();
        let art = app.profiles.take_icon_art_jobs();
        if backdrops.is_empty() && themes.is_empty() && icons.is_empty() && art.is_empty() {
            return;
        }
        for job in art {
            app.profiles.update(profiles::Message::IconArt(job.run()));
        }
        for job in icons {
            app.profiles.update(job.run());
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
    assert_eq!(app.apply_label(), "Apply 2 of 6 parts");
    assert!(app.profiles.plan().unwrap().patch().keys().all(|key| {
        !key.namespace().starts_with("com.system76.CosmicTheme")
            && key.namespace() != "com.system76.CosmicBackground"
    }));
    pick(&mut app, &mut native, "setup-include-widgetlayout");
    assert_eq!(app.apply_label(), "Apply 3 of 6 parts");
    pick(&mut app, &mut native, "looks-theme-colors");
    assert_eq!(app.apply_label(), "Apply 5 of 6 parts");
    let domains = app.profiles.selected_domains();
    assert!(domains.contains(&Domain::Appearance));
    assert!(domains.contains(&Domain::Wallpaper));
    assert!(!domains.contains(&Domain::Dock));
    assert!(domains.contains(&Domain::WidgetLayout));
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
    let mut app = looks_desktop(&root);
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
    let size = Size::new(1280., 800.);
    send_settings(&mut app, Message::Resized(size));
    let mut native = crate::native_test::Native::new(size);
    let offer = native.text_bounds(app.settings_view(), "Turn off Islands and apply Spine");
    assert!(offer.width > 0.);
    looks_capture(&app, &mut native, "spine-islands");
    let store = app.profiles.store().unwrap().clone();
    let islands = |store: &crate::desktop::DesktopStore| {
        PanelDraft::load(store, PanelKind::Panel)
            .unwrap()
            .islands()
            .known()
            .map(|islands| islands.enabled)
    };
    assert_eq!(islands(&store), Some(true));
    looks_send(&mut app, profiles::Message::ApplyWithoutIslands);
    let panel = PanelDraft::load(&store, PanelKind::Panel).unwrap();
    assert_eq!(panel.anchor().known(), Some(&Anchor::Left));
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

/// A look whose picture isn't installed says so on its tile, and its
/// review offers Get the pictures, the job Wallpaper's Get more pictures
/// runs. Once the pictures are there, the look plans with its picture.
#[test]
fn looks_without_their_picture_offer_to_get_the_pictures() {
    let name = "looks_without_their_picture_offer_to_get_the_pictures";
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
        native
            .text_all(app.settings_view(), "Reinstall Halcyon to restore them.")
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
        matches!(sent.as_slice(), [Message::GetPictures]),
        "{sent:?}"
    );
    looks_capture(&app, &mut native, "looks-get-the-pictures");
    // What the job leaves behind: Halcyon's pictures, then its result.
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
        Message::CommandDone("Bundled wallpapers reinstalled".into(), Ok(())),
    );
    looks_drive(&mut app);
    assert!(!app.profiles.picture_missing("calm"));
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
