//! Sample battery flow and, when idle or missing, the active AMD SoC sensor.
//! Battery flow does not measure power consumed directly from an adapter.
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Flow {
    Charging,
    Discharging,
    Full,
    Idle,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Power {
    flow: Flow,
    level: Option<u8>,
    watts: Option<f64>,
    minutes: Option<u32>,
    health: Option<u8>,
    soc_watts: Option<f64>,
}

fn percent(value: f64, full: f64) -> Option<u8> {
    (full > 0. && value >= 0.).then(|| (100. * value / full).round().clamp(0., 100.) as u8)
}

#[derive(Debug)]
struct Cell {
    flow: Flow,
    level: Option<u8>,
    watts: Option<f64>,
    hours: Option<f64>,
    // Present only when the pack reports comparable energy units.
    energy: Option<(f64, f64)>,
    health: Option<u8>,
}

fn cell(path: &Path) -> Option<Cell> {
    let text = |key| {
        std::fs::read_to_string(path.join(key))
            .ok()
            .map(|s| s.trim().to_owned())
    };
    if text("type").as_deref() != Some("Battery")
        || text("scope").as_deref() == Some("Device")
        || text("present").as_deref() == Some("0")
    {
        return None;
    }
    let value = |key| text(key)?.parse::<i64>().ok().map(|v| v as f64);
    let positive = |key| value(key).filter(|v| *v > 0.);
    let pair = |now, full| value(now).filter(|v| *v >= 0.).zip(positive(full));
    let energy = pair("energy_now", "energy_full");
    let charge = || pair("charge_now", "charge_full");
    let level = value("capacity")
        .filter(|n| (0. ..=100.).contains(n))
        .map(|n| n as u8)
        .or_else(|| {
            energy
                .or_else(charge)
                .and_then(|(v, full)| percent(v, full))
        });
    let health = if let Some((_, full)) = energy {
        positive("energy_full_design").and_then(|d| percent(full, d))
    } else {
        positive("charge_full")
            .zip(positive("charge_full_design"))
            .and_then(|(v, d)| percent(v, d))
    };
    let flow = match text("status").as_deref() {
        Some("Charging") => Flow::Charging,
        Some("Discharging") => Flow::Discharging,
        Some("Full") => Flow::Full,
        Some("Not charging") => Flow::Idle,
        _ => Flow::Unknown,
    };
    let current = || value("current_now").map(f64::abs);
    let watts = value("power_now")
        .map(|v| v.abs() / 1e6)
        .or_else(|| {
            current()
                .zip(positive("voltage_now"))
                .map(|(a, v)| a * v / 1e12)
        })
        .filter(|w| *w <= 2_000.);
    let left = |(v, full): (f64, f64)| if flow == Flow::Charging { full - v } else { v };
    let seconds = match flow {
        Flow::Charging => positive("time_to_full_now"),
        Flow::Discharging => positive("time_to_empty_now"),
        _ => None,
    };
    let hours = seconds
        .map(|s| s / 3600.)
        .or_else(|| Some(left(energy?) / 1e6 / watts.filter(|w| *w >= 0.1)?))
        .or_else(|| Some(left(charge()?) / current().filter(|a| *a > 0.)?));
    (level.is_some() || watts.is_some()).then_some(Cell {
        flow,
        level,
        watts,
        hours,
        energy,
        health,
    })
}

pub fn read() -> Option<Power> {
    let battery = read_from(Path::new("/sys/class/power_supply"));
    with_soc(battery, Path::new("/sys/class/hwmon"))
}

// amdgpu power1_input measures the SoC, including the CPU on APUs. Never
// add this to battery flow or combine values from different devices.
fn soc_watts(hwmon: &Path) -> Option<f64> {
    let mut devices = std::fs::read_dir(hwmon)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|p| std::fs::read_to_string(p.join("name")).is_ok_and(|s| s.trim() == "amdgpu"))
        .collect::<Vec<_>>();
    devices.sort_by_cached_key(|path| {
        let primary =
            std::fs::read_to_string(path.join("device/boot_vga")).is_ok_and(|s| s.trim() == "1");
        (!primary, path.clone())
    });
    devices.iter().find_map(|path| {
        // Touching a sleeping discrete GPU can wake it. Use only active
        // devices or ones explicitly reporting no runtime PM support.
        let status = std::fs::read_to_string(path.join("device/power/runtime_status")).ok()?;
        if !matches!(status.trim(), "active" | "unsupported") {
            return None;
        }
        ["power1_input", "power1_average"]
            .into_iter()
            .find_map(|key| {
                let microwatts = std::fs::read_to_string(path.join(key))
                    .ok()?
                    .trim()
                    .parse::<u64>()
                    .ok()?;
                (microwatts <= 2_000_000_000).then_some(microwatts as f64 / 1e6)
            })
    })
}

