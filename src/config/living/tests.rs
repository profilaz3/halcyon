use super::*;
use crate::{
    config::{check_config_value, workspaces},
    desktop::store::widget::{self, WidgetGroup},
    desktop_theme::Family,
    displays::test_support::isolated,
    native_test::Native,
};
use cosmic::iced::{Event, Length, Point, Size, mouse};
use serde_json::json;
use std::time::Duration;

#[test]
fn switches_are_independent_local_and_repairable() {
    let defaults = Config::from_bytes(b"{}").unwrap();
    let saved = json!(defaults);
    for effect in [Effect::Warmth, Effect::Pointer] {
        assert!(!effect.enabled(&defaults));
        let pointer = format!("/appearance/{}", effect.key());
        assert!(saved.pointer(&pointer).is_none());
        assert!(widget::field(&pointer).unwrap().accepts(&json!(true)));
        assert!(!widget::fields(WidgetGroup::Style).any(|field| field.pointer == pointer));
        let other = if effect == Effect::Pointer {
            Effect::Warmth
        } else {
            Effect::Pointer
        };
        let damaged = json!({"appearance":{(effect.key()):"yes",(other.key()):true}});
        assert!(check_config_value(&damaged).is_err());
        let repaired = Config::from_bytes(damaged.to_string().as_bytes()).unwrap();
        assert!(!effect.enabled(&repaired));
        assert!(other.enabled(&repaired));
        assert!(json!(repaired).get("local_evening").is_none());
    }
}

#[test]
fn evening_uses_local_time_including_clock_changes() {
    for (hour, is_evening) in [
        (0, true),
        (6, true),
        (7, false),
        (18, false),
        (19, true),
        (23, true),
    ] {
        assert_eq!(evening(hour), is_evening);
    }
    let zone = chrono_tz::Europe::Zagreb;
    for (month, day, hours) in [(3, 28, 11), (10, 24, 13), (6, 17, 12)] {
        let at = zone.with_ymd_and_hms(2026, month, day, 19, 0, 0).unwrap();
        assert_eq!(boundary(at), Some(Duration::from_secs(hours * 3600)));
    }
    let at = zone.with_ymd_and_hms(2026, 6, 17, 6, 59, 59).unwrap();
    assert_eq!(boundary(at), Some(Duration::from_secs(1)));
}

#[test]
fn manual_phase_workspace_and_accessibility_take_priority() {
    let mut cfg = Config::default();
    cfg.appearance.family = Some(Family::Midnight);
    cfg.moments.day.family = None;
    cfg.moments.night.family = None;
    let normal = cfg.palette();
    let at = (Instant::now(), SystemTime::now());
    assert_eq!(cfg.evening_deadline(at), None);
    cfg.appearance.evening_warmth = true;
    cfg.appearance.pointer_highlight = true;
    let until = cfg.evening_deadline(at).unwrap();
    assert_eq!(cfg.evening_deadline(at), Some(until));
    assert!(until > at.0);
    cfg.widgets_visible = false;
    assert_eq!(cfg.evening_deadline(at), None);
    cfg.widgets_visible = true;
    cfg.local_evening = true;
    let warmer = cfg.palette();
    assert_ne!(normal.background, warmer.background);
    cfg.moments.active = Some(Phase::Day);
    assert_eq!(cfg.palette(), normal);
    assert_eq!(cfg.evening_deadline(at), None);
    cfg.local_evening = false;
    cfg.moments.active = Some(Phase::Night);
    assert_eq!(cfg.palette(), warmer);
    assert_eq!(cfg.evening_deadline(at), None);
    cfg.moments.active = None;
    cfg.local_evening = true;
    cfg.appearance.contrast_assist = true;
    assert!(!cfg.pointer_highlight());
    assert_eq!(cfg.living_palette(normal), normal);
    assert_eq!(cfg.evening_deadline(at), None);
    cfg.appearance.contrast_assist = false;
    cfg.material_motion = false;
    assert!(!cfg.pointer_highlight());
    assert_eq!(cfg.palette(), warmer);
    cfg.material_motion = true;
    assert!(cfg.pointer_highlight());

    cfg.workspace_identities.enabled = true;
    for (number, role) in (1..).zip(workspaces::Role::ALL) {
        cfg.workspace_identities.entries.insert(
            role,
            workspaces::Identity {
                number,
                family: (number == 1).then_some(Family::Paper),
                show_widgets: true,
                layout: serde_json::from_value(json!({"visible":["weather"]})).unwrap(),
            },
        );
    }
    cfg.workspace_identities.validate().unwrap();
    let fixed = cfg.clone().for_workspace(cfg.workspace_identities.scope(1));
    assert!(!fixed.pointer_highlight());
    assert_eq!(fixed.living_palette(normal), normal);
    assert_eq!(fixed.evening_deadline(at), None);
    let follows = cfg.clone().for_workspace(cfg.workspace_identities.scope(2));
    assert!(follows.pointer_highlight());
    assert_eq!(follows.palette(), warmer);
    assert_eq!(follows.evening_deadline(at), Some(until));
}

