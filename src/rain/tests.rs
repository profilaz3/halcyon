use super::*;
use cosmic::iced::{Event, Length, Rectangle, Size, mouse, window};
#[test]
fn glass_history_distinguishes_finishes_from_weather_effects() {
    let original = Preferences::default();
    let lens = Preferences {
        enabled: true,
        effect: Effect::Lens,
        ..original.clone()
    };
    assert!(original.glass_edit_to(&lens));
    assert!(lens.glass_edit_to(&Preferences { enabled: false, ..lens.clone() }));
    assert!(!lens.glass_edit_to(&Preferences { effect: Effect::Rain, ..lens.clone() }));
    assert!(!lens.glass_edit_to(&lens));
    assert_eq!(original.edit_label(&lens), Some(GLASS_LABEL));
    for effect in [original, lens] {
        let mut battery = effect.clone();
        battery.pause_on_battery = !effect.pause_on_battery;
        assert_eq!(effect.edit_label(&battery), Some(BATTERY_LABEL));
        assert_eq!(battery.edit_label(&effect), Some(BATTERY_LABEL));
        battery.refraction = 12;
        assert_eq!(effect.edit_label(&battery), None);
    }
}

#[test]
fn glass_scene_recreates_textures_when_the_renderer_changes() {
    if std::env::var_os("HALCYON_RAIN_GPU_TEST").is_none() {
        return;
    }
    let scene = gpu::Scene::new(crate::desktop::wallpaper::media::Pixels {
        width: 64,
        height: 32,
        rgba: [52, 111, 183, 255].repeat(64 * 32),
    });
    scene.set_panes(gpu::Panes {
        rects: vec![[0.1, 0.1, 0.8, 0.8]],
        radius: 0.05,
        ..Default::default()
    });
    let view = || -> cosmic::Element<'static, ()> {
        cosmic::iced::widget::Shader::new(gpu::Program {
            scene: scene.clone(),
            preferences: Preferences {
                enabled: true,
                effect: Effect::Lens,
                glass: Some(Glass::default().preset(GlassMode::Prism)),
                ..Default::default()
            },
            fixed_time: Some(0.),
            running: false,
            fade: Default::default(),
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    };
    // Keep the scene alive across both a new renderer at the same size
    // and a new renderer with different field dimensions.
    let mut reference = None;
    for width in [128., 128., 160.] {
        let mut ui = crate::native_test::Native::with_backend(Size::new(width, 76.), "wgpu");
        let frame = ui.render(view(), &cosmic::Theme::dark());
        assert!(frame.chunks_exact(4).any(|p| p[3] > 0));
        assert_eq!(frame, ui.render(view(), &cosmic::Theme::dark()));
        if width == 128. {
            assert_eq!(reference.get_or_insert_with(|| frame.clone()), &frame);
        }
    }
}

#[test]
fn rain_gpu_modes_render_distinct_native_pixels() {
    if std::env::var_os("HALCYON_RAIN_GPU_TEST").is_none() {
        return;
    }
    let pixels = image::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/looks/evening-wallpaper.jpg"
    ))
    .unwrap()
    .resize_exact(1280, 720, image::imageops::FilterType::Triangle)
    .to_rgba8();
    let scene = gpu::Scene::new(crate::desktop::wallpaper::media::Pixels {
        width: 1280,
        height: 720,
        rgba: pixels.into_raw(),
    });
    let mut native = crate::native_test::Native::with_backend(Size::new(1280., 720.), "wgpu");
    println!("Rain renderer: {}", native.renderer_name());
    let theme = cosmic::Theme::dark();
    let mut images = Vec::new();
    let dry = || -> cosmic::Element<'_, ()> {
        cosmic::iced::widget::Shader::new(gpu::Program {
            scene: scene.clone(),
            preferences: Preferences {
                enabled: true,
                intensity: 0,
                mist: 0,
                ..Default::default()
            },
            running: false,
            fixed_time: Some(0.),
            fade: Default::default(),
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    };
    let expected = &scene.pixels.rgba;
    let actual = native.render(dry(), &theme);
    let mean = expected
        .iter()
        .zip(&actual)
        .map(|(a, b)| f64::from(a.abs_diff(*b)))
        .sum::<f64>()
        / actual.len() as f64;
    assert!(
        mean < 0.6,
        "dry rain must preserve native wallpaper brightness: mean channel error {mean}"
    );
    for mode in [Mode::Procedural, Mode::Hybrid] {
        for time in [0., 6.] {
            let p = Preferences {
                enabled: true,
                mode,
                intensity: 70,
                ..Default::default()
            };
            let view = || -> cosmic::Element<'_, ()> {
                cosmic::iced::widget::Shader::new(gpu::Program {
                    scene: scene.clone(),
                    preferences: p.clone(),
                    running: false,
                    fixed_time: Some(time),
                    fade: Default::default(),
                })
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
            };
            let bytes = native.render(view(), &theme);
            assert!(
                bytes.chunks_exact(4).any(|p| p[0] > 30 && p[1] > 30),
                "rain must render its real wallpaper"
            );
            native.capture(view(), &theme, &format!("rain-{mode:?}-{time}"));
            images.push(bytes);
        }
    }
    assert_ne!(images[0], images[1], "procedural drops move");
    assert_ne!(images[2], images[3], "hybrid drops move and merge");
    assert_ne!(images[0], images[2], "two actual rendering paths");
    for mode in [Mode::Procedural, Mode::Hybrid] {
        let mut samples = Vec::new();
        for (name, intensity, trails) in [("sparse", 15, 0), ("dense", 85, 0), ("trails", 85, 100)]
        {
            let view = || -> cosmic::Element<'_, ()> {
                cosmic::iced::widget::Shader::new(gpu::Program {
                    scene: scene.clone(),
                    preferences: Preferences {
                        enabled: true,
                        mode,
                        intensity,
                        trails,
                        ..Default::default()
                    },
                    running: false,
                    fixed_time: Some(6.),
                    fade: Default::default(),
                })
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
            };
            samples.push(native.render(view(), &theme));
            native.capture(view(), &theme, &format!("rain-{mode:?}-{name}"));
        }
        assert_ne!(
            samples[0], samples[1],
            "{mode:?}: density changes the actual GPU image"
        );
        assert_ne!(
            samples[1], samples[2],
            "{mode:?}: trails are independently adjustable"
        );
    }
}

#[test]
fn rain_widget_does_not_advance_or_request_frames_when_paused() {
    use cosmic::iced::widget::shader::Program as _;
    let scene = gpu::Scene::new(crate::desktop::wallpaper::media::Pixels {
        width: 1,
        height: 1,
        rgba: vec![0, 0, 0, 255],
    });
    let mut program = gpu::Program {
        scene,
        preferences: Preferences::default(),
        running: false,
        fixed_time: None,
        fade: Default::default(),
    };
    let mut state = gpu::State::default();
    let event = cosmic::iced::Event::Window(cosmic::iced::window::Event::RedrawRequested(
        std::time::Instant::now(),
    ));
    let bounds = cosmic::iced::Rectangle {
        width: 1920.,
        height: 1080.,
        ..Default::default()
    };
    let stopped: Option<cosmic::iced::widget::shader::Action<()>> = program.update(
        &mut state,
        &event,
        bounds,
        cosmic::iced::mouse::Cursor::Unavailable,
    );
    assert!(stopped.is_none());
    program.running = true;
    let running: Option<cosmic::iced::widget::shader::Action<()>> = program.update(
        &mut state,
        &event,
        bounds,
        cosmic::iced::mouse::Cursor::Unavailable,
    );
    assert!(running.is_some());
}

#[test]
fn rain_density_changes_update_existing_live_widget_without_waiting_for_expiry() {
    use cosmic::iced::widget::shader::Program as _;
    let mut program = gpu::Program {
        scene: gpu::Scene::new(crate::desktop::wallpaper::media::Pixels {
            width: 1,
            height: 1,
            rgba: vec![0, 0, 0, 255],
        }),
        preferences: Preferences {
            mode: Mode::Hybrid,
            intensity: 100,
            ..Default::default()
        },
        running: true,
        fixed_time: None,
        fade: Default::default(),
    };
    let mut state = gpu::State::default();
    let event = cosmic::iced::Event::Window(cosmic::iced::window::Event::RedrawRequested(
        std::time::Instant::now(),
    ));
    let bounds = cosmic::iced::Rectangle {
        width: 1920.,
        height: 1080.,
        ..Default::default()
    };
    let _: Option<cosmic::iced::widget::shader::Action<()>> = program.update(
        &mut state,
        &event,
        bounds,
        cosmic::iced::mouse::Cursor::Unavailable,
    );
    let dense = <gpu::Program as cosmic::iced::widget::shader::Program<()>>::draw(
        &program,
        &state,
        cosmic::iced::mouse::Cursor::Unavailable,
        bounds,
    )
    .drops
    .len();
    program.preferences.intensity = 10;
    let _: Option<cosmic::iced::widget::shader::Action<()>> = program.update(
        &mut state,
        &event,
        bounds,
        cosmic::iced::mouse::Cursor::Unavailable,
    );
    let sparse = <gpu::Program as cosmic::iced::widget::shader::Program<()>>::draw(
        &program,
        &state,
        cosmic::iced::mouse::Cursor::Unavailable,
        bounds,
    )
    .drops
    .len();
    assert!(dense > sparse * 2);
    program.preferences.intensity = 0;
    assert!(
        <gpu::Program as cosmic::iced::widget::shader::Program<()>>::draw(
            &program,
            &state,
            cosmic::iced::mouse::Cursor::Unavailable,
            bounds
        )
        .drops
        .is_empty()
    );
}

