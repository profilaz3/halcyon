use super::*;
use crate::native_test::Native;
use cosmic::iced::{Event, Size, mouse};

fn assert_fits(ui: &mut Native, view: impl Fn() -> Card, key: &str) {
    let text = ui.placed_text(view());
    assert!(!text.is_empty(), "{key} has content");
    for (label, bounds) in text {
        assert!(
            bounds.x >= -0.5
                && bounds.y >= -0.5
                && bounds.x + bounds.width <= ui.size.width + 0.5
                && bounds.y + bounds.height <= ui.size.height + 0.5,
            "{key} {label} at {bounds:?} outside {:?}",
            ui.size
        );
    }
    assert!(ui.duplicate_ids(view()).is_empty(), "{key} ids");
    for r in ui.focus_stops(view()) {
        assert!(
            r.x >= 0.
                && r.y >= 0.
                && r.x + r.width <= ui.size.width + 0.5
                && r.y + r.height <= ui.size.height + 0.5,
            "{key} focus {r:?}"
        );
    }
}

#[test]
fn personal_cards_fit_their_minimum_standard_and_wide_viewports() {
    let mut config = Config::default();
    config.clipboard.show_preview = true;
    let mut ui = Native::new(Size::new(420., 300.));
    let mut captures = Vec::new();
    for w in Widget::PERSONAL {
        let _card = crate::widget_style::for_card(w);
        let standard = super::super::size(w, &config);
        for (name, size) in [
            ("compact", crate::layout::minimum_size(w)),
            ("normal", standard),
            ("wide", [490., 290.]),
        ] {
            let key = format!("{}-{name}", w.key());
            let mut c = config.clone();
            let state = samples::readings(w, &mut c);
            ui.size = Size::new(size[0], size[1]);
            ui.capture(
                sample_view(w, &c, size, &state),
                &cosmic::Theme::dark(),
                &key,
            );
            captures.push((w, key, c, size, state));
        }
    }
    for (w, key, c, size, state) in captures {
        let _card = crate::widget_style::for_card(w);
        ui.size = Size::new(size[0], size[1]);
        assert_fits(&mut ui, || sample_view(w, &c, size, &state), &key);
    }
}

#[test]
fn briefing_keeps_saved_weather_labeled_at_every_size() {
    let mut config = Config::default();
    let w = Widget::Briefing;
    let state = samples::readings(w, &mut config);
    let _card = crate::widget_style::for_card(w);
    let mut brief = crate::widgets::desk::Brief::example(&config);
    let status = "Saved · 4h ago · Refresh failed";
    brief.weather_status = Some(status.into());
    for size in [
        crate::layout::minimum_size(w),
        super::super::size(w, &config),
        [490., 290.],
    ] {
        let mut ui = Native::new(Size::new(size[0], size[1]));
        let render = || briefing(&config, size, &state, &brief);
        assert_fits(&mut ui, render, "briefing-offline");
        let text = ui.placed_text(render());
        for expected in [status, "21°", "Design review"] {
            assert!(
                text.iter().any(|(s, _)| s == expected),
                "{expected} {size:?}"
            );
        }
    }
}

#[test]
fn samples_use_the_persons_own_place_and_plain_examples() {
    let mut config = Config::default();
    let texts = |w, config: &Config| -> Vec<String> {
        let _card = crate::widget_style::for_card(w);
        Native::new(Size::new(490., 290.))
            .placed_text(sample(w, config, [490., 290.]))
            .into_iter()
            .map(|(text, _)| text)
            .collect()
    };
    let has = |texts: &[String], text: &str| texts.iter().any(|t| t == text);

    // Without a place the sample names none.
    let shown = texts(Widget::Briefing, &config);
    assert!(has(&shown, "Partly cloudy"), "{shown:?}");
    assert!(has(&shown, "Weekend trip"), "{shown:?}");
    config.location = Some(crate::config::Location {
        name: "Lisbon".into(),
        latitude: 38.7,
        longitude: -9.1,
        timezone: None,
    });
    let shown = texts(Widget::Briefing, &config);
    assert!(has(&shown, "Lisbon · Partly cloudy"), "{shown:?}");

    let shown = texts(Widget::Storage, &config);
    assert!(has(&shown, "System disk"), "{shown:?}");
}

