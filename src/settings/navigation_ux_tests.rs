use super::*;
use crate::config::Config;
use crate::desktop::profiles::Domain;
use crate::displays::test_support::{Wire, info, isolated};
use crate::drawer::Widget;
use crate::native_test::Native;
use crate::settings::tests::{send_settings, settle_settings};
use crate::settings::{canvas, placement, profiles};
use cosmic::iced::{Event, Size, mouse};
use cosmic::{Application, app::Core};

fn app(page: Page) -> Settings {
    std::fs::write(
        Config::path().unwrap(),
        r#"{"setup_dismissed":true,"glance":{"enabled":false},"enabled_widgets":["clock","weather","notes"],"future_preference":37}"#,
    ).unwrap();
    let (mut app, initial) = Settings::init(Core::default(), page);
    settle_settings(&mut app, initial);
    app
}

fn click(app: &mut Settings, native: &mut Native, id: &str) {
    let point = crate::settings::tests::native_reveal(app, native, id).center();
    for event in [
        mouse::Event::CursorMoved { position: point },
        mouse::Event::ButtonPressed(mouse::Button::Left),
        mouse::Event::ButtonReleased(mouse::Button::Left),
    ] {
        for message in native
            .event(app.settings_view(), Event::Mouse(event), point)
            .0
        {
            send_settings(app, message);
        }
    }
}

#[test]
fn setup_navigation_keeps_reviews_and_root_returns_to_browse() {
    if isolated(
        "settings::navigation::ux_regressions::setup_navigation_keeps_reviews_and_root_returns_to_browse",
    ) {
        return;
    }
    let mut app = app(Page::DesktopProfiles);
    let before = std::fs::read(Config::path().unwrap()).unwrap();
    send_settings(
        &mut app,
        Message::Profiles(profiles::Message::Select(profiles::Selection::Preset(
            "paper",
        ))),
    );
    send_settings(
        &mut app,
        Message::Profiles(profiles::Message::Include(Domain::Wallpaper, false)),
    );
    assert!(app.profiles.touched());
    let selection = app.profiles.selection().clone();
    let mut native = Native::new(Size::new(1280., 900.));
    // The header's Back link ("Looks") leaves the review and keeps it.
    click(&mut app, &mut native, "settings-back");
    assert!(!app.profiles.review_open());
    assert!(
        app.profiles
            .parked()
            .iter()
            .any(|p| p.selection() == &selection)
    );
    send_settings(
        &mut app,
        Message::Profiles(profiles::Message::Select(profiles::Selection::Preset(
            "calm",
        ))),
    );
    send_settings(
        &mut app,
        Message::Profiles(profiles::Message::Include(Domain::Wallpaper, false)),
    );
    send_settings(
        &mut app,
        Message::ResumeKept(KeptTarget::Setup(selection.clone())),
    );
    assert!(
        app.profiles
            .parked()
            .iter()
            .any(|p| p.selection() == &profiles::Selection::Preset("calm")),
        "resuming another review preserves the current one"
    );
    let task = app.open_root(Page::DesktopProfiles);
    settle_settings(&mut app, task);
    send_settings(
        &mut app,
        Message::ResumeKept(KeptTarget::Setup(selection.clone())),
    );
    assert_eq!(app.profiles.selection(), &selection);
    let task = app.open_root(Page::DesktopProfiles);
    settle_settings(&mut app, task);
    assert!(!app.profiles.review_open());
    assert!(!app.profiles.saved_collection);
    assert!(
        app.profiles
            .parked()
            .iter()
            .any(|p| p.selection() == &selection)
    );
    send_settings(&mut app, Message::Page(Page::Clock));
    let task = app.open_root(Page::DesktopProfiles);
    settle_settings(&mut app, task);
    assert!(
        !app.profiles.review_open(),
        "a root click never resumes the parked review"
    );
    assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), before);
}

