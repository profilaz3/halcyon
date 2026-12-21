//! A visible, opt-in, session-only clipboard history. Never read the old
//! selection on start or resume, primary selection, or a sensitive offer.
use cosmic::iced::{Subscription, futures::SinkExt};
use cosmic::widget::image::Handle;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

mod wayland;
pub(crate) use wayland::paste;

pub const CAPACITY: usize = 10;
const IMAGE_LIMIT: usize = 2 * 1024 * 1024;
const TEXT_LIMIT: usize = 16 * 1024;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Preferences {
    pub enabled: bool,
    pub show_preview: bool,
    pub capture: bool,
}

#[derive(Clone)]
pub enum Clip {
    Text(Arc<str>),
    Png {
        bytes: Arc<[u8]>,
        preview: Handle,
        width: u32,
        height: u32,
    },
}
impl Clip {
    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Text(a), Self::Text(b)) => a == b,
            (Self::Png { bytes: a, .. }, Self::Png { bytes: b, .. }) => a == b,
            _ => false,
        }
    }
    /// A single-line editor cannot safely round-trip arbitrary clipboard content.
    pub fn editable_note(&self) -> Option<&str> {
        match self {
            Self::Text(text) if text.chars().count() <= 2000 && !text.contains(['\n', '\r']) => {
                Some(text)
            }
            _ => None,
        }
    }
    pub fn label(&self) -> String {
        match self {
            Self::Text(s) => s
                .lines()
                .find(|s| !s.trim().is_empty())
                .unwrap_or_default()
                .trim()
                .chars()
                .take(108)
                .collect(),
            Self::Png { width, height, .. } => format!("Image · {width} × {height}"),
        }
    }
    pub(crate) fn decode(bytes: Vec<u8>, png: bool) -> Option<Self> {
        if png {
            if bytes.len() > IMAGE_LIMIT {
                return None;
            }
            let mut reader = image::ImageReader::with_format(
                std::io::Cursor::new(&bytes),
                image::ImageFormat::Png,
            );
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(4096);
            limits.max_image_height = Some(4096);
            limits.max_alloc = Some(64 * 1024 * 1024);
            reader.limits(limits);
            let image = reader.decode().ok()?;
            let preview = image.thumbnail(80, 64).to_rgba8();
            return Some(Self::Png {
                bytes: bytes.into(),
                width: image.width(),
                height: image.height(),
                preview: Handle::from_rgba(preview.width(), preview.height(), preview.into_raw()),
            });
        }
        let text = String::from_utf8(bytes).ok()?;
        if text.len() > TEXT_LIMIT
            || text.trim().is_empty()
            || text.contains('\0')
            || likely_secret(&text)
        {
            return None;
        }
        Some(Self::Text(text.into()))
    }
}

/// A deliberate drop accepts one local image or a plain-text selection.
/// Check the file type and limit the read before decoding a dragged file.
pub(crate) fn from_drop(mime: &str, data: Vec<u8>) -> Option<Clip> {
    let (data, format) = match mime {
        "text/plain" | "text/plain;charset=utf-8" | "UTF8_STRING" => {
            return Clip::decode(data, false);
        }
        "image/png" => return Clip::decode(data, true),
        "image/jpeg" if data.len() <= IMAGE_LIMIT => (data, image::ImageFormat::Jpeg),
        "text/uri-list" if data.len() <= TEXT_LIMIT => {
            use std::io::Read;
            let text = std::str::from_utf8(&data).ok()?;
            let mut items = text
                .lines()
                .filter(|s| !s.starts_with('#') && !s.trim().is_empty());
            let url = reqwest::Url::parse(items.next()?).ok()?;
            if items.next().is_some() {
                return None;
            }
            if matches!(url.scheme(), "http" | "https") {
                return Clip::decode(url.as_str().as_bytes().to_vec(), false);
            }
            let path = url.to_file_path().ok()?;
            let metadata = std::fs::symlink_metadata(&path).ok()?;
            if !metadata.is_file() || metadata.len() > IMAGE_LIMIT as u64 {
                return None;
            }
            let file = std::fs::File::open(path).ok()?;
            let mut bytes = Vec::new();
            file.take(IMAGE_LIMIT as u64 + 1)
                .read_to_end(&mut bytes)
                .ok()?;
            if bytes.len() > IMAGE_LIMIT {
                return None;
            }
            let format = image::guess_format(&bytes).ok()?;
            (bytes, format)
        }
        _ => return None,
    };
    if format == image::ImageFormat::Png {
        return Clip::decode(data, true);
    }
    if format != image::ImageFormat::Jpeg {
        return None;
    }
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(data), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let photo = reader.decode().ok()?;
    let mut output = std::io::Cursor::new(Vec::new());
    photo.write_to(&mut output, image::ImageFormat::Png).ok()?;
    Clip::decode(output.into_inner(), true)
}

