//! Keyboard and screen-reader reach for Settings' own controls: Tab lands on
//! every switch, slider and dropdown, the keys a person expects work there,
//! and each control has a name.
use super::*;
use crate::native_test::Native;
use cosmic::Apply;
use cosmic::iced::keyboard::{self, Key, key};
use cosmic::iced::{Event, Point, Rectangle, event::Status};
use iced_accessibility::accesskit::Role;

const SIZE: Size = Size::new(820., 600.);

/// Runs `name` in a child process with its own fixture desktop, like the
/// other Settings tests, so nothing touches the real one.
fn child(name: &str) -> bool {
    if std::env::var("DESKTOP_CARDS_UX_TEST").as_deref() == Ok(name) {
        return false;
    }
    let root = std::env::temp_dir().join(format!("cards-keys-{}-{name}", std::process::id()));
    for dir in ["config", "data", "cache", "state", "desktop"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    // The fixture desktop offers the system's Reduce motion setting.
    std::fs::create_dir_all(
        root.join("desktop/gsettings")
            .join(crate::desktop::motion::SCHEMA),
    )
    .unwrap();
    std::fs::write(
        root.join("config.json"),
        r#"{"setup_dismissed":true,"enabled_widgets":["clock","calendar","weather"]}"#,
    )
    .unwrap();
    let result = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &format!("settings::keyboard_tests::{name}")])
        .env("DESKTOP_CARDS_UX_TEST", name)
        .env("DESKTOP_CARDS_CONFIG", root.join("config.json"))
        .env("DESKTOP_CARDS_DESKTOP_ROOT", root.join("desktop"))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .env("XDG_STATE_HOME", root.join("state"))
        .env("GSETTINGS_BACKEND", "memory")
        .output()
        .unwrap();
    std::fs::remove_dir_all(root).unwrap();
    assert!(
        result.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    true
}

fn pressed(key: Key, code: key::Code) -> Event {
    Event::Keyboard(keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key,
        physical_key: key::Physical::Code(code),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
        text: None,
        repeat: false,
    })
}
fn released(key: Key, code: key::Code) -> Event {
    Event::Keyboard(keyboard::Event::KeyReleased {
        key: key.clone(),
        modified_key: key,
        physical_key: key::Physical::Code(code),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
    })
}
fn space() -> Event {
    pressed(Key::Character(" ".into()), key::Code::Space)
}
fn named(named: key::Named, code: key::Code) -> Event {
    pressed(Key::Named(named), code)
}

/// What Settings does on Tab: focus the next control and scroll it into view.
fn tab<'a, M>(native: &mut Native, view: impl Fn() -> cosmic::Element<'a, M>) {
    native.operate(
        view(),
        Box::new(cosmic::iced::advanced::widget::operation::focusable::focus_next::<()>()),
    );
    native.operate(view(), Box::new(navigation::FocusReveal::default()));
}

/// The task Settings itself runs on Tab, or on Shift+Tab.
fn step<'a>(
    native: &mut Native,
    backwards: bool,
    view: impl Fn() -> cosmic::Element<'a, Message>,
) {
    use cosmic::iced::futures::{FutureExt, StreamExt};
    use cosmic::iced::runtime::{Action, task};
    let mut stream = task::into_stream(navigation::keyboard_focus(backwards)).unwrap();
    while let Some(Some(action)) = stream.next().now_or_never() {
        if let Action::Widget(operation) = action {
            native.operate(view(), operation);
        }
    }
}
fn click<'a>(native: &mut Native, at: Point, view: impl Fn() -> cosmic::Element<'a, Message>) {
    use cosmic::iced::mouse::{Button, Event as Mouse};
    for event in [
        Mouse::ButtonPressed(Button::Left),
        Mouse::ButtonReleased(Button::Left),
    ] {
        let _ = native.event(view(), Event::Mouse(event), at);
    }
}

/// Tabs until focus sits on the control in the same row as `title`, to its
/// right; panics if Tab never gets there.
fn tab_to(app: &Settings, native: &mut Native, title: &str) -> Rectangle {
    for _ in 0..80 {
        tab(native, || app.settings_view());
        let Some(focus) = native.focused(app.settings_view()) else {
            continue;
        };
        let text = native.text_bounds(app.settings_view(), title);
        let same_row = focus.y < text.y + text.height && text.y < focus.y + focus.height + 24.;
        // The control sits at the row's end, past its title.
        if same_row && focus.x > text.x + text.width + 40. {
            return focus;
        }
    }
    panic!("Tab never reached the control for {title:?}");
}

/// Sends a key with the pointer parked in a corner: keys must work without it.
fn key_on(app: &Settings, native: &mut Native, event: Event) -> (Vec<Message>, Status) {
    native.event(app.settings_view(), event, Point::new(1., 1.))
}

/// A click leaves no control focused. Tab goes on from where it landed,
/// forwards and back, instead of starting over at the top.
#[test]
fn tab_goes_on_from_the_control_that_was_clicked() {
    if child("tab_goes_on_from_the_control_that_was_clicked") {
        return;
    }
    let (mut app, _) = Settings::init(Core::default(), Page::Clock);
    let _ = app.update(Message::Resized(SIZE));
    let window = Rectangle::with_size(SIZE).shrink(40.);
    let stops = Native::new(SIZE).focus_stops(app.settings_view());
    let mut tried = 0;
    for near in stops.windows(3).skip(1) {
        if !near.iter().all(|stop| window.contains(stop.center())) {
            continue;
        }
        for (backwards, wanted) in [(false, near[2]), (true, near[0])] {
            let mut native = Native::new(SIZE);
            click(&mut native, near[1].center(), || app.settings_view());
            step(&mut native, backwards, || app.settings_view());
            assert_eq!(
                native.focused(app.settings_view()),
                Some(wanted),
                "backwards: {backwards}, clicked {:?}",
                near[1]
            );
        }
        tried += 1;
        if tried == 3 {
            return;
        }
    }
    panic!("only {tried} places to click: {stops:?}");
}

