//! A single place to inspect work, follow its source and act on a stable run.
use super::*;
use transfers::{Job, Target};

const ROW: f32 = 50.;
const GAP: f32 = 6.;
const VISIBLE: usize = 5;

impl Applet {
    pub(super) fn transfer_job(&self) -> Option<&Job> {
        if self.popup.is_some()
            && self.kind == Kind::Transfer
            && let Some(target) = self.ui.job
        {
            return self.ui.jobs.get(target);
        }
        self.ui.jobs.lead(Instant::now())
    }
    pub(in crate::activity_island) fn transfer_content(&self) -> Content {
        let now = Instant::now();
        let Some(job) = self.transfer_job() else {
            return Content {
                title: "Live activities".into(),
                meta: if self.ui.jobs.is_empty() {
                    "Nothing in progress"
                } else {
                    "This activity ended"
                }
                .into(),
                ..Default::default()
            };
        };
        let more = self.ui.jobs.running().saturating_sub(1);
        let with_more = |text: String| {
            if !self.held && more > 0 {
                format!("{text} · {more} more")
            } else {
                text
            }
        };
        if job.failed() {
            return Content {
                title: "Transfer failed".into(),
                meta: job.app.clone(),
                ..Default::default()
            };
        }
        if let Some(file) = &job.file {
            let private = self.snapshot.quiet != Some(false);
            if job.done() {
                return Content {
                    title: if job.screenshot() { "Screenshot saved" } else { "Done" }.into(),
                    meta: format!(
                        "{} · {}",
                        if private { &job.app } else { &file.name },
                        downloads::bytes_text(file.bytes)
                    ),
                    progress: Some(1.),
                    ..Default::default()
                };
            }
            // No total is known, so no percentage and no estimate: the
            // size so far, the rate and a moving segment.
            let mut meta = downloads::bytes_text(file.bytes);
            if private {
                meta = format!("{} · {meta}", job.app);
            }
            if let Some(rate) = file.rate.filter(|_| !file.paused) {
                meta = format!("{meta} · {}/s", downloads::bytes_text(rate as u64));
            }
            return Content {
                title: if private {
                    "Downloading".into()
                } else {
                    format!("Downloading {}", file.name)
                },
                cue: if file.paused {
                    "Paused".into()
                } else {
                    String::new()
                },
                meta: with_more(meta),
                progress: Some(transfers::SWEEP),
                bar_start: job.sweep(),
            };
        }
        if job.done() {
            return Content {
                title: "Done".into(),
                meta: job.app.clone(),
                progress: Some(1.),
                ..Default::default()
            };
        }
        let eta = job
            .remaining(now)
            .map(transfers::eta_text)
            .unwrap_or_else(|| "In progress".into());
        Content {
            title: job.app.clone(),
            cue: format!("{}%", job.percent()),
            meta: with_more(eta),
            progress: Some(job.fraction as f32),
            bar_start: 0.,
        }
    }
    /// Done is shown once, as a notification's arrival would be: never for
    /// an app set to List only, always for one set to Always show, and
    /// otherwise when reveals are on. A job's progress never reveals.
    fn reveal_done(
        &mut self,
        target: Target,
        rule: Option<preferences::AppRule>,
        now: Instant,
    ) -> Task<Message> {
        let allowed = match rule {
            Some(preferences::AppRule::Always) => true,
            Some(_) => false,
            None => self.snapshot.preferences.reveals,
        };
        if !allowed
            || !self.eligible_kinds().contains(&Kind::Transfer)
            || self.popup.is_some()
            || self.hovered
            || !self.host_reveals
            || self.snapshot.quiet != Some(false)
            || self.snapshot.dnd
            || !self.live()
            || self
                .snapshot
                .system
                .iter()
                .any(|a| a.urgent && self.system_activity(a.source).is_some())
        {
            return Task::none();
        }
        self.kind = Kind::Transfer;
        self.ui.job = Some(target);
        self.last_reveal = Some(now);
        let dwell = if self.ui.jobs.get(target).is_some_and(|job| job.file.is_some()) { 6 } else { 3 };
        self.reveal_deadline = Some(now + Duration::from_secs(dwell));
        self.revealed = true;
        self.open_popup()
    }
    pub(super) fn transfer_update(
        &mut self,
        update: transfers::Update,
        now: Instant,
        allow_reveal: bool,
    ) -> Task<Message> {
        if update.key.starts_with("shot:") && !self.screenshots_enabled() {
            return Task::none();
        }
        let rule = update
            .owners
            .iter()
            .find_map(|(app, entry)| self.snapshot.preferences.rule_for(app, entry));
        let key = update.key.clone();
        let launcher = self
            .ui
            .job
            .and_then(|id| self.ui.jobs.get(id))
            .filter(|j| j.note.is_none() && !j.indeterminate())
            .and_then(|j| j.desktop.clone());
        let finished = if rule == Some(preferences::AppRule::Mute) {
            self.ui.jobs.forget(|j| j.key == key);
            false
        } else {
            self.ui.jobs.update(update, now)
        };
        if self.popup.is_none() {
            self.kind = self.automatic_kind();
        }
        // A more specific source can replace a launcher's aggregate. Follow
        // that one task while retaining fresh action IDs for the new source.
        if let Some(desktop) = launcher
            && self.ui.job.is_some_and(|id| self.ui.jobs.get(id).is_none())
            && let Some(job) = self.ui.jobs.iter().find(|j| {
                (j.note.is_some() || j.indeterminate()) && j.desktop.as_ref() == Some(&desktop)
            })
        {
            self.ui.job = Some(job.target);
        }
        if allow_reveal && finished {
            let target = self.ui.jobs.iter().find(|j| j.key == key).map(|j| j.target);
            if let Some(target) = target {
                return self.reveal_done(target, rule, now);
            }
        }
        Task::none()
    }