#[test]
fn back_from_setup_review_reaches_its_named_search_destination() {
    if isolated(
        "settings::navigation::ux_regressions::back_from_setup_review_reaches_its_named_search_destination",
    ) {
        return;
    }
    let mut app = app(Page::Clock);
    send_settings(&mut app, Message::SearchSettings("setups".into()));
    send_settings(&mut app, Message::SearchFirst);
    send_settings(
        &mut app,
        Message::Profiles(profiles::Message::Select(profiles::Selection::Preset(
            "paper",
        ))),
    );
    send_settings(
        &mut app,
        Message::Profiles(profiles::Message::Include(Domain::Wallpaper, false)),
    );
    assert_eq!(app.back_title().as_deref(), Some("Search results"));
    send_settings(&mut app, Message::Back);
    assert_eq!(app.search_query, "setups");
    assert_eq!(app.page, Page::Clock);
    assert!(
        app.profiles
            .parked()
            .iter()
            .any(|p| p.selection() == &profiles::Selection::Preset("paper"))
    );
    send_settings(&mut app, Message::SearchSettings(String::new()));
    send_settings(&mut app, Message::SetupsTab(true));
    send_settings(&mut app, Message::Page(Page::Weather));
    send_settings(&mut app, Message::Back);
    assert_eq!(app.page, Page::DesktopProfiles);
    assert!(app.profiles.saved_collection, "Back restores the Saved tab");
    assert!(
        !app.profiles.review_open(),
        "Back restores the list rather than opening a retained review"
    );
    send_settings(&mut app, Message::SearchSettings("recent changes".into()));
    send_settings(&mut app, Message::SearchFirst);
    assert_eq!(app.page, Page::Changes);
    assert_eq!(app.back_title().as_deref(), Some("Search results"));
    send_settings(&mut app, Message::Back);
    assert_eq!(app.search_query, "recent changes");
    assert_ne!(app.page, Page::Changes);
}

#[test]
fn theme_browser_and_bar_objects_follow_named_history() {
    if isolated(
        "settings::navigation::ux_regressions::theme_browser_and_bar_objects_follow_named_history",
    ) {
        return;
    }
    let mut app = app(Page::Clock);
    send_settings(&mut app, Message::Page(Page::Themes));
    send_settings(&mut app, Message::ContentScrolled(120.));
    // Showing every style is part of the page, not a step in its history.
    send_settings(&mut app, Message::ToggleSection("appearance-all-styles"));
    assert_eq!(app.page_scroll.get(Page::Themes.key()), Some(&120.));
    assert_eq!(app.back_title().as_deref(), Some("Clock"));
    send_settings(
        &mut app,
        Message::OpenBar(crate::desktop::panels::PanelKind::Panel),
    );
    send_settings(
        &mut app,
        Message::OpenBar(crate::desktop::panels::PanelKind::Dock),
    );
    assert_eq!(app.back_title().as_deref(), Some("Panel"));
    send_settings(&mut app, Message::Back);
    assert_eq!(
        app.desktop.selected,
        crate::desktop::panels::PanelKind::Panel
    );
    for (query, bar) in [
        ("dock", crate::desktop::panels::PanelKind::Dock),
        ("panel", crate::desktop::panels::PanelKind::Panel),
    ] {
        send_settings(&mut app, Message::SearchResult(search(query)[0]));
        assert_eq!(app.desktop.selected, bar);
    }
}

#[test]
fn moved_design_search_controls_and_position_content_link_are_reachable() {
    if isolated(
        "settings::navigation::ux_regressions::moved_design_search_controls_and_position_content_link_are_reachable",
    ) {
        return;
    }
    let mut app = app(Page::Clock);
    for query in ["analog", "clock weight", "clock surface", "glance font"] {
        let hit = search(query)[0];
        send_settings(&mut app, Message::SearchResult(hit));
        assert_eq!(app.object_tab, ObjectTab::Design, "{query}");
        let mut native = Native::new(Size::new(1280., 900.));
        assert!(
            native
                .try_bounds(app.settings_view(), hit.anchor())
                .is_some(),
            "{query}"
        );
    }
    send_settings(&mut app, Message::Page(Page::Clock));
    send_settings(&mut app, Message::ObjectTab(ObjectTab::Position));
    let mut native = Native::new(Size::new(1280., 900.));
    click(&mut app, &mut native, "layout-content-settings");
    assert_eq!(app.object_tab, ObjectTab::Content);
    assert_eq!(app.page, Page::Clock);
}

