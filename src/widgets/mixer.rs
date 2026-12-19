//! PulseAudio and PipeWire-Pulse share the pactl interface. Subscribe to
//! changes, ignore our own client events and only write for explicit gestures.
use cosmic::iced::{Subscription, futures::SinkExt};
use serde_json::Value;
use std::{process::Stdio, time::Duration};
use tokio::io::{AsyncBufReadExt, BufReader};

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct Preferences {
    pub enabled: bool,
    pub show_microphone: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            enabled: false,
            show_microphone: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Output,
    Input,
    App,
}
impl Kind {
    fn list(self) -> &'static str {
        match self {
            Self::Output => "sinks",
            Self::Input => "sources",
            Self::App => "sink-inputs",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Target {
    pub kind: Kind,
    pub index: u32,
    // Indices are reused. Check object identity again after a hotplug.
    pub identity: String,
}

#[derive(Clone, Debug)]
pub struct Channel {
    pub target: Target,
    pub label: String,
    pub level: u16,
    pub muted: bool,
    pub default: bool,
}

#[derive(Clone, Default)]
pub struct Mix {
    pub channels: Vec<Channel>,
}

impl Mix {
    pub fn main(&self, kind: Kind) -> Option<&Channel> {
        self.channels
            .iter()
            .find(|c| c.target.kind == kind && c.default)
    }
    pub fn next_output(&self) -> Option<&Channel> {
        let mut outputs = self
            .channels
            .iter()
            .filter(|c| c.target.kind == Kind::Output);
        let first = outputs.clone().next()?;
        if !outputs.any(|c| c.default) {
            return Some(first);
        }
        outputs.next().or_else(|| (!first.default).then_some(first))
    }
}

#[derive(Clone, Debug)]
pub enum Control {
    Volume(u16),
    Mute(bool),
    Default,
}

fn channels(kind: Kind, list: &Value, default: &str) -> Vec<Channel> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| {
            let index = row.get("index")?.as_u64()?.try_into().ok()?;
            let props = &row["properties"];
            let name = row["name"].as_str().unwrap_or_default();
            if kind == Kind::Input && name.ends_with(".monitor") {
                return None;
            }
            let caption = if kind == Kind::App {
                props["application.name"]
                    .as_str()
                    .or_else(|| props["node.name"].as_str())
                    .unwrap_or("Application")
            } else {
                row["description"]
                    .as_str()
                    .filter(|d| !d.is_empty())
                    .unwrap_or(name)
            };
            let identity = format!(
                "{}:{}:{}:{}",
                row["client"], props["object.serial"], name, caption
            );
            let level = row["volume"]
                .as_object()?
                .values()
                .filter_map(|c| c["value"].as_u64())
                .max()?
                .saturating_mul(100)
                .saturating_add(32768)
                / 65536;
            let label = caption
                .chars()
                .filter(|c| !c.is_control())
                .take(72)
                .collect();
            Some(Channel {
                target: Target {
                    kind,
                    index,
                    identity,
                },
                label,
                level: level.min(999) as u16,
                muted: row["mute"].as_bool()?,
                default: kind != Kind::App && name == default,
            })
        })
        .take(96)
        .collect()
}

const OFFLINE: &str = "Audio unavailable. Check PipeWire or PulseAudio and pactl.";
async fn query(args: &[&str]) -> Result<Value, &'static str> {
    let bytes = super::run("pactl", args, 2 * 1024 * 1024, 3)
        .await
        .map_err(|_| OFFLINE)?;
    serde_json::from_slice(&bytes).map_err(|_| OFFLINE)
}
async fn list(kind: Kind, default: &str) -> Result<Vec<Channel>, &'static str> {
    Ok(channels(
        kind,
        &query(&["--format=json", "list", kind.list()]).await?,
        default,
    ))
}

pub async fn read() -> Result<Mix, &'static str> {
    let info = query(&["--format=json", "info"]).await?;
    let (mut channels, inputs, apps) = tokio::try_join!(
        list(
            Kind::Output,
            info["default_sink_name"].as_str().unwrap_or_default()
        ),
        list(
            Kind::Input,
            info["default_source_name"].as_str().unwrap_or_default()
        ),
        list(Kind::App, "")
    )?;
    channels.extend(inputs);
    channels.extend(apps);
    Ok(Mix { channels })
}

pub async fn apply(target: Target, action: Control) -> Result<(), &'static str> {
    if !list(target.kind, "")
        .await?
        .iter()
        .any(|c| c.target == target)
    {
        return Err("Audio device changed. Try again.");
    }
    let kind = match target.kind {
        Kind::App => "sink-input",
        Kind::Input => "source",
        Kind::Output => "sink",
    };
    let id = target.index.to_string();
    let result = match action {
        Control::Default if target.kind == Kind::Output => {
            super::run("pactl", &["set-default-sink", &id], 1024, 3).await
        }
        Control::Default => return Err("Choose an output"),
        Control::Volume(level) => {
            super::run(
                "pactl",
                &[
                    &format!("set-{kind}-volume"),
                    &id,
                    &format!("{}%", level.min(100)),
                ],
                1024,
                3,
            )
            .await
        }
        Control::Mute(mute) => {
            super::run(
                "pactl",
                &[
                    &format!("set-{kind}-mute"),
                    &id,
                    if mute { "1" } else { "0" },
                ],
                1024,
                3,
            )
            .await
        }
    };
    result
        .map(|_| ())
        .map_err(|_| "Could not change volume. Check Audio settings.")
}

