//! Private, non-interactive samples of the real widgets. Only the controls
//! around the desktop publish messages, and only Apply enters the planner.
use super::*;
use crate::desktop::profiles::themes::LookColor;
use crate::desktop_theme::{DEFAULT_TINT, Lighting};
use crate::drawer::Widget;
use crate::settings::profiles::trial::{Picture, Trial};
use crate::settings::view::profiles::{bundled_handle, card_at, comparison_image};
use cosmic::iced::{ContentFit, Point, widget::pin};
use cosmic::widget::image::Handle;

mod scene;
use scene::desktop;

#[derive(Clone, Copy)]
struct Photo {
    id: &'static str,
    name: &'static str,
    accent: [u8; 3],
    second: Option<[u8; 3]>,
    focus: [u8; 2],
}

// Measurements of the bundled thumbnails. Keep the first paint free of
// decoding and analysis. Apply always measures the planned wallpaper.
const PHOTOS: [Photo; 6] = [
    Photo {
        id: "eclipse",
        name: "Eclipse",
        accent: [140, 175, 255],
        second: None,
        focus: [64, 71],
    },
    Photo {
        id: "halcyon-night",
        name: "Night",
        accent: [155, 174, 238],
        second: Some([237, 146, 165]),
        focus: [45, 56],
    },
    Photo {
        id: "treeline",
        name: "Treeline",
        accent: [129, 194, 158],
        second: Some([212, 168, 117]),
        focus: [25, 22],
    },
    Photo {
        id: "sunwake",
        name: "Sunwake",
        accent: [247, 149, 81],
        second: Some([106, 193, 201]),
        focus: [45, 45],
    },
    Photo {
        id: "b-side",
        name: "B-Side",
        accent: [255, 137, 135],
        second: None,
        focus: [53, 19],
    },
    Photo {
        id: "lemon-coast",
        name: "Coast",
        accent: [124, 196, 152],
        second: Some([14, 193, 255]),
        focus: [48, 43],
    },
];

fn photo(id: &str) -> Option<Photo> {
    PHOTOS.into_iter().find(|image| image.id == id)
}

#[cfg(test)]
#[test]
fn comparison_pictures_match_the_wallpaper_worker() {
    use crate::desktop::wallpaper::{media, palette};
    use std::path::Path;
    let mut differences = Vec::new();
    for image in PHOTOS {
        assert!(comparison_image(image.id).is_some());
        assert!(bundled_handle(image.id).is_some());
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets/wallpapers")
            .join(format!("{}.jpg", image.id));
        let media::Preview::Ready(pixels) = media::thumbnail(&path) else {
            panic!("cannot open {}", image.id)
        };
        let s = palette::from_pixels(&pixels);
        let expected = (
            Some(image.accent),
            image.second,
            Some(image.focus),
            crate::desktop::wallpaper::bundled_light(image.id),
        );
        let observed = (
            s.accent,
            s.accents.get(1).copied(),
            s.focus,
            automatic::light(&s),
        );
        if expected != observed {
            differences.push((image.id, observed));
        }
    }
    assert!(
        differences.is_empty(),
        "picture measurements changed {differences:?}"
    );
}

fn choose(trial: Trial) -> Message {
    Message::CompareStyle(Some(trial))
}

fn original(settings: &Settings) -> Option<Handle> {
    settings
        .profiles
        .home_image()
        .or_else(|| settings.profiles.backdrop_image())
        .cloned()
}

fn picture(
    handle: Option<Handle>,
    width: f32,
    height: f32,
    radius: f32,
    fallback: Color,
) -> Element<'static, Message> {
    match handle {
        Some(image) => container(
            cosmic::widget::image(image)
                .width(width)
                .height(height)
                .content_fit(ContentFit::Cover)
                .border_radius(radius),
        )
        .width(width)
        .height(height)
        .clip(true)
        .into(),
        None => fill(
            cosmic::widget::space().into(),
            fallback,
            Color::TRANSPARENT,
            0.,
            radius,
        )
        .width(width)
        .height(height)
        .into(),
    }
}

