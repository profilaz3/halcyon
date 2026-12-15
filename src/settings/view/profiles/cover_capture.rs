//! Capture the native UI for the shipped starter theme covers. Run the ignored test with
//! HALCYON_COVER_DIR pointing at a scratch directory, then copy the reviewed JPEGs.
use super::*;
use crate::{
    desktop::{
        applets::AppletCatalog,
        panels::{PanelKind, STOCK_APP_LIST},
        profiles::{Applets, STARTER_THEMES, preset},
    },
    layout_state::{Snapshot, WidgetGeometry},
    native_test::Native,
    settings::profiles::signature::Arrangement,
};
use chrono::TimeZone;
use cosmic::iced::Size;
use std::{fs::File, path::PathBuf};

const SCREEN: [f32; 2] = [640., 360.];

fn composition(id: &str) -> Element<'static, Message> {
    let preset = preset(id).unwrap();
    let mut config = preset_config(&Config::default(), &preset);
    // Reuse the applied geometry at laptop scale. The original single-card
    // covers retain their close-up framing.
    let arrangement = Arrangement::for_theme(id);
    let (cards, scale) = if let Some(layout) = arrangement {
        let scale = SCREEN[0] / 1440.;
        let work = [1440., 700.];
        let mut example = preset.clone();
        example.profile.widget_layout = layout.layout(work);
        layout.align_clock(&mut example.profile, true);
        config = preset_config(&Config::default(), &example);
        let cards = layout
            .placements(work)
            .unwrap()
            .into_iter()
            .map(|(widget, [x, y], [w, h])| {
                (
                    widget,
                    [x * scale, (y + 44.) * scale],
                    [w * scale, h * scale],
                )
            })
            .collect();
        (cards, scale)
    } else {
        let (widget, position, size) = match id {
            "blue-orbit" => (Widget::Music, [35., 118.], [317., 118.]),
            "rose-silk" => (Widget::Calendar, [71., 93.], [250., 151.]),
            "inkstone" => (Widget::Clock, [54., 119.], [230., 117.]),
            "lemon-coast" => (Widget::Weather, [24., 59.], [326., 160.]),
            "racing-orange" => (Widget::Weather, [44., 80.], [326., 160.]),
            "tidal-jade" => (Widget::Clock, [352., 136.], [225., 110.]),
            "dune-paper" => (Widget::Calendar, [335., 99.], [252., 143.]),
            "violet-hour" => (Widget::Music, [274., 101.], [334., 124.]),
            _ => panic!("missing starter cover composition for {id}"),
        };
        config.glance.enabled = false;
        config.enabled_widgets = vec![widget.key().into()];
        config.clock.surface = Some(crate::widget_style::resolver::ClockSurface::Panel);
        config.clock.alignment = crate::config::ClockAlignment::Center;
        config.clock.center_vertically = true;
        if widget == Widget::Music {
            use crate::recipes::{Kind, Recipe};
            config.music.enabled = true;
            config
                .recipes
                .set(Kind::Music, Some(Recipe::starter(Kind::Music)));
        }
        if widget == Widget::Calendar {
            use crate::recipes::{Kind, Part, Recipe};
            let mut calendar = Recipe::starter(Kind::Calendar);
            calendar.parts = vec![Part::Date, Part::Agenda];
            config.recipes.set(Kind::Calendar, Some(calendar));
        }
        let scale = if widget == Widget::Music { 0.68 } else { 1. };
        (vec![(widget, position, size)], scale)
    };
    config.location = Some(crate::config::Location {
        name: "Monte Carlo".into(),
        latitude: 43.74,
        longitude: 7.43,
        timezone: None,
    });
    let wallpaper = bundled_name(&preset.profile).unwrap();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("assets/wallpapers")
        .join(format!("{wallpaper}.jpg"));
    let pixels = image::open(path)
        .unwrap()
        .resize_to_fill(960, 540, image::imageops::FilterType::Lanczos3)
        .into_rgba8();
    let handle = cosmic::widget::image::Handle::from_rgba(
        pixels.width(),
        pixels.height(),
        pixels.into_raw(),
    );
    let mut layers = vec![
        cosmic::widget::image(handle.clone())
            .width(SCREEN[0])
            .height(SCREEN[1])
            .content_fit(cosmic::iced::ContentFit::Cover)
            .into(),
    ];
    // The widget and its optical pane must use the same logical scale
    // or the glass mask has a different radius from the card.
    let layout = Snapshot {
        estimated: false,
        screen: SCREEN.map(|n| n / scale),
        monitors: Default::default(),
        widget_displays: Default::default(),
        display: None,
        output: None,
        widgets: cards
            .iter()
            .map(|(widget, position, size)| WidgetGeometry {
                presence: None,
                key: widget.key().into(),
                position: position.map(|n| n / scale),
                size: size.map(|n| n / scale),
                natural_height: None,
                natural_size: None,
            })
            .collect(),
    };
    if let Some(glass) = glass_layer(Some(&handle), &config, &layout, SCREEN) {
        layers.push(glass);
    }
    let now = chrono::Local
        .with_ymd_and_hms(2026, 10, 19, 9, 41, 0)
        .earliest()
        .unwrap();
    for (widget, position, size) in cards {
        layers.push(
            pin(card_at(widget, size, &config, scale, Some(now)))
                .position(Point::new(position[0], position[1]))
                .into(),
        );
    }

    let mut look = preset.profile.dock.clone().unwrap_or_default();
    look.floating = Some(true);
    look.margin = Some(9);
    look.applets = Some(Applets {
        start: vec![],
        center: vec![STOCK_APP_LIST.into()],
        end: vec![],
    });
    let make_bar = |kind, look: &crate::desktop::profiles::PanelLook| {
        let mut bar = super::super::sharing::bar(kind, look, config.palette().background);
        preview_bar_color(&mut bar, &preset.profile);
        bar
    };
    let dock = make_bar(PanelKind::Dock, &look);
    let catalog = AppletCatalog::public_sample().with_pinned(
        [
            "com.system76.CosmicFiles",
            "firefox",
            "com.system76.CosmicEdit",
            "com.system76.CosmicTerm",
            "com.system76.CosmicSettings",
        ]
        .map(str::to_owned)
        .to_vec(),
    );
    let panel = preset.profile.panel.as_ref().map(|look| {
        let mut look = look.clone();
        look.size = Some(crate::desktop::panels::PanelSize::XS);
        look.padding = Some(1);
        // Show an example with the companion already running. Review
        // uses the actual installed panel and never switches its host.
        if arrangement.is_some() {
            look.islands = Some(dock_islands_core::Settings {
                enabled: true,
                ..Default::default()
            });
            look.floating = Some(true);
            look.margin = Some(6);
        }
        look.applets = Some(Applets {
            start: vec!["com.system76.CosmicPanelWorkspacesButton".into()],
            center: vec!["com.system76.CosmicAppletTime".into()],
            end: vec![
                "com.system76.CosmicAppletNetwork".into(),
                "com.system76.CosmicAppletAudio".into(),
            ],
        });
        make_bar(PanelKind::Panel, &look)
    });
    layers.extend(super::super::desktop::preview::bars(
        super::super::desktop::paint::Bars::new(&config, arrangement.is_some()),
        std::iter::once(&dock).chain(panel.iter()).collect(),
        &catalog,
        None,
        SCREEN,
        0.48,
        config.palette().accent,
        None,
    ));
    stack(layers).width(SCREEN[0]).height(SCREEN[1]).into()
}

