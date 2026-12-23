//! Settings examples reuse the actual desktop cards. These fixed readings are
//! illustrative: no samplers, services, filesystem reads or network requests.
use super::history::MetricHistories;
use super::*;
use crate::data::{GpuMetrics, NetworkMetrics};
use std::sync::OnceLock;

pub(in crate::app) struct MonitorSample {
    pub(in crate::app) metrics: Metrics,
    histories: MetricHistories,
}

pub(in crate::app) fn monitor_sample() -> &'static MonitorSample {
    static SAMPLE: OnceLock<MonitorSample> = OnceLock::new();
    SAMPLE.get_or_init(|| {
        let metrics = Metrics {
            cpu: 26.,
            cpu_sampled: true,
            cpu_temperature: Some(48.),
            memory_used: 8.2,
            memory_cache: 7.6,
            memory_free: 16.2,
            memory_total: 32.,
            memory_sampled: true,
            swap: Some((0.3, 4.)),
            disk: Some((166., 512.)),
            network: Some(NetworkMetrics {
                download: Some(2.4 * 1_048_576.),
                upload: Some(128. * 1024.),
                interfaces: 1,
            }),
            gpus: vec![GpuMetrics {
                id: "settings-sample-gpu".into(),
                name: String::new(),
                utilization: Some(18.),
                utilization_at: None,
                memory: Some((2_147_483_648, 8_589_934_592)),
                temperature: Some(46.),
                asleep: false,
            }],
            power: Some(crate::data::power::Power::example()),
            uptime: "3h 24m".into(),
            services: vec![
                (
                    crate::config::Watched::UserUnit {
                        name: "syncthing.service".into(),
                    },
                    crate::data::ServiceState::Running,
                ),
                (
                    crate::config::Watched::Container {
                        name: "postgres".into(),
                    },
                    crate::data::ServiceState::Running,
                ),
                (
                    crate::config::Watched::Port { port: 11434 },
                    crate::data::ServiceState::Stopped,
                ),
            ],
            measured: true,
        };
        let histories = MetricHistories::settings_sample(&metrics);
        MonitorSample { metrics, histories }
    })
}

/// Callers label this as sample data and ignore its desktop actions. Width is
/// supplied by the enclosing Settings preview; the card uses automatic height.
pub(crate) fn settings_devbox_preview(config: &Config) -> Element<'static, Message> {
    if let Some(recipe) = &config.recipes.devbox {
        return recipe::system::sample(config, recipe, false, [360., recipe.natural_height()]);
    }
    let height = devbox::natural_height(config, monitor_sample().metrics.gpus.len());
    settings_devbox_preview_at(config, height)
}

/// Show the same metric rows and overflow control as the resized desktop card.
pub(crate) fn settings_devbox_preview_at(
    config: &Config,
    height: f32,
) -> Element<'static, Message> {
    let sample = monitor_sample();
    devbox::view(config, &sample.metrics, &sample.histories, height)
}

/// This computer's readings on the System monitor page, drawn like the card
/// on the desktop. Its page asks for one only while it is open.
#[derive(Default)]
pub(crate) struct LiveMonitor {
    sampler: data::Sampler,
    metrics: Metrics,
    histories: MetricHistories,
    reading: bool,
}
pub(crate) type MonitorReading = (data::Sampler, Metrics);

impl LiveMonitor {
    /// The next reading, unless one is still being taken.
    pub(crate) fn read(
        &mut self,
        config: &Config,
    ) -> Option<impl Future<Output = Option<Box<MonitorReading>>> + Send + use<>> {
        if std::mem::replace(&mut self.reading, true) {
            return None;
        }
        let mut sampler = self.sampler.clone();
        let previous = self.metrics.clone();
        let preferences = config.devbox_sampling().into_owned();
        Some(async move {
            tokio::task::spawn_blocking(move || {
                let mut metrics = sampler.sample(&previous, &preferences);
                if !previous.measured {
                    // Processor and network use compare two counts.
                    std::thread::sleep(Duration::from_millis(250));
                    metrics = sampler.sample(&metrics, &preferences);
                }
                Box::new((sampler, metrics))
            })
            .await
            .ok()
        })
    }
    pub(crate) fn finish(&mut self, reading: Option<Box<MonitorReading>>, config: &Config) {
        self.reading = false;
        if let Some(reading) = reading {
            (self.sampler, self.metrics) = *reading;
            self.histories
                .record(&self.metrics, &config.devbox_sampling(), true);
        }
    }
    pub(crate) fn view(&self, config: &Config) -> Element<'_, Message> {
        if let Some(recipe) = &config.recipes.devbox {
            let size = [360., recipe.natural_height()];
            return recipe::system::local(config, recipe, &self.metrics, size);
        }
        let height = devbox::natural_height(config, self.metrics.gpus.len());
        devbox::view(config, &self.metrics, &self.histories, height)
    }
}