#[test]
fn rain_save_fences_concurrent_edits_and_preserves_other_preferences() {
    if crate::displays::test_support::isolated(
        "rain::tests::rain_save_fences_concurrent_edits_and_preserves_other_preferences",
    ) {
        return;
    }
    use crate::config::Config;
    let old = Config::load().rain;
    let mut a = old.clone();
    a.enabled = true;
    Config::save_changes(serde_json::json!({"future_field":42})).unwrap();
    Config::save_rain(&old, &a).unwrap();
    let mut b = old.clone();
    b.intensity = 99;
    assert!(Config::save_rain(&old, &b).is_err());
    assert_eq!(Config::load().rain, a);
    let raw: serde_json::Value =
        serde_json::from_slice(&std::fs::read(Config::path().unwrap()).unwrap()).unwrap();
    assert_eq!(raw["future_field"], 42);
}
#[test]
fn rain_design_and_setup_round_trip_require_new_schema_only_when_present() {
    let rain = serde_json::to_value(Preferences {
        enabled: true,
        mode: Mode::Hybrid,
        ..Default::default()
    })
    .unwrap();
    let raw = serde_json::json!({"rain":rain});
    let doc = crate::design::Document::from_legacy(&raw).unwrap();
    assert_eq!(doc.version, 5);
    assert!(doc.validate().is_ok());
    let mut old = doc.clone();
    old.version = 4;
    assert!(old.validate().is_err());
    use crate::desktop::profiles::{Profile, export, import};
    let mut profile = Profile::new("Rain fixture").unwrap();
    profile.widget_style = Some(raw);
    let bytes = export(&profile).unwrap().bytes;
    let imported = import(&bytes).unwrap();
    assert_eq!(imported.version, 19);
    assert_eq!(imported.widget_style, profile.widget_style);
    let mut old: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    old["version"] = 18.into();
    assert!(import(&serde_json::to_vec(&old).unwrap()).is_err());
    profile.widget_style = None;
    assert!(profile.written_version() < 19);
}

#[test]
fn atmosphere_preferences_retain_each_effect_and_share_pause_policy() {
    let old: Preferences =
        serde_json::from_str(r#"{"enabled":true,"intensity":17,"size":60}"#).unwrap();
    assert_eq!(old.effect, Effect::Rain);
    assert_eq!(old.size, 60);
    assert!(
        !serde_json::to_value(&old)
            .unwrap()
            .as_object()
            .unwrap()
            .contains_key("snow")
    );
    let mut p = old;
    p.snow.size = 24;
    p.snow.density = 80;
    p.fog.height = 31;
    p.clouds.coverage = 64;
    for effect in [Effect::Rain, Effect::Snow, Effect::Fog, Effect::Clouds] {
        p.effect = effect;
        let copy: Preferences = serde_json::from_value(serde_json::to_value(&p).unwrap()).unwrap();
        assert_eq!(copy, p);
        let ready = lifecycle::State {
            ready: true,
            ..Default::default()
        };
        assert!(p.active(true, ready));
        assert!(!p.active(false, ready));
        assert!(!p.active(
            true,
            lifecycle::State {
                locked: true,
                ..ready
            }
        ));
        assert!(!p.active(
            true,
            lifecycle::State {
                sleeping: true,
                ..ready
            }
        ));
        assert!(!p.active(
            true,
            lifecycle::State {
                on_battery: true,
                ..ready
            }
        ));
        assert!(!p.active(true, lifecycle::State::default()));
    }
    p.effect = Effect::Snow;
    p.intensity = 0;
    assert!(
        p.has_visible_effect(),
        "a rain control must not suppress snow"
    );
    p.snow.density = 0;
    assert!(!p.has_visible_effect());
    p.effect = Effect::Fog;
    p.fog.opacity = 0;
    assert!(!p.has_visible_effect());
    p.effect = Effect::Clouds;
    p.clouds.strength = 0;
    assert!(!p.has_visible_effect());
    p.snow.wind = 101;
    assert!(p.validate().is_err());
    p.snow.wind = 0;
    p.fog.height = 101;
    assert!(p.validate().is_err());
    p.fog.height = 50;
    p.clouds.softness = 101;
    assert!(p.validate().is_err());
}

#[test]
fn atmosphere_gpu_render_controls_motion_and_zero_effect() {
    if std::env::var_os("HALCYON_RAIN_GPU_TEST").is_none() {
        return;
    }
    let pixels = image::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/looks/evening-wallpaper.jpg"
    ))
    .unwrap()
    .resize_exact(1280, 720, image::imageops::FilterType::Triangle)
    .to_rgba8();
    let scene = gpu::Scene::new(crate::desktop::wallpaper::media::Pixels {
        width: 1280,
        height: 720,
        rgba: pixels.into_raw(),
    });
    let mut native = crate::native_test::Native::with_backend(Size::new(1280., 720.), "wgpu");
    let theme = cosmic::Theme::dark();
    for effect in [Effect::Snow, Effect::Fog, Effect::Clouds] {
        let mut p = Preferences {
            enabled: true,
            effect,
            ..Default::default()
        };
        let view = |p: Preferences, time| -> cosmic::Element<'_, ()> {
            cosmic::iced::widget::Shader::new(gpu::Program {
                scene: scene.clone(),
                preferences: p,
                running: false,
                fixed_time: Some(time),
                fade: Default::default(),
            })
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        };
        let initial = native.render(view(p.clone(), 0.), &theme);
        let later = native.render(view(p.clone(), 6.), &theme);
        assert_ne!(initial, later, "{effect:?} must animate");
        native.capture(view(p.clone(), 6.), &theme, &format!("effect-{effect:?}"));
        let mut still = p.clone();
        match effect {
            Effect::Snow => still.snow.speed = 0,
            Effect::Fog => still.fog.speed = 0,
            Effect::Clouds => still.clouds.speed = 0,
            _ => unreachable!(),
        }
        let stopped = native.render(view(still.clone(), 0.), &theme);
        assert_eq!(
            stopped,
            native.render(view(still.clone(), 60.), &theme),
            "{effect:?}: zero speed must be still"
        );
        if effect == Effect::Snow {
            // A stationary scene must be identical when the hourly blend
            // switches from cell rectangles to the full analytic pass.
            for size in [0, 30, 100] {
                still.snow.size = size;
                still.snow.density = 100;
                let cells = native.render(view(still.clone(), 0.), &theme);
                let full = native.render(view(still.clone(), gpu::PERIOD - 8.), &theme);
                let changed = cells.iter().zip(&full).filter(|(a, b)| a != b).count();
                assert_eq!(changed, 0, "snow size {size} changed the image at the wrap");
            }
        }
        let mut variants = Vec::new();
        match effect {
            Effect::Snow => {
                let mut v = p.clone();
                v.snow.size = 90;
                variants.push(v);
                let mut v = p.clone();
                v.snow.wind = -90;
                variants.push(v);
                let mut v = p.clone();
                v.snow.opacity = 20;
                variants.push(v);
            }
            Effect::Fog => {
                let mut v = p.clone();
                v.fog.height = 90;
                variants.push(v);
                let mut v = p.clone();
                v.fog.color = FogColor::Warm;
                variants.push(v);
                let mut v = p.clone();
                v.fog.wind = -90;
                variants.push(v);
            }
            Effect::Clouds => {
                let mut v = p.clone();
                v.clouds.softness = 0;
                variants.push(v);
                let mut v = p.clone();
                v.clouds.strength = 90;
                variants.push(v);
                let mut v = p.clone();
                v.clouds.wind = -90;
                variants.push(v);
            }
            _ => unreachable!(),
        }
        for (i, v) in variants.into_iter().enumerate() {
            assert_ne!(
                later,
                native.render(view(v.clone(), 6.), &theme),
                "{effect:?} control {i} must affect rendering"
            );
            native.capture(
                view(v, 6.),
                &theme,
                &format!("effect-{effect:?}-variation-{i}"),
            );
        }
        match effect {
            Effect::Snow => p.snow.density = 0,
            Effect::Fog => p.fog.opacity = 0,
            Effect::Clouds => p.clouds.coverage = 0,
            _ => unreachable!(),
        }
        let off = native.render(view(p.clone(), 6.), &theme);
        let error = scene
            .pixels
            .rgba
            .iter()
            .zip(&off)
            .map(|(a, b)| f64::from(a.abs_diff(*b)))
            .sum::<f64>()
            / off.len() as f64;
        assert!(
            error < 0.6,
            "{effect:?} at zero must preserve wallpaper: {error}"
        );
        assert_ne!(later, off);
        p.quality = Quality::Eco;
        native.render(view(p, 6.), &theme);
    }
}

#[test]
fn atmosphere_zero_speed_does_not_request_animation_frames() {
    use cosmic::iced::widget::shader::Program as _;
    for effect in [Effect::Snow, Effect::Fog, Effect::Clouds] {
        let mut preferences = Preferences {
            effect,
            ..Default::default()
        };
        preferences.snow.speed = 0;
        preferences.fog.speed = 0;
        preferences.clouds.speed = 0;
        let p = gpu::Program {
            scene: gpu::Scene::new(crate::desktop::wallpaper::media::Pixels {
                width: 1,
                height: 1,
                rgba: vec![0, 0, 0, 255],
            }),
            preferences,
            running: true,
            fixed_time: None,
            fade: Default::default(),
        };
        let mut state = gpu::State::default();
        let event = cosmic::iced::Event::Window(cosmic::iced::window::Event::RedrawRequested(
            std::time::Instant::now(),
        ));
        let action: Option<cosmic::iced::widget::shader::Action<()>> = p.update(
            &mut state,
            &event,
            cosmic::iced::Rectangle {
                width: 1280.,
                height: 720.,
                ..Default::default()
            },
            cosmic::iced::mouse::Cursor::Unavailable,
        );
        assert!(action.is_none(), "{effect:?} is static");
    }
}

#[test]
fn atmosphere_setups_preserve_all_effects_and_independent_controls() {
    use crate::desktop::profiles::{Profile, export, import};
    for effect in [Effect::Rain, Effect::Snow, Effect::Fog, Effect::Clouds] {
        let mut p = Preferences {
            enabled: true,
            effect,
            ..Default::default()
        };
        p.snow.size = 27;
        p.fog.color = FogColor::Warm;
        p.clouds.strength = 36;
        let raw = serde_json::json!({"rain":p});
        assert!(
            crate::design::Document::from_legacy(&raw)
                .unwrap()
                .validate()
                .is_ok()
        );
        let mut profile = Profile::new("Atmosphere fixture").unwrap();
        profile.widget_style = Some(raw);
        let imported = import(&export(&profile).unwrap().bytes).unwrap();
        assert_eq!(imported.widget_style, profile.widget_style);
        assert_eq!(imported.version, 19);
    }
}

