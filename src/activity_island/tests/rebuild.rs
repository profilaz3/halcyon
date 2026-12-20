//! Rebuild the same popup with real input while its providers change.
use super::*;
use crate::native_test::Native;
use cosmic::iced::Size;

#[test]
fn activity_picker_keeps_the_right_actions_when_notifications_change() {
    let mut app = app();
    app.supported = true;
    app.snapshot.reduced_motion = true;
    for id in 1..=3 {
        notify(&mut app, note(id, "Mail", "", "Message", "Hello"));
    }
    let _ = app.update(Message::Choose);
    let mut ui = Native::new(Size::new(app.popup_width(), app.popup_height()));
    let first = ui.bounds(app.capsule(true), "activity-choice-notification-3");
    let _ = app.update(Message::Notes(notifications::Event::Expired(2)));
    assert!(app.chooser);
    let second = ui.bounds(app.capsule(true), "activity-choice-notification-1");
    assert!(second.y > first.y);
    notify(&mut app, note(1, "Mail", "", "Updated", "Hello"));
    let updated = ui.bounds(app.capsule(true), "activity-choice-notification-1");
    assert_eq!(updated.y, first.y);
    assert!(matches!(
        click(&mut ui, &app, "activity-choice-notification-1").as_slice(),
        [Message::Select(Kind::Notification(1))]
    ));
}

#[test]
fn expanded_music_keeps_its_calendar_action_when_a_transfer_starts() {
    let mut app = app();
    app.supported = true;
    app.snapshot.reduced_motion = true;
    app.display = Some((1440, 900));
    app.snapshot.music = Some(music());
    app.snapshot.timer = Some(timer::Timer::start(44_000, app.now_ms));
    meeting(&mut app, 120_000, None, None);
    app.kind = Kind::Music;
    let _ = app.update(Message::Hold);
    let mut ui = Native::new(Size::new(app.popup_width(), app.popup_height()));
    let first = ui.bounds(app.capsule(true), "activity-also-calendar");
    let second = ui.bounds(app.capsule(true), "activity-also-timer");
    // The transfer displaces Calendar while the pointer is still down.
    use cosmic::iced::{Event, mouse};
    let _ = ui.event(
        app.capsule(true),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        first.center(),
    );
    copying(&mut app);
    app.kind = Kind::Music;
    let (released, _) = ui.event(
        app.capsule(true),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        first.center(),
    );
    assert!(
        !released
            .iter()
            .any(|message| matches!(message, Message::Select(_)))
    );
    assert_eq!(
        ui.bounds(app.capsule(true), "activity-also-transfer"),
        first
    );
    assert_eq!(
        ui.bounds(app.capsule(true), "activity-also-calendar"),
        second
    );
    assert!(matches!(
        click(&mut ui, &app, "activity-also-calendar").as_slice(),
        [Message::Select(Kind::Calendar)]
    ));
}

#[test]
fn an_unresolved_app_icon_keeps_the_symbolic_notification_color() {
    use cosmic::applet::cosmic_panel_config::CosmicPanelBackground;

    let mut app = app();
    app.kind = Kind::Notification(1);
    app.supported = true;
    app.notes = vec![note(1, "Tasks", "", "Call", "At noon")];
    let mut ui = Native::new(Size::new(WIDTH, HEIGHT));
    for (background, theme) in [
        (CosmicPanelBackground::Dark, cosmic::Theme::dark()),
        (CosmicPanelBackground::Light, cosmic::Theme::light()),
    ] {
        app.core.applet.background = background;
        for popup in [false, true] {
            app.popup = popup.then(window::Id::unique);
            app.motion
                .retarget(if popup { 1. } else { 0. }, false, Instant::now());
            app.notes[0].icon.clear();
            let expected = ui.render(app.capsule(popup), &theme);
            app.notes[0].icon = "org.example.HalcyonMissingApp095".into();
            let actual = ui.render(app.capsule(popup), &theme);
            assert!(
                actual == expected,
                "missing app icon changed the symbol, popup={popup}"
            );
        }
    }
}
