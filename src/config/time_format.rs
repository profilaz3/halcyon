//! Which hours times use: the format chosen in Halcyon or, until one is
//! chosen there, COSMIC's own "24-hour time" (ADR 0067).
use super::{ClockPreferences, Config, read_config_text};
use crate::desktop::{DesktopStore, applets::clock::Clock};
use cosmic::iced::Subscription;
use std::path::{Path, PathBuf};

impl ClockPreferences {
    /// Whether times read 14:05 rather than 2:05 PM.
    pub fn is_24h(&self) -> bool {
        self.format_24h.unwrap_or(self.cosmic_24h)
    }
}

impl Config {
    /// Reads COSMIC's format again and says whether the times changed.
    /// While it can't be read, the last one stays.
    pub fn refresh_cosmic_clock(&mut self) -> Result<bool, String> {
        self.follow_cosmic_clock(&DesktopStore::from_env().map_err(|error| error.to_string())?)
    }
    pub(crate) fn follow_cosmic_clock(&mut self, store: &DesktopStore) -> Result<bool, String> {
        let before = self.clock.is_24h();
        self.clock.cosmic_24h = Clock::military(store).map_err(|error| error.to_string())?;
        Ok(self.clock.is_24h() != before)
    }

    /// Wakes when COSMIC's format may have changed. It sleeps while a format
    /// is chosen in Halcyon.
    pub fn cosmic_clock_subscription(&self) -> Subscription<()> {
        match cosmic_file() {
            Some(file) if self.clock.format_24h.is_none() => {
                crate::watch::read_only_files(vec![file.to_owned()])
            }
            _ => Subscription::none(),
        }
    }
}

/// The format every time uses, for a process that doesn't keep the whole
/// configuration (the Activity island in the panel).
pub fn saved_format_24h() -> bool {
    let cosmic = DesktopStore::from_env().and_then(|store| Clock::military(&store));
    format_24h_at(Config::path().as_deref(), cosmic.unwrap_or_default())
}

/// The format saved in the file at `path`, or `cosmic` while none is.
pub(crate) fn format_24h_at(path: Option<&Path>, cosmic: bool) -> bool {
    path.and_then(|path| read_config_text(path).ok().flatten())
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|value| value.pointer("/clock/format_24h")?.as_bool())
        .unwrap_or(cosmic)
}

/// Wakes when what [`saved_format_24h`] reads may have changed.
pub fn saved_format_subscription() -> Subscription<()> {
    crate::watch::read_only_files(
        Config::path()
            .into_iter()
            .chain(cosmic_file().map(Path::to_owned))
            .collect(),
    )
}

/// Where the person's own choice in COSMIC is, looked up once. The widgets ask
/// at their start: their subscriptions are made again after every message and
/// open no desktop store.
pub(crate) fn cosmic_file() -> Option<&'static Path> {
    static FILE: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    FILE.get_or_init(|| {
        let store = DesktopStore::from_env().ok()?;
        Some(store.user_path(&Clock::military_key()))
    })
    .as_deref()
}
