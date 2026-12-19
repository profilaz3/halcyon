//! Profile automation on the desktop: the shared wake asks the automator
//! when to look, file changes reload its settings, compositor output events
//! hint that displays changed, and switches run off the UI thread through
//! the profile engine. The widget configuration a switch changes reaches the
//! cards through the usual file watch.
use super::*;
use crate::automation::run::Ran;
use crate::automation::{Due, runtime::Job};

impl Cards {
    pub(super) fn automation_wake(&self) -> Option<Instant> {
        self.automator
            .wake()
            .into_iter()
            .chain(self.config.evening_deadline(self.woke_at))
            .min()
    }

    /// Evaluates if it is time; starts a job for due switches.
    pub(super) fn automation_tick(&mut self) -> Task<Message> {
        let now = Instant::now();
        if self.config.follows_local_evening() {
            self.update_evening(crate::config::living::local_evening(), now);
        }
        if !self.automator.due(now) {
            return Task::none();
        }
        match self.automator.evaluate(chrono::Utc::now(), now) {
            Some(job) => switch(job),
            None => Task::none(),
        }
    }

    fn update_evening(&mut self, evening: bool, now: Instant) {
        if self.config.local_evening != evening {
            let before = (self.system_animations && self.config.material_motion)
                .then(|| crate::widget_style::transition::Look::read(&self.config));
            self.config.local_evening = evening;
            if let Some(before) = before {
                self.motion.to_look(before, &self.config, now);
            }
        }
    }

    /// The settings or the Settings hold may have changed.
    pub(super) fn automation_reload(&mut self) -> Task<Message> {
        if self.automator.reload() {
            return self.automation_tick();
        }
        Task::none()
    }

    pub(super) fn automation_displays(&mut self) -> Task<Message> {
        self.automator.displays_changed(Instant::now());
        self.automation_tick()
    }

    pub(super) fn automation_done(&mut self, results: Vec<(Due, Ran)>) -> Task<Message> {
        if self
            .automator
            .finished(results, chrono::Utc::now().timestamp(), Instant::now())
        {
            return self.automation_tick();
        }
        Task::none()
    }
}

/// Runs a job on the blocking pool with the desktop's own store.
fn switch(job: Job) -> Task<Message> {
    cosmic::task::future(async move {
        let due = job.due.clone();
        let results =
            tokio::task::spawn_blocking(move || match crate::desktop::DesktopStore::from_env() {
                Ok(store) => job.run(&store),
                Err(error) => job
                    .due
                    .into_iter()
                    .map(|due| (due, Ran::Failed(error.to_string())))
                    .collect(),
            })
            .await
            .unwrap_or_else(|_| {
                due.into_iter()
                    .map(|due| (due, Ran::Failed("The switch stopped unexpectedly.".into())))
                    .collect()
            });
        Message::Switched(results)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{desktop_theme::Family, displays::test_support::isolated};
    use cosmic::Application;

    #[test]
    fn living_evening_reuses_the_shared_wake_and_releases_animation_frames() {
        if isolated(
            "app::autoswitch::tests::living_evening_reuses_the_shared_wake_and_releases_animation_frames",
        ) {
            return;
        }
        let mut cfg = Config::default();
        cfg.appearance.family = Some(Family::Midnight);
        cfg.appearance.evening_warmth = true;
        let (mut cards, _) = Cards::init(Core::default(), cfg);
        let _wire = cards.test_output_ready();
        let path = Config::path().unwrap();
        let saved = std::fs::read(&path).unwrap();
        // Retire the startup evaluation of the fixture's empty schedule.
        cards.config.local_evening = crate::config::living::local_evening();
        let _ = cards.automation_tick();
        assert_eq!(cards.automator.wake(), None);
        let until = cards.config.evening_deadline(cards.woke_at).unwrap();
        assert_eq!(cards.automation_wake(), Some(until));
        assert!(cards.wake_deadline().is_some_and(|at| at <= until));
        cards.config.local_evening = false;
        cards.system_animations = true;
        cards.config.material_motion = true;
        let now = Instant::now();
        cards.update_evening(true, now);
        assert!(cards.motion.active());
        cards.transition_frame(now + Duration::from_secs(1));
        assert!(!cards.motion.active());
        cards.update_evening(true, now + Duration::from_secs(2));
        assert!(!cards.motion.active());
        cards.system_animations = false;
        cards.update_evening(false, now + Duration::from_secs(3));
        assert!(!cards.config.local_evening && !cards.motion.active());
        cards.config.widgets_visible = false;
        assert_eq!(cards.automation_wake(), None);
        assert_eq!(std::fs::read(&path).unwrap(), saved);
    }
}
