//! Capacity is cheap. Walking a directory tree is explicit, bounded and
//! cancellable, and only produces locations to inspect in the file manager.
use std::{
    collections::HashSet,
    ffi::CString,
    fs,
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct Preferences {
    pub enabled: bool,
    pub show_used: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            enabled: false,
            show_used: true,
        }
    }
}

#[derive(Clone)]
pub struct Volume {
    pub name: String,
    pub root: PathBuf,
    pub total: u64,
    pub free: u64,
}
impl Volume {
    pub fn used(&self) -> f32 {
        1. - (self.free as f64 / self.total.max(1) as f64) as f32
    }
}

#[derive(Clone)]
pub struct FolderSize {
    pub path: PathBuf,
    pub bytes: u64,
}

#[derive(Clone, Default)]
pub struct Scan {
    pub top: Vec<FolderSize>,
    pub partial: bool,
    pub visited: usize,
}

fn mount_name(name: &str) -> PathBuf {
    PathBuf::from(
        name.replace("\\040", " ")
            .replace("\\011", "\t")
            .replace("\\134", "\\"),
    )
}

fn mounts(text: &str) -> impl Iterator<Item = (PathBuf, bool)> + '_ {
    text.lines().filter_map(|line| {
        let (fields, details) = line.split_once(" - ")?;
        let path = mount_name(fields.split_whitespace().nth(4)?);
        let mut fields = details.split_whitespace();
        let kind = fields.next()?;
        let src = fields.next()?;
        let local = (src.starts_with("/dev/") && !src.starts_with("/dev/loop"))
            || matches!(kind, "zfs" | "bcachefs");
        Some((path, local))
    })
}

fn capacity(path: &Path, label: &str) -> Option<Volume> {
    let c_path = CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut stats = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: the path is a live NUL-terminated string. Successful statvfs
    // initialises all fields in the supplied structure.
    if unsafe { libc::statvfs(c_path.as_ptr(), stats.as_mut_ptr()) } != 0 {
        return None;
    }
    let stats = unsafe { stats.assume_init() };
    let unit = stats.f_frsize as u64;
    let free = (stats.f_bavail as u64).saturating_mul(unit);
    let used = (stats.f_blocks.saturating_sub(stats.f_bfree) as u64).saturating_mul(unit);
    let total = used.saturating_add(free);
    (total > 0).then(|| Volume {
        name: label.into(),
        root: path.to_owned(),
        total,
        free,
    })
}

pub fn volumes() -> Vec<Volume> {
    let mut disks = Vec::new();
    let mut seen = HashSet::new();
    let text = fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
    for path in std::iter::once(PathBuf::from("/"))
        .chain(mounts(&text).filter_map(|(path, local)| local.then_some(path)))
    {
        if path.starts_with("/boot")
            || path.starts_with("/snap")
            || path.starts_with("/var/lib/containers")
        {
            continue;
        }
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if seen.contains(&meta.dev()) {
            continue;
        }
        let name = match path.to_str() {
            Some("/") => "System disk",
            Some("/home") => "Home",
            _ => path.file_name().and_then(|s| s.to_str()).unwrap_or("Drive"),
        };
        if let Some(volume) = capacity(&path, name) {
            seen.insert(meta.dev());
            disks.push(volume);
        }
        if disks.len() >= 16 {
            break;
        }
    }
    disks
}

pub fn scan_home(cancel: impl Fn() -> bool) -> Result<Scan, &'static str> {
    let home = dirs::home_dir().ok_or("Home folder unavailable")?;
    let text =
        fs::read_to_string("/proc/self/mountinfo").map_err(|_| "Could not check mounted disks")?;
    let skip = mounts(&text).map(|(path, _)| path).collect::<HashSet<_>>();
    let start = Instant::now();
    scan(&home, &skip, || {
        cancel() || start.elapsed() > Duration::from_secs(12)
    })
}

fn scan(
    home: &Path,
    skip: &HashSet<PathBuf>,
    stop: impl Fn() -> bool,
) -> Result<Scan, &'static str> {
    let device = fs::metadata(home)
        .map_err(|_| "Home folder unavailable")?
        .dev();
    let mut report = Scan::default();
    let mut links = HashSet::new();
    let mut pending = vec![(home.to_owned(), None::<usize>)];
    'walk: while let Some((dir, top)) = pending.pop() {
        let Ok(children) = fs::read_dir(&dir) else {
            if top.is_none() {
                return Err("Can't open the home folder");
            }
            report.partial = true;
            continue;
        };
        for entry in children {
            if report.visited >= 350_000 || stop() {
                report.partial = true;
                break 'walk;
            }
            report.visited += 1;
            let Ok(entry) = entry else {
                report.partial = true;
                continue;
            };
            let path = entry.path();
            if skip.contains(&path) {
                continue;
            }
            // DirEntry::metadata does not follow symbolic links.
            let Ok(meta) = entry.metadata() else {
                report.partial = true;
                continue;
            };
            if meta.dev() != device || meta.is_symlink() {
                continue;
            }
            if meta.is_dir() {
                let index = top.unwrap_or_else(|| {
                    report.top.push(FolderSize {
                        path: path.clone(),
                        bytes: 0,
                    });
                    report.top.len() - 1
                });
                pending.push((path, Some(index)));
            } else if meta.is_file() && (meta.nlink() == 1 || links.insert(meta.ino())) {
                let bytes = meta.blocks().saturating_mul(512);
                if let Some(i) = top {
                    report.top[i].bytes = report.top[i].bytes.saturating_add(bytes);
                }
            }
        }
    }
    report.top.retain(|f| f.bytes > 0);
    report
        .top
        .sort_unstable_by_key(|f| std::cmp::Reverse(f.bytes));
    report.top.truncate(12);
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scan_stays_local_limits_work_and_counts_hardlinks_once() {
        let root = std::env::temp_dir().join(format!("halcyon-folders-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let a = root.join("Photos");
        let b = root.join("Backup");
        fs::create_dir(&a).unwrap();
        fs::create_dir(&b).unwrap();
        fs::write(a.join("x"), [7; 4096]).unwrap();
        fs::write(b.join("other"), [7; 8192]).unwrap();
        fs::hard_link(a.join("x"), a.join("copy")).unwrap();
        std::os::unix::fs::symlink(&root, a.join("loop")).unwrap();
        let report = scan(&root, &[b].into(), || false).unwrap();
        assert_eq!(report.top.len(), 1);
        assert_eq!(
            report.top[0].bytes,
            fs::metadata(a.join("x")).unwrap().blocks() * 512
        );
        assert!(!report.partial);
        assert!(scan(&root, &HashSet::new(), || true).unwrap().partial);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn storage_identifies_local_disks_and_decodes_mount_names() {
        let text = "39 1 8:0 / /run/media/USB\\040Drive rw - exfat /dev/sdb2 rw\n40 1 0:7 / /mnt rw - nfs host:/media rw";
        assert_eq!(
            mounts(text).collect::<Vec<_>>(),
            vec![
                ("/run/media/USB Drive".into(), true),
                ("/mnt".into(), false)
            ]
        );
        assert!(capacity(Path::new("/"), "System").is_some_and(|d| d.used() <= 1.));
    }

    /// The card shows only this name, next to cards such as System monitor.
    #[test]
    fn storage_says_that_the_system_disk_is_a_disk() {
        let volumes = volumes();
        let system = volumes.iter().find(|d| d.root == Path::new("/")).unwrap();
        assert_eq!(system.name, "System disk");
    }
}