#[test]
fn effect_quality_caps_simulation_cadence_during_unrelated_redraws() {
    use cosmic::iced::widget::shader::Program as _;
    let p = gpu::Program {
        scene: gpu::Scene::new(crate::desktop::wallpaper::media::Pixels {
            width: 1,
            height: 1,
            rgba: vec![0, 0, 0, 255],
        }),
        preferences: Preferences::default(),
        running: true,
        fixed_time: None,
        fade: Default::default(),
    };
    let mut state = gpu::State::default();
    let start = std::time::Instant::now();
    let bounds = Rectangle {
        x: 0.,
        y: 0.,
        width: 640.,
        height: 360.,
    };
    let mut times = Vec::new();
    for ms in [0, 5, 10, 20, 34, 40] {
        let event = Event::Window(window::Event::RedrawRequested(
            start + std::time::Duration::from_millis(ms),
        ));
        let _: Option<cosmic::iced::widget::shader::Action<()>> =
            p.update(&mut state, &event, bounds, mouse::Cursor::Unavailable);
        times.push(
            <gpu::Program as cosmic::iced::widget::shader::Program<()>>::draw(
                &p,
                &state,
                mouse::Cursor::Unavailable,
                bounds,
            )
            .time,
        );
    }
    assert_eq!(&times[..4], &[0.; 4]);
    assert!(times[4] > 0.03);
    assert_eq!(times[4], times[5]);
}

/// A desktop surface's program, stepped frame by frame.
struct Fading {
    program: gpu::Program,
    state: gpu::State,
    now: std::time::Instant,
}
impl Fading {
    fn new(preferences: Preferences) -> Self {
        Self {
            program: gpu::Program {
                scene: gpu::Scene::new(crate::desktop::wallpaper::media::Pixels {
                    width: 1,
                    height: 1,
                    rgba: vec![0, 0, 0, 255],
                }),
                preferences,
                running: true,
                fixed_time: None,
                fade: gpu::Fade {
                    enabled: true,
                    ..Default::default()
                },
            },
            state: gpu::State::default(),
            now: std::time::Instant::now(),
        }
    }
    const BOUNDS: Rectangle = Rectangle {
        x: 0.,
        y: 0.,
        width: 640.,
        height: 360.,
    };
    /// One frame 34 ms after the last; true if another frame was asked for.
    fn frame(&mut self) -> bool {
        use cosmic::iced::widget::shader::Program as _;
        self.now += std::time::Duration::from_millis(34);
        let event = Event::Window(window::Event::RedrawRequested(self.now));
        let action: Option<cosmic::iced::widget::shader::Action<()>> = self.program.update(
            &mut self.state,
            &event,
            Self::BOUNDS,
            mouse::Cursor::Unavailable,
        );
        action.is_some()
    }
    fn shown(&self) -> gpu::Primitive {
        <gpu::Program as cosmic::iced::widget::shader::Program<()>>::draw(
            &self.program,
            &self.state,
            mouse::Cursor::Unavailable,
            Self::BOUNDS,
        )
    }
    /// Frames until the fade settles, checking that no frame jumps and that
    /// a new scene always starts from nothing.
    fn settle(&mut self) -> Vec<(Effect, f32)> {
        let mut seen = vec![(self.shown().preferences.effect, self.shown().fade)];
        for _ in 0..200 {
            let more = self.frame();
            let now = (self.shown().preferences.effect, self.shown().fade);
            let (effect, fade) = *seen.last().unwrap();
            assert!((now.1 - fade).abs() <= 0.03, "{seen:?} then {now:?}");
            assert!(effect == now.0 || now.1 == 0., "{seen:?} then {now:?}");
            seen.push(now);
            if !more || (now.1 == 1. && self.program.preferences.animates()) {
                return seen;
            }
        }
        panic!("the fade never settled: {seen:?}");
    }
}

#[test]
fn desktop_effects_fade_in_change_and_fade_out_without_popping() {
    let snow = Preferences {
        enabled: true,
        effect: Effect::Snow,
        ..Default::default()
    };
    let mut f = Fading::new(snow.clone());
    // A new surface starts as the plain wallpaper and fades in over FADE.
    assert_eq!(f.shown().fade, 0.);
    let seen = f.settle();
    assert_eq!(seen.last().unwrap(), &(Effect::Snow, 1.));
    let frames = seen.len() as f32 * 0.034;
    assert!((1.4..1.8).contains(&frames), "{frames} s");
    // A different effect: snow fades out, then rain fades in.
    f.program.preferences = Preferences {
        effect: Effect::Rain,
        ..snow.clone()
    };
    assert_eq!(f.shown().preferences.effect, Effect::Snow);
    assert_eq!(f.shown().fade, 1.);
    let seen = f.settle();
    let switch = seen.iter().position(|(e, _)| *e == Effect::Rain).unwrap();
    assert!(
        seen[switch - 1].1 <= 0.03 && seen[switch].1 == 0.,
        "{seen:?}"
    );
    assert!(
        seen[..switch].windows(2).all(|w| w[1].1 < w[0].1),
        "{seen:?}"
    );
    assert_eq!(seen.last().unwrap(), &(Effect::Rain, 1.));
    // A heavier sky with the same effect fades too.
    f.program.fade.level = Some(weather::Level::Heavy);
    let seen = f.settle();
    assert!(seen.iter().any(|(_, fade)| *fade == 0.), "{seen:?}");
    assert_eq!(seen.last().unwrap(), &(Effect::Rain, 1.));
    // Other edits within the same scene show at once.
    f.program.preferences.intensity = 90;
    assert_eq!(f.shown().preferences.intensity, 90);
    assert_eq!(f.shown().fade, 1.);
    // A retiring surface fades out and then stops asking for frames.
    f.program.fade.hidden = true;
    let seen = f.settle();
    assert_eq!(seen.last().unwrap().1, 0.);
    assert!(!f.frame(), "nothing on screen asks for no frames");
}

#[test]
fn frozen_effects_finish_their_fade_then_stop_drawing() {
    let mut frozen = Preferences {
        enabled: true,
        effect: Effect::Fog,
        ..Default::default()
    };
    frozen.fog.speed = 0;
    let mut f = Fading::new(frozen);
    let seen = f.settle();
    assert_eq!(seen.last().unwrap(), &(Effect::Fog, 1.));
    assert!(!f.frame(), "a finished fade of a frozen effect stops");
    let time = f.shown().time;
    f.frame();
    assert_eq!(f.shown().time, time, "a frozen field never advances");
}

#[test]
fn settings_previews_captures_and_paused_surfaces_never_fade() {
    let rain = Preferences {
        enabled: true,
        ..Default::default()
    };
    // The Settings preview: edits show at once.
    let mut f = Fading::new(rain.clone());
    f.program.fade.enabled = false;
    assert_eq!(f.shown().fade, 1.);
    f.program.preferences.effect = Effect::Clouds;
    assert_eq!(f.shown().preferences.effect, Effect::Clouds);
    assert_eq!(f.shown().fade, 1.);
    // Fixed-time captures and a stopped program show the scene as it is.
    let mut f = Fading::new(rain.clone());
    f.program.fixed_time = Some(2.);
    f.frame();
    assert_eq!(f.shown().fade, 1.);
    let mut f = Fading::new(rain);
    f.program.running = false;
    assert!(!f.frame());
    assert_eq!(f.shown().fade, 1.);
}