fn changes_mix(line: &str) -> bool {
    [
        " on sink ",
        " on sink-input ",
        " on source ",
        " on server ",
        " on card ",
    ]
    .iter()
    .any(|s| line.contains(s))
}

pub fn subscription(revision: u64) -> Subscription<Result<Mix, &'static str>> {
    Subscription::run_with(revision, |_| {
        cosmic::iced::stream::channel(1, async move |mut out| {
            let Ok(mut child) = tokio::process::Command::new("pactl")
                .arg("subscribe")
                .env("LC_ALL", "C")
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .kill_on_drop(true)
                .spawn()
            else {
                let _ = out.send(Err(OFFLINE)).await;
                return;
            };
            let Some(stdout) = child.stdout.take() else {
                return;
            };
            let mut lines = BufReader::new(stdout).lines();
            let mut due = Some(tokio::time::Instant::now());
            loop {
                tokio::select! {
                    biased;
                    _ = tokio::time::sleep_until(due.unwrap_or_else(tokio::time::Instant::now)), if due.is_some() => {
                        due = None;
                        if out.send(read().await).await.is_err() { return; }
                    }
                    line = lines.next_line() => match line {
                        Ok(Some(s)) if changes_mix(&s) => {
                            due.get_or_insert_with(|| tokio::time::Instant::now() + Duration::from_millis(100));
                        }
                        Ok(Some(_)) => {}
                        _ => { let _ = out.send(Err(OFFLINE)).await; return; }
                    },
                }
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "uses isolated PipeWire, WirePlumber, pactl and pacat"]
    fn isolated_pipewire_controls() {
        let Ok(home) = std::env::var("HALCYON_MIXER_FIXTURE") else {
            let test = std::env::current_exe().unwrap();
            let fixture = concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/scripts/native/mixer-fixture.py"
            );
            assert!(
                std::process::Command::new("python3")
                    .arg(fixture)
                    .arg(test)
                    .status()
                    .unwrap()
                    .success()
            );
            return;
        };
        assert!(home.starts_with("/tmp/halcyon-mix-"));
        assert_eq!(
            std::env::var("PULSE_SERVER").unwrap(),
            format!("unix:{home}/run/pulse/native")
        );
        let harness = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        harness.block_on(async {
            let mix = read().await.unwrap();
            let out = mix.main(Kind::Output).unwrap();
            let next = mix.next_output().unwrap();
            let mic = mix.main(Kind::Input).unwrap();
            let app = mix
                .channels
                .iter()
                .find(|c| c.label == "Halcyon-Lab")
                .unwrap();
            assert_eq!(
                (out.label.as_str(), next.label.as_str()),
                ("Halcyon-Left", "Halcyon-Right")
            );
            assert!(mic.target.identity.contains("test_mic"));
            let mut stale = app.target.clone();
            stale.identity.push('X');
            assert!(apply(stale, Control::Volume(12)).await.is_err());
            for (channel, control) in [
                (app, Control::Volume(42)),
                (out, Control::Volume(63)),
                (mic, Control::Mute(true)),
                (next, Control::Default),
            ] {
                apply(channel.target.clone(), control).await.unwrap();
            }
            for _ in 0..25 {
                let mix = read().await.unwrap();
                let contains = |channel: &Channel, level| {
                    mix.channels
                        .iter()
                        .any(|c| c.target == channel.target && c.level == level)
                };
                if contains(app, 42)
                    && contains(out, 63)
                    && mix.main(Kind::Input).is_some_and(|c| c.muted)
                    && mix
                        .main(Kind::Output)
                        .is_some_and(|c| c.target == next.target)
                {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(80)).await;
            }
            panic!("Isolated sound controls did not converge");
        });
    }

    #[test]
    fn mixer_checks_identity_when_stream_indices_are_reused() {
        let mut inputs = serde_json::json!([{"index":8,"client":55,"mute":false,"properties":{
            "application.name":"Browser", "object.serial":"42"},"volume":{"left":{"value":32768}}}]);
        let before = channels(Kind::App, &inputs, "");
        assert_eq!(before[0].level, 50);
        inputs[0]["properties"]["object.serial"] = "43".into();
        assert_ne!(before[0].target, channels(Kind::App, &inputs, "")[0].target);
        assert!(!changes_mix("Event 'new' on client #32"));
        assert!(changes_mix("Event 'change' on sink-input #1"));
    }
    #[test]
    fn mixer_output_cycle_wraps_and_single_output_has_no_action() {
        let mut mix = Mix {
            channels: [("Speakers", false), ("HDMI", true)]
                .into_iter()
                .enumerate()
                .map(|(i, (name, default))| Channel {
                    target: Target {
                        kind: Kind::Output,
                        index: i as u32,
                        identity: name.into(),
                    },
                    label: name.into(),
                    default,
                    muted: false,
                    level: 45,
                })
                .collect(),
        };
        assert_eq!(mix.next_output().unwrap().label, "Speakers");
        mix.channels.remove(0);
        assert!(mix.next_output().is_none());
    }
}
