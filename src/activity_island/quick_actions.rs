//! Open with nothing in front, the island offers one row of round buttons.
//! With something still to come in today's calendar it opens with that, and
//! the buttons sit beside it. Without, they have the card and their names.
use super::*;

/// A button above its name, or the next event's two lines.
pub(super) const HEIGHT: f32 = 68.;
const DISC: f32 = 46.;
const GLYPH: u16 = 22;
const GAP: f32 = 8.;
/// What the longest name, Do Not Disturb, needs. In a crowded row it takes
/// this much and the others share the rest.
const LONGEST: f32 = 92.;
/// The least the other names need. On a very narrow display the buttons
/// go without, with the name in the tooltip.
const NAMED: f32 = 50.;
/// The least a name with its count needs. In a tighter row the count, which
/// the list itself shows, is left out.
const COUNTED: f32 = 64.;
/// What the next event needs to say when it is. The buttons that All
/// activities also lists give way to it.
const EVENT: f32 = 184.;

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
        let row = widget::row([]).width(Length::Fill).align_y(cosmic::iced::Alignment::Center);
        if let Some(event) = self.next_today() {
            let left = |count: usize| room - (DISC + GAP) * count as f32;
            while left(quick.len()) < EVENT
                && let Some(last) = quick.iter().rposition(|quick| quick.extra)
            {
                quick.remove(last);
            }
            let event = self.event(palette, reveal, event, left(quick.len()) >= EVENT);
            return quick
                .into_iter()
                .fold(row.push(event), |row, quick| {
                    row.push(self.disc(palette, reveal, quick))
                })
                .spacing(GAP)
                .into();
        }
        let others = (quick.len() - 1) as f32;
        let longest = (room / (others + 1.)).max(LONGEST);
        let share = (room - longest) / others;
        let named = share >= NAMED;
        quick
            .into_iter()
            .fold(row, |row, mut quick| {
                if named && share < COUNTED {
                    quick.count = 0;
                }
                let width = if quick.id == "activity-dnd" {
                    Length::Fixed(longest)
                } else {
                    Length::Fill
                };
                row.push(if named {
                    self.named(palette, reveal, quick, width)
                } else {
                    widget::container(self.disc(palette, reveal, quick))
                        .center_x(Length::Fill)
                        .into()
                })
            })
            .into()
    }
    /// The next event, with its calendar's colour beside it. It leads to the
    /// event's own card, which has its times where there is no room here.
    fn event<'a>(
        &self,
        palette: Palette,
        reveal: f32,
        event: &bridge::Calendar,
        times: bool,
    ) -> Element<'a, Message> {
        let content = self.calendar_content(self.now_ms);
        let title = if self.snapshot.quiet == Some(false) {
            content.title
        } else {
            "Meeting".into()
        };
        let when = if times {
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
        let lines = widget::column([
            self.text(title.clone(), 17., alpha(palette.ink, reveal)),
            self.text(when.clone(), 12., alpha(palette.quiet, reveal)),
        ])
        .spacing(3)
        .width(Length::Fill);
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
    /// A round button on its own; its name is in the tooltip.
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
    /// The same button with its name under it; both are one target.
    fn named<'a>(
        &self,
        palette: Palette,
        reveal: f32,
        quick: Quick,
        width: Length,
    ) -> Element<'a, Message> {
        let (fill, ink) = if quick.on {
            (alpha(quick.accent, reveal), palette.on_accent(quick.accent))
        } else {
            (alpha(quick.accent, 0.2 * reveal), quick.accent)
        };
        let label = quick.label();
        let disc = widget::container((quick.glyph)(GLYPH, alpha(ink, reveal)))
            .center_x(DISC)
            .center_y(DISC)
            .class(cosmic::theme::Container::custom(move |_| {
                cosmic::widget::container::Style {
                    background: Some(fill.into()),
                    border: cosmic::iced::Border {
                        radius: (DISC / 2.).into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            }));
        let content = widget::column([
            disc.into(),
            self.text(label.clone(), 12., alpha(palette.ink, reveal)),
        ])
        .spacing(4)
        .align_x(cosmic::iced::Alignment::Center);
        let button = widget::button::custom(
            widget::container(content)
                .center_x(Length::Fill)
                .center_y(Length::Fill),
        )
        .id(quick.id.into())
        .name(label)
        .description(quick.does)
        .padding(0)
        .width(width)
        .height(HEIGHT)
        .class(capsule_button(palette, quick.accent, reveal, Role::Ghost))
        .on_press(quick.press);
        // The other names say it all, and a tooltip covers the title line.
        if quick.id != "activity-shelf" {
            return button.into();
        }
        self.tip(palette, button, quick.does, widget::tooltip::Position::Top)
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
    /// One row between the card's margins, under the title and above the end.
    fn one_row(a: &Applet, bounds: &[Rectangle], place: &str) {
        let first = bounds[0];
        let last = bounds[bounds.len() - 1];
        let left = first.x - (a.popup_width() - a.card_width()) / 2.;
        let right = (a.popup_width() + a.card_width()) / 2. - last.x - last.width;
        assert!((left - right).abs() < 0.6 && left >= 12., "{place} {left} {right}");
        for pair in bounds.windows(2) {
            assert!(pair[0].x + pair[0].width <= pair[1].x + 0.6, "{place} {pair:?}");
            assert!((pair[0].center_y() - pair[1].center_y()).abs() < 0.6, "{place} {pair:?}");
        }
        let bottom = a.outline_bottom() - a.popup_extra;
        assert!(first.y + first.height + 12. <= bottom + 0.6, "{place} {bottom}");
    }

    const DISPLAYS: [i32; 4] = [360, 1097, 1280, 2560];

    #[test]
    fn without_an_event_the_buttons_have_the_card_and_whole_names() {
        for attached in [false, true] {
            for width in DISPLAYS {
                for crowded in [false, true] {
                    let mut a = open(if crowded { full } else { |_| () });
                    a.panel_frame.attached = attached;
                    a.display = Some((width, 900));
                    let place = format!("{width} attached={attached} crowded={crowded}");
                    let mut ui = native(&a);
                    let quick = a.quick(a.palette());
                    let bounds: Vec<Rectangle> =
                        quick.iter().map(|q| ui.bounds(a.capsule(true), q.id)).collect();
                    assert!(ui.try_bounds(a.capsule(true), "activity-next-event").is_none());
                    assert_eq!(a.quick_title(), "Quick actions");
                    let named = bounds[0].height == HEIGHT;
                    assert_eq!(named, width > 360 || !crowded, "{place}");
                    if named {
                        one_row(&a, &bounds, &place);
                    }
                    for (quick, area) in quick.iter().zip(&bounds) {
                        if named {
                            let counted = !crowded || width > 1097;
                            let label = if counted { quick.label() } else { quick.name.into() };
                            whole(&mut ui, &a, &label, 12., *area, &place);
                        } else {
                            let texts = ui.text_all(a.capsule(true), &quick.label());
                            assert!(texts.is_empty(), "{place}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_next_event_has_the_room_it_needs_beside_the_buttons() {
        for attached in [false, true] {
            for width in DISPLAYS {
                for crowded in [false, true] {
                    let mut a = open(if crowded {
                        |a| {
                            full(a);
                            day(a)
                        }
                    } else {
                        day
                    });
                    a.panel_frame.attached = attached;
                    a.display = Some((width, 900));
                    let place = format!("{width} attached={attached} crowded={crowded}");
                    let mut ui = native(&a);
                    let event = ui.bounds(a.capsule(true), "activity-next-event");
                    let mut bounds = vec![event];
                    for quick in a.quick(a.palette()) {
                        match ui.try_bounds(a.capsule(true), quick.id) {
                            Some(at) => {
                                assert_eq!((at.width, at.height), (DISC, DISC), "{place}");
                                bounds.push(at);
                            }
                            // It gave way, and is one press further on.
                            None => assert!(quick.extra && width < 2560, "{place} {}", quick.id),
                        }
                    }
                    one_row(&a, &bounds, &place);
                    if width == 360 {
                        continue;
                    }
                    let when = if event.width >= EVENT {
                        "In 35 min · 12:35–1:05 PM"
                    } else {
                        assert!(width < 1280, "{place} {event:?}");
                        "In 35 min"
                    };
                    whole(&mut ui, &a, when, 12., event, &place);
                    if width >= 1280 {
                        whole(&mut ui, &a, "Design review", 17., event, &place);
                    }
                    assert_eq!(a.quick_title(), "Wed, Dec 23 · 4° Overcast");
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
        let states: [(&str, Setup); 8] = [
            ("activity-dnd", |_| ()),
            ("activity-devices", full),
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
