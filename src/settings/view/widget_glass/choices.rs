//! Small stills from the native renderer. The live pane above them is
//! the only one that needs the current wallpaper or a shader.
use super::*;
use std::sync::OnceLock;

pub(super) struct Choice {
    pub mode: Option<GlassMode>,
    pub follow: Option<Follow>,
    pub selected: bool,
    pub action: Message,
}

pub(super) enum Follow {
    Off,
    Shared(Option<GlassMode>),
    Linked(Option<GlassMode>),
}

pub(in crate::settings::view) fn still(mode: Option<GlassMode>) -> Handle {
    macro_rules! picture {
        ($name:literal) => {{
            static STILL: OnceLock<Handle> = OnceLock::new();
            STILL
                .get_or_init(|| {
                    Handle::from_bytes(
                        &include_bytes!(concat!(
                            "../../../../assets/previews/glass-",
                            $name,
                            ".jpg"
                        ))[..],
                    )
                })
                .clone()
        }};
    }
    match mode {
        None => picture!("classic"),
        Some(GlassMode::Smoked) => picture!("smoked"),
        Some(GlassMode::Polished) => picture!("polished"),
        Some(GlassMode::Crystal) => picture!("crystal"),
        Some(GlassMode::Frosted) => picture!("frosted"),
        Some(GlassMode::Prism) => picture!("prism"),
        Some(GlassMode::LiquidGlass) => picture!("liquid-glass"),
        Some(GlassMode::SmokedGlass) => picture!("smoked-glass"),
        Some(GlassMode::FrostedSilk) => picture!("frosted-silk"),
    }
}

pub(super) fn description(mode: Option<GlassMode>) -> &'static str {
    match mode {
        None => "A clear center with a curved edge.",
        Some(GlassMode::Smoked) => "Darkens the wallpaper behind the widget.",
        Some(GlassMode::Polished) => "Highlights follow the pointer.",
        Some(GlassMode::Crystal) => "A clear face with a reflective rim.",
        Some(GlassMode::Frosted) => "Softens detail behind the text.",
        Some(GlassMode::Prism) => "Soft focus with a trace of color at the edges.",
        Some(GlassMode::LiquidGlass) => "Curved edges pick up light and color from the wallpaper under each widget.",
        Some(GlassMode::SmokedGlass) => "A deeper tint adapts to bright or busy areas of the wallpaper.",
        Some(GlassMode::FrostedSilk) => "Soft local color and extra blur where the picture has more detail.",
    }
}

pub(super) fn grid(
    choices: impl Iterator<Item = Choice>,
    width: f32,
    accent: Color,
) -> Element<'static, Message> {
    let choices: Vec<_> = choices.collect();
    let columns = if width >= 636. && choices.len() > 3 {
        6
    } else if width >= 324. {
        3
    } else {
        2
    };
    let space = 8.;
    let height = (((width + space) / columns as f32 - space - 12.) * 0.48).clamp(44., 84.);
    let tiles = choices.into_iter().map(|choice| {
        let mode = choice.mode;
        let (name, detail, image) = if let Some(follow) = choice.follow {
            match follow {
                Follow::Off => {
                    static PHOTO: OnceLock<Handle> = OnceLock::new();
                    let photo = PHOTO.get_or_init(|| {
                        Handle::from_bytes(
                            &include_bytes!(
                                "../../../../assets/previews/halcyon-evening-thumb.png"
                            )[..],
                        )
                    });
                    ("Follow", "Glass off", photo.clone())
                }
                Follow::Shared(mode) => ("Follow", "Shared glass", still(mode)),
                Follow::Linked(mode) => ("Follow", "Linked finish", still(mode)),
            }
        } else {
            let detail = match mode {
                None => "Curved edge",
                Some(GlassMode::Smoked) => "Dark tint",
                Some(GlassMode::Polished) => "Moving light",
                Some(GlassMode::Crystal) => "Sharp rim",
                Some(GlassMode::Frosted) => "Deep blur",
                Some(GlassMode::Prism) => "Color fringe",
                Some(GlassMode::LiquidGlass) => "Luminous edges",
                Some(GlassMode::SmokedGlass) => "Deep contrast",
                Some(GlassMode::FrostedSilk) => "Diffuse light",
            };
            (
                mode.map_or("Classic", GlassMode::title),
                detail,
                still(mode),
            )
        };
        let title = row::with_children(vec![
            label(name, 14., FG),
            cosmic::widget::space().width(Length::Fill).into(),
            label(if choice.selected { "✓" } else { "" }, 13., accent),
        ])
        .align_y(Alignment::Center);
        let photo = cosmic::widget::image(image)
            .width(Length::Fill)
            .height(height)
            .content_fit(cosmic::iced::ContentFit::Cover)
            .border_radius(6.);
        let caption =
            column::with_children(vec![title.into(), label(detail, 12., MUTED)]).spacing(2);
        let content = column::with_children(vec![
            photo.into(),
            container(caption).padding([2, 3]).into(),
        ])
        .spacing(5);
        button::custom(content)
            .id(cosmic::widget::Id::new(format!(
                "widget-glass-{}",
                name.to_lowercase()
            )))
            .name(format!("{name}, {detail}"))
            .class(profiles::tile_style(choice.selected, accent))
            .selected(choice.selected)
            .padding(6)
            .width(Length::Fill)
            .on_press(choice.action)
            .into()
    });
    row::with_children(tiles)
        .spacing(space)
        .grid(columns)
        .into()
}
