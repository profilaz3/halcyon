//! Start a feed only while its card has a visible place on this desktop.
//! Settings uses the same renderers but never constructs a live session.
use super::*;
mod desk;
use crate::widgets::{
    clipboard, habits, mixer, network,
    runtime::{Action, Event, Session},
};

impl Cards {
    pub(super) fn sync_personal(&mut self) {
        let peek_page = self.peek.as_ref().map(|peek| {
            let first = peek.page.min(peek.widgets.len().saturating_sub(1));
            let end = self.peek_next(peek).unwrap_or(peek.widgets.len());
            &peek.widgets[first..end]
        });
        for w in Widget::PERSONAL {
            let desktop = self.output_known
                && self.config.widget_visible(w)
                && self.widget_output(w).is_some()
                && self.widget_available(w)
                && self.page_visible(w)
                && self.placed_position(w)[0] >= 0.;
            // A transient Peek can show current measurements. It cannot grant
            // permission to collect copies while the desktop card is hidden.
            let peek = w != Widget::Clipboard && peek_page.is_some_and(|page| page.contains(&w));
            self.tools.personal.sync(w, desktop || peek, &self.config);
        }
    }

    pub(super) fn personal_event(&mut self, (session, event): (Session, Event)) -> Task<Message> {
        if self.tools.personal.session(session.0) != Some(session) {
            return Task::none();
        }
        let s = &mut self.tools.personal;
        match event {
            Event::Click(action) => {
                if action.widget() == session.0 && !self.layout_editor.active {
                    return self.personal_action(session, action);
                }
            }
            Event::Audio(Ok(mix)) => {
                if s.audio
                    .drag
                    .as_ref()
                    .is_some_and(|(target, _)| !mix.channels.iter().any(|c| &c.target == target))
                {
                    s.audio.drag = None;
                    s.audio.commit_at = None;
                }
                s.audio.error = None;
                s.audio.mix = Some(mix);
            }
            Event::Audio(Err(reason)) => {
                s.audio.error = Some(reason);
                s.audio.drag = None;
                s.audio.commit_at = None;
                s.audio.mix = None;
            }
            Event::AudioCommitDue(at) if s.audio.commit_at == Some(at) && !s.audio.busy => {
                s.audio.commit_at = None;
                if let Some((target, _)) = s.audio.drag.clone() {
                    return self.personal_action(session, Action::AudioCommit(target));
                }
            }
            Event::AudioChanged(result) => {
                s.audio.busy = false;
                s.audio.error = result.err();
            }
            Event::Volumes(volumes) => {
                let previous = s.disk.volumes.as_ref().and_then(|v| v.get(s.disk.selected));
                s.disk.selected = previous
                    .and_then(|old| volumes.iter().position(|v| v.root == old.root))
                    .unwrap_or(0);
                s.disk.volumes = Some(volumes);
            }
            Event::Scanned(id, result) if id == s.disk.request && s.disk.scanning => {
                s.disk.scanning = false;
                s.disk.scan = Some(result);
                s.offsets.remove(&Widget::Storage);
            }
            Event::Network(reading) => s.traffic.record(reading),
            Event::Latency(link, result)
                if s.traffic
                    .latest
                    .as_ref()
                    .is_some_and(|sample| sample.link == link) =>
            {
                s.traffic.latency = Some(result);
                s.traffic.probing = false;
            }
            Event::Github(repo, rev, result)
                if Some(&repo) == self.config.github.repository.as_ref()
                    && rev == s.github.refresh =>
            {
                s.github.refreshing = false;
                match result {
                    Ok(snapshot) => {
                        s.github.snapshot = Some(snapshot);
                        s.github.error = None;
                    }
                    Err(reason) => {
                        s.github.error = Some(reason);
                        // A lost grant must not keep displaying private information.
                        if repo.cli {
                            s.github.snapshot = None;
                        }
                    }
                }
            }
            Event::History(result) => {
                s.habits.loaded = true;
                s.habits.busy = false;
                s.habits.error = result.is_err();
                if let Ok(history) = result {
                    s.habits.history = history;
                }
            }
            Event::PadPrivate(value) if s.pad.history.private != value => {
                s.pad.history.private = value;
                s.pad.history.generation = s.pad.history.generation.wrapping_add(1);
                s.pad.receiving = false;
                s.pad.dropping = false;
                s.pad.history.copied = None;
                s.pad.draft = None;
                s.pad.editing = None;
                if value && self.interacting_tool == Some(Widget::Scratchpad) {
                    return self.leave_tool();
                }
            }
            Event::PadSelection(ticket, status) => s.pad.history.status(ticket, status),
            Event::PadClip(ticket, clip)
                if ticket == s.pad.history.generation
                    && s.pad.receiving
                    && !s.pad.history.private =>
            {
                s.pad.receiving = false;
                if let Some(clip) = clip {
                    s.pad.history.push(clip);
                    s.offsets.remove(&Widget::Scratchpad);
                    s.pad.problem = None;
                } else {
                    s.pad.problem = Some("Try plain text, a link or a smaller image.");
                }
            }
            Event::OpenFolder(item, exists) if self.config.quick_launch.items.contains(&item) => {
                if exists && let crate::widgets::desk::Target::Folder { path } = item.target {
                    return self.launch("xdg-open", vec![path.display().to_string()]);
                }
                s.launch_problem = Some("Folder unavailable");
            }
            Event::Selection(ticket, status) => s.clips.status(ticket, status),
            Event::Private(value) if s.clips.private != value => {
                s.clips.private = value;
                s.clips.generation = s.clips.generation.wrapping_add(1);
                s.clips.supported = None;
                s.clips.copied = None;
            }
            Event::Clipboard(id, event)
                if id == s.clips.generation
                    && s.clips.listening(self.sharing.enabled)
                    && self.config.clipboard.capture =>
            {
                match event {
                    clipboard::Event::Item(clip) => {
                        s.clips.push(clip);
                        s.offsets.remove(&Widget::Clipboard);
                    }
                    clipboard::Event::Ready => s.clips.supported = Some(true),
                    clipboard::Event::Unsupported => s.clips.supported = Some(false),
                }
            }
            _ => {}
        }
        Task::none()
    }

