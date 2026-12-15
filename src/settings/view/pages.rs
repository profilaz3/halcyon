use super::*;
use cosmic::Apply;

/// Transient App settings navigation, independent of saved configuration.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AppSettingsPage {
    /// The stable Settings landing.
    #[default]
    Home,
    Operation,
    Interface,
    Privacy,
    Updates,
    /// This version's release notes, opened from Updates.
    WhatsNew,
    Help,
}

impl AppSettingsPage {
    pub const ALL: [Self; 5] = [
        Self::Operation,
        Self::Interface,
        Self::Privacy,
        Self::Updates,
        Self::Help,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Home => "App settings",
            Self::Operation => "Running and startup",
            Self::Interface => "Interface",
            Self::Privacy => "Privacy",
            Self::Updates => "Updates",
            Self::WhatsNew => "What’s new",
            Self::Help => "Help",
        }
    }

    pub fn tab_title(self) -> &'static str {
        match self {
            Self::Updates => "Updates",
            Self::Help => "Help",
            page => page.title(),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Operation => "operation",
            Self::Interface => "interface",
            Self::Privacy => "privacy",
            Self::Updates => "updates",
            Self::WhatsNew => "whats-new",
            Self::Help => "help",
        }
    }
}

/// Under the System monitor preview: Settings shows made-up readings.
const DEVBOX_SAMPLE: &str = "your computer’s own readings show on the desktop.";

pub(super) fn section<'a>(items: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    frame(
        column::with_children(items)
            .spacing(10)
            .width(Length::Fill)
            .into(),
        SURFACE,
        LINE,
        14,
    )
}