fn with_soc(battery: Option<Power>, hwmon: &Path) -> Option<Power> {
    if battery.is_some_and(|b| b.watts.is_some_and(|w| w >= 0.05)) {
        return battery;
    }
    let Some(watts) = soc_watts(hwmon) else {
        return battery;
    };
    Some(Power {
        soc_watts: Some(watts),
        ..battery.unwrap_or(Power {
            flow: Flow::Unknown,
            level: None,
            watts: None,
            minutes: None,
            health: None,
            soc_watts: None,
        })
    })
}

fn read_from(path: &Path) -> Option<Power> {
    let cells: Vec<_> = std::fs::read_dir(path)
        .ok()?
        .flatten()
        .filter_map(|entry| cell(&entry.path()))
        .collect();
    let first = cells.first()?;
    let flow = if cells.iter().all(|b| b.flow == first.flow) {
        first.flow
    } else if cells
        .iter()
        .all(|b| matches!(b.flow, Flow::Full | Flow::Idle | Flow::Charging))
        && cells.iter().any(|b| b.flow == Flow::Charging)
    {
        Flow::Charging
    } else if cells
        .iter()
        .all(|b| matches!(b.flow, Flow::Full | Flow::Idle | Flow::Discharging))
        && cells.iter().any(|b| b.flow == Flow::Discharging)
    {
        Flow::Discharging
    } else {
        Flow::Unknown
    };
    let energy = cells
        .iter()
        .try_fold((0., 0.), |(a, b), c| c.energy.map(|(x, y)| (a + x, b + y)));
    let watts = if cells.len() == 1 || flow != Flow::Unknown {
        cells.iter().map(|c| c.watts).sum::<Option<f64>>()
    } else {
        None
    };
    let level = if cells.len() == 1 {
        first.level
    } else {
        energy.and_then(|(v, full)| percent(v, full))
    };
    let hours = if cells.len() == 1 {
        first.hours
    } else {
        energy
            .zip(watts.filter(|w| *w >= 0.1))
            .map(|((v, full), w)| {
                let left = if flow == Flow::Charging { full - v } else { v };
                left / 1e6 / w
            })
    };
    let minutes = hours
        .filter(|h| *h > 0. && *h <= 168. && matches!(flow, Flow::Charging | Flow::Discharging))
        .map(|h| (h * 60.).round().max(1.) as u32);
    Some(Power {
        flow,
        level,
        watts,
        minutes,
        health: (cells.len() == 1).then_some(first.health).flatten(),
        soc_watts: None,
    })
}

impl Power {
    pub fn example() -> Self {
        Self {
            flow: Flow::Discharging,
            level: Some(72),
            watts: Some(12.6),
            minutes: Some(222),
            health: Some(96),
            soc_watts: None,
        }
    }

    pub fn summary(self) -> String {
        if let Some(w) = self.soc_watts {
            return format!("AMD SoC {w:.1} W");
        }
        let state = match self.flow {
            Flow::Full => "Full",
            Flow::Idle => "Not charging",
            Flow::Charging => "Charging",
            Flow::Discharging => "On battery",
            Flow::Unknown => "Battery",
        };
        let label = match self.watts.filter(|&w| w >= 0.05) {
            Some(w) if self.flow == Flow::Charging => format!("+{w:.1} W"),
            Some(w) if self.flow == Flow::Discharging => format!("−{w:.1} W"),
            Some(w) => format!("{w:.1} W"),
            None => state.into(),
        };
        self.level
            .map_or_else(|| label.clone(), |l| format!("{l}% · {label}"))
    }

