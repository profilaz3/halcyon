//! A small vocabulary of weather shapes shared by the current reading and
//! forecast. The provider code decides what is drawn, the finish how it is drawn.
use super::*;
use crate::desktop_theme::{Family, Finish};
use crate::materials::wallpaper::rgb;
use cosmic::iced::widget::svg;

#[derive(Clone, Copy, PartialEq)]
enum Sky {
    Clear,
    Partly,
    Cloud,
    Fog,
    Rain,
    Snow,
    Thunder,
}
impl Sky {
    fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Clear,
            1 | 2 => Self::Partly,
            3 => Self::Cloud,
            45 | 48 => Self::Fog,
            51..=67 | 80..=82 => Self::Rain,
            71..=77 | 85 | 86 => Self::Snow,
            95..=99 => Self::Thunder,
            _ => return None,
        })
    }
}

pub(super) fn view(
    code: u32,
    day: bool,
    p: Palette,
    width: f32,
    height: f32,
) -> Option<Element<'static, Message>> {
    if width < 16. {
        return None;
    }
    let sky = Sky::from_code(code)?;
    let finish = crate::widget_style::finish();
    let landscape =
        finish.is_some_and(|f| f.family == Family::Folio) && width >= 48. && height >= 40.;
    let aspect = if landscape { 1.54 } else { 1.08 };
    let width = width.min(height * aspect);
    let icon = artwork(sky, day, finish, p, landscape, height < 24.);
    Some(
        svg(svg::Handle::from_memory(icon.into_bytes()))
            .name(data::weather_description(code))
            .width(width)
            .height(height.min(width / aspect))
            .into(),
    )
}