/// Before/after evidence: rain at a few moments and consecutive snow frames
/// with a temporal flicker measure. Writes only `HALCYON_RAIN_EVIDENCE`.
#[test]
#[ignore = "explicit native GPU captures; writes only the evidence directory"]
fn rain_and_snow_visual_evidence() {
    let root = std::path::PathBuf::from(
        std::env::var_os("HALCYON_RAIN_EVIDENCE").expect("private evidence directory"),
    );
    std::fs::create_dir_all(&root).unwrap();
    let (width, height) = (1920u32, 1080u32);
    let pixels = image::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/looks/evening-wallpaper.jpg"
    ))
    .unwrap()
    .resize_exact(width, height, image::imageops::FilterType::Triangle)
    .to_rgba8();
    let scene = gpu::Scene::new(crate::desktop::wallpaper::media::Pixels {
        width,
        height,
        rgba: pixels.into_raw(),
    });
    let mut native =
        crate::native_test::Native::with_backend(Size::new(width as f32, height as f32), "wgpu");
    let theme = cosmic::Theme::dark();
    let save = |name: &str, bytes: &[u8]| {
        image::save_buffer(
            root.join(format!("{name}.png")),
            bytes,
            width,
            height,
            image::ColorType::Rgba8,
        )
        .unwrap();
    };
    let view = |p: Preferences, time: f32| -> cosmic::Element<'_, ()> {
        cosmic::iced::widget::Shader::new(gpu::Program {
            scene: scene.clone(),
            preferences: p,
            running: false,
            fixed_time: Some(time),
            fade: Default::default(),
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    };
    for mode in [Mode::Procedural, Mode::Hybrid] {
        for time in [3., 9., 20.] {
            let p = Preferences {
                enabled: true,
                mode,
                ..Default::default()
            };
            let bytes = native.render(view(p, time), &theme);
            save(&format!("rain-{mode:?}-{time}s"), &bytes);
        }
    }
    let mut report = Vec::new();
    for (name, size, quality) in [
        ("default", 30u8, Quality::Balanced),
        ("small", 0, Quality::Balanced),
        ("small-eco", 0, Quality::Eco),
    ] {
        let mut p = Preferences {
            enabled: true,
            effect: Effect::Snow,
            quality,
            ..Default::default()
        };
        p.snow.size = size;
        let frames: Vec<Vec<u8>> = (0..12)
            .map(|i| native.render(view(p.clone(), 4. + i as f32 / 30.), &theme))
            .collect();
        for (i, frame) in frames.iter().enumerate().take(4) {
            save(&format!("snow-{name}-frame{i}"), frame);
        }
        let luma = |f: &[u8], i: usize| {
            0.2126 * f64::from(f[i * 4])
                + 0.7152 * f64::from(f[i * 4 + 1])
                + 0.0722 * f64::from(f[i * 4 + 2])
        };
        let count = (width * height) as usize;
        let base = &scene.pixels.rgba;
        // Snow energy per frame: total brightening over the wallpaper. Smooth
        // motion keeps it steady; aliasing makes flakes pop in and out.
        let energy: Vec<f64> = frames
            .iter()
            .map(|f| {
                (0..count)
                    .map(|i| (luma(f, i) - luma(base, i)).max(0.))
                    .sum()
            })
            .collect();
        let mean = energy.iter().sum::<f64>() / energy.len() as f64;
        let deviation =
            (energy.iter().map(|e| (e - mean).powi(2)).sum::<f64>() / energy.len() as f64).sqrt();
        // Per-pixel temporal second difference: zero for linear motion of a
        // well filtered image, large where a pixel blinks.
        let mut second = 0.;
        let mut blinks = 0u64;
        for w in frames.windows(3) {
            for i in 0..count {
                let d = (luma(&w[2], i) - 2. * luma(&w[1], i) + luma(&w[0], i)).abs();
                second += d;
                if d > 48. {
                    blinks += 1;
                }
            }
        }
        let windows = (frames.len() - 2) as f64;
        // Tile flicker: mean change of 32 x 32 pixel tile brightness between
        // frames. A moving flake keeps its tile steady; a popping one does not.
        let tiles = |f: &[u8]| {
            let (columns, rows) = (width as usize / 32, height as usize / 32);
            let mut sums = vec![0.; columns * rows];
            for y in 0..rows * 32 {
                for x in 0..columns * 32 {
                    sums[(y / 32) * columns + x / 32] += luma(f, y * width as usize + x) / 1024.;
                }
            }
            sums
        };
        let tiled: Vec<Vec<f64>> = frames.iter().map(|f| tiles(f)).collect();
        let tile_change = tiled
            .windows(2)
            .map(|w| {
                w[0].iter()
                    .zip(&w[1])
                    .map(|(a, b)| (a - b).abs())
                    .sum::<f64>()
                    / w[0].len() as f64
            })
            .sum::<f64>()
            / (tiled.len() - 1) as f64;
        let mut difference = vec![0u8; count * 4];
        for i in 0..count {
            let d = ((luma(&frames[1], i) - luma(&frames[0], i)).abs() * 4.).min(255.) as u8;
            difference[i * 4..i * 4 + 4].copy_from_slice(&[d, d, d, 255]);
        }
        save(&format!("snow-{name}-difference-x4"), &difference);
        report.push(serde_json::json!({
            "case": name,
            "energy_mean": mean,
            "energy_cv": deviation / mean.max(1.),
            "second_difference_per_pixel": second / windows / count as f64,
            "blinking_pixels_per_frame": blinks as f64 / windows,
            "tile_change_luma": tile_change,
        }));
    }
    let report = serde_json::Value::Array(report);
    std::fs::write(
        root.join("snow-flicker.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
    println!("{report}");
}

/// Rain on glass at a few moments, with 1:1 and 2x crops of the drops and
/// the desktop clock over the wallpaper. Writes only `HALCYON_RAIN_EVIDENCE`.
#[test]
#[ignore = "explicit native GPU captures; writes only the evidence directory"]
fn rain_glass_visual_evidence() {
    let root = std::path::PathBuf::from(
        std::env::var_os("HALCYON_RAIN_EVIDENCE").expect("private evidence directory"),
    );
    std::fs::create_dir_all(&root).unwrap();
    let (width, height) = (1920u32, 1080u32);
    let wallpaper = |name: &str| {
        image::open(format!(
            "{}/assets/wallpapers/{name}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
        .resize_to_fill(width, height, image::imageops::FilterType::Triangle)
        .to_rgba8()
    };
    let scene = gpu::Scene::new(crate::desktop::wallpaper::media::Pixels {
        width,
        height,
        rgba: wallpaper("halcyon-ridge.png").into_raw(),
    });
    let mut native =
        crate::native_test::Native::with_backend(Size::new(width as f32, height as f32), "wgpu");
    let theme = cosmic::Theme::dark();
    let save = |name: &str, image: &image::RgbaImage| {
        image.save(root.join(format!("{name}.png"))).unwrap();
    };
    let frame = |bytes: Vec<u8>| image::RgbaImage::from_raw(width, height, bytes).unwrap();
    // The clock as the desktop draws it today: its own surface on top.
    let mut config = crate::config::Config::default();
    config.clock.scale = 260;
    let clock_frame = crate::depth::Frame {
        screen: [width as f32, height as f32],
        origin: [96., 300.],
        size: [760., 300.],
        scale: 1.,
    };
    let time = chrono::NaiveDate::from_ymd_opt(2026, 11, 13)
        .unwrap()
        .and_hms_opt(18, 59, 0)
        .unwrap();
    let clock = crate::depth::draw_plain(&config, &clock_frame, time).expect("clock raster");
    let behind = std::sync::Arc::new(gpu::Behind {
        pixels: clock.clone(),
        rect: [
            clock_frame.origin[0] / width as f32,
            clock_frame.origin[1] / height as f32,
            clock_frame.size[0] / width as f32,
            clock_frame.size[1] / height as f32,
        ],
    });
    let clock = image::RgbaImage::from_raw(clock.width, clock.height, clock.rgba).unwrap();
    let view = |p: Preferences, time: f32| -> cosmic::Element<'_, ()> {
        cosmic::iced::widget::Shader::new(gpu::Program {
            scene: scene.clone(),
            preferences: p,
            running: false,
            fixed_time: Some(time),
            fade: Default::default(),
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    };
    for mode in [Mode::Procedural, Mode::Hybrid] {
        for (time, intensity) in [(4., 45u8), (11., 45), (23., 80)] {
            let p = Preferences {
                enabled: true,
                mode,
                intensity,
                ..Default::default()
            };
            let image = frame(native.render(view(p.clone(), time), &theme));
            let name = format!("rain-{mode:?}-{intensity}-{time}s");
            save(&name, &image);
            let crop = image::imageops::crop_imm(&image, 1100, 520, 640, 360).to_image();
            save(&format!("{name}-crop"), &crop);
            let zoom = image::imageops::crop_imm(&image, 1240, 560, 320, 180).to_image();
            let zoom =
                image::imageops::resize(&zoom, 640, 360, image::imageops::FilterType::Nearest);
            save(&format!("{name}-zoom2x"), &zoom);
            if time == 11. {
                let mut desktop = image.clone();
                image::imageops::overlay(&mut desktop, &clock, 96, 300);
                save(&format!("clock-front-{mode:?}"), &desktop);
                let crop = image::imageops::crop_imm(&desktop, 60, 260, 840, 380).to_image();
                save(&format!("clock-front-{mode:?}-crop"), &crop);
                // The clock behind the glass: drops over it refract it.
                scene.set_behind(Some(behind.clone()));
                let mut p = p.clone();
                p.intensity = 70;
                let image = frame(native.render(view(p, time), &theme));
                scene.set_behind(None);
                save(&format!("clock-behind-{mode:?}"), &image);
                let crop = image::imageops::crop_imm(&image, 60, 260, 840, 380).to_image();
                save(&format!("clock-behind-{mode:?}-crop"), &crop);
                let zoom = image::imageops::crop_imm(&image, 120, 340, 420, 236).to_image();
                let zoom =
                    image::imageops::resize(&zoom, 840, 472, image::imageops::FilterType::Nearest);
                save(&format!("clock-behind-{mode:?}-zoom2x"), &zoom);
            }
        }
    }
}

/// Live time wraps every hour. Every procedural rain cycle divides the hour,
/// and snow, fog and clouds fade into their next hour before it ends, so the
/// frame after the wrap follows the one before it like any other frame does
/// instead of jumping to a new pattern.
#[test]
fn rain_procedural_field_continues_across_the_hourly_wrap() {
    if std::env::var_os("HALCYON_RAIN_GPU_TEST").is_none() {
        return;
    }
    let (width, height) = (640u32, 360u32);
    let pixels = image::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/looks/evening-wallpaper.jpg"
    ))
    .unwrap()
    .resize_exact(width, height, image::imageops::FilterType::Triangle)
    .to_rgba8()
    .into_raw();
    let mut native =
        crate::native_test::Native::with_backend(Size::new(width as f32, height as f32), "wgpu");
    let theme = cosmic::Theme::dark();
    let differ = |a: &[u8], b: &[u8]| {
        a.iter()
            .zip(b)
            .map(|(a, b)| f64::from(a.abs_diff(*b)))
            .sum::<f64>()
            / a.len() as f64
    };
    let effects = [Effect::Rain, Effect::Snow, Effect::Fog, Effect::Clouds];
    for effect in effects {
        let scene = gpu::Scene::new(crate::desktop::wallpaper::media::Pixels {
            width,
            height,
            rgba: pixels.clone(),
        });
        let mut render = |time: f32| -> Vec<u8> {
            let view: cosmic::Element<'_, ()> = cosmic::iced::widget::Shader::new(gpu::Program {
                scene: scene.clone(),
                preferences: Preferences {
                    enabled: true,
                    effect,
                    mode: Mode::Procedural,
                    intensity: 80,
                    // No wiped paths, so frames depend on their time alone.
                    trails: 0,
                    ..Default::default()
                },
                running: false,
                fixed_time: Some(time),
                fade: Default::default(),
            })
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
            native.render(view, &theme)
        };
        let frame = 1. / 30.;
        let mut ordinary = 0f64;
        for at in [100., 1234.5, 2900.] {
            ordinary = ordinary.max(differ(&render(at - frame), &render(at)));
        }
        let across = differ(&render(gpu::PERIOD - frame), &render(0.));
        // A new pattern changes the whole sky at once; a frame changes little.
        let unrelated = differ(&render(1000.), &render(1777.7));
        println!(
            "{effect:?}: frame {ordinary:.4}, across the wrap {across:.4}, unrelated {unrelated:.4}"
        );
        let limit = ordinary * 1.5 + 0.01;
        // A jump to a new pattern would land well past the limit.
        assert!(
            unrelated > limit * 1.5,
            "{effect:?}: frames must be told apart"
        );
        assert!(
            across <= limit,
            "{effect:?}: the wrap jumps: {across} against {ordinary} for a frame, \
             {unrelated} for a new pattern"
        );
    }
}

/// With wallpaper depth, the clock stands between the Ridge's sky and its
/// ridge under every effect: the rain surface draws the cut clock, so the
/// ridge stays in front of it and the effect covers both. Writes captures
/// to `HALCYON_RAIN_EVIDENCE` when it is set.
#[test]
fn rain_effects_keep_the_ridge_in_front_of_the_depth_clock() {
    if std::env::var_os("HALCYON_RAIN_GPU_TEST").is_none() {
        return;
    }
    use crate::widget_style::resolver::{ClockFace, ClockSurface, ClockWeight};
    let (width, height) = (1920u32, 1080u32);
    // cosmic-bg's Zoom: cover the output, centred.
    let wallpaper = image::load_from_memory(crate::depth::PICTURE)
        .unwrap()
        .resize_to_fill(width, height, image::imageops::FilterType::Triangle)
        .to_rgba8();
    let mut config = crate::config::Config::default();
    config.appearance.family = Some(crate::desktop_theme::Family::Soft);
    config.appearance.wallpaper_light = false;
    config.clock.depth = true;
    config.clock.lighting = crate::depth::Lighting::Off;
    config.clock.face = Some(ClockFace::Digital);
    config.clock.surface = Some(ClockSurface::None);
    config.clock.weight = Some(ClockWeight::Bold);
    config.clock.italic = Some(false);
    config.clock.show_date = false;
    config.clock.scale = 200;
    let frame = crate::depth::Frame {
        screen: [width as f32, height as f32],
        origin: [560., 188.],
        size: [800., 330.],
        scale: 1.,
    };
    let time = chrono::NaiveDate::from_ymd_opt(2026, 11, 13)
        .unwrap()
        .and_hms_opt(18, 59, 0)
        .unwrap();
    let cut = crate::depth::public_clock(
        &config,
        frame.clone(),
        crate::desktop::wallpaper::ScalingMode::Zoom,
        time,
    )
    .expect("the Ridge cuts the clock");
    let plain = crate::depth::draw_plain(&config, &frame, time).unwrap();
    assert_eq!((plain.width, plain.height), (cut.width, cut.height));
    // Ink the ridge hides, and ink left standing in the sky, in output
    // pixels.
    let (x0, y0) = (frame.origin[0] as u32, frame.origin[1] as u32);
    let mut hidden = Vec::new();
    let mut kept = Vec::new();
    for (i, (p, c)) in plain
        .rgba
        .chunks_exact(4)
        .zip(cut.rgba.chunks_exact(4))
        .enumerate()
    {
        let at = (x0 + i as u32 % cut.width, y0 + i as u32 / cut.width);
        if p[3] > 200 && c[3] < 8 {
            hidden.push(at);
        } else if p[3] > 200 && c[3] > 200 {
            kept.push(at);
        }
    }
    assert!(
        hidden.len() > 2_000 && kept.len() > 2_000,
        "{} {}",
        hidden.len(),
        kept.len()
    );
    let behind = std::sync::Arc::new(gpu::Behind {
        pixels: cut.clone(),
        rect: [
            frame.origin[0] / width as f32,
            frame.origin[1] / height as f32,
            frame.size[0] / width as f32,
            frame.size[1] / height as f32,
        ],
    });
    let scene = gpu::Scene::new(crate::desktop::wallpaper::media::Pixels {
        width,
        height,
        rgba: wallpaper.clone().into_raw(),
    });
    let mut native =
        crate::native_test::Native::with_backend(Size::new(width as f32, height as f32), "wgpu");
    let theme = cosmic::Theme::dark();
    let evidence = std::env::var_os("HALCYON_RAIN_EVIDENCE").map(std::path::PathBuf::from);
    let save = |name: &str, image: &image::RgbaImage| {
        if let Some(root) = &evidence {
            std::fs::create_dir_all(root).unwrap();
            image.save(root.join(format!("{name}.png"))).unwrap();
            let crop = image::imageops::crop_imm(image, 500, 140, 920, 440).to_image();
            crop.save(root.join(format!("{name}-crop.png"))).unwrap();
        }
    };
    // Effects off: the cut clock on its own surface over the wallpaper.
    let mut off = wallpaper.clone();
    let clock = image::RgbaImage::from_raw(cut.width, cut.height, cut.rgba.clone()).unwrap();
    image::imageops::overlay(&mut off, &clock, x0 as i64, y0 as i64);
    save("ridge-depth-off", &off);
    let near = |a: &image::Rgba<u8>, b: &image::Rgba<u8>| {
        a.0.iter()
            .zip(b.0)
            .take(3)
            .map(|(a, b)| u32::from(a.abs_diff(b)))
            .sum::<u32>()
            < 30
    };
    for effect in [Effect::Rain, Effect::Snow, Effect::Fog, Effect::Clouds] {
        let mut render = |with: bool| {
            scene.set_behind(with.then(|| behind.clone()));
            let view: cosmic::Element<'_, ()> = cosmic::iced::widget::Shader::new(gpu::Program {
                scene: scene.clone(),
                preferences: Preferences {
                    enabled: true,
                    effect,
                    mode: Mode::Procedural,
                    intensity: 60,
                    ..Default::default()
                },
                running: false,
                fixed_time: Some(11.),
                fade: Default::default(),
            })
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
            image::RgbaImage::from_raw(width, height, native.render(view, &theme)).unwrap()
        };
        let bare = render(false);
        let shown = render(true);
        scene.set_behind(None);
        save(&format!("ridge-depth-{effect:?}").to_lowercase(), &shown);
        let share = |points: &[(u32, u32)], same: bool| {
            points
                .iter()
                .filter(|(x, y)| near(bare.get_pixel(*x, *y), shown.get_pixel(*x, *y)) == same)
                .count() as f64
                / points.len() as f64
        };
        // Where the ridge stands in front, the glass shows the ridge as it
        // would without a clock; drops may still bend a little clock in.
        let ridge = share(&hidden, true);
        // In the sky the clock shows through the effect.
        let sky = share(&kept, false);
        println!("{effect:?}: ridge unchanged {ridge:.3}, clock seen in the sky {sky:.3}");
        assert!(
            ridge > 0.95,
            "{effect:?}: the clock shows over the ridge ({ridge})"
        );
        assert!(sky > 0.6, "{effect:?}: the clock is lost ({sky})");
    }
}