#[test]
fn position_location_is_previewed_recovered_and_applied_with_one_undo() {
    if isolated(
        "settings::navigation::ux_regressions::position_location_is_previewed_recovered_and_applied_with_one_undo",
    ) {
        return;
    }
    let mut app = app(Page::Clock);
    let wire = Wire::new();
    for (id, name) in [(1, "DP-1"), (2, "DP-2")] {
        send_settings(
            &mut app,
            Message::DisplayOutput(
                crate::displays::OutputEvent::Created(Some(info(Some(name), (1920, 1080)))),
                wire.output(id),
            ),
        );
    }
    send_settings(&mut app, Message::MonitorPreview("DP-1".into()));
    send_settings(&mut app, Message::ObjectTab(ObjectTab::Position));
    let before = std::fs::read(Config::path().unwrap()).unwrap();
    send_settings(
        &mut app,
        Message::Placement(placement::Message::Nudge([1, 0], false)),
    );
    let geometry = app.placement.state();
    send_settings(
        &mut app,
        Message::WidgetMonitor(Widget::Clock, Some("DP-2".into())),
    );
    send_settings(&mut app, Message::WidgetMonitorHide(Widget::Clock, true));
    assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), before);
    assert_eq!(
        app.canvas_config().widget_monitors["clock"]
            .display
            .as_deref(),
        Some("DP-2")
    );
    assert!(app.canvas_config().widget_monitors["clock"].hide_disconnected);
    assert_eq!(
        app.placement.state(),
        geometry,
        "changing location keeps the geometry preview"
    );
    send_settings(&mut app, Message::Canvas(canvas::Message::Undo));
    assert!(!app.canvas_config().widget_monitors["clock"].hide_disconnected);
    let saved = app.canvas_saved().unwrap();
    send_settings(&mut app, Message::Canvas(canvas::Message::Cancel));
    assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), before);
    app.restore_canvas(saved).unwrap();
    assert_eq!(
        app.canvas_config().widget_monitors["clock"]
            .display
            .as_deref(),
        Some("DP-2")
    );
    let id = app.canvas.as_ref().unwrap().id;
    send_settings(&mut app, Message::Canvas(canvas::Message::Apply(id)));
    assert!(!app.error, "{}", app.status);
    assert_eq!(
        Config::load().widget_monitors["clock"].display.as_deref(),
        Some("DP-2")
    );
    send_settings(&mut app, Message::UndoDesktop);
    let after: serde_json::Value =
        serde_json::from_slice(&std::fs::read(Config::path().unwrap()).unwrap()).unwrap();
    let before: serde_json::Value = serde_json::from_slice(&before).unwrap();
    assert_eq!(
        after, before,
        "one Undo restores both geometry and monitor assignment"
    );
}

#[test]
fn preview_conflict_choices_render_and_resolve_at_compact_size() {
    if isolated(
        "settings::navigation::ux_regressions::preview_conflict_choices_render_and_resolve_at_compact_size",
    ) {
        return;
    }
    use crate::desktop::profiles as records;
    let mut app = app(Page::DesktopProfiles);
    Config::save_changes(serde_json::json!({"appearance":{"opacity":92,"corner_radius":12}}))
        .unwrap();
    app.config = Config::load();
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let profile = records::import_local(
        serde_json::json!({
            "format":"desktop-cards-profile", "version":records::VERSION, "name":"Conflict preview",
            "widget_style":{"appearance":{"opacity":70,"corner_radius":18}}
        })
        .to_string()
        .as_bytes(),
    )
    .unwrap();
    let id = records::ProfileLibrary::new(&store)
        .create(&profile)
        .unwrap();
    send_settings(
        &mut app,
        Message::Profiles(profiles::Message::Select(profiles::Selection::Saved(id))),
    );
    send_settings(
        &mut app,
        Message::Profiles(profiles::Message::Include(Domain::WidgetStyle, true)),
    );
    send_settings(&mut app, Message::Page(Page::Weather));
    Config::save_changes(serde_json::json!({"appearance":{"opacity":80,"corner_radius":24}}))
        .unwrap();
    send_settings(&mut app, Message::Page(Page::DesktopProfiles));
    assert_eq!(app.profiles.conflict_values().len(), 2);
    assert!(!app.profiles.can_apply());
    let before = std::fs::read(Config::path().unwrap()).unwrap();
    send_settings(&mut app, Message::Resized(Size::new(820., 600.)));
    let mut native = Native::new(Size::new(820., 600.));
    assert!(native.duplicate_ids(app.settings_view()).is_empty());
    click(&mut app, &mut native, "review-preview-conflicts");
    native.capture(
        app.settings_view(),
        &cosmic::Theme::dark(),
        "ux-conflicts-820",
    );
    let apply = native.bounds(app.settings_view(), "profiles-confirm");
    assert!(apply.y >= 0. && apply.y + apply.height <= 600.);
    click(
        &mut app,
        &mut native,
        "conflict-current-widget:/appearance/opacity",
    );
    assert_eq!(app.profiles.conflict_values().len(), 1);
    click(
        &mut app,
        &mut native,
        "conflict-preview-widget:/appearance/corner_radius",
    );
    assert!(app.profiles.conflict_values().is_empty());
    assert!(app.profiles.can_apply());
    assert!(native.duplicate_ids(app.settings_view()).is_empty());
    let _ = native.render(app.settings_view(), &cosmic::Theme::dark());
    assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), before);
}