#[test]
fn personal_cards_have_real_targets_and_hide_sensitive_previews() {
    let mut ui = Native::new(Size::new(420., 300.));
    for (w, id) in [
        (Widget::Mixer, "mixer-Output-0-mute"),
        (Widget::Storage, "storage-scan"),
        (Widget::Github, "github-check"),
        (Widget::Network, "network-probe"),
        (Widget::Clipboard, "clipboard-pause"),
        (Widget::Habits, "habit-1"),
        (Widget::Briefing, "briefing-weather"),
        (Widget::QuickLaunch, "quick_launch-0"),
        (Widget::Scratchpad, "scratchpad-paste"),
    ] {
        let mut c = Config::default();
        let size = super::super::size(w, &c);
        let state = samples::readings(w, &mut c);
        let render = || sample_view(w, &c, size, &state);
        ui.size = Size::new(size[0], size[1]);
        let r = ui.bounds(render(), id);
        assert!(r.width >= 20. && r.height >= 18., "{id} target {r:?}");
        let mut clicks = vec![];
        for event in [
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            clicks.extend(ui.event(render(), Event::Mouse(event), r.center()).0);
        }
        assert_eq!(clicks.len(), 1, "{w:?} {id}");
        assert_eq!(clicks[0].widget(), w);
        if w == Widget::Clipboard {
            let texts = ui.all_text(render()).join(" ");
            assert!(
                !texts.contains("sketches") && !texts.contains("example.org"),
                "hidden text leaked"
            );
        }
    }
}

#[test]
fn personal_cards_empty_error_and_recovery_fit() {
    for w in Widget::PERSONAL {
        let size = crate::layout::minimum_size(w);
        let mut ui = Native::new(Size::new(size[0], size[1]));
        let mut config = Config::default();
        let mut state = State::default();
        ui.capture(
            view(w, &config, size, &state),
            &cosmic::Theme::dark(),
            &format!("{}-welcome", w.key()),
        );
        assert_fits(&mut ui, || view(w, &config, size, &state), w.key());
        state.audio.error = Some("Audio unavailable. Check PipeWire or PulseAudio and pactl.");
        state.disk.scan = Some(Err("Could not read Home"));
        config.github.repository = github::Repository::new("example/desktop", false).ok();
        state.github.error =
            Some("Check the repository name or use GitHub CLI for private access.");
        config.clipboard.capture = true;
        state.traffic.record(None);
        config.habits.items.push(habits::Habit {
            id: 1,
            name: "Practice".into(),
        });
        state.habits.error = true;
        ui.capture(
            view(w, &config, size, &state),
            &cosmic::Theme::dark(),
            &format!("{}-recover", w.key()),
        );
        assert_fits(&mut ui, || view(w, &config, size, &state), w.key());
    }
}