/// The place of a click is the one on screen, also in a scrolled list. Rows
/// scrolled away under the pointer do not count, and a click beside every
/// control starts at the top as before.
#[test]
fn tab_goes_on_from_a_click_in_a_scrolled_list() {
    use cosmic::iced::Length;
    let view = || -> cosmic::Element<'static, Message> {
        let row = |_| {
            cosmic::widget::button::custom(cosmic::iced::widget::space().height(20.))
                .padding(10)
                .width(200.)
                .on_press(Message::Notice(0))
                .into()
        };
        let list = cosmic::widget::scrollable(
            cosmic::widget::column::with_children((0..12).map(row).collect::<Vec<_>>())
                .width(Length::Fill),
        )
        .id(cosmic::widget::Id::new("list"))
        .height(120.);
        super::view::slider_completion::route_arrows(
            cosmic::widget::column::with_children(vec![row(0), list.into()]).into(),
            false,
        )
    };
    let mut native = Native::new(Size::new(300., 160.));
    native.scroll(view(), "list", 80.);
    let stops = native.focus_stops(view());
    // Two rows of the list are above it; the second lies over the button.
    assert_eq!(stops[2].center(), stops[0].center());
    for (clicked, wanted) in [(4, 5), (0, 1)] {
        click(&mut native, stops[clicked].center(), view);
        step(&mut native, false, view);
        let focus = native.focused(view()).unwrap();
        let stops = native.focus_stops(view());
        assert_eq!(focus, stops[wanted], "clicked {clicked}: {stops:?}");
        native.scroll(view(), "list", 80.);
    }
    click(&mut native, Point::new(290., 80.), view);
    step(&mut native, false, view);
    let focus = native.focused(view()).unwrap();
    assert_eq!(focus, native.focus_stops(view())[0]);
}

