use super::*;
use transfers::{Outcome, Update};

fn launcher(id: &str, progress: f64) -> Update {
    Update {
        key: format!("launcher:{id}.desktop"),
        app: "Files".into(),
        desktop: Some(format!("{id}.desktop")),
        progress: Some(progress),
        owners: vec![("Files".into(), id.into())],
        visible: Some(true),
        ..Default::default()
    }
}

fn send(app: &mut Applet, update: Update) {
    let _ = app.update(Message::Live(live::Msg::Transfer(update)));
}

fn press(app: &mut Applet, id: &str) {
    let mut ui = regrow(app);
    for msg in click(&mut ui, app, id) {
        let _ = app.update(msg);
    }
}

#[test]
fn matching_launcher_and_notification_share_one_activity_in_either_order() {
    for first in [false, true] {
        let mut app = app();
        let mut note = progress_note(9, "Files", 29);
        note.entry = "org.example.Files".into();
        if first {
            send(&mut app, launcher(&note.entry, 0.29));
        }
        notify(&mut app, note.clone());
        send(&mut app, launcher(&note.entry, 0.31));
        let job = app.ui.jobs.for_note(9).unwrap();
        assert_eq!(job.desktop.as_deref(), Some("org.example.Files.desktop"));
        assert_eq!(job.percent(), 29);
        assert_eq!(app.ui.jobs.running(), 1);
        assert_eq!(app.presented_kinds(), [Kind::Transfer]);
        assert_eq!(app.automatic_kind(), Kind::Transfer);
        assert!(app.note(9).is_some(), "the original stays actionable");
        note.id = 10;
        notify(&mut app, note.clone());
        assert_eq!(app.ui.jobs.running(), 2, "two individual notifications");
        send(&mut app, launcher("other.Files", 0.29));
        assert_eq!(
            app.ui.jobs.running(),
            3,
            "an unrelated app with the same display name"
        );
        note.progress = Some(100);
        notify(&mut app, note);
        assert_eq!(app.ui.jobs.running(), 2);
        assert!(app.ui.jobs.for_note(10).unwrap().done());
        assert!(!app.ui.jobs.for_note(9).unwrap().done());
    }
}

#[test]
fn different_progress_and_unverified_owners_are_not_folded_together() {
    let mut app = app();
    send(&mut app, launcher("org.example.Files", 0.82));
    let mut note = progress_note(5, "Files", 82);
    notify(&mut app, note.clone());
    assert_eq!(app.ui.jobs.running(), 2);
    note.entry = "org.example.Files".into();
    note.progress = Some(20);
    notify(&mut app, note.clone());
    assert_eq!(app.ui.jobs.running(), 2);
    send(&mut app, launcher("org.example.Files", 0.21));
    assert_eq!(
        app.ui.jobs.running(),
        1,
        "the launcher was last to catch up"
    );
    send(&mut app, launcher("org.example.Files", 0.81));
    assert_eq!(app.ui.jobs.running(), 1, "the aggregate stays linked");
}

#[test]
fn a_browser_launcher_is_an_aggregate_while_files_stay_distinct() {
    for first in [false, true] {
        let mut app = app();
        let update = launcher("firefox", 0.34);
        if first {
            send(&mut app, update.clone());
            let _ = app.update(Message::Hold);
        }
        let mut file = download(100, None, false, false);
        send(&mut app, file.clone());
        send(&mut app, update.clone());
        assert_eq!(app.ui.jobs.running(), 1);
        assert_eq!(
            app.content().title,
            "Downloading",
            "unknown privacy hides the name"
        );
        file.key = "download:42".into();
        file.file.as_mut().unwrap().name = "Another file".into();
        send(&mut app, file);
        send(&mut app, update);
        assert_eq!(app.ui.jobs.running(), 2);
        let _ = app.update(Message::Wake(transfers::DONE));
        assert_eq!(app.ui.jobs.running(), 2);
    }
}

#[test]
fn a_failure_correctly_identifies_its_source_even_when_other_work_continues() {
    let (mut app, _) = revealing();
    send(&mut app, launcher("example.Export", 0.13));
    notify(&mut app, progress_note(4, "Sync", 91));
    settle(&mut app);
    close(&mut app);
    let mut failed = progress_note(4, "Sync", 100);
    failed.outcome = Some(Outcome::Failed);
    notify(&mut app, failed.clone());
    assert!(app.popup.is_some() && app.kind == Kind::Transfer);
    let c = app.content();
    assert_eq!(
        (c.title.as_str(), c.meta.as_str()),
        ("Transfer failed", "Sync")
    );
    assert_eq!(c.progress, None);
    let mut ui = regrow(&mut app);
    assert!(
        ui.try_bounds(app.capsule(true), "activity-transfer-open")
            .is_some()
    );
    ui.capture(
        app.capsule(true),
        &cosmic::Theme::dark(),
        "island-transfer-failed",
    );
    let target = app.ui.jobs.for_note(4).unwrap().target;
    close(&mut app);
    notify(&mut app, failed);
    assert!(app.popup.is_none(), "do not reannounce the same failure");
    let _ = app.update(Message::Live(live::Msg::TransferDismiss(target)));
    assert_eq!(app.ui.jobs.running(), 1);
    assert!(app.ui.jobs.for_note(4).is_none());
}

