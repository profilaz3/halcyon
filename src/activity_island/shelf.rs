//! The island's file shelf: files, folders and links dropped on the island,
//! kept as references so the originals stay in place.
//! The list lives in `$XDG_RUNTIME_DIR/halcyon/shelf.json`, so it outlives the
//! applet restarting into an update but not the session. Files are looked at
//! only when the shelf is shown or something lands on it: nothing polls.
//!
//! Islands on several monitors share that one list. Every change reads the
//! list, changes it and writes it back under a lock beside it, so islands
//! merge rather than overwrite each other, and each island follows the file
//! for changes made by the others. File checks and writes run on a worker
//! thread, one change at a time, never on the UI thread.
use super::*;
pub(crate) mod floating;
pub(super) mod files;
mod markup;
use cosmic::iced::clipboard::dnd::DndAction;
use cosmic::iced::clipboard::mime::AsMimeTypes;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Items kept at most; the oldest go first.
pub(super) const MAX_ITEMS: usize = 24;
/// What a file manager or browser offers for files and links.
const URI_LIST: &str = "text/uri-list";
/// A stored list larger than this is not ours to read.
const STORE_MAX: u64 = 64 * 1024;
const ROW: f32 = ROW_HEIGHT;
const GAP: f32 = 4.;
/// Rows shown before the list scrolls.
const VISIBLE: usize = 4;
/// The selected item's actions and Clear all, under the rows.
const STRIP: f32 = 32.;
const STRIP_GAP: f32 = 8.;
/// The room the chooser layout gives below the title line.
const ROOM: f32 = HEIGHT - 50.;
/// Thumbnails are drawn at twice their 32 px size.
const THUMB: u32 = 64;
/// Pictures larger than this get the icon, not a thumbnail.
const THUMB_MAX_BYTES: u64 = 40 << 20;
/// The tray glyph, on the pill and in the open island.
pub(super) const ICON: &str = "mail-folder-inbox-symbolic";

/// What an item points at: stored as `{"path": …}` or `{"url": …}`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Target {
    Path(PathBuf),
    Url(String),
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Item {
    pub target: Target,
    pub name: String,
    pub size: Option<u64>,
    pub folder: bool,
    pub modified: Option<SystemTime>,
    identity: Option<(u64, u64)>,
}
impl Item {
    fn new(target: Target) -> Self {
        let name = match &target {
            Target::Path(path) => path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.to_string_lossy().into_owned()),
            Target::Url(url) => link_name(url),
        };
        Self {
            target,
            name,
            size: None,
            folder: false,
            modified: None,
            identity: None,
        }
    }
    /// Reads the file's size and kind. False only once the file is gone:
    /// a file that can't be looked at just now (no permission for a while,
    /// a slow or busy disk) stays, with what was known about it.
    fn stat(&mut self) -> bool {
        let Target::Path(path) = &self.target else {
            return true;
        };
        match std::fs::metadata(path) {
            Ok(meta) => {
                use std::os::unix::fs::MetadataExt;
                self.identity = Some((meta.dev(), meta.ino()));
                self.folder = meta.is_dir();
                self.size = (!self.folder).then_some(meta.len());
                self.modified = meta.modified().ok();
                true
            }
            Err(error) => !gone(&error),
        }
    }
    /// Resolves only against the current Shelf, never as a filesystem path.
    fn selection(&self) -> u64 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut hasher = DefaultHasher::new();
        self.target.hash(&mut hasher);
        self.identity.hash(&mut hasher);
        self.modified.hash(&mut hasher);
        hasher.finish()
    }
    pub fn path(&self) -> Option<&Path> {
        match &self.target {
            Target::Path(path) => Some(path),
            Target::Url(_) => None,
        }
    }
    pub fn uri(&self) -> String {
        match &self.target {
            Target::Path(path) => downloads::file_uri(path),
            Target::Url(url) => url.clone(),
        }
    }
    fn extension(&self) -> String {
        self.path()
            .and_then(|p| p.extension())
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default()
    }
    /// A picture the island can make a thumbnail of.
    fn picture(&self) -> bool {
        !self.folder
            && matches!(self.extension().as_str(), "png" | "jpg" | "jpeg")
            && self.size.is_some_and(|s| s <= THUMB_MAX_BYTES)
    }
    pub fn icon(&self) -> &'static str {
        if matches!(self.target, Target::Url(_)) {
            return "web-browser-symbolic";
        }
        if self.folder {
            return "folder-symbolic";
        }
        match self.extension().as_str() {
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "avif" | "heic" | "tif"
            | "tiff" => "image-x-generic-symbolic",
            "mp3" | "flac" | "ogg" | "oga" | "opus" | "wav" | "m4a" | "aac" => {
                "audio-x-generic-symbolic"
            }
            "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" => "video-x-generic-symbolic",
            "zip" | "tar" | "gz" | "tgz" | "xz" | "zst" | "bz2" | "7z" | "rar" | "deb"
            | "rpm" | "flatpak" => "package-x-generic-symbolic",
            "xls" | "xlsx" | "ods" | "csv" => "x-office-spreadsheet-symbolic",
            "ppt" | "pptx" | "odp" => "x-office-presentation-symbolic",
            "pdf" | "doc" | "docx" | "odt" | "rtf" | "epub" => "x-office-document-symbolic",
            _ => "text-x-generic-symbolic",
        }
    }
    /// The quiet second line: a size, "Folder" or a link's site.
    pub fn detail(&self) -> String {
        match &self.target {
            Target::Url(url) => link_host(url).unwrap_or("Link").to_owned(),
            Target::Path(_) if self.folder => "Folder".into(),
            Target::Path(_) => self.size.map(downloads::bytes_text).unwrap_or_default(),
        }
    }
}
/// Whether a failed look at a file means it is no longer there.
fn gone(error: &std::io::Error) -> bool {
    matches!(
        error.kind(),
        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
    ) || error.raw_os_error() == Some(libc::ENOTDIR)
}
/// A link's site, as people say it.
fn link_host(url: &str) -> Option<&str> {
    let rest = url.split_once("://")?.1;
    let host = rest.split(['/', '?', '#']).next()?;
    let host = host.rsplit('@').next()?;
    let host = host.strip_prefix("www.").unwrap_or(host);
    (!host.is_empty()).then_some(host)
}
/// A link's name: its last path part, else its site.
fn link_name(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let path = rest.split(['?', '#']).next().unwrap_or(rest);
    let last = path
        .trim_end_matches('/')
        .split_once('/')
        .and_then(|(_, p)| p.rsplit('/').next())
        .filter(|s| !s.is_empty())
        .map(percent_decode)
        .and_then(|b| String::from_utf8(b).ok());
    last.or_else(|| link_host(url).map(str::to_owned))
        .unwrap_or_else(|| url.to_owned())
}
fn percent_decode(s: &str) -> Vec<u8> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
        if bytes[i] == b'%'
            && let (Some(hi), Some(lo)) = (
                bytes.get(i + 1).copied().and_then(hex),
                bytes.get(i + 2).copied().and_then(hex),
            )
        {
            out.push(hi << 4 | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    out
}
/// The files and links in a `text/uri-list`: local `file:` URIs as paths,
/// web addresses as links. Comments, other schemes and other hosts are left
/// out, and so are names that are not text.
pub(super) fn parse_uri_list(data: &[u8]) -> Vec<Target> {
    use std::os::unix::ffi::OsStringExt;
    let Ok(text) = std::str::from_utf8(data) else {
        return Vec::new();
    };
    let mut targets = Vec::new();
    for line in text.lines() {
        let line = line.trim_matches(|c: char| c == '\r' || c == '\0' || c.is_whitespace());
        if line.is_empty() || line.starts_with('#') || line.chars().any(char::is_control) {
            continue;
        }
        let target = if let Some(rest) = line.strip_prefix("file://") {
            let (host, path) = match rest.find('/') {
                Some(at) => rest.split_at(at),
                None => continue,
            };
            if !host.is_empty() && host != "localhost" {
                continue;
            }
            let path = PathBuf::from(std::ffi::OsString::from_vec(percent_decode(path)));
            // Stored as JSON text, so the name must be text too.
            if path.to_str().is_none() || !path.is_absolute() {
                continue;
            }
            Target::Path(path)
        } else if (line.starts_with("https://") || line.starts_with("http://"))
            && line.len() <= 2048
        {
            Target::Url(line.to_owned())
        } else {
            continue;
        };
        if !targets.contains(&target) {
            targets.push(target);
        }
    }
    targets
}

/// A phone or tablet paired through KDE Connect or GSConnect and in reach.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub name: String,
    via: Via,
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum Via {
    /// KDE Connect's device id.
    KdeConnect(String),
    /// GSConnect's device object.
    GsConnect(String),
}
const KDECONNECT: &str = "org.kde.kdeconnect";
const GSCONNECT: &str = "org.gnome.Shell.Extensions.GSConnect";
const GSCONNECT_PATH: &str = "/org/gnome/Shell/Extensions/GSConnect";
/// Phones in reach, from whichever of KDE Connect and GSConnect is running.
/// Neither is started for the asking; without them the list is empty.
async fn devices() -> Vec<Device> {
    let ask = async {
        let Ok(bus) = zbus::Connection::session().await else {
            return Vec::new();
        };
        let mut found = Vec::new();
        if running(&bus, KDECONNECT).await {
            found.extend(kdeconnect_devices(&bus).await.unwrap_or_default());
        }
        if running(&bus, GSCONNECT).await {
            found.extend(gsconnect_devices(&bus).await.unwrap_or_default());
        }
        found.sort_by(|a, b| a.name.cmp(&b.name));
        found.truncate(2);
        found
    };
    tokio::time::timeout(Duration::from_secs(3), ask)
        .await
        .unwrap_or_default()
}
async fn running(bus: &zbus::Connection, name: &str) -> bool {
    bus.call_method(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        Some("org.freedesktop.DBus"),
        "NameHasOwner",
        &(name,),
    )
    .await
    .ok()
    .and_then(|r| r.body().deserialize::<bool>().ok())
    .unwrap_or(false)
}
async fn kdeconnect_devices(bus: &zbus::Connection) -> zbus::Result<Vec<Device>> {
    let reply = bus
        .call_method(
            Some(KDECONNECT),
            "/modules/kdeconnect",
            Some("org.kde.kdeconnect.daemon"),
            "deviceNames",
            // Reachable and paired only.
            &(true, true),
        )
        .await?;
    let names: HashMap<String, String> = reply.body().deserialize()?;
    Ok(names
        .into_iter()
        .filter(|(id, name)| valid_id(id) && !name.trim().is_empty())
        .map(|(id, name)| Device {
            name: name.trim().to_owned(),
            via: Via::KdeConnect(id),
        })
        .collect())
}
async fn gsconnect_devices(bus: &zbus::Connection) -> zbus::Result<Vec<Device>> {
    use zbus::zvariant::{OwnedObjectPath, OwnedValue};
    let reply = bus
        .call_method(
            Some(GSCONNECT),
            GSCONNECT_PATH,
            Some("org.freedesktop.DBus.ObjectManager"),
            "GetManagedObjects",
            &(),
        )
        .await?;
    let objects: HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>> =
        reply.body().deserialize()?;
    let mut found = Vec::new();
    for (path, interfaces) in objects {
        let Some(device) = interfaces.get("org.gnome.Shell.Extensions.GSConnect.Device") else {
            continue;
        };
        let flag = |key: &str| {
            device
                .get(key)
                .and_then(|v| bool::try_from(v).ok())
                .unwrap_or(false)
        };
        let name = device
            .get("Name")
            .and_then(|v| <&str>::try_from(v).ok())
            .map(|s| s.trim().to_owned())
            .unwrap_or_default();
        if flag("Connected") && flag("Paired") && !name.is_empty() {
            found.push(Device {
                name,
                via: Via::GsConnect(path.to_string()),
            });
        }
    }
    Ok(found)
}
/// KDE Connect ids become part of an object path.
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}
/// Hands a file or link to the phone's share plugin.
async fn send(device: Device, target: Target, uri: String) -> Result<(), String> {
    let ask = async {
        let bus = zbus::Connection::session().await?;
        match &device.via {
            Via::KdeConnect(id) => {
                bus.call_method(
                    Some(KDECONNECT),
                    format!("/modules/kdeconnect/devices/{id}/share").as_str(),
                    Some("org.kde.kdeconnect.device.share"),
                    "shareUrl",
                    &(uri.as_str(),),
                )
                .await?;
            }
            Via::GsConnect(path) => {
                use zbus::zvariant::Value;
                let (action, parameter) = match target {
                    Target::Path(_) => ("shareFile", Value::from((uri.clone(), false))),
                    Target::Url(_) => ("shareUri", Value::from(uri.clone())),
                };
                bus.call_method(
                    Some(GSCONNECT),
                    path.as_str(),
                    Some("org.gtk.Actions"),
                    "Activate",
                    &(
                        action,
                        vec![parameter],
                        HashMap::<String, Value<'_>>::new(),
                    ),
                )
                .await?;
            }
        }
        zbus::Result::Ok(())
    };
    match tokio::time::timeout(Duration::from_secs(10), ask).await {
        Ok(Ok(())) => Ok(()),
        _ => Err(format!("Could not send it to {}", device.name)),
    }
}

