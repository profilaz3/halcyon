use super::*;
use crate::displays::test_support::isolated;
use crate::native_test::Native;
use cosmic::Application;
use cosmic::iced::{
    Event, Size,
    keyboard::{Key, key::Named},
};

fn fixture() -> Config {
    Config::save_changes(serde_json::json!({
        "enabled_widgets":["weather","calendar"],
        "glance":{"enabled":false}, "music":{"enabled":false},
        "widget_positions":{"calendar":[0.98,0.24],"weather":[0.04,0.24]},
        "widget_sizes":{"calendar":[320.,280.],"weather":[330.,270.]},
        "placement":{"snap":false}, "settings_animations":false,
        "future_option": {"keep":42}
    }))
    .unwrap()
}

fn begin_drop(cards: &mut Cards, ui: &mut Native, member: Widget, target: Widget) {
    let start = ui
        .bounds(
            cards.layout_view(),
            &format!("arrange-card-{}", member.key()),
        )
        .center();
    let end = ui
        .bounds(
            cards.layout_view(),
            &format!("arrange-card-{}", target.key()),
        )
        .center();
    let _ = cards.layout_pointer(mouse::Event::CursorMoved { position: start });
    let (messages, _) = ui.event(
        cards.layout_view(),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        start,
    );
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, Message::LayoutPress(w) if *w == member)),
        "{messages:?}"
    );
    for msg in messages {
        let _ = cards.update(msg);
    }
    let _ = cards.layout_pointer(mouse::Event::CursorMoved { position: end });
    assert_eq!(cards.stack_drop_target(), Some(target));
    assert!(
        ui.try_bounds(cards.layout_view(), "arrange-stack-drop")
            .is_some()
    );
    let _ = ui.event(
        cards.layout_view(),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        end,
    );
}

fn release(cards: &mut Cards) {
    let _ = cards.layout_pointer(mouse::Event::ButtonReleased(mouse::Button::Left));
    assert!(
        cards.layout_editor.error.is_none(),
        "{:?}",
        cards.layout_editor.error
    );
}

fn assert_preferences(saved: &Config, original: &Config) {
    assert_eq!(saved.widget_positions, original.widget_positions);
    assert_eq!(saved.widget_sizes, original.widget_sizes);
    assert_eq!(saved.enabled_widgets, original.enabled_widgets);
    let raw: serde_json::Value =
        serde_json::from_slice(&std::fs::read(Config::path().unwrap()).unwrap()).unwrap();
    assert_eq!(raw["future_option"]["keep"], 42);
}

