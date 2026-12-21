//! A still frame of the desktop glass shader, under the preview's widget content.
use crate::config::Config;
use crate::desktop::wallpaper::media::Pixels;
use crate::drawer::Widget;
use crate::layout_state::Snapshot;
use crate::rain::{Effect, Glass, gpu};
use crate::settings::Message;
use cosmic::Element;
use cosmic::iced::widget::{Shader, shader};
use cosmic::iced::{Rectangle, mouse};
use cosmic::widget::image::Handle;
use std::cell::RefCell;
use std::sync::Arc;

/// The card's own choice wins. A linked finish inherits its saved bend
/// as well as its shade. A bare clock can sit behind the entire desktop.
#[derive(Clone, Copy)]
struct Lens {
    glass: Option<Glass>,
    bend: u8,
    radius: f32,
}

impl Lens {
    fn resolve(config: &Config, widget: Widget) -> Option<Self> {
        let prefs = &config.rain;
        let local = prefs.finishes.individual(widget).is_some();
        if config.borderless_widgets()
            || (!local && !(prefs.enabled && prefs.effect == Effect::Lens))
            || (widget == Widget::Clock && crate::depth::behind_glass(config))
        {
            return None;
        }
        let _card = crate::widget_style::for_card(widget);
        Some(Self {
            glass: crate::widget_style::selected_glass(config),
            bend: prefs
                .finishes
                .linked(widget)
                .filter(|_| !local)
                .map_or(prefs.refraction, |finish| finish.refraction),
            radius: crate::widget_style::corner_radius(config),
        })
    }
    fn push(self, panes: &mut gpu::Panes, rect: [f32; 4], scale: f32, height: f32) {
        let glass = self.glass.map(|mut glass| {
            glass.blur = (f32::from(glass.blur) * scale).round() as u8;
            glass
        });
        panes.rects.push(rect);
        panes.finishes.push(Some((
            glass,
            self.bend,
            self.radius * scale / height.max(1.),
        )));
    }
}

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
    if layout.screen.into_iter().any(|n| !n.is_finite() || n <= 0.) {
        return None;
    }
    let scale = screen[1] / layout.screen[1];
    let mut panes = gpu::Panes::for_theme(config);
    for geometry in &layout.widgets {
        let Some(widget) = Widget::parse(&geometry.key) else {
            continue;
        };
        if config.widget_visible(widget)
            && let Some(lens) = Lens::resolve(config, widget)
        {
            let rect = [
                geometry.position[0] / layout.screen[0],
                geometry.position[1] / layout.screen[1],
                geometry.size[0] / layout.screen[0],
                geometry.size[1] / layout.screen[1],
            ];
            lens.push(&mut panes, rect, scale, screen[1]);
        }
    }
    pane_layer(handle, screen, screen, panes)
}

/// Clock placement uses full output coordinates, including reserved bar space.
pub(in crate::settings::view) fn clock_layer(
    handle: Option<&Handle>,
    config: &Config,
    size: [f32; 2],
    scale: f32,
    at: [f32; 2],
    shown: [f32; 2],
) -> Option<Element<'static, Message>> {
    let handle = handle?;
    let lens = Lens::resolve(config, config.widget_host(Widget::Clock))?;
    let mut panes = gpu::Panes::for_theme(config);
    let [w, h] = size;
    lens.push(
        &mut panes,
        [at[0] / w, at[1] / h, shown[0] / w, shown[1] / h],
        scale,
        h,
    );
    pane_layer(handle, size, size, panes)
}

#[derive(Clone, Copy)]
pub(in crate::settings::view) enum Strip {
    Page { width: f32 },
    Column { card_limit: f32 },
}

