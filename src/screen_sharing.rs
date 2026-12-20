//! Manual, session-only masking. Changing modes never edits a saved Look,
//! widget list, permission, notification policy or history entry.
use crate::watch::dir::DirWatch;
use std::fs::OpenOptions;
use std::io;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

mod session;
pub use session::{active, subscription};

pub const COMMAND: &str = "halcyon --toggle screen-sharing";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Refresh,
    Set(bool),
    Toggle,
}

#[derive(Debug, Clone, Copy)]
pub struct Mode {
    pub enabled: bool,
    pub error: bool,
}

impl Mode {
    pub fn current() -> Self {
        Self {
            enabled: active(),
            error: false,
        }
    }

    /// The UI does not have to wait for its own watch event. An explicit
    /// exit always means off even if a second display just did the same.
    pub fn update(&mut self, action: Action) -> bool {
        let before = self.enabled;
        let result = match action {
            Action::Refresh => Ok(active()),
            Action::Set(on) => marker().and_then(|path| try_change_at(&path, Some(on))),
            Action::Toggle => marker().and_then(|path| try_change_at(&path, None)),
        };
        self.error = result.is_err();
        self.enabled = result.unwrap_or_else(|_| before || active());
        before != self.enabled
    }
}

fn lock_file(path: &Path) -> io::Result<std::fs::File> {
    session::prepare(path)?;
    // Serialize simultaneous shortcuts and button presses across processes.
    // Lock a stable sibling: the marker itself disappears on exit.
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .mode(0o600)
        .open(path.with_file_name("screen-sharing.lock"))
}

// A shortcut invocation can wait for a concurrent toggle to finish. A
// window must keep responding even if the other process was suspended.
fn change_at(path: &Path, requested: Option<bool>) -> io::Result<bool> {
    let lock = lock_file(path)?;
    lock.lock()?;
    update_marker(path, requested)
}

fn try_change_at(path: &Path, requested: Option<bool>) -> io::Result<bool> {
    let lock = lock_file(path)?;
    lock.try_lock()?;
    update_marker(path, requested)
}

fn update_marker(path: &Path, requested: Option<bool>) -> io::Result<bool> {
    let current = session::read(path)?;
    let next = requested.unwrap_or(!current);
    if next != current {
        if next {
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(path)?;
        } else {
            std::fs::remove_file(path)?;
        }
    }
    Ok(next)
}

fn marker() -> io::Result<std::path::PathBuf> {
    session::path()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "No session runtime directory"))
}

pub fn set(enabled: bool) -> io::Result<bool> {
    change_at(&marker()?, Some(enabled))
}

pub fn command(argument: Option<&str>) -> i32 {
    let result = match argument {
        Some("on") => set(true),
        Some("off") => set(false),
        Some("toggle") => marker().and_then(|path| change_at(&path, None)),
        Some("status") => marker().and_then(|path| session::read(&path)),
        _ => {
            eprintln!("Use halcyon --screen-sharing on, off, or status.");
            return 2;
        }
    };
    match result {
        Ok(enabled) => {
            println!(
                "Halcyon screen sharing mode is {}",
                if enabled { "on" } else { "off" }
            );
            0
        }
        Err(error) => {
            eprintln!("Could not access Halcyon screen sharing mode: {error}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmic::iced::futures::StreamExt;
    use std::os::unix::fs::MetadataExt;
    use std::time::Duration;

    #[tokio::test]
    async fn one_marker_handles_startup_concurrent_shortcuts_and_a_live_watcher() {
        let folder = std::env::temp_dir().join(format!("halcyon-share-{}", std::process::id()));
        let path = folder.join("halcyon/screen-sharing");
        assert!(!session::read(&path).unwrap());
        assert!(change_at(&path, Some(true)).unwrap());
        assert!(change_at(&path, Some(true)).unwrap());
        let meta = path.metadata().unwrap();
        assert_eq!(meta.len(), 0);
        assert_eq!(meta.mode() & 0o777, 0o600);
        let busy = lock_file(&path).unwrap();
        busy.lock().unwrap();
        assert_eq!(
            try_change_at(&path, None).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        assert!(session::read(&path).unwrap());
        drop(busy);
        let mut changes = std::pin::pin!(session::changes(path.clone()));
        let limit = Duration::from_secs(2);
        assert!(
            tokio::time::timeout(limit, changes.next())
                .await
                .unwrap()
                .is_some()
        );
        for expected in [false, true, false] {
            assert_eq!(change_at(&path, None).unwrap(), expected);
            assert!(
                tokio::time::timeout(limit, changes.next())
                    .await
                    .unwrap()
                    .is_some()
            );
            assert_eq!(session::read(&path).unwrap(), expected);
        }
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| change_at(&path, None).unwrap());
            }
        });
        assert!(!session::read(&path).unwrap());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