#[test]
fn widget_stack_native_drag_switch_separate_and_restart() {
    if isolated("app::layout::stacks::tests::widget_stack_native_drag_switch_separate_and_restart")
    {
        return;
    }
    let original = fixture();
    let (mut cards, _) = Cards::init(Core::default(), original.clone());
    let _wire = cards.test_output_ready();
    cards.screen_size = [820., 600.];
    let theme = cosmic::Theme::dark();
    let mut ui = Native::new(Size::new(820., 600.));
    let _ = cards.update(Message::Arrange);
    begin_drop(&mut cards, &mut ui, Widget::Weather, Widget::Calendar);
    ui.capture(cards.layout_view(), &theme, "drop-820");
    release(&mut cards);
    assert_eq!(cards.stack_page(Widget::Calendar), Widget::Weather);
    assert_eq!(Config::load().widget_stacks.len(), 1);
    assert!(
        ui.try_bounds(cards.layout_view(), "arrange-card-weather")
            .is_none()
    );
    let strip = ui.bounds(cards.layout_view(), "stack-pages-calendar");
    let outer = ui.bounds(cards.layout_view(), "arrange-card-calendar");
    assert!(outer.contains(strip.center()));
    assert!(strip.width <= 16. && strip.x > outer.center_x());
    assert!((strip.center_y() - outer.center_y()).abs() < 1.);
    let current = ui.bounds(cards.layout_view(), "stack-dot-calendar-1");
    assert!(
        current.height
            > ui.bounds(cards.layout_view(), "stack-dot-calendar-0")
                .height
    );
    ui.capture(cards.layout_view(), &theme, "arrange-820");
    let _ = cards.update(Message::LayoutKey(Key::Named(Named::PageDown), false));
    assert_eq!(cards.stack_page(Widget::Weather), Widget::Calendar);
    let _ = cards.update(Message::LayoutKey(Key::Named(Named::ArrowDown), false));
    let _ = cards.update(Message::LayoutResize([1, 1]));
    let _ = cards.update(Message::LayoutFinish(true));
    let saved = Config::load();
    assert_preferences(&saved, &original);
    let (mut cards, _) = Cards::init(Core::default(), saved);
    let _wire = cards.test_output_ready();
    cards.screen_size = [820., 600.];
    let _ = cards.sync_widget_surfaces();
    assert!(cards.card_surface_needed(Widget::Calendar));
    assert!(!cards.card_surface_needed(Widget::Weather));
    let at = cards.placed_position(Widget::Calendar);
    let size = cards.widget_size(Widget::Calendar);
    let margin = cards.shadow_px().1 as f32;
    let mut page = Native::new(Size::new(size[0] + margin, size[1] + margin));
    let view = |app: &Cards| app.stack_page(Widget::Calendar);
    page.capture(
        cards.individual_widget(view(&cards)),
        &theme,
        "desktop-calendar",
    );
    let point = page
        .bounds(
            cards.individual_widget(view(&cards)),
            "stack-pages-calendar",
        )
        .center();
    let delta = mouse::ScrollDelta::Lines { x: 0., y: -1. };
    let (messages, status) = page.event(
        cards.individual_widget(view(&cards)),
        Event::Mouse(mouse::Event::WheelScrolled { delta }),
        point,
    );
    assert_eq!(status, cosmic::iced::event::Status::Ignored);
    assert!(messages.is_empty(), "{messages:?}");
    let _ = cards.update(Message::StackWheel(cards.widget_id(view(&cards)), delta));
    assert_eq!(view(&cards), Widget::Weather);
    assert_eq!(Config::load().widget_stacks[0].selected, Widget::Weather);
    assert_eq!(cards.widget_size(Widget::Weather), size);
    assert_eq!(cards.placed_position(Widget::Weather), at);
    // A page switch must not replace the window, take the keyboard away
    // or leave an invisible target over the old page.
    assert!(cards.card_surface_needed(Widget::Calendar));
    assert!(!cards.card_surface_needed(Widget::Weather));
    assert!(!cards.card_input_rects(Widget::Calendar).is_empty());
    assert!(cards.card_input_rects(Widget::Weather).is_empty());
    assert_eq!(
        cards.surface_of(Widget::Weather),
        cards.widget_id(Widget::Calendar)
    );
    page.capture(
        cards.individual_widget(view(&cards)),
        &theme,
        "desktop-weather",
    );
    let _ = cards.update(Message::KeyInput(
        cards.surface_of(Widget::Weather),
        Key::Named(Named::PageUp),
        keyboard::Modifiers::empty(),
    ));
    assert_eq!(view(&cards), Widget::Calendar);
    cards.screen_size = [1920., 1080.];
    let _ = cards.update(Message::Arrange);
    let _ = cards.update(Message::LayoutSelect(Widget::Calendar));
    let mut wide = Native::new(Size::new(1920., 1080.));
    wide.capture(cards.layout_view(), &theme, "arrange-1920");
    let point = wide
        .bounds(cards.layout_view(), "stack-unstack-calendar")
        .center();
    for event in [
        mouse::Event::ButtonPressed(mouse::Button::Left),
        mouse::Event::ButtonReleased(mouse::Button::Left),
    ] {
        let (messages, _) = wide.event(cards.layout_view(), Event::Mouse(event), point);
        for msg in messages {
            let _ = cards.update(msg);
        }
    }
    assert!(cards.layout_editor.stacks.is_empty());
    let _ = cards.update(Message::LayoutFinish(true));
    let restored = Config::load();
    assert!(restored.widget_stacks.is_empty());
    assert_preferences(&restored, &original);
}

