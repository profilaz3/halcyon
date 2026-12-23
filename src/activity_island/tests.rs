// Native and state regressions for Activity island.
use super::*;
use super::reactive::NOTE_GAP;
pub(super) fn app() -> Applet {
    let (mut app, _) = Applet::init(Core::default(), ());
    let (tx, _) = tokio::sync::mpsc::channel(4);
    app.commands = Some(tx);
    app.active = true;
    app.kind = Kind::Music;
    app.format_24h = false;
    app.snapshot.focus = bridge::Focus {
        key: "focus-1".into(),
        label: "Focus".into(),
        remaining_ms: 25 * 60_000,
        ready: true,
        ..Default::default()
    };
    app
}
pub(super) fn click(ui: &mut crate::native_test::Native, app: &Applet, id: &str) -> Vec<Message> {
    use cosmic::iced::{Event, mouse};
    let at = ui.bounds(app.capsule(true), id).center();
    let _ = ui.event(
        app.capsule(true),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        at,
    );
    ui.event(
        app.capsule(true),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        at,
    )
    .0
}
#[test]
fn hover_grace_reversal_and_keyboard_hold() {
    let mut app = app();
    let id = window::Id::unique();
    app.popup = Some(id);
    app.motion.retarget(1., false, Instant::now());
    let _ = app.update(Message::Enter(false));
    let _ = app.update(Message::Leave(false));
    assert!(
        app.leave_deadline
            .is_some_and(|at| at > Instant::now() + Duration::from_secs(4)),
        "the panel-to-popup handoff is not a departure, only a bounded wait"
    );
    let _ = app.update(Message::Enter(true));
    assert!(app.leave_deadline.is_none(), "the popup has the pointer");
    let _ = app.update(Message::Leave(false));
    assert!(
        app.leave_deadline.is_none(),
        "a late panel leave cannot end an interaction the popup owns"
    );
    let _ = app.update(Message::Leave(true));
    assert!(
        app.leave_deadline
            .is_some_and(|at| at <= Instant::now() + LEAVE_GRACE)
    );
    let _ = app.update(Message::Enter(true));
    assert!(app.leave_deadline.is_none());
    let _ = app.update(Message::Close);
    assert_eq!(app.motion.target(), 0.);
    let _ = app.update(Message::Enter(true));
    assert_eq!(app.motion.target(), 1.);
    assert_eq!(app.popup, Some(id));
    let _ = app.update(Message::Key(keyboard::Key::Named(
        keyboard::key::Named::Tab,
    )));
    assert!(app.held);
    let _ = app.update(Message::Leave(true));
    assert!(app.leave_deadline.is_none());
    let _ = app.update(Message::Key(keyboard::Key::Named(
        keyboard::key::Named::Escape,
    )));
    assert!(!app.held);
    assert_eq!(app.motion.target(), 0.);
}
#[test]
fn focus_handoff_inside_does_not_cancel_controls_but_outside_dismisses() {
    let mut app = app();
    let id = window::Id::unique();
    app.popup = Some(id);
    app.held = true;
    app.motion.retarget(1., false, Instant::now());
    let _ = app.update(Message::Enter(true));
    let _ = app.update(Message::FocusLost(id));
    assert_eq!(app.motion.target(), 1.);
    let _ = app.update(Message::Leave(true));
    let _ = app.update(Message::FocusLost(window::Id::unique()));
    assert_eq!(app.motion.target(), 1.);
    let _ = app.update(Message::FocusLost(id));
    assert_eq!(app.motion.target(), 0.);
    assert!(!app.held);
}
#[test]
fn redraws_are_bounded_and_stop_with_the_animation() {
    use cosmic::iced::{Event, Point, Size};
    let mut app = app();
    app.popup = Some(window::Id::unique());
    let now = Instant::now();
    app.motion.retarget(1., true, now);
    let mut ui = crate::native_test::Native::new(Size::new(WIDTH, HEIGHT));
    let mut frames = 0;
    for ms in 0..1_000 {
        let (messages, _) = ui.event(
            app.capsule(true),
            Event::Window(window::Event::RedrawRequested(
                now + Duration::from_millis(ms),
            )),
            Point::new(160., 16.),
        );
        for m in messages {
            if matches!(m, Message::Frame(_)) {
                frames += 1;
                let _ = app.update(m);
            }
        }
    }
    assert!(!app.motion.active());
    assert!(
        frames > 10 && frames < 60,
        "{frames} frames for a settled transition"
    );
    let (messages, _) = ui.event(
        app.capsule(true),
        Event::Window(window::Event::RedrawRequested(now + Duration::from_secs(2))),
        Point::new(160., 16.),
    );
    assert!(!messages.iter().any(|m| matches!(m, Message::Frame(_))));
}
#[test]
fn reconnect_drops_stale_snapshot_and_reduced_motion_settles() {
    let mut app = app();
    app.popup = Some(window::Id::unique());
    app.motion.retarget(1., true, Instant::now());
    let mut snapshot = app.snapshot.clone();
    snapshot.reduced_motion = true;
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot)));
    assert!(!app.motion.active());
    assert_eq!(app.motion.value, 1.);
    let _ = app.update(Message::Backend(ClientEvent::Offline));
    assert!(app.commands.is_none());
    assert_eq!(app.snapshot, Snapshot::default());
}
#[test]
fn native_controls_are_inert_when_collapsed_and_fit_scaled_surfaces() {
    use cosmic::iced::{Event, Size, mouse};
    let mut app = app();
    app.kind = Kind::Focus;
    let mut ui = crate::native_test::Native::new(Size::new(WIDTH, HEIGHT));
    app.motion.retarget(1., false, Instant::now());
    let click = ui
        .bounds(app.capsule(true), "activity-focus-action")
        .center();
    app.motion.retarget(0., false, Instant::now());
    let _ = ui.event(
        app.capsule(true),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        click,
    );
    let (messages, _) = ui.event(
        app.capsule(true),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        click,
    );
    assert!(!messages.iter().any(|m| matches!(m, Message::Control(_))));
    app.motion.retarget(1., false, Instant::now());
    let _ = ui.event(
        app.capsule(true),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        click,
    );
    let (messages, _) = ui.event(
        app.capsule(true),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        click,
    );
    assert!(
        messages
            .iter()
            .any(|m| matches!(m,Message::Control(Command::Focus{key}) if key=="focus-1"))
    );
    let root = std::env::var_os("HALCYON_ACTIVITY_EVIDENCE").map(std::path::PathBuf::from);
    for scale in [1., 1.5, 2.] {
        for (name, kind) in [
            ("focus", Kind::Focus),
            ("music", Kind::Music),
            ("calendar", Kind::Calendar),
        ] {
            app.kind = kind;
            app.snapshot.music = Some(bridge::Music {
                key: "track-1".into(),
                title: "Golden Hour".into(),
                artist: "Aura · Solstice".into(),
                playing: true,
                play: true,
                pause: true,
                next: true,
                previous: true,
            });
            let now = chrono::Utc::now().timestamp_millis();
            app.snapshot.calendar = Some(bridge::Calendar {
                key: "event-1".into(),
                title: "Design catch-up".into(),
                starts_at_ms: now + 180_000,
                ends_at_ms: now + 1_800_000,
                all_day: false,
                join: None,
                color: None,
            });
            let bytes = ui.render_scaled(app.capsule(true), &cosmic::Theme::dark(), scale);
            assert_eq!(
                bytes.len(),
                (WIDTH as f64 * scale) as usize * (HEIGHT as f64 * scale) as usize * 4
            );
            if let Some(root) = &root {
                std::fs::create_dir_all(root).unwrap();
                image::save_buffer(
                    root.join(format!("{name}-{scale}.png")),
                    &bytes,
                    (WIDTH as f64 * scale) as u32,
                    (HEIGHT as f64 * scale) as u32,
                    image::ColorType::Rgba8,
                )
                .unwrap();
            }
        }
    }
}

#[test]
fn opening_from_idle_keeps_the_anchor_and_fits_the_title_next_to_its_controls() {
    let mut app = app();
    app.supported = true;
    app.panel_frame.attached = true;
    app.snapshot.reduced_motion = true;
    app.kind = Kind::Idle;
    let slot = app.slot_width();
    let _ = app.update(Message::Choose);
    let id = app.popup.unwrap();
    let mut ui = crate::native_test::Native::new(cosmic::iced::Size::new(app.popup_width(), app.popup_height()));
    let heading = ui.text_bounds(app.capsule(true), "Activities");
    let back = ui.bounds(app.capsule(true), "activity-home");
    assert!(heading.width > 40. && heading.y >= app.frame().bar());
    assert!(heading.x + heading.width < back.x);
    app.snapshot.music = Some(music());
    let _ = app.update(Message::Select(Kind::Music));
    assert_eq!(app.popup, Some(id));
    assert_eq!(app.slot_width(), slot);
    let _ = app.update(Message::PopupGone(id));
    assert_eq!(app.slot_width(), COMPACT_WIDTH);
}

#[test]
fn activity_home_is_reachable_by_pointer_and_keyboard_and_restores_card_sizes() {
    use cosmic::iced::{Size, advanced::widget::operation::focusable::focus_next};
    let mut app = app();
    app.snapshot.music = Some(music());
    app.snapshot.reduced_motion = true;
    app.supported = true;
    app.core.applet.background = cosmic::applet::cosmic_panel_config::CosmicPanelBackground::Dark;
    app.panel_frame = host::Frame {
        height: 32., padding: 4., radius: 8., attached: true, opacity: 0.85,
    };
    let _ = app.update(Message::Hold);
    let settle = |app: &mut Applet| {
        if let Some(old) = app.promote_popup {
            let _ = app.update(Message::PopupGone(old));
        }
        crate::native_test::Native::new(Size::new(app.frame().popup_width(), app.popup_height()))
    };
    let press = |app: &mut Applet, ui: &mut crate::native_test::Native, id: &str| {
        let messages = click(ui, app, id);
        assert!(!messages.is_empty(), "could not click {id}");
        for message in messages { let _ = app.update(message); }
    };
    let escape = || Message::Key(keyboard::Key::Named(keyboard::key::Named::Escape));
    let mut ui = settle(&mut app);
    let home = ui.bounds(app.capsule(true), "activity-home");
    let mut reached = false;
    for _ in 0..24 {
        ui.operate(app.capsule(true), Box::new(focus_next::<()>()));
        if ui.focused(app.capsule(true)) == Some(home) {
            reached = true;
            break;
        }
    }
    assert!(reached, "Activities must be reachable with Tab");
    press(&mut app, &mut ui, "activity-home");
    let mut ui = settle(&mut app);
    assert!(app.chooser);
    ui.capture(app.capsule(true), &cosmic::Theme::dark(), "activities-open-from-music");
    for id in ["activity-choice-timer", "activity-choice-dnd"] {
        let b = ui.bounds(app.capsule(true), id);
        assert!(b.y >= 0. && b.y + b.height <= app.popup_height());
    }
    press(&mut app, &mut ui, "activity-choice-timer");
    let _ = settle(&mut app);
    assert_eq!(app.ui.view, live::View::Picker);
    let _ = app.update(escape());
    let _ = settle(&mut app);
    assert!(app.chooser);
    let _ = app.update(escape());
    let mut ui = settle(&mut app);
    assert!(!app.chooser && app.kind == Kind::Music);
    assert_eq!(app.popup_extra, 0.);

    let mut snapshot = app.snapshot.clone();
    snapshot.preferences.messages = true;
    snapshot.messages = Some(messages::project(&crate::messages::sample(), true));
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    press(&mut app, &mut ui, "activity-home");
    let mut ui = settle(&mut app);
    press(&mut app, &mut ui, "activity-choice-messages");
    let mut ui = settle(&mut app);
    let four = app.popup_height();
    let open = ui.bounds(app.capsule(true), "activity-messages-open");
    assert!(open.height > 0. && open.y + open.height <= four);
    assert!(ui.bounds(app.capsule(true), "activity-message-3").height > 0.);
    snapshot.messages = Some(messages::project(&crate::messages::State::NoPhone, true));
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot)));
    let mut ui = settle(&mut app);
    assert!(app.popup_height() < four);
    let open = ui.bounds(app.capsule(true), "activity-messages-open");
    assert!(open.height > 0. && open.y + open.height <= app.popup_height());
    let _ = app.update(escape());
    let _ = settle(&mut app);
    assert!(app.chooser && app.held);
}

#[test]
fn click_only_cancels_pending_hover_and_keeps_direct_and_keyboard_opening() {
    let old: preferences::Preferences = serde_json::from_str("{}").unwrap();
    assert!(old.open_on_hover);
    let mut app = app();
    let _ = app.update(Message::Enter(false));
    assert!(app.hover_deadline.is_some());
    let mut snapshot = app.snapshot.clone();
    snapshot.preferences.open_on_hover = false;
    snapshot.reduced_motion = true;
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot)));
    assert!(app.hover_deadline.is_none() && app.snapshot.preferences.reveals);
    let _ = app.update(Message::Enter(false));
    let _ = app.update(Message::Moved);
    assert!(app.hover_deadline.is_none() && app.popup.is_none());
    let _ = app.update(Message::Hold);
    assert!(app.popup.is_some() && app.held);
    let _ = app.update(Message::Close);
    let _ = app.update(Message::Key(keyboard::Key::Named(keyboard::key::Named::ArrowDown)));
    assert!(app.popup.is_some() && app.held);
}

#[test]
fn closing_devices_resets_the_card_before_reopening() {
    let mut app = app();
    app.snapshot.reduced_motion = true;
    let _ = app.update(Message::Devices(devices::Msg::Open));
    assert!(app.devices.card && app.popup.is_some());
    let _ = app.update(Message::Close);
    assert!(app.popup.is_none() && !app.devices.card);
    let _ = app.update(Message::Hold);
    assert!(app.kind == Kind::Idle && !app.devices.card);
}

#[test]
fn external_dismissal_retires_finished_timer_wakes() {
    let (mut app, mut snapshot) = revealing();
    let now = chrono::Utc::now().timestamp_millis();
    let mut timer = timer::Timer::start(60_000, now - 120_000);
    assert!(timer.expire(now));
    snapshot.timer = Some(timer);
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot)));
    assert!(app.reveal_deadline.is_some());
    let id = app.popup.expect("a finished timer reveals");
    let _ = app.update(Message::PopupGone(id));
    assert!(app.popup.is_none() && app.reveal_deadline.is_none());
    wake(&mut app, NOTE_REVEAL + Duration::from_secs(1));
    assert!(app.popup.is_none() && app.reveal_deadline.is_none());
}

#[test]
fn activities_survives_a_vanishing_notification_and_recent_returns_to_activities() {
    let mut app = app();
    app.snapshot.music = Some(music());
    app.snapshot.reduced_motion = true;
    notify(&mut app, note(5, "Mail", "", "Hello", ""));
    let _ = app.update(Message::Hold);
    let _ = app.update(Message::Choose);
    let _ = app.update(Message::Notes(notifications::Event::Closed(5)));
    assert!(app.chooser && app.popup.is_some() && app.held);
    assert_ne!(app.kind, Kind::Notification(5));
    assert!(app.has_recent());
    let _ = app.update(Message::ShowRecent);
    assert!(app.listing() && app.recent_open);
    let _ = app.update(Message::Key(keyboard::Key::Named(keyboard::key::Named::Escape)));
    assert!(app.chooser && app.popup.is_some() && app.held);
}

#[test]
fn selecting_music_from_notification_rules_drops_the_previous_menu_and_height() {
    let mut app = app();
    app.snapshot.music = Some(music());
    app.snapshot.reduced_motion = true;
    notify(&mut app, note(4, "Mail", "", "Hello", ""));
    let _ = app.update(Message::Hold);
    let _ = app.update(Message::NoteMenu(4));
    assert!(app.menu.is_some());
    let _ = app.update(Message::Choose);
    let _ = app.update(Message::Select(Kind::Music));
    if let Some(old) = app.promote_popup {
        let _ = app.update(Message::PopupGone(old));
    }
    assert!(app.menu.is_none() && !app.list && !app.chooser);
    assert_eq!(app.popup_extra, 0.);
    let _ = app.update(Message::Key(keyboard::Key::Named(keyboard::key::Named::Escape)));
    assert!(app.chooser);
}

#[test]
fn held_notification_list_fits_arrivals_and_returns_to_card_size_when_offline() {
    let mut app = listed();
    app.snapshot.reduced_motion = true;
    let _ = open_list(&mut app);
    let before = app.popup_height();
    notify(&mut app, note(4, "Calendar", "", "Meeting", ""));
    assert!(app.promote_popup.is_none());
    assert!(app.held && app.listing() && app.popup_height() > before);
    let mut ui = crate::native_test::Native::new(cosmic::iced::Size::new(app.popup_width(), app.popup_height()));
    assert!(ui.bounds(app.capsule(true), "activity-note-row-4").height > 0.);
    let _ = app.update(Message::Backend(ClientEvent::Offline));
    assert!(app.promote_popup.is_none());
    assert!(app.held && !app.listing());
    assert_eq!(app.popup_extra, 0.);
}

#[test]
fn the_clock_sleeps_behind_the_chooser_but_focus_still_expires() {
    let mut app = app();
    app.kind = Kind::Focus;
    app.snapshot.focus.running = true;
    app.snapshot.focus.ends_at_ms = Some(app.now_ms + 60_000);
    app.snapshot.reduced_motion = true;
    assert_eq!(app.visible_clock_interval(), Some(Duration::from_secs(1)));
    let _ = app.update(Message::Hold);
    let _ = app.update(Message::Choose);
    app.refresh_deadline(Instant::now());
    assert_eq!(app.visible_clock_interval(), None);
    assert!(app.priority_deadline.is_some());
    let _ = app.update(Message::Choose);
    assert_eq!(app.visible_clock_interval(), Some(Duration::from_secs(1)));
}

#[test]
fn active_chooser_keeps_controls_accessible_without_permanent_tabs() {
    use cosmic::iced::Size;
    let mut app = app();
    app.popup = Some(window::Id::unique());
    app.motion.retarget(1., false, Instant::now());
    app.snapshot.music = Some(music());
    app.snapshot.focus.running = true;
    app.snapshot.focus.ends_at_ms = Some(app.now_ms + 90_000);
    app.snapshot.calendar = Some(bridge::Calendar {
        key: "meeting".into(),
        title: "Design review".into(),
        starts_at_ms: app.now_ms + 180_000,
        ends_at_ms: app.now_ms + 900_000,
        all_day: false,
        join: None,
        color: None,
    });
    let mut ui = crate::native_test::Native::new(Size::new(WIDTH, HEIGHT));
    for (kind, id) in [
        (Kind::Focus, "focus"),
        (Kind::Calendar, "calendar"),
        (Kind::Music, "music"),
    ] {
        // Three or fewer others show as icons; the list stays one message away.
        let _ = app.update(Message::Choose);
        assert!(app.chooser && app.held);
        ui.scroll(app.capsule(true), "activity-choices", 0.);
        let target = format!("activity-choice-{id}");
        let b = ui.bounds(app.capsule(true), &target);
        if b.y + b.height > HEIGHT - 10. {
            ui.scroll(
                app.capsule(true),
                "activity-choices",
                b.y + b.height - (HEIGHT - 10.),
            );
        }
        let b = ui.bounds(app.capsule(true), &target);
        assert!(
            b.y >= 40. && b.y + b.height <= HEIGHT - 10. + 0.1,
            "chooser row must be revealed: {b:?}"
        );
        for m in click(&mut ui, &app, &target) {
            let _ = app.update(m);
        }
        assert_eq!(app.kind, kind);
        assert!(!app.chooser);
        assert!(ui.duplicate_ids(app.capsule(true)).is_empty());
    }
    let messages = click(&mut ui, &app, "activity-pause");
    assert!(
        messages
            .iter()
            .any(|m| matches!(m,Message::Control(Command::Pause{key}) if key=="track-1"))
    );
    let messages = click(&mut ui, &app, "activity-collapse");
    assert!(messages.iter().any(|m| matches!(m, Message::Close)));
}

#[test]
fn calendar_boundaries_expire_without_a_new_provider_snapshot() {
    let mut app = app();
    let base = chrono::Utc::now().timestamp_millis();
    app.now_ms = base;
    app.snapshot.calendar = Some(bridge::Calendar {
        key: "event-1".into(),
        title: "Meeting".into(),
        starts_at_ms: base + 600_000,
        ends_at_ms: base + 900_000,
        all_day: false,
        join: None,
        color: None,
    });
    app.snapshot.focus.running = true;
    app.snapshot.focus.ends_at_ms = Some(base + 1_500_000);
    assert_eq!(app.automatic_kind(), Kind::Focus);
    let now = Instant::now();
    app.refresh_deadline(now);
    assert_eq!(app.priority_deadline, Some(now + Duration::from_secs(300)));
    app.now_ms = base + 300_000;
    assert_eq!(app.automatic_kind(), Kind::Calendar);
    app.refresh_deadline(now);
    assert_eq!(app.priority_deadline, Some(now + Duration::from_secs(300)));
    app.now_ms = base + 600_000;
    app.refresh_deadline(now);
    assert_eq!(app.priority_deadline, Some(now + Duration::from_secs(120)));
    app.now_ms = base + 720_000;
    assert_eq!(app.automatic_kind(), Kind::Focus);
    app.now_ms = base + 900_000;
    assert_eq!(app.automatic_kind(), Kind::Focus);
    app.kind = Kind::Calendar;
    app.motion.retarget(1., false, now);
    let mut ui = crate::native_test::Native::new(cosmic::iced::Size::new(WIDTH, HEIGHT));
    assert!(
        ui.text_bounds(app.capsule(true), "No upcoming meetings")
            .width
            > 0.
    );
}

#[test]
fn a_meeting_link_becomes_the_main_action_and_empty_calendars_have_nothing_to_dismiss() {
    let mut app = app();
    let base = chrono::Utc::now().timestamp_millis();
    app.now_ms = base;
    app.kind = Kind::Calendar;
    app.motion.retarget(1., false, Instant::now());
    let mut ui = crate::native_test::Native::new(cosmic::iced::Size::new(WIDTH, HEIGHT));
    app.snapshot.calendar = Some(bridge::Calendar {
        key: "event-1".into(),
        title: "Standup".into(),
        starts_at_ms: base - 60_000,
        ends_at_ms: base + 900_000,
        all_day: false,
        join: Some("https://meet.example.com/abc".into()),
        color: None,
    });
    assert!(ui.text_bounds(app.capsule(true), "Join").width > 0.);
    let messages = click(&mut ui, &app, "activity-open-calendar");
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, Message::Join(url) if url == "https://meet.example.com/abc"))
    );
    app.snapshot.calendar.as_mut().unwrap().join = None;
    assert!(ui.text_bounds(app.capsule(true), "Calendar settings").width > 0.);
    // No call link, no Join: not on the card, not as a control.
    assert!(!ui.all_text(app.capsule(true)).iter().any(|t| t.contains("Join")));
    let messages = click(&mut ui, &app, "activity-open-calendar");
    assert!(!messages.iter().any(|m| matches!(m, Message::Join(_))));
    assert!(ui.try_bounds(app.capsule(true), "activity-dismiss-calendar").is_some());
    app.snapshot.calendar = None;
    assert!(ui.try_bounds(app.capsule(true), "activity-dismiss-calendar").is_none());
}

#[test]
fn automatic_priority_does_not_replace_an_open_activity() {
    let mut app = app();
    app.popup = Some(window::Id::unique());
    app.kind = Kind::Music;
    let mut snapshot = app.snapshot.clone();
    let now = chrono::Utc::now().timestamp_millis();
    snapshot.calendar = Some(bridge::Calendar {
        key: "event".into(),
        title: "Busy".into(),
        starts_at_ms: now - 1_000,
        ends_at_ms: now + 60_000,
        all_day: false,
        join: None,
        color: None,
    });
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot)));
    assert_eq!(app.kind, Kind::Music);
    app.priority_deadline = Some(Instant::now());
    let _ = app.update(Message::Wake(Duration::ZERO));
    assert_eq!(app.kind, Kind::Music);
    app.snapshot.reduced_motion = true;
    let _ = app.update(Message::Close);
    assert!(app.popup.is_none());
    assert_eq!(app.kind, Kind::Calendar);
}

#[test]
fn compositor_dismissal_clears_pointer_state_and_old_deadlines() {
    let mut app = app();
    let id = window::Id::unique();
    app.popup = Some(id);
    app.held = true;
    app.hovered = true;
    app.hover_deadline = Some(Instant::now());
    app.leave_deadline = Some(Instant::now());
    let _ = app.update(Message::PopupGone(window::Id::unique()));
    assert_eq!(app.popup, Some(id));
    let _ = app.update(Message::PopupGone(id));
    assert!(!app.held && !app.hovered);
    assert!(app.hover_deadline.is_none() && app.leave_deadline.is_none());
    let _ = app.update(Message::Enter(false));
    assert!(
        app.hover_deadline.is_some(),
        "hover works again after native dismissal"
    );
}

/// While the island opens, its controls take the pointer as soon as they
/// are drawn and the outline has reached them. Before, they showed from
/// 45% of the way but ignored presses until 90%.
#[test]
fn d13_controls_answer_as_soon_as_they_show() {
    use cosmic::iced::{Event, Size, mouse};
    let mut app = app();
    app.popup = Some(window::Id::unique());
    app.held = true;
    app.snapshot.music = Some(music());
    app.kind = Kind::Music;
    let mut ui = crate::native_test::Native::new(Size::new(WIDTH, HEIGHT));
    app.motion.value = 1.;
    let pause = ui.bounds(app.capsule(true), "activity-pause").center();
    let press = |ui: &mut crate::native_test::Native, app: &Applet| {
        let _ = ui.event(
            app.capsule(true),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            pause,
        );
        ui.event(
            app.capsule(true),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            pause,
        )
        .0
        .into_iter()
        .any(|m| matches!(m, Message::Control(Command::Pause { .. })))
    };
    // Not drawn yet: nothing to press.
    app.motion.value = 0.3;
    assert!(!press(&mut ui, &app));
    // Drawn, but the outline has not grown down to it: still hidden.
    app.motion.value = 0.5;
    assert!(!press(&mut ui, &app), "pressed below the outline");
    // Drawn and inside the outline, short of 90%: it answers.
    app.motion.value = 0.8;
    assert!(press(&mut ui, &app), "a control on screen at 80% ignored the press");
    app.motion.value = 1.;
    assert!(press(&mut ui, &app));
    // Wherever presses reach a control, it is drawn.
    for step in 0..=20 {
        app.motion.value = step as f32 / 20.;
        if press(&mut ui, &app) {
            assert!(app.motion.value > 0.45, "pressed while hidden at {}", app.motion.value);
        }
    }
}

#[test]
fn unavailable_music_and_elapsed_focus_have_no_stale_actions() {
    use cosmic::iced::{Event, Size, mouse};
    let mut app = app();
    app.motion.retarget(1., false, Instant::now());
    app.snapshot.music = Some(bridge::Music {
        key: "old-track".into(),
        title: "Saved track".into(),
        artist: String::new(),
        playing: true,
        play: true,
        pause: true,
        next: true,
        previous: true,
    });
    app.snapshot.music_problem = true;
    app.kind = Kind::Music;
    let mut ui = crate::native_test::Native::new(Size::new(WIDTH, HEIGHT));
    assert!(
        ui.text_bounds(app.capsule(true), "Player unavailable")
            .width
            > 0.
    );
    for id in ["activity-previous", "activity-pause", "activity-next"] {
        let point = ui.bounds(app.capsule(true), id).center();
        let _ = ui.event(
            app.capsule(true),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            point,
        );
        let (messages, _) = ui.event(
            app.capsule(true),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            point,
        );
        assert!(!messages.iter().any(|m| matches!(m, Message::Control(_))));
    }
    app.kind = Kind::Focus;
    app.snapshot.focus.running = true;
    app.snapshot.focus.ends_at_ms = Some(app.now_ms - 1);
    assert!(ui.text_bounds(app.capsule(true), "Focus complete").width > 0.);
    let point = ui
        .bounds(app.capsule(true), "activity-focus-action")
        .center();
    let _ = ui.event(
        app.capsule(true),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        point,
    );
    let (messages, _) = ui.event(
        app.capsule(true),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        point,
    );
    assert!(!messages.iter().any(|m| matches!(m, Message::Control(_))));
    app.snapshot.focus.running = false;
    app.snapshot.focus.done = true;
    assert!(ui.text_bounds(app.capsule(true), "Start break").width > 0.);
    app.snapshot.focus.label = "Break".into();
    assert!(ui.text_bounds(app.capsule(true), "Start focus").width > 0.);
}

#[test]
fn connection_retries_do_not_reenable_a_pending_service_start() {
    let mut app = app();
    app.commands = None;
    let _ = app.update(Message::Start);
    assert!(app.starting);
    let _ = app.update(Message::Backend(ClientEvent::Offline));
    assert!(
        app.starting,
        "socket retry must not allow another service start"
    );
    let _ = app.update(Message::SettingsOpened(Ok(())));
    assert!(
        app.starting,
        "Settings lifecycle is separate from service startup"
    );
    let _ = app.update(Message::Started(Err("Could not start Halcyon".into())));
    assert!(!app.starting);
    assert!(app.problem.is_some());
    let _ = app.update(Message::Backend(ClientEvent::Offline));
    assert_eq!(
        app.problem.as_deref(),
        Some("Could not start Halcyon"),
        "periodic connection retries must not erase an actionable failure"
    );
}

#[test]
fn queued_commands_clear_old_errors_and_disconnection_is_explicit() {
    let mut app = app();
    let (tx, mut rx) = tokio::sync::mpsc::channel(1);
    app.commands = Some(tx);
    app.problem = Some("Old failure".into());
    let _ = app.update(Message::Control(Command::Focus {
        key: "focus-1".into(),
    }));
    assert!(app.problem.is_none());
    assert!(matches!(rx.try_recv(), Ok(Command::Focus { key }) if key == "focus-1"));
    app.commands = None;
    let _ = app.update(Message::Control(Command::Focus {
        key: "focus-1".into(),
    }));
    assert_eq!(app.problem.as_deref(), Some("Halcyon is reconnecting"));
}

#[test]
fn states_fit_native_surface_with_stable_activity_targets() {
    use cosmic::iced::Size;
    let root = std::env::var_os("HALCYON_ACTIVITY_EVIDENCE").map(std::path::PathBuf::from);
    let mut app = app();
    app.popup = Some(window::Id::unique());
    app.motion.retarget(1., false, Instant::now());
    let mut ui = crate::native_test::Native::new(Size::new(WIDTH, HEIGHT));
    let target_bounds = [
        ui.bounds(app.capsule(true), "activity-title"),
        ui.bounds(app.capsule(true), "activity-collapse"),
    ];
    for b in target_bounds {
        assert!(b.x >= 0. && b.y >= 0. && b.x + b.width <= WIDTH && b.y + b.height <= HEIGHT);
    }
    let base = app.now_ms;
    for state in [
        "music-playing",
        "music-paused",
        "music-empty",
        "music-unavailable",
        "focus-ready",
        "focus-running",
        "focus-paused",
        "focus-complete",
        "break-complete",
        "calendar-empty",
        "calendar-error",
        "calendar-private",
        "calendar-now",
        "calendar-later",
        "offline",
        "starting",
        "start-failed",
    ] {
        app.kind = match state.split('-').next().unwrap() {
            "music" => Kind::Music,
            "calendar" => Kind::Calendar,
            _ => Kind::Focus,
        };
        app.snapshot.music_problem = state == "music-unavailable";
        app.snapshot.calendar_problem = state == "calendar-error";
        app.snapshot.focus.ready = state != "focus-paused";
        app.snapshot.focus.done = matches!(state, "focus-complete" | "break-complete");
        app.snapshot.focus.label = if state == "break-complete" {
            "Break"
        } else {
            "Focus"
        }
        .into();
        app.snapshot.music =
            matches!(state, "music-playing" | "music-paused").then(|| bridge::Music {
                playing: state == "music-playing",
                ..music()
            });
        app.snapshot.focus.running = state == "focus-running";
        app.snapshot.focus.ends_at_ms = (state == "focus-running").then_some(base + 900_000);
        app.snapshot.focus.remaining_ms = 1_500_000;
        if state == "calendar-private" {
            app.snapshot.calendar = Some(bridge::Calendar {
                key: "private".into(),
                title: "Busy".into(),
                starts_at_ms: base + 180_000,
                ends_at_ms: base + 1_800_000,
                all_day: false,
                join: None,
                color: None,
            });
        }
        if matches!(state, "calendar-now" | "calendar-later") {
            let later = state == "calendar-later";
            app.snapshot.calendar = Some(bridge::Calendar {
                key: "meeting".into(),
                title: "Quarterly planning review with the whole design team".into(),
                starts_at_ms: base + if later { 12_600_000 } else { -600_000 },
                ends_at_ms: base + if later { 16_200_000 } else { 1_200_000 },
                all_day: false,
                join: None,
                color: None,
            });
        }
        if state == "calendar-empty" {
            app.snapshot.calendar = None;
        }
        if state == "offline" {
            let _ = app.update(Message::Backend(ClientEvent::Offline));
        }
        app.starting = state == "starting";
        app.problem = (state == "start-failed").then(|| "Could not start Halcyon".into());
        assert!(ui.duplicate_ids(app.capsule(true)).is_empty());
        assert_eq!(
            ui.bounds(app.capsule(true), "activity-title"),
            target_bounds[0]
        );
        assert_eq!(
            ui.bounds(app.capsule(true), "activity-collapse"),
            target_bounds[1]
        );
        for (name, theme) in [
            ("dark", cosmic::Theme::dark()),
            ("light", cosmic::Theme::light()),
        ] {
            app.core.applet.background = if name == "light" {
                cosmic::applet::cosmic_panel_config::CosmicPanelBackground::Light
            } else {
                cosmic::applet::cosmic_panel_config::CosmicPanelBackground::Dark
            };
            let bytes = ui.render_scaled(app.capsule(true), &theme, 2.);
            for bounds in &target_bounds {
                let mut readable = 0;
                for y in (bounds.y * 2.) as usize..((bounds.y + bounds.height) * 2.) as usize {
                    for x in (bounds.x * 2.) as usize..((bounds.x + bounds.width) * 2.) as usize {
                        let i = (y * WIDTH as usize * 2 + x) * 4;
                        if if name == "light" {
                            bytes[i..i + 3].iter().any(|v| *v < 150)
                        } else {
                            bytes[i..i + 3].iter().any(|v| *v > 120)
                        } {
                            readable += 1;
                        }
                    }
                }
                assert!(
                    readable > 12,
                    "{state}/{name}: activity label must contrast with the panel palette"
                );
            }
            if let Some(root) = &root {
                std::fs::create_dir_all(root).unwrap();
                image::save_buffer(
                    root.join(format!("{state}-{name}.png")),
                    &bytes,
                    WIDTH as u32 * 2,
                    HEIGHT as u32 * 2,
                    image::ColorType::Rgba8,
                )
                .unwrap();
            }
        }
    }
}