/// Files for the clipboard or a drag: their URIs, as a file manager pastes
/// them, and their paths as text.
#[derive(Clone, Debug)]
pub(super) struct Files {
    uris: Vec<String>,
    text: String,
    /// GNOME's copied-files list, which file managers paste as a copy.
    clipboard: bool,
}
impl Files {
    fn of(item: &Item, clipboard: bool) -> Self {
        let mut files = Self::for_drag(std::slice::from_ref(item));
        files.clipboard = clipboard && item.path().is_some();
        files
    }

    fn for_drag(items: &[Item]) -> Self {
        Self {
            uris: items.iter().map(Item::uri).collect(),
            text: items.iter().map(|item| match &item.target {
                Target::Path(path) => path.to_string_lossy().into_owned(),
                Target::Url(url) => url.clone(),
            }).collect::<Vec<_>>().join("\n"),
            clipboard: false,
        }
    }
}
#[derive(Clone)]
pub struct Picture(std::sync::Arc<Vec<u8>>);
impl AsMimeTypes for Picture {
    fn available(&self) -> Cow<'static, [String]> {
        Cow::Owned(vec!["image/png".into()])
    }
    fn as_bytes(&self, mime: &str) -> Option<Cow<'static, [u8]>> {
        (mime == "image/png").then(|| Cow::Owned((*self.0).clone()))
    }
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Screenshot")
    }
}

impl AsMimeTypes for Files {
    fn available(&self) -> Cow<'static, [String]> {
        let mut mimes = vec![URI_LIST.to_owned()];
        if self.clipboard {
            mimes.push("x-special/gnome-copied-files".to_owned());
        }
        mimes.extend(["text/plain;charset=utf-8".to_owned(), "text/plain".to_owned()]);
        Cow::Owned(mimes)
    }
    fn as_bytes(&self, mime: &str) -> Option<Cow<'static, [u8]>> {
        let list = || self.uris.iter().map(|u| format!("{u}\r\n")).collect::<String>();
        let bytes = match mime {
            URI_LIST => list(),
            "x-special/gnome-copied-files" if self.clipboard => {
                format!("copy\n{}", self.uris.join("\n"))
            }
            "text/plain;charset=utf-8" | "text/plain" => self.text.clone(),
            _ => return None,
        };
        Some(Cow::Owned(bytes.into_bytes()))
    }
}

/// A thumbnail decoded off the update loop: its file, the version it shows
/// and its pixels.
#[derive(Clone)]
pub struct Thumb {
    path: PathBuf,
    modified: Option<SystemTime>,
    rgba: Vec<u8>,
}
impl std::fmt::Debug for Thumb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Thumb").field("path", &self.path).finish()
    }
}
/// A square, centre-cropped thumbnail of a PNG or JPEG.
fn thumbnail(path: &Path) -> Option<Vec<u8>> {
    let mut reader = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(12_000);
    limits.max_image_height = Some(12_000);
    limits.max_alloc = Some(256 << 20);
    reader.limits(limits);
    let picture = reader.decode().ok()?;
    Some(
        picture
            .resize_to_fill(THUMB, THUMB, image::imageops::FilterType::Triangle)
            .into_rgba8()
            .into_raw(),
    )
}

/// COSMIC transfers a drag from the panel to the popup as a leave followed
/// by another enter. Keep the drop target visible throughout that handoff.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Drag {
    #[default]
    Idle,
    Over,
    Crossing,
}

#[derive(Default)]
pub(super) struct Shelf {
    /// Newest first.
    pub items: Vec<Item>,
    /// The open island shows the shelf.
    pub open: bool,
    pub drag: Drag,
    /// The item the actions under the rows are for.
    pub selected: usize,
    pub more: bool,
    sample: bool,
    pub devices: Vec<Device>,
    thumbs: HashMap<PathBuf, (Option<SystemTime>, widget::image::Handle)>,
    /// Where the list is kept; nowhere in tests unless one asks.
    store: Option<PathBuf>,
}
/// A change to the shared list, made on the worker.
#[derive(Debug, Clone)]
pub enum Change {
    Add(Vec<Target>),
    Remove(Target),
    Clear,
    /// Read the list again and drop files that are gone.
    Refresh,
}
/// The list after a change, and how many items the change added or moved.
#[derive(Debug, Clone)]
pub struct Changed {
    pub(super) items: Vec<Item>,
    pub(super) added: usize,
}
/// What the island does once a change is back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum After {
    Nothing,
    /// Display the added items after a drop.
    Grow,
    /// A completed file was sent here from this job.
    Transfer(transfers::Target, bool),
    /// Fetch thumbnails and phones for the list, if it is shown.
    Look,
}
#[derive(Serialize, Deserialize, Default)]
struct Stored {
    #[serde(default)]
    items: Vec<Target>,
}
impl Shelf {
    /// The Settings playground never opens a store, reads a path, or
    /// advertises real drag data to another app.
    pub(super) fn example() -> Self {
        let mut image = Item::new(Target::Path("Sunrise.jpg".into()));
        image.size = Some(184_320);
        let mut folder = Item::new(Target::Path("Design notes".into()));
        folder.folder = true;
        Self {
            sample: true,
            open: true,
            items: vec![image, folder],
            ..Default::default()
        }
    }

