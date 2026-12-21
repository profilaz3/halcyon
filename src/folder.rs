//! One non-recursive directory watcher shared by every view of the Folder widget.
use crate::watch::dir::DirWatch;
use cosmic::iced::{Subscription, futures::SinkExt};
use cosmic::widget::image::Handle;
use serde::{Deserialize, Serialize};
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub enabled: bool,
    pub path: Option<PathBuf>,
    pub show_hidden: bool,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub path: PathBuf,
    pub directory: bool,
    pub thumbnail: Option<Handle>,
    modified: SystemTime,
    bytes: u64,
}
#[derive(Clone, Debug, Default)]
pub struct Listing {
    pub source: PathBuf,
    pub entries: Vec<Entry>,
    pub count: usize,
    pub show_hidden: bool,
    pub problem: Option<String>,
}
pub fn sample() -> Listing {
    let source = PathBuf::from("/Sample/Studio");
    let entries = [
        "Sketches",
        "Field notes.pdf",
        "Cover study.png",
        "Project outline.md",
        "References",
        "Meeting notes.txt",
    ]
    .into_iter()
    .enumerate()
    .map(|(i, s)| Entry {
        path: source.join(s),
        directory: i == 0 || i == 4,
        thumbnail: None,
        modified: SystemTime::UNIX_EPOCH,
        bytes: 0,
    })
    .collect();
    Listing {
        source,
        entries,
        count: 6,
        show_hidden: false,
        problem: None,
    }
}
pub fn layout(size: [f32; 2]) -> (usize, usize) {
    let columns = if size[0] >= 420. {
        ((size[0] - 28.) / 124.).floor().clamp(2., 5.) as usize
    } else {
        1
    };
    let row_height = if columns == 1 { 36. } else { 86. };
    (
        columns,
        ((size[1] - 64.) / row_height).floor().clamp(0., 6.) as usize,
    )
}
/// The most entries the full reading lists, newest first.
pub const READING_LIMIT: usize = 500;

/// Every entry of `path`, newest first, up to `READING_LIMIT`, without
/// thumbnails: what the full reading lists.
pub async fn read_all(path: PathBuf, hidden: bool) -> Listing {
    let fallback = path.clone();
    tokio::task::spawn_blocking(move || {
        scan(
            &path,
            hidden,
            READING_LIMIT,
            &std::sync::atomic::AtomicBool::new(false),
        )
    })
    .await
    .unwrap_or_else(|_| Listing {
        source: fallback,
        show_hidden: hidden,
        problem: Some("This folder is unavailable.".into()),
        ..Default::default()
    })
}

/// When `entry` changed, for the reading's list.
pub fn modified(entry: &Entry) -> SystemTime {
    entry.modified
}
/// How big a file `entry` is, in bytes.
pub fn bytes(entry: &Entry) -> u64 {
    entry.bytes
}