/// A page of plain buttons, one below the other.
fn buttons(names: &[&'static str]) -> cosmic::Element<'static, Message> {
    let button = |name: &&'static str| {
        cosmic::widget::button::custom(cosmic::iced::widget::space().height(20.))
            .id(cosmic::widget::Id::new(*name))
            .padding(10)
            .width(200.)
            .on_press(Message::Notice(0))
            .into()
    };
    super::view::slider_completion::route_arrows(
        cosmic::widget::column::with_children(names.iter().map(button).collect::<Vec<_>>()).into(),
        false,
    )
}

/// A click can move the page, as when hiding the widgets adds a line on top.
/// Tab goes on from the control that was clicked, not from its old place.
#[test]
fn tab_goes_on_from_the_clicked_control_after_the_page_moved() {
    let view = |moved: bool| match moved {
        true => buttons(&["added", "one", "two", "three", "four"]),
        false => buttons(&["one", "two", "three", "four"]),
    };
    let mut native = Native::new(Size::new(300., 260.));
    for (backwards, wanted) in [(false, 3), (true, 1)] {
        let two = native.focus_stops(view(false))[1];
        click(&mut native, two.center(), || view(false));
        step(&mut native, backwards, || view(true));
        let focus = native.focused(view(true)).unwrap();
        assert_eq!(focus, native.focus_stops(view(true))[wanted]);
    }
}

/// The clicked button keeps the press to itself: the buttons below it do not
/// see it. The one that had the focus must still give it up, or Tab goes on
/// from there and Enter presses it.
#[test]
fn a_click_takes_the_focus_from_the_controls_below() {
    let view = || buttons(&["one", "two", "three", "four"]);
    let mut native = Native::new(Size::new(300., 220.));
    let stops = native.focus_stops(view());
    for _ in 0..3 {
        step(&mut native, false, view);
    }
    assert_eq!(native.focused(view()), Some(stops[2]));
    click(&mut native, stops[0].center(), view);
    assert_eq!(native.focused(view()), None);
    step(&mut native, false, view);
    assert_eq!(native.focused(view()), Some(stops[1]));
}

/// Hiding the widgets adds a line above them on the same page.
#[test]
fn tab_goes_on_from_the_switch_that_hid_the_widgets() {
    if child("tab_goes_on_from_the_switch_that_hid_the_widgets") {
        return;
    }
    let (mut app, _) = Settings::init(Core::default(), Page::Overview);
    let size = Size::new(1020., 800.);
    let _ = app.update(Message::Resized(size));
    let mut native = Native::new(size);
    let switch = tab_to(&app, &mut native, "Show widgets");
    click(&mut native, switch.center(), || app.settings_view());
    super::tests::send_settings(&mut app, Message::Desktop(false));
    native.text_bounds(app.settings_view(), "Widgets are hidden");
    step(&mut native, false, || app.settings_view());
    let focus = native.focused(app.settings_view()).unwrap();
    let next = native.text_bounds(app.settings_view(), "Widget style");
    assert!(focus.contains(next.center()), "{focus:?}, {next:?}");
}

#[test]
fn sharing_restores_the_focused_input_without_exposing_the_editor() {
    if child("sharing_restores_the_focused_input_without_exposing_the_editor") {
        return;
    }
    use cosmic::iced::mouse;
    let (mut app, _) = Settings::init(Core::default(), Page::Countdown);
    let size = Size::new(1280., 840.);
    let _ = app.update(Message::Resized(size));
    let mut native = Native::new(size);
    app.tools.personal.title = Some("Tomorrow".into());
    app.tools.personal.date =
        Some((chrono::Local::now().date_naive() + chrono::Days::new(1)).to_string());
    let at = native
        .bounds(app.settings_view(), "countdown-title")
        .center();
    for event in [
        mouse::Event::CursorMoved { position: at },
        mouse::Event::ButtonPressed(mouse::Button::Left),
        mouse::Event::ButtonReleased(mouse::Button::Left),
    ] {
        let _ = native.event(app.settings_view(), Event::Mouse(event), at);
    }
    assert!(
        native
            .focused(app.settings_view())
            .is_some_and(|b| b.contains(at))
    );
    app.sharing.enabled = true;
    assert!(
        native
            .try_bounds(app.settings_view(), "countdown-title")
            .is_none()
    );
    assert!(native.text_all(app.settings_view(), "Tomorrow").is_empty());
    app.sharing.enabled = false;
    assert!(
        native
            .focused(app.settings_view())
            .is_some_and(|b| b.contains(at))
    );
    let enter = named(key::Named::Enter, key::Code::Enter);
    assert!(
        key_on(&app, &mut native, enter)
            .0
            .iter()
            .any(|message| matches!(
                message,
                Message::Tools(tools::Message::Personal(tools::personal::Edit::SaveEvent))
            ))
    );
}

#[test]
fn ax02_tab_reaches_reduce_motion_and_space_flips_it() {
    if child("ax02_tab_reaches_reduce_motion_and_space_flips_it") {
        return;
    }
    use crate::settings::tests::{send_settings, settle_settings};
    let (mut app, initial) = Settings::init(Core::default(), Page::DesktopMotion);
    settle_settings(&mut app, initial);
    send_settings(&mut app, Message::Page(Page::DesktopMotion));
    send_settings(&mut app, Message::Resized(SIZE));
    assert_eq!(
        app.motion.current(),
        Some(&Ok(true)),
        "apps animate at first"
    );
    let mut native = Native::new(SIZE);
    let focus = tab_to(&app, &mut native, "Reduce motion");

    let (messages, status) = key_on(&app, &mut native, space());
    assert_eq!(status, Status::Captured);
    assert!(
        matches!(
            &messages[..],
            [Message::Motion(motion::Message::Animations(false))]
        ),
        "{messages:?}"
    );
    for message in messages {
        send_settings(&mut app, message);
    }
    assert_eq!(app.motion.shown(), Some(false));
    // The switch keeps focus after it redraws, so Space flips it back.
    assert_eq!(native.focused(app.settings_view()), Some(focus));
    native.capture(
        app.settings_view(),
        &cosmic::theme::active(),
        "ax02-reduce-motion-focus",
    );
    let (messages, _) = key_on(&app, &mut native, space());
    assert!(
        matches!(
            &messages[..],
            [Message::Motion(motion::Message::Animations(true))]
        ),
        "{messages:?}"
    );
    for message in messages {
        send_settings(&mut app, message);
    }
    assert_eq!(app.motion.shown(), Some(true));
    // Enter does the same as Space.
    let (messages, _) = key_on(
        &app,
        &mut native,
        named(key::Named::Enter, key::Code::Enter),
    );
    assert!(
        matches!(
            &messages[..],
            [Message::Motion(motion::Message::Animations(false))]
        ),
        "{messages:?}"
    );
}

#[test]
fn ax02_arrows_step_a_focused_slider() {
    if child("ax02_arrows_step_a_focused_slider") {
        return;
    }
    use crate::settings::tests::{send_settings, settle_settings};
    let (mut app, initial) = Settings::init(Core::default(), Page::Clock);
    settle_settings(&mut app, initial);
    send_settings(&mut app, Message::Resized(SIZE));
    let scale = app.config.clock.scale;
    let mut native = Native::new(SIZE);
    let reached = (0..80).any(|_| {
        tab(&mut native, || app.settings_view());
        let slider = native.bounds(app.settings_view(), "clock-scale");
        native
            .focused(app.settings_view())
            .is_some_and(|focus| slider.intersects(&focus))
    });
    assert!(reached, "Tab reaches the clock size slider");

    for (key, code, expected) in [
        (key::Named::ArrowRight, key::Code::ArrowRight, scale + 10),
        (key::Named::ArrowUp, key::Code::ArrowUp, scale + 20),
        (key::Named::ArrowLeft, key::Code::ArrowLeft, scale + 10),
        (key::Named::ArrowDown, key::Code::ArrowDown, scale),
    ] {
        let (messages, status) = key_on(&app, &mut native, named(key, code));
        assert_eq!(status, Status::Captured, "{key:?}");
        assert!(
            matches!(&messages[..], [Message::ClockScale(n)] if *n == expected),
            "{key:?}: {messages:?}"
        );
        for message in messages {
            send_settings(&mut app, message);
        }
        assert_eq!(app.config.clock.scale, expected);
    }
    // The clock preview grows with the size, so bring the slider back.
    native.operate(
        app.settings_view(),
        Box::new(navigation::FocusReveal::default()),
    );
    native.capture(
        app.settings_view(),
        &cosmic::Theme::dark(),
        "ax02-clock-size-focus",
    );
}

/// A named Settings row may wrap a slider with its own focus handler.
/// The row should neither consume arrows nor add a second Tab stop.
#[test]
fn ax02_click_follows_the_slider_and_hover_never_steals_its_arrows() {
    use super::view::focus::{control, slider};
    use cosmic::iced::mouse;
    let view = || -> cosmic::Element<'static, Message> {
        let row = |id: &'static str, value| {
            let level = slider(1u16..=60, value, Message::Notice);
            cosmic::widget::container(control(Some(id.into()), None, level.into()))
                .id(cosmic::widget::Id::new(id))
                .into()
        };
        super::view::slider_completion::route_arrows(
            cosmic::widget::column::with_children(vec![row("one", 10), row("two", 20)])
                .spacing(10)
                .padding(10)
                .into(),
            false,
        )
    };
    let mut native = Native::new(Size::new(400., 140.));
    let one = native.bounds(view(), "one").center();
    let two = native.bounds(view(), "two").center();
    let up = || named(key::Named::ArrowUp, key::Code::ArrowUp);
    assert_eq!(native.focus_stops(view()).len(), 2);
    // With no keyboard focus, Settings keeps the native hover shortcut.
    assert!(matches!(
        native.event(view(), up(), one).0.as_slice(),
        [Message::Notice(11)]
    ));
    tab(&mut native, view);
    assert!(matches!(
        native.event(view(), up(), two).0.as_slice(),
        [Message::Notice(11)]
    ));
    for (clicked, hover, expected) in [(two, one, 21), (one, two, 11)] {
        for event in [
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            let _ = native.event(view(), Event::Mouse(event), clicked);
        }
        assert!(native.focused(view()).is_some_and(|r| r.contains(clicked)));
        let messages = native.event(view(), up(), hover).0;
        assert!(
            matches!(messages.as_slice(), [Message::Notice(v)] if *v == expected),
            "{messages:?}"
        );
    }
}

