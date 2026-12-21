// Native buttons must remain identifiable and focusable without their pictures.
fn assert_visual_choices(
    app: &Settings,
    ui: &mut crate::native_test::Native,
    choices: &[(&str, &str)],
) {
    use iced_accessibility::accesskit::Role;
    let nodes = ui.a11y(app.settings_view());
    let stops = ui.focus_stops(app.settings_view());
    for &(id, name) in choices {
        let b = ui.bounds(app.settings_view(), id);
        assert!(
            b.width >= 40.
                && b.height >= 40.
                && b.x >= 0.
                && b.y >= 0.
                && b.x + b.width <= ui.size.width
                && b.y + b.height <= ui.size.height,
            "{id} must fit on first view: {b:?} vs {:?}",
            ui.size
        );
        assert!(
            stops.iter().any(|s| s.contains(b.center())),
            "Tab must reach {id}"
        );
        assert!(
            nodes
                .iter()
                .any(|(role, text, _)| *role == Role::Button && text.as_deref() == Some(name)),
            "button name: {name}"
        );
    }
}

#[test]
fn visual_choices_music_and_bars_follow_the_active_setting() {
    if desktop_test_child(
        "visual_choices_music_and_bars_follow_the_active_setting",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    use crate::desktop::panels::Anchor;
    use crate::tools::visualizer::Circle;
    let root = isolated_root();
    let mut app = looks_desktop(&root);
    send_settings(&mut app, Message::Resized(Size::new(820., 600.)));
    let mut ui = crate::native_test::Native::new(Size::new(820., 552.));
    for page in [Page::DesktopDock, Page::DesktopPanel] {
        send_settings(&mut app, Message::Page(page));
        let current = app.desktop.current().unwrap();
        let top = current.anchor().known() == Some(&Anchor::Top);
        let full = current.extend().known() == Some(&true);
        assert_visual_choices(
            &app,
            &mut ui,
            &[
                (
                    "native-shape-compact",
                    if full { "Compact" } else { "Compact, selected" },
                ),
                (
                    "native-shape-full",
                    if full {
                        "Full width, selected"
                    } else {
                        "Full width"
                    },
                ),
                ("native-edge-top", if top { "Top, selected" } else { "Top" }),
                ("native-edge-left", "Left"),
                ("native-edge-right", "Right"),
            ],
        );
        capture_both(&app, &mut ui, &format!("visual-{}", page.key()));
        native_click(&mut app, &mut ui, "native-edge-left");
        assert_eq!(
            app.desktop.current().unwrap().anchor().known(),
            Some(&Anchor::Left)
        );
        assert_visual_choices(&app, &mut ui, &[("native-edge-left", "Left, selected")]);
        native_click(&mut app, &mut ui, "native-shape-full");
        assert_eq!(app.desktop.current().unwrap().extend().known(), Some(&true));
        assert_visual_choices(
            &app,
            &mut ui,
            &[("native-shape-full", "Full height, selected")],
        );
        native_click(&mut app, &mut ui, "native-shape-compact");
        assert_eq!(
            app.desktop.current().unwrap().extend().known(),
            Some(&false)
        );
    }
    send_settings(&mut app, Message::Page(Page::Music));
    let player = "music-style-card";
    let first = ui.bounds(app.settings_view(), player);
    for (id, kind, name) in [
        ("music-style-bars", Circle::Bars, "Radial bars, selected"),
        ("music-style-dots", Circle::Dots, "Orbit dots, selected"),
        ("music-style-rings", Circle::Rings, "Pulse rings, selected"),
        (player, Circle::Off, "Card, selected"),
    ] {
        native_click(&mut app, &mut ui, id);
        assert_eq!(Config::load().music.visualizer.circle, kind, "{id}");
        assert_visual_choices(&app, &mut ui, &[(id, name)]);
        let now = ui.bounds(app.settings_view(), player);
        assert!((first.y - now.y).abs() < 1., "{first:?} vs {now:?}");
    }
    capture_both(&app, &mut ui, "visual-music");
    send_settings(&mut app, Message::Resized(Size::new(854., 480.)));
    let mut short = crate::native_test::Native::new(Size::new(854., 432.));
    native_click(&mut app, &mut short, "music-style-dots");
    let stage = short.bounds(app.settings_view(), "widget-preview-stage");
    let last = short.bounds(app.settings_view(), "music-style-rings");
    let viewport = short.bounds(app.settings_view(), "settings-viewport");
    assert!(
        last.x + last.width < stage.x
            && last.y + last.height <= viewport.y + viewport.height
            && stage.y + stage.height <= viewport.y + viewport.height,
        "{last:?} {stage:?} {viewport:?}"
    );
    capture_both(&app, &mut short, "visual-music-short");
}

#[test]
fn visual_choices_weather_and_wallpaper_keep_the_picker_in_place() {
    if desktop_test_child(
        "visual_choices_weather_and_wallpaper_keep_the_picker_in_place",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    use crate::desktop::wallpaper::{BgEntry, BgSource, ScalingMode, shared_key};
    use crate::rain::Effect;
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let path = store.user_path(&shared_key());
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(
        &path,
        ron::to_string(&BgEntry::new(
            "all",
            BgSource::Path(
                concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/assets/looks/evening-wallpaper.jpg"
                )
                .into(),
            ),
        ))
        .unwrap(),
    )
    .unwrap();
    let (mut app, initial) = Settings::init(Core::default(), Page::WeatherEffects);
    settle_settings(&mut app, initial);
    drive_wallpaper(&mut app);
    send_settings(&mut app, Message::Resized(Size::new(820., 600.)));
    let mut ui = crate::native_test::Native::new(Size::new(820., 552.));
    let off = "weather-effect-none";
    let first = ui.bounds(app.settings_view(), off);
    let preview = ui.bounds(app.settings_view(), "wallpaper-preview");
    for (id, effect, title) in [
        ("weather-effect-rain", Some(Effect::Rain), "Rain, selected"),
        ("weather-effect-snow", Some(Effect::Snow), "Snow, selected"),
        ("weather-effect-fog", Some(Effect::Fog), "Fog, selected"),
        (
            "weather-effect-clouds",
            Some(Effect::Clouds),
            "Cloud shadows, selected",
        ),
        (
            "weather-effect-lens",
            Some(Effect::Lens),
            "Liquid lens, selected",
        ),
        (off, None, "None, selected"),
    ] {
        native_click(&mut app, &mut ui, id);
        let p = &Config::load().rain;
        assert_eq!(p.enabled.then_some(p.effect), effect, "{id}");
        assert_visual_choices(&app, &mut ui, &[(id, title)]);
        assert_eq!(ui.bounds(app.settings_view(), off), first);
        assert_eq!(ui.bounds(app.settings_view(), "wallpaper-preview"), preview);
    }
    capture_both(&app, &mut ui, "visual-effects");
    native_click(&mut app, &mut ui, "rain-weather");
    native_click(&mut app, &mut ui, "weather-effect-fog");
    assert!(Config::load().rain.weather, "manual choice is a fallback");
    native_click(&mut app, &mut ui, "weather-open-wallpaper");
    drive_wallpaper(&mut app);
    assert_eq!(app.page, Page::DesktopWallpaper);
    for (id, name) in [
        ("wallpaper-fit", "Fit, selected"),
        ("wallpaper-stretch", "Stretch, selected"),
        ("wallpaper-fill", "Fill, selected"),
    ] {
        native_click(&mut app, &mut ui, id);
        drive_wallpaper(&mut app);
        let entry = app.wallpaper.entry().unwrap();
        let mode = match &entry.known().unwrap().scaling_mode {
            ScalingMode::Fit(_) => "wallpaper-fit",
            ScalingMode::Zoom => "wallpaper-fill",
            ScalingMode::Stretch => "wallpaper-stretch",
        };
        assert_eq!(mode, id);
        assert_visual_choices(&app, &mut ui, &[(id, name)]);
    }
    capture_both(&app, &mut ui, "visual-fit");
    // A cropped image can escape its widget in tiny-skia even if all the
    // button bounds are correct. No orange sky belongs in the gutter or
    // either of Fit's black bars, even at fractional output scale.
    let fill = ui.bounds(app.settings_view(), "wallpaper-fill");
    let fit = ui.bounds(app.settings_view(), "wallpaper-fit");
    for theme in [cosmic::Theme::light(), cosmic::Theme::dark()] {
        for scale in [1., 1.5] {
            let frame = ui.render_scaled(app.settings_view(), &theme, scale);
            let physical = |v: f32| (v as f64 * scale).round() as usize;
            let sample = |x, y| {
                let start = 4 * (physical(y) * physical(ui.size.width) + physical(x));
                &frame[start..start + 3]
            };
            let y = fill.y + 28.;
            let gutter = sample(fill.x - 8., y);
            assert!(
                gutter.iter().max().unwrap() - gutter.iter().min().unwrap() < 32,
                "Fill bled into the gutter at {scale}×: {gutter:?}"
            );
            for x in [fit.x + 12., fit.x + fit.width - 12.] {
                let side = sample(x, y);
                assert!(
                    side.iter().all(|v| *v < 8),
                    "Fit lost its border at {x} on {scale}×: {side:?}"
                );
            }
            assert!(sample(fit.center().x, y).iter().any(|v| *v > 80));
        }
    }
}

#[test]
fn visual_choices_workspaces_change_direction_and_linking_independently() {
    if desktop_test_child(
        "visual_choices_workspaces_change_direction_and_linking_independently",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    use crate::desktop::workspaces::{WorkspaceLayout, WorkspaceMode};
    let (mut app, initial) = Settings::init(Core::default(), Page::DesktopWorkspaces);
    settle_settings(&mut app, initial);
    send_settings(&mut app, Message::Resized(Size::new(820., 600.)));
    let mut ui = crate::native_test::Native::new(Size::new(820., 552.));
    let read = |app: &Settings| *app.workspaces.draft().unwrap().config().known().unwrap();
    let mut expected = read(&app);
    for (id, title) in [
        ("workspace-horizontal", "Horizontal, selected"),
        ("workspace-together", "All together, selected"),
        ("workspace-vertical", "Vertical, selected"),
        ("workspace-per-display", "Per display, selected"),
    ] {
        native_click(&mut app, &mut ui, id);
        match id {
            "workspace-horizontal" => expected.workspace_layout = WorkspaceLayout::Horizontal,
            "workspace-together" => expected.workspace_mode = WorkspaceMode::Global,
            "workspace-vertical" => expected.workspace_layout = WorkspaceLayout::Vertical,
            _ => expected.workspace_mode = WorkspaceMode::OutputBound,
        }
        assert_eq!(read(&app), expected, "{id}");
        assert_visual_choices(&app, &mut ui, &[(id, title)]);
    }
    capture_both(&app, &mut ui, "visual-workspaces");
}

#[test]
fn visual_choices_islands_setup_explains_a_missing_panel_without_applying_it() {
    if desktop_test_child(
        "visual_choices_islands_setup_explains_a_missing_panel_without_applying_it",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    use crate::desktop::{islands, panels::PanelKind};
    let (mut app, initial) = Settings::init(Core::default(), Page::DesktopPanel);
    settle_settings(&mut app, initial);
    let generation = app.installation_generation;
    send_settings(
        &mut app,
        Message::InstallationReady(generation, islands::Installation::Absent),
    );
    send_settings(&mut app, Message::Resized(Size::new(820., 600.)));
    let mut ui = crate::native_test::Native::new(Size::new(820., 552.));
    let path = app
        .desktop
        .store()
        .unwrap()
        .user_path(&islands::key(PanelKind::Panel));
    let before = std::fs::read(&path).ok();
    assert_visual_choices(&app, &mut ui, &[("native-islands-setup", "Islands…")]);
    native_click(&mut app, &mut ui, "native-islands-setup");
    assert_eq!(app.page, Page::ActivityIsland);
    assert_eq!(app.search_selected, Some(navigation::ISLANDS_PANEL));
    native_reveal(&app, &mut ui, "islands-activation");
    let instructions = ui.text_bounds(app.settings_view(), desktop::islands::MISSING);
    let check = ui.bounds(app.settings_view(), "islands-check-setup");
    assert!(
        instructions.y > 0.
            && instructions.y + instructions.height <= ui.size.height
            && !instructions.intersects(&check)
            && check.x >= 0.
            && check.x + check.width <= ui.size.width
            && check.y > 0.
            && check.y + check.height <= ui.size.height,
        "{instructions:?} {check:?}"
    );
    assert_eq!(std::fs::read(&path).ok(), before);
    capture_both(&app, &mut ui, "visual-islands-setup");
    // Opening the applet on a standard panel is a healthy state. Keep
    // installation diagnostics behind its optional panel setup action.
    app.search_selected = None;
    assert!(ui.try_bounds(app.settings_view(), "islands-help").is_none());
    native_click(&mut app, &mut ui, "activity-panel-setup");
    assert_eq!(app.search_selected, Some(navigation::ISLANDS_PANEL));
    native_reveal(&app, &mut ui, "islands-check-setup");
    assert_eq!(std::fs::read(&path).ok(), before);
}

#[test]
fn visual_choices_short_bar_distinguishes_a_saved_shape_from_a_live_panel() {
    if desktop_test_child(
        "visual_choices_short_bar_distinguishes_a_saved_shape_from_a_live_panel",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    use crate::desktop::islands::{CompatibilityStatus, Installation, Provenance};
    use crate::settings::updates::{Identity, UpdateChannel};
    let mut app = looks_desktop(&isolated_root());
    send_settings(&mut app, Message::Resized(Size::new(854., 480.)));
    send_settings(&mut app, Message::Page(Page::DesktopPanel));
    let mut ui = crate::native_test::Native::new(Size::new(854., 432.));
    native_click(&mut app, &mut ui, "native-islands-style");
    app.installation_busy = false;
    app.desktop.islands.compatible = false;
    app.updates.identity = Some(Identity::default());
    let visible = |app: &Settings, ui: &mut crate::native_test::Native, title: &str| {
        let hint = ui.bounds(app.settings_view(), "native-islands-status");
        let viewport = ui.bounds(app.settings_view(), "settings-viewport");
        assert!(
            hint.y >= viewport.y && hint.y + hint.height <= viewport.y + viewport.height,
            "{hint:?} should be visible inside {viewport:?}"
        );
        assert!(
            ui.focus_stops(app.settings_view())
                .iter()
                .any(|s| s.contains(hint.center()))
        );
        ui.text_bounds(app.settings_view(), title);
    };
    visible(&app, &mut ui, "Islands unavailable · View details…");
    app.desktop.islands.installation = Installation::Installed {
        provenance: Provenance::Package,
        enabled: false,
        compatible: None,
        status: Some(CompatibilityStatus::Disabled),
        diagnostics: String::new(),
    };
    app.updates.identity = Some(Identity {
        channel: UpdateChannel::Apt,
        architecture: Some("amd64".into()),
        installed_version: Some(env!("CARGO_PKG_VERSION").into()),
        evidence: Some("verified".into()),
        islands_match: crate::installation::IslandsMatch::Ready,
        ..Identity::default()
    });
    visible(&app, &mut ui, "Islands off · Set up panel…");
    capture_both(&app, &mut ui, "visual-islands-off");
    native_click(&mut app, &mut ui, "native-islands-status");
    assert_eq!(app.page, Page::ActivityIsland);
    assert_eq!(app.search_selected, Some(navigation::ISLANDS_PANEL));
    native_reveal(&app, &mut ui, "enable-islands");
    assert!(!app.updates.islands.busy());
}

#[test]
fn visual_choices_weather_layout_captions_clear_the_undo_bar() {
    if desktop_test_child(
        "visual_choices_weather_layout_captions_clear_the_undo_bar",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    // Saving the layout reloads preferences from disk. Seed the city there
    // so the fixture follows the same flow as a configured widget.
    let path = Config::path().unwrap();
    let mut config: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    config["location"] = serde_json::json!({"name": "Zagreb", "latitude": 45.8, "longitude": 16.0, "timezone": null});
    std::fs::write(&path, serde_json::to_vec(&config).unwrap()).unwrap();
    let (mut app, initial) = Settings::init(Core::default(), Page::Weather);
    settle_settings(&mut app, initial);
    send_settings(&mut app, Message::Resized(Size::new(820., 600.)));
    let mut ui = crate::native_test::Native::new(Size::new(820., 552.));
    send_settings(
        &mut app,
        Message::WeatherLayout(crate::config::WeatherLayout::Outlook),
    );
    assert!(app.config.location.is_some());
    assert_visual_choices(
        &app,
        &mut ui,
        &[
            ("weather-layout-outlook", "Outlook, selected"),
            ("weather-layout-classic", "Classic"),
        ],
    );
    let viewport = ui.bounds(app.settings_view(), "settings-viewport");
    let selected = ui.bounds(app.settings_view(), "weather-layout-outlook");
    assert!(
        selected.y + selected.height <= viewport.y + viewport.height,
        "{selected:?} {viewport:?}"
    );
    native_click(&mut app, &mut ui, "weather-compare");
    let larger = ui.bounds(app.settings_view(), "weather-layout-outlook");
    let other = ui.bounds(app.settings_view(), "weather-layout-classic");
    assert!(
        larger.height > selected.height && larger.y == other.y,
        "{larger:?} {other:?}"
    );
    send_settings(&mut app, Message::ToggleSection("weather-compare"));
    send_settings(&mut app, Message::Resized(Size::new(854., 480.)));
    let mut short = crate::native_test::Native::new(Size::new(854., 432.));
    let viewport = short.bounds(app.settings_view(), "settings-viewport");
    for id in ["weather-layout-classic", "weather-layout-outlook"] {
        let choice = short.bounds(app.settings_view(), id);
        assert!(
            choice.y >= viewport.y && choice.y + choice.height <= viewport.y + viewport.height,
            "{choice:?} {viewport:?}"
        );
        native_click(&mut app, &mut short, id);
    }
    capture_both(&app, &mut short, "visual-weather-short");
}

#[test]
fn visual_choices_only_the_selected_weather_card_renders_glass() {
    if desktop_test_child(
        "visual_choices_only_the_selected_weather_card_renders_glass",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    use crate::{
        config::WeatherLayout,
        rain::{Glass, GlassMode},
    };
    let root = isolated_root();
    let mut app = looks_desktop(&root);
    comfort_ridge_wallpaper(&root);
    send_settings(&mut app, Message::Resized(Size::new(854., 480.)));
    send_settings(&mut app, Message::Page(Page::Weather));
    assert!(app.profiles.home_image().is_some());
    app.config.location = Some(crate::config::Location {
        name: "Zagreb".into(),
        latitude: 45.8,
        longitude: 16.,
        timezone: None,
    });
    let host = app.config.widget_host(Widget::Weather);
    app.config
        .rain
        .finishes
        .set_individual(host, Some(Glass::default().preset(GlassMode::Prism)));
    let backend = if std::env::var_os("HALCYON_RAIN_GPU_TEST").is_some() {
        "wgpu"
    } else {
        "tiny-skia"
    };
    let mut ui = crate::native_test::Native::with_backend(Size::new(854., 432.), backend);
    for (choice, id) in [
        (WeatherLayout::Classic, "weather-layout-classic"),
        (WeatherLayout::Outlook, "weather-layout-outlook"),
    ] {
        app.config.weather.layout = choice;
        let pick = ui.bounds(app.settings_view(), id);
        let stage = ui.bounds(app.settings_view(), "widget-preview-stage");
        let glass = ui.bounds(app.settings_view(), "widget-finish-preview");
        assert!(
            pick.contains(glass.center())
                && (stage.center_x() - glass.center_x()).abs() < 1.
                && (stage.height - glass.height - 28.).abs() < 1.,
            "{pick:?} {stage:?} {glass:?}"
        );
        ui.capture(
            app.settings_view(),
            &cosmic::Theme::dark(),
            &format!("visual-{id}-glass"),
        );
    }
}

/// A normal click does not scroll the page. Hit each original point again
/// after changing orientation, sharing an edge, and expanding Islands.
#[test]
fn visual_choices_dock_and_panel_stay_under_the_pointer_after_saving() {
    if desktop_test_child(
        "visual_choices_dock_and_panel_stay_under_the_pointer_after_saving",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    use crate::desktop::panels::Anchor;
    use cosmic::iced::{Event, mouse};
    let root = isolated_root();
    let mut app = looks_desktop(&root);
    for size in [
        Size::new(640., 480.),
        Size::new(854., 480.),
        Size::new(820., 600.),
        Size::new(1280., 800.),
    ] {
        send_settings(&mut app, Message::Resized(size));
        for page in [Page::DesktopDock, Page::DesktopPanel] {
            send_settings(&mut app, Message::Page(page));
            let mut ui = crate::native_test::Native::new(Size::new(size.width, size.height - 48.));
            let actions = [
                ("native-edge-right", Some(Anchor::Right)),
                ("native-islands-style", None),
                ("native-edge-left", Some(Anchor::Left)),
                ("native-edge-top", Some(Anchor::Top)),
                ("native-edge-bottom", Some(Anchor::Bottom)),
                ("native-shape-full", None),
            ];
            let targets = actions.map(|(id, edge)| (id, edge, ui.bounds(app.settings_view(), id)));
            for &(id, edge, original) in &targets {
                let at = original.center();
                for event in [
                    mouse::Event::CursorMoved { position: at },
                    mouse::Event::ButtonPressed(mouse::Button::Left),
                    mouse::Event::ButtonReleased(mouse::Button::Left),
                ] {
                    for message in ui.event(app.settings_view(), Event::Mouse(event), at).0 {
                        send_settings(&mut app, message);
                    }
                }
                let draft = app.desktop.current().unwrap();
                if let Some(edge) = edge {
                    assert_eq!(
                        draft.anchor().known(),
                        Some(&edge),
                        "{size:?} {page:?} {id}"
                    );
                } else {
                    assert_eq!(
                        draft.islands().known().unwrap().enabled,
                        id == "native-islands-style",
                        "{size:?} {page:?} {id}"
                    );
                }
                let viewport = ui.bounds(app.settings_view(), "settings-viewport");
                for &(target, _, before) in &targets {
                    let now = ui.bounds(app.settings_view(), target);
                    assert!(
                        now.contains(before.center())
                            && (now.y - before.y).abs() < 1.
                            && now.y >= viewport.y
                            && now.y + now.height <= viewport.y + viewport.height,
                        "{page:?} {size:?} after {id}, {target}: {before:?} -> {now:?} vs {viewport:?}"
                    );
                }
            }
        }
    }
}
