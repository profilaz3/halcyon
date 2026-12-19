//! A visible, opt-in, session-only clipboard history. Never read the old
//! selection on start or resume, primary selection, or a sensitive offer.
use cosmic::iced::{Subscription, clipboard::mime::AsMimeTypes, futures::SinkExt};
use cosmic::widget::image::Handle;
use serde::{Deserialize, Serialize};
use std::{borrow::Cow, sync::Arc};

mod wayland;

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
    fn decode(bytes: Vec<u8>, png: bool) -> Option<Self> {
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

impl AsMimeTypes for Clip {
    fn available(&self) -> Cow<'static, [String]> {
        Cow::Owned(match self {
            Self::Text(_) => vec!["text/plain;charset=utf-8".into(), "text/plain".into()],
            Self::Png { .. } => vec!["image/png".into()],
        })
    }
    fn as_bytes(&self, mime: &str) -> Option<Cow<'static, [u8]>> {
        match (self, mime) {
            (Self::Text(text), "text/plain" | "text/plain;charset=utf-8") => {
                Some(Cow::Owned(text.as_bytes().to_vec()))
            }
            (Self::Png { bytes, .. }, "image/png") => Some(Cow::Owned(bytes.to_vec())),
            _ => None,
        }
    }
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
    pub fn clear(&mut self) {
        self.items.clear();
        self.copied = None;
        self.generation = self.generation.wrapping_add(1);
    }
    pub fn listening(&self) -> bool {
        !self.paused && !self.private
    }
}

pub fn subscription(generation: u64) -> Subscription<(u64, Event)> {
    Subscription::run_with(generation, |id| {
        let id = *id;
        cosmic::iced::stream::channel(2, async move |mut out| {
            let (tx, mut rx) = tokio::sync::mpsc::channel(2);
            // Dropping this subscription also closes the Wayland socket.
            let observe = wayland::observe(tx);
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