/// A slider that saves on release saves when the arrow key comes up.
#[test]
fn ax02_arrow_release_completes_a_saving_slider() {
    use super::view::focus::slider;
    use super::view::slider_completion::completed_slider;
    let view = || -> cosmic::Element<'static, Message> {
        cosmic::widget::container(
            slider(1u16..=60, 10, Message::Notice)
                .on_release(Message::SaveNotice)
                .apply(|c| completed_slider(c.into(), Message::SaveNotice)),
        )
        .padding(20)
        .into()
    };
    let mut native = Native::new(Size::new(400., 100.));
    tab(&mut native, view);
    assert!(native.focused(view()).is_some(), "Tab reaches the slider");
    let at = Point::new(1., 1.);
    let (messages, _) = native.event(
        view(),
        named(key::Named::ArrowRight, key::Code::ArrowRight),
        at,
    );
    assert!(
        matches!(&messages[..], [Message::Notice(11)]),
        "{messages:?}"
    );
    let (messages, _) = native.event(
        view(),
        released(Key::Named(key::Named::ArrowRight), key::Code::ArrowRight),
        at,
    );
    assert!(
        matches!(&messages[..], [Message::SaveNotice]),
        "{messages:?}"
    );
}

/// A dropdown opens with Space, arrows move through its choices, Enter picks
/// one and Escape closes it without picking.
#[test]
fn ax02_dropdown_opens_picks_and_closes_from_the_keyboard() {
    use super::view::focus::control;
    const CHOICES: [&str; 3] = ["Small", "Medium", "Large"];
    let view = || -> cosmic::Element<'static, Message> {
        cosmic::widget::container(control(
            Some("Size".into()),
            None,
            cosmic::widget::dropdown(&CHOICES, Some(0), |i| Message::Notice(i as u16)).into(),
        ))
        .padding(20)
        .into()
    };
    let mut native = Native::new(Size::new(400., 300.));
    let at = Point::new(1., 299.);
    tab(&mut native, view);
    assert!(native.focused(view()).is_some(), "Tab reaches the dropdown");

    let (messages, status) = native.event(view(), space(), at);
    assert!(messages.is_empty() && status == Status::Captured);
    // (Captures draw the page only, not the open list.)
    native.capture(view(), &cosmic::Theme::light(), "ax02-dropdown-focus");

    for _ in 0..2 {
        let (_, status) = native.event(
            view(),
            named(key::Named::ArrowDown, key::Code::ArrowDown),
            at,
        );
        assert_eq!(status, Status::Captured, "the open list takes the arrows");
    }
    let (messages, _) = native.event(view(), named(key::Named::Enter, key::Code::Enter), at);
    assert!(
        matches!(&messages[..], [Message::Notice(1)]),
        "second choice: {messages:?}"
    );
    // Picking closes the list: arrows go back to the page.
    let (_, status) = native.event(
        view(),
        named(key::Named::ArrowDown, key::Code::ArrowDown),
        at,
    );
    assert_eq!(status, Status::Ignored);

    // Open again, then Escape closes it with nothing picked.
    let _ = native.event(view(), space(), at);
    let (_, status) = native.event(
        view(),
        named(key::Named::ArrowDown, key::Code::ArrowDown),
        at,
    );
    assert_eq!(status, Status::Captured, "open again");
    let (messages, status) = native.event(view(), named(key::Named::Escape, key::Code::Escape), at);
    assert!(messages.is_empty() && status == Status::Captured);
    let (messages, status) = native.event(
        view(),
        named(key::Named::ArrowDown, key::Code::ArrowDown),
        at,
    );
    assert!(
        messages.is_empty() && status == Status::Ignored,
        "list closed"
    );
}

