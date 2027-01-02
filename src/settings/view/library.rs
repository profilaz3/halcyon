//! Every widget at once: a grid of small pictures and, beside it, either the
//! picked widget or the settings all widgets share. Both fit the window.
use super::desktop::{WARN, line};
use super::looks_page::{AROUND, NOTE, TITLE};
use super::profiles::tile_style;
use super::*;
use crate::settings::navigation;

const GAP: f32 = 12.;
const TILE_GAP: f32 = 6.;
/// The name under a tile's picture, with the tile's own border.
const NAME: f32 = 20.;
const BADGE: f32 = 20.;
/// Dark glass, readable on any picture.
const BADGE_GROUND: Color = Color::from_rgba(0.08, 0.08, 0.10, 0.72);
const BADGE_EDGE: Color = Color::from_rgba(1., 1., 1., 0.28);
/// A lower picture says nothing: the page scrolls instead.
const SMALLEST: f32 = 40.;
pub(super) const ROW: f32 = 32.;

/// The columns and picture size that make the largest tiles fit without
/// scrolling.
fn tiles(count: usize, width: f32, room: f32) -> (usize, [f32; 2]) {
    let sizes = (3..=6).map(|columns| {
        let rows = count.div_ceil(columns) as f32;
        let wide = ((width - TILE_GAP * (columns - 1) as f32) / columns as f32).floor();
        let high = ((room + TILE_GAP) / rows - TILE_GAP - NAME).min(wide * 0.62);
        (columns, [wide, high.max(SMALLEST).floor()], high >= SMALLEST)
    });
    let (columns, size, _) = sizes
        .max_by(|(_, a, fits), (_, b, other)| {
            fits.cmp(other)
                .then((a[0] * a[1]).total_cmp(&(b[0] * b[1])))
        })
        .expect("a range of columns");
    (columns, size)
}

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

/// The grid's order. It never changes, so a widget stays where it was found.
fn library() -> impl Iterator<Item = Widget> {
    [
        Widget::Glance,
        Widget::Clock,
        Widget::Weather,
        Widget::Calendar,
    ]
    .into_iter()
    .chain(Widget::MORE)
}

/// One line of the side pane: what it sets, how it is now, and where it leads.
pub(super) fn pane_link<'a>(
    title: &'static str,
    value: impl Into<String>,
    message: Message,
    id: String,
    accent: Color,
) -> Element<'a, Message> {
    link_line(title, value, message, id, accent, ROW)
}

/// The same in a card whose lines have another height.
pub(super) fn link_line<'a>(
    title: &'static str,
    value: impl Into<String>,
    message: Message,
    id: String,
    accent: Color,
    height: f32,
) -> Element<'a, Message> {
    #[cfg(test)]
    super::drawn::note(title);
    button::custom(
        row::with_children(vec![
            label(title, BODY, FG),
            container(line(value, CAPTION, MUTED))
                .align_right(Length::Fill)
                .into(),
            icon::from_name("go-next-symbolic").size(14).icon().into(),
        ])
        .spacing(8)
        .height(Length::Fill)
        .align_y(Alignment::Center),
    )
    .id(cosmic::widget::Id::new(id))
    .class(nav_style(false, accent))
    .padding([0, 12])
    .width(Length::Fill)
    .height(height)
    .on_press(message)
    .into()
}

fn pane_switch<'a>(
    title: &'static str,
    name: String,
    on: bool,
    id: String,
    change: impl Fn(bool) -> Message + 'a,
) -> Element<'a, Message> {
    container(split(
        label(title, BODY, FG),
        container(toggler(on).name(name).on_toggle(change))
            .id(cosmic::widget::Id::new(id))
            .into(),
    ))
    .padding([0, 12])
    .center_y(ROW)
    .into()
}