#[test]
fn legacy_popups_and_custom_glass_retain_their_own_colors_and_opacity() {
    let mut cfg = Config::default();
    cfg.appearance.family = None;
    cfg.appearance.evening_warmth = true;
    cfg.appearance.accent = Some([31, 162, 234]);
    cfg.appearance.opacity = 100;
    let card = cfg.palette();
    let surface = cfg.surface_palette();
    let wallpaper = cfg.wallpaper_palette();
    cfg.local_evening = true;
    assert_ne!(cfg.palette().background, card.background);
    assert_eq!(cfg.surface_palette(), surface);
    assert_eq!(cfg.wallpaper_palette(), wallpaper);
    for family in [None, Some(Family::Soft), Some(Family::Paper)] {
        cfg.appearance.family = family;
        for opacity in [20, 55, 83, 100] {
            let _glass = widget_style::for_glass_preview(Some(crate::rain::Glass {
                opacity,
                ..Default::default()
            }));
            cfg.local_evening = false;
            let before = cfg.palette();
            cfg.local_evening = true;
            let after = cfg.palette();
            assert_eq!(after.background.a, f32::from(opacity) / 100.);
            for ink in [before.foreground, before.accent, before.muted] {
                let worst = |bg: Color| widget_style::worst_ratio(ink, bg, bg.a);
                assert!(worst(after.background) + 0.00001 >= worst(before.background).min(4.5));
            }
        }
    }
}

#[test]
fn warmth_preserves_ink_accents_alpha_and_contrast_across_wallpapers() {
    let mut cfg = Config::default();
    cfg.appearance.evening_warmth = true;
    for family in Family::ALL {
        cfg.appearance.family = Some(family);
        for (light, accent) in [
            (false, [21, 70, 103]),
            (true, [249, 171, 85]),
            (false, [170, 52, 121]),
            (true, [85, 188, 152]),
        ] {
            cfg.appearance.wallpaper_light = light;
            cfg.appearance.accent = Some(accent);
            for opacity in [25, 70, 100] {
                cfg.appearance.opacity = opacity;
                cfg.local_evening = false;
                let old = cfg.palette();
                let wallpaper = cfg.wallpaper_palette();
                cfg.local_evening = true;
                let new = cfg.palette();
                assert_eq!(cfg.wallpaper_palette(), wallpaper);
                assert_eq!(
                    Palette {
                        background: old.background,
                        ..new
                    },
                    old
                );
                assert_eq!(old.background.a, new.background.a);
                if old.background.a == 0. {
                    assert_eq!(old, new);
                }
                for ink in [old.foreground, old.accent, old.muted] {
                    let worst = |bg: Color| widget_style::worst_ratio(ink, bg, bg.a);
                    assert!(
                        worst(new.background) + 0.00001 >= worst(old.background).min(4.5),
                        "{family:?}, {light}, {opacity}"
                    );
                }
                if new.background != old.background {
                    assert!(
                        new.background.r - new.background.b > old.background.r - old.background.b,
                        "{family:?}: {old:?} to {new:?}"
                    );
                }
            }
        }
    }
}

