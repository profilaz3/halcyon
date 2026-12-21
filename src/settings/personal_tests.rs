//! Exercise the real page, config writer and native scroll surface in a
//! disposable desktop. No account, clipboard or sound service is required.
use super::*;
use crate::displays::test_support::isolated;
use crate::native_test::Native;
use tests::{native_click, native_reveal, send_settings, settle_settings};
use tools::personal::Edit;

fn fixture(page: Page) -> Settings {
    std::fs::write(
        Config::path().unwrap(),
        r#"{"setup_dismissed":true,"future_option":7,"notes":{"size":"large"}}"#,
    )
    .unwrap();
    let (mut app, task) = Settings::init(Core::default(), page);
    settle_settings(&mut app, task);
    app
}

fn apply(app: &mut Settings, edit: Edit) {
    send_settings(app, Message::Tools(tools::Message::Personal(edit)));
}

#[test]
fn personal_pages_open_off_and_every_option_is_reachable() {
    if isolated("settings::personal_tests::personal_pages_open_off_and_every_option_is_reachable") {
        return;
    }
    let mut app = fixture(Page::Mixer);
    for size in [Size::new(820., 600.), Size::new(1240., 810.)] {
        send_settings(&mut app, Message::Resized(size));
        let mut ui = Native::new(Size::new(size.width, size.height - 48.));
        for widget in Widget::PERSONAL {
            let page = Page::parse(widget.key());
            assert_eq!(navigation::widget_of(page), Some(widget));
            assert_eq!(page.sidebar(), Page::Overview);
            send_settings(&mut app, Message::Page(page));
            assert_eq!(app.page, page);
            assert!(!app.config.widget_visible(widget));
            assert!(
                ui.duplicate_ids(app.settings_view()).is_empty(),
                "{widget:?}"
            );
            let tag = format!("settings-{}-{}", widget.key(), size.width);
            ui.capture(app.settings_view(), &cosmic::Theme::dark(), &tag);
            let (_, key, value) = crate::widgets::display_option(&app.config, widget).unwrap();
            for &id in match widget {
                Widget::Github => &["github-repository", "github-save"][..],
                Widget::Countdown => &[
                    "countdown-title",
                    "countdown-date",
                    "countdown-time",
                    "countdown-save",
                ],
                Widget::Habits => &["habit-name", "habit-save"],
                Widget::Clipboard => &["clipboard-capture"],
                Widget::QuickLaunch => &["launch-apps", "launch-folder", "launch-link"],
                _ => &[],
            } {
                native_reveal(&app, &mut ui, id);
            }
            native_reveal(&app, &mut ui, &format!("{}-{key}", widget.key()));
            ui.capture(
                app.settings_view(),
                &cosmic::Theme::light(),
                &format!("{tag}-options"),
            );
            for requested in [!value, value] {
                send_settings(
                    &mut app,
                    Message::Tools(tools::Message::Option(widget, key, requested.into())),
                );
                assert_eq!(
                    crate::widgets::display_option(&Config::load(), widget)
                        .unwrap()
                        .2,
                    requested
                );
            }
        }
    }
    assert!(!Config::load().clipboard.capture);
    assert!(!Config::load().clipboard.show_preview);
}

