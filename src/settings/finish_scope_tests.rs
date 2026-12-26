#[test]
fn desktop_finish_opens_in_settings_without_changing_other_widgets() {
    use crate::rain::{Effect, Glass, GlassMode};
    use crate::settings::rain::{Edit, FinishTarget};
    if desktop_test_child(
        "desktop_finish_opens_in_settings_without_changing_other_widgets",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let old = Config::load().rain;
    let mut shared = old.clone();
    shared.enabled = true;
    shared.effect = Effect::Lens;
    let mut local = Glass::default().preset(GlassMode::Smoked);
    local.tint = 40;
    local.opacity = 45;
    local.radius = Some(16);
    let linked = Glass::default().preset(GlassMode::Crystal);
    let studio = shared.finishes.insert("Studio", Some(linked), 30).unwrap();
    let w = Widget::Weather;
    for card in [w, Widget::Clock] {
        shared.finishes.links.insert(card, studio);
    }
    let mut start = shared.clone();
    start.finishes.set_individual(w, Some(local));
    Config::save_rain(&old, &start).unwrap();
    let (mut app, initial) = Settings::init(Core::default(), Page::Weather);
    settle_settings(&mut app, initial);
    // An active lens must not make the two base materials look identical.
    {
        use crate::materials::{Finish, Kind};
        let previous = app.config.rain.glass.replace(Glass::default().preset(GlassMode::Prism));
        assert_eq!(app.config.rain.active_glass().unwrap().mode, GlassMode::Prism);
        assert_eq!(app.finish_summary(Some(Finish::new(Kind::Clear))), "Clear glass, 38% see-through");
        assert_eq!(app.finish_summary(Some(Finish::new(Kind::Smoked))), "Smoked glass, 6% see-through");
        app.config.rain.glass = previous;
    }
    let size = Size::new(1000., 830.);
    send_settings(&mut app, Message::Resized(size));
    let mut native = if std::env::var_os("HALCYON_RAIN_GPU_TEST").is_some() {
        crate::native_test::Native::with_backend(size, "wgpu")
    } else {
        crate::native_test::Native::new(size)
    };
    let status = native_reveal(&app, &mut native, "choose-widget-finish");
    let name = native.text_bounds(app.settings_view(), "Smoked · this widget only");
    assert!(name.y < status.y + status.height + 10.);
    native_click(&mut app, &mut native, "choose-widget-finish");
    drive_wallpaper(&mut app);
    assert_eq!(app.rain.current_finish, FinishTarget::Individual(w));
    assert_eq!(app.rain.current_finish.read(&start).glass, Some(local));
    assert_eq!(Config::load().rain, start);
    native_click(&mut app, &mut native, "widget-glass-prism");
    drive_wallpaper(&mut app);
    let prism = Config::load().rain;
    assert_eq!(prism.finishes.individual(w).unwrap().mode, GlassMode::Prism);
    assert_eq!(prism.finishes.linked(Widget::Clock).unwrap().glass, Some(linked));
    assert_eq!(prism.glass, start.glass);
    native.capture(app.settings_view(), &cosmic::Theme::dark(), "settings-prism-local");
    native_click(&mut app, &mut native, "widget-glass-frosted");
    drive_wallpaper(&mut app);
    let saved = Config::load().rain;
    assert_eq!(
        saved.finishes.individual(w).unwrap().mode,
        GlassMode::Frosted
    );
    let mut untouched = saved.clone();
    untouched.finishes.set_individual(w, None);
    assert_eq!(untouched, shared);
    native_click(&mut app, &mut native, "customize-widget-glass");
    native_click(&mut app, &mut native, "widget-glass-tab-tint");
    native_click(&mut app, &mut native, "glass-tint-color");
    send_settings(
        &mut app,
        Message::ColorWell(color_well::Message::Pick([0.8, 0.2, 0.6])),
    );
    drive_wallpaper(&mut app);
    let dyed = Config::load().rain;
    assert_eq!(
        dyed.finishes.individual(w).unwrap().color,
        Some([204, 51, 153])
    );
    assert_eq!(
        dyed.finishes.linked(Widget::Clock).unwrap().glass,
        Some(linked)
    );
    native.scroll(app.settings_view(), "settings-content", -10000.);
    native.capture(
        app.settings_view(),
        &window_style::current(&app.config),
        "finish-scope-weather",
    );
    native_click(&mut app, &mut native, "widget-glass-follow");
    drive_wallpaper(&mut app);
    assert_eq!(Config::load().rain, shared);
    assert_eq!(app.rain.current_finish.read(&shared).glass, Some(linked));
    send_settings(&mut app, Message::UndoDesktop);
    drive_wallpaper(&mut app);
    assert_eq!(Config::load().rain, dyed);

    // Saving a copy must use the visible tint and preserve both links.
    send_settings(&mut app, Message::Rain(Edit::FinishName("Berry".into())));
    send_settings(&mut app, Message::Rain(Edit::StoreFinish { copy: true }));
    drive_wallpaper(&mut app);
    let library = Config::load().rain.finishes;
    let id = app.rain.current_finish.saved().unwrap();
    assert_eq!(library.entries[&id].glass, dyed.finishes.individual(w));
    assert_eq!(library.links, shared.finishes.links);
    native_click(&mut app, &mut native, "glass-edit-individual");
    assert_eq!(app.rain.current_finish, FinishTarget::Individual(w));

    // The library can lose the active entry when Undo removes the copy.
    send_settings(
        &mut app,
        Message::Rain(Edit::SelectFinish(FinishTarget::Saved(id))),
    );
    send_settings(&mut app, Message::UndoDesktop);
    drive_wallpaper(&mut app);
    assert_eq!(Config::load().rain, dyed);
    native_click(&mut app, &mut native, "glass-missing-back");
    assert_eq!(app.rain.current_finish, FinishTarget::Individual(w));
    assert_eq!(Config::load().rain, dyed);
}

#[test]
fn finish_editor_does_not_turn_on_global_glass_or_replace_weather() {
    use crate::rain::{Effect, Glass, GlassMode, Preferences};
    use crate::settings::rain::FinishTarget;
    for (enabled, effect) in [(false, Effect::Lens), (true, Effect::Snow)] {
        let mut base = Preferences {
            enabled,
            effect,
            ..Default::default()
        };
        let original = Glass::default().preset(GlassMode::Smoked);
        let updated = Glass::default().preset(GlassMode::Crystal);
        let saved = base.finishes.insert("Cloud", Some(original), 20).unwrap();
        let w = Widget::Weather;
        base.finishes.set_individual(w, Some(original));
        for target in [FinishTarget::Saved(saved), FinishTarget::Individual(w)] {
            let mut sample = target.read(&base);
            assert_eq!(sample.active_glass(), Some(original));
            sample.glass = Some(updated);
            let next = target.store(&base, sample);
            let mut expected = base.clone();
            match target {
                FinishTarget::Saved(_) => {
                    expected.finishes.entries.get_mut(&saved).unwrap().glass = Some(updated)
                }
                _ => expected.finishes.set_individual(w, Some(updated)),
            }
            assert_eq!(next, expected);
        }
    }
}

#[test]
fn glass_distinguishes_preview_from_power_pause_and_keeps_the_switch_shared() {
    use crate::rain::{Effect, Glass, GlassMode, lifecycle::State};
    use crate::settings::rain::{Edit, FinishTarget};
    if desktop_test_child(
        "glass_distinguishes_preview_from_power_pause_and_keeps_the_switch_shared",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let old = Config::load().rain;
    let mut start = old.clone();
    start.enabled = true;
    start.effect = Effect::Lens;
    start.glass = Some(Glass::default().preset(GlassMode::Prism));
    start.pause_on_battery = true;
    let saved = start.finishes.insert("Test", start.glass, 50).unwrap();
    Config::save_rain(&old, &start).unwrap();
    let (mut app, initial) = Settings::init(Core::default(), Page::Appearance);
    settle_settings(&mut app, initial);
    send_settings(&mut app, Message::Rain(Edit::OpenGlass));
    drive_wallpaper(&mut app);
    let size = Size::new(820., 552.);
    let mut native = if std::env::var_os("HALCYON_RAIN_GPU_TEST").is_some() {
        crate::native_test::Native::with_backend(size, "wgpu")
    } else {
        crate::native_test::Native::new(size)
    };
    send_settings(&mut app, Message::Resized(Size::new(820., 600.)));
    let power = "effect-pause-on-battery";
    let paused = "Preview · Glass paused on battery";
    let mains = State {
        ready: true,
        ..State::default()
    };
    let battery = State {
        on_battery: true,
        ..mains
    };
    for (state, label) in [
        (State::default(), "Preview · Waiting for desktop session"),
        (mains, "Preview with sample data"),
        (
            State {
                locked: true,
                ..mains
            },
            "Preview · Desktop locked",
        ),
        (
            State {
                sleeping: true,
                ..mains
            },
            "Preview · Desktop suspended",
        ),
        (battery, paused),
    ] {
        send_settings(&mut app, Message::Rain(Edit::Lifecycle(state)));
        let line = native.text_bounds(app.settings_view(), label);
        assert!(line.y > 0. && line.y + line.height < native.size.height);
        assert_eq!(
            native.try_bounds(app.settings_view(), power).is_some(),
            state.on_battery
        );
        let tile = native.bounds(app.settings_view(), "widget-glass-prism");
        assert!(tile.y + tile.height <= native.size.height, "{tile:?}");
        assert!(native.overflowing_text(app.settings_view()).is_empty());
    }
    assert_eq!(Config::load().rain, start);
    native.capture(app.settings_view(), &cosmic::Theme::dark(), "glass-battery");
    native_click(&mut app, &mut native, power);
    drive_wallpaper(&mut app);
    let mut running = start.clone();
    running.pause_on_battery = false;
    assert_eq!(Config::load().rain, running);
    assert!(native.text_all(app.settings_view(), paused).is_empty());
    let recent = crate::desktop::DesktopStore::from_env()
        .unwrap()
        .recent_changes()
        .unwrap();
    let id = recent
        .undo_id
        .clone()
        .expect("battery change can be undone");
    let entry = recent.entries.iter().find(|item| item.id == id).unwrap();
    assert_eq!(entry.title(), "Changed Pause on battery");
    assert_eq!(support::change_page(entry), Page::WeatherEffects);
    assert_eq!(entry.widget_names().as_deref(), Some("Pause on battery"));
    let result = navigation::search("pause on battery")[0];
    assert_eq!(result.anchor(), power);
    send_settings(&mut app, Message::SearchResult(result));
    drive_wallpaper(&mut app);
    assert!(!app.rain.glass_editor);
    assert!(native.try_bounds(app.settings_view(), power).is_some());
    send_settings(&mut app, Message::Rain(Edit::Lifecycle(mains)));
    app.support.local.recent = recent;
    send_settings(&mut app, Message::Support(support::Message::OpenChange(id)));
    drive_wallpaper(&mut app);
    assert!(app.rain.glass_editor);
    assert!(app.open_sections.contains("customize-widget-glass"));
    assert!(native.try_bounds(app.settings_view(), power).is_some());
    assert_eq!(Config::load().rain, running);
    send_settings(&mut app, Message::UndoDesktop);
    drive_wallpaper(&mut app);
    assert_eq!(Config::load().rain, start);
    send_settings(&mut app, Message::Rain(Edit::Lifecycle(mains)));
    if !app.open_sections.contains("customize-widget-glass") {
        native_click(&mut app, &mut native, "customize-widget-glass");
    }
    assert!(native.try_bounds(app.settings_view(), power).is_some());
    send_settings(&mut app, Message::Rain(Edit::Lifecycle(battery)));
    for target in [
        FinishTarget::Saved(saved),
        FinishTarget::Individual(Widget::Music),
    ] {
        app.rain.current_finish = target;
        assert!(native.try_bounds(app.settings_view(), power).is_none());
    }
}

#[test]
fn glass_samples_compare_on_the_same_desktop_without_applying_a_finish() {
    if desktop_test_child(
        "glass_samples_compare_on_the_same_desktop_without_applying_a_finish",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    let (mut app, initial) = Settings::init(Core::default(), Page::Appearance);
    settle_settings(&mut app, initial);
    let initial_rain = Config::load().rain;
    send_settings(&mut app, Message::Rain(rain::Edit::OpenGlass));
    drive_wallpaper(&mut app);
    for (w, h) in [(820., 600.), (1280., 800.)] {
        let window = Size::new(w, h);
        let mut native = crate::native_test::Native::with_backend(
            Size::new(w, h - 48.),
            if std::env::var_os("HALCYON_RAIN_GPU_TEST").is_some() {
                "wgpu"
            } else {
                "tiny-skia"
            },
        );
        send_settings(&mut app, Message::Resized(window));
        let original = std::fs::read(Config::path().unwrap()).unwrap();
        let scene = native.bounds(app.settings_view(), "glass-live-preview");
        assert!(scene.width > 330. && scene.height > 185., "{scene:?}");
        let first = native.bounds(app.settings_view(), "widget-glass-classic");
        for mode in crate::rain::GlassMode::ALL {
            let tile = native.bounds(
                app.settings_view(),
                &format!("widget-glass-{}", mode.title().to_lowercase()),
            );
            if mode.follows_picture() {
                assert!(tile.y > first.y && tile.width >= 100. && tile.x + tile.width <= w, "{tile:?}");
                continue;
            }
            assert_eq!(tile.y, first.y);
            assert!(
                tile.width >= 100. && tile.x + tile.width <= w && tile.y + tile.height <= h - 48.,
                "{tile:?}"
            );
        }
        for (key, widget) in [
            ("weather", Widget::Weather),
            ("messages", Widget::Messages),
            ("music", Widget::Music),
        ] {
            native_click(&mut app, &mut native, &format!("glass-example-{key}"));
            assert_eq!(app.rain.glass_example, Some(widget));
            assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), original);
            assert!(native.duplicate_ids(app.settings_view()).is_empty());
            assert_eq!(
                native.bounds(app.settings_view(), "glass-live-preview"),
                scene
            );
            native.capture(
                app.settings_view(),
                &cosmic::Theme::dark(),
                &format!("glass-picker-{w}-{key}"),
            );
        }
        assert!(
            native
                .try_bounds(app.settings_view(), "widget-glass-liquid glass")
                .is_none()
        );
        for name in ["smoked glass", "frosted silk"] {
            let tile = native_reveal(&app, &mut native, &format!("widget-glass-{name}"));
            assert!(tile.y >= 0. && tile.center_y() < h - 48., "{tile:?}");
        }
        native.capture(
            app.settings_view(),
            &cosmic::Theme::dark(),
            &format!("glass-picker-{w}-adaptive"),
        );
        native_reveal(&app, &mut native, "widget-glass-prism");
        native_click(&mut app, &mut native, "widget-glass-prism");
        drive_wallpaper(&mut app);
        assert_eq!(
            Config::load().rain.active_glass().unwrap().mode,
            crate::rain::GlassMode::Prism
        );
        let plate = native.bounds(app.settings_view(), "widget-glass-prism");
        assert_eq!(plate.height, first.height);
        native.capture(
            app.settings_view(),
            &cosmic::Theme::dark(),
            &format!("glass-picker-{w}-prism"),
        );
        native_click(&mut app, &mut native, "customize-widget-glass");
        native.capture(
            app.settings_view(),
            &cosmic::Theme::dark(),
            &format!("glass-picker-{w}-adjust"),
        );
        native_click(&mut app, &mut native, "customize-widget-glass");
        native_click(&mut app, &mut native, "widget-glass-off");
        drive_wallpaper(&mut app);
        assert!(!Config::load().rain.enabled);
        send_settings(&mut app, Message::UndoDesktop);
        drive_wallpaper(&mut app);
        assert!(Config::load().rain.enabled);
        send_settings(&mut app, Message::UndoDesktop);
        drive_wallpaper(&mut app);
        assert_eq!(Config::load().rain, initial_rain);
    }
}

#[test]
fn widget_pages_show_the_individual_finish_only_inside_the_centered_preview() {
    if desktop_test_child(
        "widget_pages_show_the_individual_finish_only_inside_the_centered_preview",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    use crate::rain::{Effect, Glass, GlassMode};
    let root = isolated_root();
    let mut app = looks_desktop(&root);
    comfort_ridge_wallpaper(&root);
    let size = Size::new(820., 600.);
    let gpu = std::env::var_os("HALCYON_RAIN_GPU_TEST").is_some();
    let mut native = crate::native_test::Native::with_backend(
        Size::new(size.width, size.height - 48.),
        if gpu { "wgpu" } else { "tiny-skia" },
    );
    let finish = Glass::default().preset(GlassMode::Prism);
    let original = std::fs::read(Config::path().unwrap()).unwrap();
    for (size, suffix) in [(size, ""), (Size::new(1280., 800.), "-wide")] {
        send_settings(&mut app, Message::Resized(size));
        native.size = Size::new(size.width, size.height - 48.);
        for page in [
            Page::Music,
            Page::Messages,
            Page::Weather,
            Page::Glance,
            Page::Projects,
            Page::Devbox,
            Page::Notes,
            Page::Calendar,
            Page::Focus,
            Page::Tiles,
            Page::Devices,
            Page::Folder,
            Page::Markets,
        ] {
            let widget = navigation::widget_of(page).unwrap();
            send_settings(&mut app, Message::Page(page));
            native.scroll(app.settings_view(), "settings-content", -10000.);
            assert!(
                app.profiles.home_image().is_some(),
                "expected a wallpaper on {page:?}"
            );
            app.config.rain = Default::default();
            app.config.rain.enabled = false;
            assert!(
                native
                    .try_bounds(app.settings_view(), "widget-finish-preview")
                    .is_none()
            );
            app.config
                .rain
                .finishes
                .set_individual(widget, Some(finish));
            let stage = native.bounds(app.settings_view(), "widget-preview-stage");
            let plate = native.bounds(app.settings_view(), "widget-finish-preview");
            native.capture(
                app.settings_view(),
                &cosmic::Theme::dark(),
                &format!("widget-pane-{page:?}{suffix}").to_lowercase(),
            );
            assert!(
                (stage.center_x() - plate.center_x()).abs() < 1.
                    && (stage.center_y() - plate.center_y()).abs() < 1.,
                "{page:?} {stage:?} {plate:?}"
            );
            assert!(
                stage.width - plate.width > 27. && stage.height - plate.height > 27.,
                "{page:?} {stage:?} {plate:?}"
            );
            assert!(
                plate.width > 80.
                    && (plate.width <= 420. || page == Page::Markets)
                    && plate.height > 32.,
                "{page:?} {plate:?}"
            );
            app.config.rain.enabled = true;
            app.config.rain.effect = Effect::Lens;
            app.config.rain.glass = Some(Glass::default().preset(GlassMode::Frosted));
            app.config.rain.finishes.set_individual(widget, None);
            assert_eq!(
                native.bounds(app.settings_view(), "widget-finish-preview"),
                plate
            );
            app.config.rain = Config::load().rain;
        }
    }
    assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), original);
}