/// What a screen reader hears: every switch, slider and dropdown has a name.
#[test]
fn ax01_controls_have_accessible_names() {
    if child("ax01_controls_have_accessible_names") {
        return;
    }
    use crate::settings::tests::{send_settings, settle_settings};
    let (mut app, initial) = Settings::init(Core::default(), Page::DesktopMotion);
    settle_settings(&mut app, initial);
    send_settings(&mut app, Message::Page(Page::DesktopMotion));
    send_settings(&mut app, Message::Resized(SIZE));
    let mut native = Native::new(SIZE);
    let nodes = native.a11y(app.settings_view());
    assert!(
        nodes.iter().any(
            |(role, name, _)| *role == Role::Switch && name.as_deref() == Some("Reduce motion")
        ),
        "{nodes:#?}"
    );
    for page in [Page::Clock, Page::DesktopMotion, Page::General] {
        send_settings(&mut app, Message::Page(page));
        let nodes = native.a11y(app.settings_view());
        let unnamed: Vec<_> = nodes
            .iter()
            .filter(|(role, name, _)| {
                matches!(role, Role::Switch | Role::Slider | Role::ComboBox)
                    && name.as_deref().is_none_or(str::is_empty)
            })
            .collect();
        assert!(unnamed.is_empty(), "{page:?}: {unnamed:#?}");
    }
    send_settings(&mut app, Message::Page(Page::Clock));
    let nodes = native.a11y(app.settings_view());
    assert!(
        nodes.iter().any(|(role, _, _)| *role == Role::Slider),
        "{nodes:#?}"
    );
}

#[test]
fn ax10_escape_closes_one_thing_at_a_time_from_the_inside_out() {
    if child("ax10_escape_closes_one_thing_at_a_time_from_the_inside_out") {
        return;
    }
    use crate::settings::escape::Closes;
    use crate::settings::tests::settle_settings;
    let (mut app, initial) = Settings::init(Core::default(), Page::DesktopMotion);
    settle_settings(&mut app, initial);
    app.search_query = "clock".into();
    app.font_menu = Some(FontTarget::Clock);
    app.color_well = Some(color_well::Well::open(color_well::Target::Fit, None));

    let mut order = Vec::new();
    while let Some(closes) = app.escape_closes() {
        order.push(closes);
        let _ = app.update(Message::Escape);
        assert!(order.len() <= 4, "Escape keeps finding {order:?}");
    }
    assert_eq!(
        order,
        [
            Closes::ColorPanel,
            Closes::FontList,
            Closes::Search
        ]
    );
    assert!(app.color_well.is_none() && app.font_menu.is_none());
    assert!(app.search_query.is_empty());

    let _ = app.update(Message::Resized(Size::new(820., 600.)));
    let _ = app.update(Message::FocusSearch);
    let _ = app.update(Message::SearchSettings("clock".into()));
    let _ = app.update(Message::SearchSettings(String::new()));
    assert!(app.search_open, "clearing the input keeps Search available");
    let _ = app.update(Message::Escape);
    assert!(!app.search_open);

    use crate::settings::tests::native_send;
    let wide = Size::new(1100., 720.);
    let compact = Size::new(820., 600.);
    let mut native = Native::new(wide);
    native_send(&mut app, &mut native, Message::Resized(wide));
    native_send(&mut app, &mut native, Message::FocusSearch);
    native_send(&mut app, &mut native, Message::SearchSettings("clock".into()));
    native.size = compact;
    native_send(&mut app, &mut native, Message::Resized(compact));
    let field = native.bounds(app.settings_view(), "settings-search");
    assert!(native.focused(app.settings_view()).is_some_and(|focus| focus.intersects(&field)));
    native_send(&mut app, &mut native, Message::SearchSettings(String::new()));
    assert!(app.search_open);
    crate::settings::tests::native_click(&mut app, &mut native, "close-settings-search");
    assert!(!app.search_open);
    let _ = app.update(Message::FocusSearch);
    let _ = app.update(Message::Resized(Size::new(1100., 720.)));
    assert!(!app.search_open);
}

#[test]
fn ax10_one_escape_leaves_focused_search_on_both_rails() {
    if child("ax10_one_escape_leaves_focused_search_on_both_rails") {
        return;
    }
    use crate::settings::tests::native_send;
    for size in [SIZE, Size::new(1100., 720.)] {
        let (mut app, _) = Settings::init(Core::default(), Page::Overview);
        let mut native = Native::new(size);
        native_send(&mut app, &mut native, Message::Resized(size));
        native_send(&mut app, &mut native, Message::FocusSearch);
        native_send(
            &mut app,
            &mut native,
            Message::SearchSettings("folder".into()),
        );
        assert_eq!(app.escape_closes(), Some(escape::Closes::Search));
        let event = named(key::Named::Escape, key::Code::Escape);
        let (messages, status) = key_on(&app, &mut native, event.clone());
        assert_eq!(status, Status::Captured);
        assert!(messages.is_empty());
        let id = window::Id::unique();
        assert!(escape::captured_search_key(event.clone(), Status::Ignored, id).is_none());
        let close = escape::captured_search_key(event, status, id).unwrap();
        native_send(&mut app, &mut native, close);
        assert!(app.search_query.is_empty() && !app.search_open);
        assert_eq!(app.page, Page::Overview);
    }
}

