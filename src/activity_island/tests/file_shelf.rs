use super::*;
use crate::native_test::Native;
use cosmic::iced::{Size, clipboard::dnd::DndAction, futures::StreamExt};
use shelf::{Msg, Target};

fn idle() -> Applet {
    let mut app = app();
    app.kind = Kind::Idle;
    app.supported = true;
    app.snapshot.reduced_motion = true;
    app
}

fn hover_open(app: &mut Applet) -> Task<Message> {
    let _ = app.update(Message::Enter(false));
    assert!(app.hover_deadline.is_some());
    app.hover_deadline = Some(Instant::now());
    app.update(Message::Wake(Duration::ZERO))
}

#[test]
fn shelf_drop_target_follows_the_drag_from_the_panel_to_the_native_popup() {
    use cosmic::iced::runtime::{Action, task::into_stream};
    let mut app = idle();
    let mut ui = Native::new(Size::new(app.slot_width(), 40.));
    for supported in [false, true] {
        app.supported = supported;
        let targets = ui.drop_targets(app.view());
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].actions, DndAction::Copy);
    }

    // Check the view used by libcosmic, not just the standalone card.
    let task = app.update(Message::Shelf(Msg::DragEnter));
    let mut stream = into_stream(task).unwrap();
    let popup = cosmic::iced::futures::executor::block_on(async {
        while let Some(action) = stream.next().await {
            if let Action::Output(cosmic::Action::Cosmic(cosmic::app::Action::Surface(
                cosmic::surface::Action::AppPopup(_, _, view),
            ))) = action
            {
                return view;
            }
        }
        panic!("drag did not open a native popup")
    });
    assert!(popup.is_none(), "a custom view would bypass view_window");
    let id = app.popup.unwrap();
    let mut ui = Native::new(Size::new(app.popup_width(), app.surface_height()));
    let targets = ui.drop_targets(app.view_window(id));
    assert_eq!(targets.len(), 1);
    let dest = &targets[0];
    assert_eq!(dest.mime_types, ["text/uri-list"]);
    assert_eq!(dest.actions, DndAction::Copy);
    assert_eq!(dest.preferred, DndAction::Copy);
    assert_eq!(dest.rectangle.width, f64::from(ui.size.width));
    assert_eq!(dest.rectangle.height, f64::from(ui.size.height));
    let _ = app.update(Message::FocusLost(id));
    assert_eq!(app.popup, Some(id));
    assert!(app.shelf.drag == shelf::Drag::Over && !app.held);

    let mut next = app.snapshot.clone();
    next.preferences.shelf = false;
    let _ = app.update(Message::Backend(ClientEvent::Snapshot(next)));
    assert!(!app.shelf.dragging() && !app.shelf.open);
    assert!(ui.drop_targets(app.view_window(id)).is_empty());
    assert!(ui.drop_targets(app.view()).is_empty());
}

#[test]
fn shelf_cancel_ignores_synthetic_pointer_crossings_and_closes_after_grace() {
    let mut app = idle();
    let _ = app.update(Message::Shelf(Msg::DragEnter));
    let _ = app.update(Message::Shelf(Msg::DragLeave));
    let grace = app.leave_deadline.unwrap();
    // These events can arrive after the offer leaves, even if the pointer
    // is already in another application.
    let _ = app.update(Message::Enter(false));
    let _ = app.update(Message::Leave(false));
    assert_eq!(app.leave_deadline, Some(grace));
    let mut ui = Native::new(Size::new(app.popup_width(), app.surface_height()));
    assert!(
        ui.bounds(app.view_window(app.popup.unwrap()), "activity-shelf-zone")
            .height
            > 0.
    );
    let _ = app.update(Message::Wake(LEAVE_GRACE));
    assert!(app.popup.is_none() && !app.shelf.dragging());
    assert!(app.shelf.items.is_empty());
}