/// A widget editor shows one centered card. Use the actual card bounds,
/// including a scaled sample, and crop the same central part of the photo
/// as the wider wallpaper strip. No extra shader when glass is disabled.
pub(in crate::settings::view) fn card_layer<'a>(
    handle: &'a Handle,
    config: &'a Config,
    widget: Widget,
    strip: Strip,
    padding: f32,
) -> Option<Element<'a, Message>> {
    let lens = Lens::resolve(config, widget)?;
    Some(
        cosmic::widget::container(cosmic::widget::responsive(move |bounds| {
            let (width, strip_width) = match strip {
                Strip::Page { width } => (bounds.width, width),
                Strip::Column { card_limit } => {
                    (bounds.width.min(card_limit), bounds.width + 2. * padding)
                }
            };
            let size = [width, bounds.height];
            let strip = [strip_width, bounds.height + 2. * padding];
            let mut panes = gpu::Panes::for_theme(config);
            lens.push(&mut panes, [0., 0., 1., 1.], 1., size[1]);
            let layer = pane_layer(handle, size, strip, panes)
                .unwrap_or_else(|| cosmic::widget::space().into());
            cosmic::widget::container(layer)
                .center_x(bounds.width)
                .into()
        }))
        .id("widget-finish-preview")
        .width(cosmic::iced::Length::Fill)
        .height(cosmic::iced::Length::Fill)
        .into(),
    )
}

fn pane_layer(
    handle: &Handle,
    screen: [f32; 2],
    cover: [f32; 2],
    panes: gpu::Panes,
) -> Option<Element<'static, Message>> {
    let Handle::Rgba { width, height, .. } = handle else {
        return None;
    };
    if panes.rects.is_empty()
        || [*width, *height].contains(&0)
        || screen
            .into_iter()
            .chain(cover)
            .any(|n| !n.is_finite() || n <= 0.)
    {
        return None;
    }
    // Match the centered Cover fit used by desktop and widget previews.
    let fit = (*width as f32 / cover[0]).min(*height as f32 / cover[1]);
    let crop = [
        (screen[0] * fit).round().clamp(1., *width as f32) as u32,
        (screen[1] * fit).round().clamp(1., *height as f32) as u32,
    ];
    Some(
        Shader::new(Still {
            handle: handle.clone(),
            crop,
            panes,
        })
        .width(screen[0])
        .height(screen[1])
        .into(),
    )
}

/// Each illustration owns its texture. Moving or tinting panes updates
/// uniforms only. A different wallpaper or crop replaces that one texture.
/// A still frame never subscribes to redraw events or advances weather.
struct Still {
    handle: Handle,
    crop: [u32; 2],
    panes: gpu::Panes,
}
struct Picture {
    id: cosmic::iced::advanced::image::Id,
    scene: Arc<gpu::Scene>,
}
impl Still {
    fn picture(&self) -> Picture {
        let Handle::Rgba {
            width,
            height,
            pixels,
            ..
        } = &self.handle
        else {
            unreachable!("pane_layer only accepts decoded wallpaper");
        };
        let image =
            image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(*width, *height, pixels.clone())
                .expect("decoded RGBA wallpaper");
        let [w, h] = self.crop;
        let crop = image::imageops::crop_imm(&image, (*width - w) / 2, (*height - h) / 2, w, h);
        Picture {
            id: self.handle.id(),
            scene: gpu::Scene::new(Pixels {
                width: w,
                height: h,
                rgba: crop.to_image().into_raw(),
            }),
        }
    }
}
impl shader::Program<Message> for Still {
    type State = RefCell<Option<Picture>>;
    type Primitive = gpu::Primitive;