/// The desktop week header and a bounded agenda of sample events. Miniatures
/// must not read an account, meeting titles, or the live widget's browsing state.
pub(crate) fn settings_calendar_preview_at(
    config: &Config,
    height: f32,
    now: chrono::DateTime<Local>,
) -> Element<'static, Message> {
    let _style = crate::widget_style::scope(config);
    let today = now.date_naive();
    let p = config.palette();
    let days = Cards::overview_days(config, today);
    let header = Cards::calendar_header(config, today, &days, today, true);
    let sample = SettingsSamples::calendar_at(now);
    let count = ((height - CALENDAR_CHROME_HEIGHT).max(0.) / 34.) as usize;
    let event_h =
        ((height - CALENDAR_CHROME_HEIGHT) / count.min(sample.events.len()).max(1) as f32 - 4.)
            .clamp(30., 49.);
    let events = sample
        .events
        .iter()
        .filter(|event| days.iter().any(|day| event.on_date(*day)))
        .take(count)
        .map(|event| {
            row::with_children(vec![
                container(label(
                    event.time_label(config.clock.format_24h),
                    12.,
                    p.accent,
                ))
                .width(58.)
                .into(),
                label(
                    if config.calendar_private {
                        "Busy"
                    } else {
                        &event.title
                    },
                    15.,
                    p.foreground,
                ),
            ])
            .align_y(Alignment::Center)
            .height(event_h)
            .into()
        });
    let agenda = column::with_children(events)
        .spacing(4)
        .height(Length::Fill);
    let footer = spread(
        label("Calendar", 10., p.muted),
        action("↻", Message::RefreshCalendar, p.muted),
    );
    card_frame(
        column::with_children(vec![header, agenda.into(), footer])
            .width(Length::Fill)
            .height(Length::Fill)
            .spacing(10)
            .into(),
        p,
        config.appearance,
        Length::Fixed(height),
    )
}

/// Uses the selected city and card style, with illustrative conditions. Dates
/// follow today so an open Settings window never shows an expired sample week.
#[cfg(test)]
pub(crate) fn settings_weather_preview(config: &Config) -> Element<'static, Message> {
    settings_weather_preview_sized(config, crate::widget_presentation::WEATHER_SIZE)
}
pub(crate) fn settings_weather_preview_sized(
    config: &Config,
    size: [f32; 2],
) -> Element<'static, Message> {
    settings_weather_preview_at(config, size, Local::now())
}
pub(crate) fn settings_weather_preview_at(
    config: &Config,
    size: [f32; 2],
    now: chrono::DateTime<Local>,
) -> Element<'static, Message> {
    let weather = weather_sample(weather::forecast_day(now, None, config));
    weather::Presentation::new(
        config,
        weather::Snapshot {
            weather: Some(&weather),
            updated_at: None,
            failed: false,
        },
        now,
    )
    .view(crate::widget_presentation::Context::LocalPreview, size)
}
pub(super) fn weather_sample(today: NaiveDate) -> Weather {
    let weather = Weather {
        hourly: None,
        timezone: None,
        current: data::Current {
            temperature_2m: 21.,
            apparent_temperature: 20.,
            weather_code: 2,
            wind_speed_10m: 8.,
            relative_humidity_2m: 52.,
            dew_point_2m: Some(10.8),
            is_day: 1,
        },
        daily: data::Daily {
            time: (0..4)
                .map(|offset| (today + Days::days(offset)).format("%Y-%m-%d").to_string())
                .collect(),
            temperature_2m_max: vec![23., 22., 24., 19.],
            temperature_2m_min: vec![14., 13., 15., 12.],
            weather_code: vec![2, 3, 0, 61],
            precipitation_probability_max: vec![Some(10.), Some(25.), Some(0.), Some(75.)],
        },
    };
    weather
}

