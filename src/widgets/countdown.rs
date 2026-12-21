//! A date stays a local calendar date while travelling. A time, if present,
//! is a wall-clock time. Don't round daylight savings days to 24 hours.
use chrono::{DateTime, Local, NaiveDate, NaiveTime, TimeZone};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Preferences {
    pub enabled: bool,
    pub show_progress: bool,
    pub event: Option<Event>,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            enabled: false,
            show_progress: true,
            event: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Event {
    pub title: String,
    pub date: String,
    pub time: Option<String>,
    pub created: i64,
}

pub struct Reading {
    pub value: String,
    pub unit: &'static str,
    pub progress: f32,
    pub when: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Field {
    Title,
    Date,
    Time,
}

impl Event {
    pub fn new(
        title: &str,
        date: &str,
        time: &str,
        now: DateTime<Local>,
    ) -> Result<Self, &'static str> {
        Self::validate(title, date, time, now).map_err(|(_, why)| why)
    }

    pub(crate) fn validate(
        title: &str,
        date: &str,
        time: &str,
        now: DateTime<Local>,
    ) -> Result<Self, (Field, &'static str)> {
        let title = title.trim();
        if !super::valid_label(title, 64) {
            return Err((
                Field::Title,
                "Give the event a name of up to 64 characters.",
            ));
        }
        let date = NaiveDate::parse_from_str(date.trim(), "%Y-%m-%d")
            .map_err(|_| (Field::Date, "Enter a real date in the form YYYY-MM-DD."))?;
        let time = (!time.trim().is_empty())
            .then(|| NaiveTime::parse_from_str(time.trim(), "%H:%M"))
            .transpose()
            .map_err(|_| {
                (
                    Field::Time,
                    "Enter a 24-hour time such as 14:30, or leave it blank.",
                )
            })?;
        if let Some(time) = time
            && Local
                .from_local_datetime(&date.and_time(time))
                .earliest()
                .is_none()
        {
            return Err((
                Field::Time,
                "This time is skipped by a clock change. Choose a different time.",
            ));
        }
        Ok(Self {
            title: title.into(),
            date: date.to_string(),
            time: time.map(|t| t.format("%H:%M").to_string()),
            created: now.timestamp(),
        })
    }

    pub fn reading<Tz: TimeZone>(&self, now: DateTime<Tz>, format_24h: bool) -> Option<Reading>
    where
        Tz::Offset: std::fmt::Display,
    {
        let zone = now.timezone();
        let date: NaiveDate = self.date.parse().ok()?;
        let days = (date - now.date_naive()).num_days();
        let created = zone.timestamp_opt(self.created, 0).single()?;
        let mut when = date.format("%a, %b %-d, %Y").to_string();
        let mut value = days.max(0).to_string();
        let mut unit = if days == 1 { "day" } else { "days" };
        let progress = if let Some(time) = self.time.as_ref() {
            let time = NaiveTime::parse_from_str(time, "%H:%M").ok()?;
            let at = zone.from_local_datetime(&date.and_time(time)).earliest()?;
            when.push_str(" · ");
            when.push_str(&crate::config::time_of_day(&at, format_24h));
            // Never announce completion up to a second early. A local day with a
            // clock change can also have more than 24 hours remaining.
            let remaining = at.naive_utc() - now.naive_utc();
            let seconds = remaining.num_seconds() + i64::from(remaining.subsec_nanos() > 0);
            if seconds <= 0 {
                value = "Reached".into();
                unit = "";
            } else if seconds < 86_400 || days == 0 {
                let minutes = (seconds + 59) / 60;
                if minutes < 60 {
                    value = minutes.to_string();
                    unit = if minutes == 1 { "minute" } else { "minutes" };
                } else {
                    value = format!("{}h {:02}m", minutes / 60, minutes % 60);
                    unit = "";
                }
            }
            1. - seconds as f32 / (at - created).num_seconds().max(1) as f32
        } else {
            if days <= 0 {
                value = if days == 0 { "Today" } else { "Reached" }.into();
                unit = "";
            }
            1. - days as f32 / (date - created.date_naive()).num_days().max(1) as f32
        };
        Some(Reading {
            value,
            unit,
            progress: progress.clamp(0., 1.),
            when,
        })
    }
}

pub fn valid(value: &serde_json::Value) -> bool {
    value.is_null()
        || serde_json::from_value::<Event>(value.clone()).is_ok_and(|event| {
            super::valid_label(&event.title, 64)
                && event.date.parse::<NaiveDate>().is_ok()
                && event
                    .time
                    .as_ref()
                    .is_none_or(|t| NaiveTime::parse_from_str(t, "%H:%M").is_ok())
                && Local.timestamp_opt(event.created, 0).single().is_some()
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_clock_changes_and_subsecond_deadlines_keep_their_meaning() {
        use chrono_tz::Europe::Zagreb;
        let now = Zagreb
            .with_ymd_and_hms(2026, 10, 25, 0, 5, 0)
            .single()
            .unwrap();
        let mut event = Event {
            title: "Last train".into(),
            date: "2026-10-25".into(),
            time: Some("23:55".into()),
            created: now.timestamp(),
        };
        let reading = event.reading(now, true).unwrap();
        assert_eq!(reading.value, "24h 50m");
        assert!(reading.when.ends_with("23:55"));
        let due = Zagreb
            .with_ymd_and_hms(2026, 10, 25, 23, 55, 0)
            .single()
            .unwrap();
        let almost = event
            .reading(due - chrono::Duration::milliseconds(25), false)
            .unwrap();
        assert_eq!((almost.value.as_str(), almost.unit), ("1", "minute"));
        assert_eq!(event.reading(due, false).unwrap().value, "Reached");
        event.date = "2027-03-28".into();
        event.time = Some("02:30".into());
        assert!(
            event.reading(now, true).is_none(),
            "time skipped after a zone change"
        );
    }

    #[test]
    fn countdown_observes_local_midnight_and_the_final_minute() {
        let now = Local
            .with_ymd_and_hms(2028, 2, 28, 23, 58, 45)
            .earliest()
            .unwrap();
        let date = Event::new("Leap day", "2028-02-29", "", now).unwrap();
        assert_eq!(date.reading(now, true).unwrap().unit, "day");
        assert_eq!(
            date.reading(now + chrono::Duration::minutes(2), false)
                .unwrap()
                .value,
            "Today"
        );
        let timed = Event::new("Launch", "2028-02-28", "23:59", now).unwrap();
        assert_eq!(timed.reading(now, true).unwrap().unit, "minute");
        assert_eq!(
            timed
                .reading(now + chrono::Duration::minutes(1), true)
                .unwrap()
                .value,
            "Reached"
        );
        assert!(Event::new("", "2028-02-29", "", now).is_err());
        assert!(Event::new("Event", "2027-02-29", "", now).is_err());
        assert!(Event::new("Event", "2028-02-29", "25:13", now).is_err());
    }
}
