//! A still frame of the desktop glass shader, under the preview's widget content.
use crate::config::Config;
use crate::desktop::wallpaper::media::Pixels;
use crate::drawer::Widget;
use crate::layout_state::Snapshot;
use crate::rain::{Effect, gpu};
use crate::settings::Message;
use cosmic::Element;
use cosmic::iced::widget::{Shader, lazy};
use cosmic::widget::image::Handle;

pub(in crate::settings::view) fn glass_layer(
    handle: Option<&Handle>,
    config: &Config,
    layout: &Snapshot,
    screen: [f32; 2],
) -> Option<Element<'static, Message>> {
    let prefs = &config.rain;
    let shared = prefs.enabled && prefs.effect == Effect::Lens;
    if !config.widgets_visible || (!shared && prefs.finishes.local.is_empty()) {
        return None;
    }
    let handle = handle?;
    let Handle::Rgba {
        width,
        height,
        pixels,
        ..
    } = handle
    else {
        return None;
    };
    if [*width, *height].contains(&0)
        || screen
            .into_iter()
            .chain(layout.screen)
            .any(|n| !n.is_finite() || n <= 0.)
    {
        return None;
    }
    let scale = screen[1] / layout.screen[1];
    let mut panes = Vec::new();
    for geometry in &layout.widgets {
        let Some(widget) = Widget::parse(&geometry.key) else {
            continue;
        };
        if !config.widget_visible(widget) || (!shared && !prefs.finishes.local.contains_key(&widget))
            || (widget == Widget::Clock && crate::depth::behind_glass(config))
        {
            continue;
        }
        let _card = crate::widget_style::for_card(widget);
        let glass = crate::widget_style::selected_glass(config).map(|mut glass| {
            glass.blur = (f32::from(glass.blur) * scale).round() as u8;
            glass
        });
        let bend = prefs
            .finishes
            .linked(widget)
            .filter(|_| !prefs.finishes.local.contains_key(&widget))
            .map_or(prefs.refraction, |finish| finish.refraction);
        let rect = [
            geometry.position[0] / layout.screen[0],
            geometry.position[1] / layout.screen[1],
            geometry.size[0] / layout.screen[0],
            geometry.size[1] / layout.screen[1],
        ];
        let radius = crate::widget_style::corner_radius(config) / layout.screen[1];
        panes.push((rect.map(f32::to_bits), glass, bend, radius.to_bits()));
    }
    if panes.is_empty() {
        return None;
    }

    // Keep a scene per illustration. Comparing two looks must not replace the
    // other picture's panes. A redraw with unchanged inputs reuses the texture.
    let (width, height, pixels) = (*width, *height, pixels.clone());
    let theme = gpu::Panes::for_theme(config);
    let key = (
        handle.id(),
        screen.map(f32::to_bits),
        theme.theme_accent,
        theme.light_face,
        panes,
    );
    let layer = lazy(key, move |(_, _, accent, light_face, panes)| {
        // Match the centered Cover fit used by both desktop previews.
        let fit = (width as f32 / screen[0]).min(height as f32 / screen[1]);
        let w = (screen[0] * fit).round().clamp(1., width as f32) as u32;
        let h = (screen[1] * fit).round().clamp(1., height as f32) as u32;
        let image =
            image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(width, height, pixels.clone())
                .expect("decoded RGBA wallpaper");
        let crop = image::imageops::crop_imm(&image, (width - w) / 2, (height - h) / 2, w, h);
        let scene = gpu::Scene::new(Pixels {
            width: w,
            height: h,
            rgba: crop.to_image().into_raw(),
        });
        let mut optics = gpu::Panes {
            theme_accent: *accent,
            light_face: *light_face,
            ..Default::default()
        };
        for &(rect, glass, bend, radius) in panes {
            optics.rects.push(rect.map(f32::from_bits));
            optics
                .finishes
                .push(Some((glass, bend, f32::from_bits(radius))));
        }
        scene.set_panes(optics);
        Shader::new(gpu::Program {
            scene,
            preferences: crate::rain::Preferences {
                enabled: true,
                effect: Effect::Lens,
                // The shared optics enable the cached wallpaper mipmaps. Each
                // pane still uses its own resolved finish from the uniform.
                glass: panes.iter().find_map(|(_, glass, _, _)| *glass),
                ..Default::default()
            },
            running: false,
            fixed_time: Some(0.),
            fade: Default::default(),
        })
        .width(screen[0])
        .height(screen[1])
    });
    Some(crate::rain::visibility::visible(
        cosmic::widget::container(layer)
            .width(screen[0])
            .height(screen[1])
            .into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn racing_orange_blurs_detail_inside_the_pane_only() {
        if std::env::var_os("HALCYON_RAIN_GPU_TEST").is_none() {
            return;
        }
        let (w, h) = (240, 144);
        let pixels = image::RgbaImage::from_fn(w, h, |x, _| {
            image::Rgba(if x % 8 < 4 {
                [237, 102, 25, 255]
            } else {
                [46, 39, 34, 255]
            })
        });
        let handle = Handle::from_rgba(w, h, pixels.into_raw());
        let profile = crate::desktop::profiles::preset("racing-orange")
            .unwrap()
            .profile;
        let mut config =
            Config::from_bytes(&serde_json::to_vec(&profile.widget_style.unwrap()).unwrap())
                .unwrap();
        let screen = [w as f32, h as f32];
        let layout: Snapshot = serde_json::from_value(serde_json::json!({
            "screen": screen,
            "widgets": [{"key": "weather", "position": [36, 20], "size": [168, 104]}]
        }))
        .unwrap();
        let view = |cfg: &Config| {
            cosmic::iced::widget::Stack::new()
                .push(
                    cosmic::widget::image(handle.clone())
                        .width(screen[0])
                        .height(screen[1]),
                )
                .push(glass_layer(Some(&handle), cfg, &layout, screen).unwrap())
                .width(screen[0])
                .height(screen[1])
                .into()
        };
        let mut ui = crate::native_test::Native::with_backend(screen.into(), "wgpu");
        let theme = cosmic::Theme::dark();
        let blurred = ui.render(view(&config), &theme);
        config.rain.glass.as_mut().unwrap().blur = 0;
        let sharp = ui.render(view(&config), &theme);
        let pixel = |x, y| (y * w as usize + x) * 4;
        let contrast = |img: &[u8]| img[pixel(105, 70)].abs_diff(img[pixel(109, 70)]);
        assert!(contrast(&sharp) > 80);
        assert!(
            contrast(&blurred) < contrast(&sharp) / 2,
            "{}: blurred {}, sharp {}", ui.renderer_name(), contrast(&blurred), contrast(&sharp)
        );
        for (x, y) in [(0, 0), (35, 70), (36, 20), (205, 70)] {
            let at = pixel(x, y);
            assert_eq!(&blurred[at..at + 4], &sharp[at..at + 4]);
        }
    }
}