/// A desktop the effect is hidden on holds it still: no frames asked for
/// and no time passing. Shown again, it carries on from the same moment
/// rather than jumping ahead, and at the same pace as before.
#[test]
fn rain_held_still_while_hidden_resumes_where_it_stopped() {
    use cosmic::iced::widget::shader::{Action, Program as _};
    for mode in [Mode::Procedural, Mode::Hybrid] {
        let mut program = gpu::Program {
            scene: gpu::Scene::new(crate::desktop::wallpaper::media::Pixels {
                width: 1,
                height: 1,
                rgba: vec![0, 0, 0, 255],
            }),
            preferences: Preferences {
                mode,
                ..Default::default()
            },
            running: true,
            fixed_time: None,
            fade: gpu::Fade {
                enabled: true,
                ..Default::default()
            },
        };
        let mut state = gpu::State::default();
        let bounds = cosmic::iced::Rectangle {
            width: 1920.,
            height: 1080.,
            ..Default::default()
        };
        let start = std::time::Instant::now();
        let frame = |program: &gpu::Program, state: &mut gpu::State, ms: u64| {
            let event = cosmic::iced::Event::Window(cosmic::iced::window::Event::RedrawRequested(
                start + std::time::Duration::from_millis(ms),
            ));
            let action: Option<Action<()>> = program.update(
                state,
                &event,
                bounds,
                cosmic::iced::mouse::Cursor::Unavailable,
            );
            let shown = <gpu::Program as cosmic::iced::widget::shader::Program<()>>::draw(
                program,
                state,
                cosmic::iced::mouse::Cursor::Unavailable,
                bounds,
            );
            (action.is_some(), shown.time, shown.fade)
        };
        let mut ms = 0;
        let mut last = (false, 0., 0.);
        while ms <= 3000 {
            last = frame(&program, &mut state, ms);
            ms += 34;
        }
        assert!(last.0 && last.1 > 2.5 && last.2 == 1., "{mode:?}: {last:?}");
        let paused_at = last.1;
        // Hidden for ten minutes; app messages still redraw it now and then.
        program.running = false;
        for minute in 1..=10 {
            let held = frame(&program, &mut state, ms + minute * 60_000);
            assert_eq!(held, (false, paused_at, 1.), "{mode:?}: held still");
        }
        // Shown again: the same moment first, then the usual pace.
        program.running = true;
        let back = ms + 10 * 60_000 + 500;
        let first = frame(&program, &mut state, back);
        assert_eq!(first, (true, paused_at, 1.), "{mode:?}: no jump, no fade");
        let next = frame(&program, &mut state, back + 34);
        assert!(
            next.0 && (next.1 - paused_at - 0.034).abs() < 1e-3,
            "{mode:?}: {next:?}"
        );
    }
}

#[test]
fn crystal_keeps_music_and_focus_aligned_on_light_and_dark_wallpaper() {
    paired_widget_glass(GlassMode::Crystal);
}

#[test]
fn prism_keeps_music_and_focus_aligned_on_light_and_dark_wallpaper() {
    paired_widget_glass(GlassMode::Prism);
}

#[test]
fn adaptive_finishes_keep_type_clear_on_light_dark_and_sunset_images() {
    for mode in GlassMode::ALL.into_iter().filter(|mode| mode.follows_picture()) {
        paired_widget_glass(mode);
    }
}

