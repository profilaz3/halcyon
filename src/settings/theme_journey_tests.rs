//! First-use and Themes journeys rendered by the production Settings view in
//! the headless native renderer. Every run uses a private fixture: the user's
//! preferences, desktop and accounts are never read or written.
use super::*;
use crate::native_test::Native;

/// Runs `name` again in a child process with private XDG, config and desktop
/// roots, like the other native Settings regressions.
fn child(name: &str, config: &str) -> bool {
    if std::env::var("DESKTOP_CARDS_UX_TEST").as_deref() == Ok(name) {
        return false;
    }
    let root = std::env::temp_dir().join(format!("cards-journey-{}-{name}", std::process::id()));
    for dir in ["config", "data", "cache", "state", "desktop"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    std::fs::write(root.join("config.json"), config).unwrap();
    let result = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &format!("settings::theme_journey_tests::{name}")])
        .env("DESKTOP_CARDS_UX_TEST", name)
        .env("DESKTOP_CARDS_CONFIG", root.join("config.json"))
        .env("DESKTOP_CARDS_DESKTOP_ROOT", root.join("desktop"))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .env("XDG_STATE_HOME", root.join("state"))
        .env("GSETTINGS_BACKEND", "memory")
        .output()
        .unwrap();
    std::fs::remove_dir_all(root).unwrap();
    assert!(
        result.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    true
}

fn desktop_root() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("DESKTOP_CARDS_DESKTOP_ROOT").unwrap())
}

/// Writes one COSMIC user value inside the private fixture root.
fn cosmic(namespace: &str, version: u64, key: &str, value: &str) {
    let dir = desktop_root()
        .join("config/cosmic")
        .join(namespace)
        .join(format!("v{version}"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(key), value).unwrap();
}

fn wallpaper(path: &std::path::Path) {
    use crate::desktop::wallpaper as backgrounds;
    cosmic(
        backgrounds::NAMESPACE,
        1,
        "all",
        &ron::to_string(&backgrounds::BgEntry::new(
            "all",
            backgrounds::BgSource::Path(path.to_path_buf()),
        ))
        .unwrap(),
    );
    cosmic(backgrounds::NAMESPACE, 1, "same-on-all", "true");
}

/// The state the user reported: a dark accent from an exact wallpaper swatch
/// on both COSMIC variants, and an older custom active-window outline.
fn reported_cosmic_state(dark: bool) {
    for variant in ["Dark", "Light"] {
        cosmic(
            &format!("com.system76.CosmicTheme.{variant}.Builder"),
            2,
            "accent",
            "Some(\"#40352CFF\")",
        );
    }
    cosmic(
        "com.system76.CosmicTheme.Dark.Builder",
        2,
        "window_hint",
        "Some(\"#63D0DFFF\")",
    );
    cosmic(
        "com.system76.CosmicTheme.Mode",
        1,
        "is_dark",
        &dark.to_string(),
    );
}

/// Background work runs synchronously here, as the app's task runner would.
fn drive(app: &mut Settings) {
    for _ in 0..32 {
        let wallpaper = app.wallpaper.take_jobs();
        let backdrops = app.profiles.take_jobs();
        let themes = app.profiles.take_theme_jobs();
        if wallpaper.is_empty() && backdrops.is_empty() && themes.is_empty() {
            return;
        }
        for job in wallpaper {
            app.wallpaper.update(job.run());
        }
        for job in themes {
            app.profiles.update(job.run());
        }
        for job in backdrops {
            app.profiles.update(job.run());
        }
    }
}

/// Navigates like the sidebar, then reopens the editors whose background
/// work `update` turned into tasks this fixture never launches.
fn goto(app: &mut Settings, page: Page) {
    let _ = app.update(Message::Page(page));
    app.profiles = Box::default();
    app.profiles.open();
    app.profiles.open_home();
    if matches!(page, Page::DesktopWallpaper | Page::Appearance) {
        app.wallpaper = wallpaper::WallpaperEditor::default();
        app.wallpaper.open();
    }
    drive(app);
}

fn themes(app: &mut Settings, message: profiles::Message) {
    let _ = app.profiles.update(message);
    drive(app);
}

fn click(app: &mut Settings, native: &mut Native, id: &str) {
    use cosmic::iced::{Event, mouse};
    let bounds = super::tests::native_reveal(app, native, id);
    let mut emitted = false;
    for event in [
        mouse::Event::CursorMoved {
            position: bounds.center(),
        },
        mouse::Event::ButtonPressed(mouse::Button::Left),
        mouse::Event::ButtonReleased(mouse::Button::Left),
    ] {
        for message in native
            .event(app.settings_view(), Event::Mouse(event), bounds.center())
            .0
        {
            emitted = true;
            let _ = app.update(message);
        }
    }
    assert!(emitted, "{id} emits a native input message");
    drive(app);
}

fn prefix() -> String {
    std::env::var("DESKTOP_CARDS_JOURNEY_PREFIX").unwrap_or_else(|_| "journey".into())
}

/// The page top, then each further screenful the viewport can show.
fn capture_page(app: &Settings, size: Size, theme: &cosmic::Theme, name: &str, screens: usize) {
    let mut native = Native::new(size);
    let _ = native.render(app.settings_view(), theme);
    for screen in 0..screens {
        native.scroll(
            app.settings_view(),
            "settings-content",
            screen as f32 * (size.height - 180.),
        );
        native.capture(
            app.settings_view(),
            theme,
            &format!("{}-{name}-{}-{screen}", prefix(), size.width),
        );
    }
}

const FIRST_RUN: &str = r#"{"enabled_widgets":["clock","calendar","weather","devbox","projects"],"location":{"name":"Sample city","latitude":45.0,"longitude":16.0}}"#;
const REPORTED: &str = r#"{"setup_dismissed":true,"theme":"amber","enabled_widgets":["clock","calendar","weather","devbox","projects"],"location":{"name":"Sample city","latitude":45.0,"longitude":16.0},"appearance":{"opacity":92,"corner_radius":24,"border_opacity":20,"color_source":"custom","accent":[64,53,44],"sync_colors":true,"wallpaper_colors":true}}"#;

fn amber() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/wallpapers/amber.jpg")
}