#[test]
fn there_is_one_search_field_through_focus_results_and_resize() {
    if child("there_is_one_search_field_through_focus_results_and_resize") {
        return;
    }
    use crate::settings::tests::{native_send, settle_settings};
    let (mut app, initial) = Settings::init(Core::default(), Page::Overview);
    settle_settings(&mut app, initial);
    let mut native = Native::new(SIZE);
    native_send(&mut app, &mut native, Message::Resized(SIZE));
    native_send(&mut app, &mut native, Message::FocusSearch);
    let field = native.bounds(app.settings_view(), "settings-search");
    assert!(native.duplicate_ids(app.settings_view()).is_empty());
    assert!(
        native
            .focused(app.settings_view())
            .is_some_and(|focus| focus.intersects(&field))
    );
    native_send(
        &mut app,
        &mut native,
        Message::SearchSettings("guided setup".into()),
    );
    for size in [SIZE, Size::new(1100., 720.), SIZE] {
        native.size = size;
        native_send(&mut app, &mut native, Message::Resized(size));
        assert!(native.duplicate_ids(app.settings_view()).is_empty());
        let field = native.bounds(app.settings_view(), "settings-search");
        assert!(
            native
                .focused(app.settings_view())
                .is_some_and(|focus| focus.intersects(&field))
        );
        // The rail has no field of its own, so results bring one along.
        assert_eq!(
            native
                .try_bounds(app.settings_view(), "close-settings-search")
                .is_some(),
            app.rail()
        );
        native.text_bounds(app.settings_view(), "Set up again");
    }
    assert!(native.duplicate_ids(app.settings_view()).is_empty());
    native_send(&mut app, &mut native, Message::SearchFirst);
    assert_eq!(app.page, Page::General);
    native.text_bounds(app.settings_view(), "Set up again");
    native_send(&mut app, &mut native, Message::Back);
    assert_eq!(app.search_query, "guided setup");
    assert!(app.search_open);
}

#[test]
fn ax10_escape_leaves_an_open_panel_to_a_drag_in_progress() {
    if child("ax10_escape_leaves_an_open_panel_to_a_drag_in_progress") {
        return;
    }
    use crate::settings::tests::settle_settings;
    let (mut app, initial) = Settings::init(Core::default(), Page::DesktopMotion);
    settle_settings(&mut app, initial);
    app.color_well = Some(color_well::Well::open(color_well::Target::Fit, None));
    app.reorder.source = Some(Widget::Clock);

    assert_eq!(app.escape_closes(), None);
    let _ = app.update(Message::Escape);
    assert!(app.color_well.is_some());
}

#[test]
fn ax11_swatches_say_their_code_and_the_current_one_is_marked() {
    if child("ax11_swatches_say_their_code_and_the_current_one_is_marked") {
        return;
    }
    use crate::settings::tests::{send_settings, settle_settings};
    let (mut app, initial) = Settings::init(Core::default(), Page::DesktopWallpaper);
    settle_settings(&mut app, initial);
    let current = color_well::rgb(color_well::QUICK[2]);
    let target = color_well::Target::Fit;
    send_settings(
        &mut app,
        Message::ColorWell(color_well::Message::Open(target, Some(current))),
    );
    let panel = || {
        app.color_panel(target, &[current])
            .expect("the panel is open")
    };
    let mut native = Native::new(Size::new(420., 520.));
    let nodes = native.a11y(panel());
    let swatches: Vec<_> = nodes
        .iter()
        .filter_map(|(_, name, _)| name.as_deref()?.strip_prefix("Color: #"))
        .collect();
    // The wallpaper's one color, then every suggestion.
    assert_eq!(swatches.len(), 1 + color_well::QUICK.len(), "{nodes:#?}");
    assert!(swatches.contains(&"7BA4F4"), "{swatches:?}");
    native.capture(panel(), &cosmic::Theme::dark(), "ax11-swatches-current");
    native.capture(
        panel(),
        &cosmic::Theme::light(),
        "ax11-swatches-current-light",
    );
}

#[test]
fn ax01_wallpaper_tiles_are_named_after_their_file() {
    use crate::settings::wallpaper::{Pick, Tile};
    let tile = |pick, label: &str| Tile {
        pick,
        label: label.into(),
        missing: false,
        external: false,
    };
    assert_eq!(
        tile(Pick::Image("/pictures/aurora.jpg".into()), "Aurora").name(),
        "Wallpaper: aurora.jpg"
    );
    assert_eq!(
        tile(Pick::Folder("/pictures/Trips".into()), "").name(),
        "Wallpaper folder: Trips"
    );
    assert_eq!(
        tile(Pick::Bundled("dunes.png".into()), "").name(),
        "Wallpaper: dunes.png"
    );
}

#[test]
fn ax11_accessibility_lists_the_keys_that_work_everywhere() {
    if child("ax11_accessibility_lists_the_keys_that_work_everywhere") {
        return;
    }
    use crate::settings::tests::{send_settings, settle_settings};
    let size = Size::new(1280., 800.);
    let (mut app, initial) = Settings::init(Core::default(), Page::DesktopMotion);
    settle_settings(&mut app, initial);
    send_settings(&mut app, Message::Page(Page::DesktopMotion));
    send_settings(&mut app, Message::Resized(size));
    let mut native = Native::new(size);
    let group = native.text_bounds(app.settings_view(), "Keys in this window");
    for title in [
        "Search settings",
        "Undo",
        "Go back",
        "Move between controls",
        "Close",
    ] {
        let row = native.text_bounds(app.settings_view(), title);
        assert!(row.y > group.y, "{title:?} sits under Keys in this window");
    }
    for cap in ["Ctrl", "F", "Z", "Alt", "←", "Tab", "Esc"] {
        assert!(
            !native.text_all(app.settings_view(), cap).is_empty(),
            "the {cap:?} keycap is shown"
        );
    }
    // The rows are named for screen readers like any other row.
    let names: Vec<_> = native
        .a11y(app.settings_view())
        .into_iter()
        .filter_map(|(_, name, _)| name)
        .collect();
    assert!(
        names.iter().any(|name| name == "Move between controls"),
        "{names:?}"
    );
    native.capture(
        app.settings_view(),
        &cosmic::Theme::dark(),
        "ax11-keyboard-group",
    );
    native.capture(
        app.settings_view(),
        &cosmic::Theme::light(),
        "ax11-keyboard-group-light",
    );
}

