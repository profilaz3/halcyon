//! A reading, a clock tick, a running timer and a song's time each belong
//! to one visible card. All other messages keep the normal repaint of every
//! window (ADR 0039).
use super::*;
use crate::widgets::runtime::Event;

/// The cards that list meetings. What is over or close moves on by the minute.
const AGENDA: [Widget; 3] = [Widget::Calendar, Widget::Glance, Widget::Briefing];

#[derive(Debug, PartialEq)]
enum Scope {
    All,
    /// Only the windows of these cards, or none at all.
    Cards(Vec<Widget>),
}

pub(super) enum Refresh {
    Monitor {
        height: f32,
    },
    /// A reading that only this card shows.
    Reading {
        widget: Widget,
        size: [f32; 2],
    },
    Wake {
        clock: chrono::DateTime<Local>,
        calendar: Instant,
        /// The sizes of the cards that list meetings, when the list is due.
        agenda: Option<[[f32; 2]; 3]>,
        day: NaiveDate,
        evening: bool,
        focus: crate::tools::focus::Session,
        /// When the next fetch, automatic switch or scene change is due.
        /// What those touch has no single owner.
        shared: Option<Instant>,
    },
}

impl Refresh {
    pub(super) fn before(cards: &Cards, message: &Message) -> Option<Self> {
        match message {
            Message::Metrics(_) | Message::Service(_) => Some(Self::Monitor {
                height: cards.devbox_natural_height(),
            }),
            Message::Personal((session, Event::Network(_) | Event::Volumes(_))) => {
                Some(Self::Reading {
                    widget: session.0,
                    size: cards.widget_size(session.0),
                })
            }
            // One timer drives all deadline-based work, so a wake can find
            // several things due. Time lost in suspend, or a scene that
            // follows the weather, can change any of them.
            Message::Woke(_, early) if early.is_zero() && !cards.config.rain.weather => {
                Some(Self::Wake {
                    clock: cards.clock_at,
                    calendar: cards.next_calendar_view,
                    agenda: (cards.next_calendar_view <= Instant::now())
                        .then(|| cards.agenda_sizes()),
                    day: cards.last_today,
                    evening: cards.config.local_evening,
                    focus: cards.tools.focus.clone(),
                    shared: cards
                        .fetch_wake()
                        .into_iter()
                        .chain(cards.automation_wake())
                        .chain(cards.effect_wake())
                        .min(),
                })
            }
            _ => None,
        }
    }

    pub(super) fn finish(self, cards: &Cards) {
        use cosmic::iced::platform_specific::shell::redraw_only;

        if let Scope::Cards(changed) = self.scope(cards) {
            redraw_only(None);
            for widget in changed {
                redraw_only(cards.refresh_window(widget));
            }
        }
    }

    fn scope(self, cards: &Cards) -> Scope {
        if !cards.output_known
            || cards.layout_editor.active
            || cards.paused_layout.is_some()
            || cards.motion.active()
            || cards.peek.is_some()
            || cards.look_switcher.is_some()
            || cards.reading_window.is_some()
            || cards.sidebar.needs_surface()
            || cards.menu.is_some()
        {
            return Scope::All;
        }
        let changed = match self {
            Self::Monitor { height } if height == cards.devbox_natural_height() => {
                vec![Widget::Devbox]
            }
            Self::Reading { widget, size }
                if size == cards.widget_size(widget) && !cards.rain.panes_moved =>
            {
                vec![widget]
            }
            Self::Wake {
                clock,
                calendar,
                agenda,
                day,
                evening,
                focus,
                shared,
            } if (calendar == cards.next_calendar_view
                || agenda == Some(cards.agenda_sizes()))
                && day == cards.last_today
                && evening == cards.config.local_evening
                && focus == cards.tools.focus
                && shared.is_none_or(|due| due > Instant::now()) =>
            {
                // None of them: the sampler just started. Its result will
                // repaint the monitor when there is a new reading.
                let mut moved = cards.moved_by_time(clock);
                if calendar != cards.next_calendar_view {
                    for widget in AGENDA {
                        if cards.provider_visible(widget) && !moved.contains(&widget) {
                            moved.push(widget);
                        }
                    }
                }
                if cards.rain.panes_moved {
                    return Scope::All;
                }
                moved
            }
            _ => return Scope::All,
        };
        if cards.sharing.enabled {
            // Private surfaces are blank. The public bar has its own clock.
            Scope::Cards(Vec::new())
        } else {
            Scope::Cards(changed)
        }
    }
}

impl Cards {
    fn agenda_sizes(&self) -> [[f32; 2]; 3] {
        AGENDA.map(|widget| self.widget_size(widget))
    }