#[test]
fn mixer_tab_and_arrows_control_only_the_focused_channel_at_every_size() {
    use cosmic::iced::{
        advanced::widget::operation::focusable,
        keyboard::{self, key},
    };
    use iced_accessibility::accesskit::Role;
    let mut config = Config::default();
    let w = Widget::Mixer;
    let state = samples::readings(w, &mut config);
    let key = keyboard::Key::Named(key::Named::ArrowUp);
    let up = Event::Keyboard(keyboard::Event::KeyPressed {
        modified_key: key.clone(),
        key,
        physical_key: key::Physical::Code(key::Code::ArrowUp),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
        text: None,
        repeat: false,
    });
    let wheel = Event::Mouse(mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Lines { x: 0., y: -1. },
    });
    for (key, size) in [
        ("compact", crate::layout::minimum_size(w)),
        ("normal", super::super::size(w, &config)),
        ("wide", [440., 250.]),
    ] {
        let mut ui = Native::new(Size::new(size[0], size[1]));
        let render = || view(w, &config, size, &state);
        let outputs = ui.bounds(render(), "mixer-Output-0-level");
        let inputs = ui.bounds(render(), "mixer-Input-1-level");
        let names = ui.a11y(render());
        for label in ["Speakers volume", "Microphone volume"] {
            assert!(
                names
                    .iter()
                    .any(|(r, n, _)| *r == Role::Slider && n.as_deref() == Some(label)),
                "{key} {label}: {names:?}"
            );
        }
        // The pointer over a different slider must neither steal nor duplicate a step.
        assert!(ui.event(render(), up.clone(), inputs.center()).0.is_empty());
        for (aim, hover, kind, expected) in [
            (outputs, inputs, mixer::Kind::Output, 65),
            (inputs, outputs, mixer::Kind::Input, 39),
        ] {
            for _ in 0..ui.focus_stops(render()).len() {
                ui.operate(render(), Box::new(focusable::focus_next()));
                if ui
                    .focused(render())
                    .is_some_and(|r| r.contains(aim.center()))
                {
                    break;
                }
            }
            assert!(
                ui.focused(render())
                    .is_some_and(|r| r.contains(aim.center())),
                "{key} {kind:?}"
            );
            ui.capture(
                render(),
                &cosmic::Theme::dark(),
                &format!("mixer-{key}-{kind:?}-focused"),
            );
            let steps = ui.event(render(), up.clone(), hover.center()).0;
            assert!(
                matches!(steps.as_slice(), [Action::AudioSlide(t, v)] if t.kind == kind && *v == expected),
                "{key} {kind:?} had {} actions",
                steps.len()
            );
        }
        assert!(
            ui.event(render(), wheel.clone(), outputs.center())
                .0
                .is_empty()
        );
        let _ = ui.event(
            render(),
            Event::Keyboard(keyboard::Event::ModifiersChanged(keyboard::Modifiers::CTRL)),
            outputs.center(),
        );
        let steps = ui.event(render(), wheel.clone(), outputs.center()).0;
        assert!(
            matches!(steps.as_slice(),[Action::AudioSlide(t,63)] if t.kind==mixer::Kind::Output && t.index==0)
        );
    }
}

#[test]
fn mixer_focus_follows_the_stream_across_reorder_and_drops_on_id_reuse() {
    use cosmic::iced::advanced::widget::operation::focusable;
    let mut config = Config::default();
    let w = Widget::Mixer;
    let mut state = samples::readings(w, &mut config);
    let mut ui = Native::new(Size::new(360., 242.));
    let render = |s: &State| view(w, &config, [360., 242.], s);
    let id = "mixer-App-2-level";
    let position = ui.bounds(render(&state), id).center();
    for _ in 0..ui.focus_stops(render(&state)).len() {
        ui.operate(render(&state), Box::new(focusable::focus_next()));
        if ui
            .focused(render(&state))
            .is_some_and(|r| r.contains(position))
        {
            break;
        }
    }
    assert!(
        ui.focused(render(&state))
            .is_some_and(|r| r.contains(position))
    );
    state.audio.mix.as_mut().unwrap().channels.swap(2, 3);
    let after = ui.bounds(render(&state), id).center();
    assert_ne!(after, position);
    assert!(
        ui.focused(render(&state))
            .is_some_and(|r| r.contains(after))
    );
    state.audio.mix.as_mut().unwrap().channels[3]
        .target
        .identity = "new stream".into();
    assert!(
        ui.focused(render(&state)).is_none(),
        "never adjust a new stream with the old one's focus"
    );
}