/// The desktop's own latest reading for the chosen city, as its card shows
/// it, its age included once it is old. Nothing is fetched.
pub(crate) fn settings_weather_reading_sized(
    config: &Config,
    reading: &WeatherSnapshot,
    size: [f32; 2],
) -> Element<'static, Message> {
    weather::Presentation::new(
        config,
        weather::Snapshot {
            weather: Some(&reading.weather),
            updated_at: Some(&reading.updated_at),
            failed: false,
        },
        Local::now(),
    )
    .view(crate::widget_presentation::Context::LocalPreview, size)
}
/// Projects preview needs only immutable sample readings and the chosen style.
/// The caller maps every action to Preview, so links and refresh stay inactive.
pub(crate) fn settings_projects_preview(config: &Config) -> Element<'static, Message> {
    projects_sample(config, None)
}

pub(crate) fn settings_projects_preview_at(
    config: &Config,
    size: [f32; 2],
) -> Element<'static, Message> {
    let mut preview = config.clone();
    preview
        .widget_sizes
        .insert(Widget::Projects.key().to_owned(), size);
    projects_sample(&preview, Some(size[1]))
}

fn projects_sample(config: &Config, height: Option<f32>) -> Element<'static, Message> {
    static SAMPLE: OnceLock<(ProjectsData, std::collections::BTreeMap<String, bool>)> =
        OnceLock::new();
    let (data, expanded) = SAMPLE.get_or_init(|| {
        let projects=serde_json::from_value(serde_json::json!({"updated_at": Local::now().to_rfc3339(),"projects":[{
            "path":"/sample/atlas","name":"Atlas","title":"Atlas","repository_id":"sample-atlas",
            "group":"sample", "upstream":true, "error":false,
            "branch":"main","changed":2,"untracked":0,"conflicts":0,"ahead":0,"behind":0,
            "servers":[{"port":5173,"web":true}],"recent":0.0
        },{
            "path":"/sample/studio","name":"Studio","title":"Studio","repository_id":"sample-studio",
            "group":"sample", "upstream":true, "error":false,
            "branch":"feature/gallery","changed":0,"untracked":0,"conflicts":0,"ahead":1,"behind":0,
            "servers":[],"recent":0.0
        }]})).expect("static project preview is valid");
        (projects, Default::default())
    });
    let view = projects::Presentation {
        config,
        projects: Some(data),
        projects_fetching: false,
        projects_error: false,
        project_disclosures: expanded,
    };
    view.view(
        height.unwrap_or_else(|| view.natural_height(360.)),
        height.is_some(),
    )
}