/// Explanations sit behind a "?": hover shows a tooltip, a click shows the
/// line under the title and a second click hides it. "Show explanations"
/// brings every line back and is saved.
#[test]
fn explanations_open_from_question_mark_and_can_always_show() {
    if isolated(
        "settings::navigation::ux_regressions::explanations_open_from_question_mark_and_can_always_show",
    ) {
        return;
    }
    use crate::settings::view::explain;
    let mut app = app(Page::General);
    send_settings(
        &mut app,
        Message::AppSettingsPage(crate::settings::view::AppSettingsPage::Interface),
    );
    let (title, line) = (
        "Animate settings",
        "Sections slide open when you expand them",
    );
    let key = explain::key(title);
    let id = format!("explain-{key:016x}");
    for width in [820., 1280.] {
        let size = Size::new(width, 900.);
        send_settings(&mut app, Message::Resized(size));
        let mut native = Native::new(size);
        assert!(native.duplicate_ids(app.settings_view()).is_empty());
        assert!(
            native.text_all(app.settings_view(), line).is_empty(),
            "hidden at first"
        );
        assert_eq!(native.text_all(app.settings_view(), title).len(), 1);
        for (theme, name) in [
            (cosmic::Theme::light(), "light"),
            (cosmic::Theme::dark(), "dark"),
        ] {
            native.capture(
                app.settings_view(),
                &theme,
                &format!("explain-closed-{width}-{name}"),
            );
            let mark = native.bounds(app.settings_view(), &id);
            native.capture_hover(
                app.settings_view(),
                &theme,
                mark.center(),
                &format!("explain-hover-{width}-{name}"),
            );
        }
        click(&mut app, &mut native, &id);
        assert_eq!(app.explained, Some((Page::General, key)));
        assert_eq!(
            native.text_all(app.settings_view(), line).len(),
            1,
            "shown after a click"
        );
        for (theme, name) in [
            (cosmic::Theme::light(), "light"),
            (cosmic::Theme::dark(), "dark"),
        ] {
            native.capture(
                app.settings_view(),
                &theme,
                &format!("explain-open-{width}-{name}"),
            );
        }
        click(&mut app, &mut native, &id);
        assert_eq!(app.explained, None);
        assert!(
            native.text_all(app.settings_view(), line).is_empty(),
            "hidden again"
        );
    }

    // Opening another section closes the open explanation.
    let mut native = Native::new(Size::new(1280., 900.));
    click(&mut app, &mut native, &id);
    assert!(app.explained.is_some());
    send_settings(
        &mut app,
        Message::AppSettingsPage(crate::settings::view::AppSettingsPage::Help),
    );
    assert_eq!(app.explained, None);
    send_settings(
        &mut app,
        Message::AppSettingsPage(crate::settings::view::AppSettingsPage::Interface),
    );

    click(&mut app, &mut native, "settings-explanations-toggle");
    assert!(app.config.show_explanations);
    assert_eq!(Config::load().show_explanations, true);
    assert_eq!(native.text_all(app.settings_view(), line).len(), 1);
    assert!(
        native.try_bounds(app.settings_view(), &id).is_none(),
        "no ? when shown"
    );
    assert!(native.duplicate_ids(app.settings_view()).is_empty());
    native.capture(
        app.settings_view(),
        &cosmic::Theme::dark(),
        "explain-always-1280-dark",
    );
    send_settings(&mut app, Message::UndoPreferences);
    assert!(!Config::load().show_explanations);
}