fn sample(cfg: &Config) -> cosmic::Element<'static, ()> {
    use cosmic::widget::{container, text};
    let _scope = widget_style::scope(cfg);
    let p = cfg.palette();
    let radius = widget_style::corner_radius(cfg);
    let content =
        container(text::title4("Evening notes").class(cosmic::theme::Text::Color(p.foreground)))
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .class(cosmic::theme::Container::custom(move |_| {
                cosmic::iced::widget::container::Style {
                    background: Some(p.background.into()),
                    border: cosmic::iced::Border {
                        radius: radius.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            }));
    widget_style::surface(content.into(), p)
}

#[test]
fn pointer_only_changes_the_edge_and_stops_after_exit() {
    if isolated("config::living::tests::pointer_only_changes_the_edge_and_stops_after_exit") {
        return;
    }
    let mut cfg = Config::default();
    cfg.appearance.evening_warmth = true;
    cfg.appearance.opacity = 100;
    let mut ui = Native::new(Size::new(240., 118.));
    let point = Point::new(64., 9.);
    for (family, theme, label) in [
        (Family::Paper, cosmic::Theme::light(), "paper"),
        (Family::Midnight, cosmic::Theme::dark(), "midnight"),
    ] {
        cfg.appearance.family = Some(family);
        cfg.local_evening = false;
        cfg.appearance.pointer_highlight = false;
        let day = ui.render(sample(&cfg), &theme);
        assert!(day == ui.render_hover(sample(&cfg), &theme, point));
        ui.capture(sample(&cfg), &theme, &format!("living-{label}-day"));
        cfg.local_evening = true;
        cfg.appearance.pointer_highlight = true;
        let plain = ui.render(sample(&cfg), &theme);
        assert!(day != plain);
        ui.capture(sample(&cfg), &theme, &format!("living-{label}-evening"));
        let hover = ui.render_hover(sample(&cfg), &theme, point);
        let moved = ui.render_hover(sample(&cfg), &theme, Point::new(232., 59.));
        assert!(plain != hover && moved != hover && moved != plain);
        for (i, ((a, b), c)) in plain
            .chunks_exact(4)
            .zip(hover.chunks_exact(4))
            .zip(moved.chunks_exact(4))
            .enumerate()
        {
            let (x, y) = (i % 240, i / 240);
            if (4..236).contains(&x) && (4..114).contains(&y) {
                assert!(a == b && b == c, "unexpected change at {x}, {y}");
            }
        }
        assert!(hover == ui.render_hover(sample(&cfg), &theme, point));
        ui.capture_hover(
            sample(&cfg),
            &theme,
            point,
            &format!("living-{label}-hover"),
        );
        let _ = ui.event(sample(&cfg), Event::Mouse(mouse::Event::CursorLeft), point);
        assert!(plain == ui.render(sample(&cfg), &theme));
        for high_contrast in [cosmic::Theme::dark_hc(), cosmic::Theme::light_hc()] {
            assert!(
                ui.render(sample(&cfg), &high_contrast)
                    == ui.render_hover(sample(&cfg), &high_contrast, point)
            );
        }
        cfg.material_motion = false;
        assert!(ui.render(sample(&cfg), &theme) == ui.render_hover(sample(&cfg), &theme, point));
        cfg.material_motion = true;
        cfg.appearance.contrast_assist = true;
        assert!(ui.render(sample(&cfg), &theme) == ui.render_hover(sample(&cfg), &theme, point));
        cfg.appearance.contrast_assist = false;
    }
}