// Extra guard for common unmarked secrets. Apps must still flag sensitive
// offers. Arbitrary unmarked plaintext cannot be reliably classified.
fn likely_secret(text: &str) -> bool {
    let text = text.trim();
    let lower = text.to_ascii_lowercase();
    if [
        "private key-----",
        "authorization:",
        "password=",
        "password:",
        "api_key=",
        "bearer ",
        "github_pat_",
        "ghp_",
        "gho_",
        "sk-",
        "xoxb-",
        "access_token=",
        "token=",
    ]
    .iter()
    .any(|s| lower.contains(s))
    {
        return true;
    }
    if let Ok(url) = reqwest::Url::parse(text)
        && matches!(url.scheme(), "http" | "https")
    {
        return url.password().is_some()
            || !url.username().is_empty()
            || url.query_pairs().any(|(k, _)| {
                matches!(
                    k.to_ascii_lowercase().as_str(),
                    "key" | "auth" | "sig" | "signature" | "token" | "code"
                )
            });
    }
    let b = text.as_bytes();
    if (4..=10).contains(&b.len()) && b.iter().all(u8::is_ascii_digit) {
        return true;
    }
    !text.contains(char::is_whitespace)
        && b.len() >= 8
        && b.iter().any(u8::is_ascii_digit)
        && b.iter().any(u8::is_ascii_alphabetic)
        && (b.len() >= 22
            || b.iter().any(u8::is_ascii_uppercase)
            || b.iter().any(u8::is_ascii_punctuation))
}

impl Clip {
    fn mimes(&self) -> &'static [&'static str] {
        match self {
            Self::Text(_) => &["text/plain;charset=utf-8", "text/plain", "UTF8_STRING"],
            Self::Png { .. } => &["image/png"],
        }
    }
    fn bytes(&self, mime: &str) -> Option<&[u8]> {
        self.mimes().contains(&mime).then(|| match self {
            Self::Text(text) => text.as_bytes(),
            Self::Png { bytes, .. } => bytes.as_ref(),
        })
    }
}

/// A layer surface often has no keyboard serial. A data-control source
/// owns the selection without moving focus away from the destination app.
#[derive(Clone)]
struct Selection {
    ticket: u64,
    entry: u64,
    clip: Clip,
}

impl std::hash::Hash for Selection {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        // No clipboard bytes or thumbnails in the subscription identity.
        self.ticket.hash(state);
    }
}

#[derive(Clone, Copy)]
pub enum Status {
    Accepted,
    Replaced,
    Failed,
}

#[derive(Clone)]
pub enum Event {
    Ready,
    Unsupported,
    Item(Clip),
}

pub struct History {
    pub items: Vec<(u64, Clip)>,
    pub paused: bool,
    pub private: bool,
    pub supported: Option<bool>,
    pub generation: u64,
    pub copied: Option<u64>,
    pub copy_failed: bool,
    selection: Option<Selection>,
    serial: u64,
}
impl Default for History {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            paused: false,
            private: true,
            supported: None,
            generation: 0,
            copied: None,
            copy_failed: false,
            selection: None,
            serial: 0,
        }
    }
}

impl History {
    pub fn push(&mut self, clip: Clip) {
        if self.private || self.paused {
            return;
        }
        if self.items.first().is_some_and(|(_, c)| c.same(&clip)) {
            return;
        }
        self.items.retain(|(_, c)| !c.same(&clip));
        self.serial = self.serial.wrapping_add(1);
        self.items.insert(0, (self.serial, clip));
        self.items.truncate(CAPACITY);
        self.copied = None;
    }
    pub fn select(&mut self, id: u64) -> bool {
        if self.private {
            return false;
        }
        let Some(index) = self.items.iter().position(|(key, _)| *key == id) else {
            return false;
        };
        let item = self.items.remove(index);
        self.serial = self.serial.wrapping_add(1);
        self.selection = Some(Selection {
            ticket: self.serial,
            entry: id,
            clip: item.1.clone(),
        });
        self.items.insert(0, item);
        self.copy_failed = false;
        self.copied = None;
        true
    }

    pub fn status(&mut self, ticket: u64, status: Status) {
        let Some(active) = self.selection.as_ref().filter(|s| s.ticket == ticket) else {
            return;
        };
        match status {
            Status::Accepted => self.copied = Some(active.entry),
            Status::Failed | Status::Replaced => {
                self.copy_failed = matches!(status, Status::Failed);
                self.copied = None;
                self.selection = None;
            }
        }
    }

    pub fn source(&self) -> Option<Subscription<(u64, Status)>> {
        // Pausing collection does not prevent a deliberate copy of a saved item.
        Some(Subscription::run_with(self.selection.clone()?, |s| {
            let Selection { ticket, clip, .. } = s.clone();
            cosmic::iced::stream::channel(2, async move |mut out| {
                let (tx, mut rx) = tokio::sync::mpsc::channel(1);
                let publish = wayland::run(tx, Some(clip));
                tokio::pin!(publish);
                let accepted = tokio::select! {
                    _ = &mut publish => false,
                    event = rx.recv() => matches!(event,Some(Event::Ready)),
                };
                if !accepted {
                    let _ = out.send((ticket, Status::Failed)).await;
                    return;
                }
                if out.send((ticket, Status::Accepted)).await.is_ok() {
                    publish.await;
                    let _ = out.send((ticket, Status::Replaced)).await;
                }
            })
        }))
    }