/// Live state stays on screen: the Updates row on the Halcyon page says
/// what is happening without any click.
#[test]
fn live_state_lines_stay_visible_without_explanations() {
    if isolated(
        "settings::navigation::ux_regressions::live_state_lines_stay_visible_without_explanations",
    ) {
        return;
    }
    let mut app = app(Page::General);
    assert!(!app.config.show_explanations);
    let mut native = Native::new(Size::new(1280., 900.));
    let line = app.updates_summary_line();
    assert!(!line.is_empty());
    assert_eq!(native.text_all(app.settings_view(), &line).len(), 1);
}

#[test]
fn structure_accessibility_and_app_settings_routes() {
    if isolated(
        "settings::navigation::ux_regressions::structure_accessibility_and_app_settings_routes",
    ) {
        return;
    }
    use crate::settings::view::AppSettingsPage;
    // Accessibility lives under Desktop. Older app settings links still work.
    assert_eq!(Page::DesktopMotion.sidebar(), Page::DesktopMotion);
    assert_eq!(Page::DesktopMotion.parent(), Some(Page::DesktopMenu));
    assert_eq!(Page::General.nav_title(), "App settings");
    assert_eq!(Page::parse("accessibility"), Page::DesktopMotion);
    assert_eq!(Page::parse("halcyon"), Page::General);
    assert_eq!(Page::parse("general"), Page::General);
    let mut app = app(Page::Overview);
    for width in [820., 1280.] {
        let size = Size::new(width, if width <= 820. { 600. } else { 800. });
        send_settings(&mut app, Message::Resized(size));
        let mut native = Native::new(Size::new(width, size.height - 48.));
        click(&mut app, &mut native, "nav-desktop-controls");
        click(&mut app, &mut native, "desktop-motion");
        assert_eq!(app.page, Page::DesktopMotion);
        assert!(native.duplicate_ids(app.settings_view()).is_empty());
        for (theme, name) in [
            (cosmic::Theme::light(), "light"),
            (cosmic::Theme::dark(), "dark"),
        ] {
            native.capture(
                app.settings_view(),
                &theme,
                &format!("structure-accessibility-{width}-{name}"),
            );
        }
        click(&mut app, &mut native, "nav-general");
        assert_eq!(app.page, Page::General);
        let viewport = native.bounds(app.settings_view(), "settings-viewport");
        let last = native.bounds(app.settings_view(), "app-settings-help");
        assert!(last.y + last.height <= viewport.y + viewport.height);
        native.text_bounds(
            app.settings_view(),
            concat!("Halcyon ", env!("CARGO_PKG_VERSION")),
        );
        for (enabled, text) in [
            (false, "Screen sharing mode · Usage reporting off"),
            (true, "Screen sharing mode · Usage reporting on"),
        ] {
            app.usage_enabled = enabled;
            native.text_bounds(app.settings_view(), text);
            assert!(
                native
                    .text_all(app.settings_view(), "Nothing is shared")
                    .is_empty()
            );
        }
        app.usage_enabled = false;
        // The landing no longer repeats Accessibility.
        assert!(
            native
                .try_bounds(app.settings_view(), "settings-accessibility")
                .is_none()
        );
        assert!(
            native
                .try_bounds(app.settings_view(), "app-settings-interface")
                .is_some()
        );
        for (theme, name) in [
            (cosmic::Theme::light(), "light"),
            (cosmic::Theme::dark(), "dark"),
        ] {
            native.capture(
                app.settings_view(),
                &theme,
                &format!("structure-halcyon-{width}-{name}"),
            );
        }
        // Startup: no second Show widgets and no second setup entry.
        click(&mut app, &mut native, "app-settings-operation");
        assert_eq!(app.app_settings_page, AppSettingsPage::Operation);
        assert!(
            native
                .text_all(app.settings_view(), "Show widgets on the desktop")
                .is_empty()
        );
        assert!(
            native
                .text_all(app.settings_view(), "Finish setting up")
                .is_empty()
        );
        assert_eq!(
            native.text_all(app.settings_view(), "Set up again").len(),
            1
        );
        for (theme, name) in [
            (cosmic::Theme::light(), "light"),
            (cosmic::Theme::dark(), "dark"),
        ] {
            native.capture(
                app.settings_view(),
                &theme,
                &format!("structure-startup-{width}-{name}"),
            );
        }
        send_settings(&mut app, Message::AppSettingsPage(AppSettingsPage::Home));
    }
    // Show widgets has one home: the Widgets page.
    send_settings(&mut app, Message::Page(Page::Widgets));
    let mut native = Native::new(Size::new(1280., 800.));
    assert_eq!(
        native.text_all(app.settings_view(), "Show widgets").len(),
        1
    );
    // Search speaks the new names and still understands the old ones.
    for (query, label) in [
        ("edge menu", "Edge menu"),
        ("widget controls", "Edge menu"),
        ("accessibility", "Reduce motion"),
    ] {
        assert!(
            crate::settings::navigation::search(query)
                .iter()
                .any(|hit| hit.label == label),
            "{query}"
        );
    }
}

