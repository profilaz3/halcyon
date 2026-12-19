//! A dated clock with room for a full week. Monday and the calendar use
//! the same boundary, including when a week crosses into a new year.
use super::*;

pub(super) fn view(
    mut frame: Frame,
    today: NaiveDate,
    family: Family,
    p: Palette,
) -> Element<'static, Message> {
    let [width, height] = frame.geometry.viewport;
    let inset = 16.;
    let available = width - 2. * inset;
    let scale = (width / 350.).min(height / 160.).clamp(0.93, 1.65);
    let font = frame.presentation.style.body.value;
    let day_font = if family == Family::Folio {
        Font {
            style: cosmic::iced::font::Style::Italic,
            ..frame.presentation.style.display.value
        }
    } else {
        font
    };
    let Some([weekday, date]) = frame.reading.date.clone() else {
        return frame.view();
    };
    let size = (14. * scale).max(12.);
    let day_width = measure("Wednesday", size, day_font)
        .max(measure("September 30", size * 0.95, font))
        .ceil()
        + 2.;
    let face_width = (available - day_width - 10.).max(1.);
    let height_for_week = 47. * scale;
    let max_size = ((height - 2. * inset - height_for_week - 10.) / 1.05).max(1.);
    let face_size = frame
        .presentation
        .fit(face_width, max_size.min(69. * scale));
    if face_size < 26. {
        return frame.view();
    }
    frame.geometry.content_width = face_width;
    frame.geometry.face_size = face_size;
    let halo = frame.presentation.halo;
    let time = if family == Family::Signal {
        display(&frame, p)
    } else {
        frame
            .presentation
            .face(frame.reading, face_width, face_size)
    };
    let date = column::with_children(vec![
        clock_label(weekday, size, p.foreground, day_font, halo),
        clock_label(date, size * 0.95, p.muted, font, halo),
    ])
    .spacing(3.)
    .width(day_width)
    .align_x(Alignment::End);
    let top = row::with_children(vec![time, date.into()])
        .spacing(10.)
        .align_y(Alignment::Center);
    let start = week_start(today);
    let days = (0..7).map(|i| {
        let date = start + Days::days(i);
        let current = date == today;
        let title = date.format("%a").to_string();
        let number = date.format("%-d").to_string();
        let background = match family {
            Family::Soda => Color::from_rgb8(255, 191, 69),
            Family::Air => p.foreground,
            _ => p.accent,
        };
        let printed = family == Family::Folio;
        let ink = if current && !printed {
            crate::desktop_theme::ink(p.background, background)
        } else {
            p.foreground
        };
        let diameter = 25. * scale;
        let mut day = container(clock_label(
            number,
            13. * scale,
            ink,
            font,
            if current { None } else { halo },
        ))
        .width(diameter)
        .height(diameter)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center);
        if current {
            let radius = match family {
                Family::Signal => 2.,
                Family::Soda | Family::Edge => 7. * scale,
                _ => diameter * 0.5,
            };
            day = day.class(cosmic::theme::Container::custom(move |_| {
                cosmic::iced::widget::container::Style {
                    background: (!printed).then_some(background.into()),
                    border: cosmic::iced::Border {
                        color: if printed { p.accent } else { p.foreground },
                        radius: radius.into(),
                        width: if printed || family == Family::Soda {
                            1.6
                        } else {
                            0.
                        },
                    },
                    ..Default::default()
                }
            }));
        }
        column::with_children(vec![
            clock_label(
                title,
                11.5 * scale,
                if current { p.foreground } else { p.muted },
                font,
                halo,
            ),
            day.into(),
        ])
        .spacing(3. * scale)
        .align_x(Alignment::Center)
        .width(Length::Fill)
        .into()
    });
    let week = row::with_children(days.collect::<Vec<_>>()).width(Length::Fill);
    let gap = (height - 2. * inset - height_for_week - face_size * 1.05).clamp(5., 24.);
    let content = column::with_children(vec![top.into(), week.into()]).spacing(gap);
    container(content)
        .padding(inset)
        .width(width)
        .height(height)
        .align_y(Alignment::Center)
        .into()
}