#[test]
fn a_secondary_transfer_only_warns_for_the_task_it_names() {
    let mut app = app();
    app.supported = true;
    app.display = Some((800, 560));
    app.snapshot.reduced_motion = true;
    app.snapshot.music = Some(music());
    send(&mut app, launcher("example.Export", 0.41));
    app.kind = Kind::Music;
    let _ = app.update(Message::Hold);
    let theme = cosmic::Theme::dark();
    let mut row = crate::native_test::Native::new(cosmic::iced::Size::new(416., overview::ROW));
    let secondary = |app: &Applet| app.secondary_view(app.palette(), 1., overview::ROW);
    assert!(row.all_text(secondary(&app)).iter().any(|s| s == "41%"));
    let running = row.render(secondary(&app), &theme);

    notify(&mut app, progress_note(4, "Sync", 91));
    let mut failed = progress_note(4, "Sync", 100);
    failed.outcome = Some(Outcome::Failed);
    notify(&mut app, failed);
    assert!(app.ui.jobs.for_note(4).unwrap().failed());
    assert!(
        running == row.render(secondary(&app), &theme),
        "another task's failure must not recolor the running job"
    );
    let mut ui = regrow(&mut app);
    ui.capture(app.capsule(true), &theme, "island-unrelated-failure");
    press(&mut app, "activity-also-transfer");
    let mut ui = regrow(&mut app);
    assert!(
        ui.all_text(app.capsule(true))
            .iter()
            .any(|s| s == "1 failed")
    );
    ui.capture(app.capsule(true), &theme, "island-aggregate-failure");
}

#[test]
fn a_new_notification_owner_cannot_finish_or_open_the_previous_run() {
    let mut app = app();
    notify(&mut app, progress_note(9, "Files", 40));
    let target = app.ui.jobs.for_note(9).unwrap().target;
    let mut other = note(9, "Mail", "", "Sync unavailable", "");
    other.outcome = Some(Outcome::Failed);
    notify(&mut app, other);
    assert!(app.ui.jobs.is_empty());
    notify(&mut app, progress_note(9, "Files", 20));
    assert_ne!(app.ui.jobs.for_note(9).unwrap().target, target);
    let _ = app.update(Message::Hold);
    let popup = app.popup;
    let _ = app.update(Message::Live(live::Msg::TransferOpen(target)));
    assert!(app.held && app.popup == popup && app.note(9).is_some());
    assert_eq!(app.ui.jobs.running(), 1);
}

#[test]
fn live_list_reaches_each_task_without_switching_the_card_under_the_pointer() {
    for attached in [false, true] {
        let mut app = app();
        app.supported = true;
        app.display = Some((800, 560));
        app.panel_frame.attached = attached;
        app.snapshot.quiet = Some(false);
        app.snapshot.reduced_motion = true;
        send(&mut app, launcher("example.Export", 0.41));
        let _ = app.update(Message::Hold);
        let popup = app.popup;
        let first = app.ui.job;
        let original = regrow(&mut app).bounds(app.capsule(true), "activity-transfer-open");
        send(&mut app, download(2_400_000, None, false, false));
        let mut ui = regrow(&mut app);
        assert_eq!(
            original,
            ui.bounds(app.capsule(true), "activity-transfer-open")
        );
        let all = ui.bounds(app.capsule(true), "activity-job-list");
        assert!(all.y >= original.y + original.height && all.y + all.height <= app.popup_height());
        assert_eq!(app.ui.job, first);
        assert_eq!(app.content().title, "Files");
        let mut note = progress_note(9, "Sync", 82);
        note.default = false;
        note.title = "Syncing the archive".into();
        notify(&mut app, note);
        press(&mut app, "activity-job-list");
        assert_eq!(app.ui.view, live::View::Jobs);
        let mut ui = regrow(&mut app);
        let text = ui.all_text(app.capsule(true));
        assert!(text.iter().any(|t| t == "Syncing the archive"));
        assert!(text.iter().any(|t| t == "2.4 MB"));
        assert!(text.iter().any(|t| t == "41%"));
        assert!(ui.duplicate_ids(app.capsule(true)).is_empty());
        let rows: Vec<_> = (0..3)
            .map(|i| ui.bounds(app.capsule(true), &format!("activity-job-{i}")))
            .collect();
        let mut reached = Vec::new();
        for _ in 0..10 {
            use cosmic::iced::advanced::widget::operation::focusable::focus_next;
            ui.operate(app.capsule(true), Box::new(focus_next::<()>()));
            if let Some(target) = ui.focused(app.capsule(true))
                && rows.contains(&target)
                && !reached.contains(&target)
            {
                reached.push(target);
            }
        }
        assert_eq!(reached, rows);
        ui.capture(
            app.capsule(true),
            &cosmic::Theme::dark(),
            &format!("island-live-activities-{attached}"),
        );
        app.snapshot.quiet = Some(true);
        let hidden = ui.all_text(app.capsule(true));
        assert!(
            !hidden
                .iter()
                .any(|s| s.contains("ubuntu") || s.contains("archive"))
        );
        app.snapshot.quiet = Some(false);
        press(&mut app, "activity-job-1");
        assert_eq!(app.ui.view, live::View::Card);
        assert!(app.content().title.contains("ubuntu"));
        press(&mut app, "activity-job-list");
        let _ = app.update(Message::Key(keyboard::Key::Named(
            keyboard::key::Named::Escape,
        )));
        assert_eq!(app.ui.view, live::View::Card);
        assert!(app.content().title.contains("ubuntu"));
        press(&mut app, "activity-job-list");
        press(&mut app, "activity-job-2");
        press(&mut app, "activity-job-details");
        assert_eq!(app.kind, Kind::Notification(9));
        assert_eq!(app.popup, popup);
    }
}