#[test]
fn journey_first_run_setup_and_themes() {
    if child("journey_first_run_setup_and_themes", FIRST_RUN) {
        return;
    }
    wallpaper(&amber());
    reported_cosmic_state(true);
    for size in [Size::new(1024., 720.), Size::new(820., 600.)] {
        let (mut app, _) = Settings::init(Core::default(), Page::Overview);
        let _ = app.update(Message::Resized(size));
        goto(&mut app, Page::Overview);
        drive(&mut app);
        capture_page(&app, size, &cosmic::Theme::dark(), "setup", 2);
        goto(&mut app, Page::Themes);
        capture_page(&app, size, &cosmic::Theme::dark(), "themes-first", 3);
    }
}

#[test]
fn compare_wallpaper_styles_without_changing_the_desktop() {
    use crate::desktop_theme::Family;
    use profiles::trial::{Picture, Trial};
    if child(
        "compare_wallpaper_styles_without_changing_the_desktop",
        REPORTED,
    ) {
        return;
    }
    wallpaper(&amber());
    reported_cosmic_state(true);
    let (mut app, _) = Settings::init(Core::default(), Page::Themes);
    goto(&mut app, Page::Themes);
    let path = Config::path().unwrap();
    let before = std::fs::read(&path).unwrap();
    let dark = cosmic::Theme::dark();
    for size in [
        Size::new(1180., 965.),
        Size::new(810., 590.),
        Size::new(640., 540.),
    ] {
        let mut native = Native::new(size);
        let _ = app.update(Message::Resized(size));
        click(&mut app, &mut native, "compare-styles");
        for family in Family::FEATURED {
            click(&mut app, &mut native, &format!("compare-{}", family.id()));
            let trial = app.style_trial.unwrap();
            assert_eq!(trial.family, family);
            assert_eq!(trial.photo(), family.picture());
            assert!(
                native
                    .try_bounds(app.settings_view(), "compare-apply")
                    .is_some()
            );
            if size.width > 1000. {
                native.capture(
                    app.settings_view(),
                    &dark,
                    &format!("style-{}", family.id()),
                );
            }
        }
        click(&mut app, &mut native, "compare-current");
        click(&mut app, &mut native, "compare-ink");
        assert_eq!(app.style_trial.unwrap().picture, Picture::Current);
        assert_eq!(app.style_trial.unwrap().photo(), None);
        click(&mut app, &mut native, "compare-paired");
        assert_eq!(app.style_trial.unwrap().photo(), Family::Ink.picture());
        click(&mut app, &mut native, "compare-picture-treeline");
        click(&mut app, &mut native, "compare-aurora");
        assert_eq!(
            app.style_trial.unwrap().picture,
            Picture::Bundled("treeline")
        );
        let trial = Trial {
            tint: 30,
            ..app.style_trial.unwrap()
        };
        let _ = app.update(Message::CompareStyle(Some(trial)));
        assert_eq!(app.style_trial, Some(trial));
        assert!(!app.theme_instant);
        native.capture(
            app.settings_view(),
            &cosmic::Theme::light(),
            &format!("style-small-{}", size.width),
        );
        let _ = app.escape();
        assert!(app.style_trial.is_none());
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }
}

