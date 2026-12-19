//! Daily completions stay in a private file. Renaming or reordering a habit
//! doesn't move the history to another row.
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

pub const LIMIT: usize = 8;
const WINDOW: i64 = 3660;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Preferences {
    pub enabled: bool,
    pub show_streaks: bool,
    pub items: Vec<Habit>,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            enabled: false,
            show_streaks: true,
            items: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Habit {
    pub id: u64,
    pub name: String,
}

impl Habit {
    pub fn checked_name<'a>(name: &'a str, existing: &[Habit]) -> Result<&'a str, &'static str> {
        let name = name.trim();
        if existing.len() >= LIMIT {
            return Err("Keep up to eight habits. Remove one before adding another.");
        }
        if !super::valid_label(name, 40) {
            return Err("Use a name of up to 40 characters.");
        }
        if existing
            .iter()
            .any(|h| h.name.trim().to_lowercase() == name.to_lowercase())
        {
            return Err("This habit is already on the list.");
        }
        Ok(name)
    }
    pub fn new(name: &str, existing: &[Habit]) -> Result<Self, &'static str> {
        let name = Self::checked_name(name, existing)?;
        let mut bytes = [0u8; 8];
        getrandom::fill(&mut bytes).map_err(|_| "Could not create this habit.")?;
        let id = u64::from_le_bytes(bytes);
        Ok(Self {
            id,
            name: name.into(),
        })
    }
}

pub fn valid(value: &serde_json::Value) -> bool {
    serde_json::from_value::<Vec<Habit>>(value.clone()).is_ok_and(|items| {
        let mut ids = BTreeSet::new();
        let mut names = BTreeSet::new();
        items.len() <= LIMIT
            && items.iter().all(|h| {
                ids.insert(h.id)
                    && names.insert(h.name.trim().to_lowercase())
                    && super::valid_label(&h.name, 40)
            })
    })
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct History(BTreeMap<u64, BTreeSet<i32>>);

impl History {
    pub fn done(&self, id: u64, day: NaiveDate) -> bool {
        self.0
            .get(&id)
            .is_some_and(|dates| dates.contains(&day.num_days_from_ce()))
    }
    /// An unfinished day only breaks a streak when that day has ended.
    pub fn streak(&self, id: u64, today: NaiveDate) -> usize {
        let mut day = if self.done(id, today) {
            Some(today)
        } else {
            today.pred_opt()
        };
        let mut count = 0;
        while let Some(d) = day.filter(|d| self.done(id, *d)) {
            count += 1;
            day = d.pred_opt();
        }
        count
    }

    pub fn set(&mut self, id: u64, day: NaiveDate, done: bool) {
        let entries = self.0.entry(id).or_default();
        if done {
            entries.insert(day.num_days_from_ce());
        } else {
            entries.remove(&day.num_days_from_ce());
        }
    }

    fn load(path: &Path) -> Result<Self, String> {
        let Some(bytes) = crate::tools::read_bounded(path, 512 * 1024)? else {
            return Ok(Self::default());
        };
        serde_json::from_slice(&bytes).map_err(|_| "Could not read habit history".into())
    }

    pub fn read() -> Result<Self, String> {
        Self::load(&crate::tools::data_path("habit-days.json").ok_or("No data folder")?)
    }

    // The desktop serialises clicks. Re-read just before writing so an old
    // reading or a midnight rollover cannot invert a newer check mark.
    pub fn change(id: u64, day: NaiveDate, done: bool, ids: &[u64]) -> Result<Self, String> {
        let path = crate::tools::data_path("habit-days.json").ok_or("No data folder")?;
        // The config writer may have removed or added a row while this
        // click was in flight. Never prune another habit from a stale list.
        let config_path = crate::config::Config::path().ok_or("No settings file")?;
        let _config = crate::config::lock_config(&config_path)?;
        let saved = crate::config::Config::try_load()?;
        if saved.habits.items.len() != ids.len()
            || !saved.habits.items.iter().all(|h| ids.contains(&h.id))
        {
            return Err("That list has changed".into());
        }
        Self::change_at(&path, id, day, done, ids)
    }
    fn change_at(
        path: &Path,
        id: u64,
        day: NaiveDate,
        done: bool,
        ids: &[u64],
    ) -> Result<Self, String> {
        if !ids.contains(&id) || ids.len() > LIMIT {
            return Err("That list has changed".into());
        }
        let _write = crate::config::lock_config(path)?;
        let mut history = Self::load(path)?;
        history.set(id, day, done);
        history.0.retain(|id, dates| {
            dates.retain(|d| (i64::from(day.num_days_from_ce()) - i64::from(*d)).abs() < WINDOW);
            ids.contains(id) && !dates.is_empty()
        });
        let bytes = serde_json::to_vec(&history).map_err(|_| "Could not save history")?;
        crate::tools::write_private(path, &bytes)?;
        Ok(history)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn streak_allows_today_and_records_undo_without_reassigning_rows() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 19).unwrap();
        let mut days = History::default();
        for n in [1, 2, 4] {
            days.set(1, today - chrono::Duration::days(n), true);
        }
        assert_eq!(days.streak(1, today), 2);
        days.set(1, today, true);
        assert_eq!(days.streak(1, today), 3);
        days.set(1, today, false);
        assert_eq!(days.streak(1, today), 2);
        assert_eq!(days.streak(2, today), 0);
        assert_eq!(days.streak(1, today.succ_opt().unwrap()), 0);
    }
    #[test]
    fn history_roundtrip_never_overwrites_a_broken_file() {
        let dir = std::env::temp_dir().join(format!("halcyon-habit-days-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("days.json");
        let day = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
        History::change_at(&path, 7, day, true, &[7]).unwrap();
        assert!(History::load(&path).unwrap().done(7, day));
        let history = History::change_at(&path, 7, day, false, &[7]).unwrap();
        assert!(!history.done(7, day));
        std::fs::write(&path, b"{").unwrap();
        assert!(History::change_at(&path, 7, day, true, &[7]).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"{");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