#[test]
fn low_urgency_and_disabled_notification_sources_stay_quiet() {
    let (mut app, mut snapshot) = revealing();
    let mut task = progress_note(9, "Sync", 42);
    task.low = true;
    notify(&mut app, task.clone());
    task.progress = None;
    task.outcome = Some(Outcome::Failed);
    notify(&mut app, task);
    assert!(app.popup.is_none());
    assert!(app.ui.jobs.for_note(9).unwrap().failed());
    send(&mut app, launcher("example.Export", 0.2));
    snapshot.preferences.notifications = false;
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(snapshot)));
    assert!(app.ui.jobs.for_note(9).is_none());
    assert_eq!(app.ui.jobs.running(), 1);
    assert!(app.notes.is_empty());
    notify(&mut app, progress_note(9, "Sync", 42));
    assert!(app.ui.jobs.for_note(9).is_none());
}

#[test]
fn a_plain_replacement_cannot_repurpose_a_finished_notification_action() {
    let mut app = app();
    notify(&mut app, progress_note(12, "Files", 78));
    notify(&mut app, progress_note(12, "Files", 100));
    let target = app.ui.jobs.for_note(12).unwrap().target;
    notify(&mut app, note(12, "Mail", "", "Message", ""));
    assert!(app.ui.jobs.get(target).is_none());
    assert!(app.presented_kinds().contains(&Kind::Notification(12)));
}

#[test]
fn an_overflowing_task_list_scrolls_on_small_displays_and_retires_dead_targets() {
    let mut app = app();
    app.display = Some((360, 240));
    app.supported = true;
    app.panel_frame.attached = true;
    app.snapshot.reduced_motion = true;
    send(&mut app, launcher("example.0", 0.3));
    let _ = app.update(Message::Hold);
    let original = app.ui.job.unwrap();
    for i in 1..=9 {
        send(&mut app, launcher(&format!("example.{i}"), 0.4));
    }
    assert_eq!(app.ui.jobs.iter().len(), 8);
    assert!(app.ui.jobs.get(original).is_none());
    press(&mut app, "activity-job-list");
    let mut ui = regrow(&mut app);
    let view = ui.bounds(app.capsule(true), "activity-jobs");
    assert!(view.height > 0. && view.y + view.height <= app.popup_height());
    let last = ui.bounds(app.capsule(true), "activity-job-7");
    assert!(last.y >= view.y + view.height);
    ui.scroll(app.capsule(true), "activity-jobs", 1_000.);
    let last = ui.bounds(app.capsule(true), "activity-job-7");
    assert!(last.y >= view.y && last.y + last.height <= view.y + view.height + 1.);
    let _ = app.update(Message::Live(live::Msg::TransferOpen(original)));
    assert!(app.held && app.ui.view == live::View::Jobs);
}

#[test]
fn withdrawing_a_nearly_finished_launcher_is_not_a_success() {
    let (mut app, _) = revealing();
    let mut report = launcher("example.Sync", 0.99);
    send(&mut app, report.clone());
    report.visible = Some(false);
    send(&mut app, report);
    assert!(app.ui.jobs.is_empty() && app.popup.is_none());
}