#[test]
fn comparing_styles_names_the_saved_place_or_no_city() {
    if child("comparing_styles_names_the_saved_place_or_no_city", REPORTED) {
        return;
    }
    wallpaper(&amber());
    reported_cosmic_state(true);
    let (mut app, _) = Settings::init(Core::default(), Page::Themes);
    goto(&mut app, Page::Themes);
    let size = Size::new(1180., 965.);
    let _ = app.update(Message::Resized(size));
    let mut native = Native::new(size);
    click(&mut app, &mut native, "compare-styles");
    let shown = native.pictured_text(app.settings_view());
    assert!(shown.iter().any(|t| t == "Sample city"), "{shown:?}");
    app.config.location = None;
    let shown = native.pictured_text(app.settings_view());
    assert!(!shown.iter().any(|t| t == "Sample city"), "{shown:?}");
    assert!(shown.iter().any(|t| t == "Weather"), "{shown:?}");
}

#[test]
fn compare_applies_the_selected_cards_and_preserves_tint_on_a_quick_change() {
    use super::tests::{native_click, send_settings};
    use crate::desktop::wallpaper::{WallpaperDraft, automatic, bundled_dir, bundled_path};
    use crate::desktop_theme::Family;
    let config = r#"{
        "setup_dismissed":true,"enabled_widgets":["clock","weather","devbox"],
        "appearance":{"family":"dark_glass","surface":"panel","opacity":37,"corner_radius":28,
            "border_opacity":10,"accent":[137,223,255],"overrides":271,"widget_tint":41},
        "clock":{"show_date":true,"format_24h":false},"future":{"untouched":true}
    }"#;
    if child(
        "compare_applies_the_selected_cards_and_preserves_tint_on_a_quick_change",
        config,
    ) {
        return;
    }
    wallpaper(&amber());
    reported_cosmic_state(true);
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let picture = bundled_path(&bundled_dir(&store), "sunwake");
    std::fs::create_dir_all(picture.parent().unwrap()).unwrap();
    std::fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/wallpapers/sunwake.jpg"),
        &picture,
    )
    .unwrap();
    let size = Size::new(1060., 760.);
    let (mut app, _) = Settings::init(Core::default(), Page::Themes);
    let _ = app.update(Message::Resized(size));
    goto(&mut app, Page::Themes);
    let mut native = Native::new(size);
    let _ = native.render(app.settings_view(), &cosmic::Theme::dark());
    for id in ["compare-styles", "compare-air"] {
        native_click(&mut app, &mut native, id);
    }
    let trial = app.style_trial.unwrap();
    assert!(!trial.reset_cards);
    assert_eq!(trial.tint, 41);
    native.capture(app.settings_view(), &cosmic::Theme::dark(), "style-custom");
    let short = Size::new(960., 592.);
    send_settings(&mut app, Message::Resized(short));
    let mut compact = Native::new(short);
    compact.capture(app.settings_view(), &cosmic::Theme::dark(), "style-compact");
    for id in [
        "compare-apply",
        "compare-picture-current",
        "compare-picture-lemon-coast",
    ] {
        let bounds = compact.bounds(app.settings_view(), id);
        assert!(
            bounds.x >= 0. && bounds.x + bounds.width <= short.width,
            "{id} {bounds:?}"
        );
        assert!(
            bounds.y >= 0. && bounds.y + bounds.height <= short.height,
            "{id} {bounds:?}"
        );
    }
    send_settings(&mut app, Message::Resized(size));
    native_click(&mut app, &mut native, "compare-card-defaults");
    assert!(app.style_trial.unwrap().reset_cards);
    let choice = profiles::trial::Trial {
        tint: 72,
        ..app.style_trial.unwrap()
    };
    send_settings(&mut app, Message::CompareStyle(Some(choice)));
    assert_eq!(Config::load().appearance.opacity, 37);
    native_click(&mut app, &mut native, "compare-apply");
    assert!(app.style_trial.is_none());
    let (raw, config) = automatic::read_config(&store).unwrap();
    let a = config.appearance;
    assert_eq!(
        a.family,
        Some(Family::Air),
        "{:?} {:?}",
        app.profiles.notice,
        app.status
    );
    assert_eq!(a.surface, None);
    assert_eq!(a.widget_tint, 72);
    assert_eq!(a.overrides, 256);
    assert_eq!(
        (a.opacity, a.corner_radius, a.border_opacity),
        Family::Air.geometry()
    );
    assert_eq!(app.appearance_draft.widget_tint, 72);
    assert_eq!(raw["future"]["untouched"], true);
    assert!(!config.clock.format_24h);
    let source = || automatic::source(&store, &WallpaperDraft::load(&store).unwrap());
    assert_eq!(source().picture(), Some(picture.as_path()));
    // A late mouse-up from the closed comparison cannot apply it again.
    send_settings(
        &mut app,
        Message::Profiles(profiles::Message::UseTrial(trial)),
    );
    assert_eq!(Config::load().appearance.widget_tint, 72);
    send_settings(
        &mut app,
        Message::Profiles(profiles::Message::Select(profiles::Selection::Preset(
            Family::Ink.preset(),
        ))),
    );
    let a = Config::load().appearance;
    assert_eq!(a.family, Some(Family::Ink));
    assert_eq!(a.widget_tint, 72);
    assert_eq!(source().picture(), Some(picture.as_path()));
    send_settings(
        &mut app,
        Message::AppearanceValue(AppearanceControl::Tint, 0),
    );
    send_settings(&mut app, Message::SaveAppearance);
    assert_eq!(Config::load().appearance.widget_tint, 0);
    send_settings(
        &mut app,
        Message::AppearanceValue(AppearanceControl::Tint, 65),
    );
    send_settings(&mut app, Message::SaveAppearance);
    assert_eq!(Config::load().appearance.widget_tint, 65);
}