    pub fn dragging(&self) -> bool {
        self.drag != Drag::Idle
    }
    /// Where the session's shelf is kept.
    pub fn session_store() -> Option<PathBuf> {
        #[cfg(not(test))]
        let store = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|dir| dir.is_absolute())
            .map(|dir| dir.join("halcyon").join("shelf.json"));
        #[cfg(test)]
        let store = None;
        store
    }
    /// The session's shelf, not read yet: a `Change::Refresh` on the
    /// worker fills it, so starting never waits on a file.
    pub fn load() -> Self {
        Self {
            store: Self::session_store(),
            ..Default::default()
        }
    }
    pub fn store(&self) -> Option<&Path> {
        self.store.as_deref()
    }
    /// The list kept at `store`, read now. Blocks on file checks.
    #[cfg(test)]
    pub fn at(store: Option<PathBuf>) -> Self {
        let mut shelf = Self {
            store,
            ..Default::default()
        };
        if let Some(Ok(stored)) = shelf.store.as_deref().map(read_stored) {
            shelf.items = items_of(stored);
        }
        shelf
    }
    /// Keeps the list: what each item points at, nothing more.
    pub fn save(&self) -> std::io::Result<()> {
        let Some(store) = &self.store else {
            return Ok(());
        };
        let stored = Stored {
            items: self.items.iter().map(|i| i.target.clone()).collect(),
        };
        let json = serde_json::to_vec(&stored).map_err(std::io::Error::other)?;
        // A new temporary file each time, so two islands writing at once
        // never share one.
        crate::tools::write_private(store, &json).map_err(std::io::Error::other)
    }
    /// Takes a change back from the worker.
    pub fn changed(&mut self, changed: Changed) {
        let selected = self.items.get(self.selected).map(Item::selection);
        let mut incoming = changed.items;
        if self.open && changed.added == 0 {
            // Keep an open shelf still when another monitor adds an item.
            // An explicit local drop still goes to the front.
            incoming.sort_by_key(|item| {
                self.items
                    .iter()
                    .position(|old| old.target == item.target)
                    .unwrap_or(usize::MAX)
            });
        }
        self.items = incoming;
        let keep = selected.and_then(|selected| {
            self.items
                .iter()
                .position(|item| item.selection() == selected)
        });
        self.more &= keep.is_some() && changed.added == 0;
        self.selected =
            keep.unwrap_or_else(|| self.selected.min(self.items.len().saturating_sub(1)));
        self.forget_thumbs();
    }
    /// Puts dropped files and links first, in the order they came. One
    /// already on the shelf moves up; files that are gone are skipped.
    /// Returns how many were added or moved.
    pub fn add(&mut self, targets: Vec<Target>) -> usize {
        let mut fresh = Vec::new();
        for target in targets {
            if fresh.iter().any(|i: &Item| i.target == target) {
                continue;
            }
            let mut item = Item::new(target);
            if item.stat() {
                fresh.push(item);
            }
        }
        let added = fresh.len();
        if added == 0 {
            return 0;
        }
        self.items.retain(|i| !fresh.iter().any(|f| f.target == i.target));
        fresh.append(&mut self.items);
        fresh.truncate(MAX_ITEMS);
        self.items = fresh;
        self.selected = 0;
        self.forget_thumbs();
        added
    }
    /// Drops items whose file is gone and refreshes sizes. True if any left.
    pub fn prune(&mut self) -> bool {
        let before = self.items.len();
        self.items.retain_mut(Item::stat);
        self.selected = self.selected.min(self.items.len().saturating_sub(1));
        self.forget_thumbs();
        self.items.len() != before
    }
    pub fn remove(&mut self, index: usize) -> bool {
        if index >= self.items.len() {
            return false;
        }
        self.more = false;
        self.items.remove(index);
        if self.selected > index || self.selected >= self.items.len() {
            self.selected = self.selected.saturating_sub(1);
        }
        self.forget_thumbs();
        true
    }
    pub fn clear(&mut self) {
        self.items.clear();
        self.more = false;
        self.selected = 0;
        self.thumbs.clear();
    }
    /// Thumbnails only for the pictures still on the shelf.
    fn forget_thumbs(&mut self) {
        let items = &self.items;
        self.thumbs
            .retain(|path, _| items.iter().any(|i| i.path() == Some(path.as_path())));
    }
    /// Pictures without a current thumbnail.
    fn wanted_thumbs(&self) -> Vec<(PathBuf, Option<SystemTime>)> {
        self.items
            .iter()
            .filter(|i| i.picture())
            .filter_map(|i| Some((i.path()?.to_owned(), i.modified)))
            .filter(|(path, modified)| {
                self.thumbs
                    .get(path)
                    .is_none_or(|(seen, _)| seen != modified)
            })
            .collect()
    }
    fn thumb(&self, item: &Item) -> Option<widget::image::Handle> {
        let (seen, handle) = self.thumbs.get(item.path()?)?;
        (*seen == item.modified).then(|| handle.clone())
    }
    /// Decodes the thumbnails showing the shelf would ask for, in place.
    #[cfg(test)]
    pub fn decode_thumbs(&mut self) -> usize {
        let wanted = self.wanted_thumbs();
        let count = wanted.len();
        for (path, modified) in wanted {
            let rgba = thumbnail(&path).expect("a thumbnail");
            self.thumbs.insert(
                path,
                (modified, widget::image::Handle::from_rgba(THUMB, THUMB, rgba)),
            );
        }
        count
    }
    #[cfg(test)]
    pub fn put_device(&mut self, name: &str) {
        self.devices.push(Device {
            name: name.into(),
            via: Via::KdeConnect("test".into()),
        });
    }
}
/// The stored list. A missing, damaged or oversized one reads as empty; a
/// list that can't be read just now is an error, so it is never written
/// over.
fn read_stored(path: &Path) -> std::io::Result<Stored> {
    let meta = match std::fs::metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Stored::default()),
        Err(error) => return Err(error),
    };
    if !meta.is_file() || meta.len() > STORE_MAX {
        return Ok(Stored::default());
    }
    let bytes = std::fs::read(path)?;
    Ok(serde_json::from_slice(&bytes).unwrap_or_default())
}
/// Items for stored targets, without files that are gone.
fn items_of(stored: Stored) -> Vec<Item> {
    stored
        .items
        .into_iter()
        .filter(|t| !matches!(t, Target::Path(p) if !p.is_absolute()))
        .take(MAX_ITEMS)
        .map(Item::new)
        .filter_map(|mut item| item.stat().then_some(item))
        .collect()
}
/// Runs `change` on the list: the one kept at `store`, read, changed and
/// written back under its lock, or `current` when nothing is kept. Blocks
/// on file checks; the island calls it through [`change_later`].
pub(super) fn change_stored(
    store: Option<&Path>,
    current: Vec<Item>,
    change: Change,
) -> Result<Changed, String> {
    let _lock = match store {
        Some(store) => Some(lock_store(store)?),
        None => None,
    };
    let (mut shelf, before) = match store {
        Some(store) => {
            let stored =
                read_stored(store).map_err(|error| format!("could not read the list: {error}"))?;
            let before = stored.items.clone();
            (
                Shelf {
                    items: items_of(stored),
                    ..Default::default()
                },
                Some(before),
            )
        }
        None => (
            Shelf {
                items: current,
                ..Default::default()
            },
            None,
        ),
    };
    let added = match change {
        Change::Add(targets) => shelf.add(targets),
        Change::Remove(target) => {
            shelf.items.retain(|item| item.target != target);
            0
        }
        Change::Clear => {
            shelf.items.clear();
            0
        }
        Change::Refresh => 0,
    };
    shelf.prune();
    if let (Some(store), Some(before)) = (store, before) {
        let after: Vec<Target> = shelf.items.iter().map(|i| i.target.clone()).collect();
        if after != before {
            shelf.store = Some(store.to_owned());
            shelf
                .save()
                .map_err(|error| format!("could not keep the list: {error}"))?;
        }
    }
    Ok(Changed {
        items: shelf.items,
        added,
    })
}
/// The lock beside the list that every island takes to change it.
fn lock_store(store: &Path) -> Result<std::fs::File, String> {
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::DirBuilderExt;
    if let Some(dir) = store.parent() {
        let _ = std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir);
    }
    let lock = crate::desktop::recovery::open_lock_file(&store.with_extension("json.lock"))
        .map_err(|error| format!("could not lock the list: {error}"))?;
    loop {
        // SAFETY: lock owns a valid descriptor for as long as it is held.
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } == 0 {
            return Ok(lock);
        }
        let error = std::io::Error::last_os_error();
        if error.kind() != std::io::ErrorKind::Interrupted {
            return Err(format!("could not lock the list: {error}"));
        }
    }
}
/// One worker thread per island process, so changes run in the order made.
fn worker() -> &'static std::sync::Mutex<std::sync::mpsc::Sender<Box<dyn FnOnce() + Send>>> {
    static WORKER: std::sync::OnceLock<
        std::sync::Mutex<std::sync::mpsc::Sender<Box<dyn FnOnce() + Send>>>,
    > = std::sync::OnceLock::new();
    WORKER.get_or_init(|| {
        let (sender, jobs) = std::sync::mpsc::channel::<Box<dyn FnOnce() + Send>>();
        std::thread::Builder::new()
            .name("halcyon-shelf".into())
            .spawn(move || {
                for job in jobs {
                    job();
                }
            })
            .expect("spawn the shelf worker");
        std::sync::Mutex::new(sender)
    })
}
/// [`change_stored`] on the worker, queued now behind earlier changes.
pub(super) fn change_later(
    store: Option<PathBuf>,
    current: Vec<Item>,
    change: Change,
) -> impl std::future::Future<Output = Result<Changed, String>> {
    let (reply, answer) = tokio::sync::oneshot::channel();
    let queued = worker().lock().map_err(|_| ()).and_then(|sender| {
        sender
            .send(Box::new(move || {
                let _ = reply.send(change_stored(store.as_deref(), current, change));
            }))
            .map_err(|_| ())
    });
    async move {
        match queued {
            Ok(()) => answer
                .await
                .unwrap_or_else(|_| Err("the shelf worker stopped".into())),
            Err(()) => Err("the shelf worker stopped".into()),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    /// Open the island on the shelf.
    Show,
    /// From the shelf back to the card.
    Back,
    /// Files are being dragged over the island.
    DragEnter,
    DragLeave,
    /// A `text/uri-list` was dropped.
    Dropped(Vec<u8>),
    Select(usize),
    More(bool),
    Open(usize),
    Reveal(usize),
    Copy(usize),
    /// Send an item to a device.
    Send(usize, usize),
    Remove(usize),
    Clear,
    Devices(Vec<Device>),
    Thumbs(Vec<Thumb>),
    /// A change came back from the worker.
    Changed(Result<Changed, String>, After),
    /// Another island changed the list.
    StoreChanged,
}

impl Applet {
    /// The shelf is switched on.
    pub(super) fn shelf_enabled(&self) -> bool {
        self.snapshot.preferences.shelf && self.active
    }
    pub(super) fn shelf_ready(&self) -> bool {
        self.shelf_enabled() && !self.shelf.items.is_empty()
    }
    /// The open island shows the shelf, or a drop onto it.
    pub(super) fn shelf_shown(&self) -> bool {
        self.shelf.open && self.shelf_enabled()
    }
    pub(super) fn shelf_accent(&self, palette: Palette) -> Color {
        palette.readable(accent::SHELF)
    }
    /// Height the shelf needs beyond the card: rows up to `VISIBLE`, then
    /// the actions. A drop needs no more than the card.
    pub(super) fn shelf_extra(&self) -> f32 {
        let count = self.shelf.items.len().min(VISIBLE);
        if count == 0 || self.shelf.dragging() {
            return 0.;
        }
        let rows = count as f32 * ROW + (count - 1) as f32 * GAP;
        (rows + STRIP_GAP + STRIP - ROOM).max(0.)
    }
    /// The open title line names the shelf.
    pub(super) fn shelf_heading(&self) -> String {
        // A Standard bar keeps the title line at its resting width, too
        // narrow for the word; the tray glyph names the card there and the
        // title carries only the count.
        let attached = self.frame().attached && !self.card_header();
        match self.shelf.items.len() {
            _ if self.shelf.dragging() && attached => String::new(),
            _ if self.shelf.dragging() => "Shelf".into(),
            0 if attached => String::new(),
            0 => "Shelf".into(),
            count if attached => count.to_string(),
            count => format!("Shelf · {count}"),
        }
    }
    /// Accepts files and links dragged onto the pill or the open island.
    pub(super) fn shelf_target<'a>(
        &self,
        child: Element<'a, Message>,
    ) -> Element<'a, Message> {
        if !self.shelf_enabled() {
            return child;
        }
        widget::dnd_destination(child, vec![Cow::Borrowed(URI_LIST)])
            // Never a move: the file stays where it is.
            .action(DndAction::Copy)
            .preferred_action(DndAction::Copy)
            .on_enter(|_, _, _| Message::Shelf(Msg::DragEnter))
            .on_leave(|| Message::Shelf(Msg::DragLeave))
            .on_finish(|_, data, _, _, _| Message::Shelf(Msg::Dropped(data)))
            .into()
    }
    /// Size the first frame for the stored items without turning a hover
    /// into a grabbed popup. Check the files off the UI thread as usual.
    pub(super) fn open_panel_shelf(&mut self) -> Task<Message> {
        self.shelf.open = true;
        self.shelf.more = false;
        Task::batch([
            self.open_popup_sized(),
            self.shelf_change(Change::Refresh, After::Look),
        ])
    }
    /// Opens the island on the shelf, in hand and tall enough for the rows.
    fn shelf_grow(&mut self, now: Instant) -> Task<Message> {
        self.shelf.open = true;
        self.reveal_deadline = None;
        self.revealed = false;
        self.hover_deadline = None;
        self.leave_deadline = None;
        self.hover_block = None;
        self.chooser = false;
        self.list = false;
        self.menu = None;
        self.ui.view = live::View::Card;
        self.problem = None;
        self.now_ms = chrono::Utc::now().timestamp_millis();
        if self.popup.is_none() {
            self.held = true;
            self.paused_until = None;
            return self.open_popup_sized();
        }
        if self.motion.target() == 0. {
            self.motion.retarget(1., self.animates(), now);
        }
        self.hold_popup()
    }
    /// What only showing the shelf asks for: thumbnails of new pictures and
    /// the phones in reach.
    fn shelf_look(&mut self) -> Task<Message> {
        let wanted = self.shelf.wanted_thumbs();
        let thumbs = if wanted.is_empty() {
            Task::none()
        } else {
            cosmic::task::future(async move {
                let thumbs = tokio::task::spawn_blocking(move || {
                    wanted
                        .into_iter()
                        .filter_map(|(path, modified)| {
                            thumbnail(&path).map(|rgba| Thumb {
                                path,
                                modified,
                                rgba,
                            })
                        })
                        .collect()
                })
                .await
                .unwrap_or_default();
                Message::Shelf(Msg::Thumbs(thumbs))
            })
        };
        let phones =
            cosmic::task::future(async { Message::Shelf(Msg::Devices(devices().await)) });
        Task::batch([thumbs, phones])
    }
    /// Sends `change` to the worker; its answer comes back as `Changed`.
    pub(super) fn transfer_to_shelf(&mut self, target: transfers::Target, annotate: bool) -> Task<Message> {
        if !self.shelf_enabled() { return Task::none(); }
        let Some(job) = self.ui.jobs.get(target).filter(|job| job.done() && !job.failed()) else {
            return Task::none();
        };
        if annotate && (!job.screenshot() || !self.screenshots_enabled()) {
            return Task::none();
        }
        let Some(file) = &job.file else { return Task::none() };
        self.shelf_change(Change::Add(vec![Target::Path(file.path.clone())]), After::Transfer(target, annotate))
    }

    pub(super) fn copy_screenshot(&self, target: transfers::Target) -> Task<Message> {
        if !self.screenshots_enabled() { return Task::none() }
        let Some(job) = self.ui.jobs.get(target).filter(|job| job.screenshot() && job.done() && !job.failed()) else {
            return Task::none();
        };
        let Some(file) = &job.file else { return Task::none() };
        let path = file.path.clone();
        let key = job.key.clone();
        cosmic::task::future(async move {
            let result = tokio::task::spawn_blocking(move || {
                let mut item = Item::new(Target::Path(path.clone()));
                if !item.stat() || screenshots::key(&path).as_deref() != Some(key.as_str()) {
                    return Err("Screenshot changed".to_string());
                }
                match files::perform(&item, files::Operation::Copy(Vec::new()))? {
                    files::Product::Clipboard(bytes) => Ok(Picture(bytes)),
                    _ => Err("Couldn’t copy image".into()),
                }
            }).await.unwrap_or_else(|_| Err("Couldn’t copy image".into()));
            Message::Live(live::Msg::CopiedImage(target, result))
        })
    }

    fn shelf_change(&self, change: Change, after: After) -> Task<Message> {
        let store = self.shelf.store.clone();
        let current = self.shelf.items.clone();
        let answer = change_later(store, current, change);
        cosmic::task::future(async move { Message::Shelf(Msg::Changed(answer.await, after)) })
    }
    /// A drop or another monitor can make a peek too small. A new grab
    /// would consume the next press in Files, so preserve the open mode.
    fn shelf_fit(&mut self) -> Task<Message> {
        if !self.held && self.promote_popup.is_none() && self.motion.target() > 0.
            && self.resize.as_ref().is_some_and(|s| {
                s.room < self.shelf_extra().min(self.extra_room())
            })
        {
            return self.remap_popup();
        }
        // The surrounding Shelf handler resizes the existing card.
        Task::none()
    }
    /// A drop that brought nothing the shelf keeps: an island opened only
    /// for the drag closes again.
    fn shelf_dropped_nothing(&mut self) -> Task<Message> {
        if self.shelf.items.is_empty() && !self.held {
            self.shelf.open = false;
            return self.update(Message::Close);
        }
        Task::none()
    }
    /// The open island has closed: the shelf is put away with it.
    pub(super) fn shelf_closed(&mut self) {
        self.shelf.open = false;
        self.shelf.more = false;
        self.shelf.drag = Drag::Idle;
    }
    pub(super) fn shelf_update(&mut self, msg: Msg, now: Instant) -> Task<Message> {
        if !self.shelf_enabled() {
            self.shelf_closed();
            return Task::none();
        }
        let item = |s: &Self, index: usize| s.shelf.items.get(index).cloned();
        match msg {
            Msg::Show => {
                self.shelf.drag = Drag::Idle;
                // Opens on the list as last known; the worker checks the
                // files and the island follows its answer.
                let grow = self.shelf_grow(now);
                Task::batch([grow, self.shelf_change(Change::Refresh, After::Look)])
            }
            Msg::Back if self.shelf.more => {
                self.shelf.more = false;
                Task::none()
            }
            Msg::Back => {
                self.shelf.open = false;
                self.back_from_detail()
            }
            Msg::DragEnter => {
                self.shelf.more = false;
                self.shelf.drag = Drag::Over;
                self.shelf.open = true;
                self.hovered = false;
                self.popup_entered = false;
                self.hover_deadline = None;
                self.leave_deadline = None;
                self.reveal_deadline = None;
                self.revealed = false;
                self.chooser = false;
                self.list = false;
                self.menu = None;
                self.ui.view = live::View::Card;
                match self.popup {
                    // Opened without a grab: a grab would take the drag.
                    None => {
                        self.paused_until = None;
                        self.open_popup_sized()
                    }
                    Some(_) => {
                        if self.motion.target() == 0. {
                            self.motion.retarget(1., self.animates(), now);
                        }
                        Task::none()
                    }
                }
            }
            Msg::DragLeave if self.shelf.drag != Drag::Over => Task::none(),
            Msg::DragLeave => {
                if self.popup.is_some() && !self.held {
                    // Crossing from the pill to the open island leaves one
                    // and enters the other; only a real departure closes.
                    self.shelf.drag = Drag::Crossing;
                    self.leave_deadline = Some(now + LEAVE_GRACE);
                } else {
                    self.shelf.drag = Drag::Idle;
                    if self.shelf.items.is_empty() && self.held {
                        self.shelf.open = false;
                    }
                }
                Task::none()
            }
            Msg::Dropped(data) => {
                self.shelf.drag = Drag::Idle;
                if !self.held {
                    // The pointer may enter the popup before the data arrives.
                    // A stationary pointer won't send another enter.
                    self.hovered = self.popup_entered;
                    self.leave_deadline = (!self.hovered).then_some(now + UNENTERED_GRACE);
                }
                let targets = parse_uri_list(&data);
                if targets.is_empty() {
                    return self.shelf_dropped_nothing();
                }
                self.shelf_change(Change::Add(targets), After::Grow)
            }
            Msg::More(open) => {
                self.shelf.more = open && self.shelf_shown() && self.shelf_ready();
                Task::none()
            }
            Msg::Select(index) => {
                self.shelf.more = false;
                if index < self.shelf.items.len() {
                    self.shelf.selected = index;
                }
                Task::none()
            }
            Msg::Open(index) => {
                let Some(item) = item(self, index) else {
                    return Task::none();
                };
                let target = match item.target {
                    Target::Path(path) => path,
                    Target::Url(url) => PathBuf::from(url),
                };
                let close = self.update(Message::Close);
                let open = cosmic::task::future(async move {
                    Message::SettingsOpened(downloads::open_path(target).await)
                });
                Task::batch([close, open])
            }
            Msg::Reveal(index) => {
                let Some(path) = item(self, index).and_then(|i| i.path().map(Path::to_owned))
                else {
                    return Task::none();
                };
                let close = self.update(Message::Close);
                let show = cosmic::task::future(async move {
                    Message::SettingsOpened(downloads::show_in_folder(path).await)
                });
                Task::batch([close, show])
            }
            Msg::Copy(index) => match item(self, index) {
                Some(item) => {
                    cosmic::iced::clipboard::write_data(Files::of(&item, true))
                }
                None => Task::none(),
            },
            Msg::Send(index, device) => {
                let (Some(item), Some(device)) =
                    (item(self, index), self.shelf.devices.get(device).cloned())
                else {
                    return Task::none();
                };
                let uri = item.uri();
                cosmic::task::future(async move {
                    Message::SettingsOpened(send(device, item.target, uri).await)
                })
            }
            Msg::Remove(index) => {
                let Some(target) = item(self, index).map(|i| i.target) else {
                    return Task::none();
                };
                self.shelf.remove(index);
                self.shelf_change(Change::Remove(target), After::Nothing)
            }
            Msg::Clear => {
                self.shelf.clear();
                self.shelf_change(Change::Clear, After::Nothing)
            }
            Msg::Changed(Err(error), _) => {
                eprintln!("Activity island shelf: {error}");
                Task::none()
            }
            Msg::Changed(Ok(changed), after) => {
                let added = changed.added;
                self.shelf.changed(changed);
                match after {
                    After::Transfer(target, annotate) => {
                        // A worker finishing late must not reopen a dismissed
                        // popup or replace another task's controls.
                        if self.popup.is_none() || self.motion.target() == 0. || self.kind != Kind::Transfer
                            || self.ui.job.is_some_and(|shown| shown != target) || self.shelf.dragging() {
                            return Task::none();
                        }
                        let Some(file) = self.ui.jobs.get(target).and_then(|job| job.file.as_ref()) else {
                            return Task::none();
                        };
                        let Some(index) = self.shelf.items.iter().position(|item| item.path() == Some(file.path.as_path())) else {
                            self.problem = Some("File no longer available".into());
                            return Task::none();
                        };
                        self.shelf.selected = index;
                        if annotate {
                            if !self.screenshots_enabled() { return Task::none(); }
                            return self.update(Message::Control(Command::ShelfTools {
                                output: self.core.applet.output_name.clone(),
                                item: self.shelf.items[index].selection(), annotate: true,
                            }));
                        }
                        Task::batch([self.shelf_grow(now), self.shelf_fit(), self.shelf_look()])
                    }
                    After::Grow if added == 0 => self.shelf_dropped_nothing(),
                    After::Grow => {
                        self.shelf.selected = 0;
                        if !self.shelf.open || self.shelf.dragging() || self.motion.target() == 0. {
                            // A slow file check can finish after dismissal or
                            // after the user has started the next drag.
                            return Task::none();
                        }
                        Task::batch([self.shelf_fit(), self.shelf_look()])
                    }
                    After::Look
                        if self.shelf.open && !self.held && !self.shelf.dragging()
                            && self.shelf.items.is_empty() =>
                    {
                        // The files disappeared since the capsule was drawn.
                        self.shelf.open = false;
                        Task::none()
                    }
                    After::Look if self.shelf.open => {
                        let fit = self.shelf_fit();
                        Task::batch([fit, self.shelf_look()])
                    }
                    After::Nothing if self.shelf.open => self.shelf_fit(),
                    After::Look | After::Nothing => Task::none(),
                }
            }
            Msg::StoreChanged => self.shelf_change(Change::Refresh, After::Look),
            Msg::Devices(devices) => {
                self.shelf.devices = devices;
                Task::none()
            }
            Msg::Thumbs(thumbs) => {
                for t in thumbs {
                    if self.shelf.items.iter().any(|i| i.path() == Some(t.path.as_path())) {
                        self.shelf.thumbs.insert(
                            t.path,
                            (
                                t.modified,
                                widget::image::Handle::from_rgba(THUMB, THUMB, t.rgba),
                            ),
                        );
                    }
                }
                Task::none()
            }
        }
    }
    /// The Idle card's way to the shelf, with how many it holds.
    pub(super) fn shelf_button<'a>(
        &self,
        palette: Palette,
        tint: Color,
        reveal: f32,
        label: bool,
    ) -> Element<'a, Message> {
        let count = self.shelf.items.len();
        let mut content = widget::row([tinted(ICON, 16, alpha(self.shelf_accent(palette), reveal))])
        .spacing(6)
        .align_y(cosmic::iced::Alignment::Center);
        if label {
            content = content.push(self.text("Shelf", 13., alpha(palette.ink, reveal)));
        }
        if count > 0 {
            content = content.push(self.text(count.to_string(), 12., alpha(palette.ink, reveal)));
        }
        self.tip(
            palette,
            widget::button::custom(
                widget::container(content)
                    .height(Length::Fill)
                    .align_y(cosmic::iced::Alignment::Center),
            )
            .id("activity-shelf".into())
            .name("Shelf")
            .height(36)
            .padding([0, 12])
            .class(capsule_button(palette, tint, reveal, Role::Quiet))
            .on_press(Message::Shelf(Msg::Show)),
            "Shelf",
            widget::tooltip::Position::Top,
        )
    }
    /// The count beside the resting Shelf title.
    pub(super) fn shelf_trailing<'a>(&self, palette: Palette) -> Option<Element<'a, Message>> {
        self.shelf_ready().then(|| {
            let count = self.shelf.items.len().to_string();
            widget::container(live::tabular_text(&count, 12., self.shelf_accent(palette)))
                .id(widget::Id::new("activity-shelf-count"))
                .into()
        })
    }
    /// Width of the count and the space after the title.
    pub(super) fn shelf_trailing_width(&self) -> f32 {
        match self.shelf.items.len() {
            _ if !self.shelf_enabled() => 0.,
            0 => 0.,
            1..10 => 8. + 8.,
            _ => 16. + 8.,
        }
    }
    /// Below the title while open: the drop zone, the empty shelf or the
    /// rows with the selected item's actions.
    pub(super) fn shelf_view<'a>(&'a self, palette: Palette, reveal: f32) -> Element<'a, Message> {
        let accent = self.shelf_accent(palette);
        if self.shelf.dragging() {
            return self.shelf_drop_zone(palette, accent, reveal);
        }
        if self.shelf.items.is_empty() {
            return widget::container(
                widget::column([
                    tinted(ICON, 20, alpha(palette.quiet, reveal)),
                    widget::text("Drop files or folders here")
                        .size(12.)
                        .width(Length::Fill)
                        .align_x(cosmic::iced::Alignment::Center)
                        .class(cosmic::theme::Text::Color(alpha(palette.quiet, reveal)))
                        .into(),
                ])
                .width(Length::Fill)
                .spacing(6)
                .align_x(cosmic::iced::Alignment::Center),
            )
            .id(widget::Id::new("activity-shelf-empty"))
            .width(Length::Fill)
            .height(ROOM - 8.)
            .padding([0, 16])
            .align_x(cosmic::iced::Alignment::Center)
            .align_y(cosmic::iced::Alignment::Center)
            .into();
        }
        let rows = cosmic::iced::widget::keyed_column(self.shelf.items.iter().enumerate().map(
            |(index, item)| {
                (
                    item.selection(),
                    self.shelf_row(palette, accent, reveal, index, item),
                )
            },
        ))
        .spacing(GAP);
        let shown = self.shelf.items.len().min(VISIBLE);
        let height = shown as f32 * ROW + shown.saturating_sub(1) as f32 * GAP;
        let list: Element<'a, Message> = if self.shelf.items.len() > VISIBLE {
            // The scrollbar keeps clear of the remove buttons.
            widget::scrollable(widget::container(rows).padding([0, 10, 0, 0]))
                .id(widget::Id::new("activity-shelf-list"))
                .height(height)
                .into()
        } else {
            rows.into()
        };
        // A press in progress belongs only to this item and this set of
        // commands, even if a worker refreshes the list before release.
        let strip = cosmic::iced::widget::keyed_column([(
            (
                self.shelf
                    .items
                    .get(self.shelf.selected)
                    .map(Item::selection),
                self.shelf.more,
            ),
            self.shelf_strip(palette, accent, reveal),
        )])
        .width(Length::Fill);
        widget::column([list, strip.into()])
            .spacing(STRIP_GAP)
            .width(Length::Fill)
            .into()
    }
    fn shelf_drop_zone<'a>(
        &self,
        palette: Palette,
        accent: Color,
        reveal: f32,
    ) -> Element<'a, Message> {
        let fill = alpha(accent, 0.14 * reveal);
        let edge = alpha(accent, 0.7 * reveal);
        widget::container(
            widget::row([
                tinted(ICON, 20, alpha(accent, reveal)),
                widget::text("Drop to keep on the shelf")
                    .size(13.)
                    .font(cosmic::font::semibold())
                    .class(cosmic::theme::Text::Color(alpha(palette.ink, reveal)))
                    .into(),
            ])
            .spacing(10)
            .align_y(cosmic::iced::Alignment::Center),
        )
        .id(widget::Id::new("activity-shelf-zone"))
        .width(Length::Fill)
        .height(Length::Fill)
        .max_height(ROOM - 8. + self.popup_extra)
        .align_x(cosmic::iced::Alignment::Center)
        .align_y(cosmic::iced::Alignment::Center)
        .class(cosmic::theme::Container::custom(move |_| {
            cosmic::widget::container::Style {
                background: Some(fill.into()),
                border: cosmic::iced::Border {
                    radius: 18.0.into(),
                    width: 1.5,
                    color: edge,
                },
                ..Default::default()
            }
        }))
        .into()
    }
    /// The picture's thumbnail, else its kind's icon, on a small tile.
    fn shelf_tile<'a>(
        &self,
        palette: Palette,
        reveal: f32,
        item: &Item,
    ) -> Element<'a, Message> {
        let face: Element<'a, Message> = match self.shelf.thumb(item) {
            Some(handle) => widget::image(handle)
                .width(32)
                .height(32)
                .border_radius([10.; 4])
                .into(),
            None => widget::container(tinted(
                item.icon(),
                16,
                alpha(palette.ink, reveal),
            ))
            .width(32)
            .height(32)
            .align_x(cosmic::iced::Alignment::Center)
            .align_y(cosmic::iced::Alignment::Center)
            .class(cosmic::theme::Container::custom(move |_| {
                cosmic::widget::container::Style {
                    background: Some(alpha(palette.ink, 0.08 * reveal).into()),
                    border: cosmic::iced::Border {
                        radius: 10.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            }))
            .into(),
        };
        face
    }
    /// One item: a row to pick it and drag it out, and its own remove.
    fn shelf_row<'a>(
        &'a self,
        palette: Palette,
        accent: Color,
        reveal: f32,
        index: usize,
        item: &'a Item,
    ) -> Element<'a, Message> {
        let selected = index == self.shelf.selected;
        let lines = widget::column([
            self.text(item.name.clone(), 13., alpha(palette.ink, reveal)),
            self.text(item.detail(), 11., alpha(palette.quiet, reveal)),
        ])
        .spacing(1);
        let content = widget::row([
            self.shelf_tile(palette, reveal, item),
            widget::container(lines).width(Length::Fill).into(),
        ])
        .spacing(10)
        .align_y(cosmic::iced::Alignment::Center);
        let pick = widget::button::custom(content)
            .id(widget::Id::new(format!("activity-shelf-row-{index}")))
            .width(Length::Fill)
            .height(ROW)
            .padding([6, 10, 6, 6])
            .class(capsule_button(
                palette,
                accent,
                reveal,
                if selected { Role::Quiet } else { Role::Ghost },
            ))
            .on_press(Message::Shelf(Msg::Select(index)));
        let drag: Element<'_, Message> = if self.shelf.sample {
            pick.into()
        } else {
            drag_source(pick, std::slice::from_ref(item), palette)
                .on_start(Some(Message::Shelf(Msg::Select(index))))
                .into()
        };
        widget::row([
            drag,
            self.tip(
                palette,
                widget::button::icon(widget::icon::from_name("window-close-symbolic").symbolic(true))
                    .id(widget::Id::new(format!("activity-shelf-remove-{index}")))
                    .icon_size(14)
                    .padding(7)
                    .width(28)
                    .height(28)
                    .class(capsule_button(palette, accent, reveal, Role::Ghost))
                    .on_press(Message::Shelf(Msg::Remove(index))),
                "Remove from shelf",
                widget::tooltip::Position::Top,
            ),
        ])
        .spacing(2)
        .align_y(cosmic::iced::Alignment::Center)
        .into()
    }
    /// The selected item's actions, then Clear all.
    fn shelf_strip<'a>(&self, palette: Palette, accent: Color, reveal: f32) -> Element<'a, Message> {
        let index = self.shelf.selected;
        let Some(item) = self.shelf.items.get(index) else {
            return widget::Space::new().into();
        };
        let control = |id: String, icon: &'static str, label: String, press: Option<Message>| {
            self.tip(
                palette,
                widget::button::icon(widget::icon::from_name(icon).symbolic(true))
                    .id(widget::Id::new(id))
                    .name(label.clone())
                    .icon_size(16)
                    .padding(8)
                    .width(32)
                    .height(32)
                    .class(capsule_button(palette, accent, reveal, Role::Quiet))
                    .on_press_maybe(press),
                &label,
                widget::tooltip::Position::Top,
            )
        };
        let mut buttons = Vec::new();
        let space = || widget::Space::new().width(Length::Fill).into();
        if self.shelf.more {
            buttons.push(control(
                "activity-shelf-open".into(),
                "document-open-symbolic",
                "Open".into(),
                Some(Message::Shelf(Msg::Open(index))),
            ));
            if item.path().is_some() {
                buttons.push(control(
                    "activity-shelf-folder".into(),
                    "folder-open-symbolic",
                    "Show in folder".into(),
                    Some(Message::Shelf(Msg::Reveal(index))),
                ));
                buttons.push(control(
                    "activity-shelf-tools".into(),
                    "document-edit-symbolic",
                    "File tools".into(),
                    Some(Message::Control(Command::ShelfTools {
                        output: self.core.applet.output_name.clone(),
                        item: item.selection(),
                        annotate: false,
                    })),
                ));
            }
            for (at, device) in self.shelf.devices.iter().enumerate() {
                buttons.push(control(
                    format!("activity-shelf-send-{at}"),
                    "smartphone-symbolic",
                    format!("Send to {}", device.name),
                    Some(Message::Shelf(Msg::Send(index, at))),
                ));
            }
            buttons.push(space());
            buttons.push(control(
                "activity-shelf-clear".into(),
                "edit-clear-all-symbolic",
                "Clear Shelf".into(),
                Some(Message::Shelf(Msg::Clear)),
            ));
            // A second press where More was must return to the first row.
            buttons.push(control(
                "activity-shelf-back".into(),
                "go-previous-symbolic",
                "Back".into(),
                Some(Message::Shelf(Msg::More(false))),
            ));
        } else {
            let copy = match (&item.target, item.folder) {
                (Target::Url(_), _) => "Copy link",
                (_, true) => "Copy folder",
                _ => "Copy file",
            };
            buttons.push(self.label_button(
                palette,
                "activity-shelf-copy",
                copy,
                accent,
                reveal,
                Role::Primary,
                Some(Message::Shelf(Msg::Copy(index))),
            ));
            let float = Some(Message::Control(Command::OpenShelf {
                output: self.core.applet.output_name.clone(),
            }));
            if self.card_width() >= 320. {
                buttons.push(self.label_button(
                    palette,
                    "activity-shelf-float",
                    "Float Shelf",
                    accent,
                    reveal,
                    Role::Quiet,
                    float,
                ));
            } else {
                buttons.push(control(
                    "activity-shelf-float".into(),
                    "window-new-symbolic",
                    "Float Shelf to drag into another app".into(),
                    float,
                ));
            }
            buttons.push(space());
            buttons.push(control(
                "activity-shelf-more".into(),
                "view-more-symbolic",
                "More actions".into(),
                Some(Message::Shelf(Msg::More(true))),
            ));
        }
        widget::Row::from_vec(buttons)
            .spacing(6)
            .align_y(cosmic::iced::Alignment::Center)
            .width(Length::Fill)
            .height(STRIP)
            .into()
    }
}
/// A symbolic glyph in a given colour: buttons do not tint drawn icons.
pub(super) fn tinted<'a, M: 'a>(name: &'static str, size: u16, color: Color) -> Element<'a, M> {
    widget::icon::from_name(name)
        .symbolic(true)
        .size(size)
        .icon()
        .class(cosmic::theme::Svg::custom(move |_| {
            cosmic::iced::widget::svg::Style { color: Some(color) }
        }))
        .into()
}
fn drag_source<'a, M: Clone + 'static>(
    content: impl Into<Element<'a, M>>,
    items: &[Item],
    palette: Palette,
) -> widget::DndSource<'a, M, Files> {
    let files = Files::for_drag(items);
    let (icon, name) = match items {
        [item] => (item.icon(), item.name.clone()),
        _ => (ICON, format!("{} items", items.len())),
    };
    widget::dnd_source(content)
        .action(DndAction::Copy)
        .drag_content(move || files.clone())
        .drag_icon(move |offset| {
            (
                drag_face(palette, icon, name.clone()),
                cosmic::iced::advanced::widget::tree::State::None,
                offset,
            )
        })
}

