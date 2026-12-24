use super::*;
use crate::displays::test_support::isolated;
use crate::settings::Page;
use crate::settings::tests::send_settings;
use crate::widget_style::resolver::{ClockFace, ClockSurface};
use cosmic::{Application, app::Core};

fn fixture() -> Settings {
    std::fs::write(Config::path().unwrap(), r#"{"setup_dismissed":true,"enabled_widgets":["clock","weather","notes"],"clock":{"face":"digital","format_24h":false},"notes":{"future_content_marker":"private"},"future_preference":37}"#).unwrap();
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    crate::test_env::native_worker(store.fixture_root().unwrap(), true);
    let (mut app, initial) = Settings::init(Core::default(), Page::Overview);
    crate::settings::tests::settle_settings(&mut app, initial);
    assert!(app.native_worker_needed());
    app
}
fn send(app: &mut Settings, edit: Message) {
    send_settings(app, AppMessage::Canvas(edit));
}
fn place(app: &mut Settings, edit: placement::Message) {
    send_settings(app, AppMessage::Placement(edit));
}
fn raw() -> Value {
    serde_json::from_slice(&std::fs::read(Config::path().unwrap()).unwrap()).unwrap()
}
fn apply(app: &mut Settings) {
    let id = app.canvas.as_ref().unwrap().id;
    send(app, Message::Apply(id));
}
fn stage(app: &mut Settings) {
    send(app, Message::Start);
    place(app, placement::Message::Select("clock".into()));
    place(app, placement::Message::Nudge([1, 0], true));
    place(app, placement::Message::Resize([0, 1], true));
    send(app, Message::Style("/clock/face", json!("analog")));
}

#[test]
fn fb11_combined_apply_has_one_undo_and_preserves_content() {
    if isolated("settings::canvas::tests::fb11_combined_apply_has_one_undo_and_preserves_content") {
        return;
    }
    let mut app = fixture();
    let before = raw();
    stage(&mut app);
    assert_eq!(raw(), before, "completed gestures and styles remain local");
    assert_eq!(app.config.clock.face, Some(ClockFace::Digital));
    assert_eq!(app.canvas_config().clock.face, Some(ClockFace::Analog));
    apply(&mut app);
    assert!(!app.error, "{}", app.status);
    assert!(app.canvas.is_none());
    assert_eq!(Config::load().clock.face, Some(ClockFace::Analog));
    assert_ne!(raw().get("widget_sizes"), before.get("widget_sizes"));
    assert_eq!(raw()["notes"], before["notes"]);
    assert_eq!(raw()["future_preference"], 37);
    send_settings(&mut app, AppMessage::UndoDesktop);
    assert!(!app.error, "{}", app.status);
    assert_eq!(raw(), before, "one Undo owns the entire canvas");
}

#[test]
fn fb11_local_undo_cancel_and_navigation_never_apply() {
    if isolated("settings::canvas::tests::fb11_local_undo_cancel_and_navigation_never_apply") {
        return;
    }
    let mut app = fixture();
    let before = raw();
    stage(&mut app);
    let geometry = app.placement.state();
    send_settings(&mut app, AppMessage::UndoDesktop);
    assert_eq!(app.canvas_config().clock.face, Some(ClockFace::Digital));
    assert_eq!(app.placement.state(), geometry);
    send(&mut app, Message::Undo);
    assert_ne!(app.placement.state(), geometry);
    send_settings(&mut app, AppMessage::Page(Page::Notes));
    send_settings(&mut app, AppMessage::FlushEdits);
    send_settings(&mut app, AppMessage::Page(Page::Overview));
    assert!(app.canvas_dirty());
    assert_eq!(raw(), before);
    send(&mut app, Message::Cancel);
    assert!(app.canvas.is_none());
    assert_eq!(raw(), before);
}

#[test]
fn fb11_outside_style_conflict_keeps_geometry_and_draft() {
    if isolated("settings::canvas::tests::fb11_outside_style_conflict_keeps_geometry_and_draft") {
        return;
    }
    let mut app = fixture();
    stage(&mut app);
    let mut outside = raw();
    outside["clock"]["face"] = Value::Null;
    std::fs::write(
        Config::path().unwrap(),
        serde_json::to_vec(&outside).unwrap(),
    )
    .unwrap();
    apply(&mut app);
    assert!(app.error);
    assert!(app.canvas_dirty());
    assert_eq!(raw(), outside);
    assert!(app.status.contains("changed elsewhere"), "{}", app.status);
}

#[test]
fn fb11_outside_content_is_merged_and_old_apply_cannot_target_new_draft() {
    if isolated(
        "settings::canvas::tests::fb11_outside_content_is_merged_and_old_apply_cannot_target_new_draft",
    ) {
        return;
    }
    let mut app = fixture();
    stage(&mut app);
    let old_id = app.canvas.as_ref().unwrap().id;
    let mut outside = raw();
    outside["notes"]["future_content_marker"] = json!("newer content");
    std::fs::write(
        Config::path().unwrap(),
        serde_json::to_vec(&outside).unwrap(),
    )
    .unwrap();
    apply(&mut app);
    assert!(!app.error, "{}", app.status);
    assert_eq!(raw()["notes"], outside["notes"]);
    send(&mut app, Message::Start);
    send(&mut app, Message::Style("/clock/surface", json!("none")));
    let before = raw();
    send(&mut app, Message::Apply(old_id));
    assert!(app.canvas_dirty());
    assert_eq!(raw(), before);
}

#[test]
fn fb11_recovery_is_one_record_and_reset_keeps_inheritance() {
    if isolated("settings::canvas::tests::fb11_recovery_is_one_record_and_reset_keeps_inheritance")
    {
        return;
    }
    let mut app = fixture();
    let before = raw();
    stage(&mut app);
    send(&mut app, Message::Style("/clock/surface", json!("none")));
    assert_eq!(app.canvas_config().clock.surface, Some(ClockSurface::None));
    send(&mut app, Message::Reset("/clock/surface"));
    assert_eq!(app.canvas_config().clock.surface, None);
    place(&mut app, placement::Message::Reset);
    app.checkpoint_session_drafts();
    drop(app);
    let (mut recovered, _) = Settings::init(Core::default(), Page::Overview);
    assert!(recovered.canvas_dirty(), "{}", recovered.status);
    assert_eq!(raw(), before);
    assert_eq!(
        recovered.canvas_config().clock.face,
        Some(ClockFace::Analog)
    );
    assert_eq!(recovered.canvas_config().clock.surface, None);
    apply(&mut recovered);
    assert!(!recovered.error, "{}", recovered.status);
    let (reopened, _) = Settings::init(Core::default(), Page::Overview);
    assert!(reopened.canvas.is_none());
}

#[test]
fn fb11_display_epoch_blocks_apply_without_losing_previous_work() {
    if isolated(
        "settings::canvas::tests::fb11_display_epoch_blocks_apply_without_losing_previous_work",
    ) {
        return;
    }
    let mut app = fixture();
    stage(&mut app);
    let before = raw();
    let geometry = app.placement.state();
    app.canvas.as_mut().unwrap().frame.screen[0] += 100.;
    apply(&mut app);
    assert!(app.error);
    assert_eq!(raw(), before);
    assert_eq!(app.placement.state(), geometry);
    assert!(app.canvas_dirty());
}

#[test]
fn fb11_recovery_rejects_unrelated_fields_without_replacing_draft() {
    if isolated(
        "settings::canvas::tests::fb11_recovery_rejects_unrelated_fields_without_replacing_draft",
    ) {
        return;
    }
    let mut app = fixture();
    stage(&mut app);
    let before = app.placement.state();
    let mut saved = app.canvas_saved().unwrap();
    saved.styles = r#"{"/notes/text":"overwrite"}"#.into();
    assert!(app.restore_canvas(saved).is_err());
    assert_eq!(app.placement.state(), before);
    assert!(app.canvas_dirty());
}

#[test]
fn fb11_connection_notifications_with_same_geometry_keep_apply_available() {
    if isolated(
        "settings::canvas::tests::fb11_connection_notifications_with_same_geometry_keep_apply_available",
    ) {
        return;
    }
    let mut app = fixture();
    stage(&mut app);
    app.displays.generation += 3;
    apply(&mut app);
    assert!(!app.error, "{}", app.status);
    assert!(app.canvas.is_none());
}

#[test]
fn fb11_tick_keeps_styled_geometry_and_closing_keeps_draft() {
    if isolated("settings::canvas::tests::fb11_tick_keeps_styled_geometry_and_closing_keeps_draft")
    {
        return;
    }
    let mut app = fixture();
    let before = raw();
    stage(&mut app);
    let geometry = app.placement.state();
    send_settings(&mut app, AppMessage::Tick);
    assert_eq!(app.canvas_config().clock.face, Some(ClockFace::Analog));
    assert_eq!(app.placement.state(), geometry);
    let _ = app.update(AppMessage::Window(super::super::WindowControl::Close));
    assert_eq!(raw(), before);
    let (reopened, _) = Settings::init(Core::default(), Page::Overview);
    assert!(reopened.canvas_dirty());
}

#[test]
fn fb11_shared_fonts_and_readability_keep_saved_surface_intent() {
    if isolated(
        "settings::canvas::tests::fb11_shared_fonts_and_readability_keep_saved_surface_intent",
    ) {
        return;
    }
    let mut app = fixture();
    Config::save_changes(json!({"appearance":{"contrast_assist":true}})).unwrap();
    let before = raw();
    send(&mut app, Message::Start);
    send(&mut app, Message::Style("/clock/surface", json!("none")));
    send_settings(
        &mut app,
        AppMessage::WidgetFont(
            super::super::FontTarget::Clock,
            Some("No Such Installed Font 9845".into()),
        ),
    );
    let projected = app.canvas_config();
    let style = {
        let _scope = crate::widget_style::scope(projected);
        crate::widget_style::presentation(projected, projected.wallpaper_palette(), true)
    };
    assert_eq!(projected.clock.surface, Some(ClockSurface::None));
    assert_eq!(
        style.surface.source,
        crate::widget_style::resolver::Source::Accessibility
    );
    assert!(style.missing_font.is_some());
    assert_eq!(raw(), before);
    apply(&mut app);
    assert!(!app.error, "{}", app.status);
    assert_eq!(Config::load().clock.surface, Some(ClockSurface::None));
    send_settings(&mut app, AppMessage::UndoDesktop);
    assert_eq!(raw(), before);
}

#[test]
fn fb11_canvas_input_cannot_queue_into_immediate_edits_after_apply() {
    if isolated(
        "settings::canvas::tests::fb11_canvas_input_cannot_queue_into_immediate_edits_after_apply",
    ) {
        return;
    }
    let mut app = fixture();
    stage(&mut app);
    let geometry = app.placement.state();
    let before = raw();
    let id = app.canvas.as_ref().unwrap().id;
    app.native_busy = true;
    for _ in 0..1000 {
        let _ = app.update(AppMessage::Placement(placement::Message::Pointer(
            cosmic::iced::Point::new(100., 100.),
            1.,
        )));
    }
    for event in [
        AppMessage::Placement(placement::Message::Nudge([1, 0], false)),
        AppMessage::Canvas(Message::Style("/clock/face", json!("digital"))),
        AppMessage::Canvas(Message::Cancel),
        AppMessage::Canvas(Message::Apply(id)),
        AppMessage::WidgetFont(super::super::FontTarget::Text, Some("Noto Sans".into())),
        AppMessage::UndoDesktop,
    ] {
        let _ = app.update(event);
    }
    assert!(app.native_deferred.is_empty());
    assert_eq!(app.placement.state(), geometry);
    assert_eq!(app.canvas_config().clock.face, Some(ClockFace::Analog));
    assert_eq!(raw(), before);
    app.native_busy = false;
    apply(&mut app);
    assert!(!app.error, "{}", app.status);
    send_settings(&mut app, AppMessage::UndoDesktop);
    assert_eq!(raw(), before);
}

#[test]
fn fb15_canvas_recovery_keeps_original_moment_after_schedule_switch() {
    if isolated(
        "settings::canvas::tests::fb15_canvas_recovery_keeps_original_moment_after_schedule_switch",
    ) {
        return;
    }
    let mut app = fixture();
    let mut initial = raw();
    initial["moments"] = json!({"active":"day"});
    std::fs::write(
        Config::path().unwrap(),
        serde_json::to_vec(&initial).unwrap(),
    )
    .unwrap();
    send(&mut app, Message::Start);
    send(&mut app, Message::Style("/clock/face", json!("analog")));
    assert_eq!(
        app.canvas_config().moment_clock().face,
        Some(ClockFace::Analog)
    );
    assert_eq!(app.canvas_config().clock.face, Some(ClockFace::Digital));
    let saved = app.canvas_saved().unwrap();
    let mut outside = raw();
    outside["moments"]["active"] = json!("night");
    outside["moments"]["night"] = json!({"clock":{"weight":"bold"}});
    std::fs::write(
        Config::path().unwrap(),
        serde_json::to_vec(&outside).unwrap(),
    )
    .unwrap();
    send(&mut app, Message::Cancel);
    app.config = Config::load();
    app.restore_canvas(saved).unwrap();
    assert_eq!(
        app.canvas_config().moments.active,
        Some(crate::moments::Phase::Day)
    );
    assert_eq!(
        app.canvas_config().moment_clock().face,
        Some(ClockFace::Analog)
    );
    apply(&mut app);
    assert!(!app.error, "{}", app.status);
    assert_eq!(raw()["moments"]["active"], "night");
    assert_eq!(raw()["moments"]["day"]["clock"]["face"], "analog");
    assert_eq!(raw()["moments"]["night"], outside["moments"]["night"]);
    assert_eq!(raw()["clock"], initial["clock"]);
    send_settings(&mut app, AppMessage::UndoDesktop);
    assert!(!app.error, "{}", app.status);
    assert_eq!(raw(), outside);
}

#[test]
fn fb15_canvas_recovery_rejects_other_moment_or_unscoped_clock_pointer() {
    if isolated(
        "settings::canvas::tests::fb15_canvas_recovery_rejects_other_moment_or_unscoped_clock_pointer",
    ) {
        return;
    }
    let mut app = fixture();
    let mut initial = raw();
    initial["moments"] = json!({"active":"day"});
    std::fs::write(
        Config::path().unwrap(),
        serde_json::to_vec(&initial).unwrap(),
    )
    .unwrap();
    send(&mut app, Message::Start);
    send(&mut app, Message::Style("/clock/face", json!("analog")));
    for pointer in [
        "/clock/face",
        "/moments/night/clock/face",
        "/moments/active",
    ] {
        let mut saved = app.canvas_saved().unwrap();
        saved.styles = serde_json::to_string(&json!({pointer:"analog"})).unwrap();
        assert!(app.restore_canvas(saved).is_err());
        assert_eq!(
            app.canvas_config().moment_clock().face,
            Some(ClockFace::Analog)
        );
    }
    assert_eq!(raw(), initial);
}

#[test]
fn widget_stack_canvas_drag_switch_move_reopen_and_separate() {
    if isolated("settings::canvas::tests::widget_stack_canvas_drag_switch_move_reopen_and_separate")
    {
        return;
    }
    use crate::drawer::Widget;
    use crate::native_test::Native;
    use cosmic::iced::{Point, Size};
    use placement::Message as Edit;
    use placement::stacks::Action;
    let mut app = fixture();
    Config::save_changes(json!({
        "enabled_widgets":["weather","calendar"],"music":{"enabled":true},
        "glance":{"initialized":true,"enabled":false},
        "placement":{"snap":false}, "settings_animations":false,
        "widget_positions":{"calendar":[0.96,0.18],"weather":[0.05,0.16],"music":[0.44,0.88]},
        "widget_sizes":{"calendar":[330,300],"weather":[320,225],"music":[305,204]}
    }))
    .unwrap();
    let before = raw();
    let size = Size::new(1180., 720.);
    send_settings(&mut app, AppMessage::Resized(size));
    send(&mut app, Message::Start);
    let mut ui = Native::new(size);
    let theme = crate::settings::window_style::current(&app.config);
    let point = |app: &Settings, key| {
        let at = app.placement.widget_position(key).unwrap();
        let size = app.placement.display_size(key).unwrap();
        Point::new(at[0] + size[0] * 0.5, at[1] + size[1] * 0.5)
    };
    let start = point(&app, "weather");
    let end = point(&app, "calendar");
    place(&mut app, Edit::Pointer(start, 1.));
    place(&mut app, Edit::Press("weather".into()));
    place(&mut app, Edit::Pointer(end, 1.));
    ui.capture(app.settings_view(), &theme, "canvas-drop");
    assert!(
        ui.try_bounds(app.settings_view(), "canvas-stack-drop")
            .is_some()
    );
    place(&mut app, Edit::Release);
    assert_eq!(app.placement.stack_front(Widget::Calendar), Widget::Weather);
    assert_eq!(raw(), before);
    assert!(
        ui.try_bounds(app.settings_view(), "placement-card-calendar")
            .is_none()
    );
    assert!(
        ui.try_bounds(app.settings_view(), "placement-card-weather")
            .is_some()
    );
    ui.capture(app.settings_view(), &theme, "canvas-stacked");
    place(&mut app, Edit::Select("music".into()));
    place(&mut app, Edit::Stack(Action::Join(Widget::Weather)));
    place(&mut app, Edit::Stack(Action::FollowMusic(true)));
    assert_eq!(app.placement.stack_front(Widget::Music), Widget::Music);
    place(&mut app, Edit::Stack(Action::Show(Widget::Weather)));
    assert_eq!(app.placement.stack_front(Widget::Calendar), Widget::Weather);
    place(&mut app, Edit::Stack(Action::Show(Widget::Clock)));
    assert_eq!(app.placement.stack_front(Widget::Calendar), Widget::Weather);
    place(&mut app, Edit::Stack(Action::Show(Widget::Music)));
    place(&mut app, Edit::Stack(Action::Step(1)));
    assert_eq!(app.placement.stack_front(Widget::Weather), Widget::Calendar);
    place(&mut app, Edit::Nudge([-1, 0], true));
    place(&mut app, Edit::Resize([0, 1], false));
    let stepped = app.placement.state();
    place(&mut app, Edit::Stack(Action::Separate));
    assert_eq!(app.placement.stack_front(Widget::Weather), Widget::Weather);
    send(&mut app, Message::Undo);
    assert_eq!(app.placement.state(), stepped);
    ui.capture(app.settings_view(), &theme, "canvas-three");
    for size in [Size::new(820., 600.), Size::new(1440., 900.)] {
        send_settings(&mut app, AppMessage::Resized(size));
        let mut native = Native::new(size);
        native.capture(
            app.settings_view(),
            &theme,
            &format!("canvas-stack-{}", size.width),
        );
        assert!(native.duplicate_ids(app.settings_view()).is_empty());
    }
    app.checkpoint_session_drafts();
    let (mut app, initial) = Settings::init(Core::default(), Page::Overview);
    crate::settings::tests::settle_settings(&mut app, initial);
    assert!(app.canvas_dirty());
    assert_eq!(app.placement.state(), stepped);
    assert_eq!(raw(), before);
    apply(&mut app);
    assert!(!app.error, "{}", app.status);
    let saved = raw();
    assert_eq!(
        saved["widget_stacks"][0]["members"],
        json!(["calendar", "weather", "music"])
    );
    assert_eq!(saved["widget_stacks"][0]["selected"], "calendar");
    assert_eq!(saved["widget_stacks"][0]["follow_music"], true);
    assert_eq!(saved["widget_stacks"][0]["size"], json!([330.0, 308.0]));
    for key in [
        "widget_positions",
        "widget_sizes",
        "notes",
        "future_preference",
    ] {
        assert_eq!(saved[key], before[key]);
    }
    send(&mut app, Message::Start);
    place(&mut app, Edit::Select("weather".into()));
    place(&mut app, Edit::Stack(Action::Separate));
    apply(&mut app);
    assert!(!app.error, "{}", app.status);
    assert_eq!(raw(), before);
}

#[test]
fn widget_stack_canvas_rejects_concurrent_change_without_losing_the_draft() {
    if isolated(
        "settings::canvas::tests::widget_stack_canvas_rejects_concurrent_change_without_losing_the_draft",
    ) {
        return;
    }
    use crate::drawer::Widget;
    use placement::Message as Edit;
    use placement::stacks::Action;
    let mut app = fixture();
    Config::save_changes(json!({"glance":{"enabled":false,"initialized":true}})).unwrap();
    send(&mut app, Message::Start);
    place(&mut app, Edit::Select("weather".into()));
    place(&mut app, Edit::Stack(Action::Join(Widget::Clock)));
    assert!(app.canvas_dirty());
    Config::save_changes(json!({"widget_stacks":[{"members":["clock","weather"],"selected":"clock","position":[0.3,0.3],"size":[360,310]}]})).unwrap();
    let outside = raw();
    apply(&mut app);
    assert!(app.error && app.canvas_dirty());
    assert_eq!(raw(), outside);
    send(&mut app, Message::Cancel);
    assert_eq!(raw(), outside);
}

#[test]
fn stack_from_widget_opens_a_local_draft_and_respects_cancel() {
    if isolated(
        "settings::canvas::tests::stack_from_widget_opens_a_local_draft_and_respects_cancel",
    ) {
        return;
    }
    use crate::drawer::Widget;
    let mut app = fixture();
    send_settings(&mut app, AppMessage::Page(Page::Weather));
    let before = raw();
    assert!(
        app.placement
            .stack_targets(Widget::Weather)
            .contains(&Widget::Clock)
    );
    send_settings(
        &mut app,
        AppMessage::StackWith(Widget::Weather, Widget::Clock),
    );
    assert!(app.canvas_visible());
    assert!(app.placement.dirty());
    assert_eq!(app.placement.stack_front(Widget::Clock), Widget::Weather);
    assert_eq!(before, raw());
    send(&mut app, Message::Cancel);
    assert_eq!(before, raw());
    assert!(app.config.widget_stacks.is_empty());
}
