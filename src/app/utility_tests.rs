//! Behavioral regressions and native layout evidence for the widget utility pass.
use super::*;
use crate::native_test::Native;
use chrono::TimeZone;
use cosmic::Application;
use cosmic::iced::{Event, Point, Size, mouse};

fn click(native: &mut Native, cards: &Cards, widget: Widget, point: Point) -> Vec<Message> {
    let mut messages = Vec::new();
    for input in [
        mouse::Event::CursorMoved { position: point },
        mouse::Event::ButtonPressed(mouse::Button::Left),
        mouse::Event::ButtonReleased(mouse::Button::Left),
    ] {
        let view = match widget {
            Widget::Calendar => cards.calendar_card(),
            Widget::Projects => cards.projects_card(),
            _ => unreachable!(),
        };
        messages.extend(native.event(view, Event::Mouse(input), point).0);
    }
    messages
}

fn meeting(
    title: &str,
    start: chrono::DateTime<Local>,
    end: chrono::DateTime<Local>,
) -> CalendarEvent {
    CalendarEvent {
        title: title.into(),
        start: start.to_rfc3339(),
        end: end.to_rfc3339(),
        all_day: false,
        url: "https://calendar.google.com/event?sample".into(),
        meeting_url: None,
        ..Default::default()
    }
}