#[test]
fn journey_reported_wallpaper_colors_and_outline() {
    if child("journey_reported_wallpaper_colors_and_outline", REPORTED) {
        return;
    }
    wallpaper(&amber());
    reported_cosmic_state(true);
    for size in [Size::new(1024., 720.), Size::new(820., 600.)] {
        let (mut app, _) = Settings::init(Core::default(), Page::Themes);
        let _ = app.update(Message::Resized(size));
        goto(&mut app, Page::Themes);
        capture_page(&app, size, &cosmic::Theme::dark(), "themes-reported", 3);
        themes(
            &mut app,
            profiles::Message::Select(profiles::Selection::Preset("theme-soft")),
        );
        capture_page(&app, size, &cosmic::Theme::dark(), "themes-soft", 3);
        // The preview is always shown; each choice remains reachable by
        // scrolling, and the styles themselves are one click away.
        // libcosmic reserves a 48 px native window header outside settings_view.
        let mut native = Native::new(Size::new(size.width, size.height - 48.));
        for id in [
            "appearance-all-styles",
            "preset-theme-soft",
            "theme-color-wallpaper",
            "theme-color-custom",
        ] {
            let bounds = super::tests::native_reveal(&app, &mut native, id);
            assert!(
                bounds.y >= 0. && bounds.y + bounds.height <= native.size.height,
                "{id} is visible at {size:?}: {bounds:?}"
            );
        }
        // The styles are tiles on the page itself (the separate style browser
        // and its matching-wallpaper option are gone); Show all reveals every
        // style and keeps the previewed look selected.
        click(&mut app, &mut native, "appearance-all-styles");
        assert!(app.open_sections.contains("appearance-all-styles"));
        for id in ["preset-theme-soft", "preset-theme-outline"] {
            let bounds = super::tests::native_reveal(&app, &mut native, id);
            assert!(
                bounds.y >= 0. && bounds.y + bounds.height <= native.size.height,
                "{id} is visible with every style shown at {size:?}: {bounds:?}"
            );
        }
        capture_page(&app, size, &cosmic::Theme::dark(), "themes-styles", 2);
        click(&mut app, &mut native, "appearance-all-styles");
        assert!(!app.open_sections.contains("appearance-all-styles"));
        let style = |pointer: &str| {
            app.profiles
                .profile()
                .and_then(|p| p.widget_style.as_ref())
                .and_then(|s| s.pointer(pointer))
                .cloned()
        };
        assert_eq!(
            style("/appearance/wallpaper_colors"),
            Some(true.into()),
            "a wallpaper-colors user keeps that choice"
        );
        let accent: [u8; 3] = serde_json::from_value(style("/appearance/accent").unwrap()).unwrap();
        let tone = crate::desktop_theme::tone::lch(accent);
        assert!(
            tone.l > 0.7 && tone.c > 0.08,
            "not the dark swatch: {accent:?}"
        );
        themes(
            &mut app,
            profiles::Message::Select(profiles::Selection::Preset("theme-paper")),
        );
        capture_page(&app, size, &cosmic::Theme::dark(), "themes-paper", 2);
        goto(&mut app, Page::DesktopWallpaper);
        capture_page(&app, size, &cosmic::Theme::dark(), "wallpaper-colors", 2);
        goto(&mut app, Page::Appearance);
        capture_page(&app, size, &cosmic::Theme::dark(), "widget-style", 1);
    }
}

fn system_wallpaper(file: &str) -> Option<std::path::PathBuf> {
    let path = std::path::Path::new("/usr/share/backgrounds/cosmic").join(file);
    path.is_file().then_some(path)
}

