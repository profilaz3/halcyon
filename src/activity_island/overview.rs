//! A deliberate open makes room for the next activities. Their controls
//! stay on their own cards, out of the way of the current interaction.
use super::*;

pub(super) const ROW: f32 = 48.;
const GAP: f32 = 8.;

impl Applet {
    /// Only whole rows. On a very short display the overview button
    /// still exposes every activity in a scrollable list.
    pub(super) fn secondary_kinds(&self) -> Vec<Kind> {
        if !self.held
            || !self.showing_activity_card()
            || self.cleared.is_some()
            || self.live_panel()
            || !self.selected_source_matches()
            || !matches!(
                self.kind,
                Kind::Idle | Kind::Music | Kind::Transfer | Kind::Calendar
            )
        {
            return Vec::new();
        }
        let limit = (self.extra_room() / ROW).floor().min(2.) as usize;
        if limit == 0 {
            return Vec::new();
        }
        let eligible = self.eligible_kinds();
        [
            Kind::Transfer,
            Kind::Calendar,
            Kind::Timer,
            Kind::System(system::Source::Updates),
            Kind::Music,
            Kind::Focus,
        ]
        .into_iter()
        .filter(|kind| {
            if *kind == self.kind {
                // Let additional tasks grow below the active controls.
                // A second transfer must not displace Open under the pointer.
                return *kind == Kind::Transfer && self.ui.jobs.iter().len() > 1;
            }
            eligible.contains(kind) || (self.kind == Kind::Idle && *kind == Kind::Focus)
        })
        .take(limit)
        .collect()
    }

    /// Derive the warning state from the same task as the title and cue.
    /// Only the All tasks row represents every transfer.
    fn secondary_label(&self, kind: Kind) -> (String, String, bool) {
        let private = self.snapshot.quiet != Some(false);
        let (title, cue) = match kind {
            Kind::Calendar => {
                let c = self.calendar_content(self.now_ms);
                (if private { "Meeting".into() } else { c.title }, c.cue)
            }
            Kind::Music => {
                let c = self.music_content();
                let status = if self.snapshot.music.as_ref().is_some_and(|m| m.playing) {
                    "Playing"
                } else {
                    "Paused"
                };
                (
                    if private { "Music".into() } else { c.title },
                    status.into(),
                )
            }
            Kind::Transfer if self.kind == Kind::Transfer => {
                let failed = self.ui.jobs.iter().filter(|job| job.failed()).count();
                let running = self.ui.jobs.running();
                let total = self.ui.jobs.iter().len();
                let cue = if failed > 0 {
                    format!("{failed} failed")
                } else if running > 0 {
                    format!("{running} in progress")
                } else {
                    "All done".into()
                };
                return (format!("All tasks ({total})"), cue, failed > 0);
            }
            Kind::Transfer => {
                let Some(job) = self.ui.jobs.lead(Instant::now()) else {
                    return Default::default();
                };
                let (title, cue) = self.job_label(job);
                return (title, cue, job.failed());
            }
            Kind::Timer => {
                let c = self.timer_content();
                if self.timer_done() {
                    (c.title, String::new())
                } else {
                    ("Timer".into(), c.title)
                }
            }
            Kind::Focus => {
                let f = &self.snapshot.focus;
                let c = self.focus_content(self.now_ms);
                if f.done {
                    (c.title, String::new())
                } else if f.ready {
                    let duration = if f.remaining_ms > 0 && f.remaining_ms % 60_000 == 0 {
                        format!("{} min", f.remaining_ms / 60_000)
                    } else {
                        c.title
                    };
                    (c.meta, duration)
                } else if f.running {
                    (f.label.clone(), c.meta)
                } else {
                    (format!("{} paused", f.label), c.title)
                }
            }
            Kind::System(source) => {
                let c = self.system_content(source);
                (c.title, c.cue)
            }
            _ => (kind.label().into(), String::new()),
        };
        (title, cue, false)
    }

    pub(super) fn secondary_view<'a>(
        &self,
        palette: Palette,
        reveal: f32,
        space: f32,
    ) -> Element<'a, Message> {
        let rows = self.secondary_kinds();
        if rows.is_empty() || space < ROW {
            return widget::Space::new().into();
        }
        let mut list = Vec::with_capacity(rows.len());
        for kind in rows.into_iter().take((space / ROW) as usize) {
            let (id, icon, press) = if kind == Kind::Transfer && self.kind == Kind::Transfer {
                (
                    "activity-job-list".to_owned(),
                    "view-list-symbolic",
                    Message::Live(live::Msg::TransferList),
                )
            } else {
                (
                    format!("activity-also-{}", kind.id()),
                    kind.icon(),
                    Message::Select(kind),
                )
            };
            let (title, cue, failed) = self.secondary_label(kind);
            let tint = if failed {
                palette.readable(accent::URGENT)
            } else {
                palette.accent(kind)
            };
            let name = format!("{} {title} {cue}", kind.label());
            let content = widget::row([
                shelf::tinted(icon, 16, alpha(tint, reveal)),
                widget::container(self.text(title, 13., alpha(palette.ink, reveal)))
                    .width(Length::Fill)
                    .into(),
                self.text(cue, 12., alpha(tint, reveal)),
                shelf::tinted("go-next-symbolic", 14, alpha(palette.quiet, reveal)),
            ])
            .height(Length::Fill)
            .spacing(10)
            .align_y(cosmic::iced::Alignment::Center);
            let button = widget::button::custom(content)
                .name(name)
                .id(cosmic::widget::Id::new(id.clone()))
                .padding([0, 14])
                .height(ROW - GAP)
                .width(Length::Fill)
                .class(capsule_button(
                    palette,
                    tint,
                    reveal,
                    // Below the quick actions a row has their corners.
                    if self.kind == Kind::Idle { Role::Tile(false) } else { Role::Quiet },
                ))
                .on_press(press);
            list.push((id, button.into()));
        }
        crate::keyed_column::keyed_column(list, GAP)
    }
}