fn paired_widget_glass(mode: GlassMode) {
    if std::env::var_os("HALCYON_RAIN_GPU_TEST").is_none() {
        return;
    }
    use crate::tools::{cards, focus};
    use cosmic::iced::widget::{Shader, Stack};
    use cosmic::widget::{container, image as picture, row};
    let (w, h) = (852u32, 400u32);
    let theme = cosmic::Theme::dark();
    let mut ui = crate::native_test::Native::with_backend(Size::new(w as f32, h as f32), "wgpu");
    let mut config = crate::config::Config::default();
    config.appearance.family = Some(crate::desktop_theme::Family::DarkGlass);
    config.appearance.corner_radius = 21;
    config.rain.enabled = true;
    config.rain.effect = Effect::Lens;
    config.rain.refraction = 80;
    config.rain.glass = Some(Glass::default().preset(mode));
    let now = std::time::Instant::now();
    let (feed, player) = cards::recipe::paused_sample();
    let timer = focus::Session::default();
    let music = |size| cards::music::<()>(
        cards::MusicView {
            feed: Some(feed),
            player: Some(player),
            art: Some(cards::recipe::sample_art()),
            now,
            manually_selected: false,
            problem: false,
            last: None,
        },
        &config,
        Some(|_| ()),
        Some(size),
    );
    if std::env::var_os("DESKTOP_CARDS_LAYOUT_EVIDENCE").is_some() {
        let mut single = crate::native_test::Native::with_backend(Size::new(520., 164.), "wgpu");
        for time in [now, now + std::time::Duration::from_secs(1)] {
            single.event(
                music([520., 164.]),
                Event::Window(window::Event::RedrawRequested(time)),
                cosmic::iced::Point::ORIGIN,
            );
        }
        let title = match mode {
            GlassMode::Crystal => "music-with-artwork".to_string(),
            _ => format!("music-with-{}", mode.title().to_lowercase()),
        };
        single.capture(music([520., 164.]), &theme, &title);
    }
    for (name, file) in [
        ("dark", "halcyon-workbench.jpg"),
        ("light", "halcyon-paper.jpg"),
        ("sunset", "halcyon-rose.jpg"),
    ] {
        let pixels = image::open(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("assets/wallpapers")
                .join(file),
        )
        .unwrap()
        .resize_to_fill(w, h, image::imageops::FilterType::Triangle)
        .to_rgba8()
        .into_raw();
        let wallpaper = picture::Handle::from_rgba(w, h, pixels.clone());
        let scene = gpu::Scene::new(crate::desktop::wallpaper::media::Pixels {
            width: w,
            height: h,
            rgba: pixels,
        });
        scene.set_panes(gpu::Panes {
            rects: vec![
                [60. / 852., 0.3, 460. / 852., 0.4],
                [540. / 852., 0.3, 252. / 852., 0.4],
            ],
            radius: 21. / 400.,
            theme_accent: config.widget_theme_accent(),
            ..Default::default()
        });
        let view = |refraction, show_cards| {
            let mut preferences = config.rain.clone();
            preferences.refraction = refraction;
            let mut stack = Stack::new()
                .push(
                    picture(wallpaper.clone())
                        .width(Length::Fill)
                        .height(Length::Fill),
                )
                .push(
                    Shader::new(gpu::Program {
                        scene: scene.clone(),
                        preferences,
                        running: false,
                        fixed_time: Some(0.),
                        fade: Default::default(),
                    })
                    .width(Length::Fill)
                    .height(Length::Fill),
                );
            if show_cards {
                let music = music([460., 160.]);
                let focus =
                    cards::focus::<()>(&timer, &config, 0, "2026-11-19", Some(|_| ()), Some([252., 160.]));
                let pair = row::with_children(vec![
                    container(music).width(460).height(160).into(),
                    container(focus).width(252).height(160).into(),
                ])
                .spacing(20);
                stack = stack.push(
                    container(pair)
                        .center_x(Length::Fill)
                        .center_y(Length::Fill),
                );
            }
            cosmic::Element::from(stack.width(Length::Fill).height(Length::Fill))
        };
        let flat = ui.render(view(0, false), &theme);
        let bent = ui.render(view(80, false), &theme);
        let sample = |x: usize, y: usize| (y * w as usize + x) * 4;
        let center = sample(240, 200);
        assert_eq!(
            flat[center..center + 4],
            bent[center..center + 4],
            "flat face stays aligned"
        );
        assert_eq!(flat[..4], bent[..4]);
        let changed = flat
            .chunks_exact(4)
            .zip(bent.chunks_exact(4))
            .filter(|(a, b)| a != b)
            .count();
        assert!(
            changed > 75,
            "{name} wallpaper refraction changed {changed} pixels"
        );
        ui.capture(view(80, true), &theme, &format!("{}-{name}", mode.title().to_lowercase()));
    }
}

#[test]
fn crystal_reflects_and_bends_a_wallpaper_stripe_at_each_display_scale() {
    if std::env::var_os("HALCYON_RAIN_GPU_TEST").is_none() {
        return;
    }
    let (width, height) = (256, 160);
    // A gold diagonal crosses the left edge at (48, 80). Bending it inward
    // moves its intersection with a vertical scan line measurably downward.
    let wallpaper = image::RgbaImage::from_fn(width, height, |x, y| {
        if (y as i32 - x as i32 - 32).abs() <= 2 {
            image::Rgba([240, 188, 64, 255])
        } else {
            image::Rgba([16, 18, 48, 255])
        }
    });
    let scene = gpu::Scene::new(crate::desktop::wallpaper::media::Pixels {
        width,
        height,
        rgba: wallpaper.into_raw(),
    });
    scene.set_panes(gpu::Panes {
        rects: vec![[48. / 256., 24. / 160., 160. / 256., 112. / 160.]],
        radius: 20. / 160.,
        ..Default::default()
    });
    let view = |refraction| -> cosmic::Element<'_, ()> {
        cosmic::iced::widget::Shader::new(gpu::Program {
            scene: scene.clone(),
            preferences: Preferences {
                enabled: true,
                effect: Effect::Lens,
                glass: Some(Glass::default().preset(GlassMode::Crystal)),
                widget_glass: true,
                refraction,
                ..Default::default()
            },
            fixed_time: Some(0.),
            running: false,
            fade: Default::default(),
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    };
    let mut ui = crate::native_test::Native::with_backend(Size::new(256., 160.), "wgpu");
    let theme = cosmic::Theme::dark();
    let shifts = [1., 1.5, 2.].map(|scale| {
        let flat = ui.render_scaled(view(0), &theme, scale);
        let bent = ui.render_scaled(view(100), &theme, scale);
        let gold_at = |frame: &[u8], x: f64, row: usize| {
            let stride = (256. * scale) as usize;
            let column = (x * scale) as usize;
            let i = 4 * (row * stride + column);
            frame[i].saturating_sub(frame[i + 2])
        };
        // Farther up the bevel the diagonal is entirely outside the pane.
        // Its reflected gold should only appear next to that stretch of wallpaper.
        let reflected = ((52. * scale) as usize..(73. * scale) as usize)
            .map(|y| gold_at(&flat, 49.5, y))
            .max()
            .unwrap();
        assert!(reflected > 30, "missing colored reflection at {scale}×");
        assert_eq!(gold_at(&flat, 49.5, (101. * scale) as usize), 0);
        let stripe_y = |frame: &[u8], x: f64, middle: f64| {
            let mut moment = 0.;
            let mut sum = 0.;
            for row in ((middle - 9.) * scale) as usize..((middle + 12.) * scale) as usize {
                let gold = f64::from(gold_at(frame, x, row));
                sum += gold;
                moment += gold * (row as f64 + 0.5) / scale;
            }
            assert!(sum > 0., "missing gold stripe at {x} and {scale}×");
            moment / sum
        };
        let shift = stripe_y(&bent, 54.5, 86.) - stripe_y(&flat, 54.5, 86.);
        assert!(
            shift > 2.,
            "stripe bent only {shift:.2} logical pixels at {scale}×"
        );
        assert_eq!(stripe_y(&bent, 81., 113.), stripe_y(&flat, 81., 113.));
        shift
    });
    for shift in &shifts[1..] {
        assert!(
            (shift - shifts[0]).abs() < 1.,
            "inconsistent logical displacements {shifts:?}"
        );
    }
}

#[test]
fn prism_bends_a_neutral_edge_without_a_color_cast_on_the_face() {
    if std::env::var_os("HALCYON_RAIN_GPU_TEST").is_none() {
        return;
    }
    let (width, height) = (320, 192);
    let wallpaper = image::RgbaImage::from_fn(width, height, |x, y| {
        let gray = if y > x + 44 { 206 } else { 36 };
        image::Rgba([gray, gray, gray, 255])
    });
    let scene = gpu::Scene::new(crate::desktop::wallpaper::media::Pixels {
        width,
        height,
        rgba: wallpaper.into_raw(),
    });
    let pane = gpu::Panes {
        rects: vec![[48. / 320., 32. / 192., 224. / 320., 128. / 192.]],
        radius: 20. / 192.,
        theme_accent: [146; 3],
        ..Default::default()
    };
    let glass = Glass {
        tint: 0,
        blur: 0,
        frost: 0,
        ..Glass::default().preset(GlassMode::Prism)
    };
    let view = |refraction, time| -> cosmic::Element<'_, ()> {
        cosmic::iced::widget::Shader::new(gpu::Program {
            scene: scene.clone(),
            preferences: Preferences {
                enabled: true, effect: Effect::Lens, glass: Some(glass),
                widget_glass: true, refraction, ..Default::default()
            },
            fixed_time: Some(time),
            running: false,
            fade: Default::default(),
        }).width(Length::Fill).height(Length::Fill).into()
    };
    let mut ui = crate::native_test::Native::with_backend(Size::new(320., 192.), "wgpu");
    let theme = cosmic::Theme::dark();
    for scale in [1., 1.5, 2.] {
        scene.set_panes(pane.clone());
        let flat = ui.render_scaled(view(0, 0.), &theme, scale);
        let bent = ui.render_scaled(view(100, 0.), &theme, scale);
        scene.set_panes(gpu::Panes { pointer: Some([0.32, 0.28]), ..pane.clone() });
        let idle = ui.render_scaled(view(100, 14.), &theme, scale);
        assert!(idle == bent, "a settled Prism pane should not react to the clock or pointer");
        let stride = (320. * scale) as usize;
        let mut separated = 0;
        let mut changed = 0;
        for (i, (a, b)) in flat.chunks_exact(4).zip(bent.chunks_exact(4)).enumerate() {
            let x = (i % stride) as f64 / scale;
            let y = (i / stride) as f64 / scale;
            if x < 47. || y < 31. || x > 273. || y > 161. || (x < 51. && y < 35.) {
                assert_eq!(a, b, "changed outside the rounded pane at {x}, {y}");
            }
            if (80.0..240.).contains(&x) && (65.0..127.).contains(&y) {
                assert_eq!(a, b, "bent the flat face at {x}, {y}");
                assert!(b[0].abs_diff(b[2]) <= 1);
            }
            if (49.0..65.).contains(&x) && (78.0..135.).contains(&y) {
                separated += usize::from(b[0].abs_diff(b[2]) > 10);
                changed += usize::from(b[1].abs_diff(a[1]) > 20);
            }
        }
        assert!(changed > 40 && separated > 5, "at {scale}x: {changed} moved, {separated} split");
        scene.set_panes(gpu::Panes { light_face: true, ..pane.clone() });
        let light = ui.render_scaled(view(100, 0.), &theme, scale);
        let middle = ((96. * scale) as usize * stride + (160. * scale) as usize) * 4;
        assert!(light[middle] > bent[middle] + 32, "dark type needs a brighter backing");
        assert_eq!(light[..stride * 4], bent[..stride * 4]);
    }
}