fn scan(
    path: &Path,
    hidden: bool,
    limit: usize,
    cancelled: &std::sync::atomic::AtomicBool,
) -> Listing {
    let mut listing = Listing {
        source: path.to_owned(),
        show_hidden: hidden,
        ..Default::default()
    };
    let dir = match std::fs::read_dir(path) {
        Ok(dir) => dir,
        Err(e) => {
            listing.problem = Some(
                match e.kind() {
                    std::io::ErrorKind::PermissionDenied => {
                        "Permission denied. Choose another folder or allow access."
                    }
                    std::io::ErrorKind::NotFound => "This folder has moved or was removed.",
                    _ => "This folder is unavailable.",
                }
                .into(),
            );
            return listing;
        }
    };
    let mut recent = BinaryHeap::new();
    for item in dir.flatten() {
        if cancelled.load(std::sync::atomic::Ordering::Relaxed) {
            break;
        }
        if !hidden && item.file_name().as_encoded_bytes().starts_with(b".") {
            continue;
        }
        let Ok(meta) = std::fs::symlink_metadata(item.path()) else {
            continue;
        };
        if !meta.is_file() && !meta.is_dir() {
            continue;
        }
        listing.count += 1;
        recent.push(Reverse((
            meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            item.path(),
            meta.is_dir(),
            meta.len(),
        )));
        if recent.len() > limit {
            recent.pop();
        }
    }
    listing.entries = recent
        .into_sorted_vec()
        .into_iter()
        .map(|Reverse((modified, path, directory, bytes))| Entry {
            path,
            directory,
            bytes,
            modified,
            thumbnail: None,
        })
        .collect();
    listing
}
type Cache = HashMap<(PathBuf, SystemTime, u64), Handle>;
fn thumbnails(listing: &mut Listing, cache: &mut Cache, cancelled: &std::sync::atomic::AtomicBool) {
    let mut visible = Cache::new();
    for e in &mut listing.entries {
        if cancelled.load(std::sync::atomic::Ordering::Relaxed) {
            break;
        }
        if e.directory || e.bytes > 8 * 1024 * 1024 {
            continue;
        }
        let ext = e
            .path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") {
            continue;
        }
        let key = (e.path.clone(), e.modified, e.bytes);
        let image = cache.remove(&key).or_else(|| {
            let mut reader = image::ImageReader::open(&e.path)
                .ok()?
                .with_guessed_format()
                .ok()?;
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(4096);
            limits.max_image_height = Some(4096);
            limits.max_alloc = Some(32 * 1024 * 1024);
            reader.limits(limits);
            let rgba = reader.decode().ok()?.thumbnail(144, 80).to_rgba8();
            Some(Handle::from_rgba(
                rgba.width(),
                rgba.height(),
                rgba.into_raw(),
            ))
        });
        if let Some(h) = image {
            e.thumbnail = Some(h.clone());
            visible.insert(key, h);
        }
    }
    *cache = visible;
}

#[derive(Default)]
struct Lease(std::sync::Arc<std::sync::atomic::AtomicBool>);
impl Drop for Lease {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

pub fn subscription(path: PathBuf, hidden: bool, size: [f32; 2]) -> Subscription<Listing> {
    let (cols, rows) = layout(size);
    Subscription::run_with((path, hidden, cols, rows), |(path, hidden, cols, rows)| {
        listings(path.clone(), *hidden, *cols, *rows)
    })
}

// Listen before scanning. A replaced or moved directory can come back at the
// same name while the old inode still exists. Re-arm both paths on each pass.
// The kernel ignores reads, including our own thumbnail decodes and opens in
// the parent (often the entire home folder).
struct Changes {
    events: DirWatch,
    watching_folder: bool,
}

impl Changes {
    fn new(path: &Path) -> Option<Self> {
        let mut events = DirWatch::new().ok()?;
        let parent = path.parent().is_some_and(|p| events.watch(p).is_ok());
        let watching_folder = events.watch(path).is_ok();
        (parent || watching_folder).then_some(Self {
            events,
            watching_folder,
        })
    }