fn artwork(
    sky: Sky,
    day: bool,
    finish: Option<Finish>,
    p: Palette,
    landscape: bool,
    small: bool,
) -> String {
    let accent = rgb(p.accent);
    let ink = rgb(p.foreground);
    let tint = |a, b, n| rgb(crate::widget_style::blend(a, b, n));
    // Plain surfaces still get weather artwork. Keep the cloud tied to
    // the widget accent and give day and night distinct silhouettes.
    let (family, strength, sun) = match finish {
        Some(f) => (
            f.family,
            f.strength,
            tint(f.second, p.accent, 0.80 * f.strength),
        ),
        None => {
            let light = if day {
                Color::from_rgb8(255, 187, 71)
            } else {
                p.foreground
            };
            (
                Family::DarkGlass,
                0.62,
                rgb(crate::widget_style::readable_ink(light, p.background)),
            )
        }
    };
    let sticker = family == Family::Soda;
    let print = family == Family::Folio;
    let outline = matches!(family, Family::Air | Family::Edge);
    let edge = if sticker || print || outline {
        &ink
    } else {
        &accent
    };
    let mut body = String::new();
    let pixel = family == Family::Signal;
    let cloudy = sky != Sky::Clear;
    let wet = matches!(sky, Sky::Rain | Sky::Snow | Sky::Thunder | Sky::Fog);
    let weight = if small {
        5.
    } else if print {
        1.8
    } else if sticker {
        3.8
    } else {
        3.
    };
    let fill = if sticker {
        rgb(Color::from_rgb8(255, 211, 87))
    } else {
        sun.clone()
    };
    let stroke = if sticker || outline || print {
        edge
    } else {
        &fill
    };
    let inside = if outline { "none" } else { &fill };
    if matches!(sky, Sky::Clear | Sky::Partly) {
        let disc = if pixel && day {
            r#"<path d="M-4-33H4V-25H-4ZM-4 25H4V33H-4ZM-33-4H-25V4H-33ZM25-4H33V4H25ZM-25-25H-18V-18H-25ZM18 18H25V25H18ZM18-25H25V-18H18ZM-25 18H-18V25H-25ZM-10-19H10V-15H15V-10H19V10H15V15H10V19H-10V15H-15V10H-19V-10H-15V-15H-10Z" stroke="none"/>"#
        } else if pixel {
            r#"<path d="M-4-26H8V-20H1V-9H6V1H17V6H27V12H21V17H16V22H6V27H-10V22H-19V16H-24V7H-28V-8H-23V-17H-17V-22H-4Z" stroke="none"/>"#
        } else if day {
            r#"<circle r="20"/><path d="M0-28V-34M0 28V34M28 0H34M-28 0H-34M20-20L24-24M-20 20L-24 24M-20-20L-24-24M20 20L24 24"/>"#
        } else {
            r#"<path d="M6-26A27 27 0 1 0 26 11A25 25 0 0 1 6-26Z"/><path d="M18-22v12m-6-6h12"/>"#
        };
        let location = if cloudy {
            "translate(54 27) scale(.72)"
        } else {
            "translate(43 40)"
        };
        body +=
            &format!(r#"<g transform="{location}" stroke="{stroke}" fill="{inside}">{disc}</g>"#);
    }
    if cloudy {
        let cloud = if pixel {
            "M8 60V45H13V40H23V30H28V25H45V30H50V35H58V40H68V45H73V50H78V60H73V65H13V60Z"
        } else {
            "M21 65A14 14 0 0 1 20 37A20 20 0 0 1 58 36A15 15 0 0 1 78 51Q78 65 63 65Z"
        };
        let pigment = if sticker { Color::WHITE } else { p.foreground };
        let cloud_fill = if outline && p.background.a == 0. {
            "none".to_owned()
        } else if print || outline {
            rgb(p.background)
        } else if pixel {
            ink.clone()
        } else {
            tint(
                p.accent,
                pigment,
                if sticker { 0.08 } else { 0.24 * strength },
            )
        };
        let dy = if wet {
            -13
        } else if sky == Sky::Partly {
            4
        } else {
            -3
        };
        let line = if pixel { "none" } else { edge };
        body += &format!(
            r#"<path d="{cloud}" transform="translate(0 {dy})" stroke="{line}" fill="{cloud_fill}"/>"#
        );
        if !pixel && !sticker && !outline && !small && !print {
            body += &format!(
                r#"<path d="M26 36 Q34 19 49 32" transform="translate(0 {dy})" fill="none" stroke="{sun}" opacity=".85"/>"#
            );
        }
    }
    if sticker && !small {
        let y = if wet {
            38
        } else if cloudy {
            53
        } else {
            39
        };
        body += &format!(
            r#"<g transform="translate(43 {y})" fill="{ink}"><circle cx="-8" r="2.4"/><circle cx="8" r="2.4"/><path d="M-4 4Q0 9 4 4" fill="none" stroke="{ink}" stroke-width="2.6"/></g>"#
        );
    }
    let falls = match sky {
        Sky::Fog => "M15 61H66M25 71H73",
        Sky::Rain => "M26 60L20 71M43 60L37 71M60 60L54 71",
        Sky::Snow => "M20 61L28 69M20 69L28 61M39 64L47 72M39 72L47 64M58 61L66 69M58 69L66 61",
        Sky::Thunder => "M47 48L36 62H48L38 76",
        _ => "",
    };
    if !falls.is_empty() {
        body += &format!(
            r#"<path d="{falls}" fill="none" stroke="{accent}" stroke-width="{}"/>"#,
            if small || pixel { 6. } else { 4. }
        );
    }
    let (w, art) = if landscape {
        let paper = rgb(p.background);
        (
            123,
            format!(
                r#"<g transform="translate(34 -2) scale(.82)">{body}</g>
            <g fill="{paper}" stroke="{ink}" stroke-width="1.8">
            <path d="M2 67L23 42L42 58L65 45L91 59L110 48L121 66"/>
            <path d="M2 71Q36 41 87 62L121 57V74H2Z" fill="{accent}"/>
            <path d="M10 72Q63 76 120 58L120 75H10Z" fill="{ink}"/>
            <path d="M24 46L19 60M29 51L26 58M64 49L59 54M75 53L71 56M3 78H119"/>
            <path fill="{ink}" d="M17 35L9 53H13L6 64H28L21 53H25ZM106 28L97 45H101L92 56H120L111 45H115Z"/></g>"#
            ),
        )
    } else {
        (86, body)
    };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="80" viewBox="0 0 {w} 80">
        <g stroke-linejoin="round" stroke-linecap="round" stroke-width="{weight}">{art}</g></svg>"#
    )
}