#[test]
fn widget_stack_cancel_undo_near_miss_and_resize() {
    if isolated("app::layout::stacks::tests::widget_stack_cancel_undo_near_miss_and_resize") {
        return;
    }
    let original = fixture();
    let (mut cards, _) = Cards::init(Core::default(), original.clone());
    let _wire = cards.test_output_ready();
    cards.screen_size = [1280., 720.];
    let mut ui = Native::new(Size::new(1280., 720.));
    let _ = cards.update(Message::Arrange);
    let target = cards.arrange_box(Widget::Calendar);
    let near = Point::new(target.at[0] + 2., target.at[1] + 32.);
    cards.layout_press(Widget::Weather);
    let _ = cards.layout_pointer(mouse::Event::CursorMoved { position: near });
    assert_eq!(cards.stack_drop_target(), None);
    cards.cancel_layout_drag();
    cards.layout_resize_press(Widget::Weather);
    let _ = cards.layout_pointer(mouse::Event::CursorMoved {
        position: Point::new(near.x + 70., near.y + 60.),
    });
    assert_eq!(cards.stack_drop_target(), None);
    cards.cancel_layout_drag();
    begin_drop(&mut cards, &mut ui, Widget::Weather, Widget::Calendar);
    release(&mut cards);
    let _ = cards.update(Message::LayoutUndo);
    assert!(Config::load().widget_stacks.is_empty());
    begin_drop(&mut cards, &mut ui, Widget::Weather, Widget::Calendar);
    release(&mut cards);
    let _ = cards.update(Message::LayoutKey(Key::Character("u".into()), false));
    assert!(Config::load().widget_stacks.is_empty());
    let _ = cards.update(Message::LayoutUndo);
    assert_eq!(Config::load().widget_stacks.len(), 1);
    let _ = cards.update(Message::LayoutFinish(false));
    assert!(cards.paused_layout.is_none());
    assert!(Config::load().widget_stacks.is_empty());
    assert_preferences(&Config::load(), &original);
}

#[test]
fn widget_stack_music_follows_start_but_never_overrides_a_manual_page() {
    if isolated(
        "app::layout::stacks::tests::widget_stack_music_follows_start_but_never_overrides_a_manual_page",
    ) {
        return;
    }
    let _ = fixture();
    let cfg=Config::save_changes(serde_json::json!({"music":{"enabled":true},
        "widget_stacks":[{"members":["calendar","weather","music"],"selected":"calendar","position":[0.5,0.4],"size":[350.,300.]}]
    })).unwrap();
    let (mut cards, _) = Cards::init(Core::default(), cfg);
    let _wire = cards.test_output_ready();
    cards.screen_size = [1280., 720.];
    let page = |cards: &Cards| cards.stack_page(Widget::Music);
    cards.stack_music_transition(false, true);
    assert_eq!(page(&cards), Widget::Calendar);
    let _ = cards.update(Message::Arrange);
    let _ = cards.update(Message::LayoutSelect(Widget::Calendar));
    let _ = cards.update(Message::Stack(
        Widget::Calendar,
        StackAction::FollowMusic(true),
    ));
    let mut ui = Native::new(Size::new(1280., 720.));
    ui.capture(cards.layout_view(), &cosmic::Theme::dark(), "music-1280");
    let _ = cards.update(Message::LayoutFinish(true));
    cards.stack_music_transition(false, true);
    assert_eq!(page(&cards), Widget::Music);
    assert_eq!(Config::load().widget_stacks[0].selected, Widget::Calendar);
    let _ = cards.update(Message::Stack(Widget::Music, StackAction::Step(-1)));
    assert_eq!(page(&cards), Widget::Weather);
    cards.stack_music_transition(true, true);
    assert_eq!(page(&cards), Widget::Weather);
    cards.stack_music_transition(true, false);
    cards.stack_music_transition(false, true);
    assert_eq!(page(&cards), Widget::Music);
    cards.stack_music_transition(true, false);
    assert_eq!(page(&cards), Widget::Weather);
    cards.config.enabled_widgets.clear();
    assert!(cards.stack_for(Widget::Music).is_none());
    assert!(!cards.tool_shown(Widget::Music));
}

#[test]
fn widget_stack_touchpad_ignores_momentum_and_tiny_scrolls() {
    let mut movement = StackPlayback::default();
    let now = Instant::now();
    let mut wheel = |time, y| {
        movement.step(
            Widget::Music,
            mouse::ScrollDelta::Pixels { x: 0., y },
            now + Duration::from_millis(time),
        )
    };
    assert_eq!(wheel(0, 8.), 0);
    assert_eq!(wheel(20, 35.), -1);
    assert_eq!(wheel(60, 58.), 0);
    assert_eq!(wheel(160, 32.), 0);
    assert_eq!(wheel(240, 46.), 0);
    assert_eq!(wheel(450, -56.), 1);
    let mut horizontal = |time, x| {
        movement.step(
            Widget::Music,
            mouse::ScrollDelta::Pixels { x, y: 1. },
            now + Duration::from_millis(time),
        )
    };
    assert_eq!(horizontal(700, -25.), 0);
    assert_eq!(horizontal(730, -21.), 1);
    assert_eq!(horizontal(810, -53.), 0);
    assert_eq!(horizontal(1100, 55.), -1);
}