#[test]
fn shelf_stationary_pointer_after_a_drop_keeps_the_list_open_until_leave() {
    let mut app = idle();
    let _ = app.update(Message::Shelf(Msg::DragEnter));
    let _ = app.update(Message::Shelf(Msg::DragLeave));
    let _ = app.update(Message::Enter(true));
    let task = app.update(Message::Shelf(Msg::Dropped(
        b"https://example.org/one\r\nhttps://example.org/two\r\n".to_vec(),
    )));
    shelf_answer(&mut app, task);
    let _ = app.update(Message::PopupGone(app.promote_popup.unwrap()));
    assert!(app.hovered && app.leave_deadline.is_none() && !app.held);
    let _ = app.update(Message::Wake(UNENTERED_GRACE));
    assert!(app.popup.is_some() && app.shelf_shown());
    let _ = app.update(Message::Leave(true));
    let _ = app.update(Message::Wake(LEAVE_GRACE));
    assert!(app.popup.is_none());
    assert_eq!(app.shelf.items.len(), 2);
}

#[test]
fn shelf_late_drop_saves_items_without_reopening_or_taking_over_the_next_drag() {
    let mut app = idle();
    let drop = |app: &mut Applet, name: &str| {
        let _ = app.update(Message::Shelf(Msg::DragEnter));
        app.update(Message::Shelf(Msg::Dropped(
            format!("https://example.org/{name}\r\n").into_bytes(),
        )))
    };
    let first = drop(&mut app, "one");
    let _ = app.update(Message::Close);
    shelf_answer(&mut app, first);
    assert_eq!(app.shelf.items.len(), 1);
    assert!(app.popup.is_none() && !app.held);

    let second = drop(&mut app, "two");
    let _ = app.update(Message::Shelf(Msg::DragEnter));
    let id = app.popup.unwrap();
    shelf_answer(&mut app, second);
    assert_eq!(app.shelf.items.len(), 2);
    assert_eq!(app.popup, Some(id));
    assert!(app.shelf.drag == shelf::Drag::Over && !app.held);
    assert!(app.promote_popup.is_none() && app.leave_deadline.is_none());
}

