//! Default faces for styles with a distinctive way of telling the time.
//! Both read the measured clock frame. Explicit faces, type and depth win.
use super::*;
use crate::desktop_theme::Family;
use crate::materials::wallpaper::rgb;
use cosmic::iced::widget::svg;
use std::fmt::Write;
mod week;

pub(super) fn view(
    config: &Config,
    mut frame: Frame,
    today: NaiveDate,
) -> Element<'static, Message> {
    let p = frame.presentation.style.palette();
    let clock = config.moment_clock();
    let finish = crate::widget_style::finish();
    let open = finish.is_some_and(|f| f.family == Family::Air)
        && clock.surface.is_none()
        && !clock.depth
        && config.moment_appearance().surface.is_none();
    if p.background.a == 0. && !open {
        return frame.view();
    }
    let [w, h] = frame.geometry.viewport;
    let default_face = clock.face.is_none()
        && clock.weight.is_none()
        && clock.italic.is_none()
        && config.clock_font.is_none()
        && config.widget_font.is_none()
        && !clock.depth;
    // The shared card paints the surface once, even for a custom typeface.
    frame.presentation.style.surface.value = Surface::None;
    let finish = finish.filter(|_| default_face);
    let content = match finish.map(|f| f.family) {
        Some(Family::Orbit) if w.min(h) >= 162. && w < h * 1.42 => return round_clock(frame, p),
        Some(Family::Orbit) if w >= 238. && h >= 98. && w >= h * 1.42 => orbit(frame, p),
        Some(family)
            if family != Family::Orbit
                && clock.show_date
                && w >= 300.
                && h >= 146.
                && clock.scale == 100
                && clock.alignment == ClockAlignment::Left =>
        {
            week::view(frame, today, family, p)
        }
        Some(Family::Signal) if frame.geometry.face_size >= 19. => {
            let face = display(&frame, p);
            frame.view_with_face(Some(face))
        }
        _ => frame.view(),
    };
    super::super::padded_card_frame(
        content,
        p,
        config.moment_appearance(),
        h.into(),
        w.into(),
        0,
    )
}

fn orbit(mut frame: Frame, p: Palette) -> Element<'static, Message> {
    let g = frame.geometry;
    let [w, h] = g.viewport;
    let diameter = (h - 2. * g.padding).min(g.content_width * 0.36);
    let gap = (diameter * 0.13).clamp(8., 24.);
    let width = g.content_width - diameter - gap;
    let font = frame.presentation.style.body.value;
    let date_size = g.date_size * (width / measure(&frame.date, g.date_size, font).max(1.)).min(1.);
    if diameter < 53. || (frame.presentation.preferences.show_date && date_size < 10.) {
        return frame.view();
    }
    let dial = svg(svg::Handle::from_memory(
        dial_art(&frame.reading, p, false).into_bytes(),
    ))
    .width(diameter)
    .height(diameter);
    // Reserve a fixed advance so neither the dial nor the colon jitters.
    frame.geometry.content_width = width;
    frame.geometry.viewport = [width, h - 2. * g.padding];
    frame.geometry.padding = 0.;
    frame.geometry.face_size = frame.presentation.fit(width, g.face_size);
    frame.geometry.date_size = date_size;
    frame.presentation.preferences.center_vertically = true;
    container(
        row::with_children(vec![dial.into(), frame.view()])
            .spacing(gap)
            .align_y(Alignment::Center),
    )
    .padding(g.padding)
    .width(w)
    .height(h)
    .align_y(Alignment::Center)
    .into()
}

/// A square clock can put the time inside the minute ring. The wide
/// version keeps the compact hand dial and the time side by side.
fn round_clock(frame: Frame, p: Palette) -> Element<'static, Message> {
    let [width, height] = frame.geometry.viewport;
    let size = width.min(height);
    let ring = svg(svg::Handle::from_memory(
        dial_art(&frame.reading, p, true).into_bytes(),
    ))
    .width(size)
    .height(size);
    let mut presentation = frame.presentation;
    let alignment = presentation.preferences.alignment.layout();
    presentation.preferences.alignment = ClockAlignment::Center;
    let face_width = size * 0.64;
    let scale = f32::from(presentation.preferences.scale) / 100.;
    let font_size = presentation.fit(face_width, size * 0.205 * scale);
    let mut rows = Vec::new();
    if presentation.preferences.show_date
        && let Some(date) = frame.reading.date.as_ref()
    {
        let font = presentation.style.body.value;
        for (line, color) in date.iter().zip([p.foreground, p.muted]) {
            let requested = (size * 0.067).clamp(10., 23.);
            let fitted = requested * (size * 0.46 / measure(line, requested, font).max(1.)).min(1.);
            rows.push(clock_label(line, fitted, color, font, None));
        }
    }
    rows.insert(0, presentation.face(frame.reading, face_width, font_size));
    let text = column::with_children(rows)
        .align_x(Alignment::Center)
        .spacing(2.);
    let dial = stack(vec![
        ring.into(),
        container(text)
            .width(size)
            .height(size)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into(),
    ]);
    container(dial)
        .width(width)
        .height(height)
        .align_x(alignment)
        .align_y(Alignment::Center)
        .into()
}