/// 1366×768 at 150% scaling leaves Settings 910×512 logical pixels.
const SCALED_150: Size = Size::new(910., 512.);

#[test]
fn ax07_at_150_percent_the_selected_page_stays_in_view_in_the_sidebar() {
    if child("ax07_at_150_percent_the_selected_page_stays_in_view_in_the_sidebar") {
        return;
    }
    use crate::settings::tests::{native_send, send_settings, settle_settings};
    let (mut app, initial) = Settings::init(Core::default(), Page::Overview);
    settle_settings(&mut app, initial);
    send_settings(&mut app, Message::Resized(SCALED_150));
    // The title bar takes the top 48 pixels, as in the other captures.
    let mut native = Native::new(Size::new(SCALED_150.width, SCALED_150.height - 48.));
    let height = native.size.height;
    for (page, name) in [
        (Page::DesktopWindows, "windows"),
        (Page::General, "halcyon"),
        (Page::Changes, "changes"),
        (Page::Overview, "looks"),
    ] {
        native_send(&mut app, &mut native, Message::Page(page));
        let id = format!("nav-{}", page.menu().key());
        let entry = native.bounds(app.settings_view(), &id);
        assert!(
            entry.y >= 0. && entry.y + entry.height <= height,
            "{id} is in view: {entry:?} in {height}"
        );
        for (theme, suffix) in [
            (cosmic::Theme::dark(), ""),
            (cosmic::Theme::light(), "-light"),
        ] {
            native.capture(
                app.settings_view(),
                &theme,
                &format!("ax07-150-{name}{suffix}"),
            );
        }
    }
}

#[test]
fn ax07_arrange_buttons_keep_their_words_on_one_line() {
    if child("ax07_arrange_buttons_keep_their_words_on_one_line") {
        return;
    }
    use crate::settings::tests::{native_send, send_settings, settle_settings};
    for (size, name) in [
        (SCALED_150, "910"),
        (Size::new(820., 600.), "820"),
        (Size::new(1280., 800.), "1280"),
    ] {
        let (mut app, initial) = Settings::init(Core::default(), Page::Overview);
        settle_settings(&mut app, initial);
        send_settings(&mut app, Message::Resized(size));
        let mut native = Native::new(Size::new(size.width, size.height - 48.));
        native_send(&mut app, &mut native, Message::Page(Page::Overview));
        native_send(
            &mut app,
            &mut native,
            Message::ObjectTab(navigation::ObjectTab::Content),
        );
        let task = app.update(Message::Canvas(canvas::Message::Start));
        settle_settings(&mut app, task);
        // A button's words are one 20-pixel line; wrapped, they take two.
        let reset = native.text_bounds(app.settings_view(), "Reset layout");
        assert!(
            reset.height <= 24.,
            "Reset layout wraps at {name}: {reset:?}"
        );
        for (theme, suffix) in [
            (cosmic::Theme::dark(), ""),
            (cosmic::Theme::light(), "-light"),
        ] {
            native.capture(
                app.settings_view(),
                &theme,
                &format!("ax07-arrange-{name}{suffix}"),
            );
        }
    }
}

// Browse all looks has an accessible name and opens with Space or Enter.
#[test]
fn home_tiles_take_tab_space_and_enter() {
    if child("home_tiles_take_tab_space_and_enter") {
        return;
    }
    use crate::settings::tests::{send_settings, settle_settings};
    let (mut app, initial) = Settings::init(Core::default(), Page::Home);
    settle_settings(&mut app, initial);
    send_settings(&mut app, Message::Resized(SIZE));
    let mut native = Native::new(SIZE);
    let nodes = native.a11y(app.settings_view());
    assert!(nodes.iter().any(|(role, name, _)| *role == Role::Button
        && name.as_deref() == Some("All looks")));
    let reached = (0..120).any(|_| {
        tab(&mut native, || app.settings_view());
        let tile = native.bounds(app.settings_view(), "home-looks");
        native
            .focused(app.settings_view())
            .is_some_and(|focus| tile.intersects(&focus))
    });
    assert!(reached, "Tab reaches the Looks gallery");
    // Space opens the tile's page, as a press does.
    let (messages, status) = key_on(&app, &mut native, space());
    assert_eq!(status, Status::Captured);
    assert!(
        matches!(&messages[..], [Message::Page(Page::DesktopProfiles)]),
        "{messages:?}"
    );
    // So does Enter.
    let (messages, _) = key_on(
        &app,
        &mut native,
        named(key::Named::Enter, key::Code::Enter),
    );
    assert!(
        matches!(&messages[..], [Message::Page(Page::DesktopProfiles)]),
        "{messages:?}"
    );
    for message in messages {
        send_settings(&mut app, message);
    }
    assert_eq!(app.page, Page::DesktopProfiles);
}

