//! Read an adjacent, timed UTF-8 lyric file only after a request for the
//! current local track. Paths and complete sheets live on the desktop side.
use serde::{Deserialize, Serialize};
use std::{fs, io::Read, os::unix::fs::OpenOptionsExt, path::PathBuf};

const BYTES: u64 = 256 * 1024;
const LINES: usize = 4096;
const CHARS: usize = 180;

#[derive(Clone, Eq, PartialEq)]
pub(crate) struct LocalTrack(PathBuf);

impl std::fmt::Debug for LocalTrack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Local track")
    }
}
impl LocalTrack {
    pub(crate) fn from_uri(uri: &str) -> Option<Self> {
        crate::tools::music::local_audio(uri).map(Self)
    }
    pub(super) fn load(&self) -> Option<Sheet> {
        if !fs::symlink_metadata(&self.0).ok()?.is_file() {
            return None;
        }
        let path = self.0.with_extension("lrc");
        let meta = fs::symlink_metadata(&path).ok()?;
        if !meta.is_file() || meta.len() > BYTES {
            return None;
        }
        let file = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path)
            .ok()?;
        if !file.metadata().ok()?.is_file() {
            return None;
        }
        let mut body = String::new();
        file.take(BYTES + 1).read_to_string(&mut body).ok()?;
        if body.len() as u64 > BYTES {
            return None;
        }
        Sheet::parse(&body)
    }
}

/// These are the only lines shown together. The end is exclusive, enabling
/// the panel to request a new pair only on a line boundary or a seek.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Excerpt {
    pub from_ms: i64,
    pub to_ms: i64,
    pub line: String,
    pub next: String,
}

pub(super) struct Sheet(Vec<(i64, String)>);
impl Sheet {
    fn parse(text: &str) -> Option<Self> {
        let mut offset = 0i64;
        let mut lines = Vec::new();
        for line in text.trim_start_matches('\u{feff}').lines() {
            let mut rest = line.trim();
            if let Some(value) = rest
                .strip_prefix("[offset:")
                .and_then(|s| s.strip_suffix(']'))
            {
                offset = value
                    .trim()
                    .parse::<i64>()
                    .unwrap_or(0)
                    .clamp(-600_000, 600_000);
                continue;
            }
            let mut times = Vec::new();
            while let Some((tag, more)) = rest.strip_prefix('[').and_then(|s| s.split_once(']')) {
                let Some(at) = timestamp(tag) else { break };
                if lines.len() + times.len() == LINES {
                    return None;
                }
                times.push(at);
                rest = more;
            }
            if times.is_empty() {
                continue;
            }
            let value = rest
                .trim()
                .chars()
                .filter(|ch| !ch.is_control())
                .take(CHARS)
                .collect::<String>();
            lines.extend(times.into_iter().map(|t| (t, value.clone())));
        }
        if lines.iter().all(|(_, v)| v.is_empty()) {
            return None;
        }
        for (at, _) in &mut lines {
            *at = (*at - offset).max(0);
        }
        lines.sort_by_key(|(t, _)| *t);
        Some(Self(lines))
    }
    pub(super) fn excerpt(&self, at: i64) -> Excerpt {
        let i = self.0.partition_point(|(time, _)| *time <= at);
        let line = i.checked_sub(1).and_then(|j| self.0.get(j));
        let next = self.0.get(i);
        Excerpt {
            from_ms: line.map_or(0, |v| v.0),
            to_ms: next.map_or(i64::MAX, |v| v.0),
            line: line.map(|v| v.1.clone()).unwrap_or_default(),
            next: next.map(|v| v.1.clone()).unwrap_or_default(),
        }
    }
}

fn timestamp(s: &str) -> Option<i64> {
    let (m, s) = s.split_once(':')?;
    let (s, ms) = s.split_once('.').unwrap_or((s, ""));
    if ![m, s, ms]
        .iter()
        .all(|v| v.bytes().all(|ch| ch.is_ascii_digit()))
        || ms.len() > 3
        || s.len() != 2
    {
        return None;
    }
    let minutes = m.parse::<i64>().ok()?;
    let seconds = s.parse::<i64>().ok()?;
    if seconds > 59 || minutes > 1440 {
        return None;
    }
    let fraction = ms.parse::<i64>().unwrap_or(0) * 10_i64.pow(3 - ms.len() as u32);
    Some((minutes * 60 + seconds) * 1000 + fraction)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timed_lines_cover_offsets_repeats_breaks_and_backwards_seeks() {
        let sheet=Sheet::parse("\u{feff}[ar:Fixture]\n[00:11.2]One\n[00:19.345][00:39.34]Two\n[00:30.00]\n[offset:+200]\n[00:70.1]bad").unwrap();
        assert_eq!(sheet.excerpt(10999).line, "");
        assert_eq!(sheet.excerpt(10999).next, "One");
        assert_eq!(sheet.excerpt(11000).to_ms, 19145);
        assert_eq!(sheet.excerpt(19145).line, "Two");
        assert_eq!(sheet.excerpt(31110).line, "");
        assert_eq!(sheet.excerpt(39140).line, "Two");
        assert_eq!(sheet.excerpt(12000).line, "One");
        assert!(Sheet::parse("[ar:Only tags]\n[00:05.00]").is_none());
        assert!(Sheet::parse(&"[01:02.3]repeat\n".repeat(LINES + 1)).is_none());
    }

    #[test]
    fn sidecars_are_bounded_regular_files_next_to_local_audio_only() {
        for uri in [
            "https://example.com/song.mp3",
            "file://host/song.mp3",
            "file:///tmp/unrelated.json",
            "file:///tmp/song.mp3?x",
            "file:///tmp/.hidden.mp3",
        ] {
            assert!(LocalTrack::from_uri(uri).is_none());
        }
        let root =
            std::env::temp_dir().join(format!("halcyon-lrc-{:x}", getrandom::u64().unwrap()));
        fs::create_dir(&root).unwrap();
        let track = root.join("A song.flac");
        let uri = reqwest::Url::from_file_path(&track).unwrap();
        let source = LocalTrack::from_uri(uri.as_str()).unwrap();
        let words = track.with_extension("lrc");
        fs::write(&words, b"[00:01.00]A line").unwrap();
        assert!(source.load().is_none());
        fs::write(&track, b"fixture").unwrap();
        assert_eq!(source.load().unwrap().excerpt(1200).line, "A line");
        fs::write(&words, vec![b' '; BYTES as usize + 1]).unwrap();
        assert!(source.load().is_none());
        fs::remove_file(&words).unwrap();
        std::os::unix::fs::symlink(&track, &words).unwrap();
        assert!(source.load().is_none());
        fs::remove_dir_all(root).unwrap();
    }
}