#[test]
fn pointer_leave_retires_stale_native_cursor_until_reentry() {
    use cosmic::iced::{Event, Size, mouse};
    let mut app = app();
    app.kind = Kind::Focus;
    app.motion.retarget(1., false, Instant::now());
    let mut ui = crate::native_test::Native::new(Size::new(WIDTH, HEIGHT));
    let point = ui
        .bounds(app.capsule(true), "activity-focus-action")
        .center();
    let _ = ui.event(
        app.capsule(true),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        point,
    );
    // This is the exact cursor shape observed from the real COSMIC proxy:
    // CursorLeft arrives while the runtime still supplies the last inside point.
    let _ = ui.event(
        app.capsule(true),
        Event::Mouse(mouse::Event::CursorLeft),
        point,
    );
    let _ = ui.event(
        app.capsule(true),
        Event::Window(window::Event::RedrawRequested(Instant::now())),
        point,
    );
    let (messages, _) = ui.event(
        app.capsule(true),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        point,
    );
    assert!(
        !messages
            .iter()
            .any(|m| matches!(m, Message::Control(_) | Message::Enter(_))),
        "outside release must not use stale inside coordinates"
    );
    let _ = ui.event(
        app.capsule(true),
        Event::Mouse(mouse::Event::CursorMoved { position: point }),
        point,
    );
    let _ = ui.event(
        app.capsule(true),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        point,
    );
    let (messages, _) = ui.event(
        app.capsule(true),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        point,
    );
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, Message::Control(Command::Focus { .. })))
    );
}

fn music() -> bridge::Music {
    bridge::Music {
        key: "track-1".into(),
        title: "Golden Hour".into(),
        artist: "Aura · Solstice".into(),
        playing: true,
        play: true,
        pause: true,
        next: true,
        previous: true,
    }
}

#[test]
fn flick_while_the_popup_maps_cannot_leave_it_stuck_open() {
    let mut app = app();
    let _ = app.update(Message::Enter(false));
    let id = window::Id::unique();
    app.popup = Some(id);
    app.motion.retarget(1., false, Instant::now());
    app.hover_deadline = None;
    // The pointer went while mapping: the popup never receives any pointer event.
    let _ = app.update(Message::Leave(false));
    assert!(!app.hovered);
    let deadline = app.leave_deadline.expect("a bounded wait");
    app.leave_deadline = Some(Instant::now());
    let _ = app.update(Message::Wake(Duration::ZERO));
    assert_eq!(app.motion.target(), 0., "the unentered popup closes");
    assert!(deadline > Instant::now() + Duration::from_secs(4));
    // A pinned view is the user's choice and has no such wait.
    let mut app = self::app();
    app.popup = Some(id);
    app.held = true;
    let _ = app.update(Message::Leave(false));
    assert!(app.leave_deadline.is_none());
}

#[test]
fn escape_stays_dismissed_until_the_pointer_leaves_the_capsule() {
    let mut app = app();
    app.snapshot.reduced_motion = true;
    let id = window::Id::unique();
    app.popup = Some(id);
    app.motion.retarget(1., false, Instant::now());
    let _ = app.update(Message::Enter(true));
    let _ = app.update(Message::Key(keyboard::Key::Named(
        keyboard::key::Named::Escape,
    )));
    assert!(app.popup.is_none());
    let _ = app.update(Message::Enter(false));
    assert!(
        app.hover_deadline.is_none(),
        "a small motion must not reopen what Escape just closed"
    );
    let _ = app.update(Message::Leave(false));
    let _ = app.update(Message::Enter(false));
    assert!(app.hover_deadline.is_some(), "a fresh hover opens again");
    // Pointer elsewhere: there is nothing to suppress.
    let mut app = self::app();
    app.snapshot.reduced_motion = true;
    app.popup = Some(id);
    let _ = app.update(Message::Key(keyboard::Key::Named(
        keyboard::key::Named::Escape,
    )));
    let _ = app.update(Message::Enter(false));
    assert!(app.hover_deadline.is_some());
}

#[test]
fn pressing_the_closing_capsule_reopens_and_keeps_it() {
    let mut app = app();
    app.popup = Some(window::Id::unique());
    app.motion.retarget(1., false, Instant::now());
    let _ = app.update(Message::Close);
    assert_eq!(app.motion.target(), 0.);
    let _ = app.update(Message::Hold);
    assert_eq!(app.motion.target(), 1.);
    assert!(app.held);
    assert_eq!(app.promote_popup, app.popup);
    let _ = app.update(Message::PopupGone(app.promote_popup.unwrap()));
    assert!(app.popup.is_some() && app.held && app.promote_popup.is_none());
}

#[test]
fn opening_settings_dismisses_the_popup_and_keeps_an_earlier_failure() {
    let mut app = app();
    app.popup = Some(window::Id::unique());
    app.motion.retarget(1., false, Instant::now());
    app.held = true;
    let _ = app.update(Message::Settings("calendar"));
    assert_eq!(app.motion.target(), 0.);
    assert!(!app.held);
    app.problem = Some("Could not start Halcyon".into());
    let _ = app.update(Message::SettingsOpened(Ok(())));
    assert_eq!(app.problem.as_deref(), Some("Could not start Halcyon"));
    let _ = app.update(Message::SettingsOpened(Err(
        "Could not open Settings".into()
    )));
    assert_eq!(app.problem.as_deref(), Some("Could not open Settings"));
}

#[test]
fn without_a_connection_no_activity_is_selected_or_selectable() {
    use cosmic::iced::{Event, Size, mouse};
    let mut app = app();
    let _ = app.update(Message::Backend(ClientEvent::Offline));
    app.motion.retarget(1., false, Instant::now());
    let mut ui = crate::native_test::Native::new(Size::new(WIDTH, HEIGHT));
    assert!(app.eligible_kinds().is_empty());
    assert!(
        ui.try_bounds(app.capsule(true), "activity-others")
            .is_none()
    );
    for kind in [Kind::Music, Kind::Focus, Kind::Calendar] {
        let before = app.kind;
        let _ = app.update(Message::Select(kind));
        assert_eq!(app.kind, before, "disconnected selections are rejected");
    }
    assert_eq!(app.content().title, "Halcyon isn't running");
    // The recovery stays reachable, and a failure names itself in the title.
    let start = ui.bounds(app.capsule(true), "activity-start").center();
    let _ = ui.event(
        app.capsule(true),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        start,
    );
    let (messages, _) = ui.event(
        app.capsule(true),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        start,
    );
    assert!(messages.iter().any(|m| matches!(m, Message::Start)));
    let _ = app.update(Message::Started(Err("Could not start Halcyon".into())));
    assert_eq!(app.content().title, "Could not start Halcyon");
}

#[test]
fn content_says_one_thing_once_in_simple_words() {
    let mut app = app();
    let now = chrono::Utc::now().timestamp_millis();
    app.now_ms = now;
    app.kind = Kind::Music;
    app.snapshot.music = Some(music());
    let playing = app.content();
    assert_eq!(
        (playing.cue.as_str(), playing.meta.as_str()),
        ("", "Aura · Solstice")
    );
    app.snapshot.music.as_mut().unwrap().playing = false;
    assert_eq!(app.content().cue, "Paused");
    app.kind = Kind::Focus;
    let ready = app.content();
    assert_eq!(
        (
            ready.title.as_str(),
            ready.cue.as_str(),
            ready.meta.as_str()
        ),
        ("25:00", "Ready", "Focus session")
    );
    app.snapshot.focus.ready = false;
    assert_eq!(app.content().cue, "Paused");
    app.snapshot.focus.running = true;
    app.snapshot.focus.remaining_ms = 1_500_000;
    app.snapshot.focus.ends_at_ms = Some(now + 750_000);
    let running = app.content();
    assert_eq!(running.cue, "Focus");
    assert!(running.meta.starts_with("Ends "));
    assert!((running.progress.unwrap() - 0.5).abs() < 0.01);
    app.snapshot.focus.running = false;
    app.snapshot.focus.ends_at_ms = None;
    app.snapshot.focus.done = true;
    let complete = app.content();
    assert_eq!(complete.title, "Focus complete");
    assert!(
        !complete.meta.contains("Focus") && complete.cue.is_empty(),
        "completion does not repeat its own name"
    );
    app.snapshot.focus.done = false;
    app.kind = Kind::Calendar;
    app.snapshot.calendar = Some(bridge::Calendar {
        key: "event".into(),
        title: "Design catch-up".into(),
        starts_at_ms: now + 7 * 3_600_000,
        ends_at_ms: now + 8 * 3_600_000,
        all_day: false,
        join: None,
        color: None,
    });
    assert_eq!(
        app.content().cue,
        "In 7 h",
        "no count of hundreds of minutes"
    );
    assert_eq!(calendar_cue(now + 59 * 60_000, now), "In 59 min");
    assert_eq!(calendar_cue(now + 60 * 60_000, now), "In 1 h");
    assert_eq!(calendar_cue(now, now), "Now");
    app.snapshot.calendar.as_mut().unwrap().starts_at_ms = now - 600_000;
    app.snapshot.calendar.as_mut().unwrap().ends_at_ms = now + 600_000;
    assert!((app.content().progress.unwrap() - 0.5).abs() < 0.01);
}

#[test]
fn event_times_follow_the_panel_clock_format() {
    use chrono::{Local, TimeZone};
    let at = |h, m| {
        Local
            .with_ymd_and_hms(2026, 11, 3, h, m, 0)
            .unwrap()
            .timestamp_millis()
    };
    assert_eq!(clock_range(at(14, 42), at(15, 9), true), "14:42–15:09");
    assert_eq!(clock_range(at(14, 42), at(15, 9), false), "2:42–3:09 PM");
    assert_eq!(
        clock_range(at(11, 30), at(12, 15), false),
        "11:30 AM–12:15 PM"
    );
    assert_eq!(clock_time(at(9, 5), false), "9:05 AM");
}

#[test]
fn layout_shares_edges_and_controls_never_overlap() {
    use cosmic::iced::{Rectangle, Size};
    let mut app = app();
    app.motion.retarget(1., false, Instant::now());
    app.snapshot.music = Some(music());
    let mut ui = crate::native_test::Native::new(Size::new(WIDTH, HEIGHT));
    let right = |b: Rectangle| b.x + b.width;
    let separate = |a: Rectangle, b: Rectangle| a.intersection(&b).is_none_or(|i| i.area() < 1.);
    for (kind, action) in [
        (Kind::Music, "activity-next"),
        (Kind::Focus, "activity-focus-action"),
        (Kind::Calendar, "activity-open-calendar"),
    ] {
        app.kind = kind;
        let collapse = ui.bounds(app.capsule(true), "activity-collapse");
        let act = ui.bounds(app.capsule(true), action);
        assert!((right(collapse) - (WIDTH - 14.)).abs() < 0.5);
        assert!(act.x >= 14. && right(act) <= WIDTH - 14.);
        assert!(separate(collapse, act));
        assert!(act.y >= collapse.y + collapse.height && act.y + act.height <= HEIGHT - 8.);
        assert!(act.height >= 30.);
    }
    app.kind = Kind::Music;
    app.snapshot.music.as_mut().unwrap().title = "A long track title ".repeat(8);
    app.snapshot.music.as_mut().unwrap().artist = "An artist with a very long name ".repeat(5);
    let title = ui.bounds(app.capsule(true), "activity-title");
    let collapse = ui.bounds(app.capsule(true), "activity-collapse");
    assert!(separate(title, collapse) && right(title) <= collapse.x);
    let details = ui.text_bounds(
        app.capsule(true),
        &"An artist with a very long name ".repeat(5),
    );
    let previous = ui.bounds(app.capsule(true), "activity-previous");
    assert!(details.y + details.height <= previous.y);
    assert!(right(details) <= WIDTH - 14.);
    let pause = ui.bounds(app.capsule(true), "activity-pause");
    let next = ui.bounds(app.capsule(true), "activity-next");
    assert!(separate(previous, pause) && separate(pause, next));
    assert_eq!(pause.width, 44.);
    assert!(ui.duplicate_ids(app.capsule(true)).is_empty());
}

#[test]
fn compact_capsule_and_opening_popup_match_so_nothing_jumps() {
    use cosmic::iced::Size;
    let root = std::env::var_os("HALCYON_ACTIVITY_EVIDENCE").map(std::path::PathBuf::from);
    let mut app = app();
    let now = chrono::Utc::now().timestamp_millis();
    app.now_ms = now;
    let scale = 2.;
    let mut ui = crate::native_test::Native::new(Size::new(WIDTH, HEIGHT));
    let rows = COMPACT_HEIGHT as usize * 2;
    let stride = WIDTH as usize * 2 * 4;
    let states: [(&str, Kind); 6] = [
        ("music-playing", Kind::Music),
        ("music-paused", Kind::Music),
        ("focus-running", Kind::Focus),
        ("focus-ready", Kind::Focus),
        ("calendar-soon", Kind::Calendar),
        ("offline", Kind::Focus),
    ];
    for (name, kind) in states {
        app.kind = kind;
        app.snapshot.music = Some(bridge::Music {
            playing: name != "music-paused",
            ..music()
        });
        app.snapshot.focus.running = name == "focus-running";
        app.snapshot.focus.ends_at_ms = (name == "focus-running").then_some(now + 900_000);
        app.snapshot.calendar = Some(bridge::Calendar {
            key: "event".into(),
            title: "Design catch-up".into(),
            starts_at_ms: now + 180_000,
            ends_at_ms: now + 1_800_000,
            all_day: false,
            join: None,
            color: None,
        });
        if name == "offline" {
            let _ = app.update(Message::Backend(ClientEvent::Offline));
        }
        app.motion.retarget(0., false, Instant::now());
        let compact = ui.render_scaled(app.capsule(false), &cosmic::Theme::dark(), scale);
        let opening = ui.render_scaled(app.capsule(true), &cosmic::Theme::dark(), scale);
        let width = (app.slot_width() * scale as f32) as usize * 4;
        let offset = ((WIDTH - app.slot_width()) / 2. * scale as f32) as usize * 4;
        for row in 0..rows {
            let a = &compact[row * stride..row * stride + width];
            let b = &opening[row * stride + offset..row * stride + offset + width];
            assert!(
                a == b,
                "{name}: first popup frame differs from the centered panel slot at row {row}"
            );
        }
        if let Some(root) = &root {
            std::fs::create_dir_all(root).unwrap();
            // Show the capsule on the panel it sits in, not on transparency.
            let panel = app.palette().surface;
            let bg = [panel.r, panel.g, panel.b].map(|c| c * 255.);
            let mut shown = compact[..rows * stride].to_vec();
            for px in shown.chunks_exact_mut(4) {
                let a = px[3] as f32 / 255.;
                for i in 0..3 {
                    px[i] = (px[i] as f32 * a + bg[i] * (1. - a)).round() as u8;
                }
                px[3] = 255;
            }
            image::save_buffer(
                root.join(format!("compact-{name}.png")),
                &shown,
                WIDTH as u32 * 2,
                rows as u32,
                image::ColorType::Rgba8,
            )
            .unwrap();
        }
    }
    let _ = app.update(Message::Backend(ClientEvent::Connected(
        tokio::sync::mpsc::channel(1).0,
    )));
    app.snapshot.focus.key = "focus-1".into();
    app.kind = Kind::Music;
    if let Some(root) = &root {
        for percent in [15, 35, 55, 70, 85, 100] {
            app.motion.value = percent as f32 / 100.;
            let bytes = ui.render_scaled(app.capsule(true), &cosmic::Theme::dark(), scale);
            image::save_buffer(
                root.join(format!("transition-{percent:03}.png")),
                &bytes,
                WIDTH as u32 * 2,
                HEIGHT as u32 * 2,
                image::ColorType::Rgba8,
            )
            .unwrap();
        }
    }
}

#[test]
fn reduced_or_other_edges_open_complete_and_rows_stay_stable_across_activities() {
    use cosmic::iced::Size;
    let mut app = app();
    app.supported = false;
    app.popup = Some(window::Id::unique());
    let _ = app.update(Message::Open);
    assert_eq!(
        app.motion.value, 1.,
        "no capsule growth outside the top edge"
    );
    assert!(!app.motion.active());
    app.supported = true;
    let mut ui = crate::native_test::Native::new(Size::new(WIDTH, HEIGHT));
    app.snapshot.music = Some(music());
    let mut pin = None;
    for kind in [Kind::Music, Kind::Focus, Kind::Calendar] {
        app.kind = kind;
        let at = ui.bounds(app.capsule(true), "activity-collapse");
        assert_eq!(*pin.get_or_insert(at), at, "the pin never moves");
    }
    // Pinning cannot shift the title, whatever label it shows.
    app.kind = Kind::Music;
    let title = ui.bounds(app.capsule(true), "activity-title");
    app.held = true;
    assert_eq!(ui.bounds(app.capsule(true), "activity-title"), title);
    if let Some(root) = std::env::var_os("HALCYON_ACTIVITY_EVIDENCE").map(std::path::PathBuf::from)
    {
        std::fs::create_dir_all(&root).unwrap();
        for (name, theme) in [
            ("dark", cosmic::Theme::dark()),
            ("light", cosmic::Theme::light()),
        ] {
            app.core.applet.background = if name == "light" {
                cosmic::applet::cosmic_panel_config::CosmicPanelBackground::Light
            } else {
                cosmic::applet::cosmic_panel_config::CosmicPanelBackground::Dark
            };
            for (id, label) in [("activity-collapse", "pin"), ("activity-pause", "pause")] {
                let at = ui.bounds(app.capsule(true), id).center();
                let _ = ui.render_hover(app.capsule(true), &theme, at);
                std::thread::sleep(Duration::from_millis(550));
                let _ = ui.render_hover(app.capsule(true), &theme, at);
                let bytes = ui.render_hover(app.capsule(true), &theme, at);
                image::save_buffer(
                    root.join(format!("tooltip-{label}-{name}.png")),
                    &bytes,
                    WIDTH as u32,
                    HEIGHT as u32,
                    image::ColorType::Rgba8,
                )
                .unwrap();
            }
        }
    }
}

#[test]
fn crossing_the_capsule_waits_for_rest_up_to_a_limit() {
    use cosmic::iced::{Event, Point, Size, mouse};
    let mut app = app();
    let mut ui = crate::native_test::Native::new(Size::new(WIDTH, HEIGHT));
    let moved = |x: f32| {
        let position = Point::new(x, 16.);
        (
            Event::Mouse(mouse::Event::CursorMoved { position }),
            position,
        )
    };
    // Outside the panel-owned island: inert. The whole visible island now
    // receives hover, including the space around a short title.
    let (event, at) = moved(-5.);
    let (messages, _) = ui.event(app.capsule(false), event, at);
    assert!(messages.is_empty(), "outside the island is inert");
    let _ = app.update(Message::Enter(false));
    let first = app.hover_deadline.expect("waiting to open");
    std::thread::sleep(Duration::from_millis(20));
    let (event, at) = moved(160.);
    let (messages, _) = ui.event(app.capsule(false), event.clone(), at);
    let (messages2, _) = ui.event(app.capsule(false), event, at);
    let reported: Vec<_> = messages.into_iter().chain(messages2).collect();
    assert!(reported.iter().any(|m| matches!(m, Message::Moved)));
    for message in reported {
        let _ = app.update(message);
    }
    assert!(
        app.hover_deadline.unwrap() > first,
        "motion postpones opening"
    );
    assert!(
        app.hover_deadline.unwrap() <= app.hover_cap,
        "but never beyond the limit"
    );
    let cap = Instant::now() + Duration::from_millis(10);
    app.hover_cap = cap;
    let _ = app.update(Message::Moved);
    assert_eq!(app.hover_deadline, Some(cap), "steady motion still opens");
    // Nothing is reported once no longer waiting.
    let _ = app.update(Message::Leave(false));
    assert!(app.hover_deadline.is_none());
    let (event, at) = moved(161.);
    let (messages, _) = ui.event(app.capsule(false), event, at);
    assert!(!messages.iter().any(|m| matches!(m, Message::Moved)));
}

#[test]
fn escape_collapse_cannot_be_reversed_by_pointer_reentry() {
    let mut app = app();
    app.supported = true;
    app.popup = Some(window::Id::unique());
    app.motion.retarget(1., false, Instant::now());
    let _ = app.update(Message::Enter(true));
    let _ = app.update(Message::Key(keyboard::Key::Named(
        keyboard::key::Named::Escape,
    )));
    assert!(app.motion.active());
    assert_eq!(app.motion.target(), 0.);
    // Crossing the shrinking outline can produce another Enter before the
    // popup has been destroyed. Escape still wins over that pointer motion.
    let _ = app.update(Message::Leave(true));
    let _ = app.update(Message::Enter(true));
    assert_eq!(
        app.motion.target(),
        0.,
        "Escape must keep closing while animated"
    );
    // A deliberate press is different from pointer motion and still works.
    let _ = app.update(Message::Hold);
    assert_eq!(app.motion.target(), 1.);
    assert!(app.held);
    assert!(app.hover_block.is_none());
}

#[test]
fn standard_panel_closes_activity_and_reenable_preserves_the_applet() {
    let (fresh, _) = Applet::init(Core::default(), ());
    assert!(
        !fresh.active,
        "nothing is exposed before host observation"
    );
    let mut app = app();
    app.popup = Some(window::Id::unique());
    app.held = true;
    app.motion.retarget(1., false, Instant::now());
    let _ = app.update(Message::PanelMode(false));
    assert!(!app.active);
    assert!(app.popup.is_none());
    assert!(app.commands.is_none());
    assert!(!app.held);
    assert!(!app.motion.active());
    assert_eq!(app.motion.value, 0.);
    let _ = app.update(Message::Hold);
    let _ = app.update(Message::Open);
    let _ = app.update(Message::Enter(false));
    assert!(app.popup.is_none());
    assert!(app.hover_deadline.is_none());
    let (tx, _) = tokio::sync::mpsc::channel(4);
    let _ = app.update(Message::Backend(ClientEvent::Connected(tx)));
    assert!(
        app.commands.is_none(),
        "a late client cannot revive a disabled applet"
    );
    let _ = app.update(Message::PanelMode(true));
    assert!(app.active);
    assert!(app.popup.is_none(), "re-enable is quiet until interaction");
}

#[test]
fn panel_palette_stays_readable_and_compact_surface_is_unpainted() {
    use cosmic::applet::cosmic_panel_config::CosmicPanelBackground as Background;
    let mut app = app();
    app.snapshot.music = Some(music());
    let mut ui = crate::native_test::Native::new(cosmic::iced::Size::new(WIDTH, HEIGHT));
    for (name, background) in [
        ("dark", Background::Dark),
        ("light", Background::Light),
        ("colored", Background::Color([0.25, 0.4, 0.55])),
    ] {
        app.core.applet.background = background;
        let palette = app.palette();
        assert!(contrast(palette.ink, palette.surface) >= 4.5);
        for kind in [Kind::Music, Kind::Focus, Kind::Calendar] {
            assert!(contrast(palette.accent(kind), palette.surface) >= 4.5);
        }
        app.motion.retarget(0., false, Instant::now());
        let theme = cosmic::Theme::dark();
        let compact = ui.render(app.capsule(false), &theme);
        let first = ui.render(app.capsule(true), &theme);
        let stride = WIDTH as usize * 4;
        let width = app.slot_width() as usize * 4;
        let offset = ((WIDTH - app.slot_width()) / 2.) as usize * 4;
        for row in 0..HEIGHT as usize {
            assert!(
                compact[row * stride..row * stride + width]
                    == first[row * stride + offset..row * stride + offset + width],
                "first popup frame must not repaint the host: row {row}"
            );
        }
        let pixel = |data: &[u8], x: usize, y: usize| data[(y * WIDTH as usize + x) * 4 + 3];
        assert_eq!(
            pixel(&compact, WIDTH as usize / 2, 29),
            0,
            "resting panel supplies the background"
        );
        app.motion.retarget(1., false, Instant::now());
        let open = ui.render(app.capsule(true), &theme);
        assert_eq!(
            pixel(&open, WIDTH as usize / 2, 74),
            255,
            "expanded text has an opaque reading surface"
        );
        if let Some(root) =
            std::env::var_os("HALCYON_ACTIVITY_EVIDENCE").map(std::path::PathBuf::from)
        {
            std::fs::create_dir_all(&root).unwrap();
            for (state, pixels) in [("compact", compact), ("open", open)] {
                image::save_buffer(
                    root.join(format!("panel-{name}-{state}.png")),
                    &pixels,
                    WIDTH as u32,
                    HEIGHT as u32,
                    image::ColorType::Rgba8,
                )
                .unwrap();
            }
        }
    }
}

#[test]
fn panel_outer_frame_preserves_title_and_controls_at_all_supported_sizes() {
    use cosmic::iced::Size;
    let mut app = app();
    app.snapshot.music = Some(music());
    for (height, padding, attached) in [32., 40., 56., 64., 80.]
        .into_iter()
        .flat_map(|h| [0., 4., 16.].map(|p| (h, p)))
        .flat_map(|(h, p)| [(h, p, false), (h, p, true)])
    {
        {
            app.panel_frame = host::Frame {
                height,
                padding,
                radius: 16.,
                attached,
                opacity: 0.8,
            };
            let frame = app.frame();
            let mut main = crate::native_test::Native::new(Size::new(WIDTH, height));
            let mut popup = crate::native_test::Native::new(Size::new(
                frame.popup_width(),
                frame.popup_height(),
            ));
            app.motion.retarget(0., false, Instant::now());
            let a = main.bounds(app.capsule(false), "activity-title");
            let b = popup.bounds(app.capsule(true), "activity-title");
            assert_eq!(
                a.x,
                b.x - (frame.popup_width() - app.slot_width()) / 2.,
                "popup's centered anchor and negative host offset keep the title in place"
            );
            assert_eq!(a.y, b.y - padding);
            assert_eq!(a.size(), b.size());
            app.motion.retarget(1., false, Instant::now());
            for id in [
                "activity-title",
                "activity-collapse",
                "activity-pause",
                "activity-next",
            ] {
                let b = popup.bounds(app.capsule(true), id);
                assert!(b.x >= padding && b.y >= padding);
                assert!(b.x + b.width <= frame.popup_width() - padding + 0.1);
                assert!(b.y + b.height <= frame.popup_height() + 0.1);
                if attached && id != "activity-title" && id != "activity-collapse" {
                    assert!(
                        b.y >= frame.bar(),
                        "{id} hangs below a Standard bar, not over its neighbours"
                    );
                }
            }
            if attached {
                let open = popup.bounds(app.capsule(true), "activity-title");
                assert_eq!((open.x, open.y), (b.x, b.y), "the title stays in the bar");
                let pin = popup.bounds(app.capsule(true), "activity-collapse");
                assert!(pin.y + pin.height <= frame.bar() + 0.1);
            }
        }
    }
}

#[test]
fn panel_geometry_change_closes_old_popup_before_using_new_anchor() {
    let mut app = app();
    app.popup = Some(window::Id::unique());
    app.motion.retarget(1., false, Instant::now());
    let frame = host::Frame {
        height: 56.,
        padding: 8.,
        radius: 24.,
        attached: false,
        opacity: 1.,
    };
    let _ = app.update(Message::PanelObserved(host::Observation {
        reveals_allowed: true,
        enabled: true,
        frame,
    }));
    assert!(app.popup.is_none());
    assert!(!app.motion.active());
    assert_eq!(app.frame(), frame);
    assert!(app.active);
}

#[test]
fn popup_owns_the_title_during_motion_without_a_second_copy_underneath() {
    let mut app = app();
    app.snapshot.music = Some(music());
    let mut ui = crate::native_test::Native::new(cosmic::iced::Size::new(WIDTH, HEIGHT));
    app.popup = Some(window::Id::unique());
    for progress in [0.1, 0.5, 1.] {
        app.motion.value = progress;
        let main = ui.render(app.capsule(false), &cosmic::Theme::dark());
        assert!(
            main.chunks_exact(4).all(|p| p[3] == 0),
            "the popup carries the only title while moving or open"
        );
        let popup = ui.render(app.capsule(true), &cosmic::Theme::dark());
        assert!(popup.chunks_exact(4).any(|p| p[3] > 0));
    }
    app.motion.value = 0.;
    let restored = ui.render(app.capsule(false), &cosmic::Theme::dark());
    assert!(
        restored.chunks_exact(4).any(|p| p[3] > 0),
        "restore the resting title before removing the popup"
    );
}

#[test]
fn reactive_popup_promotion_waits_for_teardown_and_cancellation_cannot_reopen() {
    let mut a = app();
    let old = window::Id::unique();
    a.popup = Some(old);
    a.motion.retarget(1., false, Instant::now());
    a.selected_source = Some("original-player".into());
    let _ = a.update(Message::Hold);
    assert_eq!(a.promote_popup, Some(old));
    assert_eq!(a.popup, Some(old));
    let _ = a.update(Message::FocusLost(old));
    assert_eq!(a.motion.target(), 1.);
    let _ = a.update(Message::PopupGone(old));
    assert!(a.held && a.popup.is_some() && a.popup != Some(old));
    assert!(a.promote_popup.is_none());
    assert_eq!(a.selected_source.as_deref(), Some("original-player"));
    let current = a.popup;
    let _ = a.update(Message::PopupGone(old));
    assert_eq!(a.popup, current, "stale teardown cannot close replacement");
    for standard in [false, true] {
        let mut a = app();
        a.popup = Some(old);
        a.motion.retarget(1., false, Instant::now());
        let _ = a.update(Message::Hold);
        let _ = a.update(if standard {
            Message::PanelMode(false)
        } else {
            Message::Close
        });
        let _ = a.update(Message::PopupGone(old));
        assert!(a.popup.is_none() && a.promote_popup.is_none() && !a.held);
    }
}

