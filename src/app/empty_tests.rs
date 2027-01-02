//! Widgets with nothing to show: the same empty state on every card, one
//! short sentence above at most one button, centred at every size.
use super::*;
use crate::calendar::Problem;
use crate::native_test::Native;
use cosmic::Application;
use cosmic::iced::{Rectangle, Size};

struct Empty {
    widget: Widget,
    sentence: &'static str,
    button: Option<&'static str>,
    prepare: fn(&mut Cards),
}

fn cards() -> Cards {
    let (mut cards, _) = Cards::init(Core::default(), Config::default());
    // Nothing of this machine's own: no calendar, place, folders or readings.
    cards.calendar = None;
    cards.calendar_today = None;
    cards.calendar_ahead = None;
    cards.calendar_error = false;
    cards.calendar_problem = None;
    cards.calendar_connection = Default::default();
    cards.weather = None;
    cards.weather_error = false;
    cards.projects = Some(ProjectsData::default());
    cards.projects_error = false;
    cards.tools.feed = Some(crate::tools::music::Feed::Players(Vec::new()));
    cards.tools.last_track = None;
    cards.tools.note = Ok(Default::default());
    cards
}

fn connected(cards: &mut Cards) {
    cards.calendar_connection = crate::calendar::Connection {
        backend: crate::calendar::Backend::Google,
        account: "sample@example.com".into(),
        ..Default::default()
    };
}

fn drawn(cards: &Cards, widget: Widget) -> Element<'_, Message> {
    match widget {
        Widget::Projects => cards.projects_card(),
        Widget::Calendar => cards.calendar_card(),
        Widget::Weather => cards.weather_card(),
        widget => cards.tool_card(widget),
    }
}

/// The smallest and the usual size of `widget`, each set on `cards`.
fn at_both_sizes(cards: &mut Cards, widget: Widget, mut check: impl FnMut(&Cards, [f32; 2])) {
    for smallest in [true, false] {
        if smallest {
            let least = crate::layout::minimum_size(widget);
            cards
                .config
                .widget_sizes
                .insert(widget.key().into(), least);
        } else {
            cards.config.widget_sizes.remove(widget.key());
        }
        check(cards, cards.widget_size(widget));
    }
}

fn inside(bounds: Rectangle, size: [f32; 2]) -> bool {
    bounds.x >= 0.
        && bounds.y >= 0.
        && bounds.x + bounds.width <= size[0] + 0.5
        && bounds.y + bounds.height <= size[1] + 0.5
}