impl Settings {
    pub(super) fn photo_specimen(
        &self,
        family: Family,
        look: &Look,
        width: f32,
    ) -> Option<Element<'static, Message>> {
        let image = family.picture()?;
        let c = self.trial_config(Trial {
            color: if look.auto {
                LookColor::Wallpaper
            } else {
                self.look_accent(look, family)
                    .map_or(LookColor::Style, LookColor::Fixed)
            },
            reset_cards: true,
            ..Trial::new(family, self.appearance_draft.widget_tint)
        });
        Some(desktop(&c, Some(bundled_handle(image)?), width))
    }
    fn trial_config(&self, trial: Trial) -> Config {
        let mut c = Config::default();
        let family = trial.family;
        let a = &mut c.appearance;
        a.family = Some(family);
        (a.opacity, a.corner_radius, a.border_opacity) = family.geometry();
        if !trial.reset_cards {
            themes::CardEdits::from(self.config.appearance).preview(a);
        }
        a.contrast_assist = self.config.appearance.contrast_assist;
        a.widget_tint = trial.tint;
        a.wallpaper_colors = trial.color == LookColor::Wallpaper;
        let image = trial.photo().and_then(photo);
        let suggestion = self.profiles.suggestion();
        a.wallpaper_light = image.map_or_else(
            || suggestion.map_or(self.config.appearance.wallpaper_light, automatic::light),
            |image| crate::desktop::wallpaper::bundled_light(image.id),
        );
        a.accent = match trial.color {
            LookColor::Wallpaper => image
                .map(|p| p.accent)
                .or_else(|| suggestion.and_then(|s| automatic::recommended_for(s, Some(family)))),
            LookColor::Style => None,
            LookColor::Fixed(rgb) => Some(rgb),
        };
        c.wallpaper_lighting = image
            .map(|p| Lighting {
                stamp: 0,
                accent: Some(p.accent),
                second: p.second,
                focus: Some(p.focus),
            })
            .or_else(|| suggestion.map(|s| s.lighting(0)));
        // A sample has no accounts, personal events, or live processes.
        c.location = Some(crate::config::Location {
            name: "Zagreb".into(),
            latitude: 45.8,
            longitude: 16.,
            timezone: None,
        });
        c
    }

    pub(super) fn compare_button(&self, look: &Look) -> Element<'_, Message> {
        let family = look
            .family
            .filter(|f| f.picture().is_some())
            .unwrap_or(Family::Orbit);
        button::suggested("Compare styles")
            .id("compare-styles".into())
            .on_press(choose(Trial::new(
                family,
                self.appearance_draft.widget_tint,
            )))
            .into()
    }

    fn trial_choices(&self, trial: Trial, width: f32) -> Element<'_, Message> {
        let selected = self.settings_accent();
        let columns = if width >= 840. {
            10
        } else if width >= 455. {
            5
        } else {
            3
        };
        // The last slot opens the rest of the catalog. Keep the nine new
        // choices at the same positions as the selection changes.
        let menu = if columns == 10 {
            (width * 0.16).clamp(124., 150.)
        } else {
            ((width + 6.) / columns as f32 - 6.).floor().max(114.)
        };
        let tile = ((width - menu) / (columns as f32 - 1.) - 6.).floor();
        let mut choices: Vec<Element<'_, Message>> = Family::FEATURED
            .into_iter()
            .map(|family| {
                let active = trial.family == family;
                let name = if family == Family::Folio && tile < 76. {
                    "Folio"
                } else {
                    family.title()
                };
                button::custom(container(text::body(name).size(13.)).center_x(Length::Fill))
                    .id(cosmic::widget::Id::new(format!("compare-{}", family.id())))
                    .name(family.title())
                    .class(nav_style(active, selected))
                    .selected(active)
                    .width(tile)
                    .padding([8, 2])
                    .on_press(choose(Trial { family, ..trial }))
                    .into()
            })
            .collect();
        let others: Vec<_> = Family::ALL
            .into_iter()
            .filter(|f| f.picture().is_none())
            .collect();
        let names = others.iter().map(|f| f.title()).collect::<Vec<_>>();
        let current = others.iter().position(|f| *f == trial.family);
        let dropdown = cosmic::widget::dropdown(names, current, move |index| {
            choose(Trial {
                family: others[index],
                ..trial
            })
        })
        .id("compare-more-styles".into())
        .width(menu)
        .text_size(13.)
        .placeholder("More styles");
        choices.push(dropdown.into());
        row::with_children(choices)
            .align_y(Alignment::Center)
            .spacing(6)
            .wrap()
            .vertical_spacing(5)
            .into()
    }

    fn trial_photos(&self, trial: Trial, width: f32, beside: bool) -> Element<'_, Message> {
        let columns = if beside {
            2
        } else if width >= 566. {
            7
        } else {
            4
        };
        let tile = ((width - 8. * (columns - 1) as f32) / columns as f32).floor();
        let image_height = ((tile - 8.) * 0.53).clamp(34., 72.);
        let photos = std::iter::once(("Current", "current", Picture::Current, original(self)))
            .chain(PHOTOS.map(|p| (p.name, p.id, Picture::Bundled(p.id), bundled_handle(p.id))));
        let choices = photos.map(|(name, id, choice, handle)| {
            let selected = trial.photo().unwrap_or("current") == id;
            let wide = beside && choice == Picture::Current;
            let image = picture(
                handle,
                (tile - 8.).max(12.),
                image_height,
                6.,
                self.config.palette().background,
            );
            let caption = text::body(name).size(12.);
            let content: Element<'_, Message> = if wide {
                row::with_children(vec![image, caption.into()])
                    .align_y(Alignment::Center)
                    .spacing(12)
                    .into()
            } else {
                column::with_children(vec![image, caption.into()])
                    .align_x(Alignment::Center)
                    .spacing(4)
                    .into()
            };
            button::custom(content)
                .id(cosmic::widget::Id::new(format!("compare-picture-{id}")))
                .name(name)
                .class(tile_style(selected, self.settings_accent()))
                .selected(selected)
                .width(if wide { width } else { tile })
                .padding(4)
                .on_press(choose(Trial {
                    picture: choice,
                    ..trial
                }))
                .into()
        });
        row::with_children(choices.collect::<Vec<_>>())
            .width(width)
            .spacing(8)
            .wrap()
            .vertical_spacing(6)
            .into()
    }

    pub(super) fn compare_styles(&self, trial: Trial) -> Element<'_, Message> {
        let width = (self.content_width() - 2.).max(280.);
        let photo = trial.photo().and_then(photo);
        let name = photo.map_or("current wallpaper", |p| p.name);
        let title = format!("{} · {name}", trial.family.title());
        let wallpaper = photo
            .and_then(|p| comparison_image(p.id))
            .or_else(|| original(self));
        let config = self.trial_config(trial);
        let card_edits = themes::CardEdits::from(self.config.appearance).any();
        let overlay = self.config.materials.widgets().is_some()
            || self.config.appearance.contrast_assist
            || !self.config.rain.finishes.local.is_empty()
            || self.config.clock.face.is_some()
            || self.config.clock.surface.is_some()
            || self.config.widget_font.is_some()
            || self.config.clock_font.is_some()
            || crate::widget_style::selected_glass(&self.config).is_some();
        let accent = self.settings_accent();
        let mut colors = vec![
            (
                "Wallpaper".to_owned(),
                trial.color == LookColor::Wallpaper,
                Some(choose(Trial {
                    color: LookColor::Wallpaper,
                    ..trial
                })),
            ),
            (
                "Style".to_owned(),
                trial.color == LookColor::Style,
                Some(choose(Trial {
                    color: LookColor::Style,
                    ..trial
                })),
            ),
        ];
        if let Some(rgb) = self.config.appearance.accent {
            let fixed = LookColor::Fixed(rgb);
            colors.push((
                "My accent".to_owned(),
                trial.color == fixed,
                Some(choose(Trial {
                    color: fixed,
                    ..trial
                })),
            ));
        }
        let action = if photo.is_some() {
            "Apply style and picture"
        } else {
            "Apply style"
        };
        let enabled = !self.native_busy && !self.profiles.busy() && self.profiles.writable();
        let apply = button::suggested(action)
            .id("compare-apply".into())
            .on_press_maybe(enabled.then_some(edit(Edit::UseTrial(trial))));
        let actions = row::with_children(vec![
            button::text("Close")
                .id("compare-close".into())
                .on_press(Message::CompareStyle(None))
                .into(),
            apply.into(),
        ])
        .align_y(Alignment::Center)
        .spacing(8);
        let subtitle = if photo.is_some() {
            "Sample widgets. Your layout stays in place."
        } else {
            "Sample widgets. Keep your wallpaper and layout."
        };
        let heading = heading("Compare styles", subtitle);
        let header = if width < 590. {
            column::with_children(vec![heading, actions.into()])
                .spacing(6)
                .into()
        } else {
            split(heading, actions.into())
        };
        let tint = row::with_children(vec![
            label("Tint", 14., FG),
            container(
                slider(0u16..=100, u16::from(trial.tint), move |v| {
                    choose(Trial {
                        tint: v as u8,
                        ..trial
                    })
                })
                .name("Widget tint")
                .step(1u16)
                .width(Length::Fill),
            )
            .width((width * 0.24).clamp(90., 254.))
            .id(cosmic::widget::Id::new("compare-tint"))
            .into(),
            container(label(format!("{}%", trial.tint), 13., accent))
                .width(39.)
                .into(),
            button::icon(icon::from_name("edit-undo-symbolic").size(15))
                .name("Reset tint to 65%")
                .on_press_maybe((trial.tint != DEFAULT_TINT).then_some(choose(Trial {
                    tint: DEFAULT_TINT,
                    ..trial
                })))
                .into(),
        ])
        .align_y(Alignment::Center)
        .spacing(7);
        // Put both choices next to the picture name. A thumbnail below
        // pins a specific picture while switching between styles.
        let mut choices = vec![("My wallpaper", "compare-current", Picture::Current)];
        if trial.family.picture().is_some() {
            choices.push(("Suggested", "compare-paired", Picture::Paired));
        }
        let paired = row::with_children(
            choices
                .into_iter()
                .map(|(name, id, picture)| {
                    let active = trial.picture == picture
                        || (picture == Picture::Current && trial.photo().is_none());
                    button::custom(text::body(name).size(13.))
                        .id(cosmic::widget::Id::new(id))
                        .name(name)
                        .class(nav_style(active, accent))
                        .selected(active)
                        .padding([6, 9])
                        .on_press(choose(Trial { picture, ..trial }))
                        .into()
                })
                .collect::<Vec<_>>(),
        )
        .spacing(4);
        let tools = if width >= 695. {
            split(
                label(title, 15., FG),
                row::with_children(vec![tint.into(), paired.into()])
                    .align_y(Alignment::Center)
                    .spacing(18)
                    .into(),
            )
        } else {
            column::with_children(vec![
                split(label(title, 15., FG), paired.into()),
                tint.into(),
            ])
            .spacing(6)
            .into()
        };
        let mut items = vec![header, self.trial_choices(trial, width)];
        if card_edits {
            let choices = [
                (false, "Keep mine", "compare-card-custom"),
                (true, "Style defaults", "compare-card-defaults"),
            ]
            .map(|(reset_cards, name, id)| {
                let active = reset_cards == trial.reset_cards;
                button::custom(text::body(name).size(13.))
                    .name(name)
                    .id(cosmic::widget::Id::new(id))
                    .class(nav_style(active, accent))
                    .selected(active)
                    .padding([6, 12])
                    .on_press(choose(Trial {
                        reset_cards,
                        ..trial
                    }))
                    .into()
            });
            items.push(split(
                detail(
                    "Card settings",
                    "Background, opacity, corners and outline. Your layout stays in place.",
                ),
                row::with_children(Vec::from(choices))
                    .align_y(Alignment::Center)
                    .spacing(6)
                    .into(),
            ));
        }
        items.push(tools);
        // In a short window a full-width picture pushes the dock and all
        // the alternatives below the fold. Keep the entire scene visible
        // alongside the pictures, with room for the current picture on top.
        let chrome = if card_edits { 385. } else { 342. };
        if width >= 650. && self.window.height < width * 9. / 16. + chrome {
            let rail = (width * 0.255).round().clamp(162., 210.);
            let gap = 12.;
            items.push(
                row::with_children(vec![
                    desktop(&config, wallpaper, width - rail - gap),
                    self.trial_photos(trial, rail, true),
                ])
                .align_y(Alignment::Center)
                .spacing(gap)
                .into(),
            );
        } else {
            items.push(desktop(&config, wallpaper, width));
            items.push(self.trial_photos(trial, width, false));
        }
        items.push(split(
            detail("Accent", "Wallpaper follows picture changes"),
            choice_row(segmented(colors, accent)),
        ));
        if self.config.appearance.style_bars {
            items.push(switch(
                "Match dock and panel shape",
                "Use this style’s corners, padding and spacing",
                trial.shape_bars,
                move |shape_bars| {
                    choose(Trial {
                        shape_bars,
                        ..trial
                    })
                },
            ));
        } else {
            items.push(label(
                "Your dock and panel are set to keep their current style.",
                12.,
                MUTED,
            ));
        }
        if overlay {
            items.push(label(
                "Your custom widget finishes, fonts and readability settings still take priority.",
                12.,
                MUTED,
            ));
        }
        column::with_children(items).spacing(10).into()
    }
}
