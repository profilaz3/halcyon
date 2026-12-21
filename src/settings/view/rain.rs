//! Wallpaper and effects share one local preview and Apply action.
use super::*;
use crate::rain::weather::{self, Source};
use crate::rain::{Effect, FogColor, Mode, Preferences, Quality};
use crate::settings::rain::Edit;
fn edit(e: Edit) -> Message {
    Message::Rain(e)
}
/// The shared glass inspector and Weather effects edit the same preference.
pub(super) fn power_switch(prefs: &Preferences) -> Element<'static, Message> {
    let next = prefs.clone();
    field(
        Some("Pause glass and weather effects on battery".into()),
        Some(prefs.pause_on_battery),
        detail_state(crate::rain::BATTERY_LABEL, "Glass and weather effects"),
        container(toggler(prefs.pause_on_battery).on_toggle(move |pause| {
            let mut next = next.clone();
            next.pause_on_battery = pause;
            edit(Edit::Set(next))
        }))
        .id(crate::settings::navigation::EFFECT_POWER.anchor())
        .into(),
    )
}

impl Settings {
    /// What the desktop shows for `p`, the same way it decides: the Weather
    /// widget's cached reading while Match the weather is on.
    pub(in crate::settings) fn effect_scene(&self, p: &Preferences) -> weather::Scene {
        let reading = (self.config.data_visible(Widget::Weather))
            .then_some(self.rain.weather.as_ref())
            .flatten();
        weather::resolve(
            p,
            reading,
            chrono::Local::now(),
            weather::cutoff(self.config.refresh_intervals.duration(Widget::Weather)),
        )
    }
    /// Match the weather's state line: what the weather shows now, or why
    /// Moving effect (or nothing) plays instead.
    fn weather_state(&self, p: &Preferences, scene: &weather::Scene) -> String {
        if !p.weather {
            return "Rain, snow, fog and cloud shadows follow the Weather widget".into();
        }
        match scene.source {
            Source::Weather { code, play } => {
                let sky = crate::data::weather_description(code);
                let Some((effect, level)) = play else {
                    return format!("{sky}: no effect");
                };
                // The slider the weather turns down, named as on screen.
                let setting = match effect {
                    Effect::Rain | Effect::Snow => "density",
                    Effect::Fog => "opacity",
                    Effect::Clouds => "coverage",
                    Effect::Lens => "refraction",
                };
                let name = effect.title().to_lowercase();
                match p.weather_strength.percent(level) {
                    100 => format!("{sky}: {name} at your full {setting}"),
                    percent => format!("{sky}: {name} at {percent}% of your {setting}"),
                }
            }
            // No reading can arrive: the Weather widget has no city.
            Source::NoReading if self.config.location.is_none() => {
                "The Weather widget needs a city first".into()
            }
            Source::NoReading if !self.config.data_visible(Widget::Weather) => {
                "Turn on the Weather widget to use this".into()
            }
            // Name what shows meanwhile: Moving effect may be None.
            Source::NoReading | Source::Stale | Source::Unknown(_) => {
                let shows = if p.enabled {
                    format!("Your Moving effect ({}) shows", p.effect.title())
                } else {
                    "No effect shows".into()
                };
                match scene.source {
                    Source::NoReading => format!("No weather reading yet. {shows} until one arrives."),
                    Source::Stale => format!("Weather is out of date. {shows} until it updates."),
                    _ => format!("This weather isn’t recognized. {shows} instead."),
                }
            }
            Source::Manual => String::new(),
        }
    }
    /// Which effect's controls show: while Match the weather is on, the one
    /// picked under Adjust, else the weather's effect while it plays one
    /// (its strength is a share of these), otherwise Moving effect.
    fn adjusting(&self, p: &Preferences, scene: &weather::Scene) -> Effect {
        let playing =
            (scene.from_weather() && scene.preferences.enabled).then_some(scene.preferences.effect);
        match self.rain.adjust {
            Some(effect) if p.weather => effect,
            _ => playing.unwrap_or(p.effect),
        }
    }
    pub(super) fn rain_controls(&self) -> Element<'_, Message> {
        let p = self.wallpaper.effect().unwrap_or(&self.config.rain);
        let scene = self.effect_scene(p);
        let effect = self.adjusting(p, &scene);
        const EFFECTS: &[Effect] = &[
            Effect::Rain,
            Effect::Snow,
            Effect::Fog,
            Effect::Clouds,
            Effect::Lens,
        ];
        let selected = p.enabled.then_some(p.effect);
        let height = if self.window.height < 700. { 46. } else { 68. };
        let option = |choice: Option<Effect>, id| {
            choices::tile(
                choice.map_or("None", Effect::title),
                id,
                choice == selected,
                Some(edit(Edit::ChooseEffect(choice))),
                gallery::effect_scene(choice, height),
                Length::Fill,
            )
        };
        let title = if p.weather {
            detail_state(
                "Moving effect",
                "Used when there’s no current weather reading",
            )
        } else {
            detail(
                "Moving effect",
                if selected == Some(Effect::Lens) {
                    "Curved glass bends the wallpaper at the edges of translucent widgets."
                } else {
                    "Plays behind windows and widgets. Choose None to turn it off."
                },
            )
        };
        let choices = column::with_children(vec![
            title,
            row::with_children(vec![
                option(None, "weather-effect-none"),
                option(Some(Effect::Rain), "weather-effect-rain"),
                option(Some(Effect::Snow), "weather-effect-snow"),
            ])
            .spacing(6)
            .into(),
            row::with_children(vec![
                option(Some(Effect::Fog), "weather-effect-fog"),
                option(Some(Effect::Clouds), "weather-effect-clouds"),
                option(Some(Effect::Lens), "weather-effect-lens"),
            ])
            .spacing(6)
            .into(),
        ])
        .spacing(6);
        let mut rows = Vec::new();
        let next = p.clone();
        rows.push(split(
            detail_state("Match the weather", self.weather_state(p, &scene)),
            container(toggler(p.weather).on_toggle(move |on| {
                let mut p = next.clone();
                p.weather = on;
                edit(Edit::Set(p))
            }))
            .id(cosmic::widget::Id::new("rain-weather"))
            .into(),
        ));
        if effect == Effect::Rain || (!p.enabled && !p.weather) {
            let next = p.clone();
            rows.push(split(
                detail(
                    "Rain on widget glass",
                    "Show droplets only on translucent widgets. The wallpaper stays dry.",
                ),
                toggler(p.widget_glass)
                    .on_toggle(move |on| {
                        let mut p = next.clone();
                        p.widget_glass = on;
                        if on && !p.enabled && !p.weather {
                            p.enabled = true;
                            p.effect = Effect::Rain;
                        }
                        edit(Edit::Set(p))
                    })
                    .into(),
            ));
        }
        if p.weather && self.config.location.is_none() {
            // The Weather page's city search, shown and focused.
            rows.push(
                button::standard("Choose a city")
                    .id(cosmic::widget::Id::new("rain-weather-city"))
                    .on_press(Message::SearchResult(
                        crate::settings::navigation::city_hit(),
                    ))
                    .into(),
            );
        }
        if p.weather {
            let strength = segmented(
                weather::Strength::ALL
                    .into_iter()
                    .map(|strength| {
                        let mut next = p.clone();
                        next.weather_strength = strength;
                        (
                            strength.title().into(),
                            p.weather_strength == strength,
                            Some(edit(Edit::Set(next))),
                        )
                    })
                    .collect(),
                self.settings_accent(),
            );
            rows.push(
                container(
                    column::with_children(vec![label("Weather strength", 14., FG), strength])
                        .spacing(8),
                )
                .id(cosmic::widget::Id::new("rain-weather-strength"))
                .into(),
            );
        }
        if self.wallpaper.effect_conflict() {
            rows.push(label(
                "Effects changed elsewhere. Choose which version to keep.",
                12.,
                desktop::ERROR,
            ));
            rows.push(
                cosmic::widget::flex_row(vec![
                    button::text("Use current")
                        .on_press(Message::Wallpaper(
                            crate::settings::wallpaper::Message::ResolveEffect(false),
                        ))
                        .into(),
                    button::text("Keep my preview")
                        .on_press(Message::Wallpaper(
                            crate::settings::wallpaper::Message::ResolveEffect(true),
                        ))
                        .into(),
                ])
                .spacing(6)
                .into(),
            );
        }
        if p.weather {
            // Picks which effect's controls show. It never changes what
            // plays on the desktop or Moving effect.
            let adjust = segmented(
                EFFECTS
                    .iter()
                    .filter(|e| **e != Effect::Lens)
                    .map(|&choice| {
                        (
                            choice.title().into(),
                            effect == choice,
                            Some(edit(Edit::Adjust(choice))),
                        )
                    })
                    .collect(),
                self.settings_accent(),
            );
            rows.push(
                column::with_children(vec![label("Adjust", 14., FG), adjust])
                    .spacing(8)
                    .into(),
            );
        }
        // Match the weather on: the weather's effect, or the one picked
        // under Adjust, always has controls.
        if p.enabled || p.weather || self.rain.preview {
            if effect == Effect::Lens {
                rows.push(group_row_state(
                    "Widget glass",
                    p.glass
                        .map_or("Classic".to_string(), |g| g.mode.title().to_string()),
                    button::text("Edit glass")
                        .on_press(Message::SearchResult(
                            crate::settings::navigation::WIDGET_GLASS,
                        ))
                        .into(),
                ));
            }
            if effect == Effect::Rain {
                let style_help=self.help("rain-style-help","Droplet motion","Flowing creates steady streams. With Merging, drops join together and leave trails.");
                let style_choices = segmented(
                    [(Mode::Procedural, "Flowing"), (Mode::Hybrid, "Merging")]
                        .into_iter()
                        .map(|(mode, title)| {
                            let mut next = p.clone();
                            next.mode = mode;
                            (title.into(), p.mode == mode, Some(edit(Edit::Set(next))))
                        })
                        .collect(),
                    self.settings_accent(),
                );
                rows.push(
                    column::with_children(vec![style_help, style_choices])
                        .spacing(8)
                        .into(),
                );
            }
            let mut adjustments = Vec::new();
            let controls = match effect {
                Effect::Lens => vec![("refraction", "Refraction", p.refraction)],
                Effect::Rain => vec![
                    ("intensity", "Density", p.intensity),
                    ("trails", "Trails", p.trails),
                    ("size", "Drop size", p.size),
                    ("speed", "Speed", p.speed),
                    ("mist", "Mist", p.mist),
                    ("refraction", "Refraction", p.refraction),
                ],
                Effect::Snow => vec![
                    ("intensity", "Density", p.snow.density),
                    ("size", "Flake size", p.snow.size),
                    ("speed", "Speed", p.snow.speed),
                    ("opacity", "Opacity", p.snow.opacity),
                ],
                Effect::Fog => vec![
                    ("opacity", "Opacity", p.fog.opacity),
                    ("height", "Height", p.fog.height),
                    ("speed", "Speed", p.fog.speed),
                ],
                Effect::Clouds => vec![
                    ("intensity", "Coverage", p.clouds.coverage),
                    ("opacity", "Shadow strength", p.clouds.strength),
                    ("softness", "Softness", p.clouds.softness),
                    ("speed", "Speed", p.clouds.speed),
                ],
            };
            for (key, title, value) in controls {
                let next = p.clone();
                let control = column::with_children(vec![
                    split(
                        if key == "trails" {
                            self.help(
                                "rain-trails-help",
                                title,
                                "Lower values leave fewer trails. Set to 0% to remove them.",
                            )
                        } else {
                            label(title, 13., FG)
                        },
                        label(
                            if key == "trails" && value == 0 {
                                "Off".into()
                            } else {
                                format!("{value}%")
                            },
                            12.,
                            MUTED,
                        ),
                    ),
                    container(
                        slider(0..=100, value, move |value| {
                            let mut p = next.clone();
                            match effect {
                                Effect::Rain => match key {
                                    "intensity" => p.intensity = value,
                                    "trails" => p.trails = value,
                                    "size" => p.size = value,
                                    "speed" => p.speed = value,
                                    "mist" => p.mist = value,
                                    _ => p.refraction = value,
                                },
                                Effect::Lens => p.refraction = value,
                                Effect::Snow => match key {
                                    "intensity" => p.snow.density = value,
                                    "size" => p.snow.size = value,
                                    "speed" => p.snow.speed = value,
                                    _ => p.snow.opacity = value,
                                },
                                Effect::Fog => match key {
                                    "opacity" => p.fog.opacity = value,
                                    "height" => p.fog.height = value,
                                    _ => p.fog.speed = value,
                                },
                                Effect::Clouds => match key {
                                    "intensity" => p.clouds.coverage = value,
                                    "opacity" => p.clouds.strength = value,
                                    "softness" => p.clouds.softness = value,
                                    _ => p.clouds.speed = value,
                                },
                            }
                            edit(Edit::Draft(p))
                        })
                        .on_release(edit(Edit::Commit))
                        .width(Length::Fill)
                        .apply(|v| completed_slider(v.into(), edit(Edit::Commit))),
                    )
                    .id(cosmic::widget::Id::new(format!("rain-{key}")))
                    .into(),
                ])
                .spacing(5)
                .into();
                if effect == Effect::Lens
                    || matches!(key, "intensity" | "trails" | "opacity" | "height")
                    || (effect == Effect::Snow && key == "size")
                {
                    rows.push(control);
                } else {
                    adjustments.push(control);
                }
            }
            if effect == Effect::Fog {
                rows.push(self.help(
                    "fog-color-help",
                    "Color",
                    "Tint the fog without changing your wallpaper.",
                ));
                rows.push(segmented(
                    [
                        (FogColor::Neutral, "Neutral"),
                        (FogColor::Cool, "Cool"),
                        (FogColor::Warm, "Warm"),
                    ]
                    .into_iter()
                    .map(|(color, title)| {
                        let mut next = p.clone();
                        next.fog.color = color;
                        (
                            title.into(),
                            p.fog.color == color,
                            Some(edit(Edit::Set(next))),
                        )
                    })
                    .collect(),
                    self.settings_accent(),
                ));
            }
            if effect != Effect::Lens {
                let wind = match effect {
                    Effect::Lens => unreachable!(),
                    Effect::Rain => p.wind,
                    Effect::Snow => p.snow.wind,
                    Effect::Fog => p.fog.wind,
                    Effect::Clouds => p.clouds.wind,
                };
                let next = p.clone();
                adjustments.push(
                    column::with_children(vec![
                        split(
                            label("Wind", 13., FG),
                            label(
                                if wind == 0 {
                                    "Still".into()
                                } else {
                                    format!(
                                        "{} {}%",
                                        if wind < 0 { "←" } else { "→" },
                                        wind.unsigned_abs()
                                    )
                                },
                                12.,
                                MUTED,
                            ),
                        ),
                        slider(-100..=100, i16::from(wind), move |value| {
                            let mut p = next.clone();
                            match effect {
                                Effect::Rain => p.wind = value as i8,
                                Effect::Snow => p.snow.wind = value as i8,
                                Effect::Lens => unreachable!(),
                                Effect::Fog => p.fog.wind = value as i8,
                                Effect::Clouds => p.clouds.wind = value as i8,
                            }
                            edit(Edit::Draft(p))
                        })
                        .on_release(edit(Edit::Commit))
                        .width(Length::Fill)
                        .apply(|v| completed_slider(v.into(), edit(Edit::Commit))),
                    ])
                    .spacing(5)
                    .into(),
                );
                adjustments.push(self.help("rain-quality-help","Rendering","Eco renders at lower detail. Balanced is sharper at the same 30 fps. Smooth runs at 60 fps. All pause on lock, sleep or Reduce motion. Set speed to 0% to freeze snow, fog or clouds."));
                adjustments.push(segmented(
                    [
                        (Quality::Eco, "Eco"),
                        (Quality::Balanced, "Balanced"),
                        (Quality::Smooth, "Smooth"),
                    ]
                    .into_iter()
                    .map(|(quality, title)| {
                        let mut next = p.clone();
                        next.quality = quality;
                        (
                            title.into(),
                            p.quality == quality,
                            Some(edit(Edit::Set(next))),
                        )
                    })
                    .collect(),
                    self.settings_accent(),
                ));
            }
            rows.push(self.disclosure(
                "rain-adjust",
                if effect == Effect::Rain {
                    "Adjust rain"
                } else {
                    "Adjust effect"
                },
                column::with_children(adjustments).spacing(14).into(),
            ));
        }
        rows.push(self.edge_pin_row(
            crate::config::edge_menu::Item::action(crate::config::edge_menu::Action::WeatherEffect),
            "effects-pin-edge".into(),
        ));
        container(column::with_children(vec![choices.into(), group(None, rows)]).spacing(12))
            .id(cosmic::widget::Id::new("rain-controls"))
            .into()
    }
    /// A still preview should explain itself next to the image, even when
    /// the adjustment controls extend past the bottom of the page.
    pub(super) fn effect_paused(&self) -> Option<&'static str> {
        let shown = self.previewed();
        let state = self.rain.lifecycle;
        if !shown.enabled && !self.rain.preview {
            None
        } else if self.system_reduce_motion && shown.effect != Effect::Lens {
            Some("Paused while Reduce motion is on")
        } else if !self.config.material_motion && shown.effect != Effect::Lens {
            Some("Paused because Liquid motion is off")
        } else if !state.ready {
            Some("Waiting for the desktop session")
        } else if shown.pause_on_battery && state.on_battery {
            Some("Paused on battery")
        } else {
            None
        }
    }

    /// What the preview plays: what the desktop shows, weather included.
    /// While Match the weather is on and the effect picked under Adjust
    /// isn't the one playing, that effect at its own settings instead: how
    /// heavy weather plays it at every Weather strength.
    pub(in crate::settings) fn previewed(&self) -> Preferences {
        let manual = self.wallpaper.effect().unwrap_or(&self.config.rain);
        let scene = self.effect_scene(manual);
        let effect = self.adjusting(manual, &scene);
        if manual.weather && !(scene.preferences.enabled && scene.preferences.effect == effect) {
            Preferences {
                enabled: true,
                effect,
                ..manual.clone()
            }
        } else {
            scene.preferences
        }
    }
    pub(super) fn rain_preview(
        &self,
        height: f32,
        handle: Option<&cosmic::widget::image::Handle>,
    ) -> Option<Element<'_, Message>> {
        let shown = self.previewed();
        let p = &shown;
        if !p.enabled && !self.rain.preview {
            self.rain.release_image();
            return None;
        }
        let mut active = p.clone();
        active.enabled = true;
        let motion = self.config.material_motion && !self.system_reduce_motion;
        if !active.active(motion, self.rain.lifecycle) {
            self.rain.release_image();
            return None;
        }
        let scene = self.rain.scene(handle?)?;
        if p.confined_to_widgets() {
            scene.set_panes(crate::rain::gpu::Panes {
                rects: vec![[0.18, 0.22, 0.64, 0.56]],
                radius: p
                    .glass
                    .and_then(|g| g.radius)
                    .filter(|_| p.effect == Effect::Lens)
                    .map_or(0.06, |r| f32::from(r) / height),
                ..crate::rain::gpu::Panes::for_theme(&self.config)
            });
        }
        Some(crate::rain::visibility::visible(
            cosmic::iced::widget::Shader::new(crate::rain::gpu::Program {
                scene,
                preferences: p.clone(),
                running: motion,
                fixed_time: None,
                fade: Default::default(),
            })
            .width(Length::Fill)
            .height(height)
            .into(),
        ))
    }
}