#[test]
fn widget_glass_refracts_only_inside_rounded_panes() {
    if std::env::var_os("HALCYON_RAIN_GPU_TEST").is_none() {
        return;
    }
    use cosmic::iced::widget::{Shader, Stack};
    use cosmic::widget::{container, image as picture};
    let (width, height) = (640, 400);
    let pixels = image::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/looks/evening-wallpaper.jpg"
    ))
    .unwrap()
    .resize_to_fill(width, height, image::imageops::FilterType::Triangle)
    .to_rgba8();
    let wallpaper = picture::Handle::from_rgba(width, height, pixels.clone().into_raw());
    let scene = gpu::Scene::new(crate::desktop::wallpaper::media::Pixels {
        width,
        height,
        rgba: pixels.into_raw(),
    });
    let panes = gpu::Panes {
        rects: vec![[0.25, 0.20, 0.50, 0.60]],
        radius: 24. / height as f32,
        ..Default::default()
    };
    scene.set_panes(panes.clone());
    let mut ui =
        crate::native_test::Native::with_backend(Size::new(width as f32, height as f32), "wgpu");
    let theme = cosmic::Theme::dark();
    let mut config = crate::config::Config::default();
    config.appearance.family = Some(crate::desktop_theme::Family::DarkGlass);
    config.appearance.opacity = 22;
    config.appearance.corner_radius = 24;
    let sample = crate::messages::sample();
    let material_view = |wet: bool,
                refraction: u8,
                card: bool,
                time: f32,
                effect: Effect, glass: Option<super::Glass>|
     -> cosmic::Element<'_, ()> {
        let mut stack = Stack::new().push(
            picture(wallpaper.clone())
                .width(Length::Fill)
                .height(Length::Fill),
        );
        if wet {
            stack = stack.push(
                Shader::new(gpu::Program {
                    scene: scene.clone(),
                    preferences: Preferences {
                        enabled: true,
                        effect,
                        glass,
                        widget_glass: true,
                        intensity: 80,
                        mist: 10,
                        size: 65,
                        refraction,
                        ..Default::default()
                    },
                    fixed_time: Some(time),
                    running: false,
                    fade: Default::default(),
                })
                .width(Length::Fill)
                .height(Length::Fill),
            );
        }
        if card {
            let mut config = config.clone();
            config.rain.enabled = wet;
            config.rain.effect = effect;
            config.rain.glass = glass;
            let widget =
                crate::tools::cards::messages::<()>(&sample, &config, None, Some([320., 240.]));
            stack = stack.push(
                container(container(widget).width(320))
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
            );
        }
        stack.width(Length::Fill).height(Length::Fill).into()
    };
    let view = |wet, refraction, card, time, effect| {
        material_view(wet, refraction, card, time, effect, None)
    };
    let dry = ui.render(view(false, 0, false, 3., Effect::Rain), &theme);
    let wet = ui.render(view(true, 95, false, 3., Effect::Rain), &theme);
    let flat = ui.render(view(true, 0, false, 3., Effect::Rain), &theme);
    let mut refracted = 0;
    for (index, (dry, wet)) in dry.chunks_exact(4).zip(wet.chunks_exact(4)).enumerate() {
        let (x, y) = (index % width as usize, index / width as usize);
        if !(160..480).contains(&x) || !(80..320).contains(&y) || (x < 164 && y < 84) {
            assert_eq!(dry, wet, "water escaped at {x},{y}");
        } else if wet != &flat[index * 4..index * 4 + 4] {
            refracted += 1;
        }
    }
    assert!(
        refracted > 1000,
        "the Refraction control must bend the sampled picture"
    );
    ui.capture(
        view(true, 95, true, 3., Effect::Rain),
        &theme,
        "widget-glass-wet",
    );
    ui.capture(
        view(false, 0, true, 3., Effect::Rain),
        &theme,
        "widget-glass-dry",
    );
    let lens = ui.render(view(true, 85, false, 3., Effect::Lens), &theme);
    assert_eq!(
        lens,
        ui.render(view(true, 85, false, 8., Effect::Lens), &theme),
        "dry optics stay still"
    );
    assert_eq!(&lens[..4], &dry[..4]);
    let center = ((height / 2 * width + width / 2) * 4) as usize;
    assert_eq!(
        &lens[center..center + 4],
        &dry[center..center + 4],
        "the clear center preserves the picture"
    );
    let bent = ui.render(view(true, 15, false, 3., Effect::Lens), &theme);
    assert!(
        lens.chunks_exact(4)
            .zip(bent.chunks_exact(4))
            .filter(|(a, b)| a != b)
            .count()
            > 1000
    );
    scene.set_panes(gpu::Panes {
        pointer: Some([0.26, 0.51]),
        ..panes.clone()
    });
    assert_ne!(
        ui.render(view(true, 85, false, 3., Effect::Lens), &theme),
        lens,
        "pointer light reaches the nearest edge"
    );
    ui.capture(
        view(true, 85, true, 3., Effect::Lens),
        &theme,
        "widget-liquid-lens",
    );
    let custom = |glass, card| material_view(true, 85, card, 3., Effect::Lens, Some(glass));
    let polished = super::Glass::default();
    let tinted = |accent, color| {
        scene.set_panes(gpu::Panes { theme_accent: accent, ..panes.clone() });
        custom(super::Glass { color, tint: 70, ..polished }, false)
    };
    let red_theme = ui.render(tinted([192, 50, 70], None), &theme);
    let blue_theme = ui.render(tinted([35, 60, 225], None), &theme);
    assert_ne!(&red_theme[center..center + 4], &blue_theme[center..center + 4]);
    let fixed = ui.render(tinted([35, 60, 225], Some([192, 50, 70])), &theme);
    assert_eq!(fixed, red_theme, "an explicit tint is independent of theme changes");
    scene.set_panes(gpu::Panes { theme_accent: config.widget_theme_accent(), ..panes.clone() });
    let mixed = |swap: bool| {
        let colored = |color| {
            Some((
                Some(super::Glass {
                    color: Some(color),
                    tint: 100,
                    ..polished
                }),
                55,
                0.03,
            ))
        };
        let mut finishes = vec![colored([220, 45, 60]), colored([35, 90, 225])];
        if swap {
            finishes.reverse();
        }
        scene.set_panes(gpu::Panes {
            rects: vec![[0.05, 0.2, 0.4, 0.6], [0.55, 0.2, 0.4, 0.6]],
            finishes,
            ..panes.clone()
        });
        custom(polished, false)
    };
    let first = ui.render(mixed(false), &theme);
    let second = ui.render(mixed(true), &theme);
    let pixel = |x| ((height / 2 * width + x) * 4) as usize;
    assert_eq!(
        &first[pixel(width / 4)..][..3],
        &second[pixel(width * 3 / 4)..][..3]
    );
    assert_ne!(
        &first[pixel(width / 4)..][..3],
        &first[pixel(width * 3 / 4)..][..3]
    );
    ui.capture(mixed(false), &theme, "linked-glass-finishes");

    // Smoked and polished share all numeric controls. A change in the
    // optical model alone must still ease through intermediate pixels.
    {
        use crate::widget_style::transition::{Look, enter};
        let mut cfg = config.clone();
        cfg.rain.enabled = true;
        cfg.rain.effect = Effect::Lens;
        cfg.rain.widget_glass = true;
        cfg.rain.refraction = 85;
        cfg.rain.glass = Some(polished.preset(super::GlassMode::Smoked));
        let smoked = Look::read(&cfg);
        cfg.rain.glass = Some(polished);
        let clear = Look::read(&cfg);
        scene.set_panes(gpu::Panes {
            owners: vec![(crate::drawer::Widget::Messages, height as f32)],
            theme_accent: cfg.widget_theme_accent(),
            ..panes.clone()
        });
        let middle = smoked.between(&clear, 0.5);
        let mut frames = Vec::new();
        for (frame, name) in [(&smoked, "smoked"), (&middle, "half"), (&clear, "polished")] {
            scene.set_transition(Some(frame));
            let _scope = enter(frame);
            let pixels = ui.render(custom(polished, false), &theme);
            assert_eq!(&pixels[..4], &dry[..4]);
            frames.push(pixels);
            ui.capture(custom(polished, true), &theme, &format!("glass-transition-{name}"));
        }
        let moving = frames[0].chunks_exact(4)
            .zip(frames[1].chunks_exact(4)).zip(frames[2].chunks_exact(4))
            .filter(|((a, mid), b)| a != mid && mid != b && a != b)
            .count();
        assert!(moving > 1_000, "only {moving} pixels changed gradually");
        scene.set_transition(None);
        let settled = ui.render(custom(polished, false), &theme);
        assert!(frames[2] == settled, "final frame must reproduce the normal glass");
        // The fourth channel is a lens weight, including intermediate frames.
        // Keep all numeric controls fixed to catch a switched integer mode.
        let prism = Glass { mode: GlassMode::Prism, ..polished };
        cfg.rain.glass = Some(prism);
        let end = Look::read(&cfg);
        let half = clear.between(&end, 0.5);
        assert_eq!(half.for_widget(crate::drawer::Widget::Messages).weights, [0., 0.5, 0., 0.5]);
        scene.set_transition(Some(&half));
        let mixed = ui.render(custom(prism, false), &theme);
        scene.set_transition(Some(&end));
        let last = ui.render(custom(prism, false), &theme);
        scene.set_transition(None);
        assert!(last == ui.render(custom(prism, false), &theme));
        assert!(mixed != settled && mixed != last);
    }
    scene.set_panes(panes.clone());
    let clear = ui.render(custom(polished, false), &theme);
    for variant in [
        super::Glass {
            blur: 16,
            ..polished
        },
        super::Glass {
            frost: 75,
            ..polished
        },
        super::Glass {
            tint: 80,
            color: Some([255, 0, 0]),
            ..polished
        },
        polished.preset(super::GlassMode::Smoked),
    ] {
        let adjusted = ui.render(custom(variant, false), &theme);
        let changed = adjusted
            .chunks_exact(4)
            .zip(clear.chunks_exact(4))
            .filter(|(a, b)| a != b)
            .count();
        assert!(changed > 1000, "{variant:?}: only {changed} changed pixels");
        assert_eq!(&adjusted[..4], &dry[..4]);
    }
    // With identical geometry, tint and blur, switching just the adaptive
    // mode still changes the face. Both passes share the same scene.
    let mode_only = |mode| custom(super::Glass { mode, ..polished }, false);
    let silk = ui.render(mode_only(GlassMode::FrostedSilk), &theme);
    let smoke = ui.render(mode_only(GlassMode::SmokedGlass), &theme);
    assert_ne!(&silk[center..center+3], &smoke[center..center+3]);
    assert_eq!(&silk[..4], &dry[..4]);
    assert_eq!(&smoke[..4], &dry[..4]);
    assert!(silk == ui.render(mode_only(GlassMode::FrostedSilk), &theme));
    for mode in super::GlassMode::ALL {
        ui.capture(
            custom(polished.preset(mode), true),
            &theme,
            &format!("widget-glass-{}", mode.title().to_lowercase()),
        );
    }
    scene.set_panes(panes);
    if std::env::var_os("HALCYON_WIDGET_GLASS_FRAMES").is_some() {
        for i in 0..48 {
            ui.capture(
                view(true, 95, true, 3. + i as f32 / 16., Effect::Rain),
                &theme,
                &format!("wet-{i:03}"),
            );
        }
    }
    scene.set_panes(Default::default());
    assert_eq!(
        ui.render(view(true, 95, false, 3., Effect::Rain), &theme),
        dry,
        "hidden widgets leave the wallpaper dry"
    );
}