    fn personal_action(&mut self, session: Session, action: Action) -> Task<Message> {
        let s = &mut self.tools.personal;
        match action {
            Action::Pad(edit) => return self.pad_action(session, edit),
            Action::Launch(item) => return self.shortcut_action(session, item),
            Action::MoveShortcut(from, to) => {
                let items = &self.config.quick_launch.items;
                if from == to || !items.contains(&from) || !items.contains(&to) {
                    return Task::none();
                }
                return self.save_config_later(
                    "Reorder shortcuts",
                    super::config_writes::Failure::notice(
                        "Couldn’t move the shortcut",
                        "Check the current shortcuts and try again.",
                        None,
                    ),
                    None,
                    move || {
                        let path = Config::path().ok_or("Configuration directory unavailable")?;
                        crate::widgets::desk::move_shortcut_at(&path, &from, &to)
                    },
                );
            }
            Action::Brief(action) => return self.brief_action(action),
            Action::Settings(w) => return self.handle_update(Message::WidgetSettings(w)),
            Action::Page(w, start) => {
                s.offsets.insert(w, start);
            }
            Action::AudioRefresh => {
                s.audio.refresh = s.audio.refresh.wrapping_add(1);
                s.audio.error = None;
            }
            Action::AudioSlide(target, level)
                if s.audio
                    .mix
                    .as_ref()
                    .is_some_and(|m| m.channels.iter().any(|c| c.target == target)) =>
            {
                // Arrows and Ctrl+wheel have no button release. Coalesce those changes,
                // and preserve the last level while a previous request is in flight.
                s.audio.drag = Some((target, level.min(100)));
                s.audio.commit_at =
                    Some(std::time::Instant::now() + std::time::Duration::from_millis(180));
            }
            Action::AudioCommit(target) if !s.audio.busy => {
                if let Some((_, level)) = s
                    .audio
                    .drag
                    .clone()
                    .filter(|(current, _)| *current == target)
                {
                    s.audio.commit_at = None;
                    s.audio.drag = None;
                    return self.personal_action(
                        session,
                        Action::AudioChange(target, mixer::Control::Volume(level)),
                    );
                }
            }
            Action::AudioChange(target, control) if !s.audio.busy => {
                if s.audio
                    .mix
                    .as_ref()
                    .is_some_and(|m| m.channels.iter().any(|c| c.target == target))
                {
                    s.audio.busy = true;
                    s.audio.error = None;
                    return cosmic::task::future(async move {
                        Message::Personal((
                            session,
                            Event::AudioChanged(mixer::apply(target, control).await),
                        ))
                    });
                }
            }
            Action::Volume(root) => {
                if let Some(index) = s
                    .disk
                    .volumes
                    .as_ref()
                    .and_then(|v| v.iter().position(|v| v.root == root))
                {
                    s.disk.selected = index;
                }
            }
            Action::Scan if !s.disk.scanning => {
                s.disk.request = s.disk.request.wrapping_add(1);
                s.disk.scanning = true;
                s.disk.scan = None;
            }
            Action::CloseScan => {
                s.disk.scanning = false;
                s.disk.scan = None;
                s.offsets.remove(&Widget::Storage);
            }
            Action::Inspect(path) => {
                let selected = s
                    .disk
                    .scan
                    .as_ref()
                    .and_then(|r| r.as_ref().ok())
                    .is_some_and(|r| r.top.iter().any(|folder| folder.path == path))
                    || s.disk
                        .volumes
                        .as_ref()
                        .is_some_and(|v| v.iter().any(|vol| vol.root == path));
                if selected
                    && path.is_absolute()
                    && let Ok(url) = reqwest::Url::from_directory_path(path)
                {
                    return self.handle_update(Message::Open(url.into()));
                }
            }
            Action::Ping(link)
                if !s.traffic.probing
                    && s.traffic.latest.as_ref().is_some_and(|r| r.link == link) =>
            {
                s.traffic.probing = true;
                return cosmic::task::future(async move {
                    let result = network::ping(&link).await;
                    Message::Personal((session, Event::Latency(link, result)))
                });
            }
            Action::GitRefresh if !s.github.refreshing => {
                s.github.refreshing = true;
                s.github.refresh = s.github.refresh.wrapping_add(1);
            }
            Action::GitOpen(repo, page)
                if Some(&repo) == self.config.github.repository.as_ref() =>
            {
                return self.handle_update(Message::Open(repo.url(&page)));
            }
            Action::Habit(id, day, done)
                if s.habits.loaded
                    && !s.habits.busy
                    && !s.habits.error
                    && day == Local::now().date_naive() =>
            {
                let ids: Vec<_> = self.config.habits.items.iter().map(|h| h.id).collect();
                if ids.contains(&id) {
                    s.habits.busy = true;
                    return cosmic::task::future(async move {
                        let result = tokio::task::spawn_blocking(move || {
                            habits::History::change(id, day, done, &ids)
                        })
                        .await
                        .unwrap_or_else(|_| Err("Could not save habit".into()));
                        Message::Personal((session, Event::History(result)))
                    });
                }
            }
            Action::RetryHistory if !s.habits.busy => {
                s.habits.loaded = false;
                s.habits.error = false;
            }
            Action::RetryClips if self.config.clipboard.capture => {
                s.clips.generation = s.clips.generation.wrapping_add(1);
                s.clips.supported = None;
            }
            Action::PauseClips if self.config.clipboard.capture && !s.clips.private => {
                s.clips.paused = !s.clips.paused;
                s.clips.generation = s.clips.generation.wrapping_add(1);
                s.clips.supported = None;
            }
            Action::Copy(id) if self.config.clipboard.capture && s.clips.select(id) => {
                s.offsets.remove(&Widget::Clipboard);
            }
            Action::Remove(id) => s.clips.remove(id),
            Action::Clear => {
                s.clips.clear();
                s.offsets.remove(&Widget::Clipboard);
            }
            _ => {}
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests;
