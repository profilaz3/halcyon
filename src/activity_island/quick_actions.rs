//! Open with nothing in front, the island is the day at a glance: today, or
//! what is still to come in its calendar, with a row of round buttons beside
//! it. The buttons keep their place either way.
use super::*;

pub(super) const HEIGHT: f32 = 68.;
const DISC: f32 = 46.;
const GLYPH: u16 = 22;
const GAP: f32 = 8.;
/// What the day with its weather, or the next event with its times, needs.
/// The buttons that All activities also lists give way to it.
const GLANCE: f32 = 196.;

struct Quick {
    id: &'static str,
    glyph: fn(u16, Color) -> Element<'static, Message>,
    name: &'static str,
    /// What pressing it does, for assistive technology.
    does: &'static str,
    accent: Color,
    count: usize,
    on: bool,
    /// Only there at times, and in All activities as well.
    extra: bool,
    press: Message,
}
impl Quick {
    fn label(&self) -> String {
        match self.count {
            0 => self.name.into(),
            count => format!("{} · {count}", self.name),
        }
    }
}

/// The Focus sessions' own icon. The alarm clock means a timer.
pub(super) fn focus_icon() -> widget::icon::Icon {
    let svg = &include_bytes!("../../assets/island/focus-symbolic.svg")[..];
    widget::icon::from_svg_bytes(svg).symbolic(true).icon()
}
pub(super) fn focus_glyph(size: u16, color: Color) -> Element<'static, Message> {
    focus_icon()
        .size(size)
        .class(cosmic::theme::Svg::custom(move |_| {
            cosmic::iced::widget::svg::Style { color: Some(color) }
        }))
        .into()
}
fn local_day(ms: i64) -> Option<chrono::DateTime<chrono::Local>> {
    chrono::DateTime::from_timestamp_millis(ms).map(|at| at.with_timezone(&chrono::Local))
}

