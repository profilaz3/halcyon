//! Explicitly enabled, in-session arrivals in Pictures/Screenshots.
//! No scan, screen access, recursive watches, history or automatic copying.
use super::transfers::{FileState, Outcome, Update};
use cosmic::iced::futures::{SinkExt, channel::mpsc::Sender};
use notify::{
    EventKind, RecursiveMode, Watcher,
    event::{AccessKind, AccessMode, ModifyKind, RenameMode},
};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub(super) fn subscription() -> cosmic::iced::Subscription<Update> {
    if crate::tools::preview() {
        return cosmic::iced::Subscription::none();
    }
    cosmic::iced::Subscription::run_with("island-screenshots", |_| {
        cosmic::iced::stream::channel(8, async |out| {
            let pictures = dirs::picture_dir()
                .filter(|p| p.is_absolute() && Some(p) != dirs::home_dir().as_ref())
                .or_else(|| dirs::home_dir().map(|h| h.join("Pictures")));
            if let Some(dir) = pictures {
                watch(&dir.join("Screenshots"), out, None).await;
            }
            std::future::pending().await
        })
    })
}
fn dedicated_folder(dir: &Path) -> bool {
    std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir() && !m.is_symlink())
}
fn candidate(dir: &Path, file: &Path) -> bool {
    file.parent() == Some(dir)
        && file.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
            !n.starts_with('.')
                && !n.chars().any(char::is_control)
                && !n.contains(" – Edited")
                && !n.contains(" – Converted")
        })
        && super::shelf::files::picture(file)
}
pub(super) fn key(path: &Path) -> Option<String> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    Some(format!(
        "shot:{}:{}:{}:{}",
        meta.dev(),
        meta.ino(),
        meta.mtime(),
        meta.mtime_nsec()
    ))
}
fn report(dir: &Path, path: PathBuf) -> Option<Update> {
    if !candidate(dir, &path) || !dedicated_folder(dir) {
        return None;
    }
    let meta = std::fs::symlink_metadata(&path).ok()?;
    if !meta.is_file()
        || meta.len() == 0
        || meta.len() > (64 << 20)
        || !super::shelf::files::image_header(&path)
    {
        return None;
    }
    let name = path.file_name()?.to_str()?.to_owned();
    Some(Update {
        key: key(&path)?,
        app: "Screenshot".into(),
        outcome: Some(Outcome::Completed),
        owners: vec![("Screenshot".into(), "com.system76.CosmicScreenshot".into())],
        file: Some(FileState {
            name,
            bytes: meta.len(),
            rate: None,
            paused: false,
            path,
        }),
        ..Default::default()
    })
}