#[test]
fn slim_compact_identity_is_centered_and_popup_retains_full_transport_targets() {
    use cosmic::iced::Size;
    let mut a = app();
    a.snapshot.music = Some(music());
    let mut ui = crate::native_test::Native::new(Size::new(WIDTH, HEIGHT));
    let title = ui.text_bounds(a.capsule(false), "Golden Hour");
    let group_center = (title.x - 24. + title.x + title.width) / 2.;
    assert!(
        (group_center - a.slot_width() / 2.).abs() < 1.,
        "media identity: {title:?}, slot {}",
        a.slot_width()
    );
    assert_eq!(a.slot_width(), 220.);
    a.kind = Kind::Idle;
    a.snapshot.music = None;
    // The quiet state shows its icon too, so the icon and title center as one group.
    let title = ui.text_bounds(a.capsule(false), "Activities");
    assert!(
        ((title.x - 24. + title.x + title.width) / 2. - a.slot_width() / 2.).abs() < 1.,
        "quiet identity: {title:?}"
    );
    a.kind = Kind::Music;
    a.snapshot.music = Some(music());
    a.popup = Some(window::Id::unique());
    a.motion.retarget(1., false, Instant::now());
    for id in ["activity-previous", "activity-pause", "activity-next"] {
        let b = ui.bounds(a.capsule(true), id);
        assert_eq!(b.width, 44.);
        assert_eq!(b.height, 44.);
        assert!(b.y + b.height <= HEIGHT - 8.);
    }
    assert_eq!(a.frame().popup_width(), 472.);
    assert_eq!(a.frame().popup_height(), 148.);
}

#[test]
fn slim_identity_alignment_moves_continuously_during_expansion() {
    let mut a = app();
    a.snapshot.music = Some(music());
    let mut ui = crate::native_test::Native::new(cosmic::iced::Size::new(WIDTH, HEIGHT));
    let mut previous: Option<f32> = None;
    for step in 0..=100 {
        a.motion.value = step as f32 / 100.;
        let b = ui.text_bounds(a.capsule(true), "Golden Hour");
        if let Some(x) = previous {
            assert!(
                (b.x - x).abs() < 2.,
                "title jumped at progress {}: {:?} to {}",
                a.motion.value,
                x,
                b.x
            );
        }
        previous = Some(b.x);
    }
}

