use super::*;
use crate::displays::test_support::isolated;
use crate::widgets::{github, storage};
use cosmic::Application;

fn send(cards: &mut Cards, session: Session, event: Event) {
    // A returned task is intentionally not scheduled. A stale input is never
    // allowed to start a new I/O task or mutate the current view.
    let _ = cards.personal_event((session, event));
}

#[test]
fn only_visible_pages_start_work_and_hidden_clipboards_are_forgotten() {
    if isolated(
        "app::personal::tests::only_visible_pages_start_work_and_hidden_clipboards_are_forgotten",
    ) {
        return;
    }
    use Widget::*;
    let mut c = Config::default();
    c.enabled_widgets.clear();
    c.clipboard.enabled = true;
    c.clipboard.capture = true;
    c.network.enabled = true;
    c.widget_stacks.push(crate::config::stacks::WidgetStack {
        members: vec![Network, Clipboard],
        selected: Network,
        position: [0.15, 0.1],
        size: [350., 265.],
        follow_music: false,
    });
    let (mut app, _) = Cards::init(Core::default(), c);
    app.sync_personal();
    assert_eq!(
        app.tools
            .personal
            .subscriptions(&app.config, app.sharing.enabled)
            .units(),
        0
    );
    let _wire = app.test_output_ready();
    app.screen_size = [1200., 800.];
    app.sync_personal();
    assert!(app.tools.personal.session(Clipboard).is_none());
    assert_eq!(
        app.tools
            .personal
            .subscriptions(&app.config, app.sharing.enabled)
            .units(),
        1
    );
    let old = app.tools.personal.session(Network).unwrap();
    app.config.widget_stacks[0].selected = Clipboard;
    app.sync_personal();
    assert!(app.tools.personal.session(Network).is_none());
    let id = app.tools.personal.session(Clipboard).unwrap();
    assert!(app.tools.personal.clips.private);
    send(&mut app, id, Event::Private(false));
    let epoch = app.tools.personal.clips.generation;
    let offer = |epoch| {
        Event::Clipboard(
            epoch,
            clipboard::Event::Item(clipboard::Clip::Text("A synthetic clip".into())),
        )
    };
    send(&mut app, id, offer(epoch));
    assert_eq!(app.tools.personal.clips.items.len(), 1);
    send(&mut app, id, Event::Click(Action::Clear));
    send(&mut app, id, offer(epoch));
    assert!(app.tools.personal.clips.items.is_empty());
    let epoch = app.tools.personal.clips.generation;
    send(&mut app, id, Event::Click(Action::PauseClips));
    send(&mut app, id, offer(epoch));
    assert!(app.tools.personal.clips.items.is_empty());
    send(&mut app, id, Event::Click(Action::PauseClips));
    let epoch = app.tools.personal.clips.generation;
    send(&mut app, id, Event::Private(true));
    send(&mut app, id, offer(epoch));
    assert!(app.tools.personal.clips.items.is_empty());
    send(&mut app, id, Event::Private(false));
    let epoch = app.tools.personal.clips.generation;
    send(&mut app, id, offer(epoch));
    assert_eq!(app.tools.personal.clips.items.len(), 1);
    app.config.widget_stacks[0].selected = Network;
    app.sync_personal();
    assert!(app.tools.personal.clips.items.is_empty());
    assert!(app.tools.personal.clips.private);
    assert_ne!(app.tools.personal.session(Network).unwrap(), old);
    send(&mut app, id, Event::Private(false));
    assert!(app.tools.personal.clips.private);

    app.config.widgets_visible = false;
    app.sync_personal();
    assert_eq!(
        app.tools
            .personal
            .subscriptions(&app.config, app.sharing.enabled)
            .units(),
        0
    );
    let _ = app.toggle_peek(Some((
        "Private test".into(),
        vec![Mixer, Network, Clipboard],
    )));
    let peek = app.peek.as_mut().unwrap();
    peek.size = [440., 460.];
    app.sync_personal();
    assert!(app.tools.personal.session(Mixer).is_some());
    assert!(app.tools.personal.session(Network).is_none());
    app.peek.as_mut().unwrap().page = 1;
    app.sync_personal();
    assert!(app.tools.personal.session(Mixer).is_none());
    assert!(app.tools.personal.session(Network).is_some());
    app.peek.as_mut().unwrap().page = 2;
    app.sync_personal();
    assert!(app.tools.personal.session(Clipboard).is_none());
    assert_eq!(
        app.tools
            .personal
            .subscriptions(&app.config, app.sharing.enabled)
            .units(),
        0
    );
}