#[test]
fn warm_weather_icons_keep_the_theme_accent() {
    let mut config = preset_config(&Config::default(), &preset("racing-orange").unwrap());
    config.location = Some(crate::config::Location {
        name: "Monte Carlo".into(),
        latitude: 43.74,
        longitude: 7.42,
        timezone: None,
    });
    let now = chrono::Local
        .with_ymd_and_hms(2026, 10, 19, 9, 41, 0)
        .earliest()
        .unwrap();
    let size = [326., 160.];
    let mut native = Native::new(size.into());
    let _theme = crate::widget_style::scope(&config);
    let pixels = native.render_scaled(
        card_at(Widget::Weather, size, &config, 1., Some(now)),
        &cosmic::Theme::dark(),
        1.5,
    );
    let count = |ink| {
        let expected = crate::desktop_theme::bytes(ink);
        pixels
            .chunks_exact(4)
            .filter(|rgba| {
                rgba[3] > 245
                    && rgba[..3]
                        .iter()
                        .zip(expected)
                        .all(|(v, channel)| v.abs_diff(channel) < 6)
            })
            .count()
    };
    let accent = config.palette().accent;
    assert!(count(accent) > 10, "missing weather accent {accent:?}");
    assert_eq!(count(config.theme_roles().unwrap().error), 0);
}

#[test]
#[ignore = "native GPU cover capture; set HALCYON_COVER_DIR to the output directory"]
fn capture_starter_covers() {
    let root = PathBuf::from(std::env::var_os("HALCYON_COVER_DIR").unwrap());
    std::fs::create_dir_all(&root).unwrap();
    let mut native = Native::with_backend(Size::new(SCREEN[0], SCREEN[1]), "wgpu");
    for id in STARTER_THEMES {
        let pixels = native.render_scaled(composition(id), &cosmic::Theme::dark(), 1.5);
        let image = image::RgbaImage::from_raw(960, 540, pixels).unwrap();
        assert!(
            image.pixels().all(|pixel| pixel[3] == 255),
            "{id} wallpaper did not render"
        );
        image.save(root.join(format!("{id}-cover.png"))).unwrap();
        let jpeg = File::create(root.join(format!("{id}-cover.jpg"))).unwrap();
        image::codecs::jpeg::JpegEncoder::new_with_quality(jpeg, 92)
            .encode_image(&image::DynamicImage::ImageRgba8(image).into_rgb8())
            .unwrap();
    }
}
