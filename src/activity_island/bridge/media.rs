//! The expanded player borrows the existing output monitor. Each panel gets
//! compact frames only during the visit. The ordinary snapshot stays idle.
use super::{Snapshot, lyrics};
use serde::{Deserialize, Serialize};
use tokio::sync::watch;

pub const BARS: usize = 24;
pub type Levels = [u8; BARS];

pub(super) fn compress(bins: &[f32; crate::tools::visualizer::BINS]) -> Levels {
    std::array::from_fn(|i| (bins[i * 2].max(bins[i * 2 + 1]).clamp(0., 1.) * 255.).round() as u8)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, tag = "media", rename_all = "snake_case")]
pub enum Reply {
    Levels {
        key: String,
        bars: Levels,
    },
    Lyrics {
        key: String,
        lines: Option<lyrics::Excerpt>,
    },
}

#[derive(Default)]
pub(super) struct Visit {
    key: Option<String>,
    feed: Option<watch::Receiver<Levels>>,
    sheet: Option<lyrics::Sheet>,
}

impl Snapshot {
    pub fn active_track(&self) -> Option<&str> {
        self.music
            .as_ref()
            .filter(|_| self.preferences.media && !self.music_problem && self.quiet == Some(false))
            .map(|m| m.key.as_str())
    }
    pub fn show_levels(&self) -> bool {
        self.active_track().is_some()
            && self.music_levels
            && !self.reduced_motion
            && self.music.as_ref().is_some_and(|m| m.playing)
    }
}

impl Visit {
    pub(super) fn listening(&self) -> bool {
        self.feed.is_some()
    }

    pub(super) fn sync(&mut self, snapshot: &Snapshot, levels: &watch::Sender<Levels>) {
        if self.key.is_none() || self.key.as_deref() != snapshot.active_track() {
            *self = Self::default();
            return;
        }
        if !snapshot.show_levels() {
            self.feed = None;
        } else if self.feed.is_none() {
            self.feed = Some(levels.subscribe());
        }
        if !snapshot.music_local {
            self.sheet = None;
        }
    }

    pub(super) async fn request(
        &mut self,
        snapshot: &Snapshot,
        levels: &watch::Sender<Levels>,
        key: Option<String>,
        lyrics_at: Option<i64>,
    ) -> Option<Reply> {
        if self.key != key {
            *self = Self {
                key,
                ..Default::default()
            };
        }
        self.sync(snapshot, levels);
        let key = self.key.clone()?;
        let Some(at) = lyrics_at else {
            self.sheet = None;
            return None;
        };
        if snapshot.music_local
            && self.sheet.is_none()
            && let Some(path) = snapshot.local_track.clone()
        {
            self.sheet = tokio::task::spawn_blocking(move || path.load())
                .await
                .ok()
                .flatten();
        }
        let lines = self.sheet.as_ref().map(|sheet| sheet.excerpt(at.max(0)));
        Some(Reply::Lyrics { key, lines })
    }
    pub(super) async fn frame(&mut self) -> Reply {
        if let (Some(key), Some(receiver)) = (&self.key, &mut self.feed)
            && receiver.changed().await.is_ok()
        {
            return Reply::Levels {
                key: key.clone(),
                bars: *receiver.borrow_and_update(),
            };
        }
        std::future::pending().await
    }
}