#[test]
fn each_setup_action_opens_the_right_editor_and_uses_a_bounded_hit_area() {
    for w in [
        Widget::Github,
        Widget::Countdown,
        Widget::Clipboard,
        Widget::Habits,
        Widget::QuickLaunch,
    ] {
        let config = Config::default();
        let size = crate::layout::minimum_size(w);
        let mut ui = Native::new(Size::new(size[0], size[1]));
        let state = State::default();
        let render = || view(w, &config, size, &state);
        let id = format!("{}-action", w.key());
        let hit = ui.bounds(render(), &id);
        assert!(
            hit.width >= 48. && hit.height >= 20. && hit.width < size[0] - 32.,
            "{id} {hit:?}"
        );
        let mut clicks = vec![];
        for event in [
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            clicks.extend(ui.event(render(), Event::Mouse(event), hit.center()).0);
        }
        assert!(
            matches!(clicks.as_slice(),[Action::Settings(editor)] if *editor==w),
            "{w:?}"
        );
    }
}

#[test]
fn quick_launch_strip_uses_every_slot_and_pages_on_narrow_desktops() {
    let widget = Widget::QuickLaunch;
    let mut config = Config::default();
    let mut state = samples::readings(widget, &mut config);
    let mut ui = Native::new(Size::new(365., 66.));
    let strip = || view(widget, &config, [365., 66.], &state);
    assert!(ui.try_bounds(strip(), "quick_launch-next").is_none());
    let mut last = 0.;
    for index in 0..8 {
        let b = ui.bounds(strip(), &format!("quick_launch-{index}"));
        assert!(
            b.x >= last && b.width >= 40. && b.x + b.width <= 365.,
            "{b:?}"
        );
        assert!(b.height >= 40. && b.y + b.height <= 66., "{b:?}");
        last = b.x + b.width - 0.01;
    }
    let small = crate::layout::minimum_size(widget);
    ui.size = Size::new(small[0], small[1]);
    let mut seen = Vec::new();
    for offset in [0, 3, 6] {
        state.offsets.insert(widget, offset);
        let page = || view(widget, &config, small, &state);
        let next = ui.bounds(page(), "quick_launch-next");
        for index in 0..8 {
            if let Some(b) = ui.try_bounds(page(), &format!("quick_launch-{index}")) {
                assert!(b.x + b.width <= next.x, "{b:?} and {next:?}");
                seen.push(index);
            }
        }
    }
    assert_eq!(seen, (0..8).collect::<Vec<_>>());
}

#[test]
fn quick_launch_distinguishes_clicks_moves_and_abandoned_drags() {
    use cosmic::iced::Point;
    let w = Widget::QuickLaunch;
    let mut c = Config::default();
    let state = samples::readings(w, &mut c);
    for size in [[365., 66.], [330., 216.], [274., 185.]] {
        let mut ui = Native::new(Size::new(size[0], size[1]));
        let render = || view(w, &c, size, &state);
        let from = ui.bounds(render(), "quick_launch-0").center();
        let to = ui.bounds(render(), "quick_launch-2").center();
        let outside = Point::new(2., 4.);
        for (over, release, expected) in [
            (from, from, "click"),
            (to, from, "cancel"),
            (to, outside, "cancel"),
            (to, to, "move"),
        ] {
            let mut actions = vec![];
            for (event, at) in [
                (mouse::Event::ButtonPressed(mouse::Button::Left), from),
                (mouse::Event::CursorMoved { position: over }, over),
                (mouse::Event::ButtonReleased(mouse::Button::Left), release),
            ] {
                actions.extend(ui.event(render(), Event::Mouse(event), at).0);
            }
            let result = match actions.as_slice() {
                [Action::Launch(a)] if *a == c.quick_launch.items[0] => "click",
                [Action::MoveShortcut(a, b)]
                    if *a == c.quick_launch.items[0] && *b == c.quick_launch.items[2] =>
                {
                    "move"
                }
                [] => "cancel",
                _ => "unexpected",
            };
            assert_eq!(result, expected, "{size:?}");
        }
    }
}