    pub(in crate::activity_island) fn note_transfer(
        &mut self,
        event: &notifications::Event,
        now: Instant,
    ) -> Task<Message> {
        use notifications::Event;
        match event {
            Event::Notify(note) => {
                if self.live() && !self.snapshot.preferences.notifications {
                    return Task::none();
                }
                if note.progress.is_some() || note.outcome.is_some() {
                    return self.transfer_update(
                        transfers::note_update(note),
                        now,
                        self.reveals(note),
                    );
                }
                // A plain replacement is its own notification. The old
                // activity must never point at the replacement's actions.
                self.ui.jobs.forget(|job| job.note == Some(note.id));
            }
            Event::Closed(id) | Event::Expired(id) => self.ui.jobs.closed(*id),
            Event::Ready(false) => {
                self.ui.jobs.forget(|job| job.note.is_some());
            }
            Event::Ready(true) => return Task::none(),
        }
        if self.popup.is_none() {
            self.kind = self.automatic_kind();
        }
        Task::none()
    }

    /// A concise status for the list and for other activities' secondary rows.
    pub(in crate::activity_island) fn job_label(&self, job: &Job) -> (String, String) {
        let mut title = job.app.clone();
        if self.snapshot.quiet == Some(false) {
            if let Some(file) = &job.file {
                title.clone_from(&file.name);
            } else if let Some(note) = job.note.and_then(|id| self.note(id)) {
                title.clone_from(&note.title);
            }
        }
        let status = if job.failed() {
            "Failed".into()
        } else if job.done() {
            "Done".into()
        } else if let Some(file) = &job.file {
            if file.paused {
                "Paused".into()
            } else {
                downloads::bytes_text(file.bytes)
            }
        } else {
            format!("{}%", job.percent())
        };
        (title, status)
    }
    pub(super) fn jobs_extra(&self) -> f32 {
        let rows = self.ui.jobs.iter().len().min(VISIBLE) as f32;
        (rows * (ROW + GAP) - GAP - ROOM).max(0.)
    }
    pub(super) fn jobs_view<'a>(&self, palette: Palette, reveal: f32) -> Element<'a, Message> {
        if self.ui.jobs.is_empty() {
            return widget::container(self.text(
                "Nothing in progress",
                14.,
                alpha(palette.quiet, reveal),
            ))
            .center(Length::Fill)
            .into();
        }
        let mut list = widget::column([]).spacing(GAP).width(Length::Fill);
        for (index, job) in self.ui.jobs.iter().enumerate() {
            let tint = if job.failed() {
                palette.readable(accent::URGENT)
            } else if job.done() {
                palette.readable(DONE)
            } else {
                palette.accent(Kind::Transfer)
            };
            let color = alpha(tint, reveal);
            let icon = if job.failed() {
                Self::tinted("dialog-warning-symbolic", 18, color)
            } else if job.done() {
                Self::tinted("object-select-symbolic", 18, color)
            } else if job.indeterminate() {
                Self::tinted("folder-download-symbolic", 18, color)
            } else {
                Ring {
                    size: 18.,
                    stroke: 3.,
                    fraction: job.fraction as f32,
                    color,
                    track: alpha(track(palette), reveal),
                }
                .into()
            };
            let (title, status) = self.job_label(job);
            let name = format!("{} {title}, {status}", job.app);
            let mut lines =
                widget::column([self.text(title.clone(), 13., alpha(palette.ink, reveal))])
                    .width(Length::Fill)
                    .spacing(1);
            let detail = if title != job.app {
                Some(job.app.clone())
            } else {
                job.remaining(Instant::now())
                    .filter(|_| !job.done())
                    .map(transfers::eta_text)
            };
            if let Some(detail) = detail {
                lines = lines.push(self.text(detail, 11., alpha(palette.quiet, reveal)));
            }
            let row = widget::row([
                icon,
                lines.into(),
                self.text(status, 13., color),
                Self::tinted("go-next-symbolic", 14, alpha(palette.quiet, reveal)),
            ])
            .height(Length::Fill)
            .spacing(12)
            .align_y(cosmic::iced::Alignment::Center);
            list = list.push(
                widget::button::custom(row)
                    .id(cosmic::widget::Id::new(format!("activity-job-{index}")))
                    .name(name)
                    .height(ROW)
                    .padding([0, 14])
                    .width(Length::Fill)
                    .class(capsule_button(palette, tint, reveal, Role::Quiet))
                    .on_press(Message::Live(Msg::TransferShow(job.target))),
            );
        }
        if self.ui.jobs.iter().len() as f32 * (ROW + GAP) - GAP > ROOM + self.popup_extra {
            return widget::scrollable(widget::container(list).padding([0, 10, 0, 0]))
                .id("activity-jobs")
                .height(Length::Fill)
                .into();
        }
        list.into()
    }