#[test]
fn todays_agenda_stays_finished_and_history_remains_accessible() {
    let now = Local.with_ymd_and_hms(2026, 10, 19, 12, 0, 0).unwrap();
    let today = now.date_naive();
    let mut calendar = CalendarData {
        events: vec![
            meeting("Earlier", now - Days::hours(2), now - Days::hours(1)),
            meeting("Just ended", now - Days::minutes(30), now),
            meeting("Next", now + Days::hours(1), now + Days::hours(2)),
            CalendarEvent {
                title: "All day".into(),
                start: today.to_string(),
                end: (today + Days::days(1)).to_string(),
                all_day: true,
                url: String::new(),
                meeting_url: None,
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let agenda = calendar.agenda_at(today, now, false);
    assert_eq!(agenda.earlier, 2);
    assert_eq!(
        agenda
            .events
            .iter()
            .map(|event| event.title.as_str())
            .collect::<Vec<_>>(),
        ["Next", "All day"]
    );
    assert_eq!(calendar.agenda_at(today, now, true).events.len(), 4);
    assert_eq!(
        calendar
            .agenda_at(today, now + Days::days(1), false)
            .events
            .len(),
        4
    );
    calendar.events.truncate(2);
    assert!(calendar.agenda_at(today, now, false).events.is_empty());
    assert_eq!(calendar.agenda_at(today, now, true).events.len(), 2);
    // A meeting crossing midnight is retained while live, then hidden on its ending day.
    let midnight = Local
        .from_local_datetime(&today.and_hms_opt(0, 0, 0).unwrap())
        .unwrap();
    calendar.events = vec![meeting(
        "Overnight",
        midnight - Days::hours(1),
        midnight + Days::hours(1),
    )];
    assert_eq!(calendar.agenda_at(today, midnight, false).events.len(), 1);
    assert!(calendar.agenda_at(today, now, false).events.is_empty());
}

#[test]
fn cached_data_labels_include_the_day_and_missing_forecasts_are_not_zero() {
    let now = Local.with_ymd_and_hms(2026, 10, 19, 12, 0, 0).unwrap();
    assert_eq!(
        timestamp_text(Some(&now.to_rfc3339()), false, now, true),
        "12:00"
    );
    assert_eq!(
        timestamp_text(Some(&(now - Days::days(1)).to_rfc3339()), true, now, true),
        "Saved · Yesterday · 12:00"
    );
    assert_eq!(
        timestamp_text(Some(&(now - Days::days(3)).to_rfc3339()), false, now, true),
        "Oct 16 · 12:00"
    );
    assert_eq!(timestamp_text(Some("invalid"), false, now, true), "—");
    assert_eq!(forecast_temperature(None), "—");
    assert_eq!(forecast_temperature(Some(&f64::NAN)), "—");
    assert_eq!(forecast_temperature(Some(&0.)), "0°");
}

#[test]
fn earlier_control_is_reversible_and_shared_with_daily_overview() {
    let (mut cards, _) = Cards::init(
        Core::default(),
        Config {
            enabled_widgets: vec![],
            ..Default::default()
        },
    );
    let now = Local::now();
    let today = now.date_naive();
    let midnight = Local
        .from_local_datetime(&today.and_hms_opt(0, 0, 0).unwrap())
        .unwrap();
    cards.calendar = Some(CalendarData {
        account: "alex@example.com".into(),
        month: today.format("%Y-%m").to_string(),
        updated_at: now.to_rfc3339(),
        events: vec![meeting("Morning review", midnight, midnight)],
        ..Default::default()
    });
    cards.calendar_today = cards.calendar.clone();
    cards.config.calendar_show_today = true;
    cards.config.calendar_show_tomorrow = false;
    cards.config.glance.show_clock = false;
    cards.config.glance.show_weather = false;
    cards.config.glance.show_calendar = true;
    cards.config.glance.show_tomorrow = false;
    cards
        .config
        .widget_sizes
        .insert("calendar".into(), [300., 300.]);
    let mut native = Native::new(Size::new(300., 300.));
    let theme = cosmic::Theme::dark();
    assert!(cards.agenda_events(today).is_empty());
    assert!(cards.glance_events(today).is_empty());
    native.capture(
        cards.calendar_card(),
        &theme,
        "utility-calendar-finished-300",
    );
    let earlier = native.bounds(cards.reading_view(Widget::Calendar), "calendar-earlier");
    assert!(
        native
            .focus_stops(cards.reading_view(Widget::Calendar))
            .contains(&earlier)
    );
    assert!(
        !native
            .all_text(cards.reading_view(Widget::Calendar))
            .iter()
            .any(|t| t == "No events")
    );
    let bounds = native.bounds(cards.calendar_card(), "calendar-earlier");
    let messages = click(&mut native, &cards, Widget::Calendar, bounds.center());
    assert!(
        matches!(messages.as_slice(), [Message::ToggleEarlier]),
        "{messages:?}"
    );
    let _ = cards.update(messages[0].clone());
    assert_eq!(cards.agenda_events(today).len(), 1);
    assert_eq!(cards.glance_events(today).len(), 1);
    let _ = cards.update(Message::ToggleEarlier);
    assert!(cards.agenda_events(today).is_empty());
    cards.calendar.as_mut().unwrap().events.extend([
        meeting(
            "Design review at the studio",
            now + Days::minutes(5),
            now + Days::minutes(35),
        ),
        CalendarEvent {
            meeting_url: Some("https://meet.google.com/sample".into()),
            ..meeting(
                "Planning the next release together",
                now + Days::hours(1),
                now + Days::hours(2),
            )
        },
    ]);
    cards.calendar_today = cards.calendar.clone();
    for width in [300., 360.] {
        cards
            .config
            .widget_sizes
            .insert("calendar".into(), [width, 420.]);
        let height = cards.calendar_natural_height().max(240.);
        cards
            .config
            .widget_sizes
            .insert("calendar".into(), [width, height]);
        let mut native = Native::new(Size::new(width, height));
        native.capture(
            cards.calendar_card(),
            &theme,
            &format!("utility-calendar-{width}"),
        );
    }
    cards
        .config
        .widget_sizes
        .insert("glance".into(), [300., 260.]);
    let mut native = Native::new(Size::new(300., 260.));
    native.capture(cards.glance(), &theme, "utility-overview-300");
    cards.config.enabled_widgets.push("calendar".into());
    assert!(
        cards.meeting_alert(),
        "in-person events also highlight the Calendar control"
    );
    cards.calendar_today.as_mut().unwrap().events.truncate(1);
    assert!(
        !cards.meeting_alert(),
        "finished events never highlight the control"
    );
    cards.show_earlier = true;
    cards.last_today = today - Days::days(1);
    let _ = cards.update(Message::Tick);
    assert!(
        !cards.show_earlier,
        "the next day starts with a fresh agenda"
    );
}

#[test]
fn missing_calendar_month_does_not_look_like_an_empty_agenda() {
    let (mut cards, _) = Cards::init(Core::default(), Config::default());
    let day = Local::now().date_naive();
    cards.calendar = None;
    cards.calendar_today = None;
    cards.calendar_ahead = None;
    cards.calendar_connection = Default::default();
    let mut native = Native::new(Size::new(520., 480.));
    let p = cards.config.palette();
    for widget in [Widget::Glance, Widget::Calendar] {
        let labels = native.all_text(cards.reading_view(widget));
        assert!(
            labels
                .iter()
                .any(|label| label == "Connect your calendar →")
        );
        assert!(!labels.iter().any(|label| label == "No events"));
        assert!(
            native
                .all_text(cards.compact_agenda(widget, &[day], 58., p))
                .iter()
                .any(|label| label == "Connect your calendar →")
        );
    }
    cards.calendar_connection.backend = crate::calendar::Backend::Legacy;
    cards.calendar_connection.account = "Local calendar".into();
    assert!(
        native
            .all_text(cards.reading_view(Widget::Calendar))
            .iter()
            .any(|label| label == "Checking calendar…")
    );
    cards.calendar = Some(CalendarData {
        month: day.format("%Y-%m").to_string(),
        ..Default::default()
    });
    assert!(
        native
            .all_text(cards.reading_view(Widget::Calendar))
            .iter()
            .any(|label| label == "No events")
    );
}

fn checkout(path: &str, branch: &str, changed: usize) -> data::Project {
    serde_json::from_value(serde_json::json!({
        "path":path,"name":"Atlas","title":"Atlas","repository_id":"atlas",
        "group":"projects","branch":branch,"changed":changed,"untracked":0,
        "conflicts":0,"ahead":2,"behind":0,"upstream":true,"error":false,
        "servers":[],"recent":0.0
    }))
    .unwrap()
}

#[test]
fn expanding_projects_does_not_open_folders_and_each_branch_targets_its_checkout() {
    let (mut cards, _) = Cards::init(
        Core::default(),
        Config {
            enabled_widgets: vec![],
            ..Default::default()
        },
    );
    cards.projects = Some(ProjectsData {
        updated_at: Local::now().to_rfc3339(),
        projects: vec![
            checkout("/projects/atlas", "main", 0),
            checkout("/worktrees/atlas-layout", "feature/calendar-layout", 3),
        ],
    });
    cards.projects.as_mut().unwrap().projects[0]
        .servers
        .push(data::ProjectServer {
            port: 8080,
            web: true,
        });
    let mut reader = Native::new(Size::new(520., 480.));
    let focus = reader.focus_stops(cards.reading_view(Widget::Projects));
    for id in ["projects-refresh", "project-branches:repository:atlas"] {
        assert!(focus.contains(&reader.bounds(cards.reading_view(Widget::Projects), id)));
    }
    let port = reader.text_bounds(cards.reading_view(Widget::Projects), ":8080 ↗");
    assert!(focus.iter().any(|r| r.contains(port.center())));
    let theme = cosmic::Theme::dark();
    for width in [300., 360.] {
        cards.project_disclosures.clear();
        cards
            .config
            .widget_sizes
            .insert("projects".into(), [width, 400.]);
        let height = cards.projects_natural_height();
        let mut native = Native::new(Size::new(width, 400.));
        native.bounds(cards.projects_card(), "project-checkout:/projects/atlas");
        let disclosure = native.bounds(cards.projects_card(), "project-branches:repository:atlas");
        let close = click(&mut native, &cards, Widget::Projects, disclosure.center());
        assert!(matches!(
            close.as_slice(),
            [Message::ProjectExpanded(_, false)]
        ));
        let _ = cards.update(close[0].clone());
        assert!(
            native
                .try_bounds(cards.projects_card(), "project-checkout:/projects/atlas")
                .is_none()
        );
        native.capture(
            cards.projects_card(),
            &theme,
            &format!("utility-projects-collapsed-{width}"),
        );
        let bounds = native.bounds(cards.projects_card(), "project-branches:repository:atlas");
        let messages = click(&mut native, &cards, Widget::Projects, bounds.center());
        assert!(
            matches!(messages.as_slice(), [Message::ProjectExpanded(_, true)]),
            "{messages:?}"
        );
        let _ = cards.update(messages[0].clone());
        assert!(cards.projects_natural_height() > height);
        let expanded_height = cards.projects_natural_height();
        cards
            .config
            .widget_sizes
            .insert("projects".into(), [width, expanded_height]);
        native.size = Size::new(width, expanded_height);
        native.capture(
            cards.projects_card(),
            &theme,
            &format!("utility-projects-expanded-{width}"),
        );
        for path in ["/projects/atlas", "/worktrees/atlas-layout"] {
            let bounds = native.bounds(cards.projects_card(), &format!("project-checkout:{path}"));
            let messages = click(&mut native, &cards, Widget::Projects, bounds.center());
            assert!(
                matches!(messages.as_slice(), [Message::OpenCheckout(target)] if target == path),
                "{messages:?}"
            );
        }
        let _ = cards.update(Message::Projects(
            cards.config.project_roots.clone(),
            Ok(cards.projects.clone().unwrap()),
        ));
        assert_eq!(
            cards.project_disclosures.get("repository:atlas"),
            Some(&true)
        );
    }
    // A short card opens the selected repository in the reader and keeps its own summary.
    cards.project_disclosures.clear();
    cards
        .config
        .widget_sizes
        .insert("projects".into(), [360., 178.]);
    let mut compact = Native::new(Size::new(360., 178.));
    let branches = compact.bounds(cards.projects_card(), "project-branches:repository:atlas");
    let actions = click(&mut compact, &cards, Widget::Projects, branches.center());
    assert!(matches!(actions.as_slice(), [Message::ReadProjectGroup(_)]));
    let _ = cards.update(actions[0].clone());
    assert!(cards.reading_window.is_some_and(|(_, widget)| widget == Widget::Projects));
    compact.bounds(cards.projects_card(), "project-branches:repository:atlas");
    reader.bounds(cards.full_projects(), "project-checkout:/worktrees/atlas-layout");
    let _ = cards.update(Message::Projects(
        cards.config.project_roots.clone(),
        Ok(ProjectsData::default()),
    ));
    assert!(cards.project_disclosures.is_empty());
}

#[test]
fn ram_categories_and_optional_swap_fit_the_smallest_card() {
    let (mut cards, _) = Cards::init(
        Core::default(),
        Config {
            enabled_widgets: vec![],
            ..Default::default()
        },
    );
    cards.config.devbox.swap = true;
    cards.config.devbox.gpu = false;
    cards.config.devbox.network = false;
    cards.config.devbox.uptime = false;
    cards.config.devbox.services = false;
    cards.metrics.cpu = 18.;
    cards.metrics.cpu_temperature = Some(46.);
    cards.metrics.disk = Some((112.4, 256.));
    cards.metrics.swap = Some((0.2, 8.));
    let height = cards.devbox_natural_height().max(180.);
    for width in [300., 360.] {
        cards
            .config
            .widget_sizes
            .insert("devbox".into(), [width, height]);
        let mut native = Native::new(Size::new(width, height));
        for (used, cache, free, swap) in [
            (7.9, 20., 2.7, (0.2, 8.)),
            (512.1, 256.7, 255.2, (128.0, 512.0)),
        ] {
            cards.metrics.memory_total = used + cache + free;
            cards.metrics.memory_used = used;
            cards.metrics.memory_cache = cache;
            cards.metrics.memory_free = free;
            cards.metrics.swap = Some(swap);
            for show_cache in [true, false] {
                cards.config.devbox.memory_cache = show_cache;
                let ram = native.bounds(cards.devbox(), "ram-summary");
                let swap = native.bounds(cards.devbox(), "swap-summary");
                assert!(
                    ram.height <= 16. && swap.height < ram.height,
                    "Swap must stay smaller: {ram:?} {swap:?}"
                );
                assert!(
                    (ram.center_y() - swap.center_y()).abs() <= 1.,
                    "Swap belongs on the RAM row"
                );
                assert!(swap.x >= 58. && swap.x + swap.width + 4. <= ram.x);
                assert!(
                    ram.x + ram.width <= width - 18.,
                    "Inline readings must fit the card"
                );
                native.capture(
                    cards.devbox(),
                    &cosmic::Theme::dark(),
                    &format!("compact-system-{width}-{}-{show_cache}", used as u32),
                );
            }
        }
    }
}

#[test]
fn dew_point_weather_details_fit_and_missing_readings_stay_hidden() {
    let mut config = Config::default();
    let mut weather: Weather = serde_json::from_value(serde_json::json!({
        "current":{"temperature_2m":-10.0,"apparent_temperature":-15.0,"weather_code":2,
            "wind_speed_10m":100.0,"relative_humidity_2m":100.0,"dew_point_2m":-25.4,"is_day":1},
        "daily":{"time":[],"temperature_2m_max":[],"temperature_2m_min":[],
            "weather_code":[],"precipitation_probability_max":[]}
    }))
    .unwrap();
    assert!(weather_dew_point(&config, &weather.current).is_none());
    config.weather.show_dew_point = true;
    assert_eq!(
        weather_dew_point(&config, &weather.current).as_deref(),
        Some("Dew point -25°")
    );
    for width in [300., 360.] {
        let mut native = Native::new(Size::new(width, 180.));
        let details = native.bounds(
            weather_view(&config, Some(&weather), None, false, 180.),
            "weather-details",
        );
        assert!(details.x >= 0. && details.x + details.width <= width);
        assert!(
            details.height <= 31.,
            "Details fit at most two lines: {details:?}"
        );
        native.capture(
            weather_view(&config, Some(&weather), None, false, 180.),
            &cosmic::Theme::dark(),
            &format!("dew-point-weather-{width}"),
        );
    }
    weather.current.dew_point_2m = Some(-0.1);
    assert_eq!(
        weather_dew_point(&config, &weather.current).as_deref(),
        Some("Dew point 0°")
    );
    for reading in [None, Some(f64::NAN), Some(f64::INFINITY)] {
        weather.current.dew_point_2m = reading;
        assert!(weather_dew_point(&config, &weather.current).is_none());
    }
}

#[test]
fn old_weather_and_partial_forecasts_stay_readable_at_minimum_width() {
    let now = Local::now();
    let (mut cards, _) = Cards::init(
        Core::default(),
        Config {
            enabled_widgets: vec![],
            ..Default::default()
        },
    );
    cards.config.location = Some(Location {
        name: "Lisbon".into(),
        latitude: 38.72,
        longitude: -9.14,
        timezone: None,
    });
    cards.weather_at = Some((now - Days::days(2)).to_rfc3339());
    cards.weather_error = true;
    cards.weather = Some(serde_json::from_value(serde_json::json!({
        "current":{"temperature_2m":18.0,"apparent_temperature":17.0,"weather_code":2,
            "wind_speed_10m":9.0,"relative_humidity_2m":62.0,"is_day":1},
        "daily":{"time":(0..3).map(|offset| (now.date_naive()-Days::days(2)+Days::days(offset)).to_string()).collect::<Vec<_>>(),
            "temperature_2m_max":[21.0,20.0],"temperature_2m_min":[14.0,13.0],
            "weather_code":[2,3,3],"precipitation_probability_max":[10.0,20.0,null]}
    })).unwrap());
    cards
        .config
        .widget_sizes
        .insert("weather".into(), [300., 180.]);
    let mut native = Native::new(Size::new(300., 180.));
    native.capture(
        cards.weather_card(),
        &cosmic::Theme::dark(),
        "utility-weather-saved-300",
    );
}

/// Render the actual widgets together: transparent text and translucent cards
/// need to be judged on the wallpaper, not against an empty test surface.
#[test]
fn widgets_remain_readable_on_a_vivid_wallpaper() {
    use cosmic::iced::widget::{pin, stack};
    let (mut cards, _) = Cards::init(
        Core::default(),
        Config {
            enabled_widgets: vec![],
            ..Default::default()
        },
    );
    let now = Local::now();
    cards.config.theme = "teal".into();
    cards.config.glance.enabled = true;
    cards.config.glance.show_tomorrow = false;
    cards.config.glance.density = crate::config::GlanceDensity::Compact;
    cards.config.devbox.swap = true;
    cards.config.devbox.uptime = false;
    cards.config.devbox.services = false;
    cards.config.location = Some(Location {
        name: "Lisbon".into(),
        latitude: 38.72,
        longitude: -9.14,
        timezone: None,
    });
    cards.weather = Some(serde_json::from_value(serde_json::json!({
        "current":{"temperature_2m":20.0,"apparent_temperature":20.0,"weather_code":2,
            "wind_speed_10m":9.0,"relative_humidity_2m":62.0,"is_day":1},
        "daily":{"time":[now.date_naive().to_string()], "temperature_2m_max":[22.0],
            "temperature_2m_min":[14.0],"weather_code":[2],"precipitation_probability_max":[10.0]}
    })).unwrap());
    cards.calendar = Some(CalendarData {
        month: now.format("%Y-%m").to_string(),
        updated_at: now.to_rfc3339(),
        events: vec![
            CalendarEvent {
                meeting_url: Some("https://meet.google.com/example".into()),
                ..meeting(
                    "Design review",
                    now + Days::minutes(9),
                    now + Days::minutes(39),
                )
            },
            meeting(
                "Project planning",
                now + Days::hours(1),
                now + Days::minutes(90),
            ),
            meeting(
                "Release checklist",
                now + Days::hours(2),
                now + Days::minutes(150),
            ),
        ],
        ..Default::default()
    });
    cards.calendar_today = cards.calendar.clone();
    cards.projects = Some(ProjectsData {
        updated_at: now.to_rfc3339(),
        projects: vec![
            checkout("/projects/atlas", "main", 3),
            checkout("/projects/atlas-design", "design", 0),
        ],
    });
    cards.metrics.cpu = 6.;
    cards.metrics.cpu_temperature = Some(48.);
    cards.metrics.memory_total = 30.7;
    cards.metrics.memory_used = 16.5;
    cards.metrics.memory_cache = 11.5;
    cards.metrics.memory_free = 2.7;
    cards.metrics.swap = Some((0., 20.));
    cards.metrics.disk = Some((214.4, 219.));
    cards.metrics.network = Some(data::NetworkMetrics {
        download: Some(146432.),
        upload: Some(19456.),
        interfaces: 1,
    });
    cards.metrics.gpus = vec![data::GpuMetrics {
        name: "Cezanne".into(),
        utilization: Some(7.),
        temperature: Some(35.),
        memory: Some((472446402, 536870912)),
        ..Default::default()
    }];
    let devbox_height = cards.devbox_natural_height();
    let projects_height = cards.projects_natural_height();
    cards
        .config
        .widget_sizes
        .insert("devbox".into(), [360., devbox_height]);
    cards
        .config
        .widget_sizes
        .insert("projects".into(), [360., projects_height]);
    let wallpaper =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/wallpapers/teal.jpg");
    let scene = stack(vec![
        cosmic::widget::image(cosmic::widget::image::Handle::from_path(wallpaper))
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(cosmic::iced::ContentFit::Cover)
            .into(),
        pin(cards.glance()).position(Point::new(24., 46.)).into(),
        pin(cards.devbox()).position(Point::new(896., 48.)).into(),
        pin(cards.projects_card())
            .position(Point::new(896., 56. + devbox_height))
            .into(),
    ])
    .width(Length::Fill)
    .height(Length::Fill);
    let mut native = Native::new(Size::new(1280., 720.));
    native.capture(
        scene.into(),
        &cosmic::Theme::dark(),
        "widgets-on-teal-wallpaper",
    );
}

#[test]
fn calendar_details_and_private_mode_work_in_both_agendas() {
    let (mut cards, _) = Cards::init(
        Core::default(),
        Config {
            enabled_widgets: vec![],
            ..Default::default()
        },
    );
    let today = Local::now().date_naive();
    let event = CalendarEvent {
        title: "Release planning".into(),
        start: today.to_string(),
        end: (today + Days::days(1)).to_string(),
        all_day: true,
        calendar_name: "Work".into(),
        description: "Review the next milestone and the open questions.".into(),
        location: "Meeting room".into(),
        meeting_url: Some("https://meet.google.com/fixture".into()),
        ..Default::default()
    };
    cards.calendar = Some(CalendarData {
        month: today.format("%Y-%m").to_string(),
        events: vec![event.clone()],
        ..Default::default()
    });
    cards.calendar_today = cards.calendar.clone();
    cards.config.calendar_show_tomorrow = true;
    let key = event.details_key();
    let height = cards.calendar_natural_height();
    let _ = cards.update(Message::AgendaLink(Widget::Glance, key.clone()));
    assert!(cards.event_details_open(&event));
    assert_eq!(cards.calendar_natural_height(), height, "details leave the desktop still");
    let (id, source) = cards.reading_window.expect("an event opens its own reading window");
    assert_eq!(source, Widget::Glance);
    let mut native = Native::new(Size::new(360., 600.));
    native.capture(
        cards.view_window(id),
        &cosmic::Theme::dark(),
        "calendar-event-details",
    );
    for density in [
        crate::config::GlanceDensity::Compact,
        crate::config::GlanceDensity::Comfortable,
    ] {
        cards.config.glance.density = density;
        native.capture(
            cards.glance(),
            &cosmic::Theme::dark(),
            &format!("calendar-glance-{density:?}"),
        );
    }
    let escape = || Message::KeyInput(
        id,
        cosmic::iced::keyboard::Key::Named(cosmic::iced::keyboard::key::Named::Escape),
        cosmic::iced::keyboard::Modifiers::default(),
    );
    let _ = cards.update(escape());
    assert!(!cards.event_details_open(&event));
    assert_eq!(cards.reading_window, Some((id, Widget::Glance)));
    let _ = cards.update(escape());
    assert!(cards.reading_window.is_none());
    cards.config.calendar_private = true;
    let _ = cards.update(Message::Open(key));
    assert!(!cards.event_details_open(&event));
    let spans = glance::agenda_spans_private(&event, Color::WHITE, Color::WHITE, true);
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].text, "Busy");
    assert!(spans[0].link.is_none());
    native.capture(
        cards.calendar_card(),
        &cosmic::Theme::dark(),
        "calendar-busy",
    );
}

#[test]
fn times_follow_the_clocks_24_hour_switch() {
    let afternoon = Local.with_ymd_and_hms(2026, 10, 19, 14, 5, 0).unwrap();
    let event = crate::data::CalendarEvent {
        start: afternoon.to_rfc3339(),
        end: (afternoon + chrono::Duration::minutes(55)).to_rfc3339(),
        ..Default::default()
    };
    assert_eq!(event.time_label(true), "14:05");
    assert_eq!(event.time_label(false), "2:05 PM");
    assert_eq!(event.end_label(true), "15:00");
    assert_eq!(event.end_label(false), "3:00 PM");
    let all_day = crate::data::CalendarEvent {
        all_day: true,
        ..event.clone()
    };
    assert_eq!(all_day.time_label(false), "All day");
    assert_eq!(all_day.end_label(false), "");
    let now = afternoon + chrono::Duration::hours(1);
    let at = afternoon.to_rfc3339();
    assert_eq!(timestamp_text(Some(&at), false, now, false), "2:05 PM");
    assert_eq!(
        timestamp_text(
            Some(&(afternoon - Days::days(3)).to_rfc3339()),
            false,
            now,
            false
        ),
        "Oct 16 · 2:05 PM"
    );
    // The island reads the same choice from the saved file. Until there is
    // one, COSMIC's own format counts.
    let dir = crate::test_env::TempPath::new("clock-format");
    let path = dir.join("config.json");
    let mut read = Vec::new();
    for text in [
        None,
        Some(r#"{"clock":{"format_24h":false}}"#),
        Some(r#"{"clock":{"format_24h":true}}"#),
        Some(r#"{"clock":{"format_24h":null}}"#),
        Some("{ broken"),
    ] {
        if let Some(text) = text {
            std::fs::write(&path, text).unwrap();
        }
        read.push([false, true].map(|cosmic| {
            crate::config::time_format::format_24h_at(Some(&path), cosmic)
        }));
    }
    assert_eq!(
        read,
        [
            [false, true],
            [false, false],
            [true, true],
            [false, true],
            [false, true]
        ]
    );
}

#[tokio::test]
async fn project_command_launches_with_checkout_path_and_working_directory() {
    use cosmic::iced::futures::StreamExt;
    let checkout = std::env::temp_dir().join(format!("halcyon checkout $; {}", std::process::id()));
    std::fs::create_dir(&checkout).unwrap();
    let (mut cards, _) = Cards::init(
        Core::default(),
        Config {
            enabled_widgets: vec![],
            project_open_command: "/usr/bin/false".into(),
            project_open_commands: [("atlas".into(), "/usr/bin/ln -s {path} opened".into())].into(),
            ..Default::default()
        },
    );
    let path = checkout.to_str().unwrap();
    let main = self::checkout("/projects/atlas", "main", 0);
    let mut other = self::checkout("/other/atlas", "main", 0);
    other.repository_id = "other".into();
    cards.projects = Some(ProjectsData {
        updated_at: Local::now().to_rfc3339(),
        projects: vec![main, self::checkout(path, "dev", 1), other],
    });
    assert_eq!(
        cards.checkout_command("/projects/atlas"),
        cards.checkout_command(path)
    );
    assert_eq!(cards.checkout_command("/other/atlas"), "/usr/bin/false");
    cards
        .config
        .project_open_commands
        .insert("other".into(), String::new());
    assert_eq!(cards.checkout_command("/other/atlas"), "");
    let task = cards.update(Message::OpenCheckout(path.into()));
    let mut stream = cosmic::iced::runtime::task::into_stream(task).unwrap();
    let mut completed = false;
    while let Some(action) = stream.next().await {
        if let cosmic::iced::runtime::Action::Output(cosmic::Action::App(
            Message::ControlFinished(_, result),
        )) = action
        {
            result.unwrap();
            completed = true;
        }
    }
    assert!(completed);
    assert_eq!(
        std::fs::read_link(checkout.join("opened")).unwrap(),
        checkout
    );
    std::fs::remove_dir_all(checkout).unwrap();
}

#[test]
fn resume_work_button_targets_the_branch_and_respects_the_switch() {
    let (mut cards, _) = Cards::init(
        Core::default(),
        Config {
            enabled_widgets: vec![],
            ..Default::default()
        },
    );
    cards.projects = Some(ProjectsData {
        updated_at: Local::now().to_rfc3339(),
        projects: vec![
            checkout("/repo/main", "main", 0),
            checkout("/repo/worktree", "dev", 2),
        ],
    });
    cards
        .project_disclosures
        .insert("repository:atlas".into(), true);
    let mut native = Native::new(Size::new(520., 480.));
    assert!(
        native
            .try_bounds(cards.full_projects(), "resume-checkout:/repo/main")
            .is_none()
    );
    cards
        .config
        .project_open_commands
        .insert("atlas".into(), "code {path}".into());
    let mut menu = Native::new(Size::new(520., 360.));
    let point = menu
        .bounds(cards.full_projects(), "project-checkout:/repo/worktree")
        .center();
    menu.capture_hover(
        cards.full_projects(),
        &cosmic::Theme::dark(),
        point,
        "project-launcher-hint",
    );
    menu.capture_hover(
        cards.full_projects(),
        &cosmic::Theme::light(),
        point,
        "project-launcher-hint-light",
    );
    // A row intercepts the card's right-click, opening exactly one menu.
    let (messages, _) = menu.event(
        cards.with_menu(Widget::Projects, cards.full_projects()),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)),
        point,
    );
    assert!(
        matches!(&messages[..], [Message::CheckoutMenu(path)] if path == "/repo/worktree"),
        "{messages:?}"
    );
    let _ = cards.update(messages[0].clone());
    let mut popup = Native::new(Size::new(220., 350.));
    for id in [
        "project-menu-files",
        "project-menu-path",
        "widget-menu-settings",
        "widget-menu-hide",
    ] {
        popup.bounds(cards.widget_menu_view(Widget::Projects), id);
    }
    assert!(
        popup
            .try_bounds(
                cards.widget_menu_view(Widget::Projects),
                "project-menu-resume"
            )
            .is_none()
    );
    let _ = cards.close_widget_menu();
    assert!(cards.menu_checkout.is_none());
    let reader = cosmic::iced::window::Id::unique();
    cards.reading_window = Some((reader, Widget::Projects));
    let previous = POINTER.lock().unwrap().replace((reader, point));
    let _ = cards.update(messages[0].clone());
    *POINTER.lock().unwrap() = previous;
    let mut popup = Native::new(Size::new(220., 120.));
    let view = || cards.widget_menu_view(Widget::Projects);
    assert!(popup.try_bounds(view(), "widget-menu-hide").is_none());
    let copy = popup.bounds(view(), "project-menu-path");
    assert!(popup.bounds(view(), "widget-menu-settings").y + 36. <= popup.size.height);
    popup.capture(view(), &cosmic::Theme::dark(), "project-launcher-menu");
    let mut actions = Vec::new();
    for event in [
        mouse::Event::ButtonPressed(mouse::Button::Left),
        mouse::Event::ButtonReleased(mouse::Button::Left),
    ] {
        actions.extend(popup.event(view(), Event::Mouse(event), copy.center()).0);
    }
    assert!(matches!(
        &actions[..],
        [Message::WidgetMenuPick(layout::MenuPick::ProjectPath)]
    ));
    let _ = cards.update(actions[0].clone());
    assert!(cards.menu.is_none());
    cards.reading_window = None;
    cards.config.project_resume_enabled = true;
    assert!(native.duplicate_ids(cards.full_projects()).is_empty());
    for path in ["/repo/main", "/repo/worktree"] {
        let button = native.bounds(cards.full_projects(), &format!("resume-checkout:{path}"));
        assert!(native.focus_stops(cards.full_projects()).contains(&button));
        let mut messages = Vec::new();
        for event in [
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            messages.extend(
                native
                    .event(cards.full_projects(), Event::Mouse(event), button.center())
                    .0,
            );
        }
        assert!(
            matches!(&messages[..], [Message::ResumeCheckout(p)] if p == path),
            "{messages:?}"
        );
    }
}

#[tokio::test]
async fn resume_work_opens_editor_and_terminal_in_the_selected_checkout() {
    use cosmic::iced::futures::StreamExt;
    use std::os::unix::fs::PermissionsExt;
    // Give just the child process the mock launchers, and isolate its preferences.
    const CHILD: &str = "HALCYON_RESUME_TEST_DIR";
    let Some(dir) = std::env::var_os(CHILD).map(std::path::PathBuf::from) else {
        let dir = crate::test_env::TempPath::new("resume-work");
        let bin = dir.join("bin");
        std::fs::create_dir(&bin).unwrap();
        for name in ["cosmic-term", "code"] {
            let program = bin.join(name);
            std::fs::write(
                &program,
                format!("#!/bin/sh\nprintf '%s\\n' \"$PWD\" \"$@\" > {name}.args\n"),
            )
            .unwrap();
            std::fs::set_permissions(program, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "app::utility_tests::resume_work_opens_editor_and_terminal_in_the_selected_checkout"])
            .env(CHILD, dir.root()).env("HOME",dir.root()).env("XDG_STATE_HOME",dir.join("state"))
            .env("XDG_CONFIG_HOME",dir.join("config")).env("DESKTOP_CARDS_CONFIG",dir.join("prefs.json"))
            .env("PATH",bin).status().unwrap();
        assert!(status.success());
        return;
    };
    let checkout = dir.join("a checkout $; test");
    std::fs::create_dir(&checkout).unwrap();
    let path = checkout.to_string_lossy().into_owned();
    let (mut cards, _) = Cards::init(
        Core::default(),
        Config {
            enabled_widgets: vec![],
            ..Default::default()
        },
    );
    let disabled = cards.resume_checkout(path.clone());
    assert!(cosmic::iced::runtime::task::into_stream(disabled).is_none());
    cards.config = Config::save_changes(serde_json::json!({"project_resume_enabled": true})).unwrap();
    cards.projects = Some(ProjectsData {
        updated_at: Local::now().to_rfc3339(),
        projects: vec![self::checkout(&path, "dev", 1)],
    });
    cards.config.project_open_commands.insert("atlas".into(), "code {path}".into());
    let automatic = cards.update(Message::ResumeCheckout(path.clone()));
    assert!(cards.resume_picker.is_none());
    assert!(cosmic::iced::runtime::task::into_stream(automatic).is_some());
    cards.config.project_open_command = "code {path}".into();
    cards.config.project_open_commands.insert("atlas".into(), String::new());
    let _ = cards.update(Message::ResumeCheckout(path.clone()));
    assert!(cards.resume_picker.is_none());
    cards.config.project_open_command.clear();
    cards.config.project_open_commands.clear();
    let _ = cards.update(Message::ResumeCheckout(path.clone()));
    assert!(cards.resume_picker.is_some());
    assert!(!checkout.join("code.args").exists());
    let task = cards.update(Message::ResumeWithEditor("code {path}".into()));
    let mut stream = cosmic::iced::runtime::task::into_stream(task).unwrap();
    let mut launched = 0;
    while let Some(action) = stream.next().await {
        if let cosmic::iced::runtime::Action::Output(cosmic::Action::App(msg)) = action {
            match msg {
                Message::ControlFinished(_, result) => {
                    result.unwrap();
                    launched += 1;
                }
                Message::ConfigSaved(saved) => {
                    saved.result.unwrap();
                }
                _ => {}
            }
        }
    }
    assert_eq!(launched, 2);
    assert_eq!(
        std::fs::read_to_string(checkout.join("code.args")).unwrap(),
        format!("{path}\n{path}\n")
    );
    assert_eq!(
        std::fs::read_to_string(checkout.join("cosmic-term.args")).unwrap(),
        format!("{path}\n--working-directory\n{path}\n")
    );
    let prefs = Config::load();
    assert_eq!(prefs.project_resume_editor, "code {path}");
    assert!(prefs.project_open_command.is_empty());
}