#[test]
fn local_finish_preserves_weather_outside_the_music_pane() {
    if std::env::var_os("HALCYON_RAIN_GPU_TEST").is_none() {
        return;
    }
    use crate::drawer::Widget;
    use cosmic::iced::widget::Shader;
    let (width, height) = (256u32, 160u32);
    let pixels = image::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/looks/evening-wallpaper.jpg"
    ))
    .unwrap()
    .resize_to_fill(width, height, image::imageops::FilterType::Triangle)
    .to_rgba8();
    let scene = gpu::Scene::new(crate::desktop::wallpaper::media::Pixels {
        width,
        height,
        rgba: pixels.into_raw(),
    });
    let glass = Glass::default().preset(GlassMode::Frosted);
    scene.set_panes(gpu::Panes {
        rects: vec![[0.25, 0.25, 0.5, 0.5]],
        finishes: vec![Some((Some(glass), 60, 0.03))],
        local_mask: 1,
        ..Default::default()
    });
    let mut native =
        crate::native_test::Native::with_backend(Size::new(width as f32, height as f32), "wgpu");
    let theme = cosmic::Theme::dark();
    for effect in [Effect::Rain, Effect::Snow, Effect::Fog, Effect::Clouds] {
        let frame = |local| -> cosmic::Element<'_, ()> {
            let mut preferences = Preferences {
                enabled: true,
                effect,
                ..Default::default()
            };
            if local {
                preferences
                    .finishes
                    .local
                    .insert(Widget::Music, GlassMode::Frosted);
            }
            Shader::new(gpu::Program {
                scene: scene.clone(),
                preferences,
                running: false,
                fixed_time: Some(4.),
                fade: Default::default(),
            })
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        };
        let before = native.render(frame(false), &theme);
        let after = native.render(frame(true), &theme);
        let mut inside = 0;
        for (i, (a, b)) in before
            .chunks_exact(4)
            .zip(after.chunks_exact(4))
            .enumerate()
        {
            let (x, y) = (i as u32 % width, i as u32 / width);
            if (64..192).contains(&x) && (40..120).contains(&y) {
                inside += usize::from(a != b);
            } else {
                assert_eq!(a, b, "{effect:?} at ({x},{y})");
            }
        }
        assert!(
            inside > 2000,
            "{effect:?} should visibly frost the selected area: {inside}"
        );
    }
}

/// Regenerate the effect picker from the same shader as the live preview.
/// Capture at twice the typical display size with settings chosen to make
/// the effect legible even when the chooser is only 100 pixels wide.
#[test]
#[ignore = "maintainer capture of the bundled Weather effects examples"]
fn capture_weather_stills() {
    use cosmic::iced::widget::{Shader, Stack};
    use cosmic::widget::image as picture;
    let root = std::path::PathBuf::from(std::env::var_os("HALCYON_WEATHER_STILLS").unwrap());
    std::fs::create_dir_all(&root).unwrap();
    let (w, h) = (264, 112);
    let pixels = image::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/looks/evening-wallpaper.jpg"
    ))
    .unwrap()
    .resize_to_fill(w, h, image::imageops::FilterType::Lanczos3)
    .into_rgba8();
    let photo = picture::Handle::from_rgba(w, h, pixels.clone().into_raw());
    let scene = gpu::Scene::new(crate::desktop::wallpaper::media::Pixels {
        width: w,
        height: h,
        rgba: pixels.into_raw(),
    });
    let (w, h) = (w as f32, h as f32);
    let mut ui = crate::native_test::Native::with_backend(Size::new(w, h), "wgpu");
    for (name, effect) in [
        ("none", None),
        ("rain", Some(Effect::Rain)),
        ("snow", Some(Effect::Snow)),
        ("fog", Some(Effect::Fog)),
        ("clouds", Some(Effect::Clouds)),
        ("lens", Some(Effect::Lens)),
    ] {
        let mut view = Stack::<(), cosmic::Theme, cosmic::Renderer>::new()
            .push(picture(photo.clone()).width(w).height(h));
        if let Some(effect) = effect {
            let mut p = Preferences {
                enabled: true,
                effect,
                intensity: 94,
                trails: 85,
                size: 75,
                mist: 40,
                refraction: 90,
                ..Default::default()
            };
            p.snow.density = 90;
            p.snow.size = 76;
            p.snow.opacity = 96;
            p.fog.opacity = 86;
            p.fog.height = 75;
            p.clouds.coverage = 57;
            p.clouds.softness = 38;
            p.clouds.strength = 95;
            p.validate().unwrap();
            if effect == Effect::Lens {
                scene.set_panes(gpu::Panes {
                    rects: vec![[0.18, 0.12, 0.64, 0.76]],
                    radius: 0.19,
                    ..gpu::Panes::for_theme(&crate::config::Config::default())
                });
            }
            let shader = Shader::new(gpu::Program {
                scene: scene.clone(),
                preferences: p,
                running: false,
                fixed_time: Some(6.),
                fade: Default::default(),
            });
            view = view.push(shader.width(w).height(h));
        }
        let pixels = ui.render(view.width(w).height(h).into(), &cosmic::Theme::dark());
        let frame = image::RgbaImage::from_raw(w as u32, h as u32, pixels).unwrap();
        assert!(frame.pixels().all(|pixel| pixel[3] == 255));
        let file = std::fs::File::create(root.join(format!("effect-{name}.jpg"))).unwrap();
        image::codecs::jpeg::JpegEncoder::new_with_quality(file, 94)
            .encode_image(&image::DynamicImage::ImageRgba8(frame).into_rgb8())
            .unwrap();
    }
}

/// Regenerate the small Widget glass examples with the real pane renderer.
/// Set HALCYON_GLASS_STILLS to an output directory and run this ignored test.
/// The picker only draws these stills. One live shader stays on the large preview.
#[test]
#[ignore = "maintainer capture of the bundled Widget glass examples"]
fn capture_glass_stills() {
    use cosmic::iced::widget::{Shader, Stack};
    use cosmic::widget::{container, image as picture};
    let root = std::path::PathBuf::from(std::env::var_os("HALCYON_GLASS_STILLS").unwrap());
    std::fs::create_dir_all(&root).unwrap();
    let (w, h) = (216, 104);
    let pixels = image::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/wallpapers/halcyon-ridge.png"
    ))
    .unwrap()
    .resize_to_fill(w, h, image::imageops::FilterType::Lanczos3)
    .into_rgba8();
    let photo = picture::Handle::from_rgba(w, h, pixels.clone().into_raw());
    let scene = gpu::Scene::new(crate::desktop::wallpaper::media::Pixels {
        width: w,
        height: h,
        rgba: pixels.into_raw(),
    });
    let (w, h) = (w as f32, h as f32);
    let (cw, ch) = (154., 76.);
    let mut ui = crate::native_test::Native::with_backend(Size::new(w, h), "wgpu");
    let mut config = crate::config::Config::default();
    config.appearance.family = Some(crate::desktop_theme::Family::DarkGlass);
    config.appearance.opacity = 24;
    config.appearance.corner_radius = 19;
    config.rain.enabled = true;
    config.rain.effect = Effect::Lens;
    for mode in std::iter::once(None).chain(GlassMode::ALL.map(Some)) {
        config.rain.glass = mode.map(|m| Glass::default().preset(m));
        let _preview = crate::widget_style::for_glass_preview(config.rain.glass);
        scene.set_panes(gpu::Panes {
            rects: vec![[(w - cw) / (2. * w), (h - ch) / (2. * h), cw / w, ch / h]],
            radius: crate::widget_style::corner_radius(&config) / h,
            ..gpu::Panes::for_theme(&config)
        });
        let shader = Shader::new(gpu::Program {
            scene: scene.clone(),
            preferences: config.rain.clone(),
            running: false,
            fixed_time: Some(0.),
            fade: Default::default(),
        });
        let card = crate::tools::cards::frame::<()>(cosmic::widget::space().into(), &config, ch);
        let view = Stack::new()
            .push(picture(photo.clone()).width(w).height(h))
            .push(shader.width(w).height(h))
            .push(container(container(card).width(cw)).center_x(w).center_y(h))
            .width(w)
            .height(h);
        let pixels = ui.render(view.into(), &cosmic::Theme::dark());
        let frame = image::RgbaImage::from_raw(w as u32, h as u32, pixels).unwrap();
        assert!(frame.pixels().all(|pixel| pixel[3] == 255));
        let name = mode.map_or("Classic", GlassMode::title).to_lowercase().replace(' ', "-");
        let file = std::fs::File::create(root.join(format!("glass-{name}.jpg"))).unwrap();
        image::codecs::jpeg::JpegEncoder::new_with_quality(file, 94)
            .encode_image(&image::DynamicImage::ImageRgba8(frame).into_rgb8())
            .unwrap();
    }
}
