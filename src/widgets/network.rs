//! Follow the default route. Only count deltas measured on the same link
//! while the widget is visible. A reconnect, sleep or midnight leaves a gap.
use chrono::NaiveDate;
use std::{
    collections::VecDeque,
    fs,
    net::Ipv4Addr,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct Preferences {
    pub enabled: bool,
    pub show_totals: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            enabled: false,
            show_totals: true,
        }
    }
}

pub const INTERVAL: Duration = Duration::from_secs(2);
const SAMPLES: usize = 45;
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Link {
    pub name: String,
    pub index: u32,
    pub gateway: Option<Ipv4Addr>,
}

#[derive(Clone)]
pub struct Sample {
    pub link: Link,
    pub quality: Option<String>,
    pub down: u64,
    pub up: u64,
    pub at: Instant,
    pub day: NaiveDate,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rate {
    pub per_second: [f32; 2],
    pub elapsed: Duration,
}

#[derive(Clone, Default)]
pub struct Traffic {
    pub latest: Option<Sample>,
    pub points: VecDeque<Option<Rate>>,
    pub today: [u64; 2],
    pub day: Option<NaiveDate>,
    pub latency: Option<Result<f32, &'static str>>,
    pub probing: bool,
}

impl Traffic {
    pub fn window(&self) -> String {
        if self.points.back().is_none_or(Option::is_none) {
            return "Measuring…".into();
        }
        // The first counter reading establishes a baseline. Any later
        // missing interval breaks the line and makes a single span misleading.
        let span = self
            .points
            .iter()
            .skip_while(|r| r.is_none())
            .try_fold(Duration::ZERO, |total, sample| {
                Some(total + sample.as_ref()?.elapsed)
            });
        match span {
            None => "Gaps in data".into(),
            Some(time) => format!("Last {:.0} s", time.as_secs_f64().max(1.)),
        }
    }

    pub fn record(&mut self, next: Option<Sample>) {
        let day = next.as_ref().map(|s| s.day);
        if day.is_some() && self.day != day {
            self.today = [0; 2];
            self.day = day;
        }
        let rates = self
            .latest
            .as_ref()
            .zip(next.as_ref())
            .and_then(|(old, sample)| {
                let elapsed = sample.at.saturating_duration_since(old.at);
                if old.link != sample.link
                    || old.day != sample.day
                    || elapsed.is_zero()
                    || elapsed > Duration::from_secs(8)
                {
                    return None;
                }
                let down = sample.down.checked_sub(old.down)?;
                let up = sample.up.checked_sub(old.up)?;
                self.today[0] = self.today[0].saturating_add(down);
                self.today[1] = self.today[1].saturating_add(up);
                Some(Rate {
                    per_second: [
                        down as f32 / elapsed.as_secs_f32(),
                        up as f32 / elapsed.as_secs_f32(),
                    ],
                    elapsed,
                })
            });
        if self.latest.as_ref().map(|s| &s.link) != next.as_ref().map(|s| &s.link) {
            self.latency = None;
            self.probing = false;
            self.points.clear();
        }
        self.latest = next;
        self.points.push_back(rates);
        if self.points.len() > SAMPLES {
            self.points.pop_front();
        }
    }
}

fn route(text: &str) -> Option<(String, Option<Ipv4Addr>)> {
    text.lines()
        .filter_map(|line| {
            let mut values = line.split_ascii_whitespace();
            let name = values.next()?;
            if values.next()? != "00000000" {
                return None;
            }
            let ip = Ipv4Addr::from(u32::from_str_radix(values.next()?, 16).ok()?.to_ne_bytes());
            let flags = u32::from_str_radix(values.next()?, 16).ok()?;
            if flags & 1 == 0 || flags & 0x200 != 0 {
                return None;
            }
            let metric: u32 = values.nth(2)?.parse().ok()?;
            let gateway = (flags & 2 != 0
                && !ip.is_unspecified()
                && !ip.is_multicast()
                && !ip.is_broadcast())
            .then_some(ip);
            Some((metric, name, gateway))
        })
        .min_by_key(|(metric, _, _)| *metric)
        .map(|(_, name, gateway)| (name.to_owned(), gateway))
}

fn wireless(name: &str, text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let (iface, values) = line.split_once(':')?;
        if iface.trim() != name {
            return None;
        }
        let level = values
            .split_ascii_whitespace()
            .nth(2)?
            .trim_end_matches('.')
            .parse::<i32>()
            .ok()?;
        (-120..0)
            .contains(&level)
            .then(|| format!("Wi-Fi · {level} dBm"))
    })
}