#[test]
fn icon_glyphs_are_centered_in_their_targets_and_transport_row() {
    use cosmic::applet::cosmic_panel_config::CosmicPanelBackground;
    use cosmic::iced::Size;
    let mut a = app();
    a.popup = Some(window::Id::unique());
    a.motion.retarget(1., false, Instant::now());
    a.snapshot.music = Some(music());
    let root = std::env::var_os("HALCYON_ACTIVITY_EVIDENCE").map(std::path::PathBuf::from);
    for (name, theme, background) in [
        ("dark", cosmic::Theme::dark(), CosmicPanelBackground::Dark),
        (
            "light",
            cosmic::Theme::light(),
            CosmicPanelBackground::Light,
        ),
    ] {
        a.core.applet.background = background;
        for playing in [true, false] {
            a.snapshot.music.as_mut().unwrap().playing = playing;
            let primary = if playing {
                "activity-pause"
            } else {
                "activity-play"
            };
            for disabled in [false, true] {
                a.snapshot.music_problem = disabled;
                for scale in [1., 1.5, 2.] {
                    let mut ui = crate::native_test::Native::new(Size::new(WIDTH, HEIGHT));
                    let targets = ["activity-previous", primary, "activity-next"]
                        .map(|id| ui.bounds(a.capsule(true), id));
                    assert_eq!(targets[1].center().x, WIDTH / 2.);
                    assert_eq!(
                        targets[1].center().x - targets[0].center().x,
                        targets[2].center().x - targets[1].center().x
                    );
                    let pixels = ui.render_scaled(a.capsule(true), &theme, scale);
                    let width = (WIDTH as f64 * scale) as usize;
                    let at = |x: usize, y: usize| &pixels[(y * width + x) * 4..][..3];
                    for (id, bounds) in ["activity-previous", primary, "activity-next"]
                        .into_iter()
                        .zip(targets)
                        .chain(std::iter::once((
                            "activity-collapse",
                            ui.bounds(a.capsule(true), "activity-collapse"),
                        )))
                    {
                        let extent = if id == "activity-collapse" { 28. } else { 44. };
                        assert_eq!(bounds.size(), Size::new(extent, extent));
                        // Inspect the rendered glyph, not just the correctly centered
                        // hitbox: the old native row left its icon four pixels off.
                        let s = scale as f32;
                        let base = at(
                            (bounds.center().x * s) as usize,
                            ((bounds.y + 4.) * s) as usize,
                        );
                        let mut ink = Vec::new();
                        let inset = ((extent - 28.) / 2.).max(4.);
                        for y in ((bounds.y + inset) * s) as usize
                            ..((bounds.y + extent - inset) * s) as usize
                        {
                            for x in ((bounds.x + inset) * s) as usize
                                ..((bounds.x + extent - inset) * s) as usize
                            {
                                if at(x, y).iter().zip(base).any(|(a, b)| a.abs_diff(*b) > 20) {
                                    ink.push((x, y));
                                }
                            }
                        }
                        assert!(
                            !ink.is_empty(),
                            "{name} {id} has visible ink (disabled={disabled})"
                        );
                        let cx = (ink.iter().map(|p| p.0).min().unwrap()
                            + ink.iter().map(|p| p.0).max().unwrap()
                            + 1) as f32
                            / (2. * s);
                        let cy = (ink.iter().map(|p| p.1).min().unwrap()
                            + ink.iter().map(|p| p.1).max().unwrap()
                            + 1) as f32
                            / (2. * s);
                        assert!(
                            (cx - bounds.center().x).abs() <= 1.
                                && (cy - bounds.center().y).abs() <= 1.,
                            "{name} {id} at {scale}x (disabled={disabled}): glyph ({cx},{cy}), target {bounds:?}"
                        );
                    }
                    if scale == 1. && !disabled {
                        if let Some(root) = &root {
                            std::fs::create_dir_all(root).unwrap();
                            image::save_buffer(
                                root.join(format!(
                                    "aligned-{name}-{}.png",
                                    if playing { "playing" } else { "paused" }
                                )),
                                &pixels,
                                WIDTH as u32,
                                HEIGHT as u32,
                                image::ColorType::Rgba8,
                            )
                            .unwrap();
                        }
                    }
                    if disabled {
                        assert!(
                            !click(&mut ui, &a, primary)
                                .iter()
                                .any(|m| matches!(m, Message::Control(_)))
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn standard_bar_card_hangs_from_the_bar_and_renders_over_a_translucent_panel() {
    use cosmic::applet::cosmic_panel_config::CosmicPanelBackground;
    use cosmic::iced::Size;
    let mut app = app();
    app.snapshot.music = Some(music());
    app.popup = Some(window::Id::unique());
    app.panel_frame = host::Frame {
        height: 32.,
        padding: 4.,
        radius: 8.,
        attached: true,
        opacity: 0.8,
    };
    let frame = app.frame();
    let mut popup =
        crate::native_test::Native::new(Size::new(frame.popup_width(), frame.popup_height()));
    let root = std::env::var_os("HALCYON_ACTIVITY_EVIDENCE").map(std::path::PathBuf::from);
    let scale = 2f64;
    let (pw, ph) = (
        (frame.popup_width() * scale as f32) as usize,
        (frame.popup_height() * scale as f32) as usize,
    );
    for (theme_name, theme, background, wall) in [
        (
            "dark",
            cosmic::Theme::dark(),
            CosmicPanelBackground::Dark,
            ([46., 58., 74.], [96., 84., 110.]),
        ),
        (
            "light",
            cosmic::Theme::light(),
            CosmicPanelBackground::Light,
            ([214., 196., 170.], [168., 186., 204.]),
        ),
    ] {
        app.core.applet.background = background;
        app.snapshot.calendar = Some(bridge::Calendar {
            key: "event-1".into(),
            title: "Design catch-up".into(),
            starts_at_ms: app.now_ms + 180_000,
            ends_at_ms: app.now_ms + 1_800_000,
            all_day: false,
            join: None,
            color: None,
        });
        app.snapshot.system = vec![system::Activity {
            source: system::Source::Updates,
            title: "Updating software".into(),
            detail: "Open the updater for details".into(),
            cue: "42%".into(),
            progress: Some(42),
            urgent: false,
            announce: false,
            expires_ms: None,
        }];
        for (state, kind, p) in [
            ("music", Kind::Music, 1.),
            ("focus", Kind::Focus, 1.),
            ("calendar", Kind::Calendar, 1.),
            ("updates", Kind::System(system::Source::Updates), 1.),
            ("opening", Kind::Music, 0.4),
        ] {
            app.kind = kind;
            app.motion.retarget(p, false, Instant::now());
            assert!(popup.duplicate_ids(app.capsule(true)).is_empty());
            if p == 1. {
                // Every control fits inside the card, never clipped by its edge.
                let card_left = (frame.popup_width() - WIDTH) / 2.;
                for id in [
                    "activity-pause",
                    "activity-play",
                    "activity-next",
                    "activity-previous",
                    "activity-start",
                    "activity-focus-action",
                    "activity-dismiss-calendar",
                    "activity-open-calendar",
                    "activity-system-settings",
                    "activity-settings",
                ] {
                    let Some(b) = popup.try_bounds(app.capsule(true), id) else {
                        continue;
                    };
                    if b.y >= frame.bar() {
                        assert!(
                            b.x >= card_left && b.x + b.width <= card_left + WIDTH,
                            "{state}: {id} leaves the card"
                        );
                    }
                }
            }
            let pixels = popup.render_scaled(app.capsule(true), &theme, scale);
            assert_eq!(pixels.len(), pw * ph * 4);
            // Nothing is painted over the bar beside the slot: neighbours stay visible.
            let row = (frame.bar() * scale as f32) as usize / 2;
            for x in [0, 8, pw - 9, pw - 1] {
                assert_eq!(pixels[(row * pw + x) * 4 + 3], 0, "{state}: bar pixel {x}");
            }
            let Some(root) = &root else { continue };
            let panel = app.palette().surface;
            save_scene(
                &root.join(format!("bar-{state}-{theme_name}.png")),
                &pixels,
                (pw, ph),
                &frame,
                panel,
                wall,
                scale as f32,
            );
        }
    }
}

/// The popup over a gradient wallpaper and the panel's translucent bar.
pub(super) fn save_scene(
    path: &std::path::Path,
    pixels: &[u8],
    (pw, ph): (usize, usize),
    frame: &host::Frame,
    panel: Color,
    wall: ([f32; 3], [f32; 3]),
    scale: f32,
) {
    let (sw, sh) = (pw + 160 * scale as usize, ph + 24 * scale as usize);
    let bar = (frame.bar() * scale) as usize;
    let mut scene = vec![0u8; sw * sh * 4];
    for y in 0..sh {
        let t = y as f32 / sh as f32;
        for x in 0..sw {
            let mut c = [0.; 3];
            for i in 0..3 {
                c[i] = wall.0[i] + (wall.1[i] - wall.0[i]) * t;
                if y < bar {
                    let o = frame.opacity;
                    c[i] = c[i] * (1. - o) + [panel.r, panel.g, panel.b][i] * 255. * o;
                }
            }
            let px = &mut scene[(y * sw + x) * 4..][..4];
            for i in 0..3 {
                px[i] = c[i].round() as u8;
            }
            px[3] = 255;
        }
    }
    let left = (sw - pw) / 2;
    for y in 0..ph {
        for x in 0..pw {
            let src = &pixels[(y * pw + x) * 4..][..4];
            let a = src[3] as f32 / 255.;
            let dst = &mut scene[(y * sw + left + x) * 4..][..4];
            // The renderer returns premultiplied colour.
            for i in 0..3 {
                dst[i] = (src[i] as f32 + dst[i] as f32 * (1. - a)).round() as u8;
            }
        }
    }
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    image::save_buffer(path, &scene, sw as u32, sh as u32, image::ColorType::Rgba8).unwrap();
}
pub(super) fn note(id: u32, app: &str, icon: &str, title: &str, body: &str) -> notifications::Note {
    notifications::Note {
        id,
        app: app.into(),
        icon: icon.into(),
        title: title.into(),
        body: body.into(),
        actions: vec![],
        default: true,
        urgent: false,
        low: false,
        resident: false,
        at_ms: 0,
        entry: String::new(),
        timeout_ms: 0,
        progress: None,
        outcome: None,
    }
}
fn notify(app: &mut Applet, note: notifications::Note) {
    let _ = app.update(Message::Notes(notifications::Event::Notify(note)));
}
#[test]
fn notifications_lead_with_the_newest_and_count_the_rest() {
    use cosmic::iced::Size;
    let mut app = app();
    app.snapshot.music = Some(music());
    let _ = app.update(Message::Notes(notifications::Event::Ready(true)));
    notify(&mut app, note(1, "Files", "folder-symbolic", "Copy finished", "3 files"));
    let mut mail = note(2, "Mail", "mail-mark-read-symbolic", "Ana Ruiz", "Lunch at noon?");
    mail.actions = vec![("reply".into(), "Reply".into()), ("archive".into(), "Archive".into())];
    notify(&mut app, mail);
    assert_eq!(app.kind, Kind::Notification(2), "the newest notification leads");
    assert_eq!(
        app.eligible_kinds(),
        vec![Kind::Notification(2), Kind::Notification(1), Kind::Music]
    );
    // A replacement keeps one entry and moves to the front.
    notify(&mut app, note(1, "Files", "folder-symbolic", "Copy finished", "4 files"));
    assert_eq!(app.notes.len(), 2);
    assert_eq!(app.kind, Kind::Notification(1));
    notify(&mut app, note(3, "Chat", "user-available-symbolic", "Build channel", "Deploy is green"));
    assert_eq!(app.kind, Kind::Notification(3));
    let frame = app.frame();
    let mut ui = crate::native_test::Native::new(Size::new(frame.popup_width(), frame.popup_height()));
    app.popup = Some(window::Id::unique());
    app.motion.retarget(0., false, Instant::now());
    // Resting: the newest notification, a count of the others, then one
    // icon per other activity, all in the slot.
    let title = ui.bounds(app.capsule(true), "activity-title");
    for other in ["note-count", "other-music"] {
        let b = ui.bounds(app.capsule(true), &format!("activity-{other}"));
        assert!(b.x >= title.x + title.width - 1., "{other} sits after the title");
        assert!(b.x + b.width <= (frame.popup_width() + app.slot_width()) / 2.);
    }
    assert!(ui.text_bounds(app.capsule(true), "+2").width > 0.);
    for id in [
        "activity-other-notification-1",
        "activity-other-notification-2",
        "activity-others",
    ] {
        assert!(ui.try_bounds(app.capsule(true), id).is_none(), "{id}");
    }
    assert!(matches!(
        click(&mut ui, &app, "activity-note-count").as_slice(),
        [Message::ShowNotes]
    ));
    for m in click(&mut ui, &app, "activity-other-music") {
        let _ = app.update(m);
    }
    assert_eq!(app.kind, Kind::Music, "an icon selects its activity");
    // Behind another activity, the newest notification stands for them all.
    assert!(
        ui.try_bounds(app.capsule(true), "activity-note-count")
            .is_none()
    );
    assert!(matches!(
        click(&mut ui, &app, "activity-other-notification-3").as_slice(),
        [Message::ShowNotes]
    ));
    assert!(
        ui.try_bounds(app.capsule(true), "activity-other-notification-1")
            .is_none()
    );
    // The count follows each new one.
    notify(&mut app, note(4, "Calendar", "", "Room booked", ""));
    app.kind = Kind::Notification(4);
    assert!(ui.text_bounds(app.capsule(true), "+3").width > 0.);
    assert!(
        ui.try_bounds(app.capsule(true), "activity-other-music")
            .is_some()
    );
    // Open: message, the app's buttons and Dismiss fit the card.
    app.kind = Kind::Notification(2);
    app.motion.retarget(1., false, Instant::now());
    assert_eq!(app.content().meta, "Lunch at noon?");
    for id in ["activity-note-dismiss", "activity-note-action-0", "activity-note-action-1"] {
        let b = ui.bounds(app.capsule(true), id);
        assert!(b.x >= 0. && b.x + b.width <= frame.popup_width(), "{id}: {b:?}");
    }
    assert!(ui.duplicate_ids(app.capsule(true)).is_empty());
    assert!(matches!(
        click(&mut ui, &app, "activity-title").as_slice(),
        [Message::NoteAction(2, action)] if action == "default"
    ));
    // Dismiss moves on to the next notification while the card stays open.
    let _ = app.update(Message::NoteDismiss(2));
    assert!(app.note(2).is_none());
    assert_eq!(app.kind, Kind::Notification(4));
    // Closed by its app or from COSMIC; expiry never arrives as a close.
    let _ = app.update(Message::Notes(notifications::Event::Closed(4)));
    assert_eq!(app.kind, Kind::Notification(3));
    // Hidden text leaves the app name.
    app.snapshot.preferences.notification_text = false;
    assert_eq!(app.content().meta, "Chat");
    let _ = app.update(Message::NotesClear);
    assert!(app.notes.is_empty());
}
#[test]
fn notification_preferences_reveals_and_popups_follow_the_island() {
    let mut app = app();
    app.host_reveals = true;
    app.observed = true;
    let mut snapshot = app.snapshot.clone();
    snapshot.quiet = Some(false);
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    assert_eq!(app.popups, Some(false), "COSMIC keeps its popups by default");
    let _ = app.update(Message::Notes(notifications::Event::Ready(true)));
    // With COSMIC's popups on, the island does not open a second one.
    notify(&mut app, note(1, "Mail", "", "Hello", ""));
    assert!(app.popup.is_none());
    snapshot.preferences.replace_popups = true;
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    assert_eq!(app.popups, Some(true));
    notify(&mut app, note(2, "Mail", "", "Again", ""));
    assert!(app.popup.is_some() && app.reveal_deadline.is_some());
    assert_eq!(app.kind, Kind::Notification(2));
    let _ = app.update(Message::Close);
    if let Some(id) = app.popup {
        let _ = app.update(Message::PopupGone(id));
    }
    // Fullscreen or locked: kept, not revealed yet.
    snapshot.quiet = Some(true);
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    notify(&mut app, note(3, "Mail", "", "Quiet", ""));
    assert!(app.popup.is_none() && app.note(3).is_some());
    // Losing Halcyon gives COSMIC its popups back.
    let _ = app.update(Message::Backend(ClientEvent::Offline));
    assert_eq!(app.popups, Some(false));
    assert!(!app.eligible_kinds().contains(&Kind::Notification(3)));
    // Turning notifications off forgets them and stops new ones.
    let (tx, _) = tokio::sync::mpsc::channel(4);
    let _ = app.update(Message::Backend(ClientEvent::Connected(tx)));
    snapshot.preferences.notifications = false;
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    assert!(app.notes.is_empty());
    assert_eq!(app.popups, Some(false));
    notify(&mut app, note(4, "Mail", "", "Ignored", ""));
    assert!(app.notes.is_empty());
    // System sources follow their own switches.
    snapshot.preferences.notifications = true;
    snapshot.preferences.network = false;
    snapshot.system = vec![system::Activity {
        source: system::Source::Network,
        title: "Offline".into(),
        detail: String::new(),
        cue: String::new(),
        progress: None,
        urgent: false,
        announce: false,
        expires_ms: None,
    }];
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot)));
    assert!(app.system_activity(system::Source::Network).is_none());
}
#[test]
fn notifications_render_on_islands_and_standard_bars() {
    use cosmic::applet::cosmic_panel_config::CosmicPanelBackground;
    use cosmic::iced::Size;
    let mut app = app();
    app.snapshot.music = Some(music());
    let _ = app.update(Message::Notes(notifications::Event::Ready(true)));
    notify(&mut app, note(1, "Files", "folder-symbolic", "Copy finished", "3 files copied to Documents"));
    notify(&mut app, note(2, "Calendar", "x-office-calendar-symbolic", "Room booked", ""));
    let mut mail = note(
        3,
        "Mail",
        "mail-mark-read-symbolic",
        "Ana Ruiz",
        "Are we still on for lunch at noon? I booked the place by the river, bring the slides if you can.",
    );
    mail.actions = vec![("reply".into(), "Reply".into())];
    notify(&mut app, mail);
    let root = std::env::var_os("HALCYON_ACTIVITY_EVIDENCE").map(std::path::PathBuf::from);
    let scale = 2f32;
    for (shape, attached) in [("island", false), ("bar", true)] {
        app.panel_frame = host::Frame {
            height: 32.,
            padding: 4.,
            radius: 8.,
            attached,
            opacity: if attached { 0.8 } else { 1. },
        };
        let frame = app.frame();
        let mut ui =
            crate::native_test::Native::new(Size::new(frame.popup_width(), frame.popup_height()));
        app.popup = Some(window::Id::unique());
        for (theme_name, theme, background, wall) in [
            ("dark", cosmic::Theme::dark(), CosmicPanelBackground::Dark, ([46., 58., 74.], [96., 84., 110.])),
            ("light", cosmic::Theme::light(), CosmicPanelBackground::Light, ([214., 196., 170.], [168., 186., 204.])),
        ] {
            app.core.applet.background = background;
            for (state, p, urgent) in [
                ("badge", 0., false),
                ("open", 1., false),
                ("urgent", 1., true),
            ] {
                app.kind = Kind::Notification(3);
                app.notes[0].urgent = urgent;
                app.motion.retarget(p, false, Instant::now());
                assert!(ui.duplicate_ids(app.capsule(true)).is_empty());
                if p == 0. {
                    // Resting: the newest notification and a count of the others.
                    let count = ui.bounds(app.capsule(true), "activity-note-count");
                    assert!(
                        count.x + count.width
                            <= (frame.popup_width() + app.slot_width()) / 2. + 0.5,
                        "{shape}: {count:?}"
                    );
                }
                if p == 1. {
                    let edge = (frame.popup_width() - WIDTH) / 2.;
                    for id in ["activity-note-dismiss", "activity-note-action-0", "activity-note-clear"] {
                        let Some(b) = ui.try_bounds(app.capsule(true), id) else {
                            continue;
                        };
                        assert!(
                            b.x >= edge - 0.5 && b.x + b.width <= frame.popup_width() - edge + 0.5,
                            "{shape} {state}: {id} {b:?}"
                        );
                        assert!(b.y + b.height <= frame.popup_height(), "{shape} {state}: {id} {b:?}");
                    }
                }
                let pixels = ui.render_scaled(app.capsule(true), &theme, scale as f64);
                let Some(root) = &root else { continue };
                let (pw, ph) = (
                    (frame.popup_width() * scale) as usize,
                    (frame.popup_height() * scale) as usize,
                );
                save_scene(
                    &root.join(format!("note-{shape}-{state}-{theme_name}.png")),
                    &pixels,
                    (pw, ph),
                    &frame,
                    app.palette().surface,
                    wall,
                    scale,
                );
            }
            // Open on the list: every notification in a taller popup.
            app.kind = Kind::Notification(3);
            app.list = true;
            app.popup_extra = app.list_extra();
            app.hover_row = Some(inbox::RowId::Note(1));
            app.motion.retarget(1., false, Instant::now());
            let height = app.popup_height();
            let wide = app.popup_width();
            let mut tall = crate::native_test::Native::new(Size::new(wide, height));
            assert!(tall.duplicate_ids(app.capsule(true)).is_empty());
            let edge = (wide - WIDTH) / 2.;
            for id in [
                "activity-note-row-3",
                "activity-note-row-2",
                "activity-note-row-1",
                "activity-note-row-dismiss-1",
                "activity-note-clear",
            ] {
                let b = tall.bounds(app.capsule(true), id);
                assert!(
                    b.x >= edge - 0.5 && b.x + b.width <= wide - edge + 0.5,
                    "{shape} list: {id} {b:?}"
                );
                assert!(b.y + b.height <= height, "{shape} list: {id} {b:?}");
            }
            let pixels = tall.render_scaled(app.capsule(true), &theme, scale as f64);
            app.list = false;
            app.popup_extra = 0.;
            app.hover_row = None;
            let Some(root) = &root else { continue };
            save_scene(
                &root.join(format!("note-{shape}-list-{theme_name}.png")),
                &pixels,
                ((wide * scale) as usize, (height * scale) as usize),
                &frame,
                app.palette().surface,
                wall,
                scale,
            );
        }
    }
}

/// Music and three notifications, newest first: Chat (no default action),
/// Mail and Files, arriving 2 hours, 5 minutes and moments ago.
fn listed() -> Applet {
    let mut app = app();
    app.snapshot.music = Some(music());
    let _ = app.update(Message::Notes(notifications::Event::Ready(true)));
    notify(
        &mut app,
        note(1, "Files", "folder-symbolic", "Copy finished", "3 files"),
    );
    notify(
        &mut app,
        note(
            2,
            "Mail",
            "mail-mark-read-symbolic",
            "Ana Ruiz",
            "Lunch at noon?",
        ),
    );
    let mut chat = note(
        3,
        "Chat",
        "user-available-symbolic",
        "Build channel",
        "Deploy is green",
    );
    chat.default = false;
    notify(&mut app, chat);
    app.now_ms = app.notes[0].at_ms;
    app.notes[1].at_ms -= 5 * 60_000;
    app.notes[2].at_ms -= 2 * 3_600_000;
    app
}
/// Opens the island by hand and lets it finish growing.
fn open_list(app: &mut Applet) -> crate::native_test::Native {
    let _ = app.update(Message::Hold);
    app.motion.retarget(1., false, Instant::now());
    let size = cosmic::iced::Size::new(app.popup_width(), app.popup_height());
    crate::native_test::Native::new(size)
}
/// The pointer on a row of the list, which brings out its buttons.
fn hover(app: &mut Applet, row: inbox::RowId) {
    let _ = app.update(Message::RowHover(row, true));
}
#[test]
fn notification_list_shows_every_notification_newest_first() {
    let mut app = listed();
    let mut ui = open_list(&mut app);
    assert!(app.popup.is_some() && app.held && app.listing());
    assert_eq!(app.popup_extra, app.list_extra());
    assert!(app.popup_extra > 0., "the popup grows for the rows");
    let height = app.popup_height();
    assert_eq!(height, app.frame().popup_height() + app.popup_extra);
    assert!(ui.text_bounds(app.capsule(true), "3 notifications").width > 0.);
    assert!(ui.duplicate_ids(app.capsule(true)).is_empty());
    // Inbox and activity cards share a reading width.
    assert_eq!(app.popup_width(), WIDTH + 2. * app.frame().padding);
    // Newest first, all inside the popup. A row's buttons wait for the
    // pointer, so the message has the row's whole width.
    assert!(
        ui.try_bounds(app.capsule(true), "activity-note-row-dismiss-3")
            .is_none()
    );
    let mut last = 0.;
    for id in [3, 2, 1] {
        hover(&mut app, inbox::RowId::Note(id));
        let row = ui.bounds(app.capsule(true), &format!("activity-note-row-{id}"));
        let dismiss = ui.bounds(
            app.capsule(true),
            &format!("activity-note-row-dismiss-{id}"),
        );
        let more = ui.bounds(app.capsule(true), &format!("activity-note-row-more-{id}"));
        assert!(row.y > last, "row {id} sits below the one before");
        assert!(
            dismiss.x + dismiss.width <= row.x + row.width + 0.5 && more.x < dismiss.x,
            "row {id}: More, then Dismiss, at its end"
        );
        assert!(
            dismiss.y >= row.y && dismiss.center_y() < row.y + 14.,
            "row {id}: on the title line {dismiss:?} {row:?}"
        );
        assert!(row.y + row.height <= height, "row {id}: {row:?}");
        last = row.y;
    }
    let _ = app.update(Message::RowHover(inbox::RowId::Note(1), false));
    assert!(app.hover_row.is_none());
    // Clear all sits on the title line, just before Collapse, so the rows
    // end the card when they all fit.
    let clear = ui.bounds(app.capsule(true), "activity-note-clear");
    let collapse = ui.bounds(app.capsule(true), "activity-collapse");
    let first = ui.bounds(app.capsule(true), "activity-note-row-3");
    assert!(
        clear.x + clear.width <= collapse.x
            && collapse.x - (clear.x + clear.width) < 6.
            && (clear.center_y() - collapse.center_y()).abs() < 0.5
            && clear.y + clear.height <= first.y,
        "{clear:?} {collapse:?} {first:?}"
    );
    let end = ui.bounds(app.capsule(true), "activity-note-row-1");
    assert!(
        height - (end.y + end.height) < 24.,
        "no row below the last notification: {end:?} {height}"
    );
    // One card at a time is gone, and so is the count.
    for id in [
        "activity-note-dismiss",
        "activity-note-count",
        "activity-other-notification-1",
    ] {
        assert!(ui.try_bounds(app.capsule(true), id).is_none(), "{id}");
    }
    assert!(
        ui.try_bounds(app.capsule(true), "activity-other-music")
            .is_some()
    );
    // Title, message and when, as the preference allows. The app's icon
    // names the app, so the message does not repeat it.
    let text = ui.all_text(app.capsule(true));
    for line in [
        "Build channel",
        "Deploy is green",
        "Lunch at noon?",
        "now",
        "5 min",
    ] {
        assert!(text.iter().any(|t| t == line), "{line}: {text:?}");
    }
    assert!(
        text.contains(&clock_time(app.notes[2].at_ms, false)),
        "{text:?}"
    );
    assert!(!text.iter().any(|t| t.starts_with("and ")));
    app.snapshot.preferences.notification_text = false;
    let text = ui.all_text(app.capsule(true));
    assert!(text.iter().any(|t| t == "Chat") && !text.iter().any(|t| t.contains("Deploy")));
    app.snapshot.preferences.notification_text = true;
    // A row opens its notification, or its card when there is nothing to open.
    assert!(matches!(
        click(&mut ui, &app, "activity-note-row-2").as_slice(),
        [Message::NoteAction(2, action)] if action == "default"
    ));
    let pressed = click(&mut ui, &app, "activity-note-row-3");
    assert!(matches!(
        pressed.as_slice(),
        [Message::Select(Kind::Notification(3))]
    ));
    let _ = app.update(Message::Select(Kind::Notification(3)));
    assert!(!app.listing());
    assert!(
        ui.try_bounds(app.capsule(true), "activity-note-dismiss")
            .is_some()
    );
    // Closing forgets the list; opening by hand brings it back.
    close(&mut app);
    assert!(!app.list && app.popup.is_none());
    let _ = open_list(&mut app);
    assert!(app.listing());
    // A single notification keeps its own card.
    close(&mut app);
    let _ = app.update(Message::NoteDismiss(3));
    let _ = app.update(Message::NoteDismiss(2));
    let _ = open_list(&mut app);
    assert!(app.popup.is_some() && !app.listing() && app.popup_extra == 0.);
}
#[test]
fn notification_list_dismisses_one_and_clears_all() {
    let mut app = listed();
    let mut ui = open_list(&mut app);
    hover(&mut app, inbox::RowId::Note(2));
    assert!(matches!(
        click(&mut ui, &app, "activity-note-row-dismiss-2").as_slice(),
        [Message::NoteDismiss(2)]
    ));
    let _ = app.update(Message::NoteDismiss(2));
    assert!(app.note(2).is_none() && app.popup.is_some() && app.listing());
    assert!(
        ui.try_bounds(app.capsule(true), "activity-note-row-2")
            .is_none()
    );
    assert!(ui.text_bounds(app.capsule(true), "2 notifications").width > 0.);
    let first = ui.bounds(app.capsule(true), "activity-note-row-3");
    let second = ui.bounds(app.capsule(true), "activity-note-row-1");
    assert!(second.y > first.y);
    // Dismissing the one the closed island showed moves on to the next.
    let _ = app.update(Message::NoteDismiss(3));
    assert_eq!(app.kind, Kind::Notification(1));
    assert!(app.listing());
    assert!(ui.text_bounds(app.capsule(true), "1 notification").width > 0.);
    notify(&mut app, note(5, "Chat", "", "Later", ""));
    assert!(app.listing(), "a new one joins the open list");
    assert!(
        ui.try_bounds(app.capsule(true), "activity-note-row-5")
            .is_some()
    );
    assert!(matches!(
        click(&mut ui, &app, "activity-note-clear").as_slice(),
        [Message::NotesClear]
    ));
    let _ = app.update(Message::NotesClear);
    assert!(app.notes.is_empty() && !app.listing());
    // It stays open for Undo, then closes by itself.
    assert_eq!(app.motion.target(), 1.);
    let _ = app.update(Message::Wake(super::CLEAR_UNDO));
    assert_eq!(app.motion.target(), 0.);
}
/// What Clear all had COSMIC dismiss since the last look.
fn dismissed() -> Vec<u32> {
    super::DISMISSED.with(|d| std::mem::take(&mut *d.borrow_mut()))
}
#[test]
fn clear_all_waits_to_dismiss_and_undo_brings_everything_back() {
    let mut app = listed();
    let mut reply = note(4, "Mail", "mail-mark-read-symbolic", "Ana Ruiz", "Lunch?");
    reply.actions = vec![("reply".into(), "Reply".into())];
    notify(&mut app, reply.clone());
    let before: Vec<u32> = app.notes.iter().map(|n| n.id).collect();
    let recent = app.recent.len();
    let mut ui = open_list(&mut app);
    dismissed();
    assert!(matches!(
        click(&mut ui, &app, "activity-note-clear").as_slice(),
        [Message::NotesClear]
    ));
    let _ = app.update(Message::NotesClear);
    // The list empties, but COSMIC hears nothing and Recent waits.
    assert!(app.notes.is_empty() && !app.listing());
    assert!(dismissed().is_empty());
    assert_eq!(app.recent.len(), recent);
    assert!(app.popup.is_some() && app.held && app.motion.target() == 1.);
    assert!(app.promote_popup.is_none() && app.popup_extra == 0.);
    app.motion.retarget(1., false, Instant::now());
    let mut ui = crate::native_test::Native::new(cosmic::iced::Size::new(
        app.popup_width(),
        app.popup_height(),
    ));
    assert_eq!(app.content().title, "Cleared 4 notifications");
    assert!(
        ui.text_bounds(app.capsule(true), "Cleared 4 notifications")
            .width
            > 0.
    );
    assert!(matches!(
        click(&mut ui, &app, "activity-clear-undo").as_slice(),
        [Message::ClearUndo]
    ));
    // Undo: every one is back, in order and with its actions, still open.
    let _ = app.update(Message::ClearUndo);
    assert_eq!(app.notes.iter().map(|n| n.id).collect::<Vec<_>>(), before);
    assert_eq!(app.note(4).unwrap().actions, reply.actions);
    assert!(app.listing() && app.popup.is_some() && app.held);
    assert!(app.cleared.is_none() && dismissed().is_empty());
    assert_eq!(app.recent.len(), recent);

    // Left alone, the clear is final when its time runs out.
    let _ = app.update(Message::NotesClear);
    let _ = app.update(Message::Wake(super::CLEAR_UNDO));
    let mut gone = dismissed();
    gone.sort();
    assert_eq!(gone, [1, 2, 3, 4]);
    assert_eq!(
        app.recent
            .iter()
            .take(4)
            .map(|r| r.note.id)
            .collect::<Vec<_>>(),
        before,
        "Recent keeps them newest first"
    );
    assert!(app.recent.iter().take(4).all(|r| !r.alive));
    assert_eq!(app.motion.target(), 0.);
    // The closing card still says what happened; Undo is gone.
    assert_eq!(app.content().title, "Cleared 4 notifications");
    let _ = app.update(Message::ClearUndo);
    assert!(app.notes.is_empty());
    close(&mut app);
    assert!(app.cleared.is_none() && app.popup.is_none());
}
#[test]
fn clear_all_is_final_when_the_island_closes_and_follows_cosmic_meanwhile() {
    let mut app = listed();
    let _ = open_list(&mut app);
    dismissed();
    let _ = app.update(Message::NotesClear);
    // Its app closes one and replaces another while Undo is offered.
    let _ = app.update(Message::Notes(notifications::Event::Closed(1)));
    assert_eq!(app.recent[0].note.id, 1);
    notify(&mut app, note(2, "Mail", "", "Ana Ruiz", "Moved to one"));
    assert_eq!(app.notes.len(), 1, "a replacement is live again");
    assert!(dismissed().is_empty());
    // Collapse or Escape makes the clear final at once.
    let _ = app.update(Message::Key(keyboard::Key::Named(
        keyboard::key::Named::Escape,
    )));
    assert_eq!(dismissed(), [3], "only the one still held");
    assert!(app.note(2).is_some(), "the replacement stays");
    // Without an open island there is nothing to show Undo in.
    close(&mut app);
    notify(&mut app, note(7, "Chat", "", "Later", ""));
    assert!(app.popup.is_none());
    let _ = app.update(Message::NotesClear);
    let mut gone = dismissed();
    gone.sort();
    assert_eq!(gone, [2, 7]);
    assert!(app.cleared.is_none());
}
#[test]
fn notification_list_caps_its_rows_and_counts_the_rest() {
    let mut app = app();
    let _ = app.update(Message::Notes(notifications::Event::Ready(true)));
    for id in 1..=7 {
        // One app each, so none of them group.
        notify(&mut app, note(id, &format!("App {id}"), "", &format!("Message {id}"), ""));
    }
    for (shape, attached) in [("island", false), ("bar", true)] {
        app.panel_frame = host::Frame {
            height: 32.,
            padding: 4.,
            radius: 8.,
            attached,
            opacity: 1.,
        };
        let mut ui = open_list(&mut app);
        assert_eq!(app.list_rows(), LIST_ROWS);
        let footer = if attached { LIST_FOOTER } else { MORE_LINE };
        assert_eq!(app.popup_extra, list_height(LIST_ROWS, footer) - LIST_ROOM);
        let height = app.popup_height();
        for id in 3..=7 {
            let row = ui.bounds(app.capsule(true), &format!("activity-note-row-{id}"));
            assert!(row.y + row.height <= height, "{shape}: row {id} {row:?}");
        }
        for id in 1..=2 {
            let row = format!("activity-note-row-{id}");
            assert!(
                ui.try_bounds(app.capsule(true), &row).is_none(),
                "{shape}: {row}"
            );
        }
        // The rest are a press away under the last row. Clear all is on an
        // island's title line, and beside the button on a bar.
        let more = ui.text_bounds(app.capsule(true), "Show 2 more");
        let last = ui.bounds(app.capsule(true), "activity-note-row-3");
        let clear = ui.bounds(app.capsule(true), "activity-note-clear");
        let first = ui.bounds(app.capsule(true), "activity-note-row-7");
        assert!(
            more.y >= last.y + last.height && more.y + more.height <= height,
            "{shape}: {more:?} {last:?}"
        );
        if attached {
            assert!(
                (more.center_y() - clear.center_y()).abs() < 2. && clear.y + clear.height <= height,
                "{shape}: {more:?} {clear:?}"
            );
        } else {
            assert!(clear.y + clear.height <= first.y, "{shape}: {clear:?}");
        }
        assert!(ui.text_bounds(app.capsule(true), "7 notifications").width > 0.);
        if let Some(root) = std::env::var_os("HALCYON_ACTIVITY_EVIDENCE") {
            let scale = 2f32;
            let wide = app.popup_width();
            let pixels = ui.render_scaled(app.capsule(true), &cosmic::Theme::dark(), scale as f64);
            save_scene(
                &std::path::PathBuf::from(root).join(format!("inbox-more-{shape}.png")),
                &pixels,
                ((wide * scale) as usize, (height * scale) as usize),
                &app.frame(),
                app.palette().surface,
                ([46., 58., 74.], [96., 84., 110.]),
                scale,
            );
        }
        close(&mut app);
    }
    // Never more than the panel keeps.
    for id in 8..=30 {
        notify(&mut app, note(id, &format!("App {id}"), "", "More", ""));
    }
    assert_eq!(app.notes.len(), notifications::LIMIT);
    let mut ui = open_list(&mut app);
    let more = format!("Show {} more", notifications::LIMIT - LIST_ROWS);
    assert!(ui.text_bounds(app.capsule(true), &more).width > 0.);
}
/// BAR-12: "Show N more" swaps the older notifications into the rows, in
/// the same popup, and "Back to newest" brings the first ones back. Each
/// page keeps reading order for Tab, and closing starts over.
#[test]
fn notification_list_pages_to_the_older_ones_and_back() {
    use cosmic::iced::advanced::widget::operation::focusable::focus_next;
    let mut app = app();
    let _ = app.update(Message::Notes(notifications::Event::Ready(true)));
    for id in 1..=7 {
        notify(
            &mut app,
            note(id, &format!("App {id}"), "", &format!("Message {id}"), ""),
        );
    }
    for attached in [false, true] {
        app.panel_frame = host::Frame {
            height: 32.,
            padding: 4.,
            radius: 8.,
            attached,
            opacity: 1.,
        };
        let mut ui = open_list(&mut app);
        let height = app.popup_height();
        assert!(
            ui.try_bounds(app.capsule(true), "activity-note-newest")
                .is_none()
        );
        let sent = click(&mut ui, &app, "activity-note-older");
        assert!(
            sent.iter()
                .any(|m| matches!(m, Message::NotesPage(from) if *from == LIST_ROWS)),
            "{sent:?}"
        );
        for message in sent {
            let _ = app.update(message);
        }
        // The two older ones fill the rows, inside the same popup.
        for id in 1..=2 {
            let row = ui.bounds(app.capsule(true), &format!("activity-note-row-{id}"));
            assert!(row.y + row.height <= height, "{attached}: row {id} {row:?}");
        }
        for id in 3..=7 {
            let row = format!("activity-note-row-{id}");
            assert!(ui.try_bounds(app.capsule(true), &row).is_none(), "{row}");
        }
        assert!(
            ui.try_bounds(app.capsule(true), "activity-note-older")
                .is_none()
        );
        let back = ui.bounds(app.capsule(true), "activity-note-newest");
        let last = ui.bounds(app.capsule(true), "activity-note-row-1");
        assert!(back.y >= last.y + last.height && back.y + back.height <= height);
        ui.text_bounds(app.capsule(true), "Back to newest");
        // Tab: the rows in reading order, then the way back.
        let _ = app.update(Message::Key(keyboard::Key::Named(
            keyboard::key::Named::Tab,
        )));
        let targets: Vec<(String, cosmic::iced::Rectangle)> = [
            "activity-note-row-2",
            "activity-note-row-1",
            "activity-note-newest",
        ]
        .into_iter()
        .map(|id| (id.to_owned(), ui.bounds(app.capsule(true), id)))
        .collect();
        let mut reached = Vec::new();
        for _ in 0..24 {
            ui.operate(app.capsule(true), Box::new(focus_next::<()>()));
            if let Some(focus) = ui.focused(app.capsule(true))
                && let Some((id, _)) = targets.iter().find(|(_, b)| *b == focus)
                && !reached.contains(id)
            {
                reached.push(id.clone());
            }
        }
        let order: Vec<String> = targets.iter().map(|(id, _)| id.clone()).collect();
        assert_eq!(reached, order, "{attached}");
        // Back to the newest five.
        for message in click(&mut ui, &app, "activity-note-newest") {
            let _ = app.update(message);
        }
        assert!(
            ui.try_bounds(app.capsule(true), "activity-note-row-7")
                .is_some()
        );
        assert!(
            ui.try_bounds(app.capsule(true), "activity-note-row-1")
                .is_none()
        );
        // Opened again later, the list starts with the newest.
        for message in click(&mut ui, &app, "activity-note-older") {
            let _ = app.update(message);
        }
        close(&mut app);
        let mut ui = open_list(&mut app);
        assert!(
            ui.try_bounds(app.capsule(true), "activity-note-row-7")
                .is_some()
        );
        close(&mut app);
    }
}
#[test]
fn notification_list_follows_the_keyboard() {
    use cosmic::iced::advanced::widget::operation::focusable::focus_next;
    let mut app = listed();
    let mut ui = open_list(&mut app);
    // Tab brings out every row's buttons, so they can be reached.
    assert!(!app.keyed);
    let _ = app.update(Message::Key(keyboard::Key::Named(
        keyboard::key::Named::Tab,
    )));
    assert!(app.keyed);
    let targets: Vec<(String, cosmic::iced::Rectangle)> = [
        "activity-note-clear",
        "activity-collapse",
        "activity-note-row-3",
        "activity-note-row-more-3",
        "activity-note-row-dismiss-3",
        "activity-note-row-2",
        "activity-note-row-more-2",
        "activity-note-row-dismiss-2",
        "activity-note-row-1",
        "activity-note-row-more-1",
        "activity-note-row-dismiss-1",
    ]
    .into_iter()
    .map(|id| (id.to_owned(), ui.bounds(app.capsule(true), id)))
    .collect();
    let mut reached = Vec::new();
    for _ in 0..24 {
        ui.operate(app.capsule(true), Box::new(focus_next::<()>()));
        if let Some(focus) = ui.focused(app.capsule(true))
            && let Some((id, _)) = targets.iter().find(|(_, b)| *b == focus)
            && !reached.contains(id)
        {
            reached.push(id.clone());
        }
    }
    let order: Vec<String> = targets.iter().map(|(id, _)| id.clone()).collect();
    assert_eq!(reached, order, "Tab walks the rows in reading order");
}

/// An island standing in for COSMIC's popups, with nothing open.
fn revealing() -> (Applet, Snapshot) {
    let mut app = app();
    app.host_reveals = true;
    app.observed = true;
    let mut snapshot = app.snapshot.clone();
    snapshot.quiet = Some(false);
    snapshot.preferences.replace_popups = true;
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    let _ = app.update(Message::Notes(notifications::Event::Ready(true)));
    assert_eq!(app.popups, Some(true));
    (app, snapshot)
}
fn close(app: &mut Applet) {
    let _ = app.update(Message::Close);
    if let Some(id) = app.popup {
        let _ = app.update(Message::PopupGone(id));
    }
}
/// Runs the island's timers as if `ahead` had passed.
fn wake(app: &mut Applet, ahead: Duration) {
    for at in [&mut app.pending_at, &mut app.reveal_deadline].into_iter().flatten() {
        *at = at.checked_sub(ahead).unwrap_or(*at);
    }
    app.last_reveal = app.last_reveal.and_then(|at| at.checked_sub(ahead));
    let _ = app.update(Message::Wake(Duration::ZERO));
}
#[test]
fn notification_rules_hold_back_low_and_quiet_ones_until_the_way_is_clear() {
    let (mut app, mut snapshot) = revealing();
    // Low urgency is listed but never shown, and never waits.
    let mut low = note(1, "Sync", "", "Synced", "");
    low.low = true;
    notify(&mut app, low);
    assert!(app.popup.is_none() && app.note(1).is_some() && app.pending.is_empty());
    // Fullscreen or locked: notifications wait, in order.
    snapshot.quiet = Some(true);
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    notify(&mut app, note(2, "Mail", "", "First", ""));
    notify(&mut app, note(3, "Chat", "", "Second", ""));
    assert!(app.popup.is_none());
    assert_eq!(app.pending, vec![2, 3]);
    snapshot.quiet = Some(false);
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    assert!(app.pending_at.is_some(), "the way clearing asks for them");
    wake(&mut app, Duration::ZERO);
    assert!(app.popup.is_some());
    assert_eq!(app.kind, Kind::Notification(2), "oldest first");
    assert_eq!(app.pending, vec![3]);
    // When that reveal ends, the next follows in place.
    wake(&mut app, NOTE_REVEAL);
    assert!(app.popup.is_some());
    assert_eq!(app.kind, Kind::Notification(3));
    assert!(app.pending.is_empty());
    wake(&mut app, NOTE_REVEAL);
    if let Some(id) = app.popup {
        let _ = app.update(Message::PopupGone(id));
    }
    assert!(app.popup.is_none());
    // Arriving while the island is open: shown after it closes.
    let _ = app.update(Message::Hold);
    notify(&mut app, note(4, "Mail", "", "While open", ""));
    assert_eq!(app.pending, vec![4]);
    close(&mut app);
    assert!(app.pending_at.is_some());
    wake(&mut app, PENDING_PAUSE + NOTE_GAP);
    assert_eq!(app.kind, Kind::Notification(4));
    assert!(app.popup.is_some() && app.reveal_deadline.is_some());
    close(&mut app);
    // Opening the island by hand counts as seeing what waited.
    snapshot.quiet = Some(true);
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    notify(&mut app, note(5, "Mail", "", "Seen", ""));
    let _ = app.update(Message::Hold);
    assert!(app.pending.is_empty());
}
#[test]
fn notification_rules_summarise_more_than_three_and_honour_do_not_disturb() {
    use cosmic::iced::Size;
    let (mut app, mut snapshot) = revealing();
    snapshot.quiet = Some(true);
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    for (id, app_name) in [(1, "Mail"), (2, "Chat"), (3, "Mail"), (4, "Files")] {
        notify(&mut app, note(id, app_name, "", "Waiting", ""));
    }
    snapshot.quiet = Some(false);
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    wake(&mut app, Duration::ZERO);
    assert_eq!(app.summary(), Some(4));
    assert!(app.pending.is_empty());
    let content = app.content();
    assert_eq!(content.title, "4 new notifications");
    assert_eq!(content.meta, "Files, Mail and 1 more");
    let frame = app.frame();
    let mut ui = crate::native_test::Native::new(Size::new(frame.popup_width(), frame.popup_height()));
    app.motion.retarget(1., false, Instant::now());
    for id in ["activity-note-all", "activity-note-clear"] {
        let b = ui.bounds(app.capsule(true), id);
        assert!(b.x >= 0. && b.x + b.width <= frame.popup_width(), "{id}: {b:?}");
    }
    assert!(ui.try_bounds(app.capsule(true), "activity-note-dismiss").is_none());
    // Its notifications are not listed again beside it, so the title fits.
    assert!(
        ui.try_bounds(app.capsule(true), "activity-others")
            .is_none()
    );
    assert!(
        ui.text_bounds(app.capsule(true), "4 new notifications")
            .width
            > 0.
    );
    assert!(matches!(
        click(&mut ui, &app, "activity-note-all").as_slice(),
        [Message::ShowNotes]
    ));
    assert!(matches!(
        click(&mut ui, &app, "activity-title").as_slice(),
        [Message::ShowNotes]
    ));
    // The reveal's popup is too small for the rows: it reopens in hand.
    let revealed = app.popup.unwrap();
    let _ = app.update(Message::ShowNotes);
    assert_eq!(app.promote_popup, Some(revealed));
    assert!(app.held && app.list && app.summary().is_none() && app.reveal_deadline.is_none());
    let _ = app.update(Message::PopupGone(revealed));
    assert!(app.popup.is_some_and(|id| id != revealed));
    assert!(app.listing() && app.held);
    assert_eq!(app.popup_extra, app.list_extra());
    app.motion.retarget(1., false, Instant::now());
    let mut tall =
        crate::native_test::Native::new(Size::new(frame.popup_width(), app.popup_height()));
    assert!(tall.text_bounds(app.capsule(true), "4 notifications").width > 0.);
    // Both from Mail read as one group.
    for id in ["activity-note-row-4", "activity-note-row-2", "activity-note-group-Mail"] {
        assert!(tall.try_bounds(app.capsule(true), id).is_some(), "{id}");
    }
    close(&mut app);
    assert!(app.batch.is_empty() && !app.list);
    // A burst during a reveal also reads as one summary.
    wake(&mut app, NOTE_GAP);
    notify(&mut app, note(5, "Chat", "", "One", ""));
    assert!(app.popup.is_some() && app.summary().is_none());
    for id in 6..=8 {
        notify(&mut app, note(id, "Chat", "", "More", ""));
    }
    assert_eq!(app.summary(), Some(4));
    // A critical one is never folded into the count.
    let mut alarm = note(10, "Power", "", "Battery critical", "");
    alarm.urgent = true;
    notify(&mut app, alarm);
    assert!(app.summary().is_none());
    assert_eq!(app.showing_critical(), Some(10));
    let _ = app.update(Message::NoteDismiss(10));
    close(&mut app);
    // Do Not Disturb: ordinary notifications neither show nor wait.
    snapshot.dnd = true;
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    wake(&mut app, NOTE_GAP);
    notify(&mut app, note(9, "Mail", "", "Hushed", ""));
    assert!(app.popup.is_none() && app.pending.is_empty() && app.note(9).is_some());
    // Calendar and system reveals stay quiet too, past any cooldown.
    let meeting = |key: &str, now_ms: i64| bridge::Calendar {
        key: key.into(),
        title: "Review".into(),
        starts_at_ms: now_ms + 120_000,
        ends_at_ms: now_ms + 900_000,
        all_day: false,
        join: None,
        color: None,
    };
    app.last_reveal = None;
    snapshot.calendar = Some(meeting("soon", app.now_ms));
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    assert!(app.popup.is_none());
    // The same news with Do Not Disturb off does reveal.
    snapshot.dnd = false;
    snapshot.calendar = Some(meeting("later", app.now_ms));
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot)));
    assert!(app.popup.is_some() && app.kind == Kind::Calendar);
}
#[test]
fn critical_notifications_stay_until_someone_is_there() {
    let (mut app, mut snapshot) = revealing();
    snapshot.dnd = true;
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    let mut alarm = note(1, "Power", "", "Battery critical", "Plug in now");
    alarm.urgent = true;
    notify(&mut app, alarm);
    assert!(app.popup.is_some(), "critical gets through Do Not Disturb");
    assert_eq!(app.showing_critical(), Some(1));
    // Time alone does not take it away, and ordinary news does not cover it.
    wake(&mut app, NOTE_REVEAL * 3);
    assert!(app.popup.is_some() && app.reveal_deadline.is_some());
    snapshot.dnd = false;
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    notify(&mut app, note(2, "Chat", "", "Lunch?", ""));
    assert_eq!(app.kind, Kind::Notification(1));
    assert_eq!(app.pending, vec![2]);
    // A second critical one shows; the first waits rather than vanishing.
    let mut second = note(3, "Disk", "", "Disk almost full", "");
    second.urgent = true;
    notify(&mut app, second);
    assert_eq!(app.showing_critical(), Some(3));
    assert_eq!(app.pending, vec![2, 1]);
    app.pending.retain(|p| *p == 2);
    let _ = app.update(Message::Notes(notifications::Event::Closed(3)));
    let _ = app.update(Message::Select(Kind::Notification(1)));
    app.reveal_deadline = Some(Instant::now() + NOTE_REVEAL);
    assert_eq!(app.showing_critical(), Some(1));
    // Locking cuts it short; it comes back first after unlocking.
    snapshot.quiet = Some(true);
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    if let Some(id) = app.popup {
        let _ = app.update(Message::Frame(Instant::now() + Duration::from_secs(5)));
        if app.popup == Some(id) {
            let _ = app.update(Message::PopupGone(id));
        }
    }
    assert!(app.popup.is_none());
    assert_eq!(app.pending, vec![2, 1]);
    snapshot.quiet = Some(false);
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    wake(&mut app, PENDING_PAUSE + NOTE_GAP);
    assert_eq!(app.kind, Kind::Notification(1), "critical goes first");
    assert_eq!(app.pending, vec![2]);
    // Pointing at it is someone being there: it then closes like any card.
    let _ = app.update(Message::Enter(true));
    assert!(app.reveal_deadline.is_none());
    let _ = app.update(Message::Leave(true));
    assert!(app.leave_deadline.is_some());
}
#[test]
fn do_not_disturb_switches_from_the_island_and_shows_a_moon() {
    use cosmic::iced::Size;
    let (mut app, snapshot) = revealing();
    app.kind = Kind::Idle;
    let frame = app.frame();
    let mut ui = crate::native_test::Native::new(Size::new(frame.popup_width(), frame.popup_height()));
    app.popup = Some(window::Id::unique());
    app.motion.retarget(1., false, Instant::now());
    // Open and idle: the switch sits beside Activity settings, both in the card.
    for id in ["activity-dnd", "activity-preferences"] {
        let b = ui.bounds(app.capsule(true), id);
        assert!(b.x >= 0. && b.x + b.width <= frame.popup_width(), "{id}: {b:?}");
    }
    assert!(ui.try_bounds(app.capsule(true), "activity-dnd-on").is_none());
    assert!(matches!(
        click(&mut ui, &app, "activity-dnd").as_slice(),
        [Message::Dnd(true)]
    ));
    let _ = app.update(Message::Dnd(true));
    assert!(app.snapshot.dnd);
    // A snapshot from before the desktop saw the change does not undo it.
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    assert!(app.snapshot.dnd);
    let mut seen = snapshot.clone();
    seen.dnd = true;
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(seen)));
    assert!(app.dnd_wish.is_none(), "settled once the desktop agrees");
    // Closed: a moon says notifications are held back.
    app.motion.retarget(0., false, Instant::now());
    let moon = ui.bounds(app.capsule(true), "activity-dnd-on");
    assert!(moon.x + moon.width <= (frame.popup_width() + app.slot_width()) / 2.);
    // The activity list has the switch too, and turns it off.
    app.motion.retarget(1., false, Instant::now());
    app.chooser = true;
    assert!(matches!(
        click(&mut ui, &app, "activity-choice-dnd").as_slice(),
        [Message::Dnd(false)]
    ));
    assert!(ui.duplicate_ids(app.capsule(true)).is_empty());
}
/// Activity settings opens the Activity island page wherever it shows: the
/// idle card, its glyph beside the shelf and the camera card.
#[test]
fn activity_settings_opens_the_island_page() {
    use cosmic::iced::Size;
    let dir = shelf_fixture("settings-page");
    type Setup = fn(&mut Applet, &std::path::Path);
    let cases: &[(&str, &str, Setup)] = &[
        ("idle", "activity-preferences", |app, _| {
            app.kind = Kind::Idle
        }),
        ("standard bar with a shelf", "activity-preferences", |app, dir| {
            app.supported = true;
            app.panel_frame = host::Frame {
                height: 32.,
                padding: 4.,
                radius: 8.,
                attached: true,
                opacity: 0.85,
            };
            app.snapshot.preferences.shelf = true;
            shelve(app, dir, false);
            app.kind = Kind::Idle;
        }),
        ("camera", "activity-system-settings", |app, _| {
            system_card(app, system::Source::Camera, "Camera on", "Video call", "")
        }),
    ];
    for (name, id, setup) in cases {
        let mut app = app();
        setup(&mut app, &dir);
        app.popup = Some(window::Id::unique());
        app.motion.retarget(1., false, Instant::now());
        let frame = app.frame();
        let mut ui =
            crate::native_test::Native::new(Size::new(frame.popup_width(), app.popup_height()));
        assert!(
            matches!(
                click(&mut ui, &app, id).as_slice(),
                [Message::Settings(SETTINGS_PAGE)]
            ),
            "{name}"
        );
    }
    assert_eq!(SETTINGS_PAGE, "activity-island");
    let _ = std::fs::remove_dir_all(dir);
}
fn activity(source: system::Source, title: &str, detail: &str, expires_ms: Option<i64>) -> system::Activity {
    system::Activity {
        source,
        title: title.into(),
        detail: detail.into(),
        cue: String::new(),
        progress: None,
        urgent: false,
        announce: true,
        expires_ms,
    }
}
#[test]
fn privacy_dots_show_a_camera_or_microphone_on_beside_the_title() {
    use cosmic::iced::Size;
    let mut app = app();
    app.snapshot.music = Some(music());
    app.snapshot.system = vec![
        activity(system::Source::Camera, "Camera in use", "zoom", None),
        activity(system::Source::Microphone, "Microphone in use", "zoom", None),
    ];
    app.kind = Kind::Music;
    let frame = app.frame();
    let mut ui = crate::native_test::Native::new(Size::new(frame.popup_width(), frame.popup_height()));
    app.popup = Some(window::Id::unique());
    for p in [0., 1.] {
        app.motion.retarget(p, false, Instant::now());
        let title = ui.bounds(app.capsule(true), "activity-title");
        for id in ["activity-privacy-camera", "activity-privacy-microphone"] {
            let dot = ui.bounds(app.capsule(true), id);
            assert!(dot.width > 0. && dot.width <= DOT + 0.5, "{id}: {dot:?}");
            assert!(dot.x >= title.x && dot.x + dot.width <= title.x + title.width, "{id} sits in the title row");
        }
        assert!(ui.duplicate_ids(app.capsule(true)).is_empty());
        // Each shows once: as its dot, never also as an icon beside it.
        for source in [system::Source::Camera, system::Source::Microphone] {
            let id = format!("activity-other-{}", Kind::System(source).id());
            assert!(ui.try_bounds(app.capsule(true), &id).is_none(), "{id}");
        }
    }
    // The dot opens its card.
    assert!(matches!(
        click(&mut ui, &app, "activity-privacy-microphone-open").as_slice(),
        [Message::Select(Kind::System(system::Source::Microphone))]
    ));
    // Neither takes the island over, and its own card needs no dot.
    assert_eq!(app.automatic_kind(), Kind::Music);
    app.kind = Kind::System(system::Source::Camera);
    assert!(ui.try_bounds(app.capsule(true), "activity-privacy-camera").is_none());
    assert!(ui.try_bounds(app.capsule(true), "activity-privacy-microphone").is_some());
    // Each follows its own switch.
    app.snapshot.preferences.camera = false;
    app.kind = Kind::Music;
    assert!(ui.try_bounds(app.capsule(true), "activity-privacy-camera").is_none());
    assert!(!app.eligible_kinds().contains(&Kind::System(system::Source::Camera)));
}
#[test]
fn bluetooth_connections_reveal_briefly_and_follow_their_switch() {
    use cosmic::iced::Size;
    let (mut app, mut snapshot) = revealing();
    let mut buds = activity(system::Source::Bluetooth, "Buds", "Connected", Some(app.now_ms + 4000));
    buds.cue = "70%".into();
    snapshot.system = vec![buds];
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    assert!(app.popup.is_some() && app.reveal_deadline.is_some());
    assert_eq!(app.kind, Kind::System(system::Source::Bluetooth));
    let content = app.content();
    assert_eq!((content.title.as_str(), content.meta.as_str(), content.cue.as_str()), ("Buds", "Connected", "70%"));
    let frame = app.frame();
    let mut ui = crate::native_test::Native::new(Size::new(frame.popup_width(), frame.popup_height()));
    app.motion.retarget(1., false, Instant::now());
    assert!(ui.text_bounds(app.capsule(true), "Bluetooth settings").width > 0.);
    assert!(matches!(
        click(&mut ui, &app, "activity-system-settings").as_slice(),
        [Message::SystemSettings(system::Source::Bluetooth)]
    ));
    close(&mut app);
    snapshot.preferences.bluetooth = false;
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot)));
    assert!(app.system_activity(system::Source::Bluetooth).is_none());
}
#[test]
fn pointer_middle_plays_right_raises_or_dismisses_and_swipes_send_reveals_away() {
    use cosmic::iced::{Event, Size, mouse};
    let (mut app, mut snapshot) = revealing();
    snapshot.music = Some(music());
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    let (tx, mut rx) = tokio::sync::mpsc::channel(8);
    app.commands = Some(tx);
    let frame = app.frame();
    let mut ui = crate::native_test::Native::new(Size::new(frame.popup_width(), frame.popup_height()));
    let press = |ui: &mut crate::native_test::Native, app: &Applet, button| {
        let at = ui.bounds(app.capsule(true), "activity-title").center();
        ui.event(app.capsule(true), Event::Mouse(mouse::Event::ButtonPressed(button)), at).0
    };
    // Resting or opened by hand: middle plays or pauses, right raises the player.
    app.kind = Kind::Music;
    app.popup = Some(window::Id::unique());
    app.motion.retarget(1., false, Instant::now());
    assert!(press(&mut ui, &app, mouse::Button::Middle).iter().any(|m| matches!(m, Message::Middle)));
    let _ = app.update(Message::Middle);
    assert!(matches!(rx.try_recv(), Ok(Command::Pause { key }) if key == "track-1"));
    assert!(press(&mut ui, &app, mouse::Button::Right).iter().any(|m| matches!(m, Message::Secondary)));
    let _ = app.update(Message::Secondary);
    assert!(matches!(rx.try_recv(), Ok(Command::Raise { key }) if key == "track-1"));
    // A wheel scrolls nothing away, and swipes leave a card opened by hand.
    let scroll = |ui: &mut crate::native_test::Native, app: &Applet, delta| {
        let at = ui.bounds(app.capsule(true), "activity-title").center();
        ui.event(app.capsule(true), Event::Mouse(mouse::Event::WheelScrolled { delta }), at).0
    };
    let swiped = |messages: Vec<Message>| messages.iter().any(|m| matches!(m, Message::Swipe));
    assert!(!swiped(scroll(&mut ui, &app, mouse::ScrollDelta::Lines { x: 0., y: 3. })));
    let _ = app.update(Message::Swipe);
    assert_eq!(app.motion.target(), 1.);
    close(&mut app);
    // A reveal: right-click sends it away even after the pointer reached it.
    notify(&mut app, note(1, "Mail", "", "Hello", ""));
    assert!(app.revealed && app.popup.is_some());
    let _ = app.update(Message::Enter(true));
    assert!(app.reveal_deadline.is_none() && app.revealed);
    let _ = app.update(Message::Secondary);
    assert_eq!(app.motion.target(), 0.);
    assert!(app.hover_block.is_some(), "the resting pointer does not reopen it");
    assert!(rx.try_recv().is_err(), "dismissing raises nothing");
    close(&mut app);
    assert!(!app.revealed);
    // A touchpad swipe, either way, past a small travel.
    app.hover_block = None;
    wake(&mut app, NOTE_GAP);
    notify(&mut app, note(2, "Mail", "", "Again", ""));
    app.motion.retarget(1., false, Instant::now());
    assert!(!swiped(scroll(&mut ui, &app, mouse::ScrollDelta::Pixels { x: 0., y: -12. })));
    assert!(swiped(scroll(&mut ui, &app, mouse::ScrollDelta::Pixels { x: 0., y: -36. })));
    assert!(!swiped(scroll(&mut ui, &app, mouse::ScrollDelta::Pixels { x: 0., y: -60. })), "once per gesture");
    let _ = app.update(Message::Swipe);
    assert_eq!(app.motion.target(), 0.);
    // Middle-click without a player does nothing.
    close(&mut app);
    snapshot.music = None;
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot)));
    let _ = app.update(Message::Middle);
    assert!(rx.try_recv().is_err());
}
/// Pictures of the Do Not Disturb, privacy, summary, critical and Bluetooth
/// states, written only when evidence is asked for.
#[test]
fn tier_one_states_render_for_review() {
    use cosmic::applet::cosmic_panel_config::CosmicPanelBackground;
    use cosmic::iced::Size;
    let Some(root) = std::env::var_os("HALCYON_ACTIVITY_EVIDENCE").map(std::path::PathBuf::from)
    else {
        return;
    };
    let scale = 2f32;
    type Setup = fn(&mut Applet);
    let states: [(&str, f32, Setup); 7] = [
        ("closed-moon-and-dots", 0., |app| {
            app.snapshot.music = Some(music());
            app.snapshot.dnd = true;
            app.snapshot.system = vec![
                activity(system::Source::Camera, "Camera in use", "zoom", None),
                activity(system::Source::Microphone, "Microphone in use", "zoom", None),
            ];
            app.kind = Kind::Music;
        }),
        ("open-dots", 1., |app| {
            app.snapshot.music = Some(music());
            app.snapshot.system = vec![
                activity(system::Source::Camera, "Camera in use", "zoom", None),
                activity(system::Source::Microphone, "Microphone in use", "zoom", None),
            ];
            app.kind = Kind::Music;
        }),
        ("open-idle-dnd-off", 1., |app| app.kind = Kind::Idle),
        ("open-idle-dnd-on", 1., |app| {
            app.snapshot.dnd = true;
            app.kind = Kind::Idle;
        }),
        ("chooser-dnd", 1., |app| {
            app.snapshot.music = Some(music());
            app.kind = Kind::Music;
            app.chooser = true;
        }),
        ("summary", 1., |app| {
            for (id, name, icon) in [
                (1, "Mail", "mail-mark-read-symbolic"),
                (2, "Chat", "user-available-symbolic"),
                (3, "Mail", "mail-mark-read-symbolic"),
                (4, "Files", "folder-symbolic"),
                (5, "Calendar", "x-office-calendar-symbolic"),
            ] {
                notify(app, note(id, name, icon, "Waiting", ""));
            }
            app.kind = Kind::Notification(5);
            app.batch = vec![1, 2, 3, 4, 5];
        }),
        ("critical", 1., |app| {
            let mut battery = note(
                9,
                "Power",
                "battery-caution-symbolic",
                "Battery critically low",
                "5% left. Plug in now or the computer will suspend.",
            );
            battery.urgent = true;
            notify(app, battery);
            app.kind = Kind::Notification(9);
        }),
    ];
    for (theme_name, theme, background, wall) in [
        ("dark", cosmic::Theme::dark(), CosmicPanelBackground::Dark, ([46., 58., 74.], [96., 84., 110.])),
        ("light", cosmic::Theme::light(), CosmicPanelBackground::Light, ([214., 196., 170.], [168., 186., 204.])),
    ] {
        let mut shots: Vec<(&str, f32, Setup)> = states.to_vec();
        shots.push(("bluetooth", 1., |app| {
            let mut buds =
                activity(system::Source::Bluetooth, "Buds", "Connected", Some(app.now_ms + 4000));
            buds.cue = "70%".into();
            app.snapshot.system = vec![buds];
            app.kind = Kind::System(system::Source::Bluetooth);
        }));
        for (name, p, setup) in shots {
            let mut app = app();
            let _ = app.update(Message::Notes(notifications::Event::Ready(true)));
            setup(&mut app);
            app.core.applet.background = background.clone();
            let frame = app.frame();
            let mut ui =
                crate::native_test::Native::new(Size::new(frame.popup_width(), frame.popup_height()));
            app.popup = Some(window::Id::unique());
            app.motion.retarget(p, false, Instant::now());
            assert!(ui.duplicate_ids(app.capsule(true)).is_empty(), "{name}");
            let pixels = ui.render_scaled(app.capsule(true), &theme, scale as f64);
            save_scene(
                &root.join(format!("tier1-{name}-{theme_name}.png")),
                &pixels,
                ((frame.popup_width() * scale) as usize, (frame.popup_height() * scale) as usize),
                &frame,
                app.palette().surface,
                wall,
                scale,
            );
        }
    }
}