#[test]
fn preview_backgrounds_keep_the_picker_and_the_real_desktop_independent() {
    use crate::desktop::wallpaper::{BgEntry, BgSource};
    use wallpaper::{Message as Edit, Pick, Tab};
    if child(
        "preview_backgrounds_keep_the_picker_and_the_real_desktop_independent",
        REPORTED,
    ) {
        return;
    }
    let stock = desktop_root().join("backgrounds/cosmic/landscape.jpg");
    let own = desktop_root().join("Pictures/cosmic/landscape.jpg");
    for path in [&stock, &own] {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::copy(amber(), path).unwrap();
    }
    let (mut app, _) = Settings::init(Core::default(), Page::Home);
    goto(&mut app, Page::Home);
    assert_eq!(app.profiles.home_entry(), Some(&BgEntry::fallback()));
    assert_eq!(app.home_preview(), Some(app.sample_wallpaper()));

    wallpaper(&own);
    goto(&mut app, Page::DesktopWallpaper);
    assert!(app.profiles.home_image().is_some());
    assert_eq!(app.home_preview(), app.profiles.home_image());
    assert_eq!(app.wallpaper.tab, Tab::Bundled);
    app.wallpaper.update(Edit::Tab(Tab::Cosmic));
    drive(&mut app);
    let pick = Pick::Image(stock.clone());
    assert!(app.wallpaper.tiles().iter().any(|tile| tile.pick == pick));
    app.wallpaper.update(Edit::Select(pick));
    drive(&mut app);
    let size = [640., 360.];
    let draft = app.wallpaper.picture(size).expect("System picture");
    assert_eq!(app.effect_picture(size).as_ref(), Some(&draft));
    assert_eq!(app.wallpaper.current(), Some(&BgSource::Path(own.clone())));
    assert!(app.wallpaper.can_apply());
    app.wallpaper.update(Edit::Apply);
    drive(&mut app);
    goto(&mut app, Page::DesktopWallpaper);
    let source = BgSource::Path(stock);
    assert_eq!(app.wallpaper.current(), Some(&source));
    assert_eq!(&app.profiles.home_entry().unwrap().source, &source);
    let picked = app.wallpaper.picture(size).unwrap();
    let dark = app.sample_wallpaper();
    assert_ne!(&picked, dark);
    assert_eq!(app.home_preview(), Some(dark));
    assert_eq!(app.effect_picture(size).as_ref(), Some(dark));
    let portrait = app.effect_picture([360., 640.]).expect("portrait sample");
    assert!(matches!(
        &portrait,
        cosmic::widget::image::Handle::Rgba { width, height, .. } if width < height
    ));
    assert_eq!(app.effect_picture([360., 640.]), Some(portrait));
    assert_eq!(app.profiles.depth_background(true), None);
    app.config.clock.depth = false;
    assert_eq!(app.clock_stage_picture().unwrap().0, dark);
    app.config.clock.depth = true;
    assert_eq!(
        app.clock_stage_picture().unwrap().0,
        app.profiles.home_image().unwrap()
    );
    app.config.appearance.wallpaper_light = !app.config.appearance.wallpaper_light;
    assert_ne!(app.home_preview(), Some(dark));
    assert_eq!(app.wallpaper.picture(size), Some(picked));
    assert!(!app.wallpaper.dirty());
    assert_eq!(app.wallpaper.current(), Some(&source));
}

#[test]
fn journey_apply_customize_and_follow_other_wallpapers() {
    if child(
        "journey_apply_customize_and_follow_other_wallpapers",
        REPORTED,
    ) {
        return;
    }
    wallpaper(&amber());
    reported_cosmic_state(true);
    let size = Size::new(1024., 720.);
    let (mut app, _) = Settings::init(Core::default(), Page::Themes);
    let _ = app.update(Message::Resized(size));
    goto(&mut app, Page::Themes);
    // The reported desktop has no theme yet: Wallpaper & colors offers the
    // explicit outline link next to its colors.
    goto(&mut app, Page::DesktopWallpaper);
    capture_page(&app, size, &cosmic::Theme::dark(), "wallpaper-outline", 1);
    goto(&mut app, Page::Themes);
    themes(
        &mut app,
        profiles::Message::Select(profiles::Selection::Preset("theme-soft")),
    );
    let _ = app.update(Message::Profiles(profiles::Message::Apply));
    assert_eq!(
        app.config.appearance.family,
        Some(crate::desktop_theme::Family::Soft)
    );
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let native = crate::desktop::appearance::AppearanceDraft::load(&store).unwrap();
    for variant in crate::desktop::appearance::ThemeVariant::ALL {
        assert_eq!(
            native
                .color(variant, crate::desktop::appearance::ColorRole::Outline)
                .known(),
            Some(&None),
            "the older outline color now follows the accent"
        );
    }
    goto(&mut app, Page::Themes);
    capture_page(&app, size, &cosmic::Theme::dark(), "themes-applied", 3);
    themes(
        &mut app,
        profiles::Message::ThemeCustom(Some("#5E81AC".into())),
    );
    capture_page(&app, size, &cosmic::Theme::dark(), "themes-custom", 1);
    themes(&mut app, profiles::Message::Discard);
    goto(&mut app, Page::DesktopWallpaper);
    capture_page(&app, size, &cosmic::Theme::dark(), "wallpaper-themed", 1);
    if let Some(orion) = system_wallpaper("orion_nebula_nasa_heic0601a.jpg") {
        wallpaper(&orion);
        goto(&mut app, Page::Themes);
        themes(
            &mut app,
            profiles::Message::Select(profiles::Selection::Preset("theme-outline")),
        );
        capture_page(&app, size, &cosmic::Theme::dark(), "themes-orion", 1);
    }
    if let Some(light) = system_wallpaper("COSMIC-Pattern-Light.png") {
        wallpaper(&light);
        cosmic("com.system76.CosmicTheme.Mode", 1, "is_dark", "false");
        goto(&mut app, Page::Themes);
        themes(
            &mut app,
            profiles::Message::Select(profiles::Selection::Preset("theme-paper")),
        );
        capture_page(&app, size, &cosmic::Theme::light(), "themes-light-mode", 1);
        let small = Size::new(820., 600.);
        let _ = app.update(Message::Resized(small));
        capture_page(&app, small, &cosmic::Theme::light(), "themes-light-mode", 1);
    }
}

