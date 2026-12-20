//! Event-driven reporting: state-file changes or a real wall-clock deadline.
use super::{MAX_ATTEMPTS, PAUSED, STATUS_LIFETIME, State};
use chrono::Utc;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;
use tokio::sync::Notify;

// Only failed watches, unavailable timer support or a due operation unable to
// make progress use this backoff. Healthy idle workers have no periodic tick.
pub(super) const ERROR_BACKOFF: i64 = 60;

pub(super) fn deadline(state: &State, activity: bool, warmup: Duration, now: i64) -> Option<i64> {
    if let Some(pending) = &state.pending {
        let expires = pending.created_at.saturating_add(STATUS_LIFETIME);
        return Some(
            if now < pending.created_at || pending.attempts >= MAX_ATTEMPTS {
                now // let claim_status expire invalid/backwards-clock queues
            } else {
                pending.retry_after.max(now).min(expires)
            },
        );
    }
    if !activity || !state.enabled || PAUSED.load(Ordering::SeqCst) {
        return None;
    }
    let day = chrono::DateTime::from_timestamp(now, 0)?
        .format("%Y-%m-%d")
        .to_string();
    let next_day = if state.last_success.as_deref() == Some(day.as_str()) {
        now.div_euclid(86400)
            .saturating_add(1)
            .saturating_mul(86400)
    } else {
        now
    };
    let warmup_seconds = warmup
        .as_secs()
        .saturating_add(u64::from(warmup.subsec_nanos() > 0));
    Some(
        next_day
            .max(state.retry_after)
            .max(now.saturating_add(warmup_seconds.min(i64::MAX as u64) as i64)),
    )
}

pub(super) struct StateWatch {
    path: PathBuf,
    directory: Option<PathBuf>,
    watcher: Option<tokio::task::JoinHandle<()>>,
    failed: Arc<AtomicBool>,
    ready: Arc<Notify>,
}
impl StateWatch {
    pub(super) fn new(path: PathBuf, ready: Arc<Notify>) -> Self {
        Self {
            path,
            directory: None,
            watcher: None,
            failed: Arc::new(AtomicBool::new(false)),
            ready,
        }
    }
    /// Watch an existing ancestor if the state directory has not been created
    /// yet. On its creation/removal, rebind before reading the latest state.
    pub(super) fn refresh(&mut self) -> bool {
        let directory = self
            .path
            .ancestors()
            .skip(1)
            .find(|p| p.is_dir())
            .map(Path::to_path_buf);
        if self.watcher.is_some()
            && self.directory == directory
            && !self.failed.load(Ordering::Relaxed)
        {
            return true;
        }
        if let Some(task) = self.watcher.take() {
            task.abort();
        }
        self.directory = directory.clone();
        self.failed.store(false, Ordering::Relaxed);
        let path = self.path.clone();
        let ready = self.ready.clone();
        let failed = self.failed.clone();
        let Some(directory) = directory else {
            return false;
        };
        let Ok(mut watcher) = crate::watch::dir::DirWatch::new() else {
            return false;
        };
        if watcher.watch(&directory).is_err() {
            return false;
        }
        self.watcher = Some(tokio::spawn(async move {
            // Rebind after each relevant event, including invalidated watches.
            // Notify coalesces bursts until the worker reads the latest state.
            let _ = watcher.changed(|changed| path.starts_with(changed)).await;
            failed.store(true, Ordering::Relaxed);
            ready.notify_one();
        }));
        true
    }
}

impl Drop for StateWatch {
    fn drop(&mut self) {
        if let Some(task) = self.watcher.take() {
            task.abort();
        }
    }
}

async fn wall_deadline(at: i64) -> io::Result<()> {
    crate::watch::timer::wall_deadline(Duration::from_secs(at.max(1) as u64)).await
}

pub(super) async fn wait(ready: &Notify, at: Option<i64>) {
    tokio::select! {
        _ = ready.notified() => {},
        result = async {
            match at { Some(at) => wall_deadline(at).await, None => std::future::pending().await }
        } => {
            if result.is_err() {
                // Keep local choices responsive even on a broken/unsupported timer.
                tokio::select! {
                    _ = ready.notified() => {},
                    _ = tokio::time::sleep(Duration::from_secs(ERROR_BACKOFF as u64)) => {},
                }
            }
        },
    }
}

pub(super) fn next(path: &Path, activity: bool, warmup: Duration, watch_ok: bool) -> Option<i64> {
    let now = Utc::now().timestamp();
    let due = super::load(path)
        .ok()
        .and_then(|state| deadline(&state, activity, warmup, now));
    // If cycle couldn't acquire its lock/save state, avoid a past-deadline spin.
    let due = due.map(|at| {
        if at <= now {
            now.saturating_add(ERROR_BACKOFF)
        } else {
            at
        }
    });
    if watch_ok {
        due
    } else {
        Some(
            due.unwrap_or(i64::MAX)
                .min(now.saturating_add(ERROR_BACKOFF)),
        )
    }
}

#[cfg(test)]
#[path = "scheduling_tests.rs"]
mod tests;