fn right_click(ui: &mut crate::native_test::Native, app: &Applet, id: &str) -> Vec<Message> {
    use cosmic::iced::{Event, mouse};
    let at = ui.bounds(app.capsule(true), id).center();
    ui.event(
        app.capsule(true),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)),
        at,
    )
    .0
}
fn slack(id: u32, title: &str, body: &str) -> notifications::Note {
    let mut n = note(id, "Slack", "user-available-symbolic", title, body);
    n.entry = "com.slack.Slack".into();
    n
}
/// Files once, Slack four times with one reply action, then an urgent Slack.
fn grouped() -> Applet {
    let mut app = app();
    app.snapshot.music = Some(music());
    let _ = app.update(Message::Notes(notifications::Event::Ready(true)));
    notify(&mut app, note(1, "Files", "folder-symbolic", "Copy finished", "3 files"));
    notify(&mut app, slack(2, "Ana", "Standup moved"));
    let mut reply = slack(3, "Build", "Deploy is green");
    reply.actions = vec![("reply".into(), "Reply".into())];
    notify(&mut app, reply);
    notify(&mut app, slack(4, "Lee", "Lunch?"));
    notify(&mut app, slack(5, "Ana", "Running late"));
    let mut urgent = slack(6, "Incident", "Payments are down");
    urgent.urgent = true;
    notify(&mut app, urgent);
    app.now_ms = app.notes[0].at_ms;
    app
}
const SLACK: &str = "com.slack.Slack";
/// Reopens a popup that asked to grow, as the shell does.
fn regrow(app: &mut Applet) -> crate::native_test::Native {
    if let Some(id) = app.promote_popup {
        let _ = app.update(Message::PopupGone(id));
    }
    app.motion.retarget(1., false, Instant::now());
    // Finish the independent content-height transition before clicking
    // rows that were below the previous card's visible edge.
    let _ = app.update(Message::Frame(Instant::now() + Duration::from_secs(1)));
    crate::native_test::Native::new(cosmic::iced::Size::new(
        app.popup_width(),
        app.popup_height(),
    ))
}
#[test]
fn notification_groups_gather_an_app_and_keep_urgent_ones_on_top() {
    let mut app = grouped();
    assert_eq!(
        app.lines(),
        vec![
            inbox::Line::Note(6),
            inbox::Line::Group(SLACK.into(), vec![5, 4, 3, 2]),
            inbox::Line::Note(1),
        ]
    );
    // Closed, the pill counts the app's notifications.
    app.kind = Kind::Notification(5);
    app.popup = Some(window::Id::unique());
    app.motion.retarget(0., false, Instant::now());
    let mut ui = crate::native_test::Native::new(cosmic::iced::Size::new(
        app.frame().popup_width(),
        app.frame().popup_height(),
    ));
    let text = ui.all_text(app.capsule(true));
    assert!(text.iter().any(|t| t == "Slack · 4"), "{text:?}");
    app.popup = None;
    app.kind = Kind::Notification(6);
    let mut ui = open_list(&mut app);
    assert!(app.listing());
    assert!(ui.duplicate_ids(app.capsule(true)).is_empty());
    assert!(ui.text_bounds(app.capsule(true), "6 notifications").width > 0.);
    let text = ui.all_text(app.capsule(true));
    // The group names the app with its count beside it, and the newest
    // message beneath.
    for line in ["Slack", "4", "Ana · Running late", "Incident"] {
        assert!(text.iter().any(|t| t == line), "{line}: {text:?}");
    }
    assert!(!text.iter().any(|t| t.contains(" new")), "{text:?}");
    // Urgent on top, the group, then the single row; members stay folded.
    let group = format!("activity-note-group-{SLACK}");
    let urgent = ui.bounds(app.capsule(true), "activity-note-row-6");
    let head = ui.bounds(app.capsule(true), &group);
    let files = ui.bounds(app.capsule(true), "activity-note-row-1");
    assert!(urgent.y < head.y && head.y < files.y);
    for id in 2..=5 {
        assert!(ui.try_bounds(app.capsule(true), &format!("activity-note-row-{id}")).is_none());
    }
    assert!(!text.iter().any(|t| t.starts_with("and ")), "{text:?}");
    // Opening the group lists its notifications in place, newest first.
    assert!(matches!(
        click(&mut ui, &app, &group).as_slice(),
        [Message::GroupToggle(key)] if key == SLACK
    ));
    let _ = app.update(Message::GroupToggle(SLACK.into()));
    assert_eq!(app.open_group.as_deref(), Some(SLACK));
    assert!(app.promote_popup.is_none(), "the list keeps its grab");
    let mut ui = regrow(&mut app);
    assert!(app.popup.is_some() && app.listing());
    assert_eq!(app.popup_extra, app.list_extra());
    let height = app.popup_height();
    let mut last = ui.bounds(app.capsule(true), &group).y;
    for id in [5, 4, 3, 2] {
        let row = ui.bounds(app.capsule(true), &format!("activity-note-row-{id}"));
        assert!(row.y > last && row.y + row.height <= height, "member {id}: {row:?}");
        // Members carry no More of their own; the group does.
        hover(&mut app, inbox::RowId::Note(id));
        assert!(ui.try_bounds(app.capsule(true), &format!("activity-note-row-more-{id}")).is_none());
        let dismiss = ui.bounds(app.capsule(true), &format!("activity-note-row-dismiss-{id}"));
        assert!(
            dismiss.y >= row.y && dismiss.center_y() < row.y + 14.,
            "member {id}: {dismiss:?}"
        );
        last = row.y;
    }
    let files = ui.bounds(app.capsule(true), "activity-note-row-1");
    assert!(files.y > last && files.y + files.height <= height);
    assert!(matches!(
        click(&mut ui, &app, "activity-note-row-action-3-0").as_slice(),
        [Message::NoteAction(3, key)] if key == "reply"
    ));
    hover(&mut app, inbox::RowId::Note(4));
    assert!(matches!(
        click(&mut ui, &app, "activity-note-row-dismiss-4").as_slice(),
        [Message::NoteDismiss(4)]
    ));
    // One group at a time.
    notify(&mut app, note(7, "Mail", "", "First", ""));
    notify(&mut app, note(8, "Mail", "", "Second", ""));
    let _ = app.update(Message::GroupToggle("Mail".into()));
    assert_eq!(app.open_group.as_deref(), Some("Mail"));
    let _ = app.update(Message::GroupToggle("Mail".into()));
    assert!(app.open_group.is_none());
    // The group's dismiss clears the group; the urgent one stays.
    let mut ui = regrow(&mut app);
    hover(&mut app, inbox::RowId::Group(SLACK.into()));
    assert!(matches!(
        click(&mut ui, &app, &format!("activity-note-group-dismiss-{SLACK}")).as_slice(),
        [Message::GroupDismiss(key)] if key == SLACK
    ));
    let _ = app.update(Message::GroupDismiss(SLACK.into()));
    let left: Vec<u32> = app.notes.iter().map(|n| n.id).collect();
    assert_eq!(left, vec![8, 7, 6, 1]);
    let recent: Vec<u32> = app.recent.iter().map(|r| r.note.id).collect();
    assert_eq!(recent, vec![5, 4, 3, 2], "Recent, newest first");
    assert!(app.recent.iter().all(|r| !r.alive));
    assert!(app.listing());
    // A single notification from an app is a plain row.
    let _ = app.update(Message::NoteDismiss(8));
    assert!(!app.lines().iter().any(|l| matches!(l, inbox::Line::Group(..))));
    // Right-click on a row opens its app's rules and raises nothing.
    let (tx, mut rx) = tokio::sync::mpsc::channel(8);
    app.commands = Some(tx);
    let mut ui = regrow(&mut app);
    for message in right_click(&mut ui, &app, "activity-note-row-7") {
        let _ = app.update(message);
    }
    assert_eq!(app.menu.as_ref().map(|m| m.app.as_str()), Some("Mail"));
    assert!(rx.try_recv().is_err(), "the player stays where it is");
}
#[test]
fn recent_keeps_twenty_in_memory_and_opens_what_it_can() {
    let mut app = app();
    let _ = app.update(Message::Notes(notifications::Event::Ready(true)));
    for id in 1..=25 {
        notify(&mut app, note(id, &format!("App {id}"), "", &format!("Note {id}"), ""));
        let _ = app.update(Message::NoteDismiss(id));
    }
    assert_eq!(app.recent.len(), inbox::RECENT);
    assert_eq!(app.recent[0].note.id, 25);
    assert_eq!(app.recent[inbox::RECENT - 1].note.id, 6);
    // The same id comes back once, at the top.
    notify(&mut app, note(10, "App 10", "", "Again", ""));
    assert!(app.recent.iter().all(|r| r.note.id != 10), "live again, not recent");
    let _ = app.update(Message::NoteDismiss(10));
    assert_eq!(app.recent.iter().filter(|r| r.note.id == 10).count(), 1);
    assert_eq!(app.recent[0].note.id, 10);
    // Closed by the app: gone from the server. Timed out: still there.
    notify(&mut app, note(40, "Mail", "", "Closed", ""));
    notify(&mut app, note(41, "Mail", "", "Timed out", ""));
    let _ = app.update(Message::Notes(notifications::Event::Closed(40)));
    let _ = app.update(Message::Notes(notifications::Event::Expired(41)));
    assert!(app.notes.is_empty());
    let alive = |app: &Applet, id| app.recent.iter().find(|r| r.note.id == id).map(|r| r.alive);
    assert_eq!(alive(&app, 40), Some(false));
    assert_eq!(alive(&app, 41), Some(true));
    // Its own timeout moves a notification to Recent without polling.
    let mut timed = note(42, "Mail", "", "Short lived", "");
    timed.timeout_ms = 5_000;
    notify(&mut app, timed);
    assert!(app.expiry_at.is_some(), "one deadline for the soonest timeout");
    app.notes[0].at_ms -= 6_000;
    app.expiry_at = Some(Instant::now());
    let _ = app.update(Message::Wake(Duration::ZERO));
    assert!(app.note(42).is_none() && alive(&app, 42) == Some(true));
    assert!(app.expiry_at.is_none());
    // With nothing live, the island still reaches Recent.
    let mut ui = crate::native_test::Native::new(cosmic::iced::Size::new(
        app.frame().popup_width(),
        app.frame().popup_height(),
    ));
    app.popup = Some(window::Id::unique());
    app.snapshot.preferences.shelf = false;
    app.motion.retarget(1., false, Instant::now());
    let shown = ui.bounds(app.capsule(true), "activity-recent-show");
    assert!(shown.width > 0.);
    app.popup = None;
    let _ = app.update(Message::ShowRecent);
    assert!(app.listing() && app.recent_open && app.notes.is_empty());
    let mut ui = regrow(&mut app);
    assert!(ui.text_bounds(app.capsule(true), "Recent").width > 0.);
    assert!(ui.text_bounds(app.capsule(true), "Recent · 20").width > 0.);
    assert!(ui.try_bounds(app.capsule(true), "activity-note-clear").is_none());
    // Alive and openable: a button. Gone, with no app known: plain text.
    assert!(ui.try_bounds(app.capsule(true), "activity-recent-row-42").is_some());
    assert!(ui.try_bounds(app.capsule(true), "activity-recent-row-40").is_none());
    assert!(ui.all_text(app.capsule(true)).iter().any(|t| t == "Closed"));
    assert!(matches!(
        click(&mut ui, &app, "activity-recent-row-42").as_slice(),
        [Message::RecentOpen(42)]
    ));
    let _ = app.update(Message::RecentOpen(42));
    assert_eq!(alive(&app, 42), Some(false), "opened once, it is gone");
    let _ = app.update(Message::RecentOpen(40));
    // Clear empties it and closes an island with nothing else.
    let _ = app.update(Message::ShowRecent);
    let mut ui = regrow(&mut app);
    assert!(matches!(
        click(&mut ui, &app, "activity-recent-clear").as_slice(),
        [Message::RecentClear]
    ));
    let _ = app.update(Message::RecentClear);
    assert!(app.recent.is_empty() && app.motion.target() == 0.);
    // Turning notifications off forgets it.
    notify(&mut app, note(50, "Mail", "", "Kept", ""));
    let _ = app.update(Message::NoteDismiss(50));
    let mut snapshot = app.snapshot.clone();
    snapshot.preferences.notifications = false;
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot)));
    assert!(app.recent.is_empty());
}
#[test]
fn recent_and_notification_content_never_leave_memory() {
    let mut app = grouped();
    let (tx, mut rx) = tokio::sync::mpsc::channel(32);
    app.commands = Some(tx);
    let _ = app.update(Message::NotesClear);
    assert_eq!(app.recent.len(), 6);
    let _ = open_list(&mut app);
    let _ = app.update(Message::RecentToggle);
    let _ = app.update(Message::NoteMenu(5));
    let _ = app.update(Message::NoteRule(Some(preferences::AppRule::ListOnly)));
    // The only thing sent for saving is the app's rule: no titles, no bodies.
    let mut sent = Vec::new();
    while let Ok(command) = rx.try_recv() {
        sent.push(command);
    }
    assert!(
        matches!(sent.as_slice(), [Command::NoteRule { app, entry, rule: Some(preferences::AppRule::ListOnly) }]
            if app == "Slack" && entry == SLACK),
        "{sent:?}"
    );
    let saved = serde_json::to_string(&sent).unwrap()
        + &serde_json::to_string(&app.snapshot.preferences).unwrap();
    for secret in ["Running late", "Payments are down", "Copy finished", "Ana"] {
        assert!(!saved.contains(secret), "{secret} in {saved}");
    }
}
#[test]
fn app_rules_mute_always_show_and_list_only() {
    use preferences::AppRule;
    let (mut app, mut snapshot) = revealing();
    // Right-click on a row, a group or the More button offers the rules.
    for id in 1..=3 {
        notify(&mut app, slack(id, &format!("Message {id}"), ""));
        close(&mut app);
    }
    notify(&mut app, note(4, "Files", "folder-symbolic", "Copy finished", ""));
    close(&mut app);
    let mut ui = open_list(&mut app);
    assert!(app.listing());
    let group = format!("activity-note-group-{SLACK}");
    let menu = |pressed: Vec<Message>| {
        pressed.iter().find_map(|m| match m {
            Message::NoteMenu(id) => Some(*id),
            _ => None,
        })
    };
    assert_eq!(menu(right_click(&mut ui, &app, &group)), Some(3));
    assert_eq!(menu(right_click(&mut ui, &app, "activity-note-row-4")), Some(4));
    hover(&mut app, inbox::RowId::Group(SLACK.into()));
    assert!(matches!(
        click(&mut ui, &app, &format!("activity-note-group-more-{SLACK}")).as_slice(),
        [Message::NoteMenu(3)]
    ));
    hover(&mut app, inbox::RowId::Note(4));
    assert!(matches!(
        click(&mut ui, &app, "activity-note-row-more-4").as_slice(),
        [Message::NoteMenu(4)]
    ));
    let _ = app.update(Message::NoteMenu(3));
    let mut ui = regrow(&mut app);
    assert!(ui.duplicate_ids(app.capsule(true)).is_empty());
    let text = ui.all_text(app.capsule(true));
    for line in ["Slack", "Mute this app", "Always show", "List only, don’t pop up", "Default"] {
        assert!(text.iter().any(|t| t == line), "{line}: {text:?}");
    }
    for id in ["activity-rule-back", "activity-rule-mute", "activity-rule-reset"] {
        let b = ui.bounds(app.capsule(true), id);
        assert!(b.y + b.height <= app.popup_height(), "{id}: {b:?}");
    }
    // Escape leaves the menu first, then the island.
    let escape = || Message::Key(keyboard::Key::Named(keyboard::key::Named::Escape));
    let _ = app.update(escape());
    assert!(app.menu.is_none() && app.popup.is_some());
    // Mute: the app's notifications go, and its arrivals only count.
    let _ = app.update(Message::NoteMenu(3));
    assert!(matches!(click(&mut ui, &app, "activity-rule-mute").as_slice(), [Message::NoteRule(Some(AppRule::Mute))]));
    let _ = app.update(Message::NoteRule(Some(AppRule::Mute)));
    assert_eq!(app.snapshot.preferences.rule_for("Slack", SLACK), Some(AppRule::Mute));
    assert!(app.notes.iter().all(|n| n.app != "Slack"));
    assert_eq!(app.muted, 3);
    // The desktop's echo without the rule yet does not undo it.
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    assert_eq!(app.snapshot.preferences.rule_for("Slack", SLACK), Some(AppRule::Mute));
    snapshot.preferences.app_rules = app.snapshot.preferences.app_rules.clone();
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    close(&mut app);
    notify(&mut app, slack(5, "Muted", ""));
    assert!(app.popup.is_none() && app.note(5).is_none() && app.muted == 4);
    let _ = app.update(Message::NoteDismiss(4));
    assert!(app.recent.iter().all(|r| r.note.app != "Slack"));
    let _ = app.update(Message::ShowRecent);
    let ui_text = regrow(&mut app).all_text(app.capsule(true));
    assert!(ui_text.iter().any(|t| t == "4 from muted apps"), "{ui_text:?}");
    close(&mut app);
    // Always show: shown even when the island only lists, but not in
    // Do Not Disturb unless urgent.
    snapshot.preferences.reveals = false;
    preferences_rule(&mut app, &mut snapshot, "Mail", Some(AppRule::Always));
    notify(&mut app, note(6, "Chat", "", "Listed", ""));
    assert!(app.popup.is_none() && app.note(6).is_some());
    notify(&mut app, note(7, "Mail", "", "Shown", ""));
    settle(&mut app);
    assert!(app.popup.is_some() && app.kind == Kind::Notification(7));
    close(&mut app);
    snapshot.dnd = true;
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    notify(&mut app, note(8, "Mail", "", "Quiet", ""));
    settle(&mut app);
    assert!(app.popup.is_none());
    let mut urgent = note(9, "Mail", "", "Loud", "");
    urgent.urgent = true;
    notify(&mut app, urgent);
    settle(&mut app);
    assert!(app.popup.is_some() && app.kind == Kind::Notification(9));
    close(&mut app);
    snapshot.dnd = false;
    // List only: listed, never shown.
    snapshot.preferences.reveals = true;
    preferences_rule(&mut app, &mut snapshot, "Calendar", Some(AppRule::ListOnly));
    notify(&mut app, note(10, "Calendar", "", "Listed only", ""));
    settle(&mut app);
    assert!(app.popup.is_none() && app.note(10).is_some());
    // Reset: back to the default, which shows it.
    preferences_rule(&mut app, &mut snapshot, "Calendar", None);
    assert!(app.snapshot.preferences.rule_for("Calendar", "").is_none());
    notify(&mut app, note(11, "Calendar", "", "Shown again", ""));
    settle(&mut app);
    assert!(app.popup.is_some() && app.kind == Kind::Notification(11));
}
/// Lets the pause after the island closed pass, so what waits shows.
fn settle(app: &mut Applet) {
    if app.popup.is_none() && !app.pending.is_empty() {
        wake(app, PENDING_PAUSE + NOTE_GAP);
    }
}
/// Sets a rule the way the desktop echoes it back.
fn preferences_rule(
    app: &mut Applet,
    snapshot: &mut Snapshot,
    name: &str,
    rule: Option<preferences::AppRule>,
) {
    snapshot.preferences.set_rule(name, "", rule);
    app.rules_wish = None;
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    assert_eq!(app.snapshot.preferences.rule_for(name, ""), rule);
}
#[test]
fn notification_groups_recent_and_rules_render_for_review() {
    use cosmic::applet::cosmic_panel_config::CosmicPanelBackground;
    let root = std::env::var_os("HALCYON_ACTIVITY_EVIDENCE").map(std::path::PathBuf::from);
    let scale = 2f32;
    type Setup = fn(&mut Applet);
    let states: [(&str, Setup); 5] = [
        ("grouped", |_| {}),
        ("group-open", |app| {
            let _ = app.update(Message::GroupToggle(SLACK.into()));
        }),
        ("recent", |app| {
            let _ = app.update(Message::NoteDismiss(1));
            let _ = app.update(Message::Notes(notifications::Event::Closed(6)));
        }),
        ("recent-open", |app| {
            let _ = app.update(Message::NoteDismiss(1));
            let _ = app.update(Message::Notes(notifications::Event::Closed(6)));
            app.muted = 2;
            let _ = app.update(Message::RecentToggle);
        }),
        ("menu", |app| {
            let _ = app.update(Message::NoteMenu(5));
        }),
    ];
    for (theme_name, theme, background, wall) in [
        ("dark", cosmic::Theme::dark(), CosmicPanelBackground::Dark, ([46., 58., 74.], [96., 84., 110.])),
        ("light", cosmic::Theme::light(), CosmicPanelBackground::Light, ([214., 196., 170.], [168., 186., 204.])),
    ] {
        for (name, setup) in states {
            let mut app = grouped();
            app.core.applet.background = background.clone();
            let _ = open_list(&mut app);
            setup(&mut app);
            let mut ui = regrow(&mut app);
            assert!(app.listing(), "{name}");
            assert!(ui.duplicate_ids(app.capsule(true)).is_empty(), "{name}");
            let frame = app.frame();
            let height = app.popup_height();
            let wide = app.popup_width();
            let edge = (wide - WIDTH) / 2.;
            for id in [
                "activity-note-clear",
                "activity-recent-toggle",
                "activity-recent-clear",
                "activity-rule-reset",
            ] {
                if let Some(b) = ui.try_bounds(app.capsule(true), id) {
                    assert!(b.x >= edge - 0.5 && b.x + b.width <= wide - edge + 0.5, "{name}: {id} {b:?}");
                    assert!(b.y + b.height <= height + 0.5, "{name}: {id} {b:?}");
                }
            }
            let pixels = ui.render_scaled(app.capsule(true), &theme, scale as f64);
            let Some(root) = &root else { continue };
            save_scene(
                &root.join(format!("inbox-{name}-{theme_name}.png")),
                &pixels,
                ((wide * scale) as usize, (height * scale) as usize),
                &frame,
                app.palette().surface,
                wall,
                scale,
            );
        }
    }
}

#[test]
fn long_messages_break_after_a_word_onto_a_second_line() {
    let short = inbox::fit_message("Lunch at noon?", 300., 300.);
    assert_eq!(short.first, "Lunch at noon?");
    assert!(short.rest.is_empty() && !short.cut && short.open_lines == 0);
    let fit = inbox::fit_message(MAIL_BODY, 300., 300.);
    assert!(!fit.first.is_empty() && !fit.rest.is_empty(), "{fit:?}");
    assert_eq!(
        format!("{} {}", fit.first, fit.rest),
        MAIL_BODY,
        "nothing lost between the lines"
    );
    assert!(
        MAIL_BODY[fit.first.len()..].starts_with(' '),
        "a whole word ends the line: {fit:?}"
    );
    assert!(fit.cut && fit.open_lines >= 2, "{fit:?}");
    // A first line kept narrower, for a member's age, breaks sooner.
    let narrow = inbox::fit_message(MAIL_BODY, 200., 300.);
    assert!(narrow.first.len() < fit.first.len(), "{narrow:?}");
    // A word too long for the line breaks inside it rather than overflowing.
    let sender = "noreply-apps-scripts-notifications@google.com";
    let long = inbox::fit_message(sender, 120., 300.);
    assert!(
        !long.first.is_empty() && long.first.len() < sender.len(),
        "{long:?}"
    );
    assert_eq!(format!("{}{}", long.first, long.rest), sender);
    // Line breaks and runs of spaces read as one space.
    assert_eq!(
        inbox::fit_message("One\n\ntwo   three", 300., 300.).first,
        "One two three"
    );
    assert_eq!(inbox::fit_message("   ", 300., 300.), inbox::Fit::default());
}
const MAIL_BODY: &str = "Summary of failures for Google Apps Script: Calendar sync. Your script has recently failed to finish successfully. A summary of the failures is shown below.";
/// A mail with a long sender and message, and an app that titles every
/// notification with its own name.
fn wordy() -> Applet {
    let mut app = app();
    let _ = app.update(Message::Notes(notifications::Event::Ready(true)));
    let mut mail = note(
        1,
        "Geary",
        "mail-unread-symbolic",
        "noreply-apps-scripts-notifications@google.com",
        MAIL_BODY,
    );
    mail.actions = vec![
        ("open".into(), "Open".into()),
        ("read".into(), "Mark as read".into()),
    ];
    notify(&mut app, mail);
    for (id, body) in [
        (2, "Agent finished: System Performance baseline"),
        (3, "Agent finished: System Performance tuning, 4 changes"),
        (
            4,
            "Agent finished: System Performance review. 12 files changed and all tests pass, ready for you to look at.",
        ),
    ] {
        notify(&mut app, note(id, "Antigravity", "", "Antigravity", body));
    }
    app.now_ms = app.notes[0].at_ms;
    app
}
#[test]
fn notification_list_gives_messages_two_lines_and_opens_one_in_place() {
    let mut app = wordy();
    let mut ui = open_list(&mut app);
    assert!(app.listing());
    assert!(ui.duplicate_ids(app.capsule(true)).is_empty());
    let text = ui.all_text(app.capsule(true));
    // The group names the app once, with its count, and the newest message.
    assert_eq!(
        text.iter().filter(|t| t.contains("Antigravity")).count(),
        1,
        "{text:?}"
    );
    assert!(text.iter().any(|t| t == "3"), "{text:?}");
    assert!(
        text.iter()
            .any(|t| t.starts_with("Agent finished: System Performance review.")),
        "{text:?}"
    );
    // The mail: its sender, then its message with no app name before it.
    assert!(!text.iter().any(|t| t.contains("Geary")), "{text:?}");
    assert!(
        text.iter()
            .any(|t| MAIL_BODY.starts_with(t.as_str()) && t.len() > 40),
        "{text:?}"
    );
    // Both take two lines of message.
    let group = ui.bounds(app.capsule(true), "activity-note-group-Antigravity");
    let mail = ui.bounds(app.capsule(true), "activity-note-row-1");
    assert!((group.height - 60.).abs() < 0.5, "{group:?}");
    assert!((mail.height - 60.).abs() < 0.5, "{mail:?}");
    assert!(mail.y + mail.height <= app.popup_height(), "{mail:?}");
    // Opened in place: all of the message and the app's own buttons.
    assert!(
        ui.try_bounds(app.capsule(true), "activity-note-row-expand-1")
            .is_none()
    );
    hover(&mut app, inbox::RowId::Note(1));
    assert!(matches!(
        click(&mut ui, &app, "activity-note-row-expand-1").as_slice(),
        [Message::NoteExpand(1)]
    ));
    let _ = app.update(Message::NoteExpand(1));
    assert_eq!(app.expanded, Some(1));
    let mut ui = regrow(&mut app);
    assert_eq!(app.popup_extra, app.list_extra());
    let opened = ui.bounds(app.capsule(true), "activity-note-row-1");
    assert!(opened.height > mail.height + 10., "{opened:?}");
    for id in [
        "activity-note-row-action-1-0",
        "activity-note-row-action-1-1",
    ] {
        let b = ui.bounds(app.capsule(true), id);
        assert!(
            b.y >= opened.y + opened.height && b.y + b.height <= app.popup_height(),
            "{id}: {b:?}"
        );
    }
    let _ = app.update(Message::NoteExpand(1));
    assert!(app.expanded.is_none(), "and folds again");
    // Opened, the group's members say their message, not the app again.
    let _ = app.update(Message::GroupToggle("Antigravity".into()));
    let mut ui = regrow(&mut app);
    let text = ui.all_text(app.capsule(true));
    assert_eq!(
        text.iter().filter(|t| t.contains("Antigravity")).count(),
        1,
        "{text:?}"
    );
    let mut last = ui
        .bounds(app.capsule(true), "activity-note-group-Antigravity")
        .y;
    for id in [4, 3, 2] {
        let row = ui.bounds(app.capsule(true), &format!("activity-note-row-{id}"));
        assert!(
            row.y > last && row.y + row.height <= app.popup_height(),
            "member {id}: {row:?}"
        );
        last = row.y;
    }
    // Closing forgets what was open and where the pointer was.
    hover(&mut app, inbox::RowId::Note(2));
    close(&mut app);
    assert!(app.expanded.is_none() && app.hover_row.is_none() && !app.keyed);
    assert!(app.open_group.is_none());
}
#[test]
fn notification_list_long_messages_render_for_review() {
    use cosmic::applet::cosmic_panel_config::CosmicPanelBackground;
    let root = std::env::var_os("HALCYON_ACTIVITY_EVIDENCE").map(std::path::PathBuf::from);
    let scale = 2f32;
    type Setup = fn(&mut Applet);
    let states: [(&str, Setup); 5] = [
        ("long", |_| {}),
        // The title line at its most crowded: Do Not Disturb and music.
        ("long-busy", |app| {
            app.snapshot.dnd = true;
            app.snapshot.music = Some(music());
        }),
        ("long-hover", |app| hover(app, inbox::RowId::Note(1))),
        ("long-opened", |app| {
            let _ = app.update(Message::NoteExpand(1));
        }),
        ("long-group-open", |app| {
            let _ = app.update(Message::GroupToggle("Antigravity".into()));
        }),
    ];
    for (shape, attached) in [("island", false), ("bar", true)] {
        for (name, setup) in states {
            let mut app = wordy();
            app.core.applet.background = CosmicPanelBackground::Dark;
            app.panel_frame = host::Frame {
                height: 32.,
                padding: 4.,
                radius: 8.,
                attached,
                opacity: 1.,
            };
            let _ = open_list(&mut app);
            setup(&mut app);
            let mut ui = regrow(&mut app);
            assert!(app.listing(), "{shape} {name}");
            assert!(
                ui.duplicate_ids(app.capsule(true)).is_empty(),
                "{shape} {name}"
            );
            let (wide, height) = (app.popup_width(), app.popup_height());
            assert_eq!(
                wide,
                app.frame().popup_width(),
                "{shape} {name}"
            );
            let edge = (wide - WIDTH) / 2.;
            for id in [
                "activity-note-row-1",
                "activity-note-group-Antigravity",
                "activity-note-row-dismiss-1",
                "activity-note-row-action-1-1",
                "activity-note-clear",
            ] {
                if let Some(b) = ui.try_bounds(app.capsule(true), id) {
                    assert!(
                        b.x >= edge - 0.5 && b.x + b.width <= wide - edge + 0.5,
                        "{shape} {name}: {id} {b:?}"
                    );
                    assert!(b.y + b.height <= height + 0.5, "{shape} {name}: {id} {b:?}");
                }
            }
            let pixels = ui.render_scaled(app.capsule(true), &cosmic::Theme::dark(), scale as f64);
            let Some(root) = &root else { continue };
            save_scene(
                &root.join(format!("inbox-{name}-{shape}.png")),
                &pixels,
                ((wide * scale) as usize, (height * scale) as usize),
                &app.frame(),
                app.palette().surface,
                ([46., 58., 74.], [96., 84., 110.]),
                scale,
            );
        }
    }
}

