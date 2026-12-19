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
            ui.capture(view(w, &c, size, &state), &cosmic::Theme::dark(), &key);
            captures.push((w, key, c, size, state));
        }
    }
    for (w, key, c, size, state) in captures {
        let _card = crate::widget_style::for_card(w);
        ui.size = Size::new(size[0], size[1]);
        assert_fits(&mut ui, || view(w, &c, size, &state), &key);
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
    ] {
        let mut c = Config::default();
        let size = super::super::size(w, &c);
        let state = samples::readings(w, &mut c);
        let render = || view(w, &c, size, &state);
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
fn mixer_keyboard_and_modified_wheel_adjust_only_the_aimed_channel() {
    use cosmic::iced::keyboard::{self, key};
    let mut config = Config::default();
    let size = [440., 250.];
    let mut ui = Native::new(Size::new(size[0], size[1]));
    let w = Widget::Mixer;
    let state = samples::readings(w, &mut config);
    let render = || view(w, &config, size, &state);
    let point = ui.bounds(render(), "mixer-Output-0-level").center();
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
    assert!(ui.event(render(), wheel.clone(), point).0.is_empty());
    let steps = ui.event(render(), up, point).0;
    assert!(
        matches!(steps.as_slice(),[Action::AudioSlide(t,65)] if t.kind==mixer::Kind::Output && t.index==0)
    );
    let _ = ui.event(
        render(),
        Event::Keyboard(keyboard::Event::ModifiersChanged(keyboard::Modifiers::CTRL)),
        point,
    );
    let steps = ui.event(render(), wheel, point).0;
    assert!(
        matches!(steps.as_slice(),[Action::AudioSlide(t,63)] if t.kind==mixer::Kind::Output && t.index==0)
    );
}

#[test]
fn each_setup_action_opens_the_right_editor_and_uses_a_bounded_hit_area() {
    for w in [
        Widget::Github,
        Widget::Countdown,
        Widget::Clipboard,
        Widget::Habits,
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