    pub(in crate::activity_island) fn transfer_actions<'a>(
        &self,
        palette: Palette,
        tint: Color,
        reveal: f32,
    ) -> Element<'a, Message> {
        let tint = if self.transfer_job().is_some_and(Job::failed) {
            // Opening the source is a normal action, even after a failure.
            palette.accent(Kind::Transfer)
        } else {
            tint
        };
        let mut row = widget::row([])
            .spacing(5)
            .align_y(cosmic::iced::Alignment::Center);
        let button = |id, label: &str, role, msg| {
            self.label_button(
                palette,
                id,
                label,
                tint,
                reveal,
                role,
                Some(Message::Live(msg)),
            )
        };
        let job = self.transfer_job();
        let count = self.ui.jobs.iter().len();
        if (job.is_none() && count == 1)
            || (count > 1 && self.held && self.extra_room() < overview::ROW)
        {
            row = row.push(button(
                "activity-job-list",
                &format!("All tasks ({count})"),
                Role::Quiet,
                Msg::TransferList,
            ));
        }
        let Some(job) = job else {
            return row.into();
        };
        let target = job.target;
        let note = job.note.and_then(|id| self.note(id));
        if job.screenshot() && self.screenshots_enabled() {
            if self.shelf_enabled() {
                row = row.push(button("activity-transfer-shelf", "Shelf", Role::Quiet, Msg::TransferShelf(target, false)))
                    .push(button("activity-shot-edit", "Annotate", Role::Quiet, Msg::TransferShelf(target, true)));
            } else {
                row = row.push(button("activity-transfer-folder", "Open folder", Role::Quiet, Msg::TransferOpenFolder(target)));
            }
            return row.push(button("activity-shot-copy", "Copy image", Role::Primary, Msg::CopyImage(target))).into();
        }
        if job.file.is_some() {
            if self.shelf_enabled() && job.done() && !job.failed() {
                row = row.push(button("activity-transfer-shelf", "Shelf", Role::Quiet, Msg::TransferShelf(target, false)));
            }
            row = row.push(button(
                "activity-transfer-folder",
                "Open folder",
                Role::Quiet,
                Msg::TransferOpenFolder(target),
            ));
        } else if note.is_some_and(|n| !n.default || !n.actions.is_empty()) {
            row = row.push(button(
                "activity-job-details",
                "Details",
                Role::Quiet,
                Msg::TransferDetails(target),
            ));
        } else if job.done() {
            row = row.push(button(
                "activity-transfer-dismiss",
                "Dismiss",
                Role::Quiet,
                Msg::TransferDismiss(target),
            ));
        }
        let open = if job.file.is_some() {
            job.done() && !job.failed()
        } else {
            note.is_some_and(|n| n.default) || job.desktop.is_some()
        };
        if open {
            row = row.push(button(
                "activity-transfer-open",
                "Open",
                if job.done() {
                    Role::Primary
                } else {
                    Role::Quiet
                },
                Msg::TransferOpen(target),
            ));
        }
        row.into()
    }
    pub(super) fn transfer_details(&mut self, target: Target) -> Task<Message> {
        let Some(id) = self.ui.jobs.get(target).and_then(|job| job.note) else {
            return Task::none();
        };
        self.update(Message::Select(Kind::Notification(id)))
    }
    pub(super) fn transfer_dismiss(&mut self, target: Target) -> Task<Message> {
        if !self.ui.jobs.dismiss(target) {
            return Task::none();
        }
        if self.ui.jobs.is_empty() {
            self.update(Message::Close)
        } else {
            self.ui.job = None;
            self.update(Message::Live(Msg::TransferList))
        }
    }
    pub(super) fn transfer_open(&mut self, target: Target, folder: bool) -> Task<Message> {
        let Some(job) = self.ui.jobs.get(target) else {
            return Task::none();
        };
        let open = if let Some(file) = &job.file {
            if !folder && (!job.done() || job.failed()) {
                return Task::none();
            }
            let path = file.path.clone();
            cosmic::task::future(async move {
                Message::SettingsOpened(if folder {
                    downloads::show_in_folder(path).await
                } else {
                    downloads::open_path(path).await
                })
            })
        } else if folder {
            return Task::none();
        } else if let Some(id) = job
            .note
            .filter(|id| self.note(*id).is_some_and(|n| n.default))
        {
            self.ui.jobs.dismiss(target);
            return self.update(Message::NoteAction(id, "default".into()));
        } else if let Some(desktop) = job.desktop.clone() {
            cosmic::task::future(async move {
                Message::SettingsOpened(notifications::launch_entry(&desktop).await)
            })
        } else {
            return Task::none();
        };
        self.ui.jobs.dismiss(target);
        Task::batch([self.update(Message::Close), open])
    }
}