#[test]
fn quick_launch_keyboard_move_retains_focus_on_the_destination() {
    use cosmic::iced::{
        advanced::widget::operation::focusable,
        keyboard::{self, key},
    };
    let mut c = Config::default();
    let w = Widget::QuickLaunch;
    let state = samples::readings(w, &mut c);
    let size = [330., 216.];
    let mut ui = Native::new(Size::new(size[0], size[1]));
    let render = |c: &Config| view(w, c, size, &state);
    let first = ui.bounds(render(&c), "quick_launch-0");
    for _ in 0..3 {
        ui.operate(render(&c), Box::new(focusable::focus_next()));
        if ui
            .focused(render(&c))
            .is_some_and(|r| r.contains(first.center()))
        {
            break;
        }
    }
    let key = keyboard::Key::Named(key::Named::ArrowRight);
    let event = Event::Keyboard(keyboard::Event::KeyPressed {
        modified_key: key.clone(),
        key,
        physical_key: key::Physical::Code(key::Code::ArrowRight),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::ALT,
        text: None,
        repeat: false,
    });
    let actions = ui.event(render(&c), event, first.center()).0;
    assert!(matches!(actions.as_slice(), [Action::MoveShortcut(a,b)]
        if *a == c.quick_launch.items[0] && *b == c.quick_launch.items[1]));
    c.quick_launch.items.swap(0, 1);
    let target = ui.bounds(render(&c), "quick_launch-1");
    assert!(
        ui.focused(render(&c))
            .is_some_and(|r| r.contains(target.center()))
    );
}

#[test]
fn scratchpad_compact_rows_and_editor_keep_private_text_private() {
    let w = Widget::Scratchpad;
    let mut c = Config::default();
    let mut state = samples::readings(w, &mut c);
    let size = crate::layout::minimum_size(w);
    let mut ui = Native::new(Size::new(size[0], size[1]));
    let render = |c: &Config, state: &State| view(w, c, size, state);
    assert!(
        ui.try_bounds(render(&c, &state), "scratchpad-next")
            .is_some()
    );
    let first = state.pad.history.items[0].0;
    let edit = format!("scratchpad-edit-{first}");
    assert!(ui.try_bounds(render(&c, &state), &edit).is_some());
    c.scratchpad.show_preview = false;
    assert!(ui.try_bounds(render(&c, &state), &edit).is_none());
    let text = ui.all_text(render(&c, &state)).join(" ");
    assert!(!text.contains("battery") && !text.contains("tickets"));
    state.pad.draft = Some("test note".into());
    assert_fits(&mut ui, || render(&c, &state), "compact-input");
    state.pad.history.private = true;
    assert!(
        !ui.all_text(render(&c, &state))
            .join(" ")
            .contains("test note")
    );
    assert_eq!(ui.drop_targets(render(&c, &state)).len(), 0);
}

#[test]
fn scratchpad_touch_reveals_hidden_removal_before_it_can_act() {
    use cosmic::iced::{touch, window};
    let w = Widget::Scratchpad;
    let mut config = Config::default();
    let state = samples::readings(w, &mut config);
    let first = state.pad.history.items[0].0;
    let render = || view(w, &config, [330., 216.], &state);
    let mut ui = Native::new(Size::new(330., 216.));
    for target in [
        "scratchpad-clear".to_owned(),
        format!("scratchpad-forget-{first}"),
    ] {
        let position = ui.bounds(render(), &target).center();
        let id = touch::Finger(1);
        let mut tap = || {
            let mut actions = Vec::new();
            for event in [
                Event::Touch(touch::Event::FingerPressed { id, position }),
                Event::Window(window::Event::RedrawRequested(std::time::Instant::now())),
                Event::Touch(touch::Event::FingerLifted { id, position }),
            ] {
                actions.extend(ui.event(render(), event, position).0);
            }
            actions
        };
        assert!(tap().is_empty(), "first tap activated {target}");
        assert_eq!(
            tap().len(),
            1,
            "visible {target} should work on the next tap"
        );
    }
}
