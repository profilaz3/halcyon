//! The panel's clock as COSMIC's time applet writes it, for the pictures of
//! the bars. Reads its settings only; the desktop is their sole owner.
use crate::desktop::store::{ConfigKey, DesktopError, DesktopStore};
use chrono::{DateTime, Local, format::StrftimeItems};

pub const TIME_APPLET: &str = "com.system76.CosmicAppletTime";

/// The defaults are the applet's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clock {
    military: bool,
    pub seconds: bool,
    date: bool,
    weekday: bool,
    /// The person's own format; the choices above don't apply to it.
    custom: String,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            military: false,
            seconds: false,
            date: true,
            weekday: false,
            custom: String::new(),
        }
    }
}

impl Clock {
    pub fn keys() -> Vec<ConfigKey> {
        [
            "military_time",
            "show_seconds",
            "show_date_in_top_panel",
            "show_weekday",
            "format_strftime",
        ]
        .into_iter()
        .map(|key| ConfigKey::new(TIME_APPLET, 1, key).expect("a valid settings key"))
        .collect()
    }

    pub fn load(store: &DesktopStore) -> Self {
        let keys = Self::keys();
        let base = Self::default();
        let Ok(snapshot) = store.load(&keys) else {
            return base;
        };
        let flag = |index: usize, unset: bool| {
            snapshot
                .effective(&keys[index])
                .and_then(|value| value.decode().ok())
                .unwrap_or(unset)
        };
        Self {
            military: flag(0, base.military),
            seconds: flag(1, base.seconds),
            date: flag(2, base.date),
            weekday: flag(3, base.weekday),
            custom: snapshot
                .effective(&keys[4])
                .and_then(|value| value.decode().ok())
                .unwrap_or_default(),
        }
    }

    /// Where the applet keeps its "24-hour time".
    pub fn military_key() -> ConfigKey {
        ConfigKey::new(TIME_APPLET, 1, "military_time").expect("a valid settings key")
    }

    /// The applet's "24-hour time" alone.
    pub fn military(store: &DesktopStore) -> Result<bool, DesktopError> {
        let key = Self::military_key();
        Ok(store
            .load(std::slice::from_ref(&key))?
            .effective(&key)
            .and_then(|value| value.decode().ok())
            .unwrap_or(Self::default().military))
    }

    /// One line along a panel. On a side bar, one piece of the time to a
    /// line, without the date, which the picture has no room for.
    pub fn words(&self, now: DateTime<Local>, horizontal: bool) -> String {
        if let Some(items) = (!self.custom.is_empty())
            .then(|| StrftimeItems::new(&self.custom).parse().ok())
            .flatten()
        {
            let words = now.format_with_items(items.into_iter()).to_string();
            return if horizontal {
                words
            } else {
                words.split_whitespace().collect::<Vec<_>>().join("\n")
            };
        }
        let time = match (self.military, self.seconds) {
            (true, false) => "%H:%M",
            (true, true) => "%H:%M:%S",
            (false, false) => "%-I:%M %p",
            (false, true) => "%-I:%M:%S %p",
        };
        if !horizontal {
            return now.format(time).to_string().replace([':', ' '], "\n");
        }
        let date = match (self.date, self.weekday) {
            (false, _) => "",
            (true, false) => "%b %-d, ",
            (true, true) => "%a, %b %-d, ",
        };
        now.format(&format!("{date}{time}")).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn the_clock_follows_the_time_applets_settings() {
        let root = std::env::temp_dir().join(format!("halcyon-clock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let store = DesktopStore::fixture(&root).unwrap();
        assert_eq!(Clock::load(&store), Clock::default());
        for (key, value) in Clock::keys()
            .iter()
            .zip(["true", "true", "false", "true", "\"%H\""])
        {
            let path = store.user_path(key);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, value).unwrap();
        }
        let read = Clock::load(&store);
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(
            read,
            Clock {
                military: true,
                seconds: true,
                date: false,
                weekday: true,
                custom: "%H".into()
            }
        );
    }

    #[test]
    fn the_clock_reads_as_the_panel_writes_it() {
        let now = Local.with_ymd_and_hms(2026, 12, 23, 13, 5, 9).unwrap();
        let clock = Clock::default();
        assert_eq!(clock.words(now, true), "Dec 23, 1:05 PM");
        assert_eq!(clock.words(now, false), "1\n05\nPM");
        let full = Clock {
            military: true,
            seconds: true,
            weekday: true,
            ..clock.clone()
        };
        assert_eq!(full.words(now, true), "Wed, Dec 23, 13:05:09");
        assert_eq!(full.words(now, false), "13\n05\n09");
        let bare = Clock {
            date: false,
            weekday: true,
            ..clock.clone()
        };
        assert_eq!(bare.words(now, true), "1:05 PM");
        let own = Clock {
            custom: "%d.%m. %H:%M".into(),
            ..clock.clone()
        };
        assert_eq!(own.words(now, true), "23.12. 13:05");
        assert_eq!(own.words(now, false), "23.12.\n13:05");
        // A format that can't be read never takes the picture down.
        let broken = Clock {
            custom: "%Q %".into(),
            ..clock
        };
        assert_eq!(broken.words(now, true), "Dec 23, 1:05 PM");
    }
}