    async fn wait(this: Option<Self>, path: &Path, hidden: bool) {
        let retry = Duration::from_secs(30);
        let Some(mut this) = this else {
            tokio::time::sleep(retry).await;
            return;
        };
        let changed = this.events.changed(|entry| {
            entry == path
                || (entry.parent() == Some(path)
                    && (hidden
                        || entry
                            .file_name()
                            .is_some_and(|n| !n.as_encoded_bytes().starts_with(b"."))))
        });
        // A parent alone can report re-creation but cannot see changes inside
        // an inaccessible child. Try to attach to the child again later.
        let result = if this.watching_folder {
            changed.await
        } else {
            let Ok(result) = tokio::time::timeout(retry, changed).await else {
                return;
            };
            result
        };
        drop(this);
        // Fold bursts into one scan. A failed watch must not spin.
        tokio::time::sleep(if result.is_ok() {
            Duration::from_millis(160)
        } else {
            retry
        })
        .await;
    }
}

fn listings(
    path: PathBuf,
    hidden: bool,
    cols: usize,
    rows: usize,
) -> impl cosmic::iced::futures::Stream<Item = Listing> {
    cosmic::iced::stream::channel(1, async move |mut output| {
        let lease = Lease::default();
        let mut cache = Cache::new();
        loop {
            let changes = Changes::new(&path);
            let target = path.clone();
            let cancelled = lease.0.clone();
            let Ok(mut listing) =
                tokio::task::spawn_blocking(move || scan(&target, hidden, cols * rows, &cancelled))
                    .await
            else {
                break;
            };
            for entry in &mut listing.entries {
                entry.thumbnail = cache
                    .get(&(entry.path.clone(), entry.modified, entry.bytes))
                    .cloned();
            }
            let cached = listing
                .entries
                .iter()
                .filter(|e| e.thumbnail.is_some())
                .count();
            if output.send(listing.clone()).await.is_err() {
                break;
            }
            if cols > 1 && !listing.entries.is_empty() {
                let cancelled = lease.0.clone();
                let Ok((updated, next)) = tokio::task::spawn_blocking(move || {
                    thumbnails(&mut listing, &mut cache, &cancelled);
                    (listing, cache)
                })
                .await
                else {
                    break;
                };
                cache = next;
                if cache.len() > cached && output.send(updated).await.is_err() {
                    break;
                }
            } else {
                cache.clear();
            }
            Changes::wait(changes, &path, hidden).await;
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmic::iced::futures::StreamExt;

    async fn next_listing(
        s: &mut (impl cosmic::iced::futures::Stream<Item = Listing> + Unpin),
    ) -> Listing {
        tokio::time::timeout(Duration::from_secs(3), s.next())
            .await
            .expect("expected a directory change")
            .expect("watch ended early")
    }

    #[tokio::test]
    async fn reads_and_hidden_writes_are_quiet_but_moving_and_reconnecting_recovers() {
        let root =
            std::env::temp_dir().join(format!("halcyon-folder-watch-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("Documents");
        let sibling = root.join("Not in Documents");
        std::fs::create_dir(&path).unwrap();
        std::fs::write(&sibling, b"hello").unwrap();
        std::fs::write(path.join("One"), b"1").unwrap();
        let mut stream = std::pin::pin!(listings(path.clone(), false, 1, 5));
        let quiet = Duration::from_millis(350);
        assert_eq!(next_listing(&mut stream).await.count, 1);
        for _ in 0..12 {
            std::fs::read(&sibling).unwrap();
            std::fs::read(path.join("One")).unwrap();
            std::fs::write(path.join(".work"), b"23").unwrap();
        }
        assert!(tokio::time::timeout(quiet, stream.next()).await.is_err());
        std::fs::rename(path.join(".work"), path.join("Two")).unwrap();
        assert_eq!(next_listing(&mut stream).await.count, 2);
        std::fs::rename(&path, root.join("Old")).unwrap();
        assert!(next_listing(&mut stream).await.problem.is_some());
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("New"), b"1").unwrap();
        let listing = next_listing(&mut stream).await;
        assert_eq!(listing.entries[0].path, path.join("New"));
        std::fs::write(root.join("Old/One"), b"no longer watched").unwrap();
        assert!(tokio::time::timeout(quiet, stream.next()).await.is_err());
        std::fs::write(path.join("New"), b"changed").unwrap();
        assert_eq!(next_listing(&mut stream).await.entries[0].bytes, 7);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn shown_dotfiles_still_update_and_cached_thumbnails_publish_once() {
        let path =
            std::env::temp_dir().join(format!("halcyon-folder-shown-{}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        let mut stream = std::pin::pin!(listings(path.clone(), true, 3, 2));
        assert_eq!(next_listing(&mut stream).await.count, 0);
        image::RgbaImage::new(2, 2)
            .save(path.join(".art.png"))
            .unwrap();
        let initial = next_listing(&mut stream).await;
        assert!(initial.entries[0].thumbnail.is_none());
        let loaded = next_listing(&mut stream).await;
        assert!(loaded.entries[0].thumbnail.is_some());
        std::fs::write(path.join("file.txt"), b"another").unwrap();
        let updated = next_listing(&mut stream).await;
        assert_eq!(updated.count, 2);
        assert!(updated.entries.iter().any(|e| e.thumbnail.is_some()));
        assert!(
            tokio::time::timeout(Duration::from_millis(350), stream.next())
                .await
                .is_err()
        );
        std::fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn folder_keeps_recent_visible_files_and_releases_removed_sources() {
        let root = std::env::temp_dir().join(format!("halcyon-folder-test-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let large = std::env::var_os("HALCYON_CUSTOMIZATION_EVIDENCE").is_some();
        let n = if large { 10_000 } else { 60 };
        for i in 0..n {
            std::fs::write(root.join(format!("Document {i:05}.txt")), []).unwrap();
        }
        std::fs::write(root.join(".private"), []).unwrap();
        let now = std::time::Instant::now();
        let listing = scan(&root, false, 6, &false.into());
        eprintln!(
            "Folder scan: {} entries, {} ms, {} retained",
            listing.count,
            now.elapsed().as_millis(),
            listing.entries.len()
        );
        assert_eq!((listing.count, listing.entries.len()), (n, 6));
        assert!(
            listing
                .entries
                .windows(2)
                .all(|w| w[0].modified >= w[1].modified)
        );
        assert_eq!(scan(&root, true, 6, &false.into()).count, n + 1);
        std::fs::rename(root.join("Document 00000.txt"), root.join("Renamed.txt")).unwrap();
        assert_eq!(scan(&root, false, 6, &false.into()).count, n);
        std::fs::remove_dir_all(&root).unwrap();
        assert!(scan(&root, false, 6, &false.into()).problem.is_some());
        assert!(
            crate::desktop::store::widget::FIELDS
                .iter()
                .all(|v| v.pointer != "/folder/path")
        );
    }
    #[test]
    fn wide_folder_thumbnails_stay_inside_the_preview_above_the_filename() {
        let mut listing = sample();
        let mut config = crate::config::Config::default();
        config.folder.path = Some(listing.source.clone());
        let size = [520., 265.];
        let mut ui = crate::native_test::Native::new(cosmic::iced::Size::new(size[0], size[1]));
        for (width, height) in [(144, 80), (40, 120)] {
            listing.entries[2].thumbnail = Some(Handle::from_rgba(
                width,
                height,
                [253, 1, 249, 255].repeat((width * height) as usize),
            ));
            let card = crate::tools::cards::folder(&listing, &config, size, |_| Some(()), None);
            let pixels = ui.render(card, &cosmic::Theme::dark());
            let thumbnail_height = pixels
                .chunks_exact(520 * 4)
                .filter(|row| {
                    row.chunks_exact(4)
                        .any(|p| p[0] > 240 && p[1] < 16 && p[2] > 240)
                })
                .count();
            assert!(
                (1..=48).contains(&thumbnail_height),
                "{width}×{height}: {thumbnail_height} rows"
            );
        }
    }

    #[test]
    fn folder_native_compact_and_wide_fit_whole_entries() {
        if std::env::var_os("HALCYON_CUSTOMIZATION_EVIDENCE").is_none() {
            return;
        }
        let mut listing = sample();
        let mut config = crate::config::Config::default();
        config.folder.path = Some(listing.source.clone());
        let rgba = image::load_from_memory(include_bytes!("../assets/looks/evening-wallpaper.jpg"))
            .unwrap()
            .thumbnail(144, 80)
            .into_rgba8();
        listing.entries[2].thumbnail = Some(Handle::from_rgba(
            rgba.width(),
            rgba.height(),
            rgba.into_raw(),
        ));
        for (size, name) in [
            ([310., 214.], "folder-compact"),
            ([520., 265.], "folder-wide"),
        ] {
            let mut ui = crate::native_test::Native::new(cosmic::iced::Size::new(size[0], size[1]));
            let face = || crate::tools::cards::folder(&listing, &config, size, |_| Some(()), None);
            assert!(ui.scrollables(face()).is_empty());
            ui.capture(face(), &cosmic::Theme::dark(), name);
        }
    }
}