/// Offline examples for the calendar and overview; no workers,
/// account lookup, note loading, file reads or compositor tasks are started.
pub(crate) struct SettingsSamples {
    cards: Cards,
    /// The whole Daily overview card (clock, weather and agenda), shown on
    /// its page even before it is turned on.
    overview: Box<Cards>,
    /// The edge menu, open, as the desktop draws it.
    edge: Box<Cards>,
    /// The desktop's latest weather for the chosen city, shown in place of
    /// the sample weather when there is one.
    weather: Option<WeatherSnapshot>,
    /// The calendar and overview show the person's own events.
    own_events: bool,
}
impl SettingsSamples {
    pub fn new(config: &Config) -> Self {
        let mut samples = Self {
            cards: Self::build(config),
            overview: Box::new(Self::build(config)),
            edge: Box::new(Self::build(config)),
            weather: None,
            own_events: false,
        };
        samples.edge.edge.preview = true;
        samples.edge.sidebar.show(Instant::now());
        samples.edge.sidebar.progress = 1.;
        samples.update(config);
        samples
    }
    fn build(config: &Config) -> Cards {
        let core = Core::default();
        let ids = std::array::from_fn(|_| window::Id::unique());
        let sidebar = Sidebar::new();
        let today = Local::now().date_naive();
        let month = today.with_day(1).unwrap_or(today);
        let calendar = Some(Self::calendar());
        let weather = None::<WeatherSnapshot>;
        let calendar_refresh = Duration::from_secs(3600);
        let source = config;
        let config = config.clone();
        let cards = Cards {
            sharing: crate::screen_sharing::Mode {
                enabled: false,
                error: false,
            },
            sharing_bar: None,
            sharing_playback: sharing::Playback::Idle,
            activity: Default::default(),
            system_animations: true,
            calendar_details: None,
            core,
            ids,
            layout_editor: layout::LayoutEditor::default(),
            stack_playback: layout::StackPlayback::default(),
            workspace_frame: Default::default(),
            notice: None,
            menu: None,
            menu_checkout: None,
            finish_menu: Default::default(),
            recovery_details: false,
            restart: Default::default(),
            applying_colors: 0,
            wallpaper_watch: Default::default(),
            surface_geometry: None,
            displays: Default::default(),
            selected_output: None,
            arrange_display: None,
            pending_arrange: None,
            arrange_pick: None,
            pending_pin: None,
            pin_highlight: None,
            motion: Default::default(),
            widget_outputs: Vec::new(),
            extra_probes: Vec::new(),
            display_positions: Default::default(),
            display_sizes: Default::default(),
            fitted_cards: Default::default(),
            paused_layout: None,
            display_generation: 0,
            surface_inputs: None,
            updating: false,
            activity_dirty: false,
            config_writes: Default::default(),
            rebuild_pending: false,
            controls_open: false,
            work_area: [None; 2],
            screen_size: [1920., 1080.],
            output_known: false,
            sidebar,
            desktop_height: 360.,
            calendar_height: 360.,
            projects: None,
            projects_fetching: false,
            projects_error: false,
            projects_reserved: None,
            next_projects: Instant::now(),
            peek: None,
            look_switcher: None,
            floating_shelf: None,
            reading_window: None,
            interacting_tool: None,
            resume_picker: None,
            project_disclosures: Default::default(),
            config,
            sampler: Sampler::default(),
            metrics: Metrics::default(),
            histories: history::MetricHistories::default(),
            metrics_fetching: false,
            next_metrics: Instant::now(),
            service_fetching: false,
            next_service: Instant::now(),
            next_clock: Instant::now(),
            clock_at: Local::now(),
            next_calendar_view: Instant::now(),
            weather: weather.as_ref().map(|snapshot| snapshot.weather.clone()),
            weather_error: false,
            weather_at: weather.map(|snapshot| snapshot.updated_at),
            weather_hub: crate::providers::weather::Hub::new(
                crate::widget_presentation::Context::LocalPreview,
            ),
            weather_cache: Default::default(),
            capture_key: None,
            calendar_today: calendar.clone(),
            today_fetching: None,
            calendar_today_error: false,
            calendar_preview: true,
            next_today_calendar: Instant::now() + calendar_refresh,
            calendar_ahead: None,
            ahead_fetching: None,
            next_ahead_calendar: Instant::now() + calendar_refresh,
            calendar,
            calendar_connection: crate::calendar::Connection {
                backend: crate::calendar::Backend::Google,
                account: "sample@example.com".into(),
                ..Default::default()
            },
            calendar_error: false,
            calendar_problem: None,
            calendar_fetching: None,
            next_calendar: Instant::now(),
            month,
            selected_day: today,
            calendar_home: true,
            last_today: today,
            show_earlier: false,
            tools: tools::Tools::sample(),
            automator: crate::automation::runtime::Automator::with_store(None),
            woke_at: (Instant::now(), SystemTime::now()),
            wake_generation: 0,
            depth: Default::default(),
            rain: Default::default(),
            glass: Default::default(),
            clock_backdrop: Default::default(),
            wallpaper_color_generation: Default::default(),
            edge: Default::default(),
        };
        let _ = source;
        cards
    }
    pub(in crate::app) fn calendar() -> CalendarData {
        Self::calendar_at(Local::now())
    }
    pub(in crate::app) fn calendar_at(now: chrono::DateTime<Local>) -> CalendarData {
        CalendarData {
            month: now.format("%Y-%m").to_string(),
            updated_at: now.to_rfc3339(),
            events: [
                ("Design review", 9),
                ("Project planning", 80),
                ("Team check-in", 1500),
            ]
            .into_iter()
            .map(|(title, minutes)| CalendarEvent {
                title: title.into(),
                start: (now + Days::minutes(minutes)).to_rfc3339(),
                end: (now + Days::minutes(minutes + 30)).to_rfc3339(),
                all_day: false,
                url: String::new(),
                meeting_url: Some("https://meet.google.com/".into()),
                location: if title == "Project planning" {
                    "Studio 2".into()
                } else {
                    String::new()
                },
                ..Default::default()
            })
            .collect(),
            ..Default::default()
        }
    }
    pub fn update(&mut self, config: &Config) {
        if Local::now().date_naive() != self.cards.last_today {
            self.set_events(Vec::new());
        }
        self.update_overview(config);
        self.cards.config = config.clone();
        self.cards.config.widget_sizes.remove("calendar");
        self.cards.config.widget_sizes.remove("projects");
        self.cards.config.widget_positions.clear();
        // The Calendar editor previews the agenda part of Daily overview.
        // Its style and Tomorrow preference are those of the actual widget.
        self.cards.config.glance.show_clock = false;
        self.cards.config.glance.show_weather = false;
        self.cards.config.glance.show_calendar = true;
        self.cards
            .config
            .widget_sizes
            .insert("glance".into(), [320., 480.]);
        let height = self.cards.glance_natural_height().min(520.);
        self.cards
            .config
            .widget_sizes
            .insert("glance".into(), [320., height]);
    }
    /// The same responsive layout as the desktop. Only synthetic data and
    /// the requested viewport enter the miniature, even in a live studio.
    pub(crate) fn overview_at(
        config: &Config,
        size: [f32; 2],
        now: chrono::DateTime<Local>,
    ) -> Element<'static, Message> {
        let mut sample = Self::build(config);
        sample.config.glance.enabled = true;
        sample.config.widget_positions.clear();
        sample.config.widget_sizes.insert("glance".into(), size);
        sample.clock_at = now;
        sample.weather = Some(weather_sample(weather::forecast_day(
            Local::now(),
            None,
            config,
        )));
        sample.glance()
    }

    fn update_overview(&mut self, config: &Config) {
        let overview = &mut self.overview;
        overview.config = config.clone();
        overview.config.widget_positions.clear();
        overview.config.glance.enabled = true;
        match &self.weather {
            Some(reading) => {
                overview.weather = Some(reading.weather.clone());
                overview.weather_at = Some(reading.updated_at.clone());
            }
            None => {
                overview.weather = Some(weather_sample(weather::forecast_day(Local::now(), None, config)));
                overview.weather_at = None;
            }
        }
        overview.clock_at = Local::now();
        overview
            .config
            .widget_sizes
            .insert("glance".into(), [320., 640.]);
        let height = overview.glance_natural_height().min(560.);
        overview
            .config
            .widget_sizes
            .insert("glance".into(), [320., height]);
    }
    /// The desktop's latest weather, or `None` for the sample weather.
    pub fn set_weather(&mut self, reading: Option<WeatherSnapshot>) {
        self.weather = reading;
    }
    /// The desktop's saved events for today's month, and tomorrow's when
    /// that is the next one. Empty for the made-up events.
    pub fn set_events(&mut self, own: Vec<CalendarData>) {
        self.own_events = !own.is_empty();
        let today = Local::now().date_naive();
        let mut months = own.into_iter();
        let month = months.next().unwrap_or_else(Self::calendar);
        let ahead = months.next();
        for cards in [&mut self.cards, &mut *self.overview] {
            cards.calendar = Some(month.clone());
            cards.calendar_today = Some(month.clone());
            cards.calendar_ahead = ahead.clone();
            cards.month = today.with_day(1).unwrap_or(today);
            cards.last_today = today;
            cards.selected_day = today;
        }
    }
    pub fn own_events(&self) -> bool {
        self.own_events
    }
    /// Today's events in the calendar and in the overview.
    #[cfg(test)]
    pub fn titles(&self) -> [Vec<String>; 2] {
        let today = Local::now().date_naive();
        [&self.cards, &*self.overview].map(|cards| {
            let events = cards.glance_events(today);
            events.iter().map(|event| event.title.clone()).collect()
        })
    }
    /// The edge menu with `config`'s items; `available` says which of
    /// them can run.
    pub fn update_edge(
        &mut self,
        config: &Config,
        available: Vec<bool>,
        checking: Option<std::sync::Arc<Vec<crate::config::edge_menu::Item>>>,
    ) {
        self.edge.config = config.clone();
        self.edge.edge.available = available;
        self.edge.edge.checking = checking;
    }
    /// The open edge menu, as on the desktop, and its size.
    pub fn edge_menu_view(&self) -> (Element<'_, Message>, [f32; 2]) {
        (
            self.edge.control_rail(),
            [
                self.edge.rail_width() as f32,
                self.edge.controls_height() as f32,
            ],
        )
    }
    /// The strip on the screen edge as the desktop draws it.
    /// The menu settings the preview draws with.
    #[cfg(test)]
    pub fn edge_menu_settings(&self) -> &crate::config::edge_menu::EdgeMenu {
        &self.edge.config.edge_menu
    }
    pub fn edge_handle_view(&self) -> Element<'_, Message> {
        super::edge_compact::handle(&self.edge.config)
    }
    /// The full Daily overview card with its current sections.
    pub fn overview_view(&self) -> Element<'_, Message> {
        self.overview.glance()
    }
    pub fn calendar_view(&self) -> Element<'_, Message> {
        if self.cards.config.glance.enabled {
            self.cards.glance()
        } else {
            self.cards.calendar_card()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn miniature_calendar_respects_the_viewed_days_and_private_titles() {
        use chrono::TimeZone;
        let now = Local
            .with_ymd_and_hms(2026, 10, 19, 9, 41, 0)
            .earliest()
            .unwrap();
        let mut native = crate::native_test::Native::new(cosmic::iced::Size::new(390., 254.));
        let mut config = Config::default();
        let labels = |native: &mut crate::native_test::Native, config: &Config| {
            native.all_text(settings_calendar_preview_at(config, 254., now))
        };
        let today = labels(&mut native, &config);
        assert!(today.iter().any(|s| s == "Design review"));
        assert!(today.iter().any(|s| s == "Project planning"));
        config.calendar_show_today = false;
        config.calendar_show_tomorrow = true;
        let tomorrow = labels(&mut native, &config);
        assert!(tomorrow.iter().any(|s| s == "Tomorrow"));
        assert!(tomorrow.iter().any(|s| s == "Team check-in"));
        assert!(!tomorrow.iter().any(|s| s == "Design review"));
        config.calendar_private = true;
        let hidden = labels(&mut native, &config);
        assert!(hidden.iter().any(|s| s == "Busy"));
        assert!(!hidden.iter().any(|s| s == "Team check-in"));
    }

    #[test]
    fn offline_samples_reach_calendar_glance_and_projects_renderers() {
        let mut config = Config::default();
        config.glance.enabled = true;
        config.glance.show_tomorrow = true;
        let mut samples = SettingsSamples::new(&config);
        let today = Local::now().date_naive();
        assert_eq!(
            samples.cards.calendar.as_ref().unwrap().month,
            today.format("%Y-%m").to_string()
        );
        assert!(
            samples
                .cards
                .glance_days(today)
                .iter()
                .map(|&day| samples.cards.glance_events(day).len())
                .sum::<usize>()
                >= 2
        );
        assert_eq!(
            samples.cards.config.glance.show_tomorrow,
            config.glance.show_tomorrow
        );
        let mut native = crate::native_test::Native::new(cosmic::iced::Size::new(360., 520.));
        for combined in [true, false] {
            config.glance.enabled = combined;
            samples.update(&config);
            let pixels = native.render(samples.calendar_view(), &cosmic::Theme::dark());
            assert!(pixels.chunks_exact(4).any(|pixel| pixel[3] > 0));
        }
        // Projects now supplies its own immutable sample to the shared
        // renderer, independently of the calendar's desktop-runtime fixture.
        assert!(samples.cards.projects.is_none());
        let pixels = native.render(settings_projects_preview(&config), &cosmic::Theme::dark());
        assert!(pixels.chunks_exact(4).any(|pixel| pixel[3] > 0));
    }
}
