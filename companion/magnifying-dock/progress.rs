// SPDX-License-Identifier: GPL-3.0-only
//! Session-local launcher progress. Only desktop IDs and visible percentages
//! reach the view. No file scans, notification access or polling at idle.
use cosmic::iced::{
    futures::{SinkExt, Stream, StreamExt},
    stream,
};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use zbus::{OwnedVariant, Variant};

const STALE: Duration = Duration::from_secs(120);
const CAPACITY: usize = 64;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Progress(HashMap<String, u8>);

impl Progress {
    pub fn percent(&self, id: &str) -> Option<u8> {
        if self.0.is_empty() {
            return None;
        }
        self.0.get(&desktop_id(id)?).copied()
    }

    pub fn label(&self, id: &str, name: String) -> String {
        match self.percent(id) {
            None => name,
            Some(value) => format!("{name}  ·  {value}%"),
        }
    }
}

fn desktop_id(id: &str) -> Option<String> {
    let id = id.strip_suffix(".desktop").unwrap_or(id);
    (!id.is_empty()
        && id.len() <= 255
        && !id.starts_with('.')
        && !id
            .chars()
            .any(|c| c.is_control() || matches!(c, '/' | '?' | '#')))
    .then(|| id.to_ascii_lowercase())
}

#[derive(Debug)]
struct Entry {
    percent: Option<u8>,
    visible: bool,
    expires: Instant,
}

#[derive(Default)]
struct Transfers(HashMap<String, Entry>);

impl Transfers {
    fn update(&mut self, uri: &str, values: &HashMap<String, OwnedVariant>, now: Instant) {
        let Some(id) = uri.strip_prefix("application://").and_then(desktop_id) else {
            return;
        };
        let progress = match values.get("progress").map(|v| &**v) {
            Some(Variant::F64(p)) if p.is_finite() && *p >= 0. => Some(*p),
            _ => None,
        };
        let visible = match values.get("progress-visible").map(|v| &**v) {
            Some(Variant::Bool(v)) => Some(*v),
            _ => None,
        };
        if visible == Some(false) || progress.is_some_and(|p| p >= 1.) {
            self.0.remove(&id);
            return;
        }
        if progress.is_none() && visible.is_none() {
            return;
        }
        if self.0.len() == CAPACITY
            && !self.0.contains_key(&id)
            && let Some(oldest) = self
                .0
                .iter()
                .min_by_key(|(_, v)| v.expires)
                .map(|(k, _)| k.clone())
        {
            self.0.remove(&oldest);
        }
        let expires = now + STALE;
        let entry = self.0.entry(id).or_insert(Entry {
            percent: None,
            visible: false,
            expires,
        });
        // LauncherEntry emits changed keys. A value and its visibility can
        // arrive in either order. A hidden value must not resurface later.
        if let Some(p) = progress {
            // Keep 100% reserved for a completed job, including near 1.0.
            entry.percent = Some((p * 100.).round().min(99.) as u8);
        }
        if let Some(v) = visible {
            entry.visible = v;
        }
        entry.expires = expires;
    }

    fn snapshot(&mut self, now: Instant) -> Progress {
        self.0.retain(|_, entry| now < entry.expires);
        Progress(
            self.0
                .iter()
                .filter_map(|(id, entry)| {
                    entry
                        .percent
                        .filter(|_| entry.visible)
                        .map(|p| (id.clone(), p))
                })
                .collect(),
        )
    }
}

pub fn changes() -> impl Stream<Item = Progress> {
    stream::channel(1, async |mut out| {
        let Some(session) = crate::app::SHARED_ZBUS_SESSION
            .get()
            .and_then(Option::as_ref)
        else {
            return;
        };
        let Ok(rule) = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface("com.canonical.Unity.LauncherEntry")
            .member("Update")
            .build()
        else {
            return;
        };
        let Ok(mut updates) =
            zbus::MessageStream::for_match_rule(rule, session, std::num::NonZeroUsize::new(32))
                .await
        else {
            return;
        };
        let mut jobs = Transfers::default();
        let mut last = Progress::default();
        loop {
            let expiry = jobs.0.values().map(|entry| entry.expires).min();
            tokio::select! {
                update = updates.next() => {
                    let Some(Ok(message)) = update else {
                        let _ = out.send(Progress::default()).await;
                        return;
                    };
                    if let Ok((uri, values)) = message.body().deserialize::<(String, HashMap<String, OwnedVariant>)>() {
                        jobs.update(&uri, &values, Instant::now());
                    }
                }
                _ = async { tokio::time::sleep_until(expiry.unwrap().into()).await }, if expiry.is_some() => {}
            }
            let next = jobs.snapshot(Instant::now());
            if next != last {
                if out.send(next.clone()).await.is_err() {
                    return;
                }
                last = next;
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const URI: &str = "application://org.Example.Editor.desktop";

    fn values(progress: Option<f64>, visible: Option<bool>) -> HashMap<String, OwnedVariant> {
        let mut values = HashMap::new();
        if let Some(p) = progress {
            values.insert("progress".into(), p.into());
        }
        if let Some(v) = visible {
            values.insert("progress-visible".into(), v.into());
        }
        values
    }

    #[test]
    fn partial_updates_match_desktop_ids_and_retire_at_completion_or_hide() {
        let mut jobs = Transfers::default();
        let now = Instant::now();
        let half = values(Some(0.5), None);
        let show = values(None, Some(true));
        for (first, second) in [(&half, &show), (&show, &half)] {
            jobs.update(URI, first, now);
            assert!(jobs.snapshot(now).0.is_empty());
            jobs.update(URI, second, now);
            let view = jobs.snapshot(now);
            assert_eq!(view.percent("org.example.Editor"), Some(50));
            assert_eq!(view.percent("org.Example.Editor.desktop"), Some(50));
            assert_eq!(view.percent("Editor"), None);
            jobs.update(URI, &values(None, Some(false)), now);
            assert!(jobs.snapshot(now).0.is_empty());
        }
        jobs.update(URI, &values(Some(0.99), Some(true)), now);
        jobs.update(URI, &values(Some(1.), None), now);
        assert!(jobs.snapshot(now).0.is_empty());
    }

    #[test]
    fn percentages_round_without_implying_completion() {
        let mut jobs = Transfers::default();
        let now = Instant::now();
        for (p, percent) in [(0., 0), (0.29, 29), (0.629, 63), (0.999, 99)] {
            jobs.update(URI, &values(Some(p), Some(true)), now);
            assert_eq!(
                jobs.snapshot(now).percent("org.example.editor"),
                Some(percent)
            );
        }
    }

    #[test]
    fn invalid_jobs_do_not_light_an_icon_and_abandoned_jobs_expire() {
        let mut jobs = Transfers::default();
        let now = Instant::now();
        for bad in [
            "file:///tmp/app.desktop",
            "application://",
            "application://../Editor.desktop",
        ] {
            jobs.update(bad, &values(Some(0.4), Some(true)), now);
        }
        jobs.update(URI, &values(Some(f64::NAN), Some(true)), now);
        assert!(jobs.snapshot(now).0.is_empty());
        jobs.update(URI, &values(Some(0.125), None), now);
        assert_eq!(
            jobs.snapshot(now)
                .label("org.example.editor", "Editor".into()),
            "Editor  ·  13%"
        );
        assert!(jobs.snapshot(now + STALE).0.is_empty());
        assert!(jobs.0.is_empty());
    }
}