impl Applet {
    /// The open card is the quick actions, not an activity, a list or a
    /// message about one.
    pub(super) fn quick_actions_shown(&self) -> bool {
        self.live()
            && self.kind == Kind::Idle
            && !self.chooser
            && !self.listing()
            && !self.live_panel()
            && !self.shelf_shown()
            && self.cleared.is_none()
    }
    /// What is on now or comes next today. Without a calendar, on a free day
    /// or after the last event there is none, and nothing is said about it.
    pub(super) fn next_today(&self) -> Option<&bridge::Calendar> {
        let day = |ms| local_day(ms).map(|at| at.date_naive());
        self.snapshot.calendar.as_ref().filter(|event| {
            self.snapshot.preferences.calendar
                && !self.snapshot.calendar_problem
                && self.dismissed_calendar.as_ref() != Some(&event.key)
                && event.ends_at_ms > self.now_ms
                && day(event.starts_at_ms) <= day(self.now_ms)
        })
    }
    /// The open card already leads there, so it needs no row of its own.
    pub(super) fn quick_action_for(&self, kind: Kind) -> bool {
        self.kind == Kind::Idle
            && match kind {
                Kind::Focus => true,
                Kind::Calendar => self.next_today().is_some(),
                _ => false,
            }
    }
    /// The title line: the day and its weather above the next event.
    pub(super) fn quick_title(&self) -> String {
        let Some(today) = self.next_today().and_then(|_| local_day(self.now_ms)) else {
            return "Quick actions".into();
        };
        let today = today.format("%a, %b %-d").to_string();
        match &self.snapshot.weather {
            Some(weather) => format!("{today} · {weather}"),
            None => today,
        }
    }
    fn quick(&self, palette: Palette) -> Vec<Quick> {
        let mut quick = vec![
            Quick {
                id: "activity-timer",
                glyph: |size, color| shelf::tinted("alarm-symbolic", size, color),
                name: "Timer",
                does: "Start a timer",
                accent: palette.accent(Kind::Timer),
                count: 0,
                on: false,
                extra: false,
                press: Message::Live(live::Msg::TimerPicker),
            },
            Quick {
                id: "activity-focus",
                glyph: focus_glyph,
                name: "Focus",
                does: "Open the Focus session",
                accent: palette.accent(Kind::Focus),
                count: 0,
                on: self.snapshot.focus.running,
                extra: false,
                press: Message::Select(Kind::Focus),
            },
        ];
        if self.shelf_enabled() {
            quick.push(Quick {
                id: "activity-shelf",
                glyph: |size, color| shelf::tinted(shelf::ICON, size, color),
                name: "Shelf",
                does: "Drag files or folders onto the island to keep them here",
                accent: self.shelf_accent(palette),
                count: self.shelf.items.len(),
                on: false,
                extra: false,
                press: Message::Shelf(shelf::Msg::Show),
            });
        }
        if self.notes_shown() && self.has_recent() {
            quick.push(Quick {
                id: "activity-recent-show",
                glyph: |size, color| shelf::tinted("document-open-recent-symbolic", size, color),
                name: "Recent",
                does: "Recent notifications",
                accent: palette.accent(Kind::Notification(0)),
                count: self.recent.len(),
                on: false,
                extra: true,
                press: Message::ShowRecent,
            });
        }
        if !self.snapshot.devices.is_empty() {
            quick.push(Quick {
                id: "activity-devices",
                glyph: |size, color| shelf::tinted("bluetooth-symbolic", size, color),
                name: "Devices",
                does: "Connected devices",
                accent: palette.accent(Kind::Devices),
                count: 0,
                on: false,
                extra: true,
                press: Message::Devices(devices::Msg::Open),
            });
        }
        let dnd = self.snapshot.dnd;
        quick.push(Quick {
            id: "activity-dnd",
            glyph: |size, color| shelf::tinted(MOON, size, color),
            name: "Do Not Disturb",
            does: if dnd { "Turn off Do Not Disturb" } else { "Turn on Do Not Disturb" },
            accent: palette.readable(accent::JOB),
            count: 0,
            on: dnd,
            extra: false,
            press: Message::Dnd(!dnd),
        });
        quick
    }
    /// `room` is the width between the card's margins.
    pub(super) fn quick_actions<'a>(
        &self,
        palette: Palette,
        reveal: f32,
        room: f32,
    ) -> Element<'a, Message> {
        let mut quick = self.quick(palette);
        let left = |count: usize| room - (DISC + GAP) * count as f32;
        while left(quick.len()) < GLANCE
            && let Some(last) = quick.iter().rposition(|quick| quick.extra)
        {
            quick.remove(last);
        }
        let whole = left(quick.len()) >= GLANCE;
        let glance = match self.next_today() {
            Some(event) => self.event(palette, reveal, event, whole),
            None => self.today(palette, reveal, whole),
        };
        let row = widget::row([glance])
            .width(Length::Fill)
            .height(HEIGHT)
            .align_y(cosmic::iced::Alignment::Center);
        quick
            .into_iter()
            .fold(row, |row, quick| row.push(self.disc(palette, reveal, quick)))
            .spacing(GAP)
            .into()
    }
    /// The glance's two lines.
    fn two_lines<'a>(
        &self,
        palette: Palette,
        reveal: f32,
        first: String,
        second: String,
    ) -> widget::Column<'a, Message, cosmic::Theme> {
        widget::column([
            self.text(first, 17., alpha(palette.ink, reveal)),
            self.text(second, 12., alpha(palette.quiet, reveal)),
        ])
        .spacing(3)
        .width(Length::Fill)
    }
    /// A day with nothing to come: its name, date and weather, where the
    /// event would be. It leads nowhere, so it is no button.
    fn today<'a>(&self, palette: Palette, reveal: f32, whole: bool) -> Element<'a, Message> {
        let (name, date) = local_day(self.now_ms)
            .map(|at| (at.format("%A").to_string(), at.format("%b %-d").to_string()))
            .unwrap_or_default();
        let date = match &self.snapshot.weather {
            Some(weather) if whole => format!("{date} · {weather}"),
            _ => date,
        };
        // Its text starts where the event's does, under the title's.
        widget::container(self.two_lines(palette, reveal, name, date))
            .padding(cosmic::iced::Padding { left: 24., ..Default::default() })
            .width(Length::Fill)
            .into()
    }
    /// The next event, with its calendar's colour beside it. It leads to the
    /// event's own card, which has its times where there is no room here.
    fn event<'a>(
        &self,
        palette: Palette,
        reveal: f32,
        event: &bridge::Calendar,
        whole: bool,
    ) -> Element<'a, Message> {
        let content = self.calendar_content(self.now_ms);
        let title = if self.snapshot.quiet == Some(false) {
            content.title
        } else {
            "Meeting".into()
        };
        let when = if whole {
            format!("{} · {}", content.cue, content.meta)
        } else {
            content.cue
        };
        let color = event.color.map_or(palette.accent(Kind::Calendar), |[r, g, b]| {
            palette.readable(Color::from_rgb8(r, g, b))
        });
        let mark = widget::container(widget::Space::new().width(4).height(38)).class(
            cosmic::theme::Container::custom(move |_| cosmic::widget::container::Style {
                background: Some(alpha(color, reveal).into()),
                border: cosmic::iced::Border { radius: 2.0.into(), ..Default::default() },
                ..Default::default()
            }),
        );
        let lines = self.two_lines(palette, reveal, title.clone(), when.clone());
        widget::button::custom(
            widget::row([mark.into(), lines.into()])
                .spacing(10)
                .height(Length::Fill)
                .align_y(cosmic::iced::Alignment::Center),
        )
        .id("activity-next-event".into())
        .name(title)
        .description(when)
        .padding([0, 10])
        .width(Length::Fill)
        .height(HEIGHT)
        .class(capsule_button(palette, color, reveal, Role::Ghost))
        .on_press(Message::Select(Kind::Calendar))
        .into()
    }
    /// A round button. Its name is in the tooltip.
    fn disc<'a>(&self, palette: Palette, reveal: f32, quick: Quick) -> Element<'a, Message> {
        let (role, ink) = if quick.on {
            (Role::Primary, palette.on_accent(quick.accent))
        } else {
            (Role::Transport, quick.accent)
        };
        let label = quick.label();
        self.tip(
            palette,
            widget::button::custom(
                widget::container((quick.glyph)(GLYPH, alpha(ink, reveal)))
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
            )
            .id(quick.id.into())
            .name(label.clone())
            .description(quick.does)
            .padding(0)
            .width(DISC)
            .height(DISC)
            .class(capsule_button(palette, quick.accent, reveal, role))
            .on_press(quick.press),
            if quick.id == "activity-shelf" { quick.does } else { &label },
            // Above, it would cover the title line's buttons.
            widget::tooltip::Position::Bottom,
        )
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::tests::{app, click, meeting, note};
    use super::*;
    use crate::native_test::Native;
    use chrono::TimeZone;
    use cosmic::iced::{Rectangle, Size};

    const MINUTE: i64 = 60_000;

    /// Every button there can be.
    pub(in crate::activity_island) fn full(app: &mut Applet) {
        app.kind = Kind::Idle;
        app.observed = true;
        app.snapshot.preferences.notifications = true;
        app.snapshot.preferences.shelf = true;
        app.snapshot.devices = vec![crate::devices::Device {
            id: "bt:1".into(),
            name: "Buds".into(),
            ..Default::default()
        }];
        for id in 1..=20 {
            app.remember(note(id, "Mail", "", "New mail", ""), false);
        }
    }
    /// Noon, with a design review in 35 minutes.
    pub(in crate::activity_island) fn day(app: &mut Applet) {
        let noon = chrono::Local.with_ymd_and_hms(2026, 12, 23, 12, 0, 0).unwrap();
        app.now_ms = noon.timestamp_millis();
        meeting(app, 35 * MINUTE, None, Some([66, 133, 244]));
        app.kind = Kind::Idle;
        app.snapshot.quiet = Some(false);
        app.snapshot.weather = Some("4° Overcast".into());
    }
    /// The same day with nothing to come, in the longest weather there is.
    pub(in crate::activity_island) fn free(app: &mut Applet) {
        day(app);
        app.snapshot.calendar = None;
        app.snapshot.weather = Some("-14° Freezing drizzle".into());
    }
    /// The island a click holds open, set up as `setup` says.
    fn open(setup: fn(&mut Applet)) -> Applet {
        let mut a = app();
        a.observed = true;
        a.supported = true;
        a.kind = Kind::Idle;
        a.popup = Some(window::Id::unique());
        a.held = true;
        a.motion.retarget(1., false, Instant::now());
        setup(&mut a);
        a.open_slot = Some(a.slot_width());
        a.popup_extra = a.content_extra().min(a.extra_room());
        a
    }
    fn native(a: &Applet) -> Native {
        Native::new(Size::new(a.popup_width(), a.popup_height()))
    }
    fn ids(a: &Applet) -> Vec<&'static str> {
        a.quick(a.palette()).iter().map(|quick| quick.id).collect()
    }
    /// The text is there once, in full, inside `area`.
    fn whole(ui: &mut Native, a: &Applet, text: &str, size: f32, area: Rectangle, place: &str) {
        let texts = ui.text_all(a.capsule(true), text);
        let [shown] = texts[..] else { panic!("{place} {text}: {texts:?}") };
        let needs = Native::new(Size::new(400., 40.))
            .text_bounds(a.text(text.to_owned(), size, Color::WHITE), text)
            .width;
        assert!(shown.width + 0.6 >= needs, "{place} {text}: {shown:?} of {needs}");
        assert!(
            shown.x + 0.6 >= area.x && shown.x + shown.width <= area.x + area.width + 0.6,
            "{place} {text}: {shown:?} in {area:?}"
        );
    }
    #[test]
    fn the_day_and_the_event_have_the_room_they_need_beside_the_same_buttons() {
        type Setup = fn(&mut Applet);
        let setups: [(bool, Setup, Setup); 2] = [
            (false, day, free),
            (
                true,
                |a| {
                    full(a);
                    day(a)
                },
                |a| {
                    full(a);
                    free(a)
                },
            ),
        ];
        for attached in [false, true] {
            for width in [360, 1097, 1280, 2560] {
                for (crowded, day, free) in setups {
                    let mut places = Vec::new();
                    for (setup, event) in [(day, true), (free, false)] {
                        let mut a = open(setup);
                        a.panel_frame.attached = attached;
                        a.display = Some((width, 900));
                        let place = format!("{width} {attached} {crowded} event={event}");
                        let mut ui = native(&a);
                        let mut bounds = Vec::new();
                        for quick in a.quick(a.palette()) {
                            match ui.try_bounds(a.capsule(true), quick.id) {
                                Some(at) => {
                                    assert_eq!((at.width, at.height), (DISC, DISC), "{place}");
                                    bounds.push(at);
                                }
                                // It gave way, and is one press further on.
                                None => {
                                    assert!(quick.extra, "{place} {}", quick.id);
                                    let mut list = open(setup);
                                    list.chooser = true;
                                    let name = quick.name;
                                    let texts = native(&list).all_text(list.capsule(true));
                                    assert!(texts.iter().any(|t| t == name), "{texts:?}");
                                }
                            }
                        }
                        // Close together, up to the card's margin.
                        for pair in bounds.windows(2) {
                            let gap = pair[1].x - pair[0].x - pair[0].width;
                            assert!((gap - GAP).abs() < 0.6, "{place} {gap}");
                            assert_eq!(pair[0].y, pair[1].y, "{place}");
                        }
                        let edge = (a.popup_width() - a.card_width()) / 2.;
                        let last = bounds[bounds.len() - 1];
                        let margin = edge + a.card_width() - last.x - last.width;
                        assert!((12. ..=20.).contains(&margin), "{place} {margin}");
                        let bottom = a.outline_bottom() - a.popup_extra;
                        assert!(last.y + last.height + 12. <= bottom + 0.6, "{place} {bottom}");
                        let shown = ui.try_bounds(a.capsule(true), "activity-next-event");
                        assert_eq!(shown.is_some(), event, "{place}");
                        let glance = Rectangle {
                            x: edge + margin,
                            width: bounds[0].x - GAP - edge - margin,
                            ..bounds[0]
                        };
                        places.push(bounds);
                        if width == 360 {
                            continue;
                        }
                        let whole_line = glance.width >= GLANCE - 0.6;
                        assert!(whole_line || width < 1280, "{place} {glance:?}");
                        let (first, second) = match (event, whole_line) {
                            (true, true) => ("Design review", "In 35 min · 12:35–1:05 PM"),
                            (true, false) => ("Design review", "In 35 min"),
                            (false, true) => ("Wednesday", "Dec 23 · -14° Freezing drizzle"),
                            (false, false) => ("Wednesday", "Dec 23"),
                        };
                        whole(&mut ui, &a, first, 17., glance, &place);
                        whole(&mut ui, &a, second, 12., glance, &place);
                    }
                    assert_eq!(places[0], places[1], "{width}: the buttons stay in place");
                }
            }
        }
    }

    #[test]
    fn an_event_shows_only_while_today_has_one() {
        let mut a = open(day);
        let event = a.snapshot.calendar.clone().unwrap();
        let shown = |a: &Applet| {
            let title = a.quick_title();
            assert_eq!(a.next_today().is_some(), title.starts_with("Wed, Dec 23"), "{title}");
            assert_eq!(a.quick_action_for(Kind::Calendar), a.next_today().is_some());
            native(a).try_bounds(a.capsule(true), "activity-next-event").is_some()
        };
        assert!(shown(&a));
        a.snapshot.weather = None;
        assert_eq!(a.quick_title(), "Wed, Dec 23");
        // It stays until it ends, also past midnight.
        let now = a.now_ms;
        a.now_ms = event.ends_at_ms - 1;
        assert!(shown(&a));
        a.now_ms = event.ends_at_ms;
        assert!(!shown(&a));
        a.now_ms = now;
        let put = |a: &mut Applet, start: i64, end: i64| {
            a.snapshot.calendar = Some(bridge::Calendar {
                starts_at_ms: now + start * MINUTE,
                ends_at_ms: now + end * MINUTE,
                ..event.clone()
            });
        };
        put(&mut a, -13 * 60, 30);
        assert!(shown(&a), "began last night and is still on");
        put(&mut a, 11 * 60 + 59, 13 * 60);
        assert!(shown(&a), "the last minute of today");
        put(&mut a, 12 * 60, 13 * 60);
        assert!(!shown(&a), "midnight is tomorrow");
        put(&mut a, 35, 65);
        a.dismissed_calendar = Some(event.key.clone());
        assert!(!shown(&a), "dismissed");
        a.dismissed_calendar = None;
        a.snapshot.calendar_problem = true;
        assert!(!shown(&a), "may be out of date");
        a.snapshot.calendar_problem = false;
        a.snapshot.preferences.calendar = false;
        assert!(!shown(&a), "turned off");
        a.snapshot.preferences.calendar = true;
        a.snapshot.calendar = None;
        assert!(!shown(&a), "none left");
    }

    #[test]
    fn what_the_event_says_stays_private_and_it_leads_to_its_card() {
        let mut a = open(day);
        a.snapshot.quiet = None;
        let mut ui = native(&a);
        assert!(ui.text_all(a.capsule(true), "Design review").is_empty());
        assert_eq!(ui.text_all(a.capsule(true), "Meeting").len(), 1);
        for (id, kind) in [
            ("activity-next-event", Kind::Calendar),
            ("activity-focus", Kind::Focus),
        ] {
            // Opening a card reads the clock, so this event is on now.
            let mut a = open(|a| {
                a.now_ms = chrono::Utc::now().timestamp_millis();
                meeting(a, -MINUTE, None, None);
                a.kind = Kind::Idle;
            });
            assert!(!a.secondary_kinds().contains(&kind), "{id} has no second row");
            for message in click(&mut native(&a), &a, id) {
                let _ = a.update(message);
            }
            assert_eq!(a.kind, kind, "{id}");
            assert!(!a.snapshot.focus.running);
        }
    }

    #[test]
    fn settings_stays_on_the_title_line_and_do_not_disturb_reads_when_on() {
        for setup in [(|_| ()) as fn(&mut Applet), day] {
            let mut a = open(setup);
            let mut ui = native(&a);
            let settings = ui.bounds(a.capsule(true), "activity-preferences");
            let list = ui.bounds(a.capsule(true), "activity-home");
            let title = ui.bounds(a.capsule(true), "activity-title");
            assert!(settings.y == list.y && settings.x + settings.width <= list.x);
            assert!(title.x + title.width <= settings.x);
            // Another card keeps its title line as it was.
            a.kind = Kind::Focus;
            assert!(ui.try_bounds(a.capsule(true), "activity-preferences").is_none());
        }
        let mut a = open(|_| ());
        for style in [preferences::IslandStyle::Theme, preferences::IslandStyle::Dark] {
            a.snapshot.preferences.style = style;
            a.snapshot.dnd = true;
            let palette = a.palette();
            let quick = a.quick(palette).pop().unwrap();
            assert!(quick.on && matches!(quick.press, Message::Dnd(false)));
            let ink = palette.on_accent(quick.accent);
            assert!(palette::contrast(ink, quick.accent) >= 4.5);
        }
    }

    /// The event, the buttons and the title line's own come and go while the
    /// island is open. The toolkit keeps their state by place and name, so go
    /// from every state to every other with one widget tree and press what is
    /// there.
    #[test]
    fn buttons_and_the_event_come_and_go_in_an_open_island() {
        use cosmic::iced::{Event, mouse};
        type Setup = fn(&mut Applet);
        let states: [(&str, Setup); 10] = [
            ("activity-dnd", |_| ()),
            ("activity-focus", free),
            ("activity-devices", |a| {
                full(a);
                a.recent.clear();
                a.snapshot.preferences.shelf = false;
            }),
            ("activity-recent-show", |a| {
                full(a);
                a.snapshot.preferences.shelf = false;
            }),
            ("activity-next-event", day),
            ("activity-timer", |a| {
                full(a);
                day(a);
            }),
            ("activity-shelf", |a| {
                full(a);
                a.snapshot.devices.clear();
                a.snapshot.dnd = true;
            }),
            ("activity-focus-action", |a| a.kind = Kind::Focus),
            ("activity-choice-timer", |a| a.chooser = true),
            ("activity-note-clear", |a| {
                full(a);
                a.notes = vec![note(1, "Mail", "", "One", ""), note(2, "Chat", "", "Two", "")];
                a.kind = Kind::Notification(1);
                a.list = true;
            }),
        ];
        for (_, from) in states {
            for (id, to) in states {
                let (from, to) = (open(from), open(to));
                let mut ui = native(&to);
                let home = ui.bounds(from.capsule(true), "activity-home").center();
                let moved = Event::Mouse(mouse::Event::CursorMoved { position: home });
                let _ = ui.event(from.capsule(true), moved, home);
                let _ = ui.render(to.capsule(true), &cosmic::Theme::dark());
                let messages = click(&mut ui, &to, id);
                assert!(!messages.is_empty(), "{id} answers");
                assert!(ui.duplicate_ids(to.capsule(true)).is_empty(), "{id}");
            }
        }
    }

    #[test]
    fn focus_is_always_there_and_the_rest_follows_what_is_set_up() {
        let plain = open(|a| a.snapshot.preferences.shelf = false);
        assert_eq!(ids(&plain), ["activity-timer", "activity-focus", "activity-dnd"]);
        assert_eq!(
            ids(&open(full)),
            [
                "activity-timer",
                "activity-focus",
                "activity-shelf",
                "activity-recent-show",
                "activity-devices",
                "activity-dnd"
            ]
        );
    }
}
