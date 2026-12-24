//! Short-lived, interruptible presentation changes on the desktop.
//! Geometry here belongs to the Arrange overlay only. Neither layer-shell
//! sizes nor the saved placements move through intermediate values.
use super::*;
use crate::widget_style::transition::{self, Look};
use std::cell::Cell;

pub(super) use crate::transition::{BoxOnScreen, Positions};
use crate::transition::{Movement, Transition, easing::Curve};
pub(super) const PEEK: Duration = Duration::from_millis(158);
const MATERIAL: Duration = Duration::from_millis(210);

#[derive(Default)]
pub(super) struct Motion {
    paint: Option<Box<Transition<Look>>>,
    pub(super) placement: Movement,
}

impl Motion {
    pub(super) fn active(&self) -> bool {
        self.paint.is_some() || self.placement.active()
    }

    pub(super) fn look(&self) -> Option<&Look> {
        self.paint.as_ref().map(|t| &t.shown)
    }

    pub(super) fn change_look(&mut self, old: &Config, new: &Config, system: bool, now: Instant) {
        if !system || !new.material_motion || !new.widgets_visible {
            self.paint = None;
            return;
        }
        if old.moment_appearance() == new.moment_appearance()
            && old.theme == new.theme
            && old.desktop_palette == new.desktop_palette
            && old.materials == new.materials
            && old.rain == new.rain
        {
            return;
        }
        self.to_look(Look::read(old), new, now);
    }

    pub(super) fn to_look(&mut self, before: Look, config: &Config, now: Instant) {
        if config.material_motion && config.widgets_visible {
            Transition::retarget(&mut self.paint, before, Look::read(config), now, MATERIAL);
        } else {
            self.paint = None;
        }
    }

    fn advance(&mut self, now: Instant) {
        Transition::advance(&mut self.paint, now, Curve::Fade, Look::between);
        self.placement.advance(now);
    }
}

impl Cards {
    pub(super) fn transition_frame(&mut self, now: Instant) {
        if let Some(p) = &mut self.peek {
            p.entering = self.config.settings_animations
                && now.saturating_duration_since(p.started) < PEEK;
        }
        if let Some(s) = &mut self.look_switcher {
            s.advance(now);
        }
        let glass = self.motion.look().is_some();
        self.motion.advance(now);
        if glass {
            self.refresh_transition_panes();
        }
    }

    pub(super) fn transition_scope(&self) -> Option<transition::Scope> {
        self.motion.look().map(transition::enter)
    }
}

// Reflow the card's own contents at the size that is actually on screen,
// without mutating the pending edit or changing how a drag is computed.
thread_local! {
    static DRAW_SIZE: Cell<Option<(Widget, [f32; 2])>> = const { Cell::new(None) };
}
pub(super) fn size(widget: Widget) -> Option<[f32; 2]> {
    DRAW_SIZE
        .get()
        .filter(|(w, _)| *w == widget)
        .map(|(_, size)| size)
}