impl Settings {
    pub(super) fn widget_heading(
        &self,
        widget: Widget,
        title: &'static str,
    ) -> Element<'_, Message> {
        let status = self.widget_status(widget);
        // Every widget page says in one line what the widget is for.
        let blurb = match widget {
            Widget::Clock => "The time and date on your desktop.",
            Widget::Weather => "Today’s weather where you are.",
            Widget::Calendar => "Your next events at a glance.",
            Widget::Glance => "Clock, weather and calendar in one card.",
            Widget::Music => "What’s playing, with play and pause.",
            Widget::Notes => "A note that stays on your desktop.",
            Widget::Focus => "A timer for focused work and breaks.",
            Widget::Devices => "The battery of your headphones, mouse and phone.",
            Widget::Messages => "Your phone’s newest text messages, through KDE Connect.",
            Widget::Folder => "Recent files from a folder you choose.",
            Widget::Markets => "Stocks and currency pairs with daily charts.",
            Widget::Tiles => "Numbers and words from JSON files and web addresses.",
            Widget::Projects => "For people who write code: what changed in each project.",
            Widget::Devbox => "How busy your computer is.",
        };
        let selected = self.config.widget_selected(widget);
        let caption = if selected && !self.canvas_visible() {
            format!("{blurb}  ·  {}", status.text)
        } else {
            blurb.to_owned()
        };
        let visibility = if self.config.widget_host(widget) != widget {
            "Show in Daily overview"
        } else {
            "Show on desktop"
        };
        split(
            heading(title, &caption),
            row::with_children(vec![
                status.button(widget, self.busy),
                label(visibility, 12., MUTED),
                focus::control(
                    Some(format!("{title} · {visibility}")),
                    Some(selected),
                    toggler(selected)
                        .on_toggle(move |visible| Message::Widget(widget, visible))
                        .into(),
                ),
            ])
            .spacing(8)
            .align_y(Alignment::Center)
            .into(),
        )
    }

    /// Selection is independent of the desktop's global visibility. Daily overview
    /// owns its three section toggles; standalone widgets keep their own settings.
    pub(super) fn widgets_page(&self) -> Element<'_, Message> {
        let group = |title: &'static str, widgets: &[Widget]| -> Element<'_, Message> {
            super::group(Some(title), widgets.iter().map(|&widget| self.widget_list_row(widget)).collect())
        };
        // With Daily overview on, the trio sits indented under it as its
        // parts; otherwise they are ordinary rows like every other widget.
        let trio = [Widget::Clock, Widget::Weather, Widget::Calendar];
        let daily = if self.config.glance.enabled {
            cosmic::widget::settings::section::with_column(
                cosmic::widget::list_column().style(super::surfaces::list()).divider_padding(14),
            )
                .title("Daily overview")
                .add(self.widget_list_row(Widget::Glance))
                .add(
                    container(
                        column::with_children(
                            trio.into_iter()
                                .map(|w| self.widget_list_row(w))
                                .collect::<Vec<_>>(),
                        )
                        .spacing(8),
                    )
                    .padding([0, 0, 0, 24]),
                )
                .into()
        } else {
            group("Daily", &[Widget::Glance, Widget::Clock, Widget::Weather, Widget::Calendar])
        };
        // One column of widgets: the daily trio, then everything else.
        let more = container(group("More widgets", &Widget::MORE))
            .width(Length::Fill)
            .id("widgets-more")
            .into();
        let controls = super::group(
            None,
            vec![
                self.widget_style_link("widgets-choose-style"),
                split(
                    if self.config.widgets_visible {
                        detail("Show widgets", "Turn off to hide every widget at once")
                    } else {
                        detail_state("Show widgets", "Widgets are hidden; your choices are kept")
                    },
                    container(toggler(self.config.widgets_visible).on_toggle(Message::Desktop))
                        .id(cosmic::widget::Id::new("widgets-show-all"))
                        .into(),
                ),
            ],
        );
        // How widgets look is set with the rest of the desktop's look; each
        // row says what it is now and opens the section that sets it.
        let look = container(super::group(Some("Widget details"), self.widget_look_rows()))
            .id(cosmic::widget::Id::new("widgets-look"))
            .into();
        // How widgets behave on the desktop lives with the widgets; Halcyon’s
        // Interface tab is about this window only. The Edge menu has one row
        // here; Open now and its animation are on its own page.
        let behave = container(super::group(
            Some("How widgets behave"),
            vec![self.subpage_row(
                "Edge menu",
                "A menu at the screen edge to show, hide and reorder widgets",
                Page::EdgeMenu,
                "widgets-edge-menu",
            )],
        ))
        .id(cosmic::widget::Id::new("widgets-behave"))
        .into();
        let gap = if self.compact_widget_list() { 12 } else { 20 };
        container(column::with_children(vec![controls, daily, more, look, behave]).spacing(gap))
            .id(cosmic::widget::Id::new("desktop-widgets"))
            .into()
    }
    /// Glass, font and the day and night styles, as they are now, each a
    /// link to the section that sets it.
    fn widget_look_rows(&self) -> Vec<Element<'_, Message>> {
        use crate::settings::navigation::{
            DAY_AND_NIGHT_STYLES, SEE_THROUGH, WIDGET_FONT,
        };
        let glass = self.finish_summary(self.config.materials.widgets());
        let font = self
            .config
            .widget_font
            .clone()
            .unwrap_or_else(|| "Match style".into());
        let styles = match self.config.moments.active {
            Some(phase) => format!("Showing the {} style", phase.title().to_lowercase()),
            None => "Off".into(),
        };
        vec![
            self.link_row_state(
                "Materials",
                glass,
                Message::SearchResult(SEE_THROUGH),
                "widgets-look-glass".into(),
            ),
            self.link_row_state(
                "Widget font",
                font,
                Message::SearchResult(WIDGET_FONT),
                "widgets-look-font".into(),
            ),
            self.link_row_state(
                "Day and night styles",
                styles,
                Message::SearchResult(DAY_AND_NIGHT_STYLES),
                "widgets-look-styles".into(),
            ),
        ]
    }
    fn widget_list_row(&self, widget: Widget) -> Element<'_, Message> {
        let on = self.config.widget_selected(widget);
        let status = self.widget_status(widget);
        let toggle = toggler(on).on_toggle(move |value| Message::Widget(widget, value));
        // A compact sidebar leaves a narrower list. Keep room for the
        // title and for recovery actions, with switches aligned at the end.
        let compact = self.compact_widget_list();
        let controls_width = if compact { 128. } else { 150. };
        let id = cosmic::widget::Id::new(format!("widget-toggle-{}", widget.key()));
        let controls: Element<'_, Message> = if on {
            row::with_children(vec![
                container(status.button(widget, self.busy))
                    .center_x(controls_width - 56.)
                    .into(),
                container(focus::control(
                    Some(format!("Show {}", widget.title())),
                    Some(on),
                    toggle.width(Length::Shrink).into(),
                )).id(id).into(),
            ]).spacing(8).align_y(Alignment::Center).into()
        } else {
            container(focus::control(
                Some(format!("Show {}", widget.title())),
                Some(on),
                toggle.label("Show").width(controls_width).into(),
            )).id(id).into()
        };
        row::with_children(vec![
            button::custom(
                row::with_children(vec![
                    icon::from_name(widget.icon()).size(20).icon().into(),
                    detail_state(widget.title(), status.text.clone()),
                    icon::from_name("go-next-symbolic").size(16).icon().into(),
                ])
                .spacing(9)
                .align_y(Alignment::Center),
            )
            .id(cosmic::widget::Id::new(format!(
                "widget-open-{}",
                widget.key()
            )))
            .class(nav_style(false, self.settings_accent()))
            .padding([4, 0])
            .width(Length::Fill)
            .on_press(Message::Page(crate::settings::navigation::widget_page(widget)))
            .into(),
            container(slot(controls)).align_right(controls_width).into(),
        ])
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
    }

    pub(super) fn calendar_page(&self) -> Element<'_, Message> {
        let notice = row::with_children(vec![
            slider(1u16..=60, self.notice, Message::Notice)
                .name("Highlight meetings")
                .on_release(Message::SaveNotice)
                .step(1u16)
                .width(Length::Fill)
                .apply(|control| completed_slider(control.into(), Message::SaveNotice)),
            container(label(
                format!("{} min", self.notice),
                13.,
                self.settings_accent(),
            ))
            .width(52)
            .align_right(52)
            .into(),
        ])
        .spacing(12)
        .align_y(Alignment::Center);
        let option =
            |title: &'static str, description: &'static str, key: &'static str, on: bool| {
                switch(title, description, on, move |value| {
                    Message::CalendarOption(key, value)
                })
            };
        let mut show = if self.config.glance.enabled {
            vec![
                split(detail("Tomorrow", "Today is always shown"),
                    container(toggler(self.config.glance.show_tomorrow).on_toggle(Message::GlanceTomorrow))
                        .id(cosmic::widget::Id::new("glance-tomorrow")).into()),
            ]
        } else {
            vec![split(
                detail("Days shown", ""),
                container(
                    cosmic::widget::dropdown(
                        &crate::settings::CALENDAR_DAY_LABELS,
                        Some(crate::settings::calendar_days_index(&self.config)),
                        Message::CalendarDays,
                    )
                    .width(200),
                )
                .id(cosmic::widget::Id::new("calendar-days"))
                .into(),
            )]
        };
        show.extend([
            option(
                "All-day events",
                "",
                "calendar_all_day",
                self.config.calendar_all_day,
            ),
            option(
                "Hide finished events",
                "Events that have ended leave the list instead of folding under Earlier",
                "calendar_hide_finished",
                self.config.calendar_hide_finished,
            ),
            option(
                "Show event location",
                "Under the title, when the card has room",
                "calendar_show_location",
                self.config.calendar_show_location,
            ),
            switch(
                "Hide event details",
                "Show Busy instead of titles",
                self.config.calendar_private,
                Message::CalendarPrivacy,
            ),
        ]);
        let looks = vec![
            option(
                "Calendar colors",
                "Each event is marked in its calendar’s color. Off, all use the accent",
                "calendar_colors",
                self.config.calendar_colors,
            ),
            column::with_children(vec![
                detail("Highlight meetings", "Starts this many minutes before each one"),
                notice.into(),
            ])
            .spacing(6)
            .into(),
        ];
        let connected = self.calendar.connection.connected();
        let mut sections = Vec::new();
        if !connected {
            // The preview shows made-up events until a calendar is
            // connected; say so beside it. The ways to connect are right
            // below, in Calendars.
            sections.push(self.sample_note(
                "calendar-sample-note",
                Some("connect a calendar to see your events."),
            ));
        }
        sections.push(self.calendar_connection());
        if connected {
            sections.push(group(Some("What to show"), show));
            sections.push(group(Some("How it looks"), looks));
        }
        sections.push(self.page_settings_advanced(
            Page::Calendar,
            vec![
                self.refresh_control(Widget::Calendar),
                self.calendar_publisher_setup(),
            ],
        ));
        let preview = Some(super::sample::fit(
            self.samples.calendar_view().map(|_| Message::Preview),
            250.,
        ));
        self.widget_template(Widget::Calendar, "Calendar", preview, sections)
    }

    pub(super) fn weather_page(&self) -> Element<'_, Message> {
        let location = self
            .config
            .location
            .as_ref()
            .map(|loc| loc.name.as_str())
            .unwrap_or("Your city");
        let state = &self.city_search;
        let editing = self.city_editing || self.config.location.is_none();
        // With no city yet the search box is the whole row; the city
        // already chosen for time of day is offered beside it.
        let mut location_controls = Vec::new();
        if self.config.location.is_some() {
            location_controls.push(split(
                label(location, 14., FG),
                button::text(if editing { "Cancel" } else { "Change" })
                    .on_press(Message::EditCity(!editing))
                    .into(),
            ));
        }
        if editing {
            let ready = state.query.trim().chars().count() >= 2 && !state.searching;
            let search = text_input("Search for your city", &state.query)
                .id(cosmic::widget::Id::new("weather-city"))
                .on_input(Message::CityInput)
                .on_submit(|_| Message::SearchCity)
                .width(Length::Fill);
            let mut search_row = vec![search.into()];
            if !state.query.is_empty() {
                search_row.push(
                    button::icon(icon::from_name("edit-clear-symbolic"))
                        .on_press(Message::ClearCitySearch)
                        .apply(|control| super::tip::tip(control, "Clear search")),
                );
            }
            if self.config.location.is_none()
                && state.query.is_empty()
                && let Ok(city) = self
                    .automation
                    .solar
                    .city(crate::automation::solar::Source::Manual)
            {
                search_row.push(
                    button::standard(format!("Use {}", city.name))
                        .id(cosmic::widget::Id::new("weather-use-schedule-city"))
                        .on_press(Message::UseScheduleCity)
                        .into(),
                );
            }
            // A Search button, as on the time-of-day page; Retry after an error.
            {
                search_row.push(
                    button::standard(if state.error.is_some() { "Retry" } else { "Search" })
                        .on_press_maybe(ready.then_some(Message::SearchCity))
                        .into(),
                );
            }
            location_controls.push(
                row::with_children(search_row)
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .into(),
            );
            if state.searching || state.deadline.is_some() {
                location_controls.push(label("Searching cities…", 12., MUTED));
            } else if let Some(error) = &state.error {
                location_controls.push(label(error, 12., Color::from_rgb8(245, 149, 138)));
            } else if !self.cities.is_empty() {
                for (index, city) in self.cities.iter().enumerate() {
                    let selected = self.config.location.as_ref().is_some_and(|location| {
                        location.latitude == city.latitude && location.longitude == city.longitude
                    });
                    location_controls.push(
                        button::custom(split(
                            detail_state(city.name.clone(), city.region()),
                            label(
                                if selected { "Current" } else { "Choose →" },
                                12.,
                                self.settings_accent(),
                            ),
                        ))
                        .class(nav_style(selected, self.settings_accent()))
                        .padding([8, 4])
                        .width(Length::Fill)
                        .on_press(Message::ChooseCity(index))
                        .into(),
                    );
                }
            } else if state.searched {
                location_controls.push(detail_state(
                    "No cities found",
                    "Try another spelling or a nearby town.",
                ));
            }
        }
        let units = self.config.weather.fahrenheit;
        location_controls.push(split(
            label("Units", 14., FG),
            container(segmented(
                vec![
                    ("°C · km/h".into(), !units, Some(Message::WeatherFahrenheit(false))),
                    ("°F · mph".into(), units, Some(Message::WeatherFahrenheit(true))),
                ],
                self.settings_accent(),
            ))
            .id(cosmic::widget::Id::new("weather-units"))
            .into(),
        ));
        let mut place = Some(self.search_target(
            "weather-location",
            group(Some("Location"), location_controls),
        ));
        // Put a missing location before the sample forecast. After setup
        // the same section stays in its normal place below Widget layout.
        let setup = if self.config.location.is_none() {
            place.take()
        } else {
            None
        };
        let mut controls = vec![self.weather_layout_controls()];
        controls.extend(place);
        controls.push(
            self.page_settings_advanced(
                Page::Weather,
                vec![
                    self.search_target(
                        "weather-dew-point",
                        split(
                            detail("Dew point", "Shows how humid it feels"),
                            container(
                                toggler(self.config.weather.show_dew_point)
                                    .on_toggle(Message::WeatherDewPoint),
                            )
                            .id(cosmic::widget::Id::new("weather-dew-point-toggle"))
                            .into(),
                        ),
                    ),
                    self.refresh_control(Widget::Weather),
                    button::text("Weather data from Open-Meteo ↗")
                        .on_press(Message::OpenWeatherSource)
                        .into(),
                ],
            ),
        );
        // The desktop's latest reading for the city, when there is one;
        // otherwise made-up conditions, which say so and how to see yours.
        let size = self
            .config
            .widget_sizes
            .get("weather")
            .copied()
            .unwrap_or(crate::widget_presentation::WEATHER_SIZE);
        let preview = match &self.weather_reading.snapshot {
            Some(reading) => {
                crate::app::settings_weather_reading_sized(&self.config, reading, size)
            }
            None => {
                controls.insert(
                    0,
                    self.sample_note(
                        "weather-preview-note",
                        Some(if self.config.location.is_none() {
                            "choose a city to see your forecast."
                        } else {
                            "your weather shows here once the desktop has checked it."
                        }),
                    ),
                );
                crate::app::settings_weather_preview_sized(&self.config, size)
            }
        };
        let height = if setup.is_some() {
            // Leave room for Location, including Units, and the sample label.
            (self.window.height - 410.).clamp(120., 220.)
        } else {
            220.
        };
        let preview = Some(super::sample::fit_sized(
            preview.map(|_| Message::Preview),
            size,
            height,
        ));
        self.widget_template_with_setup(Widget::Weather, "Weather", setup, preview, controls)
    }

    fn weather_layout_controls(&self) -> Element<'_, Message> {
        use crate::config::WeatherLayout;
        let prefs = self.config.weather;
        let custom = self.config.recipes.weather.as_ref();
        let classic = prefs.layout == WeatherLayout::Classic
            || (prefs.layout == WeatherLayout::Saved && custom.is_none());
        let mut choices = vec![
            (
                "Classic".into(),
                classic,
                Some(Message::WeatherLayout(WeatherLayout::Classic)),
            ),
            (
                "Outlook".into(),
                prefs.layout == WeatherLayout::Outlook,
                Some(Message::WeatherLayout(WeatherLayout::Outlook)),
            ),
        ];
        if custom.is_some() {
            choices.push((
                "My design".into(),
                prefs.layout == WeatherLayout::Saved,
                Some(Message::WeatherLayout(WeatherLayout::Saved)),
            ));
        }
        let compare = self.open_sections.contains("weather-compare");
        let description = if classic {
            "Current conditions, humidity, wind and the daily forecast.".to_owned()
        } else if prefs.layout == WeatherLayout::Outlook {
            "Current conditions and today’s range, with a forecast on larger widgets.".to_owned()
        } else {
            custom.map(|recipe| recipe.name.clone()).unwrap_or_default()
        };
        let mut items = vec![
            segmented(choices, self.settings_accent()),
            label(description, 12., MUTED),
            button::text(if compare {
                "Hide comparison"
            } else {
                "Compare layouts"
            })
            .id("weather-compare".into())
            .on_press(Message::ToggleSection("weather-compare"))
            .into(),
        ];
        if compare {
            let size = [540., 180.];
            let mut examples = Vec::new();
            for (name, layout) in [
                ("Classic", WeatherLayout::Classic),
                ("Outlook", WeatherLayout::Outlook),
            ] {
                let mut config = self.config.clone();
                config.weather.layout = layout;
                let card = match &self.weather_reading.snapshot {
                    Some(reading) => {
                        crate::app::settings_weather_reading_sized(&config, reading, size)
                    }
                    None => crate::app::settings_weather_preview_sized(&config, size),
                };
                examples.push(
                    column::with_children(vec![
                        label(name, 14., FG),
                        super::sample::fit_sized(card.map(|_| Message::Preview), size, 180.),
                    ])
                    .spacing(4)
                    .width(Length::Fill)
                    .into(),
                );
            }
            items.push(column::with_children(examples).spacing(12).into());
        }
        if prefs.layout == WeatherLayout::Outlook {
            for (name, part, on) in [
                (
                    "Condition artwork",
                    WeatherOutlookPart::Artwork,
                    prefs.outlook_artwork,
                ),
                (
                    "Daily temperature range",
                    WeatherOutlookPart::Range,
                    prefs.outlook_range,
                ),
                (
                    "Forecast when space allows",
                    WeatherOutlookPart::Forecast,
                    prefs.outlook_forecast,
                ),
            ] {
                items.push(split(
                    label(name, 14., FG),
                    container(toggler(on).on_toggle(move |v| Message::WeatherOutlookPart(part, v)))
                        .id(cosmic::widget::Id::new(format!("weather-{}", part.key())))
                        .into(),
                ));
            }
        }
        self.search_target("weather-layout", group(Some("Widget layout"), items))
    }

    pub(super) fn projects_page(&self) -> Element<'_, Message> {
        let mut roots = Vec::new();
        for root in &self.config.project_roots {
            let name = PathBuf::from(root)
                .file_name()
                .and_then(|part| part.to_str())
                .unwrap_or(root)
                .to_string();
            roots.push(split(
                row::with_children(vec![
                    icon::from_name("folder-symbolic").size(22).icon().into(),
                    detail_state(name, root.clone()),
                ])
                .spacing(12)
                .align_y(Alignment::Center)
                .into(),
                button::text("Remove")
                    .on_press(Message::RemoveFolder(root.clone()))
                    .into(),
            ));
        }
        // Typing a path is the fallback when the folder chooser can't open.
        if self.folder_typing || !self.folder_input.is_empty() {
        roots.push(
            row::with_children(vec![
                text_input("Folder path, for example ~/Projects", &self.folder_input)
                    .id(cosmic::widget::Id::new("project-folder-input"))
                    .on_input(Message::FolderInput)
                    .on_submit(|_| Message::AddFolder)
                    .width(Length::Fill)
                    .into(),
                button::standard("Add")
                    .on_press_maybe(
                        (!self.folder_input.trim().is_empty()).then_some(Message::AddFolder),
                    )
                    .into(),
            ])
            .spacing(10)
            .align_y(Alignment::Center)
            .into(),
        );
        }
        roots.push(split(
            detail(
                "Add a folder",
                if self.config.project_roots.is_empty() {
                    "Pick the folder that holds your code to see what changed in each project"
                } else {
                    "Each project inside it shows on the card"
                },
            ),
            button::standard(if self.folder_pending {
                "Choosing folder…"
            } else {
                "Choose…"
            })
            .id(cosmic::widget::Id::new("project-choose-folders"))
            .on_press_maybe((!self.folder_pending).then_some(Message::BrowseFolder))
            .into(),
        ));
        let preview = || {
            super::sample::fit(
                crate::app::settings_projects_preview(&self.config).map(|_| Message::Preview),
                200.,
            )
        };
        self.widget_template(
            Widget::Projects,
            "Projects",
            Some(preview()),
            vec![
                self.sample_note(
                    "projects-sample-note",
                    Some(if self.config.project_roots.is_empty() {
                        "choose a folder below to see your projects on the desktop."
                    } else {
                        "your projects show on the desktop."
                    }),
                ),
                group(Some("Project folders"), roots),
                self.project_click_settings(),
                self.project_resume_settings(),
                self.page_settings_advanced(
                    Page::Projects,
                    vec![self.refresh_control(Widget::Projects)],
                ),
            ],
        )
    }

    fn project_resume_settings(&self) -> Element<'_, Message> {
        let mut rows = vec![switch(
            "Resume work",
            "Show a checkout action that opens an editor and terminal together.",
            self.config.project_resume_enabled,
            Message::ProjectResumeEnabled,
        )];
        if self.config.project_resume_enabled {
            let installed = self
                .project_launchers
                .get_or_init(crate::project_command::installed_launchers);
            let saved = &self.config.project_resume_editor;
            let mut editors = crate::project_command::editor_choices(
                installed,
                &self.config.project_open_command,
            );
            if !saved.is_empty() && !editors.iter().any(|(_, command)| command == saved) {
                editors.push((format!("Unavailable · {saved}"), saved.clone()));
            }
            let automatic = if self.config.project_open_commands.is_empty() {
                installed.iter()
                    .find(|app| app.is_editor() && app.command == self.config.project_open_command)
                    .map_or_else(
                        || "Ask on first use".into(),
                        |app| format!("Follow Open with · {}", app.name),
                    )
            } else {
                "Follow each project’s editor".into()
            };
            editors.insert(0, (automatic, String::new()));
            rows.push(label("Editor", BODY, FG));
            rows.push(segmented(
                editors
                    .into_iter()
                    .map(|(name, command)| {
                        (
                            name,
                            command == *saved,
                            Some(Message::ProjectResumeEditor(command)),
                        )
                    })
                    .collect(),
                self.settings_accent(),
            ));
        }
        self.search_target("project-resume", group(None, rows))
    }

    fn project_click_settings(&self) -> Element<'_, Message> {
        let launchers = self
            .project_launchers
            .get_or_init(crate::project_command::installed_launchers);
        let mut fields = self.project_app_header(launchers);
        if self.project_apps.is_some() && self.selected_project().is_none() {
            return self.project_app_group(fields);
        }
        let saved = self.selected_project_command();
        let inherited = self.selected_project()
            .is_some_and(|key| !self.config.project_open_commands.contains_key(key));
        let editing = self.project_command_input.as_deref();
        let custom = editing.is_some()
            || (!inherited && !launchers.iter().any(|launcher| launcher.command == saved));
        let accent = self.settings_accent();
        let choice = |name: &'static str, icon_name, selected, launcher| {
            let mut parts = vec![
                icon::from_name(icon_name).size(16).icon().into(),
                // An installed app is a choice under the searchable “Open with” control.
                text::body(name).size(14).line_height(1.25).class(text_style(FG)).into(),
            ];
            if selected {
                parts.push(
                    icon::from_name("object-select-symbolic")
                        .size(14)
                        .icon()
                        .into(),
                );
            }
            button::custom(
                row::with_children(parts)
                    .align_y(Alignment::Center)
                    .spacing(6),
            )
            .id(cosmic::widget::Id::new(format!("project-choice-{name}")))
            .name(name)
            .selected(selected)
            .class(nav_style(selected, accent))
            .padding([7, 10])
            .on_press(Message::ChooseProjectLauncher(launcher))
            .into()
        };
        let expanded = self.open_sections.contains("project-more-launchers");
        let mut buttons: Vec<Element<'_, Message>> = Vec::new();
        let mut extra = 0;
        for (index, launcher) in launchers.iter().enumerate() {
            let primary = index < 2 || launcher.command == saved || launcher.name == "Terminal";
            if launchers.len() > 5 && !primary {
                extra += 1;
                if !expanded {
                    continue;
                }
            }
            buttons.push(choice(
                launcher.name,
                launcher.icon,
                !custom && !inherited && launcher.command == saved,
                Some(*launcher),
            ));
        }
        buttons.push(choice(
            "Custom command",
            "system-run-symbolic",
            custom,
            None,
        ));
        if extra > 0 {
            let wording = if expanded {
                "Fewer apps".into()
            } else {
                format!("More apps ({extra})")
            };
            buttons.push(
                button::text(wording)
                    .id(cosmic::widget::Id::new("project-more-launchers"))
                    .on_press(Message::ToggleSection("project-more-launchers"))
                    .into(),
            );
        }
        // Iced reconciles a wrapping row by position. Keep each slot anonymous so its
        // named button can move when the list expands or a saved choice becomes visible.
        let slots = buttons
            .into_iter()
            .map(|button| row::with_children([button]).into());
        fields.push(
            row::with_children(slots)
                .spacing(5)
                .wrap()
                .vertical_spacing(5)
                .into(),
        );
        if custom {
            let value = editing.unwrap_or(saved);
            let error = if value.trim().is_empty() {
                None
            } else {
                crate::project_command::arguments(value.trim(), "{path}").err()
            };
            let can_save = !value.trim().is_empty()
                && (inherited || value.trim() != saved) && error.is_none();
            let input = text_input("code {path}", value)
                .id(cosmic::widget::Id::new("project-open-command"))
                .on_input(Message::ProjectCommandInput)
                .on_submit(|_| Message::SaveProjectCommand)
                .width(Length::Fill);
            let mut form = vec![
                label("Command", BODY, FG),
                input.into(),
                label(
                    "Commands start in the checkout folder. Pass {path} as a separate argument when an app needs the folder name.",
                    CAPTION,
                    MUTED,
                ),
            ];
            if editing.is_some() && (value != saved || launchers.iter().any(|l| l.command == saved))
            {
                let active = launchers
                    .iter()
                    .find(|l| l.command == saved)
                    .map_or("your saved command", |l| l.name);
                form.push(label(
                    format!("Currently opens with {active}."),
                    CAPTION,
                    MUTED,
                ));
            }
            if let Some(message) = error {
                form.push(label(message, CAPTION, super::desktop::ERROR));
            }
            if editing.is_some() {
                form.push(
                    row::with_children(vec![
                        button::suggested("Save command")
                            .on_press_maybe(can_save.then_some(Message::SaveProjectCommand))
                            .into(),
                        button::text("Cancel")
                            .on_press(Message::CancelProjectCommand)
                            .into(),
                    ])
                    .spacing(6)
                    .into(),
                );
            }
            fields.push(column::with_children(form).spacing(6).into());
        }
        self.project_app_group(fields)
    }

    pub(super) fn refresh_control(&self, widget: Widget) -> Element<'_, Message> {
        let current = self.config.refresh_intervals.seconds(widget);
        let default = RefreshIntervals::default().seconds(widget);
        let p = self.config.palette();
        let mut choices = RefreshIntervals::choices(widget).to_vec();
        if !choices.contains(&current) {
            choices.push(current);
            choices.sort_unstable();
        }
        let buttons = segmented(
            choices
                .into_iter()
                .map(|seconds| {
                    (
                        RefreshIntervals::label(seconds),
                        seconds == current,
                        Some(Message::RefreshInterval(widget, seconds)),
                    )
                })
                .collect(),
            p.accent,
        );
        let reset: Element<'_, Message> = if current == default {
            pill("Default", MUTED)
        } else {
            button::text(format!("Reset · {}", RefreshIntervals::label(default)))
                .on_press(Message::RefreshInterval(widget, default))
                .into()
        };
        group(
            None,
            vec![
                split(
                    detail("Update every", "Updates pause while the widget is hidden"),
                    reset,
                ),
                buttons,
                if self.config.data_visible(widget) {
                    cosmic::iced::widget::space().height(0).into()
                } else {
                    label("Paused while hidden", CAPTION, MUTED)
                },
            ],
        )
    }

    pub(super) fn devbox_page(&self) -> Element<'_, Message> {
        let preview =
            || crate::app::settings_devbox_preview(&self.config).map(|_| Message::Preview);
        if let Some(recipe) = &self.config.recipes.devbox {
            return self.widget_template(
                Widget::Devbox,
                "System monitor",
                Some(super::sample::fit(preview(), 220.)),
                vec![
                    self.sample_note("devbox-sample-note", Some(DEVBOX_SAMPLE)),
                    group(
                        Some("Your own design"),
                        vec![group_row(
                            recipe.name.clone(),
                            "Choose and order readings in the widget builder",
                            button::text("Edit widget…")
                                .id(cosmic::widget::Id::new("system-recipe-edit"))
                                .on_press(Message::OpenRecipe(crate::recipes::Kind::System))
                                .into(),
                        )],
                    ),
                    self.page_settings_advanced(
                        Page::Devbox,
                        vec![self.refresh_control(Widget::Devbox)],
                    ),
                ],
            );
        }
        let order = self.config.devbox.ordered_sections();
        let mut rows = Vec::new();
        for (index, metric) in order.iter().copied().enumerate() {
            let mut reading = vec![self.devbox_metric_row(metric, index, order.len())];
            let visible = metric.enabled(&self.config.devbox);
            let searched = self.search_selected.is_some_and(|hit| {
                hit.open == crate::settings::navigation::SearchOpen::Metric(metric)
            });
            {
                let open = (visible || searched)
                    && self.devbox_details.contains(&metric)
                    && !self.devbox_reordering;
                let d = &self.config.devbox;
                let mut details = Vec::new();
                if !visible {
                    details.push(label(
                        "Turn on this reading to change its details.",
                        11.,
                        MUTED,
                    ));
                }
                if metric == DevboxSection::Memory {
                    details.push(split(
                        label("Show cache size", 12., FG),
                        toggler(d.memory_cache)
                            .on_toggle_maybe(
                                visible.then_some(|value| Message::Devbox("memory_cache", value)),
                            )
                            .into(),
                    ));
                    details.push(split(
                        label("Show swap", 12., FG),
                        toggler(d.swap)
                            .on_toggle_maybe(
                                visible.then_some(|value| Message::Devbox("swap", value)),
                            )
                            .into(),
                    ));
                }
                // Memory and Disk show a bar: what is in use now is the point.
                let history = match metric {
                    DevboxSection::Cpu => Some(d.history.cpu),
                    DevboxSection::Network => Some(d.history.network),
                    DevboxSection::Gpu => Some(d.history.gpu),
                    _ => None,
                };
                if let Some(on) = history {
                    details.push(split(
                        label("History graph", 12., FG),
                        toggler(on)
                            .on_toggle_maybe(visible.then_some(move |value| {
                                Message::DevboxHistory(metric.key(), value)
                            }))
                            .into(),
                    ));
                }
                if metric == DevboxSection::Gpu {
                    details.push(label(
                        "Available readings depend on your GPU and driver.",
                        11.,
                        MUTED,
                    ));
                }
                if !details.is_empty() {
                    reading.push(super::reveal::reveal(
                        container(column::with_children(details).spacing(7))
                            .padding([2, 6, 10, 30])
                            .into(),
                        open,
                        self.config.settings_animations && self.system_animations,
                    ));
                }
            }
            rows.push(self.search_target(
                &format!("devbox-{}", metric.key()),
                column::with_children(reading).into(),
            ));
        }
        // One list reads top to bottom; two columns made the order unclear.
        let readings = group(None, rows);
        // The list's own header: its name, with Reorder on the right.
        let summary = split(
            text::heading("Readings").into(),
            container(
                button::text(if self.devbox_reordering { "Done" } else { "Reorder" })
                    .id(cosmic::widget::Id::new("devbox-reorder"))
                    .on_press(Message::DevboxReorder(!self.devbox_reordering)),
            )
            .id(cosmic::widget::Id::new("devbox-reorder-anchor"))
            .into(),
        );
        let readings = column::with_children(vec![summary, readings]).spacing(6).into();
        self.widget_template(
            Widget::Devbox,
            "System monitor",
            Some(super::sample::fit(preview(), 220.)),
            vec![
                self.sample_note("devbox-sample-note", Some(DEVBOX_SAMPLE)),
                readings,
                self.watched_services(),
                self.page_settings_advanced(
                    Page::Devbox,
                    vec![self.refresh_control(Widget::Devbox)],
                ),
            ],
        )
    }

    /// What Background services watches: each with a way to remove it, and
    /// a row to add another by kind and name (ADR 0014).
    fn watched_services(&self) -> Element<'_, Message> {
        use crate::config::Watched;
        let watched = &self.config.devbox.watched;
        let mut rows = vec![label(
            if self.config.devbox.services {
                "Choose up to six services, containers or ports to watch. Halcyon can start \
                 or restart your own services and containers from the full reading."
            } else {
                "Turn on Background services above to see these on the card."
            },
            13.,
            FG,
        )];
        for (index, item) in watched.iter().enumerate() {
            let kind = match item {
                Watched::UserUnit { .. } => "Your service",
                Watched::SystemUnit { .. } => "System service",
                Watched::Container { .. } => "Container",
                Watched::Port { .. } => "Port",
            };
            let name = match item {
                Watched::UserUnit { name }
                | Watched::SystemUnit { name }
                | Watched::Container { name } => name.clone(),
                Watched::Port { port } => port.to_string(),
            };
            rows.push(
                row::with_children(vec![
                    container(
                        column::with_children(vec![
                            label(name.clone(), 14., FG),
                            label(kind, 12., MUTED),
                        ])
                        .spacing(1),
                    )
                    .width(Length::Fill)
                    .into(),
                    button::icon(icon::from_name("list-remove-symbolic").size(16))
                        .extra_small()
                        .name(format!("Stop watching {name}"))
                        .id(format!("watch-remove-{index}").into())
                        .on_press(Message::WatchRemove(index))
                        .into(),
                ])
                .spacing(6)
                .align_y(Alignment::Center)
                .into(),
            );
        }
        let (kind, text) = &self.watch_draft;
        let kinds = segmented(
            ["Your service", "System service", "Container", "Port"]
                .into_iter()
                .enumerate()
                .map(|(i, name)| {
                    (name.into(), usize::from(*kind) == i, Some(Message::WatchKind(i as u8)))
                })
                .collect(),
            self.settings_accent(),
        );
        let placeholder = match kind {
            0 => "syncthing",
            1 => "docker",
            2 => "postgres",
            _ => "8080",
        };
        rows.push(kinds);
        rows.push(
            row::with_children(vec![
                text_input(placeholder, text)
                    .id("watch-name".into())
                    .on_input(Message::WatchName)
                    .on_submit(|_| Message::WatchAdd)
                    .width(Length::Fill)
                    .into(),
                button::text("Watch")
                    .on_press_maybe(
                        (!text.trim().is_empty() && watched.len() < crate::config::MAX_WATCHED)
                            .then_some(Message::WatchAdd),
                    )
                    .into(),
            ])
            .spacing(6)
            .align_y(Alignment::Center)
            .into(),
        );
        if let Some(error) = &self.watch_error {
            rows.push(label(error, 13., super::desktop::WARN));
        }
        self.search_target("devbox-watched", group(Some("Background services"), rows))
    }

    fn devbox_metric_row(
        &self,
        section: DevboxSection,
        index: usize,
        order_len: usize,
    ) -> Element<'_, Message> {
        let accent = self.settings_accent();
        let visible = section.enabled(&self.config.devbox);
        let dragging = self.devbox_reorder.source == Some(section);
        let target = self.devbox_reorder.source.is_some()
            && self.devbox_reorder.target == Some(section)
            && !dragging;
        let idle = self.devbox_reorder.source.is_none();
        let has_details = !matches!(section, DevboxSection::Uptime | DevboxSection::Services);
        let name: Element<'_, Message> = if self.devbox_reordering {
            mouse_area(
                container(
                    row::with_children(vec![
                        icon::from_name("view-more-symbolic").size(16).icon().into(),
                        label(section.title(), 14., if visible { FG } else { MUTED }),
                    ])
                    .spacing(10),
                )
                .width(Length::Fill)
                .height(40)
                .align_y(Alignment::Center),
            )
            .on_press(Message::DevboxDragStart(section))
            .interaction(cosmic::iced::mouse::Interaction::Grab)
            .into()
        } else if has_details {
            button::custom(
                row::with_children(vec![
                    container(label(
                        section.title(),
                        14.,
                        if visible { FG } else { MUTED },
                    ))
                    .width(Length::Fill)
                    .into(),
                    // Opens in place, so it uses the fold-away arrows.
                    icon::from_name(if self.devbox_details.contains(&section) {
                        "go-up-symbolic"
                    } else {
                        "go-down-symbolic"
                    })
                    .size(14)
                    .icon()
                    .into(),
                ])
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .id(cosmic::widget::Id::new(format!(
                "devbox-details-{}",
                section.key()
            )))
            .class(nav_style(false, accent))
            .padding([6, 0])
            .width(Length::Fill)
            .on_press(Message::DevboxDetails(section))
            .into()
        } else {
            // Same padding and chevron space as rows with details, so every
            // switch lines up.
            container(
                row::with_children(vec![
                    container(if section == DevboxSection::Services {
                        detail(section.title(), "Apps running quietly in the background")
                    } else if section == DevboxSection::Uptime {
                        detail(section.title(), "How long since the computer started")
                    } else {
                        label(section.title(), 14., if visible { FG } else { MUTED })
                    })
                    .width(Length::Fill)
                    .into(),
                    cosmic::iced::widget::space().width(14).into(),
                ])
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([6, 0])
            .width(Length::Fill)
            .into()
        };
        let mut parts = vec![name];
        if self.devbox_reordering {
            if target || dragging {
                parts.push(label(
                    if target { "Drop here" } else { "Moving" },
                    11.,
                    accent,
                ));
            }
            for (direction, title, enabled) in [
                (-1, "go-up-symbolic", index > 0),
                (1, "go-down-symbolic", index + 1 < order_len),
            ] {
                parts.push(
                    button::icon(icon::from_name(title).size(14))
                        .extra_small()
                        .id(cosmic::widget::Id::new(format!(
                            "devbox-move-{}-{direction}",
                            section.key()
                        )))
                        .on_press_maybe(
                            (enabled && idle).then_some(Message::DevboxMove(section, direction)),
                        )
                        .apply(|control| {
                            super::tip::tip(
                                control,
                                if direction < 0 {
                                    "Move up"
                                } else {
                                    "Move down"
                                },
                            )
                        }),
                );
            }
        }
        parts.push(
            toggler(visible)
                .on_toggle(move |value| Message::Devbox(section.key(), value))
                .into(),
        );
        // Same gap before the switch as the Widgets list.
        let content = container(
            row::with_children(parts)
                .spacing(if self.devbox_reordering { 4 } else { 18 })
                .align_y(Alignment::Center),
        )
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .class(cosmic::theme::Container::custom(move |_| {
            cosmic::iced::widget::container::Style {
                background: Some(Background::Color(Color {
                    a: if target {
                        0.12
                    } else if dragging {
                        0.06
                    } else {
                        0.
                    },
                    ..accent
                })),
                border: Border {
                    color: if target { accent } else { Color::TRANSPARENT },
                    width: 1.,
                    radius: 12.into(),
                },
                ..Default::default()
            }
        }));
        mouse_area(content)
            .on_enter(Message::DevboxDragOver(section))
            .on_move(move |_| Message::DevboxDragOver(section))
            .on_exit(Message::DevboxDragLeave(section))
            .into()
    }

    pub(super) fn glance_page(&self) -> Element<'_, Message> {
        let g = &self.config.glance;
        let shown = |widget, selected| {
            if g.initialized {
                selected
            } else {
                self.config.widget_enabled(widget)
            }
        };
        let show_calendar = shown(Widget::Calendar, g.show_calendar);
        let accent = self.settings_accent();
        // With a widget style applied, this widget can still keep its own
        // background, such as transparent over the wallpaper.
        let family = self.config.appearance.family;
        let own = family.is_none() || g.own_background;
        let mut choices: Vec<(String, bool, Option<Message>)> = Vec::new();
        if let Some(f) = family {
            choices.push((
                format!("Like {}", f.title()),
                !own,
                Some(Message::GlanceMatchWidgets),
            ));
        }
        for (title, style) in [
            ("Transparent", GlanceStyle::Transparent),
            ("Card", GlanceStyle::Panel),
        ] {
            choices.push((
                title.into(),
                own && g.style == style,
                Some(Message::GlanceStyle(style)),
            ));
        }
        // With a widget style applied, one switch follows it and hides the
        // card's own background and fonts.
        let follows = family.is_some()
            && !self.glance_custom
            && crate::settings::profiles::LookStyle::of(&self.config).glance
                == self.profiles.applied_style().glance;
        let mut appearance = Vec::new();
        if family.is_some() {
            appearance.push(split(
                detail("Match the desktop style", "Background and fonts come from the look"),
                container(toggler(follows).on_toggle(Message::GlanceFollowStyle))
                    .id(cosmic::widget::Id::new("glance-follow-style"))
                    .into(),
            ));
        }
        if !follows {
            appearance.push(split(
                label("Background", 14., FG),
                container(segmented(choices, accent))
                    .id(cosmic::widget::Id::new("glance-background"))
                    .into(),
            ));
        }
        if self.config.appearance.contrast_assist || !self.config.glance_panel() {
            appearance.push(self.link_row_state(
                "Text on busy wallpapers",
                if self.config.appearance.contrast_assist {
                    "Easier to read is on for all widgets. Change it in Materials."
                } else {
                    "Open Materials to strengthen the background behind text on all widgets."
                },
                Message::SearchResult(crate::settings::navigation::WIDGET_READABILITY),
                "glance-readability".into(),
            ));
        }
        if family.is_none() && g.style == GlanceStyle::Panel {
            let mut choices = vec![50, 70, 85, 100];
            if !choices.contains(&g.opacity) {
                choices.push(g.opacity);
                choices.sort_unstable();
            }
            appearance.push(split(
                label("Opacity", 14., FG),
                segmented(
                    choices
                        .into_iter()
                        .map(|opacity| {
                            (
                                format!("{opacity}%"),
                                opacity == g.opacity,
                                Some(Message::GlanceOpacity(opacity)),
                            )
                        })
                        .collect(),
                    accent,
                ),
            ));
        }
        appearance.push(split(
            label("Spacing", 14., FG),
            segmented(
                [
                    ("Compact", GlanceDensity::Compact),
                    ("Comfortable", GlanceDensity::Comfortable),
                ]
                .into_iter()
                .map(|(title, density)| {
                    (
                        title.into(),
                        g.density == density,
                        Some(Message::GlanceDensity(density)),
                    )
                })
                .collect(),
                accent,
            ),
        ));
        // Each part says what it shows or still needs, opens its own page,
        // and has its switch.
        let show_weather = shown(Widget::Weather, g.show_weather);
        let mut sections = Vec::new();
        for (widget, page, key, on) in [
            (
                Widget::Clock,
                Page::Clock,
                "show_clock",
                shown(Widget::Clock, g.show_clock),
            ),
            (Widget::Weather, Page::Weather, "show_weather", show_weather),
            (
                Widget::Calendar,
                Page::Calendar,
                "show_calendar",
                show_calendar,
            ),
        ] {
            sections.push(
                row::with_children(vec![
                    button::custom(
                        row::with_children(vec![
                            icon::from_name(widget.icon()).size(20).icon().into(),
                            detail_state(widget.title(), self.glance_part_status(widget)),
                            icon::from_name("go-next-symbolic").size(16).icon().into(),
                        ])
                        .spacing(14)
                        .align_y(Alignment::Center),
                    )
                    .id(cosmic::widget::Id::new(format!(
                        "glance-open-{}",
                        widget.key()
                    )))
                    .class(nav_style(false, self.settings_accent()))
                    .padding([4, 0])
                    .width(Length::Fill)
                    .on_press(Message::Page(page))
                    .into(),
                    container(
                        toggler(on).on_toggle(move |value| Message::GlanceSection(key, value)),
                    )
                    .id(cosmic::widget::Id::new(format!(
                        "glance-toggle-{}",
                        widget.key()
                    )))
                    .into(),
                ])
                .spacing(18)
                .align_y(Alignment::Center)
                .into(),
            );
        }
        if show_calendar {
            sections.push(split(
                label("Tomorrow’s events", 14., FG),
                container(toggler(g.show_tomorrow).on_toggle(Message::GlanceTomorrow))
                    .id(cosmic::widget::Id::new("glance-tomorrow"))
                    .into(),
            ));
        }
        // The cached sample switches to the actual combined renderer when
        // Daily overview is enabled; opening this editor starts no providers.
        // Shown whether or not it is on, so the switches have something to change.
        let preview = Some(super::sample::fit(
            self.samples.overview_view().map(|_| Message::Preview),
            240.,
        ));
        let mut parts = Vec::new();
        // The events are always made up, and so is the weather until the
        // desktop has a reading for your city.
        if show_calendar || (show_weather && self.weather_reading.snapshot.is_none()) {
            parts.push(self.sample_note("glance-sample-note", None));
        }
        parts.push(group(Some("Include in this card"), sections));
        if g.enabled {
            parts.push(group(Some("Look"), appearance));
            if !follows {
                parts.push(self.glance_text_section());
            }
        }
        self.widget_template(Widget::Glance, "Daily overview", preview, parts)
    }

    /// A Daily overview part's line: what it still needs, as the Widgets
    /// list says it, or what it shows.
    fn glance_part_status(&self, widget: Widget) -> String {
        let readiness = self.widget_readiness(widget);
        if !readiness.is_empty() {
            return readiness.into();
        }
        match widget {
            Widget::Clock if self.config.clock.format_24h => "24-hour".into(),
            Widget::Clock => "12-hour".into(),
            Widget::Weather => self
                .config
                .location
                .as_ref()
                .map_or_else(String::new, |location| location.name.clone()),
            Widget::Calendar if self.calendar.connection.account.is_empty() => "Connected".into(),
            Widget::Calendar => self.calendar.connection.account.clone(),
            _ => String::new(),
        }
    }

    pub(super) fn clock_page(&self) -> Element<'_, Message> {
        use crate::widget_style::resolver::{ClockFace, ClockSurface, ClockWeight};
        let clock = self.config.clock_layer(self.clock_moment_target());
        let follow = if self.clock_moment_target().is_some() {
            "Usual style"
        } else {
            "Match style"
        };
        let (clock_font, missing_font) = {
            let _scope = crate::widget_style::scope(&self.config);
            let style = crate::widget_style::presentation(
                &self.config,
                self.config.wallpaper_palette(),
                true,
            );
            (style.display.value, style.missing_font)
        };
        // Following the look hides the clock's own style choices; editing a
        // time-of-day layer always shows them.
        let follows = self.clock_moment_target().is_none() && !self.clock_custom && {
            let (now, look) = (
                crate::settings::profiles::LookStyle::of(&self.config),
                self.profiles.applied_style(),
            );
            now.clock == look.clock && now.clock_font == look.clock_font
        };
        // The typefaces show even while following the look: choosing one
        // gives the clock its own style.
        let mut controls: Vec<Element<'_, Message>> = vec![
            label("Font", 14., FG),
            self.clock_font_strip(),
        ];
        controls.extend([
            // A slider, like every other percentage in the app.
            column::with_children(vec![
                split(
                    label(
                        if clock.face.is_some_and(ClockFace::dial) {
                            "Face size"
                        } else {
                            "Text size"
                        },
                        14.,
                        FG,
                    ),
                    row::with_children(
                        // Reset appears only once the size has been changed.
                        (clock.scale != 100)
                            .then(|| {
                                button::text("Reset")
                                    .id(cosmic::widget::Id::new("clock-scale-reset"))
                                    .on_press(Message::ClockScaleReset)
                                    .into()
                            })
                            .into_iter()
                            .chain([label(
                                format!("{}%", clock.scale),
                                13.,
                                self.settings_accent(),
                            )])
                            .collect::<Vec<Element<'_, Message>>>(),
                    )
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .into(),
                ),
                // Live while dragging or stepping; saved once at the end.
                container(completed_slider(
                    slider(50u16..=200, clock.scale.clamp(50, 200), Message::ClockScale)
                        .name(if clock.face.is_some_and(ClockFace::dial) {
                            "Face size"
                        } else {
                            "Text size"
                        })
                        .step(10u16)
                        .on_release(Message::ClockScaleCommit)
                        .width(Length::Fill)
                        .into(),
                    Message::ClockScaleCommit,
                ))
                .id(cosmic::widget::Id::new("clock-scale"))
                .into(),
                // One size model: the box is the clock's size, and the
                // stage corner grows it with the digits. This only fits
                // the time or face inside that box.
                label(
                    if clock.face.is_some_and(ClockFace::dial) {
                        "Sizes the face inside its box. To make the whole clock bigger, drag its corner above."
                    } else {
                        "Sizes the time inside its box. To make the whole clock bigger, drag its corner above."
                    },
                    CAPTION,
                    MUTED,
                ),
            ])
            .spacing(6)
            .into(),
            split(
                label("Alignment", 14., FG),
                segmented(
                    [
                        ("Left", ClockAlignment::Left),
                        ("Center", ClockAlignment::Center),
                        ("Right", ClockAlignment::Right),
                    ]
                    .into_iter()
                    .map(|(name, value)| {
                        (
                            name.into(),
                            clock.alignment == value,
                            Some(Message::ClockAlignment(value)),
                        )
                    })
                    .collect(),
                    self.settings_accent(),
                ),
            ),
        ]);
        if !follows {
            controls.push(split(
                label("Weight", 14., FG),
                segmented(
                    [
                        (follow, None),
                        ("Light", Some(ClockWeight::Light)),
                        ("Regular", Some(ClockWeight::Normal)),
                        ("Bold", Some(ClockWeight::Bold)),
                    ]
                    .into_iter()
                    .map(|(name, value)| {
                        (
                            name.into(),
                            clock.weight == value,
                            value
                                .is_none_or(|weight| {
                                    crate::desktop_theme::font_style_available(cosmic::iced::Font {
                                        weight: weight.native(),
                                        ..clock_font
                                    })
                                })
                                .then_some(self.clock_moment_edit(Message::ClockWeight(value))),
                        )
                    })
                    .collect(),
                    self.settings_accent(),
                ),
            ));
            controls.push(split(
                label("Letter style", 14., FG),
                segmented(
                    [
                        (follow, None),
                        ("Upright", Some(false)),
                        ("Italic", Some(true)),
                    ]
                    .into_iter()
                    .map(|(name, value)| {
                        (
                            name.into(),
                            clock.italic == value,
                            value
                                .is_none_or(|italic| {
                                    crate::desktop_theme::font_style_available(cosmic::iced::Font {
                                        style: if italic {
                                            cosmic::iced::font::Style::Italic
                                        } else {
                                            cosmic::iced::font::Style::Normal
                                        },
                                        ..clock_font
                                    })
                                })
                                .then_some(self.clock_moment_edit(Message::ClockItalic(value))),
                        )
                    })
                    .collect(),
                    self.settings_accent(),
                ),
            ));
        }
        if missing_font.is_some() {
            controls.push(label(
                "Selected font unavailable. Using the system sans-serif.",
                12.,
                MUTED,
            ));
        } else if !crate::desktop_theme::font_style_available(clock_font) {
            controls.push(label("Using the closest installed font style.", 12., MUTED));
        }
        if !self.config.glance.enabled {
            controls.push(switch(
                "Center vertically",
                "In the middle of its card",
                clock.center_vertically,
                Message::ClockVertical,
            ));
        }
        let content = vec![
            self.search_target(
                "clock-time-format",
                switch(
                    "24-hour time",
                    "Show 14:00 instead of 2:00 PM",
                    clock.format_24h,
                    Message::ClockFormat,
                ),
            ),
            switch("Show the date", "", clock.show_date, Message::ClockDate),
            self.search_target(
                "clock-click-through",
                switch(
                    "Pass clicks through clock faces",
                    "Send clicks to the desktop. You can still edit the clock from Home.",
                    clock.click_through,
                    Message::ClockClickThrough,
                ),
            ),
        ];
        let scene_row = clock.depth || self.picture_wallpaper();
        let mut face_rows: Vec<Element<'_, Message>> = Vec::new();
        if self.clock_moment_target().is_none() {
            face_rows.push(split(
                detail(
                    "Match the desktop style",
                    "Face, font, weight, letter style and background come from the look",
                ),
                container(toggler(follows).on_toggle(Message::ClockFollowStyle))
                    .id(cosmic::widget::Id::new("clock-follow-style"))
                    .into(),
            ));
        }
        face_rows.push(self.clock_face_gallery(follow));
        if !follows {
            face_rows.extend([
                split(detail("Background", if self.config.glance.enabled {
                    "For the separate clock; Daily overview keeps its own"
                } else {
                    "Behind the time"
                }), segmented(
                    [(follow, None), ("None", Some(ClockSurface::None)), ("Card", Some(ClockSurface::Panel))]
                        .into_iter().map(|(name, value)| (name.into(), clock.surface == value,
                            Some(self.clock_moment_edit(Message::ClockSurface(value)))))
                        .collect(), self.settings_accent())),
            ]);
        }
        if scene_row {
            let switch = toggler(clock.depth).on_toggle(Message::ClockDepth);
            // Once it's on, a blocked switch says why and offers the one fix.
            let block = clock.depth.then(|| self.depth_block()).flatten();
            let lighting = clock.depth && block.is_none();
            const TITLE: &str = "Let the scene cover the clock";
            face_rows.push(match block {
                // Two ways out get a row of their own under the switch.
                Some(super::depth::Block {
                    reason,
                    fix: Some((fix, message)),
                    alternative: Some((other, instead)),
                }) => column::with_children(vec![
                    split(detail_state(TITLE, reason), switch.into()),
                    container(
                        row::with_children(vec![
                            container(button::standard(fix).on_press(message))
                                .id(cosmic::widget::Id::new("clock-depth-fix"))
                                .into(),
                            container(button::standard(other).on_press(instead))
                                .id(cosmic::widget::Id::new("clock-depth-alternative"))
                                .into(),
                        ])
                        .spacing(8)
                        .wrap(),
                    )
                    .width(Length::Fill)
                    .align_x(Alignment::End)
                    .into(),
                ])
                .spacing(8)
                .into(),
                Some(super::depth::Block {
                    reason,
                    fix: Some((fix, message)),
                    alternative: None,
                }) => split(
                    detail_state(TITLE, reason),
                    cosmic::widget::row![
                        container(button::standard(fix).on_press(message))
                            .id(cosmic::widget::Id::new("clock-depth-fix")),
                        switch,
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center)
                    .into(),
                ),
                Some(super::depth::Block { reason, fix: None, .. }) => {
                    split(detail_state(TITLE, reason), switch.into())
                }
                None => split(
                    detail(
                        TITLE,
                        "The picture’s foreground covers the bottom of the time",
                    ),
                    switch.into(),
                ),
            });
            if (clock.depth && !self.ridge_wallpaper())
                || self.scenes.model != super::depth::ModelState::Missing
            {
                face_rows.push(self.scene_model_row());
            }
            if lighting {
                face_rows.push(split(
                    label("Scene lighting", 14., FG),
                    container(segmented(
                        crate::depth::Lighting::ALL
                            .into_iter()
                            .map(|value| {
                                (
                                    value.label().into(),
                                    clock.lighting == value,
                                    Some(Message::ClockLighting(value)),
                                )
                            })
                            .collect(),
                        self.settings_accent(),
                    ))
                    .id(cosmic::widget::Id::new("clock-lighting"))
                    .into(),
                ));
            }
        }
        let face = self.search_target("clock-face", group(Some("Face"), face_rows));
        self.widget_template(
            Widget::Clock,
            "Clock",
            Some(self.clock_stage_view()),
            vec![
                self.moment_clock_target_view(),
                group(Some("Time and date"), content),
                face,
                group(Some("Text"), controls),
            ],
        )
    }

    /// Show current choices without opening each page. These captions are
    /// state, so the preference for explanatory text cannot hide them.
    fn settings_home(&self) -> Element<'_, Message> {
        let accent = self.settings_accent();
        let entry = |symbol: &'static str, page: AppSettingsPage, description: String| {
            let mark = container(icon::from_name(symbol).size(19).icon())
                .center(34.)
                .class(cosmic::theme::Container::custom(move |theme| {
                    let ink = surface_color(theme, accent);
                    cosmic::iced::widget::container::Style {
                        background: Some(Background::Color(Color { a: 0.12, ..ink })),
                        icon_color: Some(ink),
                        border: Border {
                            radius: 10.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                }));
            button::custom(
                row::with_children(vec![
                    mark.into(),
                    detail_state(page.tab_title(), description),
                    icon::from_name("go-next-symbolic").size(16).icon().into(),
                ])
                .spacing(14)
                .align_y(Alignment::Center),
            )
            .id(cosmic::widget::Id::new(format!(
                "app-settings-{}",
                page.key()
            )))
            .name(page.title())
            .class(nav_style(false, accent))
            .padding([6, 4])
            .width(Length::Fill)
            .on_press(Message::AppSettingsPage(page))
        };
        let operation = if self.service_known && self.service.standalone {
            "Running · Started manually"
        } else if preview() {
            "Start, stop or repeat setup"
        } else if !self.service_known {
            "Checking…"
        } else if self.widgets_stopped() {
            "Stopped"
        } else if self.service.startup {
            "Running · Starts at sign-in"
        } else {
            "Running · Sign-in startup off"
        };
        let motion = if self.config.settings_animations && self.system_animations {
            "Animations on"
        } else {
            "Animations off"
        };
        let explanations = if self.config.show_explanations {
            "Explanations shown"
        } else {
            "Explanations on request"
        };
        let halcyon = cosmic::widget::settings::section()
            .add(entry(
                "system-log-out-symbolic",
                AppSettingsPage::Operation,
                operation.into(),
            ))
            .add(entry(
                "view-dual-symbolic",
                AppSettingsPage::Interface,
                format!("{motion} · {explanations}"),
            ))
            .add(entry(
                "software-update-available-symbolic",
                AppSettingsPage::Updates,
                self.updates_summary_line(),
            ))
            .add(entry(
                "security-medium-symbolic",
                AppSettingsPage::Privacy,
                if self.usage_enabled {
                    "Usage reporting on".into()
                } else {
                    "Usage reporting off".into()
                },
            ))
            .add(entry(
                "help-browser-symbolic",
                AppSettingsPage::Help,
                "Check your setup or report a problem".into(),
            ));
        column::with_children(vec![
            split(
                heading(
                    Page::General.nav_title(),
                    "How Halcyon starts, updates and behaves.",
                ),
                pill(concat!("Halcyon ", env!("CARGO_PKG_VERSION")), accent),
            ),
            halcyon.into(),
        ])
        .spacing(16)
        .into()
    }

    pub(super) fn general_page(&self) -> Element<'_, Message> {
        let selected = self.app_settings_page;
        let content = match selected {
            AppSettingsPage::Home => return self.settings_home(),
            AppSettingsPage::Operation => self.app_operation_page(),
            AppSettingsPage::Interface => self.app_interface_page(),
            AppSettingsPage::Privacy => self.privacy_section(),
            AppSettingsPage::Updates => self.updates_section(),
            AppSettingsPage::WhatsNew => self.whats_new_page(),
            AppSettingsPage::Help => self.help_page(),
        };
        let mut parts = Vec::new();
        if !(selected == AppSettingsPage::Help && self.support.report.is_some())
        {
            parts.push(heading(
                selected.title(),
                match selected {
                    AppSettingsPage::Operation => "How Halcyon runs and starts.",
                    AppSettingsPage::Interface => "How this window looks and behaves.",
                    AppSettingsPage::Privacy => {
                        "What Halcyon shares, and what stays on your computer."
                    }
                    AppSettingsPage::Updates => "Which version you have and how it updates.",
                    AppSettingsPage::WhatsNew => "New in this version.",
                    AppSettingsPage::Help => "Get help, or tell us about a problem.",
                    AppSettingsPage::Home => "",
                },
            ));
        }
        parts.push(content);
        column::with_children(parts).spacing(20).into()
    }

    fn app_operation_page(&self) -> Element<'_, Message> {
        let mut startup = toggler(self.service.startup);
        let ready = self.service_known && !self.busy && !preview();
        if ready {
            startup = startup.on_toggle(Message::Startup);
        }
        // The first row says whether Halcyon is on, with the way to change it.
        let running = self.service.running;
        let action = button::standard(if running { "Stop" } else { "Start" })
            .id(cosmic::widget::Id::new("service-running"))
            .on_press_maybe(ready.then_some(Message::Background(!running)))
            .into();
        let state = if self.service_known && self.service.standalone {
            group_row_state(
                "Halcyon is running",
                "Started outside the service. Close it where you launched it.",
                cosmic::widget::space().width(0.).height(0.).into(),
            )
        } else if preview() {
            group_row_state("Halcyon", "Not available in this preview", action)
        } else if !self.service_known {
            group_row_state("Halcyon", "Checking…", action)
        } else if running {
            group_row_state(
                "Halcyon is running",
                "Widgets, colors and schedules are active.",
                action,
            )
        } else {
            group_row_state(
                "Halcyon is stopped",
                "Nothing on your desktop is managed.",
                action,
            )
        };
        column::with_children(vec![
            group(
                Some("Running"),
                vec![
                    // Show widgets lives on the Widgets page only.
                    state,
                    group_row("Start when you sign in", "", startup.into()),
                ],
            ),
            group(
                Some("Setting up"),
                vec![
                    group_row(
                        "Set up again",
                        "Pick a look, dock, widgets and weather step by step",
                        button::standard("Start")
                            .on_press_maybe((!self.busy).then_some(Message::OpenWizard))
                            .into(),
                    ),
                ],
            ),
            self.search_target("stop-using", group(None, self.stop_using_rows())),
        ])
        .spacing(16)
        .into()
    }

    /// One way out: the desktop from before Halcyon, the widgets stopped
    /// now and at sign-in, then the command that removes the package.
    fn stop_using_rows(&self) -> Vec<Element<'_, Message>> {
        use crate::settings::StopUsing;
        let state = self.stop_using;
        let mut rows = vec![group_row(
            "Stop using Halcyon",
            "Put your desktop back, stop the widgets, then remove the app",
            button::standard("Stop using…")
                .id(cosmic::widget::Id::new("stop-using-open"))
                .on_press_maybe(
                    (state == StopUsing::Closed && !self.busy).then_some(Message::StopUsing(true)),
                )
                .into(),
        )];
        match state {
            StopUsing::Closed => {}
            StopUsing::Confirm => {
                rows.push(detail_state(
                    "Stop using Halcyon?",
                    if self.desktop_recovery.info.is_some() {
                        "Your desktop goes back to how it was before Halcyon. The widgets stop and won’t start when you sign in. Undo for the desktop stays on Changes."
                    } else {
                        "Halcyon has no copy of your desktop from before its first change, so your desktop stays as it is. The widgets stop and won’t start when you sign in."
                    },
                ));
                rows.push(
                    row::with_children(vec![
                        cosmic::widget::space().width(Length::Fill).into(),
                        button::text("Cancel")
                            .id(cosmic::widget::Id::new("stop-using-cancel"))
                            .on_press(Message::StopUsing(false))
                            .into(),
                        button::destructive("Stop using Halcyon")
                            .id(cosmic::widget::Id::new("stop-using-confirm"))
                            .on_press_maybe(
                                (!self.busy && !self.desktop_recovery.busy)
                                    .then_some(Message::StopUsingConfirm),
                            )
                            .into(),
                    ])
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .into(),
                );
            }
            StopUsing::Working => {
                rows.push(label("Putting your desktop back…", 13., MUTED));
            }
            StopUsing::Done { restored } => {
                let mut lines = vec![if restored {
                    "Your desktop is back as it was before Halcyon."
                } else {
                    "Your desktop stays as it is."
                }];
                lines.push(if preview() {
                    "The widgets aren’t changed in this preview."
                } else {
                    "The widgets are stopped and won’t start when you sign in."
                });
                rows.push(detail_state("Halcyon is stopped", lines.join(" ")));
                rows.push(label("To remove the app, run this in a terminal:", 13., FG));
                let command = crate::settings::removal_command(
                    self.updates.identity.as_ref().map(|i| i.channel),
                );
                rows.push(split(
                    container(text::monotext(command).size(13))
                        .id(cosmic::widget::Id::new("stop-using-command"))
                        .width(Length::Fill)
                        .into(),
                    row::with_children(vec![
                        button::standard("Copy")
                            .id(cosmic::widget::Id::new("stop-using-copy"))
                            .on_press(Message::CopyRemoval)
                            .into(),
                        button::text("Done")
                            .id(cosmic::widget::Id::new("stop-using-done"))
                            .on_press(Message::StopUsing(false))
                            .into(),
                    ])
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .into(),
                ));
            }
        }
        rows
    }

    fn app_interface_page(&self) -> Element<'_, Message> {
        column::with_children(vec![
            group(Some("This window"), vec![
                self.search_target("settings-motion", group_row(
                    "Animate settings",
                    "Sections slide open when you expand them",
                    toggler(self.config.settings_animations).on_toggle(Message::SettingsAnimations).into(),
                )),
                self.search_target("settings-explanations", group_row(
                    "Show explanations",
                    "Show what each setting does under its name. Off, point at or click ? beside a name to read it.",
                    container(toggler(self.config.show_explanations).on_toggle(Message::ShowExplanations))
                        .id(cosmic::widget::Id::new("settings-explanations-toggle"))
                        .into(),
                )),
            ]),
        ])
        .spacing(16)
        .into()
    }

    /// Everything waiting, each with Resume. Applying and discarding stay on
    /// the screen that owns the preview.
    pub(super) fn not_applied_section(&self) -> Element<'_, Message> {
        let kept = self.kept_previews();
        let mut rows: Vec<Element<'_, Message>> = kept
            .iter()
            .map(|item| {
                group_row_state(
                    item.title.clone(),
                    if item.conflict {
                        "Changed on your desktop too · choose what to keep"
                    } else {
                        "Not applied"
                    },
                    button::text("Resume")
                        .id(cosmic::widget::Id::new(format!("resume-{}", item.title)))
                        .on_press(Message::ResumeKept(item.target.clone()))
                        .into(),
                )
            })
            .collect();
        if rows.is_empty() {
            rows.push(detail_state(
                "Nothing waiting",
                "Previews you leave stay listed here.",
            ));
        }
        group(Some("Not applied yet"), rows)
    }

}