const EMPTY: &[Empty] = &[
    Empty {
        widget: Widget::Weather,
        sentence: "See the weather where you are",
        button: Some("Choose a city"),
        prepare: |_| (),
    },
    Empty {
        widget: Widget::Projects,
        sentence: "Your Git projects show up here",
        button: Some("Choose folders"),
        prepare: |_| (),
    },
    Empty {
        widget: Widget::Music,
        sentence: "Nothing playing",
        button: None,
        prepare: |_| (),
    },
    Empty {
        widget: Widget::Music,
        sentence: "Halcyon can’t reach your music players",
        button: None,
        prepare: |cards| {
            cards.tools.feed = Some(crate::tools::music::Feed::Unavailable("no bus".into()));
        },
    },
    Empty {
        widget: Widget::Notes,
        sentence: "No notes yet",
        button: Some("Write a note"),
        prepare: |_| (),
    },
    Empty {
        widget: Widget::Devices,
        sentence: "No wireless devices or phones connected",
        button: None,
        prepare: |_| (),
    },
    Empty {
        widget: Widget::Messages,
        sentence: "Connect your phone",
        button: Some("Set up"),
        prepare: |cards| cards.tools.messages = crate::messages::State::NoService,
    },
    Empty {
        widget: Widget::Messages,
        sentence: "Pair your phone",
        button: Some("Open KDE Connect"),
        prepare: |cards| cards.tools.messages = crate::messages::State::NoPhone,
    },
    Empty {
        widget: Widget::Messages,
        sentence: "Looking for your phone",
        button: None,
        prepare: |cards| cards.tools.messages = crate::messages::State::Starting,
    },
    Empty {
        widget: Widget::Markets,
        sentence: "Prices can’t be reached right now",
        button: Some("Try again"),
        prepare: |cards| {
            cards.tools.markets.problem = Some(crate::markets::Problem::Network);
        },
    },
    Empty {
        widget: Widget::Folder,
        sentence: "Choose a folder to see its recent files",
        button: Some("Choose folder"),
        prepare: |_| (),
    },
    Empty {
        widget: Widget::Tiles,
        sentence: "Show a number from a file or website",
        button: Some("Add a tile"),
        prepare: |_| (),
    },
    Empty {
        widget: Widget::Mixer,
        sentence: "Sound needs PipeWire or PulseAudio, and pactl",
        button: Some("Try again"),
        prepare: |cards| {
            cards.tools.personal.audio.error =
                Some("Sound needs PipeWire or PulseAudio, and pactl");
        },
    },
    Empty {
        widget: Widget::Storage,
        sentence: "Reading disks…",
        button: None,
        prepare: |_| (),
    },
    Empty {
        widget: Widget::Network,
        sentence: "No network connection",
        button: None,
        prepare: |cards| cards.tools.personal.traffic.record(None),
    },
    Empty {
        widget: Widget::Github,
        sentence: "See a repository’s pull requests and checks",
        button: Some("Choose repository"),
        prepare: |_| (),
    },
    Empty {
        widget: Widget::Clipboard,
        sentence: "Clipboard history is off",
        button: Some("Set up history"),
        prepare: |cards| cards.config.clipboard.capture = false,
    },
    Empty {
        widget: Widget::Countdown,
        sentence: "Count the days to your next event",
        button: Some("Choose a date"),
        prepare: |_| (),
    },
    Empty {
        widget: Widget::Habits,
        sentence: "Track a small daily goal",
        button: Some("Add a habit"),
        prepare: |_| (),
    },
    Empty {
        widget: Widget::QuickLaunch,
        sentence: "Pin apps, folders and links here",
        button: Some("Choose shortcuts"),
        prepare: |_| (),
    },
    Empty {
        widget: Widget::Scratchpad,
        sentence: "Scratchpad is hidden in fullscreen and while locked",
        button: None,
        prepare: |cards| cards.tools.personal.pad.history.private = true,
    },
];

#[test]
fn an_empty_widget_is_one_sentence_and_at_most_one_button() {
    for empty in EMPTY {
        let widget = empty.widget;
        let mut cards = cards();
        (empty.prepare)(&mut cards);
        at_both_sizes(&mut cards, widget, |cards, size| {
            let place = format!("{} {:?} {size:?}", widget.key(), empty.sentence);
            let mut native = Native::new(Size::new(size[0], size[1]));
            let placed = native.placed_text(drawn(cards, widget));
            let words: Vec<&str> = placed.iter().map(|(text, _)| text.as_str()).collect();
            // A card too short for both keeps the button, which says enough.
            if size[1] >= 120. || empty.button.is_none() {
                let expected: Vec<&str> =
                    std::iter::once(empty.sentence).chain(empty.button).collect();
                assert_eq!(words, expected, "{place}");
            } else {
                assert!(words.contains(&empty.button.unwrap()), "{place} {words:?}");
                assert!(words.len() <= 2, "{place} {words:?}");
            }
            for (text, bounds) in &placed {
                assert!(inside(*bounds, size), "{place} {text} {bounds:?}");
                assert!(
                    (bounds.center_x() - size[0] / 2.).abs() <= 1.,
                    "{place} {text} {bounds:?}"
                );
            }
            let button = native.try_bounds(
                drawn(cards, widget),
                &format!("{}-action", widget.key()),
            );
            assert_eq!(button.is_some(), empty.button.is_some(), "{place}");
            let first = placed[0].1;
            let bottom = if let Some(button) = button {
                assert!(inside(button, size), "{place} {button:?}");
                assert!((button.center_x() - size[0] / 2.).abs() <= 1., "{place}");
                if placed.len() == 2 {
                    assert!(first.y + first.height <= button.y, "{place}");
                }
                button.y + button.height
            } else {
                first.y + first.height
            };
            // The group sits in the middle, with its icon or, in a short
            // card, without it.
            let alone = button.filter(|_| placed.len() == 1);
            let top = alone.map_or(first.y, |button| button.y);
            let centred = |top: f32| (top + bottom - size[1]).abs() <= 3.;
            assert!(
                centred(top) || centred(top - 32.),
                "{place} {top} to {bottom}"
            );
            assert!(
                native.duplicate_ids(drawn(cards, widget)).is_empty(),
                "{place}"
            );
            native.capture(
                drawn(cards, widget),
                &cosmic::Theme::dark(),
                &format!("empty-{}-{}x{}", widget.key(), size[0], size[1]),
            );
        });
    }
}

