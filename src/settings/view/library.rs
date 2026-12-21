//! Widget discovery uses the same sample providers as the desktop previews.
//! The filter and query belong to this Settings window, outside the desktop draft.
use super::*;
use crate::settings::navigation;

pub(super) fn description(widget: Widget) -> &'static str {
    match widget {
        Widget::Clock => "Time and date",
        Widget::Weather => "Forecast for a city",
        Widget::Calendar => "Today’s events",
        Widget::Devbox => "CPU, memory and more",
        Widget::Notes => "Notes and checklists",
        Widget::Focus => "Work sessions and breaks",
        Widget::Music => "Appears when a track is loaded",
        Widget::Projects => "Git projects and local changes",
        Widget::Glance => "Clock, weather and calendar",
        Widget::Devices => "Battery of connected devices",
        Widget::Messages => "Phone texts via KDE Connect",
        Widget::Folder => "Recent files from a local folder",
        Widget::Markets => "Stocks, currency pairs and charts",
        Widget::Tiles => "Values from JSON files or URLs",
        Widget::Mixer => "Volumes, microphone and sound output",
        Widget::Storage => "Free space and large folders",
        Widget::Github => "Repository activity, pull requests and checks",
        Widget::Network => "Live upload and download history",
        Widget::Clipboard => "Recent copies, only with your permission",
        Widget::Countdown => "Time until a date you choose",
        Widget::Habits => "Daily checkmarks and streaks",
        Widget::Briefing => "Weather, events and reminders",
        Widget::QuickLaunch => "Favorite apps, folders and links",
        Widget::Scratchpad => "Keep temporary text, links and images",
    }
}
pub(super) fn natural(widget: Widget, config: &Config) -> [f32; 2] {
    match widget {
        Widget::Clock | Widget::Weather => crate::widget_presentation::metrics(widget).natural,
        Widget::Glance => [360., 232.],
        Widget::Calendar => [360., 320.],
        Widget::Projects => [360., 272.],
        Widget::Devbox => [360., 308.],
        Widget::Markets => [360., config.markets.quote_height()],
        Widget::Tiles => [340., 204.],
        _ => crate::tools::cards::size(widget, config),
    }
}

/// Search the same vocabulary as the sidebar, limited to widget destinations.
/// Multi-word queries must match all words, in any order.
fn matches_query(widget: Widget, query: &str) -> bool {
    if query.trim().is_empty() {
        return true;
    }
    let mut terms = format!(
        "{} {} {}",
        widget.key(),
        widget.title(),
        description(widget)
    );
    for hit in navigation::all_search_hits()
        .iter()
        .filter(|hit| hit.page == navigation::widget_page(widget))
    {
        terms.push(' ');
        terms.push_str(hit.label);
        terms.push(' ');
        terms.push_str(hit.terms);
    }
    let terms = terms.to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .all(|word| terms.contains(word))
}

impl Settings {
    /// Take the initial order once. Toggling a card must never move another
    /// widget under the pointer or change the keyboard return position.
    pub(in crate::settings) fn order_library(&mut self) {
        let mut order: Vec<_> = [
            Widget::Glance,
            Widget::Clock,
            Widget::Weather,
            Widget::Calendar,
        ]
        .into_iter()
        .chain(Widget::MORE)
        .collect();
        order.sort_by_key(|&widget| !self.config.widget_selected(widget));
        self.library_order = order;
    }

    fn library_widgets(&self) -> Vec<Widget> {
        self.library_order
            .iter()
            .copied()
            .filter(|widget| !self.library_on_desktop || self.config.widget_selected(*widget))
            .filter(|&widget| matches_query(widget, &self.library_query))
            .collect()
    }

    pub(super) fn overview_page(&self) -> Element<'_, Message> {
        if self.canvas_visible() {
            return self.canvas_page();
        }
        let widgets = self.library_widgets();
        let count = Widget::ALL
            .iter()
            .filter(|&&widget| self.config.widget_selected(widget))
            .count();
        let mut search = text_input::search_input("Find a widget", &self.library_query)
            .id(cosmic::widget::Id::new("library-search"))
            .on_input(Message::LibrarySearch)
            .width(Length::Fill);
        if let Some(&first) = widgets.first() {
            search = search.on_submit(move |_| Message::Page(navigation::widget_page(first)));
        }
        let filter = |selected, title: &'static str, count: usize, id: &'static str| {
            let content = row::with_children(vec![
                label(title, BODY, FG),
                value_text(count.to_string(), CAPTION, MUTED),
            ])
            .spacing(6)
            .align_y(Alignment::Center);
            button::custom(content)
                .name(format!("{title} · {count}"))
                .id(id.into())
                .class(chip_style(
                    self.library_on_desktop == selected,
                    self.settings_accent(),
                ))
                .padding([7, 12])
                .on_press(Message::LibraryOnDesktop(selected))
                .into()
        };
        let tabs = row::with_children(vec![
            filter(true, "On desktop", count, "library-selected"),
            filter(false, "All widgets", Widget::ALL.len(), "library-all"),
        ])
        .spacing(4);
        let mut arrange = row::with_children(vec![
            button::text("Edit layout")
                .id("canvas-start".into())
                .name("Arrange in this window")
                .on_press(Message::Canvas(crate::settings::canvas::Message::Start))
                .into(),
        ])
        .align_y(Alignment::Center)
        .spacing(6);
        if !self.widgets_stopped() {
            arrange = arrange.push(
                button::suggested("Arrange")
                    .leading_icon(icon::from_name("view-grid-symbolic").size(18))
                    .id("arrange-widgets".into())
                    .name("Arrange on desktop")
                    .on_press_maybe((!self.busy).then_some(Message::ArrangeWidgets)),
            );
        } else if !self.offers_setup() {
            arrange = arrange.push(self.start_widgets_button());
        }