#[test]
fn personal_editors_validate_cancel_and_save_to_their_own_section() {
    if isolated(
        "settings::personal_tests::personal_editors_validate_cancel_and_save_to_their_own_section",
    ) {
        return;
    }
    use Edit::*;
    let mut app = fixture(Page::Github);
    apply(&mut app, Repo("https://bad.example/user/private".into()));
    apply(&mut app, SaveRepo);
    assert_eq!(app.tools.personal.problem.unwrap().0, Widget::Github);
    assert!(Config::load().github.repository.is_none());
    apply(&mut app, Repo("octocat/hello-world".into()));
    apply(&mut app, Cli(true));
    apply(&mut app, SaveRepo);
    let repo = Config::load().github.repository.unwrap();
    assert_eq!(repo.name, "octocat/hello-world");
    assert!(repo.cli);
    assert!(!app.config.github.enabled);
    assert!(app.tools.personal.repo.is_none());
    apply(&mut app, Repo("other/later".into()));
    apply(&mut app, Cancel(Widget::Github));
    assert_eq!(
        app.tools.personal.repository(&app.config),
        ("octocat/hello-world", true)
    );
    apply(&mut app, ForgetRepo);
    assert!(Config::load().github.repository.is_none());
    send_settings(&mut app, Message::Page(Page::Countdown));
    for edit in [
        Title("Train".into()),
        Date("2027-02-29".into()),
        Time("18:04".into()),
        SaveEvent,
    ] {
        apply(&mut app, edit);
    }
    assert_eq!(app.tools.personal.problem.unwrap().0, Widget::Countdown);
    assert!(Config::load().countdown.event.is_none());
    apply(&mut app, Date("2028-02-29".into()));
    apply(&mut app, SaveEvent);
    let event = Config::load().countdown.event.unwrap();
    assert_eq!(event.title, "Train");
    assert_eq!(event.time.as_deref(), Some("18:04"));
    apply(&mut app, Title("Train home".into()));
    apply(&mut app, SaveEvent);
    assert_eq!(
        Config::load().countdown.event.unwrap().created,
        event.created
    );
    apply(&mut app, ClearEvent);
    assert!(Config::load().countdown.event.is_none());

    send_settings(&mut app, Message::Page(Page::Habits));
    for label in ["Read", "Walk", " walk "] {
        apply(&mut app, Name(label.into()));
        apply(&mut app, SaveHabit);
    }
    assert_eq!(app.tools.personal.problem.unwrap().0, Widget::Habits);
    let list = Config::load().habits.items;
    assert_eq!(list.len(), 2);
    let id = list[1].id;
    apply(&mut app, Move(id, true));
    apply(&mut app, Rename(id));
    assert_eq!(app.tools.personal.name, "Walk");
    apply(&mut app, Name("Walk the dog".into()));
    apply(&mut app, SaveHabit);
    let last = Config::load().habits.items;
    assert_eq!(last[0].id, id);
    assert_eq!(last[0].name, "Walk the dog");
    apply(&mut app, Remove(id));
    apply(&mut app, Cancel(Widget::Habits));
    apply(&mut app, Confirm(id));
    assert_eq!(Config::load().habits.items, last);
    apply(&mut app, Remove(id));
    apply(&mut app, Confirm(id));
    assert_eq!(Config::load().habits.items, &list[..1]);
    let raw: serde_json::Value =
        serde_json::from_slice(&std::fs::read(Config::path().unwrap()).unwrap()).unwrap();
    assert_eq!(raw["future_option"], 7);
    assert_eq!(raw["notes"]["size"], "large");
    assert!(!raw.to_string().contains("bad.example"));
    assert!(!raw.to_string().contains("Train"));
}

#[test]
fn launcher_validates_and_reorders_local_destinations() {
    if isolated("settings::personal_tests::launcher_validates_and_reorders_local_destinations") {
        return;
    }
    use tools::personal::launch::Input::*;
    let mut app = fixture(Page::QuickLaunch);
    for edit in [
        Link,
        Address("https://example.org".into()),
        Label("Site".into()),
        Save,
    ] {
        apply(&mut app, Edit::Launcher(edit));
    }
    let site = Config::load().quick_launch.items[0].clone();
    for edit in [Link, Address("https://example.org/".into()), Save] {
        apply(&mut app, Edit::Launcher(edit));
    }
    assert_eq!(app.tools.personal.problem.unwrap().0, Widget::QuickLaunch);
    assert_eq!(Config::load().quick_launch.items, [site.clone()]);
    for edit in [Cancel, FolderChosen(Ok(Some("/tmp/design".into()))), Save] {
        apply(&mut app, Edit::Launcher(edit));
    }
    assert_eq!(Config::load().quick_launch.items.len(), 2);
    apply(&mut app, Edit::Launcher(Move(site.clone(), false)));
    assert_eq!(Config::load().quick_launch.items[1], site);
    apply(&mut app, Edit::Launcher(Remove(site.clone())));
    assert_eq!(Config::load().quick_launch.items[0].name, "design");
    apply(&mut app, Edit::Launcher(Remove(site)));
    assert_eq!(Config::load().quick_launch.items.len(), 1);
    assert!(!Config::load().quick_launch.enabled);
}