#[test]
fn material_native_chooser_adjust_reset_and_undo() {
    if child("material_native_chooser_adjust_reset_and_undo", REPORTED) {
        return;
    }
    use crate::materials::{Kind, Target};
    use cosmic::iced::{Event, mouse};
    wallpaper(&amber());
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    crate::desktop::islands::fixture_installed(store.fixture_root().unwrap());
    let click = |native: &mut Native, app: &mut Settings, id: &str| {
        let b = super::tests::native_reveal(app, native, id);
        assert!(
            b.y >= 0. && b.y + b.height <= native.size.height,
            "{id} {b:?}"
        );
        let point = b.center();
        let _ = native.event(
            app.settings_view(),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            point,
        );
        let (messages, _) = native.event(
            app.settings_view(),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            point,
        );
        assert!(!messages.is_empty(), "{id} emits an input message");
        for message in messages {
            let _ = app.update(message);
        }
        assert!(!app.error, "{}", app.status);
    };
    let original = Config::load();
    for size in [Size::new(820., 600.), Size::new(1280., 900.)] {
        let (mut app, _) = Settings::init(Core::default(), Page::Appearance);
        let _ = app.update(Message::InstallationReady(
            app.installation_generation,
            crate::desktop::islands::Installation::discover(&store),
        ));
        let _ = app.update(Message::Resized(size));
        goto(&mut app, Page::Appearance);
        // libcosmic reserves a 48 px native window header outside settings_view.
        let mut native = Native::new(Size::new(size.width, size.height - 48.));
        native.capture(
            app.settings_view(),
            &cosmic::Theme::dark(),
            &format!("materials-before-{}", size.width),
        );
        for id in ["material-widget-preview", "material-bars-preview"] {
            let b = native.bounds(app.settings_view(), id);
            assert!(b.width > 240. && b.height >= 120., "{id} {b:?}");
        }
        let saved_style = app.config.appearance;
        app.config.appearance.family = Some(crate::desktop_theme::Family::Soft);
        app.config.appearance.accent = Some([64, 196, 190]);
        let mut clear = app.config.clone();
        clear.materials.widgets = Some(crate::materials::Finish::new(Kind::Clear));
        let visible = 100 - (clear.palette().background.a * 100.).round() as u8;
        assert!(visible < 38, "this palette must need extra ink contrast");
        let caption =
            native.text_bounds(app.settings_view(), &format!("38% base · {visible}% here"));
        let tile = native.bounds(app.settings_view(), "material-clear");
        let first = native.bounds(app.settings_view(), "material-none");
        assert!(
            tile.contains(caption.center()) && tile.height == first.height,
            "{caption:?} {tile:?}"
        );
        assert!(tile.height <= 140., "{tile:?}");
        native.capture(
            app.settings_view(),
            &cosmic::Theme::dark(),
            &format!("materials-contrast-{}", size.width),
        );
        app.config.appearance = saved_style;
        let first = native.bounds(app.settings_view(), "material-none");
        let last = native.bounds(app.settings_view(), "material-liquid");
        assert_eq!(first.y, last.y, "compare every base finish side by side");
        assert!(last.x + last.width <= size.width);
        assert!(first.width >= 124. && first.height <= 140., "{first:?}");
        // The comparison stays on the page, without a separate scene toggle.
        assert!(
            native
                .try_bounds(app.settings_view(), "scene-toggle")
                .is_none()
        );
        for kind in Kind::ALL {
            click(&mut native, &mut app, &format!("material-{}", kind.key()));
            assert_eq!(Config::load().materials.shared.unwrap().kind, kind);
            let tile = native.bounds(app.settings_view(), &format!("material-{}", kind.key()));
            assert_eq!(
                tile.height, first.height,
                "selection moved the {kind:?} card"
            );
            native.capture(
                app.settings_view(),
                &cosmic::Theme::dark(),
                &format!("materials-{}-{}", kind.key(), size.width),
            );
        }
        assert_eq!(Config::load().appearance, original.appearance);
        assert_eq!(Config::load().glance, original.glance);
        // Fine-tune shows under the chooser once a finish is chosen. Reveal the
        // real row through both scroll areas and compare against the viewport.
        let viewport = native.bounds(app.settings_view(), "settings-viewport");
        let motion = super::tests::native_reveal(&app, &mut native, "material-motion");
        assert!(
            motion.y >= viewport.y && motion.y + motion.height <= viewport.y + viewport.height,
            "Liquid widget motion fits above the footer: {motion:?}"
        );
        let b = super::tests::native_reveal(&app, &mut native, "material-transparency");
        let p = cosmic::iced::Point::new(b.x + b.width * 0.4, b.center_y());
        let (messages, _) = native.event(
            app.settings_view(),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            p,
        );
        assert!(
            messages
                .iter()
                .any(|m| matches!(m, Message::MaterialValue(true, _)))
        );
        for m in messages {
            let _ = app.update(m);
        }
        let (messages, _) = native.event(
            app.settings_view(),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            p,
        );
        assert!(messages.iter().any(|m| matches!(m, Message::MaterialSave)));
        for m in messages {
            let _ = app.update(m);
        }
        assert!(Config::load().materials.shared.unwrap().opacity.is_some());
        let before_key = Config::load().materials.shared.unwrap();
        use cosmic::iced::keyboard::{self, key};
        let event = |pressed| {
            Event::Keyboard(if pressed {
                keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(key::Named::ArrowUp),
                    modified_key: keyboard::Key::Named(key::Named::ArrowUp),
                    physical_key: key::Physical::Code(key::Code::ArrowUp),
                    location: keyboard::Location::Standard,
                    modifiers: keyboard::Modifiers::empty(),
                    text: None,
                    repeat: false,
                }
            } else {
                keyboard::Event::KeyReleased {
                    modified_key: keyboard::Key::Named(key::Named::ArrowUp),
                    key: keyboard::Key::Named(key::Named::ArrowUp),
                    physical_key: key::Physical::Code(key::Code::ArrowUp),
                    location: keyboard::Location::Standard,
                    modifiers: keyboard::Modifiers::empty(),
                }
            })
        };
        for m in native.event(app.settings_view(), event(true), p).0 {
            let _ = app.update(m);
        }
        assert_eq!(
            Config::load().materials.shared.unwrap(),
            before_key,
            "held key does not commit"
        );
        for m in native.event(app.settings_view(), event(false), p).0 {
            let _ = app.update(m);
        }
        assert_ne!(
            Config::load().materials.shared.unwrap(),
            before_key,
            "keyboard release commits"
        );
        native.capture(
            app.settings_view(),
            &cosmic::Theme::dark(),
            &format!("materials-adjust-{}", size.width),
        );
        click(&mut native, &mut app, "material-none");
        assert_eq!(Config::load().materials.shared, None);
        let _ = app.update(Message::UndoPreferences);
        assert!(Config::load().materials.shared.unwrap().opacity.is_some());
        // Real scope tabs, real chooser; a new shared choice keeps the Dock override.
        let scope = super::tests::native_reveal(&app, &mut native, "material-scope");
        let p = native
            .text_all(app.settings_view(), "Dock")
            .into_iter()
            .find(|text| scope.contains(text.center()))
            .expect("the dock can be set separately")
            .center();
        let _ = native.event(
            app.settings_view(),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            p,
        );
        let (messages, _) = native.event(
            app.settings_view(),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            p,
        );
        assert!(
            messages
                .iter()
                .any(|m| matches!(m, Message::MaterialTarget(Target::Dock)))
        );
        for m in messages {
            let _ = app.update(m);
        }
        click(&mut native, &mut app, "material-smoked");
        assert_eq!(Config::load().materials.dock.unwrap().kind, Kind::Smoked);
        assert!(native.try_bounds(app.settings_view(), "material-widget-preview").is_none());
        super::tests::native_reveal(&app, &mut native, "material-bars-preview");
        native.capture(app.settings_view(), &cosmic::Theme::dark(), &format!("materials-dock-{}", size.width));
        click(&mut native, &mut app, "material-none");
        assert!(Config::load().materials.dock.is_none());
        // A style may increase opacity for legibility. Keep the requested
        // amount, but explain why it looks less transparent on this card.
        app.material_target = Target::Widgets;
        app.config.appearance.family = Some(crate::desktop_theme::Family::Soft);
        let mut finish = crate::materials::Finish::new(Kind::Clear);
        finish.opacity = Some(10);
        app.config.materials.widgets = Some(finish);
        let visible = 100 - (app.config.palette().background.a * 100.).round() as u8;
        assert!(visible < 90);
        native.text_bounds(
            app.settings_view(),
            &format!("90% · {visible}% to keep text clear"),
        );
    }
}