/// ON-13: Running and startup opens with whether Halcyon is on, and the
/// button that changes it.
#[test]
fn on13_running_and_startup_says_whether_halcyon_is_on() {
    if isolated(
        "settings::navigation::ux_regressions::on13_running_and_startup_says_whether_halcyon_is_on",
    ) {
        return;
    }
    use crate::settings::view::AppSettingsPage;
    let mut app = app(Page::General);
    for size in [Size::new(820., 600.), Size::new(1280., 800.)] {
        send_settings(&mut app, Message::Resized(size));
        send_settings(&mut app, Message::AppSettingsPage(AppSettingsPage::Home));
        let mut native = Native::new(size);
        native.text_bounds(app.settings_view(), "Running and startup");
        click(&mut app, &mut native, "app-settings-operation");
        assert_eq!(app.app_settings_page, AppSettingsPage::Operation);
        // A preview has no service to stop.
        native.text_bounds(app.settings_view(), "Not available in this preview");
        crate::settings::DRAW_REAL_SERVICE.with(|real| real.set(true));
        app.service_known = true;
        app.busy = false;
        for (running, title, detail, action, name) in [
            (
                true,
                "Background service",
                "Running · Manages widgets, colors and schedules",
                "Stop",
                "running",
            ),
            (
                false,
                "Background service",
                "Stopped · Start it to run widgets and schedules",
                "Start",
                "stopped",
            ),
        ] {
            app.service.running = running;
            let state = native.text_bounds(app.settings_view(), title);
            native.text_bounds(app.settings_view(), detail);
            let startup = native.text_bounds(app.settings_view(), "Start when you sign in");
            assert!(state.y < startup.y, "{name} comes first");
            let button = native.bounds(app.settings_view(), "service-running");
            assert!(
                (button.y - state.y).abs() < 40.,
                "{name}: {button:?} {state:?}"
            );
            assert!(!native.text_all(app.settings_view(), action).is_empty());
            assert!(
                native
                    .text_all(app.settings_view(), "Keep running in the background")
                    .is_empty()
            );
            for (theme, theme_name) in [
                (cosmic::Theme::light(), "light"),
                (cosmic::Theme::dark(), "dark"),
            ] {
                native.capture(
                    app.settings_view(),
                    &theme,
                    &format!("on13-{name}-{}-{theme_name}", size.width),
                );
            }
        }
        // Messages run with the preview's service, so nothing asks systemctl.
        crate::settings::DRAW_REAL_SERVICE.with(|real| real.set(false));
        send_settings(&mut app, Message::AppSettingsPage(AppSettingsPage::Home));
        app.service.running = false;
        crate::settings::DRAW_REAL_SERVICE.with(|real| real.set(true));
        native.text_bounds(app.settings_view(), "Stopped");
        crate::settings::DRAW_REAL_SERVICE.with(|real| real.set(false));
    }
    // Both ways to stop are on this page: the Stop button above, and Stop
    // using Halcyon, which search lists first for these words.
    let hits = crate::settings::navigation::search("stop halcyon");
    assert_eq!(hits[0].page, Page::General);
    assert_eq!(hits[0].app_destination(), AppSettingsPage::Operation);
    assert!(
        hits.iter()
            .take(3)
            .any(|hit| hit.label == "Running and startup"),
        "{hits:?}"
    );
}