/// Each line has a slot: a choice can add a line above the named links.
pub(super) fn pane_rows(rows: Vec<Element<'_, Message>>) -> Element<'_, Message> {
    let mut body = Vec::new();
    for (index, line) in rows.into_iter().enumerate() {
        if index > 0 {
            body.push(separator());
        }
        body.push(slot(line));
    }
    frame(column::with_children(body).into(), SURFACE, LINE, 0)
}

impl Settings {
    pub(super) fn overview_page(&self) -> Element<'_, Message> {
        if self.canvas_visible() {
            return self.canvas_page();
        }
        let notes: Vec<_> = self.widgets_notes().into_iter().map(slot).collect();
        let above = notes.len() as f32 * (NOTE + GAP);
        let room = self.window.height - AROUND - TITLE - above;
        let width = self.content_width();
        let side = (width * 0.28).clamp(192., 260.).floor();
        let grid = width - side - GAP;
        let (columns, size) = tiles(Widget::ALL.len(), grid, room);
        let pane = match self.picked_widget {
            Some(widget) => self.widget_pane(widget, side),
            None => self.shared_pane(side),
        };
        // A pane has its own named controls, so each one starts a new tree.
        let pane = container(
            container(pane).id(cosmic::widget::Id::new(format!(
                "widget-pane-{}",
                self.picked_widget.map_or("all", Widget::key)
            ))),
        )
        .width(side);
        let body = row::with_children(vec![
            container(
                cosmic::iced::widget::Grid::with_children(
                    library().map(|widget| self.library_tile(widget, size)),
                )
                .columns(columns)
                .height(Length::Shrink)
                .spacing(TILE_GAP),
            )
            .id("widget-library")
            .width(grid)
            .into(),
            pane.into(),
        ])
        .spacing(GAP);
        // The notes share one place, so that the page below stays the same
        // one when a note comes or goes.
        let below = if notes.is_empty() { 0. } else { GAP };
        let notes = column::with_children(notes)
            .spacing(GAP)
            .padding(cosmic::iced::Padding::ZERO.bottom(below));
        column::with_children(vec![notes.into(), body.into()]).into()
    }

    pub(super) fn widgets_title(&self) -> Element<'_, Message> {
        let arrange = title_action("Arrange", "canvas-start")
            .name("Arrange widgets")
            .on_press(Message::Canvas(crate::settings::canvas::Message::Start));
        self.title_row("Widgets", vec![arrange.into()])
    }

    /// What keeps widgets off the desktop, and which display they go to.
    fn widgets_notes(&self) -> Vec<Element<'_, Message>> {
        let mut notes = Vec::new();
        if self.offers_setup() {
            notes.push(
                container(self.setup_note())
                    .center_y(NOTE)
                    .into(),
            );
        } else if self.widgets_stopped() {
            notes.push(self.stopped_note());
        }
        if !self.config.widgets_visible {
            notes.push(
                container(split(
                    label("Widgets are hidden", BODY, MUTED),
                    button::standard("Show widgets")
                        .id("library-show-all".into())
                        .on_press(Message::Desktop(true))
                        .into(),
                ))
                .center_y(NOTE)
                .into(),
            );
        }
        if self.displays.outputs().len() > 1 {
            notes.push(
                container(self.widget_displays_row())
                    .center_y(NOTE)
                    .into(),
            );
        }
        notes.extend(self.ignored_settings_banner());
        notes
    }

    /// The card as it looks on the person's own wallpaper.
    fn widget_picture(&self, widget: Widget, [width, height]: [f32; 2]) -> Element<'_, Message> {
        let source = self.real_size(widget);
        let scale = (width * 0.88 / source[0]).min(height * 0.86 / source[1]);
        let card = profiles::card(widget, source.map(|side| side * scale), &self.config, scale);
        let mut layers = self.home_backdrop([width, height]);
        layers.push(container(card).center_x(width).center_y(height).into());
        container(cosmic::iced::widget::stack(layers))
            .width(width)
            .height(height)
            .clip(true)
            .into()
    }

    /// Clicking a tile shows the widget beside the grid; its badge adds or
    /// removes it at once.
    fn library_tile(&self, widget: Widget, [width, height]: [f32; 2]) -> Element<'_, Message> {
        let on = self.config.widget_selected(widget);
        let picked = self.picked_widget == Some(widget);
        let (key, title) = (widget.key(), widget.title());
        let help = on && self.widget_status(widget).needs_help();
        let no_room = self.needs_room(widget);
        let tile = button::custom(column::with_children(vec![
            self.widget_picture(widget, [width - 2., height]),
            container(line(title, 12., if on { FG } else { MUTED }))
                .center_x(width - 2.)
                .center_y(NAME - 2.)
                .into(),
        ]))
        .name(title)
        .description(if no_room {
            format!("{}. No room on this display", description(widget))
        } else {
            description(widget).to_owned()
        })
        .selected(picked)
        .id(cosmic::widget::Id::new(format!("widget-pick-{key}")))
        .padding(1)
        .class(tile_style(picked, self.settings_accent()))
        .on_press(Message::PickWidget(Some(widget)));
        let badge = button::custom(
            container(
                icon::from_name(if help {
                    "dialog-warning-symbolic"
                } else if on {
                    "object-select-symbolic"
                } else {
                    "list-add-symbolic"
                })
                .size(12)
                .icon()
                .class(cosmic::theme::Svg::custom(move |theme| {
                    cosmic::iced::widget::svg::Style {
                        color: Some(if help {
                            Color::BLACK
                        } else if on {
                            theme.cosmic().on_accent_color().into()
                        } else {
                            Color::WHITE
                        }),
                    }
                })),
            )
            .center(Length::Fill),
        )
        .name(if on {
            format!("Remove {title} from the desktop")
        } else {
            format!("Add {title} to the desktop")
        })
        .selected(on)
        .id(cosmic::widget::Id::new(format!("widget-toggle-{key}")))
        .padding(0)
        .width(BADGE)
        .height(BADGE)
        .class(badge_style(on, help))
        .on_press(Message::Widget(widget, !on));
        let mut layers = vec![
            tile.into(),
            cosmic::iced::widget::pin(badge)
                .position(cosmic::iced::Point::new(width - BADGE - 5., 5.))
                .into(),
        ];
        if no_room {
            layers.push(
                cosmic::iced::widget::pin(no_room_mark())
                    .position(cosmic::iced::Point::new(5., 5.))
                    .into(),
            );
        }
        cosmic::iced::widget::stack(layers)
            .width(width)
            .height(height + NAME)
            .into()
    }

    /// A widget's switch and, while it is on, how it is doing.
    pub(super) fn widget_rows(&self, widget: Widget) -> Vec<Element<'_, Message>> {
        let on = self.config.widget_selected(widget);
        let (key, title) = (widget.key(), widget.title());
        let mut rows = vec![pane_switch(
            if self.config.widget_host(widget) == widget {
                "On the desktop"
            } else {
                "In Daily overview"
            },
            format!("Show {title}"),
            on,
            format!("widget-shown-{key}"),
            move |value| Message::Widget(widget, value),
        )];
        let status = self.widget_status(widget);
        if on && !status.text.is_empty() {
            rows.push(
                container(
                    row::with_children(vec![
                        container(value_text(status.text.clone(), CAPTION, MUTED))
                            .width(Length::Fill)
                            .into(),
                        status.button(widget, self.busy),
                    ])
                    .spacing(2)
                    .align_y(Alignment::Center),
                )
                .padding([0, 4, 0, 12])
                .center_y(ROW)
                .into(),
            );
        }
        rows
    }

    fn widget_pane(&self, widget: Widget, width: f32) -> Element<'_, Message> {
        let (key, title) = (widget.key(), widget.title());
        let mut rows = self.widget_rows(widget);
        rows.push(pane_link(
            "Settings",
            "",
            Message::Page(navigation::widget_page(widget)),
            format!("widget-open-{key}"),
            self.settings_accent(),
        ));
        column::with_children(vec![
            button::text("All widgets")
                .leading_icon(icon::from_name("go-previous-symbolic").size(14))
                .padding([4, 0])
                .id("widget-pane-back".into())
                .on_press(Message::PickWidget(None))
                .into(),
            self.widget_picture(widget, [width, (width * 0.62).floor()]),
            column::with_children(vec![
                text::heading(title).into(),
                label(description(widget), CAPTION, MUTED),
            ])
            .spacing(2)
            .into(),
            pane_rows(rows),
        ])
        .spacing(8)
        .into()
    }

    /// Nothing picked: the layout now, and what every widget shares.
    fn shared_pane(&self, width: f32) -> Element<'_, Message> {
        let [w, h] = self.placement.whole_screen();
        let height = (width * h.max(1.) / w.max(1.)).min(width * 0.62).floor();
        let scene = match self.profiles.preview() {
            Some(preview) => self.profile_scene(preview.clone(), height, true, true),
            None => self.placement_picture(height, false),
        };
        let link = |title, value: String, message, id: &str| {
            pane_link(title, value, message, id.into(), self.settings_accent())
        };
        let rows = vec![
            pane_switch(
                "Show widgets",
                "Show widgets".into(),
                self.config.widgets_visible,
                "widgets-show-all".into(),
                Message::Desktop,
            ),
            link(
                "Widget style",
                self.shared_style_name().into(),
                Message::OpenWidgetStyle,
                "widgets-choose-style",
            ),
            link(
                "Widget font",
                self.config
                    .widget_font
                    .clone()
                    .unwrap_or_else(|| "Match style".into()),
                Message::SearchResult(navigation::WIDGET_FONT),
                "widgets-look-font",
            ),
        ];
        column::with_children(vec![
            container(scene)
                .id("desktop-scene")
                .width(width)
                .height(height)
                .into(),
            self.sample_note("home-sample-note", None),
            container(pane_rows(rows)).id("desktop-widgets").into(),
        ])
        .spacing(6)
        .into()
    }
}