    /// The cards on which a wake shows later times than before, when the
    /// clock last read `clock`.
    fn moved_by_time(&self, clock: chrono::DateTime<Local>) -> Vec<Widget> {
        let time = if self.config.glance.enabled {
            Widget::Glance
        } else {
            Widget::Clock
        };
        [
            (clock != self.clock_at).then_some(time),
            (self.tools.focus.running() && self.provider_visible(Widget::Focus))
                .then_some(Widget::Focus),
            self.timed_song().map(|_| Widget::Music),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn refresh_window(&self, widget: Widget) -> Option<window::Id> {
        if !self.config.widget_visible(widget) || !self.page_visible(widget) {
            return None;
        }
        // The default right column shares Weather's surface. In a stack
        // the first available member retains the window across page changes.
        let owner = if widget == Widget::Devbox && !self.custom_layout() {
            Widget::Weather
        } else {
            self.slot_owner(widget)
        };
        Some(self.widget_id(owner))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::stacks::WidgetStack, displays::test_support::isolated};
    use cosmic::Application;

    /// A desktop that has done what every start has due at once: the first
    /// look at the automatic switches and the first fetch of the weather.
    fn desktop() -> Cards {
        let mut config = Config {
            enabled_widgets: vec!["clock".into(), "weather".into(), "devbox".into()],
            ..Config::default()
        };
        config.glance.enabled = false;
        config.devbox.services = true;
        let (mut cards, _) = Cards::init(Core::default(), config);
        cards.screen_size = [1920., 1080.];
        let _ = cards.update(Message::Tick);
        cards
    }

    fn stack(selected: Widget) -> WidgetStack {
        WidgetStack {
            members: vec![Widget::Weather, Widget::Devbox],
            selected,
            position: [0.4, 0.2],
            size: [394., 320.],
            follow_music: false,
        }
    }

    #[test]
    fn shared_columns_and_stacks_repaint_the_owner_only_when_visible() {
        if isolated(
            "app::repaint::tests::shared_columns_and_stacks_repaint_the_owner_only_when_visible",
        ) {
            return;
        }
        let mut cards = desktop();
        let _wire = cards.test_output_ready();
        let monitor = Widget::Devbox;
        let column = cards.widget_id(Widget::Weather);
        assert_eq!(cards.refresh_window(monitor), Some(column));
        cards
            .config
            .widget_positions
            .insert("devbox".into(), [0.1, 0.4]);
        assert_eq!(
            cards.refresh_window(monitor),
            Some(cards.widget_id(monitor))
        );
        cards.config.widget_stacks = vec![stack(monitor)];
        assert_eq!(cards.refresh_window(monitor), Some(column));
        cards.config.widget_stacks[0].selected = Widget::Weather;
        assert_eq!(cards.refresh_window(monitor), None);
        cards.config.widgets_visible = false;
        assert_eq!(cards.refresh_window(Widget::Weather), None);
    }

    #[test]
    fn hidden_monitor_stops_until_needed_and_resumes_due_readings() {
        if isolated(
            "app::repaint::tests::hidden_monitor_stops_until_needed_and_resumes_due_readings",
        ) {
            return;
        }
        let mut cards = desktop();
        let _wire = cards.test_output_ready();
        cards.config.widget_stacks = vec![stack(Widget::Weather)];
        cards.metrics_fetching = false;
        cards.service_fetching = false;
        cards.next_metrics = Instant::now();
        cards.next_service = cards.next_metrics;
        cards.next_clock = cards.next_metrics + Duration::from_secs(50);
        assert!(!cards.monitor_demand().readings);
        assert!(!cards.monitor_demand().services);
        assert_ne!(cards.next_wake(), Some(cards.next_metrics));
        let _ = cards.refresh_visible_data();
        assert!(!cards.metrics_fetching && !cards.service_fetching);
        cards.reading_window = Some((window::Id::unique(), Widget::Devbox));
        assert!(cards.monitor_demand().readings && cards.monitor_demand().services);
        cards.reading_window = None;
        cards.config.devbox.history.cpu = true;
        assert!(cards.monitor_demand().readings && !cards.monitor_demand().services);
        cards.config.widget_stacks[0].selected = Widget::Devbox;
        cards.sharing.enabled = true;
        assert!(cards.monitor_demand().readings && !cards.monitor_demand().services);
        cards.config.devbox.history.cpu = false;
        assert!(!cards.monitor_demand().readings);
        cards.sharing.enabled = false;
        assert_eq!(cards.next_wake(), Some(cards.next_metrics));
        let _ = cards.refresh_visible_data();
        assert!(cards.metrics_fetching && cards.service_fetching);
        let _ = cards.refresh_visible_data();
        assert_ne!(cards.next_wake(), Some(cards.next_metrics));
    }

    #[test]
    fn wake_targets_preserve_shared_deadlines_and_geometry_changes() {
        if isolated(
            "app::repaint::tests::wake_targets_preserve_shared_deadlines_and_geometry_changes",
        ) {
            return;
        }
        let mut cards = desktop();
        let _wire = cards.test_output_ready();
        let wake = |cards: &Cards| {
            Refresh::before(cards, &Message::Woke(cards.next_metrics, Duration::ZERO)).unwrap()
        };
        let reading = |cards: &Cards| Refresh::before(cards, &Message::Service(vec![])).unwrap();
        assert!(
            Refresh::before(
                &cards,
                &Message::Woke(cards.next_clock, Duration::from_secs(60))
            )
            .is_none()
        );
        assert!(Refresh::before(&cards, &Message::Tick).is_none());
        assert_eq!(wake(&cards).scope(&cards), Scope::Cards(vec![]));
        assert_eq!(
            reading(&cards).scope(&cards),
            Scope::Cards(vec![Widget::Devbox])
        );
        let clock = wake(&cards);
        cards.clock_at += chrono::Duration::seconds(1);
        assert_eq!(clock.scope(&cards), Scope::Cards(vec![Widget::Clock]));
        cards.config.glance.enabled = true;
        let glance = wake(&cards);
        cards.clock_at += chrono::Duration::seconds(1);
        assert_eq!(glance.scope(&cards), Scope::Cards(vec![Widget::Glance]));
        let meetings = wake(&cards);
        cards.next_calendar_view += Duration::from_secs(60);
        assert_eq!(
            meetings.scope(&cards),
            Scope::Cards(vec![Widget::Calendar, Widget::Glance])
        );
        // The list changed before it was due: a new one came in.
        let changed = wake(&cards);
        cards.next_calendar_view += Duration::from_secs(60);
        assert_eq!(changed.scope(&cards), Scope::All);
        let day = wake(&cards);
        cards.last_today = cards.last_today.succ_opt().unwrap();
        assert_eq!(day.scope(&cards), Scope::All);
        assert_eq!(Refresh::Monitor { height: -1. }.scope(&cards), Scope::All);
        cards.sharing.enabled = true;
        assert_eq!(reading(&cards).scope(&cards), Scope::Cards(vec![]));
        cards.sharing.enabled = false;
        cards.reading_window = Some((window::Id::unique(), Widget::Devbox));
        assert_eq!(reading(&cards).scope(&cards), Scope::All);
        cards.reading_window = None;
        cards.layout_editor.active = true;
        assert_eq!(wake(&cards).scope(&cards), Scope::All);
    }

    /// The cards that `message` repaints, or `None` for every window.
    fn repainted(cards: &mut Cards, message: Message) -> Option<Vec<Widget>> {
        let refresh = Refresh::before(cards, &message);
        let _ = cards.update(message);
        match refresh?.scope(cards) {
            Scope::All => None,
            Scope::Cards(changed) => Some(changed),
        }
    }

    /// A desktop on which nothing but the tools is due soon.
    fn with_tools() -> Cards {
        let mut cards = desktop();
        cards.config.enabled_widgets = vec!["clock".into()];
        cards.config.focus.enabled = true;
        cards.config.music.enabled = true;
        cards.config.network.enabled = true;
        cards.tools.focus = crate::tools::focus::Session::default();
        let later = Instant::now() + Duration::from_secs(600);
        cards.next_clock = later;
        cards.next_metrics = later;
        cards.next_service = later;
        cards
    }

    fn second(cards: &mut Cards) -> Option<Vec<Widget>> {
        let at = cards.wake_deadline().unwrap();
        repainted(cards, Message::Woke(at, Duration::ZERO))
    }

    #[test]
    fn a_running_timer_and_song_repaint_only_their_own_cards() {
        if isolated("app::repaint::tests::a_running_timer_and_song_repaint_only_their_own_cards") {
            return;
        }
        use crate::tools::{cards::recipe::sample_player, focus, music};
        let mut cards = with_tools();
        let _wire = cards.test_output_ready();
        let prefs = cards.config.focus;
        cards
            .tools
            .focus
            .toggle(focus::now_ms(), &prefs, &focus::today());
        assert_eq!(second(&mut cards), Some(vec![Widget::Focus]));

        let song = music::Feed::Players(vec![sample_player(Instant::now())]);
        let _ = cards.update(Message::MusicFeed(song));
        assert_eq!(second(&mut cards), Some(vec![Widget::Focus, Widget::Music]));
        cards.next_clock = Instant::now();
        assert_eq!(
            second(&mut cards),
            Some(vec![Widget::Clock, Widget::Focus, Widget::Music])
        );

        cards
            .tools
            .focus
            .toggle(focus::now_ms(), &prefs, &focus::today());
        assert_eq!(second(&mut cards), Some(vec![Widget::Music]));
    }

    #[test]
    fn a_round_that_ends_repaints_every_window() {
        if isolated("app::repaint::tests::a_round_that_ends_repaints_every_window") {
            return;
        }
        use crate::tools::focus;
        let mut cards = with_tools();
        let _wire = cards.test_output_ready();
        let prefs = cards.config.focus;
        cards
            .tools
            .focus
            .toggle(focus::now_ms() - 86_400_000, &prefs, &focus::today());
        assert_eq!(second(&mut cards), None);
    }

    #[test]
    fn a_network_reading_repaints_only_the_network_card() {
        if isolated("app::repaint::tests::a_network_reading_repaints_only_the_network_card") {
            return;
        }
        use crate::widgets::runtime::Event;
        let mut cards = with_tools();
        let _wire = cards.test_output_ready();
        cards.sync_personal();
        let session = cards.tools.personal.session(Widget::Network).unwrap();
        assert_eq!(
            repainted(
                &mut cards,
                Message::Personal((session, Event::Network(None)))
            ),
            Some(vec![Widget::Network])
        );
    }

    #[test]
    fn a_disk_reading_repaints_only_the_storage_card() {
        if isolated("app::repaint::tests::a_disk_reading_repaints_only_the_storage_card") {
            return;
        }
        use crate::widgets::runtime::Event;
        let mut cards = with_tools();
        cards.config.storage.enabled = true;
        let _wire = cards.test_output_ready();
        cards.sync_personal();
        let session = cards.tools.personal.session(Widget::Storage).unwrap();
        assert_eq!(
            repainted(
                &mut cards,
                Message::Personal((session, Event::Volumes(vec![])))
            ),
            Some(vec![Widget::Storage])
        );
    }

    /// Meetings that end or come close move on with the minute.
    #[test]
    fn a_new_minute_repaints_only_the_cards_with_meetings() {
        if isolated("app::repaint::tests::a_new_minute_repaints_only_the_cards_with_meetings") {
            return;
        }
        let mut cards = with_tools();
        cards.config.enabled_widgets = vec!["clock".into(), "calendar".into()];
        let _wire = cards.test_output_ready();
        cards.next_calendar_view = Instant::now();
        assert_eq!(second(&mut cards), Some(vec![Widget::Calendar]));
        cards.next_clock = Instant::now();
        cards.next_calendar_view = cards.next_clock;
        assert_eq!(
            second(&mut cards),
            Some(vec![Widget::Clock, Widget::Calendar])
        );

        // A row more or less can move the cards below.
        cards.next_calendar_view = Instant::now();
        let wake = Message::Woke(cards.wake_deadline().unwrap(), Duration::ZERO);
        let refresh = Refresh::before(&cards, &wake).unwrap();
        let _ = cards.update(wake);
        let size = cards.widget_size(Widget::Calendar);
        cards
            .config
            .widget_sizes
            .insert("calendar".into(), [size[0], size[1] + 40.]);
        assert_eq!(refresh.scope(&cards), Scope::All);
    }

    /// `with_tools` with glass drawn behind its cards.
    fn under_glass() -> (Cards, crate::displays::test_support::Wire) {
        use crate::rain::{Effect, Glass, Preferences, lifecycle};
        let mut cards = with_tools();
        let wire = cards.test_output_ready();
        cards.config.rain = Preferences {
            enabled: true,
            effect: Effect::Lens,
            glass: Some(Glass::default()),
            ..Default::default()
        };
        let _ = cards.update(Message::RainLifecycle(lifecycle::State {
            ready: true,
            ..Default::default()
        }));
        cards.rain.ready_for_test();
        let _ = cards.update(Message::Tick);
        assert!(cards.rain.ready_everywhere());
        (cards, wire)
    }

    #[test]
    fn cards_with_glass_behind_them_repaint_alone_until_one_moves() {
        if isolated(
            "app::repaint::tests::cards_with_glass_behind_them_repaint_alone_until_one_moves",
        ) {
            return;
        }
        use crate::widgets::runtime::Event;
        let (mut cards, _wire) = under_glass();
        cards.next_clock = Instant::now();
        assert_eq!(second(&mut cards), Some(vec![Widget::Clock]));
        cards.sync_personal();
        let session = cards.tools.personal.session(Widget::Network).unwrap();
        let reading = || Message::Personal((session, Event::Network(None)));
        assert_eq!(
            repainted(&mut cards, reading()),
            Some(vec![Widget::Network])
        );
        // The glass has to follow a card that changes its place.
        cards
            .config
            .widget_positions
            .insert("network".into(), [0.1, 0.4]);
        assert_eq!(repainted(&mut cards, reading()), None);
        assert_eq!(
            repainted(&mut cards, reading()),
            Some(vec![Widget::Network])
        );
    }
}