#[test]
fn countdown_draft_uses_its_own_text_and_retains_last_valid_date_without_writing() {
    if isolated(
        "settings::personal_tests::countdown_draft_uses_its_own_text_and_retains_last_valid_date_without_writing",
    ) {
        return;
    }
    let mut app = fixture(Page::Countdown);
    let mut native = Native::new(Size::new(1024., 720.));
    let before = std::fs::read(Config::path().unwrap()).unwrap();
    apply(&mut app, Edit::Title("Weekend in Split".into()));
    apply(&mut app, Edit::Date("2030-06-12".into()));
    let valid = app.tools.personal.preview_event(&app.config).unwrap();
    assert_eq!(
        (valid.title.as_str(), valid.date.as_str()),
        ("Weekend in Split", "2030-06-12")
    );
    assert!(
        native
            .try_bounds(app.settings_view(), "countdown-date-error")
            .is_none()
    );
    apply(&mut app, Edit::Date("2030-02-31".into()));
    native.bounds(app.settings_view(), "countdown-date-error");
    assert_eq!(app.tools.personal.preview_event(&app.config), Some(valid));
    native.capture(
        app.settings_view(),
        &cosmic::Theme::dark(),
        "countdown-invalid",
    );
    apply(&mut app, Edit::Cancel(Widget::Countdown));
    assert!(app.tools.personal.preview_event(&app.config).is_none());
    assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), before);
}

#[test]
fn dragging_in_the_settings_grid_moves_the_shortcut_without_launching_it() {
    if isolated(
        "settings::personal_tests::dragging_in_the_settings_grid_moves_the_shortcut_without_launching_it",
    ) {
        return;
    }
    use cosmic::iced::{Event, mouse};
    use tools::personal::launch::Input;
    let mut app = fixture(Page::QuickLaunch);
    let size = Size::new(1000., 720.);
    let mut native = Native::new(size);
    send_settings(&mut app, Message::Resized(size));
    for name in ["design", "docs", "photos"] {
        let shortcut =
            crate::widgets::desk::Shortcut::destination(name, &format!("/tmp/{name}")).unwrap();
        apply(&mut app, Edit::Launcher(Input::Add(shortcut)));
    }
    native_click(&mut app, &mut native, "quick_launch-1");
    native.text_bounds(app.settings_view(), "Shortcut 2 of 3");
    native.bounds(app.settings_view(), "launch-window-close-symbolic-1");
    let start = native_reveal(&app, &mut native, "quick_launch-0").center();
    let end = native
        .bounds(app.settings_view(), "quick_launch-2")
        .center();
    for (input, point) in [
        (mouse::Event::CursorMoved { position: start }, start),
        (mouse::Event::ButtonPressed(mouse::Button::Left), start),
        (mouse::Event::CursorMoved { position: end }, end),
        (mouse::Event::ButtonReleased(mouse::Button::Left), end),
    ] {
        for message in native
            .event(app.settings_view(), Event::Mouse(input), point)
            .0
        {
            send_settings(&mut app, message);
        }
    }
    let names = || {
        Config::load()
            .quick_launch
            .items
            .into_iter()
            .map(|s| s.name)
            .collect::<Vec<_>>()
    };
    assert_eq!(names(), ["docs", "photos", "design"]);
    native.text_bounds(app.settings_view(), "Shortcut 3 of 3");
    native.bounds(app.settings_view(), "launch-window-close-symbolic-2");
    send_settings(&mut app, Message::UndoDesktop);
    assert_eq!(names(), ["design", "docs", "photos"]);
}