/// The Settings window drawn in the COSMIC colors the fixture now holds,
/// as COSMIC would draw it after an apply.
fn written_theme() -> cosmic::Theme {
    use crate::desktop::appearance::AppearanceDraft;
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let draft = AppearanceDraft::load(&store).unwrap();
    let builder = draft
        .builder(draft.active_variant())
        .unwrap_or_else(|_| panic!("readable theme"));
    cosmic::Theme::custom(std::sync::Arc::new(builder.build()))
}

const WINDOW_TONE: &str = r#"{"setup_dismissed":true,"enabled_widgets":["clock","weather","devbox"],"location":{"name":"Sample city","latitude":45.0,"longitude":16.0}}"#;

/// Window tone in the real Appearance page and the Settings window it
/// colors: Bare at its new default, Bare at its darkest, and Terminal for
/// comparison, over the bundled Ridge wallpaper.
#[test]
fn window_tone_native_captures() {
    use crate::desktop::appearance::{AppearanceDraft, ColorRole, ThemeVariant};
    use crate::desktop::wallpaper::{bundled_dir, bundled_path};
    use crate::desktop_theme::Family;
    if child("window_tone_native_captures", WINDOW_TONE) {
        return;
    }
    let (probe, _) = Settings::init(Core::default(), Page::Themes);
    let bundled = bundled_dir(probe.wallpaper.store().unwrap());
    drop(probe);
    let ridge = bundled_path(&bundled, "halcyon-ridge");
    std::fs::create_dir_all(&bundled).unwrap();
    std::fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets/wallpapers/halcyon-ridge.png"),
        &ridge,
    )
    .unwrap();
    wallpaper(&ridge);
    cosmic("com.system76.CosmicTheme.Mode", 1, "is_dark", "true");
    let size = Size::new(1024., 720.);
    let (mut app, _) = Settings::init(Core::default(), Page::Themes);
    let _ = app.update(Message::Resized(size));
    goto(&mut app, Page::Themes);
    let background = || {
        let store = crate::desktop::DesktopStore::from_env().unwrap();
        let draft = AppearanceDraft::load(&store).unwrap();
        let c = draft
            .color(ThemeVariant::Dark, ColorRole::Background)
            .known()
            .copied()
            .flatten()
            .unwrap();
        [c.red, c.green, c.blue].map(|v| (v * 255.).round() as u8)
    };
    let seed = |app: &Settings, family: Family| {
        app.config
            .appearance
            .accent
            .unwrap_or_else(|| family.accent())
    };
    let apply = |app: &mut Settings, message: profiles::Message| {
        themes(app, message);
        let _ = app.update(Message::Profiles(profiles::Message::Apply));
        goto(app, Page::Themes);
    };

    apply(
        &mut app,
        profiles::Message::Select(profiles::Selection::Preset("theme-bare")),
    );
    assert_eq!(app.config.appearance.family, Some(Family::Bare));
    assert_eq!(
        background(),
        Family::Bare.window_for(seed(&app, Family::Bare), true, 0)
    );
    let mut native = Native::new(size);
    let _ = native.render(app.settings_view(), &written_theme());
    super::tests::native_reveal(&app, &mut native, "window-tone");
    capture_page(&app, size, &written_theme(), "window-tone-bare-default", 2);

    // Held at the darkest step: the preview shows it before it applies.
    let (darkest, _) = Family::Bare.tone_range(true);
    let _ = app.update(Message::WindowTone(darkest));
    assert_eq!(app.window_tone_drag, Some(darkest));
    assert_eq!(app.shown_tone(Family::Bare), darkest);
    assert_eq!(
        background(),
        Family::Bare.window_for(seed(&app, Family::Bare), true, 0)
    );
    capture_page(&app, size, &written_theme(), "window-tone-bare-held", 1);
    // Release: the slider's save is the editor message, applied at once.
    let _ = app.update(Message::WindowToneSave);
    let _ = app.update(Message::Profiles(profiles::Message::WindowTone(darkest)));
    drive(&mut app);
    assert_eq!(app.window_tone_drag, None);
    // The instant apply's own task, which the test runs by hand.
    assert!(app.profiles.can_apply(), "{:?}", app.profiles.notice);
    let _ = app.update(Message::Profiles(profiles::Message::Apply));
    goto(&mut app, Page::Themes);
    assert_eq!(app.config.appearance.window_tone.get(Family::Bare), darkest);
    assert_eq!(
        background(),
        Family::Bare.window_for(seed(&app, Family::Bare), true, darkest)
    );
    capture_page(&app, size, &written_theme(), "window-tone-bare-darkest", 2);

    apply(
        &mut app,
        profiles::Message::Select(profiles::Selection::Preset("theme-terminal")),
    );
    assert_eq!(
        background(),
        Family::Terminal.window_for(seed(&app, Family::Terminal), true, 0)
    );
    // Bare keeps its own tone while another style shows.
    assert_eq!(app.config.appearance.window_tone.get(Family::Bare), darkest);
    capture_page(&app, size, &written_theme(), "window-tone-terminal", 2);
}