#[test]
fn late_mixer_releases_reused_indices_and_old_scans_are_ignored() {
    if isolated(
        "app::personal::tests::late_mixer_releases_reused_indices_and_old_scans_are_ignored",
    ) {
        return;
    }
    let (mut app, _) = Cards::init(Core::default(), Config::default());
    let mixer = Widget::Mixer;
    let state = &mut app.tools.personal;
    state.sync(mixer, true, &app.config);
    let id = state.session(mixer).unwrap();
    let channel = |serial: &str| mixer::Channel {
        target: mixer::Target {
            kind: mixer::Kind::App,
            index: 12,
            identity: serial.into(),
        },
        label: "Sound".into(),
        level: 42,
        muted: false,
        default: false,
    };
    let heard = |serial: &str| {
        Event::Audio(Ok(mixer::Mix {
            channels: vec![channel(serial)],
        }))
    };
    let target = channel("one").target;
    send(&mut app, id, heard("one"));
    send(
        &mut app,
        id,
        Event::Click(Action::AudioSlide(target.clone(), 71)),
    );
    let first = app.tools.personal.audio.commit_at.unwrap();
    assert_eq!(
        app.tools
            .personal
            .subscriptions(&app.config, app.sharing.enabled)
            .units(),
        2
    );
    send(&mut app, id, heard("two"));
    send(&mut app, id, Event::Click(Action::AudioCommit(target)));
    send(&mut app, id, Event::AudioCommitDue(first));
    assert!(app.tools.personal.audio.drag.is_none());
    assert!(!app.tools.personal.audio.busy);
    assert_eq!(
        app.tools
            .personal
            .subscriptions(&app.config, app.sharing.enabled)
            .units(),
        1
    );
    let target = channel("two").target;
    send(
        &mut app,
        id,
        Event::Click(Action::AudioSlide(target.clone(), 65)),
    );
    let at = app.tools.personal.audio.commit_at.unwrap();
    send(&mut app, id, Event::AudioCommitDue(at));
    assert!(app.tools.personal.audio.busy);
    send(
        &mut app,
        id,
        Event::Click(Action::AudioSlide(target.clone(), 75)),
    );
    send(&mut app, id, Event::AudioChanged(Ok(())));
    assert_eq!(app.tools.personal.audio.drag, Some((target, 75)));
    app.tools.personal.sync(mixer, false, &app.config);
    let disk = Widget::Storage;
    app.tools.personal.sync(disk, true, &app.config);
    let id = app.tools.personal.session(disk).unwrap();
    send(&mut app, id, Event::Click(Action::Scan));
    let req = app.tools.personal.disk.request;
    assert_eq!(
        app.tools
            .personal
            .subscriptions(&app.config, app.sharing.enabled)
            .units(),
        2
    );
    send(&mut app, id, Event::Click(Action::CloseScan));
    send(
        &mut app,
        id,
        Event::Scanned(req, Ok(storage::Scan::default())),
    );
    assert!(app.tools.personal.disk.scan.is_none());
    assert_eq!(
        app.tools
            .personal
            .subscriptions(&app.config, app.sharing.enabled)
            .units(),
        1
    );
    let mount = |d: &str| storage::Volume {
        name: d.into(),
        root: d.into(),
        total: 64,
        free: 32,
    };
    send(
        &mut app,
        id,
        Event::Volumes(vec![mount("/"), mount("/mnt/b"), mount("/mnt/a")]),
    );
    send(&mut app, id, Event::Click(Action::Volume("/mnt/a".into())));
    assert_eq!(app.tools.personal.disk.selected, 2);
    send(
        &mut app,
        id,
        Event::Volumes(vec![mount("/"), mount("/mnt/a")]),
    );
    send(&mut app, id, Event::Click(Action::Volume("/mnt/b".into())));
    assert_eq!(app.tools.personal.disk.selected, 1);
}

#[test]
fn repository_access_and_hidden_charts_do_not_reuse_a_previous_subscription() {
    if isolated(
        "app::personal::tests::repository_access_and_hidden_charts_do_not_reuse_a_previous_subscription",
    ) {
        return;
    }
    let (mut app, _) = Cards::init(Core::default(), Config::default());
    let w = Widget::Github;
    app.tools.personal.sync(w, true, &app.config);
    assert_eq!(
        app.tools
            .personal
            .subscriptions(&app.config, app.sharing.enabled)
            .units(),
        0
    );
    let repo = github::Repository::new("example/desktop", true).unwrap();
    app.config.github.repository = Some(repo.clone());
    app.tools.personal.sync(w, true, &app.config);
    let old = app.tools.personal.session(w).unwrap();
    let snapshot = || github::Snapshot {
        pulls: vec![],
        run: None,
        chart: None,
        warning: None,
        checked: Local::now(),
    };
    send(
        &mut app,
        old,
        Event::Github(repo.clone(), 0, Ok(snapshot())),
    );
    assert!(app.tools.personal.github.snapshot.is_some());
    send(
        &mut app,
        old,
        Event::Github(repo.clone(), 0, Err("Access lost")),
    );
    assert!(app.tools.personal.github.snapshot.is_none());
    app.config.github.show_chart = false;
    app.tools.personal.sync(w, true, &app.config);
    assert_ne!(app.tools.personal.session(w).unwrap(), old);
    send(
        &mut app,
        old,
        Event::Github(repo.clone(), 0, Ok(snapshot())),
    );
    assert!(app.tools.personal.github.snapshot.is_none());
    let current = app.tools.personal.session(w).unwrap();
    send(&mut app, current, Event::Click(Action::GitRefresh));
    send(&mut app, current, Event::Github(repo, 0, Ok(snapshot())));
    assert!(app.tools.personal.github.snapshot.is_none());
    app.config.github.repository = None;
    app.tools.personal.sync(w, true, &app.config);
    assert_eq!(
        app.tools
            .personal
            .subscriptions(&app.config, app.sharing.enabled)
            .units(),
        0
    );
}