#[test]
fn desktop_content_switches_are_named_and_undoable_from_settings() {
    use crate::settings::tests::{send_settings, settle_settings};
    if child("desktop_content_switches_are_named_and_undoable_from_settings") {
        return;
    }
    let (mut app, initial) = Settings::init(Core::default(), Page::Overview);
    settle_settings(&mut app, initial);
    send_settings(&mut app, Message::Resized(SIZE));
    let mut native = Native::new(SIZE);
    for (page, title, widget, key) in [
        (
            Page::Clock,
            "Click through the clock",
            Widget::Clock,
            "click_through",
        ),
        (
            Page::Devices,
            "Hide device names",
            Widget::Devices,
            "hide_names",
        ),
        (
            Page::Tiles,
            "Show last update",
            Widget::Tiles,
            "show_updated",
        ),
    ] {
        send_settings(&mut app, Message::Page(page));
        assert!(
            native
                .a11y(app.settings_view())
                .iter()
                .any(|(role, label, _)| *role == Role::Switch && label.as_deref() == Some(title))
        );
        let read = || {
            let cfg = Config::load();
            match widget {
                Widget::Clock => cfg.clock.click_through,
                Widget::Devices => cfg.devices.hide_names,
                _ => cfg.tiles.show_updated,
            }
        };
        assert!(!read());
        tab_to(&app, &mut native, title);
        let (messages, status) = key_on(&app, &mut native, space());
        assert_eq!(status, Status::Captured);
        assert!(
            matches!(&messages[..],
                [Message::Tools(tools::Message::Option(w, name, value))]
                    if *w == widget && *name == key && value.as_bool() == Some(true)
            ) || (widget == Widget::Clock && matches!(&messages[..], [Message::ClockClickThrough(true)])),
            "{messages:?}"
        );
        for message in messages {
            send_settings(&mut app, message);
        }
        assert!(read(), "{key} must survive reload");
        if widget == Widget::Devices {
            let text = native.pictured_text(app.settings_view());
            assert!(!text.iter().any(|line| line.contains("Pixel 8")));
        }
        send_settings(&mut app, Message::UndoDesktop);
        assert!(
            !read(),
            "{key} should be undoable without enabling the widget"
        );
    }
}

#[test]
fn living_theme_switches_support_search_keyboard_clicks_and_undo() {
    use crate::config::living::Effect;
    use crate::settings::tests::{native_click, native_reveal, send_settings, settle_settings};
    if child("living_theme_switches_support_search_keyboard_clicks_and_undo") {
        return;
    }
    let (mut app, initial) = Settings::init(Core::default(), Page::Themes);
    settle_settings(&mut app, initial);
    send_settings(&mut app, Message::Page(Page::Themes));
    send_settings(&mut app, Message::Resized(SIZE));
    let mut ui = Native::new(SIZE);
    assert_eq!(
        navigation::search("Live effects")[0].target(),
        Page::Themes
    );
    for (effect, anchor) in [
        (Effect::Warmth, "living-warmth"),
        (Effect::Pointer, "living-pointer"),
    ] {
        let label = effect.label();
        let hit = navigation::search(label)[0];
        assert_eq!((hit.target(), hit.anchor()), (Page::Themes, anchor));
        assert!(
            ui.a11y(app.settings_view())
                .iter()
                .any(|(role, title, _)| *role == Role::Switch && title.as_deref() == Some(label))
        );
        assert!(!effect.enabled(&Config::load()));
        let id = format!("{anchor}-switch");
        assert!(
            (0..100).any(|_| {
                tab(&mut ui, || app.settings_view());
                let switch = ui.bounds(app.settings_view(), &id);
                ui.focused(app.settings_view())
                    .is_some_and(|focus| focus.intersects(&switch))
            }),
            "Tab must reach {label}"
        );
        let (messages, status) = key_on(&app, &mut ui, space());
        assert_eq!(status, Status::Captured);
        assert!(
            matches!(&messages[..], [Message::LivingTheme(e,true)] if *e == effect),
            "{messages:?}"
        );
        for message in messages {
            send_settings(&mut app, message);
        }
        assert!(
            effect.enabled(&Config::load()),
            "{label} must survive reload"
        );
        send_settings(&mut app, Message::UndoPreferences);
        assert!(!effect.enabled(&Config::load()), "{label} must be undoable");
        native_click(&mut app, &mut ui, &id);
        assert!(effect.enabled(&Config::load()));
    }
    assert!(Config::load().appearance.evening_warmth);
    for (size, theme, label) in [
        (SIZE, cosmic::Theme::dark(), "compact"),
        (Size::new(1280., 800.), cosmic::Theme::light(), "wide"),
        (SIZE, cosmic::Theme::light_hc(), "contrast"),
    ] {
        send_settings(&mut app, Message::Resized(size));
        let mut native = Native::new(size);
        native_reveal(&app, &mut native, "living-themes");
        native.capture(
            app.settings_view(),
            &theme,
            &format!("living-controls-{label}"),
        );
    }
    // Unknown motion preferences must not be reported as an explicit request.
    let mut ui = Native::new(SIZE);
    app.system_animations = false;
    app.system_reduce_motion = false;
    let paused = "Paused while Reduce motion is on.";
    assert!(
        !ui.all_text(app.settings_view())
            .iter()
            .any(|text| text == paused)
    );
    app.system_reduce_motion = true;
    assert!(
        ui.all_text(app.settings_view())
            .iter()
            .any(|text| text == paused)
    );
    native_click(&mut app, &mut ui, "living-pointer-switch");
    let saved = Config::load();
    assert!(!saved.appearance.pointer_highlight && saved.appearance.evening_warmth);
}
