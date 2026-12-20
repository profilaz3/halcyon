//! Native gallery checks use the same private sample providers as Settings.
use super::*;
use crate::desktop_theme::{Family, Surface};
use crate::drawer::Widget;
use crate::native_test::Native;
use cosmic::iced::Size;

fn natural(widget: Widget, config: &Config) -> [f32; 2] {
    match widget {
        Widget::Clock | Widget::Weather => crate::widget_presentation::metrics(widget).natural,
        Widget::Glance => [360., 232.],
        Widget::Calendar => [360., 320.],
        Widget::Projects => [360., 272.],
        Widget::Devbox => [360., 308.],
        Widget::Markets => [360., config.markets.quote_height()],
        Widget::Tiles => [340., 204.],
        _ => crate::tools::cards::size(widget, config),
    }
}

#[test]
fn widget_gallery_keeps_each_card_visible_at_its_minimum_and_natural_size() {
    use chrono::TimeZone;
    let now = chrono::Local
        .with_ymd_and_hms(2026, 6, 9, 10, 24, 0)
        .unwrap();
    let config = Config::default();
    let mut native = Native::new(Size::new(360., 200.));
    let evidence = std::env::var_os("DESKTOP_CARDS_LAYOUT_EVIDENCE").map(std::path::PathBuf::from);
    if let Some(dir) = &evidence {
        std::fs::create_dir_all(dir).unwrap();
    }
    for widget in Widget::ALL {
        let normal = natural(widget, &config);
        let small = crate::layout::minimum_size(widget);
        for (variant, size, family, surface) in [
            ("normal", normal, Family::DarkGlass, Surface::Panel),
            ("small", small, Family::DarkGlass, Surface::Panel),
            ("light", normal, Family::Paper, Surface::Panel),
            ("bare", normal, Family::Bare, Surface::Transparent),
            (
                "borderless",
                normal,
                Family::DarkGlass,
                Surface::Transparent,
            ),
            (
                "roomy",
                [normal[0] * 1.12, (normal[1] * 1.45).max(294.)],
                Family::DarkGlass,
                Surface::Panel,
            ),
            (
                "wide",
                [normal[0] * 1.5, normal[1] * 1.25],
                Family::DarkGlass,
                Surface::Panel,
            ),
        ] {
            let size = size.map(f32::round);
            let mut cfg = config.clone();
            cfg.appearance.family = Some(family);
            cfg.appearance.surface = Some(surface);
            cfg.appearance.wallpaper_light = variant == "light";
            let theme = if variant == "light" {
                cosmic::Theme::light()
            } else {
                cosmic::Theme::dark()
            };
            let _style = crate::widget_style::scope(&cfg);
            native.size = Size::new(size[0], size[1]);
            let card = profiles::card_at(widget, size, &cfg, 1., Some(now));
            let pixels = native.render(card, &theme);
            // A filled card with nothing in it must also fail. Check for ink
            // on the opposite side of the brightness range from the panel.
            let visible = pixels
                .chunks_exact(4)
                .filter(|p| {
                    let lightness = (u16::from(p[0]) + u16::from(p[1]) + u16::from(p[2])) / 3;
                    p[3] > 80
                        && if variant == "light" {
                            lightness < 128
                        } else {
                            lightness > 128
                        }
                })
                .count();
            assert!(
                visible > 40,
                "{widget:?} {variant} produced an empty preview ({visible} ink pixels)"
            );
            if let Some(dir) = &evidence {
                ::image::save_buffer(
                    dir.join(format!("{variant}-{}.png", widget.key())),
                    &pixels,
                    size[0] as u32,
                    size[1] as u32,
                    ::image::ColorType::Rgba8,
                )
                .unwrap();
            }
        }
    }
}
