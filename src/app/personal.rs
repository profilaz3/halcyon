//! Start a feed only while its card has a visible place on this desktop.
//! Settings uses the same renderers but never constructs a live session.
use super::*;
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
            Event::Private(value) if s.clips.private != value => {
                s.clips.private = value;
                s.clips.generation = s.clips.generation.wrapping_add(1);
                s.clips.supported = None;
                s.clips.copied = None;
            }
            Event::Clipboard(id, event)
                if id == s.clips.generation
                    && s.clips.listening()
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
            Action::Copy(id) if !s.clips.private && self.config.clipboard.capture => {
                if let Some(index) = s.clips.items.iter().position(|(key, _)| id == *key) {
                    let item = s.clips.items.remove(index);
                    let clip = item.1.clone();
                    s.clips.items.insert(0, item);
                    s.clips.copied = Some(id);
                    s.offsets.remove(&Widget::Clipboard);
                    return cosmic::iced::clipboard::write_data(clip);
                }
            }
            Action::Remove(id) => {
                s.clips.items.retain(|(key, _)| id != *key);
                if s.clips.copied == Some(id) {
                    s.clips.copied = None;
                }
            }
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