/// What follows the pointer while an item is dragged out.
fn drag_face(palette: Palette, icon: &'static str, name: String) -> Element<'static, ()> {
    widget::container(
        widget::row([
            widget::icon::from_name(icon)
                .symbolic(true)
                .size(16)
                .icon()
                .class(cosmic::theme::Svg::custom(move |_| {
                    cosmic::iced::widget::svg::Style {
                        color: Some(palette.ink),
                    }
                }))
                .into(),
            widget::text(name)
                .size(13.)
                .wrapping(cosmic::iced::advanced::text::Wrapping::None)
                .class(cosmic::theme::Text::Color(palette.ink))
                .into(),
        ])
        .spacing(8)
        .align_y(cosmic::iced::Alignment::Center),
    )
    .padding([6, 12])
    .class(cosmic::theme::Container::custom(move |_| {
        cosmic::widget::container::Style {
            background: Some(palette.raised.into()),
            border: cosmic::iced::Border {
                radius: 16.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "halcyon-shelf-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
    fn file(dir: &Path, name: &str, bytes: usize) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, vec![b'x'; bytes]).unwrap();
        path
    }

    #[test]
    fn shelf_uri_lists_keep_local_files_and_web_links_only() {
        let list = b"# from a file manager\r\nfile:///home/me/My%20Report.pdf\r\n\
            file://localhost/tmp/a.png\r\nfile://elsewhere/tmp/b.png\r\n\
            https://example.com/docs/guide?x=1\r\nmailto:me@example.com\r\n\
            file:///home/me/My%20Report.pdf\r\n\r\nrelative/path\nfile:///caf%C3%A9.txt";
        assert_eq!(
            parse_uri_list(list),
            vec![
                Target::Path("/home/me/My Report.pdf".into()),
                Target::Path("/tmp/a.png".into()),
                Target::Url("https://example.com/docs/guide?x=1".into()),
                Target::Path("/café.txt".into()),
            ]
        );
        // Names that are not text, and binary rubbish, are left out.
        assert!(parse_uri_list(b"file:///tmp/%FF%FE").is_empty());
        assert!(parse_uri_list(&[0xff, 0xfe, 0x00]).is_empty());
        assert_eq!(link_name("https://www.example.com/a/report%20one.pdf"), "report one.pdf");
        assert_eq!(link_name("https://www.example.com/"), "example.com");
        assert_eq!(link_host("https://user@www.example.com:8/x"), Some("example.com:8"));
    }

    #[test]
    fn shelf_keeps_newest_first_bounded_and_without_duplicates() {
        let dir = temp("bounds");
        let mut shelf = Shelf::at(None);
        let paths: Vec<PathBuf> = (0..30)
            .map(|i| file(&dir, &format!("f{i}.txt"), i))
            .collect();
        assert_eq!(shelf.add(vec![Target::Path(paths[0].clone())]), 1);
        assert_eq!(
            shelf.add(paths[1..].iter().cloned().map(Target::Path).collect()),
            29
        );
        assert_eq!(shelf.items.len(), MAX_ITEMS);
        // A drop keeps its own order at the top; the oldest fell off.
        assert_eq!(shelf.items[0].path(), Some(paths[1].as_path()));
        assert!(shelf.items.iter().all(|i| i.path() != Some(paths[0].as_path())));
        // The same file again moves up instead of doubling.
        shelf.add(vec![Target::Path(paths[10].clone())]);
        assert_eq!(shelf.items.len(), MAX_ITEMS);
        assert_eq!(shelf.items[0].path(), Some(paths[10].as_path()));
        assert_eq!(shelf.items[0].size, Some(10));
        // A file that is not there is never added.
        assert_eq!(shelf.add(vec![Target::Path(dir.join("missing"))]), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn shelf_list_round_trips_as_references_only() {
        let dir = temp("store");
        let store = dir.join("runtime").join("halcyon").join("shelf.json");
        let a = file(&dir, "a.pdf", 300);
        let folder = dir.join("Projects");
        std::fs::create_dir_all(&folder).unwrap();
        let mut shelf = Shelf::at(Some(store.clone()));
        assert!(shelf.items.is_empty());
        shelf.add(vec![
            Target::Path(a.clone()),
            Target::Path(folder.clone()),
            Target::Url("https://example.com/x".into()),
        ]);
        shelf.save().unwrap();
        let written = std::fs::read_to_string(&store).unwrap();
        // Paths and links, never what the files hold.
        assert!(!written.contains("xxx"));
        assert!(written.contains("\"path\"") && written.contains("\"url\""));
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&store).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let again = Shelf::at(Some(store.clone()));
        assert_eq!(
            again.items.iter().map(|i| i.target.clone()).collect::<Vec<_>>(),
            shelf.items.iter().map(|i| i.target.clone()).collect::<Vec<_>>()
        );
        assert!(again.items[1].folder && again.items[1].detail() == "Folder");
        assert_eq!(again.items[0].detail(), "300 B");
        assert_eq!(again.items[2].detail(), "example.com");
        // A vanished file is gone on the next load.
        std::fs::remove_file(&a).unwrap();
        assert_eq!(Shelf::at(Some(store.clone())).items.len(), 2);
        // A damaged or oversized store reads as empty.
        std::fs::write(&store, b"{not json").unwrap();
        assert!(Shelf::at(Some(store.clone())).items.is_empty());
        std::fs::write(&store, vec![b' '; STORE_MAX as usize + 1]).unwrap();
        assert!(Shelf::at(Some(store)).items.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn shelf_prunes_vanished_files_and_keeps_the_selection_in_range() {
        let dir = temp("prune");
        let a = file(&dir, "a.txt", 1);
        let b = file(&dir, "b.txt", 2);
        let mut shelf = Shelf::at(None);
        shelf.add(vec![Target::Path(a.clone()), Target::Path(b.clone())]);
        shelf.selected = 1;
        std::fs::remove_file(&b).unwrap();
        assert!(shelf.prune());
        assert_eq!(shelf.items.len(), 1);
        assert_eq!(shelf.selected, 0);
        assert!(!shelf.prune());
        assert!(shelf.remove(0));
        assert!(!shelf.remove(0));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn shelf_drag_all_preserves_file_order_and_escapes_names() {
        let items = [
            Item::new(Target::Path("/tmp/Meeting notes".into())),
            Item::new(Target::Path("/tmp/Plan #2.txt".into())),
        ];
        let files = Files::for_drag(&items);
        let bytes = files.as_bytes(URI_LIST).unwrap();
        assert_eq!(bytes.as_ref(), b"file:///tmp/Meeting%20notes\r\nfile:///tmp/Plan%20%232.txt\r\n");
        assert_eq!(parse_uri_list(&bytes), items.map(|i| i.target));
        assert!(files.as_bytes("x-special/gnome-copied-files").is_none());
    }

    #[test]
    fn shelf_offers_files_as_a_file_manager_pastes_them() {
        let item = Item::new(Target::Path("/tmp/My File.png".into()));
        let copied = Files::of(&item, true);
        assert!(copied.available().contains(&"x-special/gnome-copied-files".to_owned()));
        assert_eq!(
            copied.as_bytes(URI_LIST).unwrap().as_ref(),
            b"file:///tmp/My%20File.png\r\n"
        );
        assert_eq!(
            copied.as_bytes("x-special/gnome-copied-files").unwrap().as_ref(),
            b"copy\nfile:///tmp/My%20File.png"
        );
        assert_eq!(copied.as_bytes("text/plain").unwrap().as_ref(), b"/tmp/My File.png");
        let dragged = Files::of(&item, false);
        assert!(!dragged.available().contains(&"x-special/gnome-copied-files".to_owned()));
        let link = Files::of(&Item::new(Target::Url("https://example.com".into())), true);
        assert_eq!(link.as_bytes("text/plain").unwrap().as_ref(), b"https://example.com");
        assert!(link.as_bytes("x-special/gnome-copied-files").is_none());
        assert_eq!(item.icon(), "image-x-generic-symbolic");
        assert!(valid_id("a1_b2") && !valid_id("../x") && !valid_id(""));
    }

    fn targets(changed: &Changed) -> Vec<Target> {
        changed.items.iter().map(|i| i.target.clone()).collect()
    }

    #[test]
    fn d8_islands_on_two_monitors_merge_into_one_list() {
        let dir = temp("d8-merge");
        let store = dir.join("run").join("shelf.json");
        let a = file(&dir, "a.txt", 1);
        let b = file(&dir, "b.txt", 2);
        // Each island starts from what it last saw: nothing.
        let left = change_stored(
            Some(&store),
            Vec::new(),
            Change::Add(vec![Target::Path(a.clone())]),
        )
        .unwrap();
        assert_eq!(left.added, 1);
        let right = change_stored(
            Some(&store),
            Vec::new(),
            Change::Add(vec![Target::Path(b.clone())]),
        )
        .unwrap();
        // The second write kept the first island's file instead of replacing it.
        assert_eq!(
            targets(&right),
            vec![Target::Path(b.clone()), Target::Path(a.clone())]
        );
        // Removing on one monitor leaves what the other added.
        let left = change_stored(
            Some(&store),
            left.items,
            Change::Remove(Target::Path(a.clone())),
        )
        .unwrap();
        assert_eq!(targets(&left), vec![Target::Path(b.clone())]);
        assert_eq!(
            targets(&change_stored(Some(&store), Vec::new(), Change::Refresh).unwrap()),
            vec![Target::Path(b)]
        );
        // No temporary files are left beside the list.
        let names: Vec<_> = std::fs::read_dir(store.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert!(
            names
                .iter()
                .all(|n| n == "shelf.json" || n == "shelf.json.lock"),
            "{names:?}"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn d8_changes_made_at_the_same_time_all_land() {
        let dir = temp("d8-race");
        let store = dir.join("shelf.json");
        let files: Vec<_> = (0..12)
            .map(|i| file(&dir, &format!("{i}.txt"), i + 1))
            .collect();
        let threads: Vec<_> = files
            .iter()
            .cloned()
            .map(|path| {
                let store = store.clone();
                std::thread::spawn(move || {
                    for _ in 0..3 {
                        change_stored(
                            Some(&store),
                            Vec::new(),
                            Change::Add(vec![Target::Path(path.clone())]),
                        )
                        .unwrap();
                    }
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        let kept = targets(&change_stored(Some(&store), Vec::new(), Change::Refresh).unwrap());
        assert_eq!(kept.len(), files.len());
        for path in files {
            assert!(kept.contains(&Target::Path(path)));
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn d11_a_file_that_cannot_be_looked_at_now_stays_on_the_shelf() {
        if unsafe { libc::geteuid() } == 0 {
            return;
        }
        use std::os::unix::fs::PermissionsExt;
        let dir = temp("d11-unsure");
        let store = dir.join("shelf.json");
        let locked = dir.join("locked");
        std::fs::create_dir(&locked).unwrap();
        let inside = file(&locked, "inside.txt", 5);
        let gone = dir.join("gone.txt");
        let kept = change_stored(
            Some(&store),
            Vec::new(),
            Change::Add(vec![Target::Path(inside.clone()), Target::Path(gone)]),
        )
        .unwrap();
        assert_eq!(targets(&kept), vec![Target::Path(inside.clone())]);
        // The folder is shut for a moment: the file is not gone.
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        let shut = change_stored(Some(&store), Vec::new(), Change::Refresh);
        let reopened = Shelf::at(Some(store.clone()));
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(targets(&shut.unwrap()), vec![Target::Path(inside.clone())]);
        assert_eq!(reopened.items.len(), 1);
        // A list that can't be read just now is never written over.
        std::fs::set_permissions(&store, std::fs::Permissions::from_mode(0o000)).unwrap();
        let refused = change_stored(Some(&store), Vec::new(), Change::Clear);
        std::fs::set_permissions(&store, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert!(refused.is_err());
        assert_eq!(Shelf::at(Some(store)).items.len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn d11_changes_run_off_the_calling_thread_in_order() {
        let dir = temp("d11-worker");
        let store = dir.join("shelf.json");
        let a = file(&dir, "a.txt", 1);
        let b = file(&dir, "b.txt", 1);
        let caller = std::thread::current().id();
        let (seen, ran_on) = std::sync::mpsc::channel();
        worker()
            .lock()
            .unwrap()
            .send(Box::new(move || {
                let _ = seen.send(std::thread::current().id());
            }))
            .unwrap();
        assert_ne!(ran_on.recv().unwrap(), caller);
        let first = change_later(
            Some(store.clone()),
            Vec::new(),
            Change::Add(vec![Target::Path(a.clone())]),
        );
        let second = change_later(
            Some(store.clone()),
            Vec::new(),
            Change::Add(vec![Target::Path(b.clone())]),
        );
        let third = change_later(
            Some(store.clone()),
            Vec::new(),
            Change::Remove(Target::Path(a)),
        );
        let (_, _, last) = cosmic::iced::futures::executor::block_on(async {
            (first.await, second.await, third.await.unwrap())
        });
        assert_eq!(targets(&last), vec![Target::Path(b)]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
