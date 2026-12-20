//! Common to the widgets, Settings, Activity Island and the dock companion.
//! The empty session marker is the entire protocol. A queued event is only a
//! wakeup: each UI reads the current state before committing a change.
use super::DirWatch;
use cosmic::iced::{Subscription, futures::SinkExt, stream};
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub(super) fn path() -> Option<PathBuf> {
    // Isolated layouts and tests must never meet a real session.
    let dir = match std::env::var_os("DESKTOP_CARDS_CONFIG") {
        Some(config) => Path::new(&config).parent()?.to_path_buf(),
        None => {
            let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
            if !runtime.is_absolute() {
                return None;
            }
            runtime.join("halcyon")
        }
    };
    Some(dir.join("screen-sharing"))
}

pub(super) fn prepare(path: &Path) -> io::Result<()> {
    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(parent)
}

pub(super) fn read(path: &Path) -> io::Result<bool> {
    // Never follow a link, open a pipe, or read anything from this file.
    match path.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

pub fn active() -> bool {
    // An unreadable runtime directory must not reveal a protected window.
    path().is_some_and(|path| read(&path).unwrap_or(true))
}

pub fn subscription() -> Subscription<()> {
    match path() {
        Some(path) => Subscription::run_with(path, |path| changes(path.clone())),
        None => Subscription::none(),
    }
}

fn watch(path: &Path) -> Option<DirWatch> {
    prepare(path).ok()?;
    let mut watch = DirWatch::new().ok()?;
    watch.watch(path.parent()?).ok()?;
    Some(watch)
}

pub(super) fn changes(path: PathBuf) -> impl cosmic::iced::futures::Stream<Item = ()> {
    stream::channel(1, async move |mut output| {
        let mut previous = None;
        loop {
            // Arm before reading to cover a shortcut during process startup.
            // No debounce: activating the mode must immediately mask the UI.
            let mut events = watch(&path);
            let current = read(&path).unwrap_or(true);
            if previous != Some(current) {
                previous = Some(current);
                if output.send(()).await.is_err() {
                    break;
                }
            }
            if let Some(watcher) = &mut events {
                let result =
                    tokio::time::timeout(Duration::from_secs(30), watcher.changed(|p| p == path))
                        .await;
                if !matches!(result, Ok(Err(_))) {
                    continue;
                }
            }
            // Keep the same protection when the inotify quota is exhausted.
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    })
}