async fn watch(
    dir: &Path,
    mut out: Sender<Update>,
    ready: Option<tokio::sync::oneshot::Sender<()>>,
) {
    let Some(parent) = dir.parent() else {
        return;
    };
    let (send, mut rx) = tokio::sync::mpsc::channel::<PathBuf>(32);
    let watched = dir.to_owned();
    let mut creating = std::collections::VecDeque::new();
    let Ok(mut watcher) =
        notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            let Ok(event) = event else {
                return;
            };
            let Some(path) = event.paths.last() else {
                return;
            };
            let arrived = matches!(
                event.kind,
                EventKind::Modify(ModifyKind::Name(RenameMode::To | RenameMode::Both))
            );
            if path == &watched {
                if arrived || matches!(event.kind, EventKind::Create(_)) {
                    let _ = send.try_send(path.clone());
                }
                return;
            }
            if !candidate(&watched, path) {
                return;
            }
            // Linux reports Create before the writer has finished. Only
            // accept CLOSE_WRITE for a file first created during this watch.
            match event.kind {
                EventKind::Create(_) => {
                    if creating.len() >= 32 {
                        creating.pop_front();
                    }
                    creating.push_back(path.clone());
                }
                EventKind::Access(AccessKind::Close(AccessMode::Write))
                    if creating.contains(path) =>
                {
                    creating.retain(|p| p != path);
                    let _ = send.try_send(path.clone());
                }
                _ if arrived => {
                    let _ = send.try_send(path.clone());
                }
                EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(RenameMode::From)) => {
                    creating.retain(|p| p != path);
                }
                _ => {}
            }
        })
    else {
        return;
    };
    if watcher.watch(parent, RecursiveMode::NonRecursive).is_err() {
        return;
    }
    if dedicated_folder(dir) {
        let _ = watcher.watch(dir, RecursiveMode::NonRecursive);
    }
    if let Some(ready) = ready {
        let _ = ready.send(());
    }
    while let Some(path) = rx.recv().await {
        if path == dir {
            if dedicated_folder(dir) {
                let _ = watcher.watch(dir, RecursiveMode::NonRecursive);
            }
            continue;
        }
        // Coalesce duplicate events within one batch.
        tokio::time::sleep(Duration::from_millis(120)).await;
        let mut files = vec![path];
        for _ in 0..31 {
            let Ok(next) = rx.try_recv() else { break };
            if next == dir {
                if dedicated_folder(dir) {
                    let _ = watcher.watch(dir, RecursiveMode::NonRecursive);
                }
            } else if !files.contains(&next) {
                files.push(next);
            }
        }
        for path in files {
            if let Some(update) = report(dir, path)
                && out.send(update).await.is_err()
            {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmic::iced::futures::{StreamExt, channel::mpsc};
    #[tokio::test]
    async fn screenshot_watch_only_reports_new_local_pictures() {
        let root =
            std::env::temp_dir().join(format!("halcyon-pictures-{:x}", getrandom::u64().unwrap()));
        let folder = root.join("Screenshots");
        std::fs::create_dir_all(folder.join("unrelated")).unwrap();
        std::fs::write(folder.join("old.png"), b"old").unwrap();
        let (send, mut events) = mpsc::channel(8);
        let (ready, wait) = tokio::sync::oneshot::channel();
        let dir = folder.clone();
        let reader = tokio::spawn(async move { watch(&dir, send, Some(ready)).await });
        tokio::time::timeout(Duration::from_secs(2), wait)
            .await
            .unwrap()
            .unwrap();
        for name in [
            "other.txt",
            "unrelated/deep.png",
            "old.png",
            ".hidden.png",
            "Screenshot – Edited.png",
        ] {
            std::fs::write(folder.join(name), b"test").unwrap();
        }
        std::os::unix::fs::symlink("old.png", folder.join("alias.png")).unwrap();
        let img = image::RgbaImage::new(8, 6);
        img.save(folder.join("Screenshot – Edited.png")).unwrap();
        img.save(folder.join("Screenshot – Converted.png")).unwrap();
        img.save(folder.join("old.png")).unwrap();
        std::fs::write(folder.join("Bad.png"), b"not a valid image").unwrap();
        let path = folder.join("Screenshot 1.png");
        let mut writer = std::fs::File::create(&path).unwrap();
        img.write_to(&mut writer, image::ImageFormat::Png).unwrap();
        assert!(
            tokio::time::timeout(Duration::from_millis(350), events.next())
                .await
                .is_err()
        );
        drop(writer);
        let got = tokio::time::timeout(Duration::from_secs(3), events.next())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(got.file.unwrap().path, path);
        assert_eq!(got.outcome, Some(Outcome::Completed));
        let temp = folder.join(".staging.png");
        let final_path = folder.join("Screenshot 2.png");
        img.save(&temp).unwrap();
        std::fs::rename(temp, &final_path).unwrap();
        let renamed = tokio::time::timeout(Duration::from_secs(3), events.next())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(renamed.file.unwrap().path, final_path);
        assert!(
            tokio::time::timeout(Duration::from_millis(580), events.next())
                .await
                .is_err()
        );
        reader.abort();
        let _ = reader.await;
        std::fs::remove_dir_all(root).unwrap();
    }
}
