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
    let mut brief = crate::widgets::desk::Brief::example();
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