    pub fn remove(&mut self, id: u64) {
        self.items.retain(|(key, _)| *key != id);
        if self.selection.as_ref().is_some_and(|s| s.entry == id) {
            self.selection = None;
            self.copied = None;
        }
    }
    pub fn clear(&mut self) {
        self.items.clear();
        self.copied = None;
        self.selection = None;
        self.copy_failed = false;
        self.generation = self.generation.wrapping_add(1);
    }
    pub fn listening(&self, sharing: bool) -> bool {
        !sharing && !self.paused && !self.private
    }
}

pub fn subscription(generation: u64) -> Subscription<(u64, Event)> {
    Subscription::run_with(generation, |id| {
        let id = *id;
        cosmic::iced::stream::channel(2, async move |mut out| {
            let (tx, mut rx) = tokio::sync::mpsc::channel(2);
            // Dropping this subscription also closes the Wayland socket.
            let observe = wayland::run(tx, None);
            tokio::pin!(observe);
            loop {
                tokio::select! {
                    _ = &mut observe => break,
                    event = rx.recv() => {
                        let Some(event)=event else { break; };
                        if out.send((id,event)).await.is_err() { return; }
                    }
                }
            }
            let _ = out.send((id, Event::Unsupported)).await;
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manual_drops_accept_one_item_and_apply_clipboard_limits() {
        let uri = |s: &str| from_drop("text/uri-list", s.as_bytes().to_vec());
        assert!(
            matches!(uri("# note\r\nhttps://example.org/a\r\n"), Some(Clip::Text(s)) if s.as_ref() == "https://example.org/a")
        );
        assert!(uri("https://example.org/a\nhttps://example.org/b").is_none());
        assert!(uri("https://example.org/a?token=redacted").is_none());
        assert!(uri("file:///dev/null").is_none());
        assert!(from_drop("text/plain", vec![b' '; TEXT_LIMIT + 1]).is_none());
        assert!(from_drop("image/jpeg", vec![1, 2, 3]).is_none());
        assert!(from_drop("text/html", b"<b>ABC</b>".to_vec()).is_none());
    }

    #[test]
    fn clipboard_rejects_unmarked_secret_shapes_and_oversized_values() {
        for item in [
            "123456",
            "aTestPass9!",
            "https://example.org/a?token=redacted",
            "a\0b",
            "    ",
            "Authorization: Bearer test",
        ] {
            assert!(Clip::decode(item.as_bytes().to_vec(), false).is_none());
        }
        assert!(Clip::decode(vec![b'x'; TEXT_LIMIT + 1], false).is_none());
        assert!(Clip::decode(b"https://example.org/photos".to_vec(), false).is_some());
        assert!(Clip::decode(vec![0; 100], true).is_none());
    }
    #[test]
    fn copying_waits_for_the_owner_and_rejects_outdated_replies() {
        let mut h = History::default();
        h.private = false;
        for text in ["First", "Second"] {
            h.push(Clip::Text(text.into()));
        }
        let first = h.items[1].0;
        let second = h.items[0].0;
        h.paused = true;
        assert!(h.select(first));
        assert!(h.copied.is_none());
        let old = h.selection.as_ref().unwrap().ticket;
        assert!(h.select(second));
        let current = h.selection.as_ref().unwrap().ticket;
        h.status(old, Status::Accepted);
        assert!(h.copied.is_none());
        h.status(current, Status::Accepted);
        h.status(old, Status::Replaced);
        assert_eq!(h.copied, Some(second));
        h.remove(first);
        assert!(h.source().is_some());
        h.remove(second);
        assert!(h.source().is_none());
        assert!(h.copied.is_none());
        h.paused = false;
        h.push(Clip::Text("New".into()));
        h.private = true;
        assert!(!h.select(h.items[0].0));
        h.private = false;
        assert!(h.select(h.items[0].0));
        h.status(h.selection.as_ref().unwrap().ticket, Status::Failed);
        assert!(h.copy_failed && h.copied.is_none());
        h.clear();
        assert!(h.source().is_none());
        assert!(h.items.is_empty());
    }

    #[test]
    fn clipboard_starts_private_and_limits_history() {
        let mut h = History::default();
        h.push(Clip::Text("hidden".into()));
        assert!(h.items.is_empty());
        h.private = false;
        for i in 0..15 {
            h.push(Clip::Text(format!("Note {i}").into()));
        }
        h.push(Clip::Text("Note 8".into()));
        assert_eq!(h.items.len(), CAPACITY);
        assert_eq!(h.items[0].1.label(), "Note 8");
        h.paused = true;
        h.clear();
        h.push(Clip::Text("ignored".into()));
        assert!(h.items.is_empty());
    }
}