        let width = self.content_width();
        let gap = if width < 650. { 10. } else { 14. };
        // Give each thumbnail at least 170 px on a standard window.
        // A small tiled window still has room for three compact previews.
        let minimum = if width < 600. { 160. } else { 170. };
        let columns = (((width + gap) / (minimum + gap)) as usize).clamp(1, 5);
        let tile_width = ((width - (columns - 1) as f32 * gap) / columns as f32).floor();
        let mut parts = vec![
            split(
                heading("Widgets", ""),
                container(search)
                    .max_width(300.)
                    .width((width * 0.54).min(300.))
                    .into(),
            ),
            if width < 455. {
                column::with_children(vec![tabs.into(), arrange.into()])
                    .spacing(6)
                    .into()
            } else {
                split(tabs.into(), arrange.into())
            },
        ];
        if self.offers_setup() {
            parts.push(
                container(self.setup_card())
                    .id("guided-setup")
                    .width(Length::Fill)
                    .into(),
            );
        }
        if !self.config.widgets_visible {
            parts.push(split(
                label("Widgets are hidden", BODY, FG),
                button::standard("Show widgets")
                    .id("library-show-all".into())
                    .on_press(Message::Desktop(true))
                    .into(),
            ));
        }
        // Pick the destination before adding a widget. With one display the
        // first row of cards goes directly below the filters.
        if self.displays.outputs().len() > 1 {
            parts.push(self.monitor_overview());
        }
        if widgets.is_empty() {
            let (copy, button_title, action) = if self.library_on_desktop {
                (
                    "No matching widgets on your desktop",
                    "Browse all",
                    Message::LibraryOnDesktop(false),
                )
            } else {
                (
                    "No widgets found",
                    "Clear search",
                    Message::LibrarySearch(String::new()),
                )
            };
            parts.push(frame(
                split(
                    label(copy, BODY, FG),
                    button::standard(button_title).on_press(action).into(),
                ),
                SURFACE,
                LINE,
                14,
            ));
        } else {
            let tiles = widgets
                .into_iter()
                .map(|widget| self.library_tile(widget, tile_width));
            parts.push(
                container(row::with_children(tiles).spacing(gap).grid(columns))
                    .id("widget-library")
                    .width(Length::Fill)
                    .into(),
            );
        }

        // Keep the full arrangement next to its controls. Reflow them
        // without losing focus when a sidebar submenu narrows the window.
        parts.push(super::adaptive::page(
            self.library_display(),
            self.widget_preferences(),
            [250., 300.],
            super::adaptive::Pattern::Balanced,
        ));
        column::with_children(parts)
            .spacing(if self.compact_widget_list() { 12 } else { 16 })
            .into()
    }

    fn library_tile(&self, widget: Widget, width: f32) -> Element<'_, Message> {
        let on = self.config.widget_selected(widget);
        let status = self.widget_status(widget);
        let key = widget.key();
        let height = (width * 0.57).clamp(88., 146.);
        let source = self
            .placement
            .display_size(key)
            .filter(|size| crate::layout::valid_size(*size))
            .unwrap_or_else(|| natural(widget, &self.config));
        let scale = ((width - 20.) / source[0]).min((height - 14.) / source[1]);
        let card = profiles::card(widget, source.map(|side| side * scale), &self.config, scale);
        let sample = container(card)
            .center_x(Length::Fill)
            .center_y(height)
            .clip(true);
        let open = Message::Page(navigation::widget_page(widget));
        let thumbnail = button::custom(sample)
            .name(format!("Edit {}. {}", widget.title(), description(widget)))
            .id(cosmic::widget::Id::new(format!("widget-open-{key}")))
            .padding(0)
            .width(Length::Fill)
            .class(library_style(
                self.config.wallpaper_palette(),
                needs_contrast_backdrop(widget, &self.config),
            ))
            .on_press(open.clone());
        let title = button::custom(label(widget.title(), BODY, FG))
            .class(nav_style(false, self.settings_accent()))
            .padding([4, 0])
            .width(Length::Fill)
            .on_press(open);
        let toggle = container(focus::control(
            Some(format!("Show {}", widget.title())),
            Some(on),
            toggler(on)
                .width(Length::Shrink)
                .on_toggle(move |value| Message::Widget(widget, value))
                .into(),
        ))
        .id(cosmic::widget::Id::new(format!("widget-toggle-{key}")));
        let mut parts = vec![
            thumbnail.into(),
            row::with_children(vec![title.into(), toggle.into()])
                .align_y(Alignment::Center)
                .spacing(4)
                .width(Length::Fill)
                .into(),
        ];
        if on
            && status.show_in_library(
                self.displays.outputs().len() > 1
                    || self.config.monitor_preference(widget).is_some(),
            )
        {
            parts.push(
                row::with_children(vec![
                    container(value_text(status.text.clone(), CAPTION, MUTED))
                        .width(Length::Fill)
                        .into(),
                    status.button(widget, self.busy),
                ])
                .spacing(2)
                .align_y(Alignment::Center)
                .into(),
            );
        } else if self.config.widget_host(widget) != widget {
            parts.push(label("In Daily overview", CAPTION, MUTED));
        }
        column::with_children(parts).spacing(4).width(width).into()
    }

    fn library_display(&self) -> Element<'_, Message> {
        let height = (self.content_width() * 0.37)
            .min(self.preview_cap().max(164.) - 2. * super::gallery::PREVIEW_INSET);
        let scene = match self.profiles.preview() {
            Some(preview) => self.profile_scene(preview.clone(), height, true, true),
            None => self.placement_picture(height, false),
        };
        let mut preview = column::with_children(vec![
            container(super::gallery::preview_mount(
                scene,
                self.settings_accent(),
                self.placement.screen(),
                height,
            ))
            .id("desktop-scene")
            .width(Length::Fill)
            .into(),
            self.sample_note("home-sample-note", Some("uses your layout")),
        ])
        .spacing(8);
        if !self.offers_setup() {
            preview = preview.push(
                container(
                    button::text("Open guided setup")
                        .id("widgets-setup".into())
                        .on_press(Message::OpenWizard),
                )
                .id("guided-setup"),
            );
        }
        preview.into()
    }
}