#[test]
fn scratchpad_only_keeps_explicit_items_and_discards_late_transfers() {
    if isolated(
        "app::personal::tests::scratchpad_only_keeps_explicit_items_and_discards_late_transfers",
    ) {
        return;
    }
    use crate::widgets::runtime::PadEdit;
    let mut config = Config::default();
    config.enabled_widgets.clear();
    config.scratchpad.enabled = true;
    let (mut app, _) = Cards::init(Core::default(), config);
    let _wire = app.test_output_ready();
    app.screen_size = [1200., 800.];
    app.sync_personal();
    let id = app.tools.personal.session(Widget::Scratchpad).unwrap();
    assert_eq!(
        app.widget_keyboard(Widget::Scratchpad),
        KeyboardInteractivity::OnDemand,
        "COSMIC needs to assign focus on the initial pointer press"
    );
    let click = |op| Event::Click(Action::Pad(op));
    let data = |generation| {
        Event::PadClip(
            generation,
            Some(clipboard::Clip::Text("Temporary note".into())),
        )
    };
    send(&mut app, id, click(PadEdit::Paste));
    assert!(!app.tools.personal.pad.receiving);
    send(&mut app, id, Event::PadPrivate(false));
    let unsolicited = app.tools.personal.pad.history.generation;
    send(&mut app, id, data(unsolicited));
    assert!(app.tools.personal.pad.history.items.is_empty());
    send(&mut app, id, click(PadEdit::Paste));
    let ticket = app.tools.personal.pad.history.generation;
    send(&mut app, id, click(PadEdit::Clear));
    send(&mut app, id, click(PadEdit::Paste));
    let current = app.tools.personal.pad.history.generation;
    send(&mut app, id, data(ticket));
    assert!(app.tools.personal.pad.history.items.is_empty());
    send(&mut app, id, data(current));
    assert_eq!(app.tools.personal.pad.history.items.len(), 1);
    assert!(app.tools.personal.clips.items.is_empty());
    send(&mut app, id, click(PadEdit::New));
    assert_eq!(app.interacting_tool, Some(Widget::Scratchpad));
    send(&mut app, id, click(PadEdit::Write("Another note".into())));
    send(&mut app, id, click(PadEdit::Keep));
    assert!(app.interacting_tool.is_none());
    assert_eq!(app.tools.personal.pad.history.items.len(), 2);
    let original = app.tools.personal.pad.history.items[0].0;
    send(&mut app, id, click(PadEdit::Edit(original)));
    assert_eq!(
        app.tools.personal.pad.draft.as_deref(),
        Some("Another note")
    );
    send(&mut app, id, click(PadEdit::Write("Cancelled".into())));
    send(&mut app, id, click(PadEdit::Cancel));
    assert_eq!(
        app.tools.personal.pad.history.items[0].1.label(),
        "Another note"
    );
    app.config.scratchpad.show_preview = false;
    send(&mut app, id, click(PadEdit::Edit(original)));
    assert!(app.tools.personal.pad.draft.is_none());
    app.config.scratchpad.show_preview = true;
    send(&mut app, id, click(PadEdit::Edit(original)));
    send(&mut app, id, click(PadEdit::Write("  Revised ".into())));
    send(&mut app, id, click(PadEdit::Keep));
    assert_eq!(
        app.tools.personal.pad.history.items[0].1.editable_note(),
        Some("  Revised ")
    );
    assert!(app.tools.personal.pad.editing.is_none());
    send(&mut app, id, click(PadEdit::New));
    send(&mut app, id, click(PadEdit::Write("Unfinished".into())));
    let _ = app.leave_tool();
    assert!(app.tools.personal.pad.draft.is_none());
    assert_eq!(app.tools.personal.pad.history.items.len(), 2);
    let edited = app.tools.personal.pad.history.items[0].0;
    send(&mut app, id, click(PadEdit::Edit(edited)));
    assert_eq!(app.interacting_tool, Some(Widget::Scratchpad));
    app.config.scratchpad.show_preview = false;
    let _ = app.update(Message::Tick);
    assert!(app.interacting_tool.is_none());
    assert!(app.tools.personal.pad.draft.is_none());
    assert!(app.tools.personal.pad.editing.is_none());
    assert_eq!(app.tools.personal.pad.history.items.len(), 2);
    let id = app.tools.personal.session(Widget::Scratchpad).unwrap();
    send(&mut app, id, Event::PadPrivate(false));
    send(&mut app, id, click(PadEdit::Paste));
    assert!(app.tools.personal.pad.receiving);
    send(&mut app, id, Event::PadPrivate(true));
    assert!(!app.tools.personal.pad.receiving);
    app.config.scratchpad.enabled = false;
    app.sync_personal();
    assert!(app.tools.personal.pad.history.items.is_empty());
    assert!(app.tools.personal.session(Widget::Scratchpad).is_none());
}