#[test]
fn widget_stack_direct_selection_and_surface_gestures() {
    if isolated("app::layout::stacks::tests::widget_stack_direct_selection_and_surface_gestures") {
        return;
    }
    use cosmic::iced::{Point, touch};
    let _ = fixture();
    let config = Config::save_changes(serde_json::json!({
        "enabled_widgets":["weather","calendar","devbox"],
        "widget_stacks":[{"members":["calendar","weather","devbox"],"selected":"calendar",
            "position":[0.5,0.5],"size":[340.,300.]}]
    }))
    .unwrap();
    let (mut cards, _) = Cards::init(Core::default(), config);
    let _wire = cards.test_output_ready();
    cards.screen_size = [900., 600.];
    let _ = cards.sync_widget_surfaces();
    let owner = Widget::Calendar;
    let size = cards.widget_size(owner);
    let margin = cards.shadow_px().1 as f32;
    let mut ui = Native::new(Size::new(size[0] + margin, size[1] + margin));
    let last = ui
        .bounds(cards.individual_widget(owner), "stack-page-calendar-2")
        .center();
    let mut send = |cards: &mut Cards, event, point| {
        let view = cards.individual_widget(cards.stack_page(owner));
        let (messages, _) = ui.event(view, event, point);
        for msg in messages {
            let _ = cards.update(msg);
        }
    };
    let down = || Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    let up = || Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
    send(&mut cards, down(), last);
    send(&mut cards, up(), last);
    assert_eq!(cards.stack_page(owner), Widget::Devbox);
    let _ = cards.update(Message::Stack(
        Widget::Devbox,
        StackAction::Show(Widget::Clock),
    ));
    assert_eq!(cards.stack_page(owner), Widget::Devbox);
    let _ = cards.update(Message::Stack(Widget::Devbox, StackAction::Show(owner)));
    assert_eq!(cards.stack_page(owner), owner);
    let start = Point::new(180., 216.);
    let end = Point::new(88., 215.);
    send(&mut cards, down(), start);
    send(&mut cards, up(), Point::new(170., 216.));
    assert_eq!(cards.stack_page(owner), owner);
    send(&mut cards, down(), start);
    send(&mut cards, Event::Mouse(mouse::Event::CursorLeft), start);
    send(&mut cards, up(), end);
    assert_eq!(cards.stack_page(owner), owner);
    send(&mut cards, down(), start);
    send(
        &mut cards,
        Event::Mouse(mouse::Event::CursorMoved { position: end }),
        end,
    );
    assert_eq!(cards.stack_page(owner), owner, "wait until release");
    send(&mut cards, up(), end);
    assert_eq!(cards.stack_page(owner), Widget::Weather);
    let id = touch::Finger(1);
    let start = Point::new(60., 60.);
    let end = Point::new(62., 135.);
    send(
        &mut cards,
        Event::Touch(touch::Event::FingerPressed {
            id,
            position: start,
        }),
        start,
    );
    send(
        &mut cards,
        Event::Touch(touch::Event::FingerLifted { id, position: end }),
        end,
    );
    assert_eq!(cards.stack_page(owner), owner);
    assert_eq!(Config::load().widget_stacks[0].selected, owner);
    assert_eq!(cards.widget_size(owner), size);
}

#[test]
fn widget_stack_tool_host_preserves_click_through_and_keyboard_focus() {
    if isolated(
        "app::layout::stacks::tests::widget_stack_tool_host_preserves_click_through_and_keyboard_focus",
    ) {
        return;
    }
    let _ = fixture();
    let cfg = Config::save_changes(serde_json::json!({
        "enabled_widgets":["clock","weather"],
        "focus":{"enabled":true}, "clock":{"click_through":true},
        "widget_stacks":[{"members":["focus","clock","weather"],"selected":"clock","position":[0.5,0.5],"size":[430.,340.]}]
    })).unwrap();
    let (mut cards, _) = Cards::init(Core::default(), cfg);
    let _wire = cards.test_output_ready();
    cards.screen_size = [1280., 720.];
    let _ = cards.sync_widget_surfaces();
    let owner = Widget::Focus;
    assert!(cards.tool_surface_open(owner));
    assert!(!cards.tool_shown(owner));
    assert!(!cards.card_surface_needed(Widget::Clock));
    let strip = cards.card_input_rects(owner);
    assert_eq!(strip.len(), 1, "the clock body must pass clicks through");
    assert_eq!(strip[0][3], 60);
    assert_eq!(strip[0][2], 16);
    assert!(strip[0][0] >= 414);
    let id = cards.widget_id(owner);
    for page in [Widget::Weather, Widget::Focus, Widget::Clock] {
        let _ = cards.update(Message::KeyInput(
            id,
            Key::Named(Named::PageDown),
            keyboard::Modifiers::empty(),
        ));
        assert_eq!(cards.stack_page(owner), page);
        assert_eq!(cards.surface_of(page), id);
        assert!(cards.tool_surface_open(owner));
        assert_eq!(cards.tool_shown(owner), page == Widget::Focus);
        assert!(!cards.card_surface_needed(Widget::Weather));
        let rects = cards.card_input_rects(owner);
        assert_eq!(rects.last(), strip.last());
        assert_eq!(rects.len(), if page == Widget::Clock { 1 } else { 2 });
    }
}