fn needs_contrast_backdrop(widget: Widget, config: &Config) -> bool {
    match widget {
        Widget::Clock => true,
        // Daily overview can keep its own background independently of
        // the shared widget surface, including in a legacy layout.
        Widget::Glance => !config.glance_panel(),
        _ => config.transparent_widgets(),
    }
}

/// A low-contrast surround keeps borderless cards legible independently of
/// the Settings theme. The wallpaper itself stays in the layout picture.
fn library_style(palette: Palette, borderless: bool) -> cosmic::theme::Button {
    let light = crate::desktop_theme::luminance(palette.foreground) > 0.18;
    // A pointer press deepens the tint without imitating keyboard focus.
    let style = move |theme: &cosmic::Theme, focused: bool, tint: f32| {
        let base: Color = if borderless {
            if light {
                Color::from_rgb8(61, 65, 71)
            } else {
                Color::from_rgb8(207, 211, 217)
            }
        } else {
            theme.current_container().component.base.into()
        };
        let mix = |weight: f32| {
            let weight = weight + tint;
            let weight = if borderless { weight * 0.65 } else { weight };
            let channel = |a: f32, b: f32| a + (b - a) * weight;
            Color::from_rgb(
                channel(base.r, palette.accent.r),
                channel(base.g, palette.accent.g),
                channel(base.b, palette.accent.b),
            )
        };
        cosmic::widget::button::Style {
            background: Some(Background::Gradient(
                cosmic::iced::gradient::Linear::new(2.35)
                    .add_stop(0., mix(0.21))
                    .add_stop(1., mix(0.045))
                    .into(),
            )),
            border_radius: theme.cosmic().corner_radii.radius_m.into(),
            border_color: if focused || theme.theme_type.is_high_contrast() {
                theme.cosmic().accent.base.into()
            } else {
                Color::TRANSPARENT
            },
            border_width: if focused { 2. } else { 1. },
            ..Default::default()
        }
    };
    cosmic::theme::Button::Custom {
        active: Box::new(move |focused, theme| style(theme, focused, 0.)),
        hovered: Box::new(move |focused, theme| style(theme, focused, 0.11)),
        pressed: Box::new(move |focused, theme| style(theme, focused, 0.22)),
        disabled: Box::new(move |theme| style(theme, false, 0.)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_respects_daily_overviews_own_background() {
        use crate::config::GlanceStyle;
        let mut config = Config::default();
        config.glance.own_background = true;
        config.glance.style = GlanceStyle::Transparent;
        assert!(needs_contrast_backdrop(Widget::Glance, &config));
        config.glance.style = GlanceStyle::Panel;
        assert!(!needs_contrast_backdrop(Widget::Glance, &config));
        assert!(needs_contrast_backdrop(Widget::Clock, &config));
    }

    #[test]
    fn library_matches_names_and_purpose_without_unrelated_partial_results() {
        assert!(matches_query(Widget::QuickLaunch, "favorite APPS"));
        assert!(matches_query(Widget::Mixer, "microphone"));
        assert!(matches_query(Widget::Devbox, "memory cpu"));
        assert!(!matches_query(Widget::Clock, "memory cpu"));
        assert!(
            Widget::ALL
                .into_iter()
                .all(|widget| matches_query(widget, widget.title()))
        );
    }
}