#[test]
fn daily_sections_edit_the_glass_of_the_visible_card_and_restore_standalone_choices() {
    if desktop_test_child(
        "daily_sections_edit_the_glass_of_the_visible_card_and_restore_standalone_choices",
        DesktopEnv {
            app_config: true,
            fixture: true,
            ..Default::default()
        },
    ) {
        return;
    }
    use crate::rain::{Glass, GlassMode};
    use crate::settings::rain::FinishTarget;
    let root = isolated_root();
    let mut app = looks_desktop(&root);
    comfort_ridge_wallpaper(&root);
    let original = std::fs::read(Config::path().unwrap()).unwrap();
    let mut native = crate::native_test::Native::new(Size::new(820., 552.));
    send_settings(&mut app, Message::Resized(Size::new(820., 600.)));
    for page in [Page::Calendar, Page::Weather, Page::Clock] {
        let widget = navigation::widget_of(page).unwrap();
        for grouped in [true, false] {
            // From the list, so Back doesn't name the glass editor.
            send_settings(&mut app, Message::Page(Page::Overview));
            send_settings(&mut app, Message::Page(page));
            app.config.glance.enabled = grouped;
            app.config.glance.show_clock = true;
            app.config.glance.show_weather = true;
            app.config.glance.show_calendar = true;
            app.config.rain.enabled = false;
            app.config.rain.finishes.set_individual(
                Widget::Glance,
                Some(Glass::default().preset(GlassMode::Prism)),
            );
            app.config
                .rain
                .finishes
                .set_individual(widget, Some(Glass::default().preset(GlassMode::Frosted)));
            app.samples.update(&app.config);
            let expected = if grouped { Widget::Glance } else { widget };
            native.text_bounds(app.settings_view(), "Widget glass");
            if grouped {
                native.text_bounds(app.settings_view(), "Daily overview · Prism");
                app.config
                    .rain
                    .finishes
                    .set_individual(Widget::Glance, None);
                app.config.rain.enabled = true;
                app.config.rain.effect = crate::rain::Effect::Lens;
                app.config.rain.glass = Some(Glass::default().preset(GlassMode::Crystal));
                native.text_bounds(
                    app.settings_view(),
                    "Daily overview · Crystal · all widgets",
                );
            } else {
                native.text_bounds(app.settings_view(), "Frosted · this widget only");
            }
            native_click(&mut app, &mut native, "choose-widget-finish");
            assert_eq!(
                app.rain.current_finish,
                FinishTarget::Individual(expected),
                "{page:?}, grouped = {grouped}"
            );
        }
    }
    send_settings(&mut app, Message::Page(Page::Glance));
    app.config.glance.enabled = true;
    app.config.appearance.contrast_assist = true;
    let title = "Text on busy wallpapers";
    native.text_bounds(app.settings_view(), title);
    let target = navigation::WIDGET_READABILITY;
    assert_eq!(navigation::search(title)[0], target);
    native_click(&mut app, &mut native, "glance-readability");
    assert_eq!(app.search_selected, Some(target));
    assert_eq!(app.page, Page::AppearanceMenu);
    native.text_bounds(app.settings_view(), target.label);
    assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), original);
}

#[test]
fn daily_readability_temporarily_backs_even_an_independent_transparent_card() {
    use crate::config::GlanceStyle;
    let mut config = Config::default();
    config.glance.enabled = true;
    config.glance.own_background = true;
    config.glance.style = GlanceStyle::Transparent;
    assert!(!config.glance_panel());
    let old = config.glance.clone();
    config.appearance.contrast_assist = true;
    assert!(config.glance_panel());
    config.appearance.contrast_assist = false;
    assert!(!config.glance_panel());
    assert_eq!(config.glance, old);
}