fn dial_art(reading: &ClockReading, p: Palette, round: bool) -> String {
    let accent = rgb(p.accent);
    let ink = rgb(p.foreground);
    let minute = reading.minute_turn * 360.;
    let hour = reading.hour_turn * 360.;
    let progress = reading.minute_turn * std::f32::consts::TAU * 45.;
    let plate = if round {
        let base = rgb(p.background);
        let alpha = p.background.a;
        format!(
            r#"<circle cx="50" cy="50" r="49.6" fill="{base}" fill-opacity="{alpha}" stroke-width=".65" stroke="{accent}" stroke-opacity=".55"/>
            <circle cx="50" cy="50" r="34" fill="none" stroke="{accent}" stroke-width=".5" opacity=".38"/>"#
        )
    } else {
        String::new()
    };
    let mut art = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100">{plate}
        <g fill="none" stroke="{accent}"><circle cx="50" cy="50" r="45" opacity=".18" stroke-width="3"/>
        <circle cx="50" cy="50" r="45" transform="rotate(-90 50 50)" stroke-dasharray="{progress} 300" stroke-width="3" stroke-linecap="round"/></g>
        <g stroke="{ink}" stroke-linecap="round">"#
    );
    for tick in 0..60 {
        let (len, opacity, weight) = if tick % 5 == 0 {
            (5, 0.88, 1.8)
        } else {
            (2, 0.38, 1.)
        };
        let angle = tick * 6;
        let _ = write!(
            art,
            r#"<path transform="rotate({angle} 50 50)" opacity="{opacity}" stroke-width="{weight}" d="M50 10v{len}"/>"#
        );
    }
    if !round {
        let _ = write!(
            art,
            r#"<path d="M50 53V28" stroke-width="4.6" transform="rotate({hour} 50 50)"/>
        <path d="M50 53V18" stroke="{accent}" stroke-width="2.8" transform="rotate({minute} 50 50)"/>
        <circle cx="50" cy="50" r="3.6" fill="{ink}"/>"#
        );
    }
    let _ = write!(
        art,
        r#"</g><g transform="rotate({minute} 50 50)" fill="{accent}"><circle cx="50" cy="5" r="5" opacity=".28"/><circle cx="50" cy="5" r="3.4"/></g></svg>"#
    );
    art
}

fn display(frame: &Frame, p: Palette) -> Element<'static, Message> {
    let g = frame.geometry;
    let s = frame.presentation;
    let reading = &frame.reading;
    let period_size = period_size(g.face_size);
    let period_width = reading.period.as_ref().map_or(0., |period| {
        measure(period, period_size, s.style.body.value) + 8.
    });
    let (art, aspect) = segments(&reading.time, p.accent);
    let height = (g.face_size * 0.92).min((g.content_width - period_width).max(1.) / aspect);
    let time = svg(svg::Handle::from_memory(art.into_bytes()))
        .name(reading.time.clone())
        .width(height * aspect)
        .height(height);
    let mut digits = vec![time.into()];
    if let Some(period) = &reading.period {
        digits.push(clock_label(
            period,
            period_size,
            p.foreground,
            s.style.body.value,
            None,
        ));
    }
    container(
        row::with_children(digits)
            .spacing(8.)
            .align_y(Alignment::End),
    )
    .width(g.content_width)
    .height(g.face_size * 1.05)
    .align_y(Alignment::Center)
    .align_x(s.preferences.alignment.layout())
    .into()
}

fn segments(time: &str, color: Color) -> (String, f32) {
    // Bits clockwise from the top bar, with the middle bar last.
    const DIGITS: [u8; 10] = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f];
    const BARS: [&str; 7] = [
        "M5 1H25L27 3L24 6H6L3 3Z",
        "M28 4L30 6V23L27 26L25 24V7Z",
        "M27 28L30 31V48L28 50L25 47V30Z",
        "M6 48H24L27 51L25 53H5L3 51Z",
        "M3 28L5 30V47L2 50L0 48V31Z",
        "M2 4L5 7V24L3 26L0 23V6Z",
        "M6 24.5H24L26 27L24 29.5H6L4 27Z",
    ];
    let mut body = String::new();
    let mut x = 0;
    for c in time.chars() {
        if let Some(n) = c.to_digit(10) {
            let _ = write!(body, r#"<g transform="translate({x} 0)">"#);
            for (bit, path) in BARS.iter().enumerate() {
                let opacity = if DIGITS[n as usize] & (1 << bit) != 0 {
                    "1"
                } else {
                    ".09"
                };
                let _ = write!(body, r#"<path opacity="{opacity}" d="{path}"/>"#);
            }
            body.push_str("</g>");
            x += 35;
        } else if c == ':' {
            let cx = x + 4;
            let _ = write!(
                body,
                r#"<circle cx="{cx}" cy="17" r="3.3"/><circle cx="{cx}" cy="37" r="3.3"/>"#
            );
            x += 13;
        }
    }
    let width = (x - 5).max(1);
    let color = rgb(color);
    (
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="54" viewBox="0 0 {width} 54"><g fill="{color}">{body}</g></svg>"#
        ),
        width as f32 / 54.,
    )
}