#[test]
fn builder_first_visit_opens_widget_update_review_once() {
    if isolated(
        "settings::navigation::ux_regressions::builder_first_visit_opens_widget_update_review_once",
    ) {
        return;
    }
    let mut app = app(Page::Overview);
    assert!(!app.design.managed, "an existing profile starts unmigrated");
    assert!(!app.design.review);
    // The first visit asks nothing, and the builder offers no update of
    // its own: Apply design is ready to press.
    send_settings(&mut app, Message::Page(Page::Builder));
    assert!(!app.design.review, "the first visit opens no review");
    let size = Size::new(1280., 800.);
    send_settings(&mut app, Message::Resized(size));
    let mut native = Native::new(size);
    assert!(
        native
            .try_bounds(app.settings_view(), "design-review")
            .is_none()
    );
    assert!(
        native
            .try_bounds(app.settings_view(), "design-migrate")
            .is_none()
    );
    // Apply design asks about the update, in one place, with Not now.
    click(&mut app, &mut native, "recipe-apply");
    assert!(app.design.review && app.design.apply_after);
    assert!(
        native
            .try_bounds(app.settings_view(), "recipe-update")
            .is_some()
    );
    for (theme, name) in [
        (cosmic::Theme::light(), "light"),
        (cosmic::Theme::dark(), "dark"),
    ] {
        native.capture(
            app.settings_view(),
            &theme,
            &format!("structure-builder-review-{name}"),
        );
    }
    // Not now closes it; nothing migrated.
    click(&mut app, &mut native, "recipe-not-now");
    assert!(!app.design.review);
    assert!(!app.design.managed);
    // Leaving closes a question the builder asked: Updates stays calm.
    click(&mut app, &mut native, "recipe-apply");
    assert!(app.design.review);
    send_settings(&mut app, Message::Page(Page::General));
    assert!(!app.design.review);
    send_settings(&mut app, Message::Page(Page::Builder));
    assert!(!app.design.review);
    assert!(!app.design.managed);
}

#[test]
fn on16_sample_events_say_they_are_samples() {
    if isolated("settings::navigation::ux_regressions::on16_sample_events_say_they_are_samples") {
        return;
    }
    let note = "Sample";
    let mut app = app(Page::Calendar);
    app.calendar.connection = crate::calendar::Connection::default();
    for size in [Size::new(820., 600.), Size::new(1280., 800.)] {
        send_settings(&mut app, Message::Resized(size));
        app.calendar.client_ready = false;
        app.calendar.subscription_form = false;
        let mut native = Native::new(size);
        // The note sits right under the sample, above the ways to connect.
        let scene = native.bounds(app.settings_view(), "desktop-scene");
        let label = native.text_bounds(app.settings_view(), note);
        let add = native.bounds(app.settings_view(), "calendar-add-open");
        assert!(scene.y + scene.height <= label.y, "{scene:?} {label:?}");
        assert!(label.y + label.height <= add.y, "{label:?} {add:?}");
        // WID-14: one way to add a calendar, not a second button beside
        // the note that starts a different flow.
        assert!(
            native
                .try_bounds(app.settings_view(), "calendar-sample-connect")
                .is_none()
        );
        for (theme, name) in [
            (cosmic::Theme::light(), "light"),
            (cosmic::Theme::dark(), "dark"),
        ] {
            native.capture(
                app.settings_view(),
                &theme,
                &format!("on16-calendar-sample-{}-{name}", size.width),
            );
        }
        // Add calendar opens the chooser of every kind, with or without
        // Google sign-in.
        for google in [false, true] {
            app.calendar.client_ready = google;
            app.calendar.chooser = false;
            click(&mut app, &mut native, "calendar-add-open");
            assert!(app.calendar.chooser, "google: {google}");
            assert!(!app.calendar.subscription_form);
        }
        app.calendar.chooser = false;
        app.calendar.client_ready = false;
    }
    // Without an event of your own to show, the editor keeps its examples.
    app.calendar.connection.backend = crate::calendar::Backend::Subscription;
    app.calendar.connection.account = "Calendar links".into();
    let size = Size::new(1280., 800.);
    let mut native = Native::new(size);
    native.text_bounds(
        app.settings_view(),
        "Sample · yours show here when there are any today or tomorrow.",
    );
    native.bounds(app.settings_view(), "calendar-sample-note");
}
