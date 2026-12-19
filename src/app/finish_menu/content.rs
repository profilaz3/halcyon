//! Only edit fields the person can see. The same fields back Settings.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(super) struct Field {
    pub label: &'static str,
    pub key: &'static str,
    pub value: bool,
    pub available: bool,
}

impl Field {
    fn new(label: &'static str, key: &'static str, value: bool) -> Self {
        Self {
            label,
            key,
            value,
            available: true,
        }
    }

    pub fn write(self, value: &mut serde_json::Value, widget: Widget, next: bool) {
        let section = match widget {
            Widget::Calendar | Widget::Projects => value,
            _ => &mut value[widget.key()],
        };
        if widget == Widget::Glance {
            section["initialized"] = true.into();
        }
        section[self.key] = next.into();
    }
}

pub(super) fn fields(c: &Config, widget: Widget) -> Vec<Field> {
    use Widget::*;
    let f = Field::new;
    let mut rows = match widget {
        Music => vec![
            f("Album art", "show_artwork", c.music.show_artwork),
            f("Album glow", "album_light", c.music.album_light),
            f("Track progress", "show_progress", c.music.show_progress),
        ],
        Calendar => vec![
            f("Week ahead", "calendar_show_week", c.calendar_show_week),
            f("All-day events", "calendar_all_day", c.calendar_all_day),
            f("Event colors", "calendar_colors", c.calendar_colors),
            f(
                "Locations",
                "calendar_show_location",
                c.calendar_show_location,
            ),
            f(
                "Hide finished events",
                "calendar_hide_finished",
                c.calendar_hide_finished,
            ),
            f("Hide event details", "calendar_private", c.calendar_private),
        ],
        Clock => vec![
            f("Date", "show_date", c.clock.show_date),
            f("24-hour time", "format_24h", c.clock.format_24h),
        ],
        Glance => vec![
            f("Time", "show_clock", c.glance.show_clock),
            f("Weather", "show_weather", c.glance.show_weather),
            f("Calendar", "show_calendar", c.glance.show_calendar),
        ],
        Weather => vec![
            f("Fahrenheit and mph", "fahrenheit", c.weather.fahrenheit),
            f("Dew point", "show_dew_point", c.weather.show_dew_point),
            f(
                "Weather artwork",
                "outlook_artwork",
                c.weather.outlook_artwork,
            ),
            f("High and low", "outlook_range", c.weather.outlook_range),
            f("Forecast", "outlook_forecast", c.weather.outlook_forecast),
        ],
        Devbox => vec![
            f("CPU", "cpu", c.devbox.cpu),
            f("Memory", "memory", c.devbox.memory),
            f("Disk", "disk", c.devbox.disk),
            f("Network", "network", c.devbox.network),
            f("GPU", "gpu", c.devbox.gpu),
            f("Power", "power", c.devbox.power),
            f("Uptime", "uptime", c.devbox.uptime),
        ],
        Projects => vec![f(
            "Resume work button",
            "project_resume_enabled",
            c.project_resume_enabled,
        )],
        Focus => vec![
            f("Round notifications", "notify", c.focus.notify),
            f(
                "Start breaks automatically",
                "auto_start_breaks",
                c.focus.auto_start_breaks,
            ),
        ],
        Devices => vec![f("Hide device names", "hide_names", c.devices.hide_names)],
        Notes => vec![f("Split headings into pages", "pages", c.notes.pages)],
        Messages => vec![f("Show message text", "show_text", c.messages.show_text)],
        Folder => vec![f("Hidden files", "show_hidden", c.folder.show_hidden)],
        Markets => vec![
            f("Price change", "show_change", c.markets.show_change),
            f("Chart", "show_chart", c.markets.show_chart),
            f("Date", "show_date", c.markets.show_date),
            f("Source and details", "show_details", c.markets.show_details),
        ],
        Tiles => vec![f("Last updated", "show_updated", c.tiles.show_updated)],
        Mixer | Storage | Github | Network | Clipboard | Countdown | Habits | Briefing
        | QuickLaunch | Scratchpad => {
            let (label, key, value) = crate::widgets::display_option(c, widget)
                .expect("a display switch for this widget");
            vec![f(label, key, value)]
        }
    };
    if (widget == Devbox && c.recipes.devbox.is_some())
        || (widget == Music && c.recipes.music.is_some())
    {
        return Vec::new();
    }
    if widget == Music && c.music.visualizer.circle != crate::tools::visualizer::Circle::Off {
        rows.retain(|r| r.key != "show_artwork" && r.key != "album_light");
    }
    if widget == Weather && c.weather.layout != crate::config::WeatherLayout::Outlook {
        rows.retain(|r| !r.key.starts_with("outlook_"));
    }
    if matches!(widget, Glance | Devbox) && rows.iter().filter(|r| r.value).count() == 1 {
        for row in &mut rows {
            row.available = !row.value;
        }
    }
    rows
}

#[test]
fn quick_editor_content_updates_the_actual_config_key_for_each_widget() {
    for widget in Widget::ALL {
        let cfg = Config::default();
        let switches = fields(&cfg, widget);
        assert!(!switches.is_empty(), "{widget:?}");
        for field in switches.into_iter().filter(|f| f.available) {
            let mut value = serde_json::json!({"future": {"unrelated": true}});
            let before = value.clone();
            field.write(&mut value, widget, !field.value);
            crate::desktop::actions::preference_patch(&before, &value)
                .unwrap_or_else(|e| panic!("{widget:?} {} cannot be saved: {e}", field.key));
            crate::desktop::actions::preference_patch(&value, &before)
                .unwrap_or_else(|e| panic!("{widget:?} {} cannot be undone: {e}", field.key));
            let edited = Config::from_saved_value(value.clone()).unwrap();
            assert_eq!(
                fields(&edited, widget)
                    .into_iter()
                    .find(|f| f.key == field.key)
                    .unwrap()
                    .value,
                !field.value,
                "{widget:?} {}",
                field.key
            );
            assert_eq!(value["future"]["unrelated"], true);
        }
    }
}