    fn draw(&self, state: &Self::State, _: mouse::Cursor, _: Rectangle) -> gpu::Primitive {
        let mut cached = state.borrow_mut();
        if cached.as_ref().is_some_and(|picture| {
            let pixels = &picture.scene.pixels;
            picture.id != self.handle.id() || [pixels.width, pixels.height] != self.crop
        }) {
            *cached = None;
        }
        let scene = &cached.get_or_insert_with(|| self.picture()).scene;
        scene.set_panes(self.panes.clone());
        gpu::Primitive {
            scene: scene.clone(),
            preferences: crate::rain::Preferences {
                enabled: true,
                effect: Effect::Lens,
                // Enables mipmaps if any pane uses an adjustable finish.
                glass: self
                    .panes
                    .finishes
                    .iter()
                    .flatten()
                    .find_map(|(glass, _, _)| *glass),
                ..Default::default()
            },
            time: 0.,
            drops: Vec::new(),
            fade: 1.,
            warmup: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_or_retinting_a_pane_reuses_only_its_own_wallpaper() {
        use cosmic::iced::widget::shader::Program as _;
        let mut view = Still {
            handle: Handle::from_rgba(8, 8, (0_u8..=255).collect::<Vec<_>>()),
            crop: [6, 4],
            panes: gpu::Panes::default(),
        };
        let lens = Lens {
            glass: Some(Glass::default()),
            bend: 18,
            radius: 4.,
        };
        lens.push(&mut view.panes, [0., 0., 0.5, 0.5], 1., 8.);
        let state = RefCell::default();
        let draw =
            |still: &Still| still.draw(&state, mouse::Cursor::Unavailable, Rectangle::default());
        let a = draw(&view);
        assert_eq!(&a.scene.pixels.rgba[..4], &[68, 69, 70, 71]);
        view.panes.rects[0][0] = 0.45;
        view.panes.theme_accent = [19, 55, 200];
        let b = draw(&view);
        assert!(Arc::ptr_eq(&a.scene, &b.scene));
        assert!(b.scene.has_panes());
        // The same illustration in a second spot has independent pane state.
        let other = view.draw(
            &RefCell::default(),
            mouse::Cursor::Unavailable,
            Rectangle::default(),
        );
        assert!(!Arc::ptr_eq(&a.scene, &other.scene));
        view.crop = [4, 4];
        let c = draw(&view);
        assert!(!Arc::ptr_eq(&b.scene, &c.scene));
        assert_eq!(&c.scene.pixels.rgba[..4], &[72, 73, 74, 75]);
        view.handle = Handle::from_rgba(8, 8, vec![43_u8; 256]);
        let d = draw(&view);
        assert!(!Arc::ptr_eq(&c.scene, &d.scene));
        assert_eq!(&d.scene.pixels.rgba[..4], &[43; 4]);
    }

    #[test]
    fn clock_glass_tracks_its_position_and_respects_transparent_clocks() {
        let (w, h) = (320, 180);
        let handle = Handle::from_rgba(w, h, vec![144u8; (w * h * 4) as usize]);
        let mut cfg = Config::default();
        cfg.rain.enabled = false;
        let screen = [w as f32, h as f32];
        let view =
            |cfg: &Config, x| clock_layer(Some(&handle), cfg, screen, 0.5, [x, 40.], [112., 80.]);
        assert!(view(&cfg, 20.).is_none());
        cfg.rain.finishes.set_individual(
            Widget::Clock,
            Some(Glass::default().preset(crate::rain::GlassMode::Prism)),
        );
        assert!(view(&cfg, 20.).is_some());
        let mut daily = cfg.clone();
        daily.glance.enabled = true;
        assert!(
            view(&daily, 20.).is_none(),
            "the standalone lens is dormant"
        );
        daily.rain.finishes.set_individual(
            Widget::Glance,
            Some(Glass::default().preset(crate::rain::GlassMode::Frosted)),
        );
        assert!(view(&daily, 20.).is_some());
        if std::env::var_os("HALCYON_RAIN_GPU_TEST").is_none() {
            return;
        }
        let mut ui = crate::native_test::Native::with_backend(screen.into(), "wgpu");
        let theme = cosmic::Theme::dark();
        let left = ui.render(view(&cfg, 20.).unwrap(), &theme);
        let right = ui.render(view(&cfg, 188.).unwrap(), &theme);
        let at = |x: usize, y: usize| (y * w as usize + x) * 4;
        for (x, y, changed) in [
            (60, 76, true),
            (240, 76, true),
            (162, 76, false),
            (28, 12, false),
        ] {
            let i = at(x, y);
            assert_eq!(left[i..i + 4] != right[i..i + 4], changed, "{x},{y}");
        }
    }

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
            "{}: blurred {}, sharp {}",
            ui.renderer_name(),
            contrast(&blurred),
            contrast(&sharp)
        );
        for (x, y) in [(0, 0), (35, 70), (36, 20), (205, 70)] {
            let at = pixel(x, y);
            assert_eq!(&blurred[at..at + 4], &sharp[at..at + 4]);
        }
    }
}