#[test]
fn shelf_float_button_sends_only_the_current_output_and_closes_the_popup() {
    use cosmic::iced::{Event, mouse};
    let dir = shelf_fixture("float");
    let mut app = idle();
    app.core.applet.output_name = "DP-2".into();
    let (tx, mut commands) = tokio::sync::mpsc::channel(1);
    app.commands = Some(tx);
    let float = || {
        Message::Control(Command::OpenShelf {
            output: "DP-2".into(),
        })
    };
    let _ = app.update(float());
    assert!(commands.try_recv().is_err());
    shelve(&mut app, &dir, false);
    let task = hover_open(&mut app);
    shelf_answer(&mut app, task);
    let id = app.popup.unwrap();
    let mut ui = Native::new(Size::new(app.popup_width(), app.surface_height()));
    let at = ui
        .bounds(app.view_window(id), "activity-shelf-float")
        .center();
    for event in [
        mouse::Event::ButtonPressed(mouse::Button::Left),
        mouse::Event::ButtonReleased(mouse::Button::Left),
    ] {
        let (messages, _) = ui.event(app.view_window(id), Event::Mouse(event), at);
        for msg in messages {
            let _ = app.update(msg);
        }
    }
    let sent = commands.try_recv().unwrap();
    assert_eq!(
        serde_json::to_value(sent).unwrap(),
        serde_json::json!({"action":"open_shelf","output":"DP-2"})
    );
    assert!(app.motion.target() == 0. || app.popup.is_none());
    assert!(!app.shelf.items.is_empty());
    app.snapshot.preferences.shelf = false;
    let _ = app.update(float());
    assert!(commands.try_recv().is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn shelf_hover_opens_populated_rows_without_a_grab_and_leaves_normally() {
    let dir = shelf_fixture("hover");
    let mut app = idle();
    shelve(&mut app, &dir, true);
    let task = hover_open(&mut app);
    assert!(app.shelf_shown() && !app.held && !app.shelf.dragging());
    assert!(app.popup_extra > 0.);
    shelf_answer(&mut app, task);
    let mut ui = Native::new(Size::new(app.popup_width(), app.surface_height()));
    let id = app.popup.unwrap();
    let more = ui.bounds(app.view_window(id), "activity-shelf-more");
    let float = ui.bounds(app.view_window(id), "activity-shelf-float");
    assert!(float.x + float.width < more.x);
    assert!(more.y + more.height <= ui.size.height);
    // Keep the same native tree while the selected type and action count change.
    for (index, label) in [
        (0, "Copy file"),
        (2, "Copy folder"),
        (3, "Copy link"),
        (1, "Copy file"),
    ] {
        let _ = app.update(Message::Shelf(Msg::Select(index)));
        let copy = ui.text_bounds(app.view_window(id), label);
        assert!(copy.width > 0. && copy.x + copy.width < more.x, "{label}");
    }
    app.shelf.put_device("Test phone");
    let _ = app.update(Message::Shelf(Msg::More(true)));
    let clear = ui.bounds(app.view_window(id), "activity-shelf-clear");
    assert_eq!(ui.bounds(app.view_window(id), "activity-shelf-back"), more);
    assert!(clear.x + clear.width < more.x);
    let phone = ui.bounds(app.view_window(id), "activity-shelf-send-0");
    assert!(phone.x + phone.width < clear.x);
    app.shelf.devices.clear();
    assert_eq!(
        ui.bounds(app.view_window(id), "activity-shelf-clear"),
        clear
    );
    let _ = app.update(Message::Enter(true));
    let _ = app.update(Message::Leave(true));
    assert!(app.leave_deadline.is_some());
    app.leave_deadline = Some(Instant::now());
    let _ = app.update(Message::Wake(Duration::ZERO));
    assert!(app.popup.is_none() && !app.shelf.open);

    let _ = app.update(Message::Hold);
    assert!(app.shelf_shown() && app.held);
    let _ = app.update(Message::Shelf(Msg::Back));
    assert!(!app.shelf_shown() && app.popup.is_some());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn shelf_yields_to_live_cards_except_during_a_file_drag() {
    let mut app = idle();
    app.shelf
        .add(vec![Target::Url("https://example.com/work".into())]);
    app.notes.push(note(5, "Files", "", "Ready", ""));
    let _ = hover_open(&mut app);
    assert_eq!(app.kind, Kind::Notification(5));
    assert!(!app.shelf_shown());
    let id = app.popup.unwrap();
    let _ = app.update(Message::Shelf(Msg::DragEnter));
    assert!(app.shelf_shown() && app.shelf.drag == shelf::Drag::Over && !app.held);
    assert_eq!(app.popup, Some(id));
    assert!(app.note(5).is_some());
    let _ = app.update(Message::PopupGone(id));
    app.forget_note(5);
    timed(&mut app, 10_000);
    let _ = hover_open(&mut app);
    assert_eq!(app.kind, Kind::Music);
    assert!(!app.shelf_shown());
}

#[test]
fn shelf_empty_disabled_or_stale_leaves_quick_actions_reachable() {
    let mut app = idle();
    let _ = hover_open(&mut app);
    assert!(!app.shelf_shown());
    let _ = app.destroy_popup();
    let dir = shelf_fixture("vanished");
    app.shelf.add(vec![Target::Path(dir.join("Projects"))]);
    app.snapshot.preferences.shelf = false;
    let _ = hover_open(&mut app);
    assert!(!app.shelf_shown());
    let _ = app.destroy_popup();
    app.snapshot.preferences.shelf = true;
    std::fs::remove_dir_all(dir).unwrap();
    let task = hover_open(&mut app);
    assert!(app.shelf_shown());
    shelf_answer(&mut app, task);
    assert!(!app.shelf_shown() && app.shelf.items.is_empty());
    assert!(app.popup.is_some());
}

#[test]
fn shelf_drag_is_independent_of_the_open_on_hover_preference() {
    let mut app = idle();
    app.snapshot.preferences.open_on_hover = false;
    let _ = app.update(Message::Enter(false));
    assert!(app.hover_deadline.is_none() && app.popup.is_none());
    let _ = app.update(Message::Shelf(Msg::DragEnter));
    assert!(app.shelf_shown() && app.shelf.drag == shelf::Drag::Over && !app.held);
    let _ = app.update(Message::Shelf(Msg::Dropped(
        b"file://remote.example/ignored\r\n".to_vec(),
    )));
    assert!(app.shelf.items.is_empty() && app.popup.is_none());
}

#[test]
fn finished_file_opens_the_same_item_on_shelf_and_keeps_a_drag_handle() {
    let (mut island, _) = revealing();
    let dir = shelf_fixture("done-to-shelf");
    downloading(&mut island);
    let mut done = download(4, None, false, true);
    let file = done.file.as_mut().unwrap();
    file.path = dir.join("Beach.png");
    file.name = "Beach.png".into();
    let _ = island.update(Message::Live(live::Msg::Transfer(done)));
    let mut ui = regrow(&mut island);
    ui.capture(island.capsule(true), &cosmic::Theme::dark(), "island-download-ready");
    let actions = click(&mut ui, &island, "activity-transfer-shelf");
    assert!(matches!(actions.as_slice(), [Message::Live(live::Msg::TransferShelf(_,false))]));
    let task = island.update(actions.into_iter().next().unwrap());
    shelf_answer(&mut island, task);
    assert!(island.shelf_shown());
    assert_eq!(island.shelf.items[island.shelf.selected].name, "Beach.png");
    let mut ui = regrow(&mut island);
    let open = click(&mut ui, &island, "activity-shelf-more");
    assert!(matches!(open.as_slice(), [Message::Shelf(Msg::More(true))]));
    let _ = island.update(open.into_iter().next().unwrap());
    let tools = click(&mut ui, &island, "activity-shelf-tools");
    assert!(matches!(tools.as_slice(), [Message::Control(Command::ShelfTools { annotate:false, .. })]));
    ui.capture(island.capsule(true), &cosmic::Theme::dark(), "island-file-tools");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn screenshot_actions_require_opt_in_and_leave_no_shelf_or_quiet_history() {
    let (mut island, mut snapshot) = revealing();
    let mut shot = download(1872,None,false,true);
    shot.key = "shot:1".into();
    shot.app = "Screenshot".into();
    shot.file.as_mut().unwrap().name = "Screenshot.png".into();
    let event = ||Message::Live(live::Msg::Transfer(shot.clone()));
    assert!(!snapshot.preferences.screenshots);
    let _ = island.update(event());
    assert!(island.ui.jobs.is_empty());
    snapshot.preferences.screenshots = true;
    let _ = island.update(Message::Backend(ClientEvent::Snapshot(snapshot.clone())));
    let _ = island.update(event());
    assert_eq!(island.kind,Kind::Transfer);
    let mut ui=regrow(&mut island);
    for id in ["activity-shot-copy","activity-shot-edit","activity-transfer-shelf"] {
        assert_eq!(click(&mut ui,&island,id).len(),1);
    }
    ui.capture(island.capsule(true),&cosmic::Theme::dark(),"island-screenshot");
    assert!(island.shelf.items.is_empty());
    snapshot.quiet=Some(true);
    let _ = island.update(Message::Backend(ClientEvent::Snapshot(snapshot)));
    let _ = island.update(event());
    assert!(island.ui.jobs.is_empty());
}

#[test]
fn shelf_keeps_the_selected_item_and_first_row_during_external_updates() {
    let mut app = idle();
    let list = |items: &[&str]| {
        items
            .iter()
            .map(|name| Target::Url(format!("https://example.org/{name}")))
            .collect()
    };
    app.shelf.add(list(&["one", "two"]));
    let _ = hover_open(&mut app);
    let _ = app.update(Message::Shelf(Msg::Select(1)));
    let mut ui = Native::new(Size::new(app.popup_width(), app.surface_height()));
    let id = app.popup.unwrap();
    let before = ui.bounds(app.view_window(id), "activity-shelf-row-0");
    let picked = app.shelf.items[app.shelf.selected].target.clone();
    let top = app.shelf.items[0].target.clone();
    app.notes.push(note(7, "Files", "", "Arrived", ""));
    timed(&mut app, 12_000);
    let mut remote = shelf::Shelf::default();
    remote.add(list(&["new", "one", "two"]));
    app.shelf.changed(shelf::Changed {
        items: remote.items,
        added: 0,
    });
    assert_eq!(app.shelf.items[app.shelf.selected].target, picked);
    assert_eq!(app.shelf.items[0].target, top);
    assert_eq!(app.shelf.items.len(), 3);
    let after = ui.bounds(app.view_window(id), "activity-shelf-row-0");
    assert_eq!(after.y, before.y);
    assert_eq!(after.x, before.x);
}