    pub fn detail(self) -> Option<String> {
        if self.soc_watts.is_some() {
            return self.level.map(|level| format!("{level}% battery"));
        }
        if let Some(min) = self.minutes {
            let duration = if min < 60 {
                format!("{min}m")
            } else {
                format!("{}h {:02}m", min / 60, min % 60)
            };
            let end = if self.flow == Flow::Charging {
                "to full"
            } else {
                "left"
            };
            return Some(format!("≈ {duration} {end}"));
        }
        self.health.map(|h| format!("{h}% health"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(name: &str, specs: &[&str]) -> Option<Power> {
        let base =
            std::env::temp_dir().join(format!("halcyon-power-{}-{name}", std::process::id()));
        std::fs::create_dir(&base).unwrap();
        for (i, s) in specs.iter().enumerate() {
            let p = base.join(i.to_string());
            std::fs::create_dir(&p).unwrap();
            for pair in s.split(';') {
                let (key, v) = pair.split_once('=').unwrap();
                std::fs::write(p.join(key), v).unwrap();
            }
        }
        let result = read_from(&base);
        std::fs::remove_dir_all(base).unwrap();
        result
    }
    #[test]
    fn soc_is_a_distinct_idle_reading_and_skips_sleeping_devices() {
        let root =
            std::env::temp_dir().join(format!("halcyon-soc-{:x}", getrandom::u64().unwrap()));
        let device = |n: &str, name: &str, status: &str, primary: &str, value: &str| {
            let d = root.join(n);
            std::fs::create_dir_all(d.join("device/power")).unwrap();
            for (key, text) in [
                ("name", name),
                ("device/power/runtime_status", status),
                ("device/boot_vga", primary),
                ("power1_input", value),
            ] {
                std::fs::write(d.join(key), text).unwrap();
            }
        };
        device("hwmon0", "battery", "active", "1", "14000000");
        device("hwmon1", "amdgpu", "suspended", "1", "30000000");
        device("hwmon2", "amdgpu", "active", "0", "-4");
        assert!(with_soc(None, &root).is_none());
        std::fs::write(root.join("hwmon2/power1_average"), "8100000").unwrap();
        assert_eq!(with_soc(None, &root).unwrap().summary(), "AMD SoC 8.1 W");
        device("hwmon3", "amdgpu", "active", "1", "21700000");
        let idle = sample(
            "on_ac",
            &["type=Battery;capacity=99;status=Not charging;power_now=0"],
        );
        let p = with_soc(idle, &root).unwrap();
        assert_eq!(p.summary(), "AMD SoC 21.7 W");
        assert_eq!(p.detail().as_deref(), Some("99% battery"));
        let active = Some(Power::example());
        assert_eq!(with_soc(active, &root), active);
        std::fs::remove_dir_all(&root).unwrap();
    }
    #[test]
    fn flow_and_remaining_time_use_consistent_units() {
        let p=sample("discharging",&["type=Battery;status=Discharging;power_now=12800000;energy_now=32000000;energy_full=64000000;energy_full_design=80000000"]).unwrap();
        assert_eq!(p.summary(), "50% · −12.8 W");
        assert_eq!(p.detail().as_deref(), Some("≈ 2h 30m left"));
        assert_eq!(p.health, Some(80));
        let p=sample("charging",&["type=Battery;status=Charging;current_now=-2000000;voltage_now=11000000;charge_now=3000000;charge_full=4000000"]).unwrap();
        assert_eq!(p.summary(), "75% · +22.0 W");
        assert_eq!(p.detail().as_deref(), Some("≈ 30m to full"));
    }
    #[test]
    fn ignores_peripherals_and_does_not_invent_power_or_time() {
        assert!(
            sample(
                "absent",
                &[
                    "type=Mains;online=1",
                    "type=Battery;present=0;capacity=50",
                    "type=Battery;scope=Device;capacity=50"
                ]
            )
            .is_none()
        );
        let p = sample(
            "idle",
            &["type=Battery;capacity=100;status=Full;power_now=0"],
        )
        .unwrap();
        assert_eq!(p.summary(), "100% · Full");
        assert_eq!(p.detail(), None);
        let p = sample(
            "broken",
            &["type=Battery;capacity=20;status=Discharging;power_now=bad"],
        )
        .unwrap();
        assert_eq!(p.summary(), "20% · On battery");
    }
    #[test]
    fn two_packs_are_weighted_by_capacity() {
        let p=sample("two",&["type=Battery;status=Discharging;power_now=4000000;energy_now=10000000;energy_full=20000000","type=Battery;status=Discharging;power_now=8000000;energy_now=20000000;energy_full=60000000"]).unwrap();
        assert_eq!(p.summary(), "38% · −12.0 W");
        assert_eq!(p.minutes, Some(150));
    }
}