#[test]
fn widget_stack_hide_and_restore_keeps_individual_positions() {
    if isolated(
        "app::layout::stacks::tests::widget_stack_hide_and_restore_keeps_individual_positions",
    ) {
        return;
    }
    let _ = fixture();
    let original = Config::save_changes(serde_json::json!({
        "widget_stacks":[{"members":["calendar","weather"],"selected":"weather","position":[0.5,0.5],"size":[340.,290.]}]
    })).unwrap();
    let (mut cards, _) = Cards::init(Core::default(), original.clone());
    let _wire = cards.test_output_ready();
    cards.screen_size = [1280., 720.];
    let _ = cards.update(Message::Arrange);
    for page in [Widget::Weather, Widget::Calendar] {
        let _ = cards.update(Message::LayoutShow(page, false));
        assert!(cards.stack_for(Widget::Weather).is_none());
        assert_eq!(Config::load().widget_stacks, original.widget_stacks);
        let _ = cards.update(Message::LayoutShow(page, true));
        assert_eq!(cards.layout_editor.selected, Some(Widget::Calendar));
        assert_eq!(cards.stack_page(Widget::Calendar), Widget::Weather);
        assert_eq!(Config::load().widget_positions, original.widget_positions);
    }
    let _ = cards.update(Message::LayoutFinish(true));
    let saved = Config::load();
    assert_eq!(saved.widget_sizes, original.widget_sizes);
    assert_eq!(saved.widget_stacks, original.widget_stacks);
}

#[test]
fn widget_stack_crowded_fit_keeps_page_controls_and_original_saved_dimensions() {
    if isolated(
        "app::layout::stacks::tests::widget_stack_crowded_fit_keeps_page_controls_and_original_saved_dimensions",
    ) {
        return;
    }
    let original = Config::save_changes(serde_json::json!({
        "enabled_widgets":["calendar","weather"],
        "focus":{"enabled":true}, "music":{"enabled":false}, "glance":{"enabled":false},
        "widget_positions":{"weather":[0.02,0.95],"calendar":[0.9,0.1]},
        "widget_sizes":{"weather":[360.,340.],"calendar":[315.,255.]},
        "placement":{"snap":false}, "settings_animations":false,
        "widget_stacks":[{"members":["focus","calendar"],"selected":"focus","position":[0.02,0.05],"size":[360.,380.]}],
        "future_option":{"keep":42}
    })).unwrap();
    let (mut cards, _) = Cards::init(Core::default(), original.clone());
    let _wire = cards.test_output_ready();
    cards.screen_size = [740., 620.];
    let _ = cards.sync_widget_surfaces();
    let owner = Widget::Focus;
    let fit = cards.fitted_cards[&owner];
    assert!(fit.size[1] >= crate::layout::minimum_size(Widget::Calendar)[1]);
    assert!(fit.size[1] < original.widget_stacks[0].size[1]);
    let _ = cards.update(Message::Arrange);
    let _ = cards.sync_widget_surfaces();
    assert_eq!(cards.widget_size(owner), fit.size);
    assert_eq!(
        cards.arrange_box(owner).at.map(f32::round),
        fit.at.map(f32::round)
    );
    let _ = cards.update(Message::LayoutSelect(owner));
    let _ = cards.update(Message::LayoutKey(Key::Named(Named::PageDown), false));
    assert_eq!(cards.stack_page(owner), Widget::Calendar);
    assert_eq!(cards.widget_size(owner), fit.size);
    let _ = cards.update(Message::LayoutFinish(true));
    let saved = Config::load();
    assert_preferences(&saved, &original);
    let mut expected = original.widget_stacks;
    expected[0].selected = Widget::Calendar;
    assert_eq!(saved.widget_stacks, expected);
}