#[test]
fn a_card_in_use_keeps_its_heading_above_the_empty_state() {
    for (widget, heading, sentence, prepare) in [
        (
            Widget::Clipboard,
            "Clipboard",
            "What you copy shows up here",
            (|cards: &mut Cards| {
                cards.config.clipboard.capture = true;
                cards.tools.personal.clips.private = false;
                cards.tools.personal.clips.supported = Some(true);
            }) as fn(&mut Cards),
        ),
        (
            Widget::Scratchpad,
            "Scratchpad",
            "Drop text, links or images to keep them for now",
            |cards| cards.tools.personal.pad.history.private = false,
        ),
        // Its dates are of use without an account, so they stay.
        (
            Widget::Calendar,
            "Today",
            "Your events show up here",
            |_| (),
        ),
        (
            Widget::Calendar,
            "Today",
            "Loading your events…",
            connected,
        ),
    ] {
        let mut cards = cards();
        prepare(&mut cards);
        at_both_sizes(&mut cards, widget, |cards, size| {
            let place = format!("{} {size:?}", widget.key());
            let mut native = Native::new(Size::new(size[0], size[1]));
            let placed = native.placed_text(drawn(cards, widget));
            let find = |words: &str| {
                let all: Vec<_> = placed.iter().filter(|(text, _)| text == words).collect();
                assert_eq!(all.len(), 1, "{place} {words}: {placed:?}");
                all[0].1
            };
            let (title, note) = (find(heading), find(sentence));
            assert!(inside(note, size), "{place} {note:?}");
            assert!(title.y + title.height <= note.y, "{place}");
            assert!((note.center_x() - size[0] / 2.).abs() <= 1., "{place}");
            assert!(native.duplicate_ids(drawn(cards, widget)).is_empty());
        });
    }
}

/// In the default column the card is as tall as Arrange shows it. Its button
/// sits where the desktop takes clicks for it.
#[test]
fn an_empty_calendar_stays_at_its_own_height_in_the_column() {
    for (prepare, words) in [
        (
            (|_| ()) as fn(&mut Cards),
            &["Your events show up here", "Connect your calendar"][..],
        ),
        (connected, &["Loading your events…"][..]),
    ] {
        let mut cards = cards();
        prepare(&mut cards);
        let (margin, both) = cards.shadow_px();
        let [width, height] = cards.widget_size(Widget::Calendar);
        let top = cards.default_position(Widget::Calendar)[1] - 48. + margin as f32;
        let surface = Size::new(
            width + both as f32,
            cards.screen_size[1] - 96. + both as f32,
        );
        assert!(top + height + 100. < surface.height, "room to spare");
        let [x, y, w, h] = cards.card_input_rects(Widget::Calendar)[0].map(|side| side as f32);
        let clicks = Rectangle::new([x, y].into(), [w, h].into());
        let placed = Native::new(surface).placed_text(cards.calendar_widget());
        for word in words {
            let (_, at) = placed
                .iter()
                .find(|(text, _)| text == word)
                .unwrap_or_else(|| panic!("{word}: {placed:?}"));
            assert!(
                at.y >= top && at.y + at.height <= top + height,
                "{word} {at:?} is outside {top}..{}",
                top + height
            );
            assert!(clicks.contains(at.center()), "{word} {at:?} {clicks:?}");
        }
    }
}