pub fn sample() -> Option<Sample> {
    let routes = fs::read_to_string("/proc/net/route").ok()?;
    let (name, gateway) = route(&routes).or_else(|| {
        // A machine with only an IPv6 default route can still show rates.
        fs::read_to_string("/proc/net/ipv6_route")
            .ok()?
            .lines()
            .find_map(|line| {
                let mut f = line.split_ascii_whitespace();
                if f.next()? != "00000000000000000000000000000000" || f.next()? != "00" {
                    return None;
                }
                let iface = f.last()?;
                (iface != "lo").then(|| (iface.to_owned(), None))
            })
    })?;
    if name.contains('/') || name == "." || name == ".." {
        return None;
    }
    let base = std::path::Path::new("/sys/class/net").join(&name);
    let read = |file: &str| {
        fs::read_to_string(base.join(file))
            .ok()
            .map(|s| s.trim().to_owned())
    };
    if !matches!(read("operstate")?.as_str(), "up" | "unknown") {
        return None;
    }
    let index = read("ifindex")?.parse().ok()?;
    let down = read("statistics/rx_bytes")?.parse().ok()?;
    let up = read("statistics/tx_bytes")?.parse().ok()?;
    let quality = fs::read_to_string("/proc/net/wireless")
        .ok()
        .and_then(|text| wireless(&name, &text))
        .or_else(|| {
            read("speed")?
                .parse::<u32>()
                .ok()
                .filter(|n| *n > 0 && *n < 10_000_000)
                .map(|n| format!("{n} Mb/s"))
        });
    Some(Sample {
        link: Link {
            name,
            index,
            gateway,
        },
        quality,
        down,
        up,
        at: Instant::now(),
        day: chrono::Local::now().date_naive(),
    })
}

/// No external probe or repeating ping. Recheck the selected gateway before
/// sending even the one packet requested by the user.
pub async fn ping(link: &Link) -> Result<f32, &'static str> {
    let gateway = link.gateway.ok_or("No local gateway")?;
    if sample().as_ref().map(|s| &s.link) != Some(link) {
        return Err("Network changed");
    }
    let output = super::run(
        "ping",
        &["-n", "-c", "1", "-W", "2", &gateway.to_string()],
        4096,
        3,
    )
    .await
    .map_err(|_| "No reply from router")?;
    let text = std::str::from_utf8(&output).map_err(|_| "No reading")?;
    text.lines()
        .find_map(|l| {
            l.split_once(" = ")?
                .1
                .split('/')
                .nth(1)?
                .parse::<f32>()
                .ok()
        })
        .filter(|v| v.is_finite() && *v >= 0.)
        .ok_or("No reading")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prefers_lowest_live_route_and_does_not_invent_signal_quality() {
        let t = "wlan0 00000000 0101A8C0 0003 0 0 200\neth1 00000000 0100000A 0003 0 0 10\neth2 00000000 00000000 0000 0 0 0";
        assert_eq!(route(t).unwrap().0, "eth1");
        assert_eq!(
            wireless("wlan0", "wlan0: 0000 70. -51. 0."),
            Some("Wi-Fi · -51 dBm".into())
        );
        assert_eq!(wireless("wlan0", "wlan0: 0000 70. 0. 0."), None);
    }
    #[test]
    fn rate_and_daily_totals_exclude_unobserved_intervals_and_counter_resets() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 19).unwrap();
        let at = Instant::now();
        let reading = |t, down, day| {
            Some(Sample {
                at: at + Duration::from_secs(t),
                day,
                down,
                up: 20,
                quality: None,
                link: Link::default(),
            })
        };
        let mut traffic = Traffic::default();
        traffic.record(reading(0, 20, day));
        traffic.record(reading(2, 80, day));
        assert_eq!(
            traffic.points.back().unwrap().unwrap().per_second,
            [30., 0.]
        );
        assert_eq!(traffic.window(), "Last 2 s");
        traffic.record(reading(3, 10, day));
        traffic.record(reading(90, 8000, day));
        assert_eq!(traffic.today[0], 60);
        assert_eq!(traffic.points.back(), Some(&None));
        assert_eq!(traffic.window(), "Measuring…");
        traffic.record(reading(94, 8200, day));
        assert_eq!(traffic.window(), "Gaps in data");
        traffic.record(reading(95, 9000, day.succ_opt().unwrap()));
        assert_eq!(traffic.today, [0, 0]);
        traffic.record(None);
        let tomorrow = day.succ_opt().unwrap();
        traffic.record(reading(101, 12000, tomorrow));
        traffic.record(reading(104, 12040, tomorrow));
        traffic.record(reading(109, 12150, tomorrow));
        assert_eq!(traffic.window(), "Last 8 s");
        assert_eq!(traffic.today, [150, 0]);
        for i in 1..=SAMPLES as u64 {
            traffic.record(reading(109 + i * 3, 12150 + i * 10, tomorrow));
        }
        assert_eq!(traffic.window(), "Last 135 s");
    }
}