/// The widget is on, but its display is full. Words, since the badge's
/// triangle asks for something else: to set the widget up.
fn no_room_mark<'a>() -> Element<'a, Message> {
    container(line("No room", 11., Color::WHITE))
        .center_y(BADGE)
        .padding([0, 6])
        .class(cosmic::theme::Container::custom(|_| {
            cosmic::widget::container::Style {
                background: Some(Background::Color(BADGE_GROUND)),
                border: cosmic::iced::Border {
                    color: BADGE_EDGE,
                    width: 1.,
                    radius: (BADGE / 2.).into(),
                },
                ..Default::default()
            }
        }))
        .into()
}

/// On a widget's picture, so it brings its own ground.
fn badge_style(on: bool, help: bool) -> cosmic::theme::Button {
    tactile_button(move |theme, focused| {
        let accent = &theme.cosmic().accent;
        cosmic::widget::button::Style {
            background: Some(Background::Color(if help {
                WARN
            } else if on {
                accent.base.into()
            } else {
                BADGE_GROUND
            })),
            border_color: BADGE_EDGE,
            border_width: if on { 0. } else { 1. },
            border_radius: (BADGE / 2.).into(),
            outline_width: if focused { 2. } else { 0. },
            outline_color: accent.base.into(),
            ..Default::default()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_widget_has_one_tile_and_the_tiles_fit() {
        let mut keys: Vec<_> = library().map(Widget::key).collect();
        keys.sort_unstable();
        let mut all: Vec<_> = Widget::ALL.into_iter().map(Widget::key).collect();
        all.sort_unstable();
        assert_eq!(keys, all);
        for (width, room) in [(492., 452.), (492., 400.), (511., 408.), (511., 356.), (560., 646.)] {
            let (columns, [w, h]) = tiles(all.len(), width, room);
            let rows = all.len().div_ceil(columns) as f32;
            assert!(columns as f32 * (w + TILE_GAP) - TILE_GAP <= width);
            assert!(rows * (h + NAME + TILE_GAP) - TILE_GAP <= room, "{width}x{room}");
            assert!(h >= SMALLEST && w >= 92., "{w}x{h}");
        }
    }
}