#[test]
fn a_calendar_without_an_account_says_each_thing_once() {
    for (today, tomorrow, week) in [
        (true, false, false),
        (true, true, false),
        (false, false, true),
    ] {
        let mut cards = cards();
        cards.config.calendar_show_today = today;
        cards.config.calendar_show_tomorrow = tomorrow;
        cards.config.calendar_show_week = week;
        at_both_sizes(&mut cards, Widget::Calendar, |cards, size| {
            let shown = Native::new(Size::new(size[0], size[1])).all_text(cards.calendar_card());
            let count = |part: &str| shown.iter().filter(|text| text.contains(part)).count();
            assert!(count("Today") <= 1, "{shown:?}");
            assert_eq!(count("Your events show up here"), 1, "{shown:?}");
            assert_eq!(count("Connect"), 1, "{shown:?}");
            assert_eq!(count("Google"), 0, "{shown:?}");
            assert_eq!(count("Overview"), 0, "{shown:?}");
        });
    }
}

#[test]
fn the_way_back_to_today_shows_only_on_another_day() {
    let mut cards = cards();
    connected(&mut cards);
    cards.config.calendar_show_today = true;
    cards.config.calendar_show_tomorrow = false;
    cards.config.calendar_show_week = false;
    let today = |cards: &Cards| {
        Native::new(Size::new(360., 600.))
            .text_all(cards.calendar_card(), "Today")
            .len()
    };
    assert_eq!(today(&cards), 1, "the title");
    let _ = cards.update(Message::Week(1));
    assert_eq!(today(&cards), 1, "the way back");
    let _ = cards.update(Message::Today);
    assert_eq!(today(&cards), 1, "the title again");
}

#[test]
fn the_week_arrows_take_the_card_s_color_not_the_desktop_s() {
    let cards = cards();
    let size = cards.widget_size(Widget::Calendar);
    let mut native = Native::new(Size::new(size[0], size[1]));
    let week = week_label(Local::now().date_naive());
    let row = native.text_bounds(cards.calendar_card(), &week);
    let mut arrows = |theme: cosmic::Theme| -> Vec<u8> {
        let width = size[0] as usize;
        native
            .render(cards.calendar_card(), &theme)
            .chunks_exact(4 * width)
            .skip(row.y as usize)
            .take(row.height as usize)
            .flat_map(|line| line[4 * (width - 90)..4 * (width - 18)].to_vec())
            .collect()
    };
    assert!(arrows(cosmic::Theme::dark()) == arrows(cosmic::Theme::light()));
}

#[test]
fn a_calendar_without_events_to_show_says_why_once() {
    for (problem, sentence, button) in [
        (
            Problem::Locked,
            "Your keyring is locked",
            "Unlock your keyring",
        ),
        (
            Problem::Network,
            "Your calendar can’t be reached",
            "Check connection",
        ),
    ] {
        let mut cards = cards();
        connected(&mut cards);
        cards.calendar_error = true;
        cards.calendar_problem = Some(problem);
        at_both_sizes(&mut cards, Widget::Calendar, |cards, size| {
            let mut native = Native::new(Size::new(size[0], size[1]));
            for words in [sentence, button] {
                let found = native.text_all(cards.calendar_card(), words);
                assert_eq!(found.len(), 1, "{words} {size:?}");
                assert!(inside(found[0], size), "{words} {size:?} {found:?}");
            }
            let _ = native.bounds(cards.calendar_card(), "calendar-action");
        });
    }
}