/// An island whose commands can be read back.
fn listening() -> (Applet, tokio::sync::mpsc::Receiver<Command>) {
    let mut app = app();
    let (tx, rx) = tokio::sync::mpsc::channel(16);
    app.commands = Some(tx);
    (app, rx)
}
fn timed(app: &mut Applet, position_ms: i64) {
    app.snapshot.music = Some(music());
    app.snapshot.music_seek = true;
    app.snapshot.timing = Some(bridge::MusicTiming {
        key: "track-1".into(),
        position_ms,
        length_ms: 180_000,
        rate: 1.,
    });
    app.music_sampled = Instant::now();
    app.kind = Kind::Music;
}
#[test]
fn live_timer_picks_a_length_starts_pauses_and_cancels() {
    let (mut app, mut rx) = listening();
    app.kind = Kind::Idle;
    let _ = app.update(Message::Live(live::Msg::TimerPicker));
    assert_eq!(app.ui.view, live::View::Picker);
    assert!(app.popup.is_some(), "the picker opens the island");
    assert_eq!(app.popup_extra, app.live_extra());
    assert!(app.popup_extra > 0., "the picker has room for its presets");
    assert_eq!(app.live_heading(1.).as_deref(), Some("New timer"));
    let _ = app.update(Message::Live(live::Msg::TimerStep(-1)));
    assert_eq!(app.ui.minutes, 10);
    let _ = app.update(Message::Live(live::Msg::TimerStep(1)));
    let _ = app.update(Message::Live(live::Msg::TimerStep(1)));
    assert_eq!(app.ui.minutes, 20);

    let _ = app.update(Message::Live(live::Msg::TimerStart(5)));
    assert!(matches!(
        rx.try_recv(),
        Ok(Command::TimerStart { ms: 300_000 })
    ));
    assert_eq!((app.kind, app.ui.view), (Kind::Timer, live::View::Card));
    assert!(app.timer_live() && app.live_panel());
    assert_eq!(app.live_heading(1.).as_deref(), Some("Timer"));
    let content = app.content();
    assert!(
        content.title == "5:00" || content.title == "4:59",
        "{}",
        content.title
    );
    assert!(content.meta.starts_with("Ends at "), "{}", content.meta);
    assert!(app.eligible_kinds().contains(&Kind::Timer));

    let _ = app.update(Message::Live(live::Msg::TimerPause));
    assert!(matches!(rx.try_recv(), Ok(Command::TimerPause)));
    assert!(app.timer().is_some_and(|t| t.paused()));
    assert_eq!(app.content().meta, "Paused");
    let _ = app.update(Message::Live(live::Msg::TimerResume));
    assert!(matches!(rx.try_recv(), Ok(Command::TimerResume)));
    assert!(app.timer().is_some_and(|t| t.running()));
    let _ = app.update(Message::Live(live::Msg::TimerAdd));
    assert!(matches!(
        rx.try_recv(),
        Ok(Command::TimerAdd { ms: 60_000 })
    ));
    assert!(app.timer().is_some_and(|t| t.total_ms == 360_000));

    let _ = app.update(Message::Live(live::Msg::TimerCancel));
    assert!(matches!(rx.try_recv(), Ok(Command::TimerCancel)));
    assert!(app.timer().is_none());
    assert!(!app.eligible_kinds().contains(&Kind::Timer));
}
#[test]
fn live_escape_leaves_a_live_view_before_closing() {
    let mut app = app();
    let _ = app.update(Message::Live(live::Msg::TimerPicker));
    let _ = app.update(Message::Key(keyboard::Key::Named(
        keyboard::key::Named::Escape,
    )));
    assert_eq!(app.ui.view, live::View::Card);
    assert!(app.popup.is_some(), "the first Escape only goes back");
}
#[test]
fn a_finished_timer_reveals_past_the_throttle_and_waits_but_respects_do_not_disturb() {
    let (mut app, mut snapshot) = revealing();
    let now = chrono::Utc::now().timestamp_millis();
    snapshot.timer = Some(timer::Timer::start(60_000, now - 120_000));
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    // Counting down is quiet.
    assert!(app.popup.is_none());
    // A notification just showed, so an ordinary reveal would wait.
    app.last_reveal = Some(Instant::now());
    let mut done = snapshot.timer.unwrap();
    assert!(done.expire(now));
    snapshot.timer = Some(done);
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    assert!(app.popup.is_some(), "the finished timer shows at once");
    assert_eq!(app.kind, Kind::Timer);
    assert_eq!(app.content().title, "Timer done");
    assert_eq!(app.eligible_kinds().first(), Some(&Kind::Timer));
    wake(&mut app, Duration::from_secs(30));
    assert!(app.popup.is_some(), "it waits for Dismiss or +1 min");
    assert_eq!(app.motion.target(), 1.);
    // A repeat of the same snapshot does not reveal again.
    close(&mut app);
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    assert!(app.popup.is_none());

    let (mut app, mut snapshot) = revealing();
    snapshot.dnd = true;
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    snapshot.timer = Some(done);
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot)));
    assert!(
        app.popup.is_none(),
        "Do Not Disturb keeps the island closed"
    );
}
#[test]
fn transfers_from_notifications_show_progress_then_done_then_retract() {
    let mut app = app();
    let _ = app.update(Message::Notes(notifications::Event::Ready(true)));
    let mut copy = note(7, "Files", "folder-symbolic", "Copying", "3 files");
    copy.progress = Some(40);
    notify(&mut app, copy.clone());
    assert!(!app.ui.jobs.is_empty());
    assert!(app.eligible_kinds().contains(&Kind::Transfer));
    app.kind = Kind::Transfer;
    let content = app.content();
    assert_eq!(
        (content.title.as_str(), content.cue.as_str()),
        ("Files", "40%")
    );
    assert_eq!(
        content.meta, "In progress",
        "no estimate before a steady rate"
    );
    copy.progress = Some(100);
    notify(&mut app, copy);
    let _ = app.update(Message::Notes(notifications::Event::Closed(7)));
    app.kind = Kind::Transfer;
    assert_eq!(app.content().title, "Done");
    assert!(
        app.ui
            .jobs
            .lead(Instant::now())
            .is_some_and(|j| j.done())
    );
    let _ = app.update(Message::Wake(transfers::DONE + Duration::from_secs(1)));
    assert!(app.ui.jobs.is_empty(), "Done retracts after a few seconds");
    assert!(!app.eligible_kinds().contains(&Kind::Transfer));
}
#[test]
fn progress_steps_tell_start_update_and_finish_apart() {
    use super::reactive::{Step, progress_step};
    assert_eq!(progress_step(None, None), Step::Plain);
    assert_eq!(progress_step(Some(None), None), Step::Plain);
    assert_eq!(progress_step(None, Some(5)), Step::Start);
    assert_eq!(progress_step(Some(None), Some(5)), Step::Start);
    assert_eq!(progress_step(Some(Some(5)), Some(6)), Step::Update);
    assert_eq!(progress_step(Some(Some(5)), Some(100)), Step::Finish);
    assert_eq!(progress_step(Some(Some(5)), None), Step::Finish);
    assert_eq!(progress_step(Some(Some(100)), Some(100)), Step::Update);
    assert_eq!(progress_step(Some(Some(100)), Some(3)), Step::Update);
    assert_eq!(progress_step(None, Some(100)), Step::Plain);
}
fn progress_note(id: u32, app: &str, value: u8) -> notifications::Note {
    let mut copy = note(id, app, "folder-symbolic", "Copying", "3 files");
    copy.progress = Some(value);
    copy
}
#[test]
fn progress_notifications_update_in_place_and_reveal_only_at_start_and_end() {
    let (mut app, _snapshot) = revealing();
    notify(&mut app, note(1, "Mail", "", "Older", ""));
    settle(&mut app);
    close(&mut app);
    wake(&mut app, NOTE_GAP);
    // Start: revealed once, as any arrival.
    notify(&mut app, progress_note(7, "Files", 10));
    settle(&mut app);
    assert!(app.popup.is_some() && app.kind == Kind::Notification(7));
    close(&mut app);
    wake(&mut app, NOTE_GAP);
    notify(&mut app, note(8, "Chat", "", "Newer", ""));
    settle(&mut app);
    close(&mut app);
    let order = |app: &Applet| app.notes.iter().map(|n| n.id).collect::<Vec<_>>();
    assert_eq!(order(&app), [8, 7, 1]);
    // Every new value: in place, in the list, the group and the job, and
    // never revealed, however long since the last reveal.
    for value in [25, 50, 75, 90] {
        wake(&mut app, Duration::from_secs(60));
        notify(&mut app, progress_note(7, "Files", value));
        settle(&mut app);
        assert!(app.popup.is_none(), "{value}% must not reveal");
        assert!(
            !app.pending.contains(&7),
            "{value}% must not wait to reveal"
        );
        assert_eq!(order(&app), [8, 7, 1], "{value}% keeps its place");
        assert_eq!(app.note(7).and_then(|n| n.progress), Some(value));
        let job = app.ui.jobs.for_note(7).expect("the job follows it");
        assert!((job.fraction - f64::from(value) / 100.).abs() < 1e-9);
    }
    assert_eq!(app.group_ids(&app.note(7).unwrap().app_key()), [7]);
    // Finish: revealed once more, as the live activity's Done.
    wake(&mut app, Duration::from_secs(60));
    notify(&mut app, progress_note(7, "Files", 100));
    assert!(app.popup.is_some() && app.kind == Kind::Transfer);
    app.kind = Kind::Transfer;
    assert_eq!(app.content().title, "Done");
    assert_eq!(order(&app), [8, 7, 1]);
    close(&mut app);
    // A repeat of the end does not reveal again.
    wake(&mut app, Duration::from_secs(60));
    notify(&mut app, progress_note(7, "Files", 100));
    settle(&mut app);
    assert!(app.popup.is_none());
    // Ending by dropping the value, with no job left to show Done: the
    // notification itself is revealed once.
    app.ui.jobs = transfers::Tracker::default();
    wake(&mut app, Duration::from_secs(60));
    notify(&mut app, progress_note(9, "Files", 30));
    settle(&mut app);
    close(&mut app);
    app.ui.jobs = transfers::Tracker::default();
    wake(&mut app, Duration::from_secs(60));
    notify(&mut app, note(9, "Files", "", "Copied", "3 files"));
    settle(&mut app);
    assert!(app.popup.is_some() && app.kind == Kind::Notification(9));
}
#[test]
fn progress_follows_each_apps_rule() {
    use preferences::AppRule;
    let (mut app, mut snapshot) = revealing();
    // Mute: neither listed nor followed.
    preferences_rule(&mut app, &mut snapshot, "Files", Some(AppRule::Mute));
    notify(&mut app, progress_note(7, "Files", 10));
    assert!(app.note(7).is_none() && app.ui.jobs.is_empty() && app.popup.is_none());
    // List only: listed and followed, never revealed, not even when done.
    preferences_rule(&mut app, &mut snapshot, "Files", Some(AppRule::ListOnly));
    notify(&mut app, progress_note(7, "Files", 10));
    settle(&mut app);
    assert!(app.note(7).is_some() && app.ui.jobs.for_note(7).is_some());
    assert!(app.popup.is_none());
    notify(&mut app, progress_note(7, "Files", 100));
    settle(&mut app);
    assert!(app.ui.jobs.for_note(7).is_some_and(|j| j.done()));
    assert!(app.popup.is_none(), "List only never reveals Done");
    // Always show: start and Done reveal even with reveals off.
    snapshot.preferences.reveals = false;
    preferences_rule(&mut app, &mut snapshot, "Files", Some(AppRule::Always));
    app.ui.jobs = transfers::Tracker::default();
    notify(&mut app, progress_note(8, "Files", 10));
    settle(&mut app);
    assert!(app.popup.is_some() && app.kind == Kind::Notification(8));
    close(&mut app);
    wake(&mut app, Duration::from_secs(60));
    notify(&mut app, progress_note(8, "Files", 100));
    assert!(app.popup.is_some() && app.kind == Kind::Transfer);
    close(&mut app);
    // Without a rule and with reveals off, Done stays quiet.
    preferences_rule(&mut app, &mut snapshot, "Files", None);
    app.ui.jobs = transfers::Tracker::default();
    notify(&mut app, progress_note(9, "Files", 10));
    wake(&mut app, Duration::from_secs(60));
    notify(&mut app, progress_note(9, "Files", 100));
    assert!(app.popup.is_none());
    // Muting an app with a running job drops the job too.
    snapshot.preferences.reveals = true;
    app.ui.jobs = transfers::Tracker::default();
    notify(&mut app, progress_note(10, "Files", 20));
    assert!(app.ui.jobs.for_note(10).is_some());
    preferences_rule(&mut app, &mut snapshot, "Files", Some(AppRule::Mute));
    assert!(app.ui.jobs.is_empty() && app.note(10).is_none());
}
fn download(bytes: u64, rate: Option<f64>, paused: bool, finished: bool) -> transfers::Update {
    let name = "ubuntu-26.04-desktop-amd64.iso";
    let dir = std::path::Path::new("/home/user/Downloads");
    transfers::Update {
        key: "download:41".into(),
        app: "Firefox".into(),
        visible: Some(true),
        outcome: finished.then_some(transfers::Outcome::Completed),
        file: Some(transfers::FileState {
            name: name.into(),
            bytes,
            rate,
            paused,
            path: if finished {
                dir.join(name)
            } else {
                dir.join(format!("{name}.part"))
            },
        }),
        owners: vec![
            ("Firefox".into(), "firefox".into()),
            ("Firefox".into(), "org.mozilla.firefox".into()),
        ],
        ..Default::default()
    }
}
fn downloading(app: &mut Applet) {
    let _ = app.update(Message::Live(live::Msg::Transfer(download(
        1_240_000_000,
        Some(21_400_000.),
        false,
        false,
    ))));
    app.kind = Kind::Transfer;
}
fn downloaded(app: &mut Applet) {
    downloading(app);
    let _ = app.update(Message::Live(live::Msg::Transfer(download(
        6_114_656_256,
        None,
        false,
        true,
    ))));
    app.kind = Kind::Transfer;
}
#[test]
fn downloads_show_size_and_rate_without_a_percentage_then_done() {
    use preferences::AppRule;
    let (mut app, mut snapshot) = revealing();
    downloading(&mut app);
    assert!(app.popup.is_none(), "a starting download does not reveal");
    let content = app.content();
    assert_eq!(content.title, "Downloading ubuntu-26.04-desktop-amd64.iso");
    assert_eq!(content.cue, "", "no percentage without a total");
    assert_eq!(content.meta, "1.2 GB · 21 MB/s");
    assert_eq!(content.progress, Some(transfers::SWEEP));
    let job = app.ui.jobs.lead(Instant::now()).unwrap();
    assert!(job.indeterminate() && job.remaining(Instant::now()).is_none());
    // Paused: said so, with no rate.
    let _ = app.update(Message::Live(live::Msg::Transfer(download(
        1_240_000_000,
        None,
        true,
        false,
    ))));
    let content = app.content();
    assert_eq!(
        (content.cue.as_str(), content.meta.as_str()),
        ("Paused", "1.2 GB")
    );
    // Renamed to its final name: Done, revealed, with the folder and file.
    let _ = app.update(Message::Live(live::Msg::Transfer(download(
        6_114_656_256,
        None,
        false,
        true,
    ))));
    assert!(app.popup.is_some() && app.kind == Kind::Transfer);
    let content = app.content();
    assert_eq!(
        (content.title.as_str(), content.meta.as_str()),
        ("Done", "ubuntu-26.04-desktop-amd64.iso · 6.1 GB")
    );
    let mut ui = regrow(&mut app);
    let text = ui.all_text(app.capsule(true));
    assert!(text.iter().any(|t| t == "Open folder"), "{text:?}");
    assert!(text.iter().any(|t| t == "Open"), "{text:?}");
    assert!(matches!(
        click(&mut ui, &app, "activity-transfer-folder").as_slice(),
        [Message::Live(live::Msg::TransferOpenFolder(_))]
    ));
    close(&mut app);
    // List only for Firefox: followed, but Done is not revealed.
    preferences_rule(&mut app, &mut snapshot, "Firefox", Some(AppRule::ListOnly));
    app.ui.jobs = transfers::Tracker::default();
    wake(&mut app, Duration::from_secs(60));
    downloaded(&mut app);
    assert!(app.popup.is_none() && !app.ui.jobs.is_empty());
    // Muted: not followed at all.
    preferences_rule(&mut app, &mut snapshot, "Firefox", Some(AppRule::Mute));
    assert!(app.ui.jobs.is_empty(), "muting drops the job");
    downloading(&mut app);
    assert!(app.ui.jobs.is_empty());
    // Deleted or stalled: the job goes without a word.
    preferences_rule(&mut app, &mut snapshot, "Firefox", None);
    downloading(&mut app);
    let mut gone = download(0, None, false, false);
    gone.file = None;
    gone.visible = Some(false);
    let _ = app.update(Message::Live(live::Msg::Transfer(gone)));
    assert!(app.ui.jobs.is_empty() && app.popup.is_none());
}
#[test]
fn music_seek_moves_by_keyboard_within_the_track() {
    let (mut app, mut rx) = listening();
    timed(&mut app, 2_000);
    app.popup = Some(window::Id::unique());
    app.held = true;
    assert!(app.scrub_position().is_some());
    let left = keyboard::Key::Named(keyboard::key::Named::ArrowLeft);
    let right = keyboard::Key::Named(keyboard::key::Named::ArrowRight);
    let _ = app.update(Message::Key(left));
    assert!(matches!(
        rx.try_recv(),
        Ok(Command::Seek { position_ms: 0, .. })
    ));
    let _ = app.update(Message::Key(right.clone()));
    match rx.try_recv() {
        Ok(Command::Seek { key, position_ms }) => {
            assert_eq!(key, "track-1");
            assert!((5_000..5_200).contains(&position_ms), "{position_ms}");
        }
        other => panic!("{other:?}"),
    }
    // Never past the end, so the player does not skip ahead.
    app.ui.seek = None;
    timed(&mut app, 179_500);
    let _ = app.update(Message::Key(right.clone()));
    assert!(matches!(
        rx.try_recv(),
        Ok(Command::Seek {
            position_ms: 179_000,
            ..
        })
    ));
    // A player that cannot seek shows no scrubber and takes no keys.
    app.snapshot.music_seek = false;
    assert!(app.scrub_position().is_none());
    let _ = app.update(Message::Key(right));
    assert!(rx.try_recv().is_err());
}
#[test]
fn the_file_shelf_does_not_seek_the_song_behind_it() {
    let (mut app, mut commands) = listening();
    timed(&mut app, 2_000);
    app.snapshot.reduced_motion = true;
    let _ = app.update(Message::Hold);
    let _ = app.update(Message::Shelf(shelf::Msg::Show));
    let right = keyboard::Key::Named(keyboard::key::Named::ArrowRight);
    let _ = app.update(Message::Key(right.clone()));
    assert!(app.scrub_position().is_none() && commands.try_recv().is_err());
    let _ = app.update(Message::Shelf(shelf::Msg::Back));
    let _ = app.update(Message::Key(right));
    assert!(matches!(commands.try_recv(), Ok(Command::Seek { .. })));
}
#[test]
fn output_list_regrows_the_open_island_to_fit() {
    let mut app = app();
    app.snapshot.music = Some(music());
    let _ = app.update(Message::Live(live::Msg::Outputs));
    let first = app.popup.expect("the outputs open the island");
    assert_eq!(app.ui.view, live::View::Outputs);
    assert!(app.ui.sinks_loading);
    let sink = |index, name: &str, label: &str, default| outputs::Sink {
        index,
        name: name.into(),
        label: label.into(),
        icon: "audio-speakers-symbolic",
        default,
    };
    let sinks: Vec<_> = (0..5)
        .map(|i| sink(i, &format!("sink-{i}"), &format!("Speaker {i}"), i == 0))
        .collect();
    let _ = app.update(Message::Live(live::Msg::OutputsLoaded(Ok(sinks.clone()))));
    assert!(!app.ui.sinks_loading);
    assert_eq!(app.popup, Some(first), "the longer list keeps its surface");
    assert!(app.promote_popup.is_none());
    assert_eq!(app.popup_extra, app.live_extra());
    let _ = app.update(Message::Live(live::Msg::OutputPick(sinks[3].clone())));
    assert_eq!(app.ui.view, live::View::Card);
    let picked: Vec<_> = app
        .ui
        .sinks
        .iter()
        .filter(|s| s.default)
        .map(|s| s.index)
        .collect();
    assert_eq!(picked, [3], "the choice shows before pactl answers");
}
#[test]
fn live_state_round_trips_through_the_bridge() {
    let mut snapshot = app().snapshot;
    snapshot.timer = Some(timer::Timer::start(90_000, 1_000));
    snapshot.music_seek = true;
    snapshot.music_tint = Some([200, 40, 90]);
    let text = serde_json::to_string(&snapshot).unwrap();
    assert_eq!(serde_json::from_str::<Snapshot>(&text).unwrap(), snapshot);
    for command in [
        Command::Seek {
            key: "k".into(),
            position_ms: 42,
        },
        Command::TimerStart { ms: 60_000 },
        Command::TimerAdd { ms: 60_000 },
        Command::TimerPause,
        Command::TimerResume,
        Command::TimerCancel,
    ] {
        let text = serde_json::to_string(&command).unwrap();
        let back: Command = serde_json::from_str(&text).unwrap();
        assert_eq!(serde_json::to_string(&back).unwrap(), text);
    }
}
#[test]
fn the_island_style_round_trips_and_old_choices_stay_readable() {
    use preferences::{IslandStyle, Preferences};
    // Saved before the style existed: still loads, on the theme's colours.
    let old: Preferences = serde_json::from_str(r#"{"media":true,"lead_minutes":10}"#).unwrap();
    assert_eq!(old.style, IslandStyle::Theme);
    assert_eq!(old.lead_minutes, 10);
    let dark: Preferences = serde_json::from_str(r#"{"style":"dark"}"#).unwrap();
    assert_eq!(dark.style, IslandStyle::Dark);
    assert!(serde_json::to_string(&dark).unwrap().contains(r#""style":"dark""#));
    for style in IslandStyle::ALL {
        assert_eq!(IslandStyle::ALL[style.index()], style);
        let text = format!(r#"{{"style":"{}"}}"#, style.key());
        assert_eq!(serde_json::from_str::<Preferences>(&text).unwrap().style, style);
    }
    // Through the bridge, and into the palette the views draw with.
    let mut app = app();
    app.snapshot.preferences.style = IslandStyle::Dark;
    let text = serde_json::to_string(&app.snapshot).unwrap();
    let back = serde_json::from_str::<Snapshot>(&text).unwrap();
    assert_eq!(back.preferences.style, IslandStyle::Dark);
    assert_eq!(app.palette(), palette::Palette::dark());
    app.snapshot.preferences.style = IslandStyle::Theme;
    assert!(!app.palette().own_pill);
    // An older snapshot without the newer fields still reads.
    let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
    value["preferences"].as_object_mut().unwrap().remove("style");
    value.as_object_mut().unwrap().remove("music_art");
    let old = serde_json::from_value::<Snapshot>(value).unwrap();
    assert_eq!(old.preferences.style, IslandStyle::Theme);
}
/// A copy at 62% whose rate has been steady long enough for an estimate.
fn copying(app: &mut Applet) {
    let now = Instant::now();
    for (i, fraction) in [0.30, 0.38, 0.46, 0.54, 0.62].into_iter().enumerate() {
        let at = now - Duration::from_secs(4 * (4 - i as u64));
        app.ui.jobs.update(
            transfers::Update {
                key: "files".into(),
                app: "Files".into(),
                desktop: Some("com.system76.CosmicFiles.desktop".into()),
                note: None,
                progress: Some(fraction),
                visible: Some(true),
                ..Default::default()
            },
            at,
        );
    }
    app.kind = Kind::Transfer;
}
/// Pictures of the progress, timer, scrubber and output states in both
/// island styles, written only when evidence is asked for. Every control
/// stays inside the card.
#[test]
fn live_activities_render_for_review() {
    use cosmic::applet::cosmic_panel_config::CosmicPanelBackground;
    use cosmic::iced::Size;
    let Some(root) = std::env::var_os("HALCYON_ACTIVITY_EVIDENCE").map(std::path::PathBuf::from)
    else {
        return;
    };
    let root = root.join("island-live");
    let scale = 2f32;
    type Setup = fn(&mut Applet);
    let states: [(&str, f32, &[&str], Setup); 13] = [
        ("progress-collapsed", 0., &[], copying),
        ("downloading-collapsed", 0., &[], downloading),
        (
            "downloading",
            1.,
            &["activity-transfer-folder"],
            downloading,
        ),
        (
            "download-done",
            1.,
            &["activity-transfer-folder", "activity-transfer-open"],
            downloaded,
        ),
        ("progress-expanded", 1., &[], copying),
        (
            "progress-done",
            1.,
            &["activity-transfer-open", "activity-transfer-dismiss"],
            |app| {
                copying(app);
                app.ui.jobs.update(
                    transfers::Update {
                        key: "files".into(),
                        app: "Files".into(),
                        desktop: Some("com.system76.CosmicFiles.desktop".into()),
                        note: None,
                        progress: Some(1.),
                        visible: Some(false),
                        ..Default::default()
                    },
                    Instant::now(),
                );
            },
        ),
        (
            "timer-picker",
            1.,
            &[
                "activity-timer-1",
                "activity-timer-25",
                "activity-timer-less",
                "activity-timer-more",
                "activity-timer-start",
            ],
            |app| {
                app.kind = Kind::Idle;
                app.ui.view = live::View::Picker;
            },
        ),
        ("timer-collapsed", 0., &[], |app| {
            let now = chrono::Utc::now().timestamp_millis();
            app.snapshot.timer = Some(timer::Timer::start(5 * 60_000, now - 72_000));
            app.kind = Kind::Timer;
        }),
        (
            "timer-expanded",
            1.,
            &[
                "activity-timer-add",
                "activity-timer-pause",
                "activity-timer-cancel",
            ],
            |app| {
                let now = chrono::Utc::now().timestamp_millis();
                app.snapshot.timer = Some(timer::Timer::start(5 * 60_000, now - 72_000));
                app.kind = Kind::Timer;
            },
        ),
        (
            "timer-done",
            1.,
            &["activity-timer-dismiss", "activity-timer-again"],
            |app| {
                let now = chrono::Utc::now().timestamp_millis();
                let mut t = timer::Timer::start(60_000, now - 61_000);
                t.expire(now);
                app.snapshot.timer = Some(t);
                app.kind = Kind::Timer;
            },
        ),
        ("music-scrubber", 1., &["activity-outputs"], |app| {
            timed(app, 72_000);
            app.snapshot.music_tint = Some([226, 88, 64]);
        }),
        ("music-collapsed", 0., &[], |app| {
            timed(app, 72_000);
            app.snapshot.music_tint = Some([226, 88, 64]);
        }),
        ("outputs", 1., &["activity-output-1"], |app| {
            timed(app, 72_000);
            app.snapshot.music_tint = Some([226, 88, 64]);
            let sink = |index, label: &str, icon, default| outputs::Sink {
                index,
                name: format!("sink-{index}"),
                label: label.into(),
                icon,
                default,
            };
            app.ui.sinks = vec![
                sink(0, "Speakers", "audio-speakers-symbolic", false),
                sink(1, "WH-1000XM5", "audio-headphones-symbolic", true),
                sink(2, "LG HDR 4K", "video-display-symbolic", false),
            ];
            app.ui.view = live::View::Outputs;
        }),
    ];
    for (theme_name, theme, background, wall) in [
        (
            "dark",
            cosmic::Theme::dark(),
            CosmicPanelBackground::Dark,
            ([46., 58., 74.], [96., 84., 110.]),
        ),
        (
            "light",
            cosmic::Theme::light(),
            CosmicPanelBackground::Light,
            ([214., 196., 170.], [168., 186., 204.]),
        ),
    ] {
        for (name, p, ids, setup) in states {
            let mut app = app();
            setup(&mut app);
            app.core.applet.background = background.clone();
            app.popup = Some(window::Id::unique());
            app.held = true;
            app.popup_extra = app.live_extra();
            let frame = app.frame();
            let (w, h) = (frame.popup_width(), app.popup_height());
            let mut ui = crate::native_test::Native::new(Size::new(w, h));
            app.motion.retarget(p, false, Instant::now());
            assert!(ui.duplicate_ids(app.capsule(true)).is_empty(), "{name}");
            for id in ids {
                let b = ui.bounds(app.capsule(true), id);
                assert!(
                    b.x >= 0. && b.y >= 0. && b.x + b.width <= w + 0.5 && b.y + b.height <= h + 0.5,
                    "{name}: {id} {b:?} outside {w}x{h}"
                );
            }
            let pixels = ui.render_scaled(app.capsule(true), &theme, scale as f64);
            save_scene(
                &root.join(format!("{name}-{theme_name}.png")),
                &pixels,
                ((w * scale) as usize, (h * scale) as usize),
                &frame,
                app.palette().surface,
                wall,
                scale,
            );
        }
    }
}
/// An update waits for the island to be left alone, a quiet moment longer,
/// and any use puts it off again. The exit itself is never reached here: no
/// test sends Updated, which would read the session's restart ledger.
#[test]
fn update_restart_waits_for_a_quiet_island() {
    let mut app = app();
    let program = crate::upgrade::Program::running().unwrap();
    let now = Instant::now();
    assert!(app.idle(), "a fresh island is idle");
    app.arm_restart(now);
    assert_eq!(app.restart_at, None, "nothing to restart into");

    app.updated = Some((program.clone(), now));
    app.hovered = true;
    app.arm_restart(now);
    assert_eq!(app.restart_at, None, "a pointer on it puts it off");
    assert!(!app.restart_due(now + Duration::from_secs(60)));

    app.hovered = false;
    app.arm_restart(now);
    assert_eq!(app.restart_at, Some(now + RESTART_QUIET));
    // Later messages keep the first quiet moment rather than pushing it on.
    app.arm_restart(now + Duration::from_secs(1));
    assert_eq!(app.restart_at, Some(now + RESTART_QUIET));
    assert!(!app.restart_due(now + Duration::from_secs(1)));
    assert!(app.restart_due(now + RESTART_QUIET));

    // Opening it disarms; a due wake-up while it is open does nothing.
    app.popup = Some(window::Id::unique());
    app.arm_restart(now + RESTART_QUIET);
    assert_eq!(app.restart_at, None);
    assert!(!app.restart_due(now + Duration::from_secs(60)));
    let _ = app.update(Message::RestartDue(Duration::ZERO));
    assert!(app.updated.is_some(), "the update is still waiting");
    for busy in [
        |a: &mut Applet| a.held = true,
        |a: &mut Applet| a.reveal_deadline = Some(Instant::now()),
        |a: &mut Applet| a.starting = true,
    ] {
        let mut other = self::app();
        other.updated = Some((program.clone(), now));
        busy(&mut other);
        other.arm_restart(now);
        assert_eq!(other.restart_at, None);
    }

    // A backed-off update waits for its own time even when idle sooner.
    app.popup = None;
    let later = now + Duration::from_secs(30);
    app.updated = Some((program, later));
    app.arm_restart(now);
    assert_eq!(app.restart_at, Some(later));
    assert!(!app.restart_due(now + RESTART_QUIET));
}

/// A small gradient standing in for album art.
fn artwork(app: &mut Applet) {
    let (w, h) = (64usize, 64usize);
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            rgba.extend([
                (200 + x / 2) as u8,
                (60 + y * 2) as u8,
                (90 + (x + y) / 2) as u8,
                255,
            ]);
        }
    }
    app.snapshot.music_art = tint::thumbnail(&rgba, w as u32, h as u32);
    app.snapshot.music_tint = Some([226, 88, 64]);
    app.keep_art();
}
fn system_card(app: &mut Applet, source: system::Source, title: &str, detail: &str, cue: &str) {
    let mut a = activity(source, title, detail, None);
    a.cue = cue.into();
    a.urgent = source == system::Source::Power;
    app.snapshot.system = vec![a];
    app.kind = Kind::System(source);
}
pub(super) fn meeting(app: &mut Applet, starts_in_ms: i64, join: Option<&str>, color: Option<[u8; 3]>) {
    app.snapshot.calendar = Some(bridge::Calendar {
        key: "meeting".into(),
        title: "Design review".into(),
        starts_at_ms: app.now_ms + starts_in_ms,
        ends_at_ms: app.now_ms + starts_in_ms + 1_800_000,
        all_day: false,
        join: join.map(str::to_owned),
        color,
    });
    app.kind = Kind::Calendar;
}

/// Every island state in each style: Follow the theme on a light and on a
/// dark panel, and Dark. Ids listed per state must sit inside the surface.
#[test]
fn island_styles_render_for_review() {
    use super::preferences::IslandStyle;
    use cosmic::applet::cosmic_panel_config::CosmicPanelBackground;
    use cosmic::iced::Size;
    let Some(root) = std::env::var_os("HALCYON_ACTIVITY_EVIDENCE").map(std::path::PathBuf::from)
    else {
        return;
    };
    let root = root.join("island-styles");
    let scale = 2f32;
    type Setup = fn(&mut Applet);
    let states: &[(&str, f32, &[&str], Setup)] = &[
        ("idle-collapsed", 0., &[], |app| app.kind = Kind::Idle),
        ("idle", 1., &["activity-dnd", "activity-timer", "activity-preferences"], |app| {
            app.kind = Kind::Idle
        }),
        ("idle-dnd", 1., &["activity-dnd"], |app| {
            app.kind = Kind::Idle;
            app.snapshot.dnd = true;
        }),
        ("idle-full", 1., &["activity-recent-show", "activity-dnd"], |app| {
            quick_actions::tests::full(app);
            app.snapshot.preferences.shelf = false;
        }),
        ("idle-free", 1., &["activity-timer", "activity-dnd"], |app| {
            app.snapshot.preferences.shelf = true;
            quick_actions::tests::free(app);
            app.snapshot.weather = Some("4° Overcast".into());
        }),
        ("idle-event", 1., &["activity-next-event", "activity-timer", "activity-dnd"], |app| {
            app.snapshot.preferences.shelf = true;
            quick_actions::tests::day(app);
        }),
        ("idle-event-dnd", 1., &["activity-next-event", "activity-dnd"], |app| {
            quick_actions::tests::day(app);
            app.snapshot.dnd = true;
        }),
        ("idle-event-full", 1., &["activity-next-event", "activity-dnd"], |app| {
            quick_actions::tests::full(app);
            quick_actions::tests::day(app);
        }),
        ("music-collapsed", 0., &[], |app| {
            timed(app, 72_000);
            artwork(app);
        }),
        (
            "music",
            1.,
            &["activity-artwork", "activity-previous", "activity-pause", "activity-next", "activity-outputs"],
            |app| {
                timed(app, 72_000);
                artwork(app);
            },
        ),
        ("music-no-art-paused", 1., &["activity-artwork", "activity-play"], |app| {
            app.snapshot.music = Some(bridge::Music {
                playing: false,
                ..music()
            });
            app.kind = Kind::Music;
        }),
        ("music-empty", 1., &["activity-music-settings"], |app| {
            app.snapshot.music = None;
            app.kind = Kind::Music;
        }),
        ("focus-collapsed", 0., &[], |app| {
            app.snapshot.focus.running = true;
            app.snapshot.focus.ready = false;
            app.snapshot.focus.ends_at_ms = Some(app.now_ms + 900_000);
            app.kind = Kind::Focus;
        }),
        ("focus-running", 1., &["activity-focus-action"], |app| {
            app.snapshot.focus.running = true;
            app.snapshot.focus.ready = false;
            app.snapshot.focus.ends_at_ms = Some(app.now_ms + 900_000);
            app.kind = Kind::Focus;
        }),
        ("focus-ready", 1., &["activity-focus-action"], |app| app.kind = Kind::Focus),
        ("focus-paused", 1., &["activity-focus-action"], |app| {
            app.snapshot.focus.ready = false;
            app.snapshot.focus.remaining_ms = 754_000;
            app.kind = Kind::Focus;
        }),
        ("focus-complete", 1., &["activity-focus-action"], |app| {
            app.snapshot.focus.done = true;
            app.kind = Kind::Focus;
        }),
        ("calendar-collapsed", 0., &[], |app| {
            meeting(app, 180_000, Some("https://meet.google.com/abc-defg-hij"), Some([0x33, 0xb6, 0x79]))
        }),
        (
            "calendar-soon-join",
            1.,
            &["activity-dismiss-calendar", "activity-open-calendar"],
            |app| meeting(app, 180_000, Some("https://meet.google.com/abc-defg-hij"), Some([0x33, 0xb6, 0x79])),
        ),
        (
            "calendar-now-no-link",
            1.,
            &["activity-dismiss-calendar", "activity-open-calendar"],
            |app| meeting(app, -600_000, None, Some([0xd5, 0x00, 0x00])),
        ),
        ("calendar-later-default-colour", 1., &["activity-open-calendar"], |app| {
            meeting(app, 12_600_000, None, None)
        }),
        ("calendar-empty", 1., &["activity-open-calendar"], |app| {
            app.snapshot.calendar = None;
            app.kind = Kind::Calendar;
        }),
        ("timer-collapsed", 0., &[], |app| {
            app.snapshot.timer = Some(timer::Timer::start(5 * 60_000, app.now_ms - 72_000));
            app.kind = Kind::Timer;
        }),
        (
            "timer",
            1.,
            &["activity-timer-add", "activity-timer-cancel", "activity-timer-pause"],
            |app| {
                app.snapshot.timer = Some(timer::Timer::start(5 * 60_000, app.now_ms - 72_000));
                app.kind = Kind::Timer;
            },
        ),
        ("timer-done", 1., &["activity-timer-dismiss", "activity-timer-again"], |app| {
            let mut t = timer::Timer::start(60_000, app.now_ms - 61_000);
            t.expire(app.now_ms);
            app.snapshot.timer = Some(t);
            app.kind = Kind::Timer;
        }),
        ("timer-picker", 1., &["activity-timer-1", "activity-timer-start"], |app| {
            app.kind = Kind::Idle;
            app.ui.view = live::View::Picker;
        }),
        ("downloading", 1., &["activity-transfer-folder"], downloading),
        ("download-done", 1., &["activity-transfer-open"], downloaded),
        ("copying-collapsed", 0., &[], copying),
        ("notification", 1., &["activity-note-dismiss"], |app| {
            notify(app, note(1, "Chat", "user-available-symbolic", "Sam", "Running five minutes late, start without me"));
            app.kind = Kind::Notification(1);
        }),
        ("notification-urgent", 1., &["activity-note-dismiss"], |app| {
            let mut n = note(9, "Power", "battery-caution-symbolic", "Battery critically low", "5% left. Plug in now.");
            n.urgent = true;
            notify(app, n);
            app.kind = Kind::Notification(9);
        }),
        ("system-power", 1., &["activity-system-settings"], |app| {
            system_card(app, system::Source::Power, "Battery low", "About 20 minutes left", "9%")
        }),
        ("system-audio", 1., &["activity-system-settings"], |app| {
            system_card(app, system::Source::Audio, "Headphones", "Now playing through WH-1000XM5", "")
        }),
        ("system-microphone", 1., &["activity-system-settings"], |app| {
            system_card(app, system::Source::Microphone, "Microphone on", "Firefox", "")
        }),
        ("system-camera", 1., &["activity-system-settings"], |app| {
            system_card(app, system::Source::Camera, "Camera on", "Video call", "")
        }),
        ("system-network", 1., &["activity-system-settings"], |app| {
            system_card(app, system::Source::Network, "Connected", "Home Wi-Fi", "")
        }),
        ("system-bluetooth", 1., &["activity-system-settings"], |app| {
            system_card(app, system::Source::Bluetooth, "Buds", "Connected", "70%")
        }),
        ("system-updates", 1., &["activity-system-settings"], |app| {
            system_card(app, system::Source::Updates, "12 updates", "Ready to install", "")
        }),
        ("camera-dot-collapsed", 0., &["activity-privacy-camera"], |app| {
            timed(app, 72_000);
            app.snapshot.system = vec![activity(system::Source::Camera, "Camera on", "", None)];
        }),
        ("chooser", 1., &["activity-choice-timer"], |app| {
            app.snapshot.music = Some(music());
            app.kind = Kind::Music;
            app.chooser = true;
        }),
        ("offline", 1., &["activity-settings", "activity-start"], |app| {
            app.commands = None;
        }),
    ];
    let styles = [
        ("theme-light", IslandStyle::Theme, cosmic::Theme::light(), CosmicPanelBackground::Light, ([214., 196., 170.], [168., 186., 204.])),
        ("theme-dark", IslandStyle::Theme, cosmic::Theme::dark(), CosmicPanelBackground::Dark, ([46., 58., 74.], [96., 84., 110.])),
        // Dark on a light panel: the island owns its surface either way.
        ("dark", IslandStyle::Dark, cosmic::Theme::light(), CosmicPanelBackground::Light, ([214., 196., 170.], [168., 186., 204.])),
    ];
    for attached in [false, true] {
        for (style_name, style, theme, background, wall) in &styles {
            for (name, p, ids, setup) in states {
                // The Standard bar gets the open cards only.
                if attached && *p < 1. {
                    continue;
                }
                let mut app = app();
                app.now_ms = chrono::Utc::now().timestamp_millis();
                let _ = app.update(Message::Notes(notifications::Event::Ready(true)));
                app.snapshot.preferences.style = *style;
                app.core.applet.background = background.clone();
                if attached {
                    app.supported = true;
                    app.panel_frame = host::Frame {
                        height: 32.,
                        padding: 4.,
                        radius: 8.,
                        attached: true,
                        opacity: 0.85,
                    };
                }
                setup(&mut app);
                app.popup = Some(window::Id::unique());
                app.held = true;
                app.open_slot = Some(app.slot_width());
                app.popup_extra = app.content_extra();
                app.motion.retarget(*p, false, Instant::now());
                let frame = app.frame();
                let (w, h) = (frame.popup_width(), app.popup_height());
                let mut ui = crate::native_test::Native::new(Size::new(w, h));
                let label = format!("{name} {style_name} attached={attached}");
                assert!(ui.duplicate_ids(app.capsule(true)).is_empty(), "{label}");
                for id in *ids {
                    let b = ui.bounds(app.capsule(true), id);
                    assert!(
                        b.width > 0. && b.x >= 0. && b.y >= 0. && b.x + b.width <= w + 0.5 && b.y + b.height <= h + 0.5,
                        "{label}: {id} {b:?} outside {w}x{h}"
                    );
                }
                let pixels = ui.render_scaled(app.capsule(true), theme, scale as f64);
                let panel = Palette::new(&app.core.applet, IslandStyle::Theme).surface;
                save_scene(
                    &root.join(format!(
                        "{}{name}-{style_name}.png",
                        if attached { "standard-" } else { "" }
                    )),
                    &pixels,
                    ((w * scale) as usize, (h * scale) as usize),
                    &frame,
                    panel,
                    *wall,
                    scale,
                );
            }
        }
    }
}

#[test]
fn attached_card_joins_a_matching_bar_and_floats_below_otherwise() {
    use super::preferences::IslandStyle;
    use cosmic::applet::cosmic_panel_config::CosmicPanelBackground;
    use cosmic::iced::Size;
    for (style, joined) in [(IslandStyle::Theme, true), (IslandStyle::Dark, false)] {
        let mut app = app();
        app.now_ms = chrono::Utc::now().timestamp_millis();
        app.snapshot.preferences.style = style;
        app.core.applet.background = CosmicPanelBackground::Light;
        app.supported = true;
        app.panel_frame = host::Frame {
            height: 32.,
            padding: 4.,
            radius: 8.,
            attached: true,
            opacity: 0.85,
        };
        let palette = app.palette();
        assert_eq!(
            palette.joins(Palette::new(&app.core.applet, IslandStyle::Theme).surface),
            joined
        );
        timed(&mut app, 72_000);
        artwork(&mut app);
        app.popup = Some(window::Id::unique());
        app.motion.retarget(1., false, Instant::now());
        let frame = app.frame();
        let (w, h) = (frame.popup_width(), app.popup_height());
        let mut ui = crate::native_test::Native::new(Size::new(w, h));
        // The artwork disc leads the card, under the title's glyph, with the
        // title and artist beside it and the controls below.
        let art = ui.bounds(app.capsule(true), "activity-artwork");
        let glyph_x = (w - WIDTH) / 2. + 24.;
        assert_eq!(art.size(), Size::new(surface::ART, surface::ART));
        assert_eq!(art.x, glyph_x);
        assert!(art.y >= frame.bar() + if joined { 0. } else { 6. });
        let pause = ui.bounds(app.capsule(true), "activity-pause");
        assert!(pause.y >= art.y + art.height);
        assert!((pause.center().x - w / 2.).abs() < 1.);
        let output = ui.bounds(app.capsule(true), "activity-outputs");
        assert!(output.x > pause.x + pause.width && output.y == pause.y + 2.);
        assert!(pause.y + pause.height <= h);
        // Another card's details start under the glyph too, not indented.
        app.commands = None;
        let meta = ui.text_bounds(app.capsule(true), "Widgets and activities are paused");
        assert!((meta.x - glyph_x).abs() < 1., "{meta:?} against {glyph_x}");
    }
}

/// A picture, a document, a folder and a link, as files dropped on the shelf.
fn shelf_fixture(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "halcyon-island-shelf-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("Projects")).unwrap();
    image::RgbImage::from_fn(160, 120, |x, y| {
        image::Rgb(if y < 70 {
            [70 + (x / 4) as u8, 140 + (y / 2) as u8, 220]
        } else {
            [200 - (x / 5) as u8, 170 + (y / 4) as u8, 110]
        })
    })
    .save(dir.join("Beach.png"))
    .unwrap();
    // Sparse: a size without the bytes.
    std::fs::File::create(dir.join("Quarterly report.pdf"))
        .unwrap()
        .set_len(2_457_600)
        .unwrap();
    std::fs::write(dir.join("notes.txt"), b"x").unwrap();
    std::fs::write(dir.join("song.flac"), b"x").unwrap();
    dir
}
/// Waits for the shelf worker's answer in `task` and hands it to the island.
/// What the answer asks for next (popups, thumbnails, phones) is dropped.
fn shelf_answer(app: &mut Applet, task: Task<Message>) {
    use cosmic::iced::futures::StreamExt;
    use cosmic::iced::runtime::Action as RuntimeAction;
    let mut stream = cosmic::iced::runtime::task::into_stream(task).expect("a shelf change");
    let answer = cosmic::iced::futures::executor::block_on(async {
        while let Some(action) = stream.next().await {
            if let RuntimeAction::Output(cosmic::Action::App(Message::Shelf(msg))) = action
                && matches!(msg, super::shelf::Msg::Changed(..))
            {
                return Some(msg);
            }
        }
        None
    })
    .expect("the shelf worker answers");
    let _ = app.update(Message::Shelf(answer));
}
fn shelve(app: &mut Applet, dir: &std::path::Path, more: bool) {
    use super::shelf::Target;
    let mut targets = vec![
        Target::Path(dir.join("Beach.png")),
        Target::Path(dir.join("Quarterly report.pdf")),
        Target::Path(dir.join("Projects")),
        Target::Url("https://www.example.com/docs/getting-started".into()),
    ];
    if more {
        targets.push(Target::Path(dir.join("notes.txt")));
        targets.push(Target::Path(dir.join("song.flac")));
    }
    app.shelf.add(targets);
    app.shelf.decode_thumbs();
}

/// The shelf in each style, floating and under a Standard bar: the drop
/// zone, the pill's count, the empty shelf and the list with its actions.
#[test]
fn island_shelf_renders_for_review() {
    use super::preferences::IslandStyle;
    use cosmic::applet::cosmic_panel_config::CosmicPanelBackground;
    use cosmic::iced::Size;
    let Some(root) = std::env::var_os("HALCYON_ACTIVITY_EVIDENCE").map(std::path::PathBuf::from)
    else {
        return;
    };
    let root = root.join("island-shelf");
    let dir = shelf_fixture("evidence");
    let scale = 2f32;
    type Setup = fn(&mut Applet, &std::path::Path);
    let states: &[(&str, f32, &[&str], Setup)] = &[
        ("pill-count-collapsed", 0., &["activity-shelf-count"], |app, dir| shelve(app, dir, false)),
        (
            "idle-quick-action",
            1.,
            &["activity-shelf", "activity-dnd", "activity-timer", "activity-preferences"],
            |app, dir| shelve(app, dir, false),
        ),
        ("drop-zone", 1., &["activity-shelf-zone"], |app, _| {
            app.shelf.open = true;
            app.shelf.drag = shelf::Drag::Over;
        }),
        ("drop-zone-over-shelf", 1., &["activity-shelf-zone"], |app, dir| {
            shelve(app, dir, false);
            app.shelf.open = true;
            app.shelf.drag = shelf::Drag::Over;
        }),
        ("empty", 1., &["activity-shelf-empty"], |app, _| app.shelf.open = true),
        (
            "mixed",
            1.,
            &[
                "activity-shelf-row-0",
                "activity-shelf-row-3",
                "activity-shelf-remove-0",
                "activity-shelf-copy",
                "activity-shelf-float",
                "activity-shelf-more",
            ],
            |app, dir| {
                shelve(app, dir, false);
                app.shelf.open = true;
            },
        ),
        (
            "send-to-phone",
            1.,
            &["activity-shelf-open", "activity-shelf-send-0", "activity-shelf-clear"],
            |app, dir| {
                shelve(app, dir, false);
                app.shelf.put_device("Pixel 8");
                app.shelf.more = true;
                app.shelf.selected = 1;
                app.shelf.open = true;
            },
        ),
        (
            "link-selected",
            1.,
            &[
                "activity-shelf-float",
                "activity-shelf-copy",
                "activity-shelf-more",
            ],
            |app, dir| {
                shelve(app, dir, false);
                app.shelf.selected = 3;
                app.shelf.open = true;
            },
        ),
        (
            "scrolling",
            1.,
            &[
                "activity-shelf-row-0",
                "activity-shelf-row-3",
                "activity-shelf-more",
            ],
            |app, dir| {
                shelve(app, dir, true);
                app.shelf.open = true;
            },
        ),
    ];
    let styles = [
        ("theme-light", IslandStyle::Theme, cosmic::Theme::light(), CosmicPanelBackground::Light, ([214., 196., 170.], [168., 186., 204.])),
        ("theme-dark", IslandStyle::Theme, cosmic::Theme::dark(), CosmicPanelBackground::Dark, ([46., 58., 74.], [96., 84., 110.])),
        ("dark", IslandStyle::Dark, cosmic::Theme::light(), CosmicPanelBackground::Light, ([214., 196., 170.], [168., 186., 204.])),
    ];
    for attached in [false, true] {
        for (style_name, style, theme, background, wall) in &styles {
            for (name, p, ids, setup) in states {
                if attached && *p < 1. {
                    continue;
                }
                let mut app = app();
                app.now_ms = chrono::Utc::now().timestamp_millis();
                app.kind = Kind::Idle;
                app.supported = true;
                app.snapshot.preferences.style = *style;
                app.core.applet.background = background.clone();
                if attached {
                    app.panel_frame = host::Frame {
                        height: 32.,
                        padding: 4.,
                        radius: 8.,
                        attached: true,
                        opacity: 0.85,
                    };
                }
                setup(&mut app, &dir);
                app.popup = Some(window::Id::unique());
                app.open_slot = Some(app.slot_width());
                app.held = true;
                app.popup_extra = if app.shelf_shown() { app.shelf_extra() } else { app.live_extra() };
                app.motion.retarget(*p, false, Instant::now());
                let frame = app.frame();
                let (w, h) = (frame.popup_width(), app.popup_height());
                let mut ui = crate::native_test::Native::new(Size::new(w, h));
                let label = format!("{name} {style_name} attached={attached}");
                assert!(ui.duplicate_ids(app.capsule(true)).is_empty(), "{label}");
                for id in *ids {
                    let b = ui.bounds(app.capsule(true), id);
                    assert!(
                        b.width > 0. && b.x >= 0. && b.y >= 0. && b.x + b.width <= w + 0.5 && b.y + b.height <= h + 0.5,
                        "{label}: {id} {b:?} outside {w}x{h}"
                    );
                }
                let pixels = ui.render_scaled(app.capsule(true), theme, scale as f64);
                let panel = Palette::new(&app.core.applet, IslandStyle::Theme).surface;
                save_scene(
                    &root.join(format!(
                        "{}{name}-{style_name}.png",
                        if attached { "standard-" } else { "" }
                    )),
                    &pixels,
                    ((w * scale) as usize, (h * scale) as usize),
                    &frame,
                    panel,
                    *wall,
                    scale,
                );
            }
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn shelf_drag_opens_a_drop_zone_and_a_drop_keeps_the_files() {
    use super::shelf::Msg;
    let dir = shelf_fixture("drop");
    let mut app = app();
    app.kind = Kind::Idle;
    let now = Instant::now();
    let _ = app.update(Message::Shelf(Msg::DragEnter));
    // Open, but not in hand: a grab would take the drag away.
    assert!(app.popup.is_some() && !app.held);
    assert!(app.shelf.drag == shelf::Drag::Over && app.shelf_shown());
    // The pointer leaving for the drag does not close the island under it.
    app.leave_deadline = Some(now);
    let _ = app.update(Message::Wake(Duration::ZERO));
    assert!(app.popup.is_some() && app.shelf.drag == shelf::Drag::Over);
    // Crossing between the pill and the island leaves, then enters again.
    let _ = app.update(Message::Shelf(Msg::DragLeave));
    assert!(app.shelf.drag == shelf::Drag::Crossing && app.leave_deadline.is_some());
    let _ = app.update(Message::Shelf(Msg::DragEnter));
    assert!(app.leave_deadline.is_none());
    let list = format!(
        "file://{}\r\nhttps://example.com/a\r\nfile:///no/such/file\r\n",
        dir.join("Quarterly report.pdf").display()
    )
    .replace(' ', "%20");
    let started = Instant::now();
    let task = app.update(Message::Shelf(Msg::Dropped(list.into_bytes())));
    assert!(started.elapsed() < Duration::from_millis(50));
    // Nothing was looked at on the UI thread yet.
    assert!(app.shelf.items.is_empty());
    shelf_answer(&mut app, task);
    assert_eq!(app.shelf.items.len(), 2);
    assert_eq!(app.shelf.items[0].name, "Quarterly report.pdf");
    // Keep a peek so the next press in Files can start another drag.
    assert!(!app.held && app.shelf_shown() && !app.shelf.dragging());
    let previous = app.popup.unwrap();
    assert_eq!(app.promote_popup, Some(previous));
    let _ = app.update(Message::PopupGone(previous));
    assert!(!app.held && app.popup.is_some() && app.popup_extra == app.shelf_extra());
    // Its title goes back to the card.
    app.motion.retarget(1., false, now);
    let mut ui = crate::native_test::Native::new(cosmic::iced::Size::new(
        app.frame().popup_width(),
        app.popup_height(),
    ));
    let pressed = click(&mut ui, &app, "activity-title");
    assert!(pressed.iter().any(|m| matches!(m, Message::Shelf(Msg::Back))));
    let pressed = click(&mut ui, &app, "activity-shelf-remove-1");
    assert!(pressed.iter().any(|m| matches!(m, Message::Shelf(Msg::Remove(1)))));
    let task = app.update(Message::Shelf(Msg::Remove(1)));
    assert_eq!(app.shelf.items.len(), 1);
    shelf_answer(&mut app, task);
    assert_eq!(app.shelf.items.len(), 1);
    let _ = app.update(Message::Shelf(Msg::Back));
    assert!(!app.shelf_shown());
    let task = app.update(Message::Shelf(Msg::Clear));
    assert!(app.shelf.items.is_empty());
    shelf_answer(&mut app, task);
    assert!(app.shelf.items.is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn shelf_drop_of_nothing_usable_closes_and_switched_off_ignores_drags() {
    use super::shelf::Msg;
    let mut app = app();
    app.kind = Kind::Idle;
    let _ = app.update(Message::Shelf(Msg::DragEnter));
    let _ = app.update(Message::Shelf(Msg::Dropped(b"mailto:someone@example.com".to_vec())));
    assert!(app.shelf.items.is_empty() && !app.shelf.open);

    let dir = shelf_fixture("off");
    let mut app = super::tests::app();
    app.kind = Kind::Idle;
    shelve(&mut app, &dir, false);
    app.snapshot.preferences.shelf = false;
    let _ = app.update(Message::Shelf(Msg::DragEnter));
    assert!(app.popup.is_none() && !app.shelf.dragging());
    let palette = app.palette();
    assert!(app.shelf_trailing(palette).is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn d8_an_island_follows_and_keeps_what_another_monitor_shelved() {
    use super::shelf::{Msg, Shelf};
    let dir = shelf_fixture("d8-follow");
    let store = dir.join("run").join("shelf.json");
    let mut left = app();
    left.kind = Kind::Idle;
    left.shelf = Shelf::at(Some(store.clone()));
    let mut right = app();
    right.kind = Kind::Idle;
    right.shelf = Shelf::at(Some(store.clone()));
    // The left island watches the shared list while the shelf is on.
    let palette_list = format!("file://{}", dir.join("Beach.png").display());
    let task = left.update(Message::Shelf(Msg::Dropped(palette_list.into_bytes())));
    shelf_answer(&mut left, task);
    let task = left.update(Message::Open);
    shelf_answer(&mut left, task);
    let first = left.popup.unwrap();
    assert!(left.shelf_shown() && !left.held);
    let report = format!("file://{}", dir.join("Quarterly report.pdf").display()).replace(' ', "%20");
    let task = right.update(Message::Shelf(Msg::Dropped(report.into_bytes())));
    shelf_answer(&mut right, task);
    // The right island's write kept the left one's picture.
    assert_eq!(right.shelf.items.len(), 2);
    // A new view sees the newest drop first. An open shelf keeps the
    // current item under the pointer when another monitor adds a file.
    let stored = Shelf::at(Some(store));
    let names: Vec<_> = stored.items.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["Quarterly report.pdf", "Beach.png"]);
    let task = left.update(Message::Shelf(Msg::StoreChanged));
    shelf_answer(&mut left, task);
    let names: Vec<_> = left.shelf.items.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["Beach.png", "Quarterly report.pdf"]);
    assert_eq!(left.shelf.selected, 0);
    assert_eq!(left.promote_popup, Some(first));
    let _ = left.update(Message::PopupGone(first));
    assert!(!left.held && left.popup_extra == left.shelf_extra());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn shelf_shows_from_the_idle_card_and_forgets_vanished_files() {
    use super::shelf::Msg;
    let dir = shelf_fixture("show");
    let mut app = app();
    app.kind = Kind::Idle;
    shelve(&mut app, &dir, false);
    app.popup = Some(window::Id::unique());
    app.held = true;
    app.motion.retarget(1., false, Instant::now());
    let mut ui = crate::native_test::Native::new(cosmic::iced::Size::new(
        app.frame().popup_width(),
        app.popup_height(),
    ));
    let pressed = click(&mut ui, &app, "activity-shelf");
    assert!(pressed.iter().any(|m| matches!(m, Message::Shelf(Msg::Show))));
    std::fs::remove_file(dir.join("Quarterly report.pdf")).unwrap();
    let task = app.update(Message::Shelf(Msg::Show));
    assert!(app.shelf_shown());
    // Shown at once as last known; the worker's look drops the gone file.
    assert_eq!(app.shelf.items.len(), 4);
    shelf_answer(&mut app, task);
    assert_eq!(app.shelf.items.len(), 3);
    assert!(app.shelf.items.iter().all(|i| i.name != "Quarterly report.pdf"));
    // A closed island puts the shelf away.
    let _ = app.destroy_popup();
    assert!(!app.shelf.open);
    // Choosing an activity leaves the shelf too.
    timed(&mut app, 72_000);
    app.kind = Kind::Idle;
    app.shelf.open = true;
    let _ = app.update(Message::Select(Kind::Music));
    assert_eq!(app.kind, Kind::Music);
    assert!(!app.shelf.open);
    let _ = std::fs::remove_dir_all(dir);
}

/// Starting the desktop keeps saying so until it answers; one that started
/// and stopped again, or never started, says why and where to look.
#[test]
fn start_waits_for_the_desktop_and_failures_say_why() {
    let mut app = app();
    let _ = app.update(Message::Backend(ClientEvent::Offline));
    let _ = app.update(Message::Start);
    let _ = app.update(Message::Started(Ok(())));
    assert!(
        app.starting,
        "systemd launching it isn't the desktop answering"
    );
    assert!(app.start_deadline.is_some());
    assert_eq!(app.content().title, "Starting Halcyon…");
    // A connection retry before it answers keeps waiting.
    let _ = app.update(Message::Backend(ClientEvent::Offline));
    assert!(app.starting);
    assert_eq!(app.content().title, "Starting Halcyon…");
    // Its answer ends the wait.
    let (tx, _rx) = tokio::sync::mpsc::channel(1);
    let _ = app.update(Message::Backend(ClientEvent::Connected(tx)));
    assert!(!app.starting && app.start_deadline.is_none() && app.problem.is_none());
    // No answer in time: it started but stopped again, and Settings opens
    // on Help.
    let _ = app.update(Message::Backend(ClientEvent::Offline));
    let _ = app.update(Message::Start);
    let _ = app.update(Message::Started(Ok(())));
    app.start_deadline = Some(Instant::now());
    let _ = app.update(Message::Wake(Duration::ZERO));
    assert!(!app.starting && app.start_deadline.is_none());
    assert_eq!(app.content().title, "Halcyon started but stopped again");
    assert_eq!(app.content().meta, "Settings › Help shows what went wrong");
    app.motion.retarget(1., false, Instant::now());
    let mut ui = crate::native_test::Native::new(cosmic::iced::Size::new(WIDTH, HEIGHT));
    assert!(matches!(
        click(&mut ui, &app, "activity-settings").as_slice(),
        [Message::Settings(HELP_PAGE)]
    ));
    assert!(matches!(
        click(&mut ui, &app, "activity-start").as_slice(),
        [Message::Start]
    ));
    // A start that failed keeps systemctl's first line.
    let _ = app.update(Message::Start);
    let _ = app.update(Message::Started(Err(super::first_line(
        "Failed to start halcyon.service: Unit halcyon.service not found.\nSee system logs for details.\n",
    )
    .unwrap())));
    assert_eq!(app.content().title, "Could not start Halcyon");
    assert_eq!(
        app.content().meta,
        "Failed to start halcyon.service: Unit halcyon.service not found."
    );
}

/// A calendar that couldn't refresh says why, when the desktop knows, and
/// offers Try again.
#[test]
fn calendar_error_card_says_why_and_tries_again() {
    let mut app = app();
    let (tx, mut rx) = tokio::sync::mpsc::channel(1);
    app.commands = Some(tx);
    app.kind = Kind::Calendar;
    app.snapshot.calendar = None;
    app.snapshot.calendar_problem = true;
    assert_eq!(app.content().title, "Calendar unavailable");
    assert_eq!(app.content().meta, "Could not refresh your calendar");
    app.snapshot.calendar_reason = Some("Your keyring is locked".into());
    assert_eq!(app.content().meta, "Your keyring is locked");
    app.motion.retarget(1., false, Instant::now());
    let mut ui = crate::native_test::Native::new(cosmic::iced::Size::new(WIDTH, HEIGHT));
    let sent = click(&mut ui, &app, "activity-calendar-retry");
    assert!(matches!(
        sent.as_slice(),
        [Message::Control(Command::RefreshCalendar)]
    ));
    for message in sent {
        let _ = app.update(message);
    }
    assert!(matches!(rx.try_recv(), Ok(Command::RefreshCalendar)));
    // The reason travels from the desktop, and an older desktop without it
    // still connects.
    let snapshot: bridge::Snapshot =
        serde_json::from_value(serde_json::to_value(&app.snapshot).unwrap()).unwrap();
    assert_eq!(
        snapshot.calendar_reason.as_deref(),
        Some("Your keyring is locked")
    );
    let mut older = serde_json::to_value(&app.snapshot).unwrap();
    older.as_object_mut().unwrap().remove("calendar_reason");
    let snapshot: bridge::Snapshot = serde_json::from_value(older).unwrap();
    assert_eq!(snapshot.calendar_reason, None);
    // A shown event has no Try again.
    app.snapshot.calendar_problem = false;
    assert!(
        ui.try_bounds(app.capsule(true), "activity-calendar-retry")
            .is_none()
    );
}

#[test]
fn pin_actions_reach_the_desktop_from_both_open_cards() {
    for (kind, id) in [
        (Kind::Music, "activity-pin-music"),
        (Kind::Messages, "activity-pin-messages"),
    ] {
        let mut app = app();
        let (tx, mut rx) = tokio::sync::mpsc::channel(4);
        app.commands = Some(tx);
        app.snapshot.preferences.media = true;
        app.snapshot.preferences.messages = true;
        app.snapshot.music = Some(music());
        app.snapshot.messages = Some(super::messages::project(&crate::messages::sample(), true));
        app.kind = kind;
        app.held = true;
        app.popup = Some(window::Id::unique());
        app.motion.retarget(1., false, Instant::now());
        app.popup_extra = app.live_extra();
        let size = cosmic::iced::Size::new(app.frame().popup_width(), app.popup_height());
        let mut ui = crate::native_test::Native::new(size);
        let bounds = ui.bounds(app.capsule(true), id);
        assert!(bounds.x >= 0. && bounds.x + bounds.width <= size.width + 1.);
        assert!(
            bounds.y >= 0. && bounds.y + bounds.height <= size.height + 1.,
            "{id} out of bounds {bounds:?} in {size:?}"
        );
        let messages = click(&mut ui, &app, id);
        assert!(
            messages.iter().any(|m| matches!(m, Message::Control(_))),
            "{id} produced {messages:?}"
        );
        for message in messages {
            let _ = app.update(message);
        }
        assert!(matches!(
            (kind, rx.try_recv().unwrap()),
            (Kind::Music, Command::PinMusic) | (Kind::Messages, Command::PinMessages)
        ));
        assert!(!app.held);
    }
}

/// Opens `kind`'s card as the pin test does, with every card's data.
fn open_card(kind: Kind) -> (Applet, tokio::sync::mpsc::Receiver<Command>) {
    let mut app = app();
    let (tx, rx) = tokio::sync::mpsc::channel(8);
    app.commands = Some(tx);
    app.snapshot.preferences.calendar = true;
    app.snapshot.preferences.system = true;
    app.snapshot.calendar = Some(bridge::Calendar {
        key: "meeting".into(),
        title: "Design review".into(),
        starts_at_ms: app.now_ms + 180_000,
        ends_at_ms: app.now_ms + 900_000,
        all_day: false,
        join: None,
        color: None,
    });
    app.snapshot.devices = vec![crate::devices::Device {
        id: "bt:1".into(),
        name: "Sony WH-1000XM5".into(),
        kind: crate::devices::Kind::Headphones,
        battery: Some(80),
        ..Default::default()
    }];
    if kind == Kind::Devices {
        app.devices.card = true;
    }
    app.kind = kind;
    app.held = true;
    app.popup = Some(window::Id::unique());
    app.motion.retarget(1., false, Instant::now());
    app.popup_extra = if kind == Kind::Devices {
        app.devices_extra()
    } else {
        app.live_extra()
    };
    (app, rx)
}

/// Presses `id` on the open card, inside it, and returns what reached the desktop.
fn press(app: &mut Applet, rx: &mut tokio::sync::mpsc::Receiver<Command>, id: &str) -> Command {
    let size = cosmic::iced::Size::new(app.frame().popup_width(), app.popup_height());
    let mut ui = crate::native_test::Native::new(size);
    let bounds = ui.bounds(app.capsule(true), id);
    assert!(
        bounds.x >= 0. && bounds.x + bounds.width <= size.width + 1.,
        "{id} {bounds:?} in {size:?}"
    );
    assert!(bounds.y >= 0. && bounds.y + bounds.height <= size.height + 1.);
    for message in click(&mut ui, app, id) {
        let _ = app.update(message);
    }
    rx.try_recv().unwrap_or_else(|_| panic!("{id} sent nothing"))
}

#[test]
fn focus_calendar_and_devices_pin_to_the_desktop() {
    for (kind, id) in [
        (Kind::Focus, "activity-pin-focus"),
        (Kind::Calendar, "activity-pin-calendar"),
        (Kind::Devices, "activity-pin-devices"),
    ] {
        let (mut app, mut rx) = open_card(kind);
        let sent = press(&mut app, &mut rx, id);
        assert!(
            matches!(
                (kind, &sent),
                (Kind::Focus, Command::PinFocus)
                    | (Kind::Calendar, Command::PinCalendar)
                    | (Kind::Devices, Command::PinDevices)
            ),
            "{id} sent {sent:?}"
        );
        assert!(!app.held, "pinning closes the island");
    }
    // The open device list also leads to pairing.
    let (mut app, mut rx) = open_card(Kind::Devices);
    let size = cosmic::iced::Size::new(app.frame().popup_width(), app.popup_height());
    let mut ui = crate::native_test::Native::new(size);
    ui.capture(app.capsule(true), &cosmic::Theme::dark(), "island-devices-list");
    let messages = click(&mut ui, &app, "activity-system-settings");
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, Message::SystemSettings(system::Source::Bluetooth))),
        "{messages:?}"
    );
    for message in messages {
        let _ = app.update(message);
    }
    assert!(rx.try_recv().is_err(), "settings opens on its own, not through the desktop");
}

#[test]
fn island_focus_offers_the_desktop_cards_controls() {
    // Ready: the card's other lengths; the ring already shows the current one.
    let (mut app, mut rx) = open_card(Kind::Focus);
    let size = cosmic::iced::Size::new(app.frame().popup_width(), app.popup_height());
    let mut ui = crate::native_test::Native::new(size);
    ui.capture(app.capsule(true), &cosmic::Theme::dark(), "island-focus-ready");
    assert!(ui.try_bounds(app.capsule(true), "activity-focus-25").is_none(), "25 is current");
    assert!(ui.try_bounds(app.capsule(true), "activity-focus-15").is_some());
    let sent = press(&mut app, &mut rx, "activity-focus-50");
    assert!(
        matches!(&sent, Command::FocusMinutes { key, minutes: 50 } if key == "focus-1"),
        "{sent:?}"
    );
    // Running: Skip and Stop, for this session.
    let (mut app, mut rx) = open_card(Kind::Focus);
    app.snapshot.focus.ready = false;
    app.snapshot.focus.running = true;
    app.snapshot.focus.ends_at_ms = Some(app.now_ms + 600_000);
    let sent = press(&mut app, &mut rx, "activity-focus-skip");
    assert!(matches!(&sent, Command::FocusSkip { key } if key == "focus-1"), "{sent:?}");
    let (mut app, mut rx) = open_card(Kind::Focus);
    app.snapshot.focus.ready = false;
    app.snapshot.focus.running = false;
    let sent = press(&mut app, &mut rx, "activity-focus-stop");
    assert!(matches!(&sent, Command::FocusStop { key } if key == "focus-1"), "{sent:?}");
    let size = cosmic::iced::Size::new(app.frame().popup_width(), app.popup_height());
    let mut ui = crate::native_test::Native::new(size);
    for theme in [cosmic::Theme::dark()] {
        ui.capture(app.capsule(true), &theme, "island-focus-paused");
    }
}

#[test]
fn the_timer_card_turns_the_timer_into_a_focus_session() {
    let (mut app, mut rx) = open_card(Kind::Timer);
    app.snapshot.timer = Some(super::timer::Timer::start(600_000, app.now_ms));
    app.popup_extra = app.live_extra();
    let size = cosmic::iced::Size::new(app.frame().popup_width(), app.popup_height());
    crate::native_test::Native::new(size).capture(
        app.capsule(true),
        &cosmic::Theme::dark(),
        "island-timer-focus",
    );
    let sent = press(&mut app, &mut rx, "activity-timer-focus");
    assert!(matches!(sent, Command::TimerToFocus), "{sent:?}");
    assert!(!app.held, "the island closes for the desktop to place Focus");
}

#[test]
fn a_focused_peek_expands_without_replacing_the_popup_and_closes_on_focus_loss() {
    let (mut a, _rx) = listening();
    timed(&mut a, 15_000);
    a.snapshot.quiet = Some(false);
    a.snapshot.music_source = Some("player".into());
    a.snapshot.reduced_motion = false;
    a.supported = true;
    a.display = Some((1200, 800));
    let _ = a.update(Message::Open);
    let peek = a.popup.unwrap();
    let initial_surface = a.surface_height();
    let initial = a.outline_bottom();
    let now = Instant::now();
    let _ = a.update(Message::Frame(now + Duration::from_secs(1)));
    let _ = a.update(Message::Enter(true));
    let _ = a.update(Message::Focused(peek));
    let _ = a.update(Message::Live(live::Msg::Player("track-1".into())));
    assert!(a.held && a.in_player() && a.promote_popup.is_none());
    assert_eq!(a.popup, Some(peek));
    assert!(a.surface_height() > initial_surface);
    let child = a.expansion().unwrap();
    assert_ne!(child.id, peek);
    assert_eq!(child.preview_height, initial_surface);
    assert!(!child.ready);
    let detail = child.id;
    let _ = a.update(Message::Leave(true));
    let _ = a.update(Message::FocusLost(peek));
    assert!(a.held && a.motion.target() == 1.);
    let _ = a.update(Message::Focused(detail));
    assert!(!a.expansion().unwrap().ready);
    let _ = a.update(Message::ExpansionDrawn(detail));
    let _ = a.update(Message::Enter(true));
    assert!(a.expansion().unwrap().ready);
    let height = &a.resize.as_ref().unwrap().height;
    assert_eq!(height.value, initial);
    assert!(height.active());
    let end = height.target();
    let _ = a.update(Message::Frame(now + Duration::from_millis(1060)));
    let height = &a.resize.as_ref().unwrap().height;
    assert!(height.value > initial && height.value < end);
    let room = a.surface_height();
    let _ = a.update(Message::Frame(now + Duration::from_secs(2)));
    assert_eq!(a.resize.as_ref().unwrap().height.value, end);
    let _ = a.update(Message::Leave(true));
    assert!(a.leave_deadline.is_none());
    let _ = a.update(Message::FocusLost(window::Id::unique()));
    assert!(a.popup_focused && a.held);
    let _ = a.update(Message::FocusLost(peek));
    assert!(a.popup_focused && a.held);
    let _ = a.update(Message::FocusLost(detail));
    assert!(!a.popup_focused && !a.held);
    assert_eq!(a.surface_height(), room);
    let _ = a.update(Message::Frame(now + Duration::from_secs(3)));
    assert!(a.popup.is_none());
}

#[test]
fn a_quick_exit_after_expanding_a_peek_does_not_keep_the_parent_hovered() {
    use cosmic::iced::{Event, Point, Size};
    let mut a = app();
    timed(&mut a, 15_000);
    a.snapshot.reduced_motion = true;
    a.supported = true;
    a.display = Some((1200, 800));
    let _ = a.update(Message::Open);
    let root = a.popup.unwrap();
    let _ = a.update(Message::Enter(true));
    let _ = a.update(Message::Focused(root));
    let _ = a.update(Message::Hold);
    let child = a.expansion().unwrap().id;
    let _ = a.update(Message::FocusLost(root));
    let _ = a.update(Message::Focused(child));
    assert!(a.held && !a.hovered && !a.popup_entered);
    let _ = a.update(Message::ExpansionDrawn(window::Id::unique()));
    let mut ui = crate::native_test::Native::new(Size::new(a.popup_width(), a.surface_height()));
    let start = Instant::now();
    for frame in 0..3 {
        let (messages, _) = ui.event(
            a.view_window(child),
            Event::Window(window::Event::RedrawRequested(start + Duration::from_millis(frame * 16))),
            Point::new(120., 32.),
        );
        assert!(!messages.iter().any(|m| matches!(m, Message::Frame(_))));
        assert_eq!(
            messages.iter().any(|m| matches!(m, Message::ExpansionDrawn(id) if *id == child)),
            frame == 1,
        );
        for message in messages {
            let _ = a.update(message);
        }
        assert_eq!(a.expansion().unwrap().ready, frame >= 1);
    }
    // Leaving directly from the old preview can skip CursorEntered on
    // the new window. Focus loss must still dismiss both.
    let _ = a.update(Message::FocusLost(child));
    assert!(a.popup.is_none() && a.expansion().is_none());
    let _ = a.update(Message::Hold);
    let direct = a.popup.unwrap();
    assert_ne!(direct, root);
    assert!(a.expansion().is_none() && a.held);
    let _ = a.update(Message::PopupGone(root));
    let _ = a.update(Message::PopupGone(child));
    assert_eq!(a.popup, Some(direct));
}

#[test]
fn the_music_card_edge_moves_continuously_in_both_panel_styles() {
    fn edge(a: &Applet) -> f32 {
        let height = &a.resize.as_ref().unwrap().height;
        a.outline_bottom() + (height.value - height.target())
    }

    for attached in [true, false] {
        let (mut a, _rx) = listening();
        timed(&mut a, 15_000);
        a.snapshot.quiet = Some(false);
        a.snapshot.music_source = Some("player".into());
        a.snapshot.reduced_motion = false;
        a.supported = true;
        a.panel_frame.attached = attached;
        a.display = Some((1200, 800));
        let _ = a.update(Message::Open);
        let peek = a.popup.unwrap();
        let mut time = Instant::now() + Duration::from_secs(1);
        let _ = a.update(Message::Frame(time));
        let _ = a.update(Message::Enter(true));
        let _ = a.update(Message::Focused(peek));
        let compact = a.outline_bottom();
        for expand in [true, false] {
            let before = edge(&a);
            let action = if expand {
                live::Msg::Player("track-1".into())
            } else {
                live::Msg::Back
            };
            let _ = a.update(Message::Live(action));
            let after = a.outline_bottom();
            assert_eq!(a.in_player(), expand);
            assert!(if expand { after > before } else { after == compact });
            // The first frame after the controls change must share the old
            // bottom edge, even when their inner padding differs.
            assert_eq!(edge(&a), before);
            let mut previous = before;
            for _ in 0..18 {
                time += Duration::from_millis(16);
                let _ = a.update(Message::Frame(time));
                let current = edge(&a);
                assert!((previous.min(after)..=previous.max(after)).contains(&current));
                previous = current;
            }
            assert_eq!(previous, after);
            assert_eq!(a.popup, Some(peek));
        }
    }
}

#[test]
fn island_resize_keeps_the_surface_and_settles_after_an_interruption() {
    let mut a = app();
    a.kind = Kind::Idle;
    a.supported = true;
    a.snapshot.reduced_motion = false;
    let _ = a.update(Message::Hold);
    let id = a.popup.unwrap();
    let opened = Instant::now() + Duration::from_secs(1);
    let _ = a.update(Message::Frame(opened));
    let start = a.outline_bottom();
    let surface = a.surface_height();
    let _ = a.update(Message::Choose);
    let end = a.outline_bottom();
    assert!(end > start);
    let _ = a.update(Message::Frame(opened + Duration::from_millis(56)));
    let current = a.resize.as_ref().unwrap().height.value;
    assert!(current > start && current < end);
    let _ = a.update(Message::Choose);
    let resize = a.resize.as_ref().unwrap();
    assert!(surface >= end);
    assert_eq!(a.surface_height(), surface);
    assert_eq!(resize.height.value, current);
    assert_eq!(resize.height.target(), start);
    let _ = a.update(Message::Frame(Instant::now() + Duration::from_secs(2)));
    let resize = a.resize.as_ref().unwrap();
    assert!(!resize.height.active());
    assert_eq!(a.surface_height(), surface);
    assert_eq!(resize.height.value, start);
    assert_eq!(a.popup, Some(id));
    let _ = a.update(Message::Close);
    assert!(a.motion.active());
    let mut snapshot = a.snapshot.clone();
    snapshot.reduced_motion = true;
    let _ = a.update(Message::Backend(ClientEvent::Snapshot(snapshot)));
    assert!(a.popup.is_none() && a.resize.is_none());
}

#[test]
fn island_popup_follows_its_logical_display_and_preserves_control_positions() {
    use cosmic::iced::Size;
    for attached in [false, true] {
        for (w, h) in [(360, 540), (800, 360), (1280, 720), (2560, 1440)] {
            let mut a = app();
            a.supported = true;
            a.panel_frame.attached = attached;
            a.display = Some((w, h));
            a.kind = Kind::Idle;
            a.snapshot.reduced_motion = true;
            let _ = a.update(Message::Hold);
            let mut ui =
                crate::native_test::Native::new(Size::new(a.popup_width(), a.popup_height()));
            let base = ui.bounds(a.capsule(true), "activity-timer");
            assert!(base.width >= 32. && base.x >= 0.);
            for progress in [0.55, 0.72, 0.9, 1.] {
                a.motion.retarget(progress, false, Instant::now());
                assert_eq!(base, ui.bounds(a.capsule(true), "activity-timer"));
            }
            for key in [
                "activity-timer",
                "activity-shelf",
                "activity-dnd",
                "activity-preferences",
            ] {
                let Some(rect) = ui.try_bounds(a.capsule(true), key) else {
                    continue;
                };
                // Settings is a title line button, as small as Collapse.
                let least = if key == "activity-preferences" { 28. } else { 32. };
                assert!(
                    rect.width >= least && rect.x + rect.width <= a.popup_width(),
                    "{w} {attached} {key} {rect:?}"
                );
            }
            ui.capture(
                a.capsule(true),
                &cosmic::Theme::dark(),
                &format!("island-{w}-{attached}"),
            );
            let id = a.popup;
            let _ = a.update(Message::Choose);
            assert!(a.popup_width() <= w as f32 - 16.);
            assert!(a.popup_height() <= h as f32 - 16.);
            let mut ui =
                crate::native_test::Native::new(Size::new(a.popup_width(), a.popup_height()));
            let timer = ui.bounds(a.capsule(true), "activity-choice-timer");
            assert!(timer.width > 160. && timer.y + timer.height <= a.popup_height());
            let _ = a.update(Message::Key(keyboard::Key::Named(
                keyboard::key::Named::Escape,
            )));
            assert_eq!(a.popup, id);
            assert!(a.held && !a.chooser);
        }
    }
}

#[test]
fn holding_an_attached_island_waits_for_button_release_and_cancels_outside() {
    use cosmic::iced::{Event, Point, Size, mouse};
    let mut a = app();
    a.kind = Kind::Idle;
    a.supported = true;
    a.panel_frame.attached = true;
    a.snapshot.reduced_motion = true;
    let _ = a.update(Message::Open);
    let mut ui = crate::native_test::Native::new(Size::new(a.popup_width(), a.popup_height()));
    let slot = Point::new(a.popup_width() / 2., 14.);
    let mut hold = |event, at| {
        ui.event(a.capsule(true), Event::Mouse(event), at)
            .0
            .iter()
            .any(|msg| matches!(msg, Message::Hold))
    };
    let press = mouse::Event::ButtonPressed(mouse::Button::Left);
    let release = mouse::Event::ButtonReleased(mouse::Button::Left);
    assert!(!hold(press, slot));
    assert!(!hold(release, Point::new(0., 2.)));
    assert!(!hold(press, slot));
    assert!(!hold(mouse::Event::CursorLeft, slot));
    assert!(!hold(mouse::Event::CursorEntered, slot));
    assert!(!hold(release, slot));
    assert!(!hold(press, slot));
    assert!(hold(release, slot));
    assert!(!hold(release, slot));
}

#[test]
fn island_diagonal_crossing_keeps_a_peek_alive_without_expanding_hit_targets() {
    use cosmic::iced::{Event, Point, Size, mouse};
    let mut a = app();
    a.kind = Kind::Idle;
    a.supported = true;
    a.panel_frame.attached = true;
    a.snapshot.preferences.style = preferences::IslandStyle::Dark;
    a.core.applet.background = cosmic::applet::cosmic_panel_config::CosmicPanelBackground::Light;
    let _ = a.update(Message::Open);
    a.motion.retarget(0.25, false, Instant::now());
    let mut ui = crate::native_test::Native::new(Size::new(a.popup_width(), a.popup_height()));
    let x = a.popup_width() / 2.;
    let mut move_to = |a: &mut Applet, position: Point| {
        let (messages, _) = ui.event(
            a.capsule(true),
            Event::Mouse(mouse::Event::CursorMoved { position }),
            position,
        );
        for message in messages {
            let _ = a.update(message);
        }
    };
    for at in [
        Point::new(x, 14.),
        Point::new(x + 64., a.frame().bar() + 3.),
        Point::new(x + 130., 94.),
    ] {
        move_to(&mut a, at);
        assert!(a.hovered && a.leave_deadline.is_none() && !a.held);
    }
    move_to(&mut a, Point::new(1., 2.));
    assert!(a.leave_deadline.is_some());
    let _ = a.update(Message::FocusLost(a.popup.unwrap()));
    assert!(a.motion.target() > 0.);
    move_to(&mut a, Point::new(x, 16.));
    assert!(a.leave_deadline.is_none());
    let _ = a.update(Message::Key(keyboard::Key::Named(
        keyboard::key::Named::ArrowDown,
    )));
    assert!(a.held);
}

#[test]
fn a_click_expands_the_peek_without_moving_controls_and_opens_focus() {
    use cosmic::iced::Size;
    for attached in [false, true] {
        let mut island = app();
        island.supported = true;
        island.panel_frame.attached = attached;
        island.kind = Kind::Idle;
        island.snapshot.reduced_motion = true;
        let _ = island.update(Message::Open);
        let peek = island.popup_height();
        assert_eq!(island.surface_height(), peek);
        let mut ui = crate::native_test::Native::new(Size::new(island.popup_width(), peek));
        let first = ui.bounds(island.capsule(true), "activity-timer");
        let _ = island.update(Message::Hold);
        let _ = island.update(Message::PopupGone(island.promote_popup.unwrap()));
        let expanded = island.popup_height();
        assert_eq!(expanded, peek, "Focus has a button, so no row either");
        let mut ui = crate::native_test::Native::new(Size::new(island.popup_width(), expanded));
        assert_eq!(first, ui.bounds(island.capsule(true), "activity-timer"));
        assert!(ui.try_bounds(island.capsule(true), "activity-also-focus").is_none());
        let popup = island.popup;
        for message in click(&mut ui, &island, "activity-focus") {
            let _ = island.update(message);
        }
        assert_eq!(island.kind, Kind::Focus);
        assert!(!island.snapshot.focus.running && island.held);
        assert_eq!(island.popup, popup);
    }
}

#[test]
fn the_expanded_island_surfaces_other_activities_without_leaking_meeting_titles() {
    use cosmic::iced::Size;
    for attached in [false, true] {
        for (width, height) in [(360, 320), (800, 560), (1440, 900)] {
            let mut island = app();
            island.supported = true;
            island.panel_frame.attached = attached;
            island.snapshot.reduced_motion = true;
            island.display = Some((width, height));
            island.snapshot.music = Some(music());
            island.snapshot.quiet = Some(false);
            island.snapshot.calendar = Some(bridge::Calendar {
                key: "event".into(),
                title: "Design review".into(),
                starts_at_ms: island.now_ms + 240_000,
                ends_at_ms: island.now_ms + 1_000_000,
                all_day: false,
                join: None,
                color: None,
            });
            copying(&mut island);
            island.kind = Kind::Music;
            let _ = island.update(Message::Hold);
            let height = island.popup_height();
            assert!(height <= island.surface_height());
            assert!(island.surface_height() <= island.display.unwrap().1 as f32 - 16.);
            let mut ui = crate::native_test::Native::new(Size::new(island.popup_width(), height));
            let play = ui.bounds(island.capsule(true), "activity-pause");
            let row = ui.bounds(island.capsule(true), "activity-also-transfer");
            assert!(row.y >= play.y + play.height && row.y + row.height <= height);
            assert!(ui.duplicate_ids(island.capsule(true)).is_empty());
            let cal = ui.try_bounds(island.capsule(true), "activity-also-calendar");
            if width >= 800 {
                assert_eq!(
                    island.visible_clock_interval(),
                    Some(Duration::from_secs(60))
                );
                let cal = cal.unwrap();
                assert!(cal.y >= row.y + row.height && cal.y + cal.height <= height);
                assert!(
                    ui.all_text(island.capsule(true))
                        .iter()
                        .any(|s| s == "Design review")
                );
                ui.capture(
                    island.capsule(true),
                    &cosmic::Theme::dark(),
                    &format!("island-dashboard-{width}-{attached}"),
                );
                island.snapshot.quiet = Some(true);
                assert!(
                    !ui.all_text(island.capsule(true))
                        .iter()
                        .any(|s| s == "Design review")
                );
            }
            for message in click(&mut ui, &island, "activity-also-transfer") {
                let _ = island.update(message);
            }
            assert_eq!(island.kind, Kind::Transfer);
        }
    }
}

mod file_shelf;
mod live_activities;
mod rebuild;

#[test]
fn player_expands_in_place_with_lyrics_transport_and_no_stale_requests() {
    use bridge::media::{BARS, Reply};
    let (mut a, mut rx) = listening();
    timed(&mut a, 67_000);
    a.snapshot.quiet = Some(false);
    a.snapshot.music_levels = true;
    a.snapshot.music_local = true;
    a.snapshot.music_album = "Solstice".into();
    a.snapshot.music.as_mut().unwrap().artist = "Aura".into();
    a.snapshot.preferences.style = preferences::IslandStyle::Dark;
    a.snapshot.reduced_motion = false;
    a.snapshot.music_source = Some("player".into());
    artwork(&mut a);
    a.display = Some((1024,768));
    a.popup = Some(window::Id::unique());
    a.held = true;
    a.capture_source();
    let mut ui = regrow(&mut a);
    let action = click(&mut ui,&a,"activity-expand-player");
    ui.capture(a.capsule(true),&cosmic::Theme::dark(),"island-music");
    let _ = a.update(action.into_iter().next().unwrap());
    assert!(matches!(rx.try_recv(),Ok(Command::InspectTrack{key:Some(k),lyrics_at:None}) if k=="track-1"));
    let mut ui = regrow(&mut a);
    assert!(a.in_player());
    for id in ["activity-previous","activity-pause","activity-next","activity-outputs","activity-artwork","player-lyrics"] {
        let rect=ui.bounds(a.capsule(true),id);
        assert!(rect.width>=30. && rect.y+rect.height<=a.popup_height() && rect.x+rect.width<=a.popup_width(),"{id} {rect:?}");
    }
    assert!(ui.duplicate_ids(a.capsule(true)).is_empty());
    let _=a.update(Message::Backend(ClientEvent::Player(Reply::Levels{
        key:"track-1".into(),bars:std::array::from_fn::<_,BARS,_>(|i|((i*41+65)%245) as u8)
    })));
    let action=click(&mut ui,&a,"player-lyrics");
    let _=a.update(action.into_iter().next().unwrap());
    assert!(matches!(rx.try_recv(),Ok(Command::InspectTrack{lyrics_at:Some(at),..}) if at>=67_000));
    let _=a.update(Message::Backend(ClientEvent::Player(Reply::Lyrics{
        key:"track-1".into(),
        lines:Some(bridge::lyrics::Excerpt{from_ms:60_000,to_ms:69_000,line:"Last light on the water".into(),next:"We follow the shore home".into()})
    })));
    let mut ui = regrow(&mut a);
    let words=ui.all_text(a.capsule(true));
    assert!(words.iter().any(|s|s=="Last light on the water"),"{words:?}");
    ui.capture(a.capsule(true),&cosmic::Theme::dark(),"island-player");
    assert!(rx.try_recv().is_err());
    let _=a.update(Message::Key(keyboard::Key::Named(keyboard::key::Named::ArrowRight)));
    assert!(matches!(rx.try_recv(),Ok(Command::Seek{position_ms,..}) if position_ms>=72_000));
    assert!(matches!(rx.try_recv(),Ok(Command::InspectTrack{lyrics_at:Some(at),..}) if at>=72_000));
    let _=a.update(Message::Live(live::Msg::Outputs));
    assert_eq!(a.ui.view, live::View::Outputs);
    assert!(matches!(rx.try_recv(),Ok(Command::InspectTrack{key:None,..})));
    let _=a.update(Message::Live(live::Msg::Back));
    assert!(a.in_player());
    assert!(matches!(rx.try_recv(),Ok(Command::InspectTrack{lyrics_at:Some(at),..}) if at>=72_000));
    let _=a.update(Message::Live(live::Msg::Back));
    assert!(matches!(rx.try_recv(),Ok(Command::InspectTrack{key:None,..})));
    assert!(!a.in_player());
    let _=a.update(Message::Live(live::Msg::Player("invalid".into())));
    assert!(!a.in_player() && rx.try_recv().is_err());
    a.snapshot.quiet=Some(true);
    let _=a.update(Message::Live(live::Msg::Player("track-1".into())));
    assert!(!a.in_player() && rx.try_recv().is_err());
}

#[test]
fn sharing_hides_open_card_queues_no_reveals_and_rejects_old_actions() {
    if crate::displays::test_support::isolated(
        "activity_island::tests::sharing_hides_open_card_queues_no_reveals_and_rejects_old_actions",
    ) {
        return;
    }
    let mut a = app();
    a.supported = true;
    a.snapshot.quiet = Some(false);
    a.snapshot.preferences.reveals = true;
    a.popups = Some(true);
    let _ = a.update(Message::Notes(notifications::Event::Ready(true)));
    notify(
        &mut a,
        note(1, "Mail", "", "Budget discussion", "Project Iris"),
    );
    let _ = a.update(Message::Hold);
    let old = a.popup.unwrap();
    crate::screen_sharing::set(true).unwrap();
    let _ = a.update(Message::SharingChanged);
    assert!(a.sharing && a.popup.is_none());
    let mut ui = crate::native_test::Native::new(cosmic::iced::Size::new(450., 200.));
    assert!(ui.all_text(a.view_window(old)).is_empty());
    ui.text_bounds(a.view(), "Screen sharing");
    let (tx, mut rx) = tokio::sync::mpsc::channel(4);
    a.commands = Some(tx);
    let _ = a.update(Message::Control(Command::PinMessages));
    let _ = a.update(Message::Shelf(shelf::Msg::DragEnter));
    let _ = a.update(Message::Hold);
    let _ = a.update(Message::ShowNotes);
    notify(
        &mut a,
        note(3, "Chat", "", "Another private message", "Private"),
    );
    assert!(rx.try_recv().is_err());
    assert!(a.popup.is_none() && !a.shelf.dragging() && a.pending.is_empty());
    assert!(ui.all_text(a.view()).iter().all(|s| !s.contains("Private")));
    let (new, _) = Applet::init(Core::default(), ());
    assert!(new.sharing);
    crate::screen_sharing::set(false).unwrap();
    let _ = a.update(Message::SharingChanged);
    assert!(!a.sharing && a.pending.is_empty() && a.popup.is_none());
    let _ = a.update(Message::Hold);
    assert!(a.popup.is_some());
}