pub(super) fn draw_at<T>(widget: Widget, size: Option<[f32; 2]>, draw: impl FnOnce() -> T) -> T {
    struct Restore(Option<(Widget, [f32; 2])>);
    impl Drop for Restore {
        fn drop(&mut self) {
            DRAW_SIZE.set(self.0);
        }
    }
    let _restore = Restore(DRAW_SIZE.replace(size.map(|s| (widget, s))));
    draw()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::displays::test_support::isolated;
    use crate::native_test::Native;
    use crate::rain::{Glass, GlassMode};
    use cosmic::Application;
    use cosmic::iced::{
        Size,
        keyboard::{Key, key::Named},
    };

    #[test]
    fn arrange_keeps_the_live_size_while_discrete_edits_settle() {
        if isolated("app::motion::tests::arrange_keeps_the_live_size_while_discrete_edits_settle") {
            return;
        }
        let cfg = Config::save_changes(serde_json::json!({
            "enabled_widgets":["weather"], "glance":{"enabled":false},
            "placement":{"snap":false},"widget_positions":{"weather":[0.25,0.25]},
            "widget_sizes":{"weather":[340.,220.]}
        }))
        .unwrap();
        let (mut cards, _) = Cards::init(Core::default(), cfg);
        let _wire = cards.test_output_ready();
        cards.screen_size = [1280., 800.];
        let _ = cards.arrange();
        let _ = cards.update(Message::LayoutSelect(Widget::Weather));
        let mut ui = Native::new(Size::new(1280., 800.));
        let bounds =
            |cards: &Cards, ui: &mut Native| ui.bounds(cards.layout_view(), "arrange-card-weather");
        let key = |cards: &mut Cards, named| {
            let _ = cards.update(Message::SurfaceInput(
                cards.ids[5],
                Box::new(Message::LayoutKey(Key::Named(named), true)),
            ));
        };
        let settle =
            |cards: &mut Cards| cards.transition_frame(Instant::now() + Duration::from_secs(1));
        let before = bounds(&cards, &mut ui);
        key(&mut cards, Named::ArrowRight);
        assert_eq!(bounds(&cards, &mut ui), before);
        let partial_time = cards.motion.placement.at_fraction(4);
        let saved = std::fs::read(Config::path().unwrap()).unwrap();
        cards.transition_frame(partial_time);
        let partial = bounds(&cards, &mut ui);
        assert!(partial.x > before.x && partial.x < before.x + 32.);
        assert_eq!(std::fs::read(Config::path().unwrap()).unwrap(), saved);
        key(&mut cards, Named::ArrowDown);
        assert_eq!(bounds(&cards, &mut ui), partial, "retarget without jumping");
        settle(&mut cards);
        let moved = bounds(&cards, &mut ui);
        assert!((moved.x - before.x - 32.).abs() < 1. && (moved.y - before.y - 32.).abs() < 1.);
        assert!(!cards.motion.active());
        let _ = cards.update(Message::LayoutResizeMode);
        key(&mut cards, Named::ArrowRight);
        let partial_time = cards.motion.placement.at_fraction(4);
        let size = cards.widget_size(Widget::Weather);
        assert_eq!(size, Config::load().widget_sizes["weather"]);
        assert_eq!(bounds(&cards, &mut ui), moved);
        cards.transition_frame(partial_time);
        let middle = bounds(&cards, &mut ui);
        assert!(middle.width > moved.width && middle.width < moved.width + 32.);
        assert_eq!(
            cards.widget_size(Widget::Weather),
            size,
            "only reflow the view"
        );
        assert!(ui.scrollables(cards.layout_view()).is_empty());
        let _ = cards.update(Message::LayoutUndo);
        assert_eq!(bounds(&cards, &mut ui), middle);
        settle(&mut cards);
        assert_eq!(bounds(&cards, &mut ui), moved);
        cards.arrange_pick = Some((Widget::Weather, finish_menu::Size::Large));
        cards.apply_arrange_pick();
        assert!(cards.motion.active());
        let _ = cards.update(Message::LayoutPress(Widget::Weather));
        assert!(!cards.motion.active(), "a drag takes over immediately");
        let _ = cards.update(Message::LayoutCancelDrag);
        key(&mut cards, Named::ArrowDown);
        let _ = cards.update(Message::SystemMotion(false));
        assert!(!cards.motion.active());
        key(&mut cards, Named::ArrowLeft);
        assert!(!cards.motion.active());
        let _ = cards.finish_arrange(false);
    }

    #[test]
    fn synced_paint_survives_rapid_edits_and_releases_the_frame_clock() {
        if isolated(
            "app::motion::tests::synced_paint_survives_rapid_edits_and_releases_the_frame_clock",
        ) {
            return;
        }
        let mut cfg = Config::default();
        cfg.glance.enabled = false;
        cfg.enabled_widgets = vec!["weather".to_string(), "projects".to_string()]
            .into_iter()
            .collect();
        cfg.rain.finishes.set_individual(
            Widget::Weather,
            Some(Glass::default().preset(GlassMode::Crystal)),
        );
        let (mut cards, _) = Cards::init(Core::default(), cfg);
        let _wire = cards.test_output_ready();
        let mut native = Native::new(Size::new(440., 780.));
        let theme = cosmic::Theme::dark();
        let draw = |cards: &Cards, native: &mut Native, name: &str| {
            let _scope = cards.transition_scope();
            native.capture(cards.desktop_widgets(), &theme, name);
            native.render(cards.desktop_widgets(), &theme)
        };
        let before = draw(&cards, &mut native, "material-frame-before");
        let mut next = cards.config.clone();
        next.appearance.color_source = crate::config::ColorSource::Custom;
        next.appearance.family = None;
        next.appearance.accent = Some([250, 92, 9]);
        next.rain.finishes.set_individual(
            Widget::Weather,
            Some(Glass {
                opacity: 87,
                radius: Some(8),
                ..Glass::default().preset(GlassMode::Frosted)
            }),
        );
        let target = Look::read(&next);
        let _ = cards.apply_config(next.clone());
        let start = cards.motion.paint.as_ref().unwrap().start;
        let expected = cards.config.palette();
        let ids = cards.ids;
        assert!(before == draw(&cards, &mut native, "material-frame-start"));
        cards.transition_frame(start + MATERIAL / 4);
        let frame = *cards.motion.look().unwrap();
        let mid = draw(&cards, &mut native, "material-frame-half");
        assert!(before != mid);
        assert_eq!(expected, cards.config.palette());
        assert_eq!(cards.ids, ids);
        assert_ne!(target.card, frame.card);
        let optics = frame.for_widget(Widget::Weather);
        let glass = optics.glass.unwrap();
        assert!((31..87).contains(&glass.opacity));
        assert!((1..12).contains(&glass.blur));
        assert!(optics.weights[2] > 0. && optics.weights[2] < 1.);
        assert!(frame.for_widget(Widget::Projects).glass.is_none());
        // An unrelated settings receipt must not start over.
        next.project_resume_enabled = !next.project_resume_enabled;
        let _ = cards.apply_config(next.clone());
        assert_eq!(cards.motion.paint.as_ref().unwrap().start, start);
        next.appearance.accent = Some([187, 38, 147]);
        let _ = cards.apply_config(next.clone());
        assert!(mid == draw(&cards, &mut native, "material-frame-retarget"));
        let start = cards.motion.paint.as_ref().unwrap().start;
        cards.transition_frame(start + MATERIAL);
        let after = draw(&cards, &mut native, "material-frame-after");
        assert!(mid != after);
        assert!(!cards.motion.active());
        assert!(transition::current(|_| ()).is_none());
        next.appearance.accent = Some([100, 178, 193]);
        let _ = cards.apply_config(next.clone());
        assert!(cards.motion.active());
        next.material_motion = false;
        let _ = cards.apply_config(next);
        assert!(!cards.motion.active());
        let _ = cards.update(Message::TransitionFrame);
        assert!(!cards.motion.active());
    }
}
