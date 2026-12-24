//! What Halcyon remembers when it crashes, and the report someone may choose
//! to send (ADR 0045). The record stays on this computer: which part stopped,
//! where in the source, in which version and how often. The message of a crash
//! can hold names or paths, so it only goes to the log.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    Widgets = 1,
    Settings,
    Activity,
}
impl Part {
    const ALL: [Self; 3] = [Self::Widgets, Self::Settings, Self::Activity];
    fn key(self) -> &'static str {
        match self {
            Self::Widgets => "widgets",
            Self::Settings => "settings",
            Self::Activity => "activity",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Widgets => "Desktop widgets",
            Self::Settings => "Settings",
            Self::Activity => "Activity Island",
        }
    }
    pub fn stopped(self) -> &'static str {
        match self {
            Self::Widgets => "Your widgets stopped unexpectedly",
            Self::Settings => "Settings closed unexpectedly",
            Self::Activity => "Activity Island stopped unexpectedly",
        }
    }
}

/// The part this process is, once it is one. Commands and workers have none.
static RUNNING: AtomicU8 = AtomicU8::new(0);
pub fn running(part: Part) {
    RUNNING.store(part as u8, Ordering::Relaxed);
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Crash {
    pub version: String,
    pub part: Part,
    /// A source file and line, when it is one the project or its libraries
    /// publish.
    pub place: Option<String>,
    pub times: u32,
    /// Sent, or turned down. Never asked about again.
    pub answered: bool,
}
impl Crash {
    fn same(&self, other: &Self) -> bool {
        (&self.version, self.part, &self.place) == (&other.version, other.part, &other.place)
    }
}

const MAX_CRASHES: usize = 8;
const MAX_TIMES: u32 = 1000;
const MAX_FILE: usize = 8192;

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Log {
    crashes: Vec<Crash>,
}
impl Log {
    /// A damaged file starts over.
    fn load(path: &Path) -> Self {
        crate::tools::read_bounded(path, MAX_FILE)
            .ok()
            .flatten()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }
    fn save(&self, path: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec(self).map_err(|error| error.to_string())?;
        crate::tools::write_private(path, &bytes)
    }
    /// Whether this crash is new here, and so worth telling someone about.
    fn add(&mut self, crash: Crash) -> bool {
        let known = self.crashes.iter().position(|c| c.same(&crash));
        let new = known.is_none();
        let crash = match known {
            Some(index) => {
                let mut known = self.crashes.remove(index);
                known.times = known.times.saturating_add(1).min(MAX_TIMES);
                known
            }
            None => crash,
        };
        self.crashes.push(crash);
        let excess = self.crashes.len().saturating_sub(MAX_CRASHES);
        self.crashes.drain(..excess);
        new
    }
    fn pending(&self) -> Option<&Crash> {
        self.crashes.iter().rev().find(|c| !c.answered)
    }
}

fn path() -> Option<PathBuf> {
    (!crate::installation::isolated())
        .then(crate::paths::state_dir)
        .flatten()
        .map(|dir| dir.join("crashes.json"))
}

/// Where a crash happened, without where the source was built: a path inside
/// Halcyon, a published library or Rust itself. Anything else stays unnamed.
fn place(file: &str, line: u32) -> Option<String> {
    let after = |marker: &str, skip: usize| {
        let rest = &file[file.rfind(marker)? + marker.len()..];
        rest.splitn(skip + 1, '/').nth(skip)
    };
    // Rust's own files are named `library/…` when the compiler ships their source.
    let inside = if ["src/", "vendor/", "library/"]
        .iter()
        .any(|own| file.starts_with(own))
    {
        file.to_string()
    } else if let Some(rest) = after("/vendor/", 0) {
        format!("vendor/{rest}")
    } else if let Some(rest) = after("/registry/src/", 1) {
        rest.to_string()
    } else if let Some(rest) = after("/git/checkouts/", 0) {
        // <repository>-<hash>/<revision>/<path>
        let mut parts = rest.splitn(3, '/');
        let repository = parts.next()?.rsplit_once('-')?.0;
        format!("{repository}/{}", parts.nth(1)?)
    } else if file.starts_with("/rustc/") {
        file.splitn(4, '/').nth(3)?.to_string()
    } else {
        return None;
    };
    let named = |part: &str| {
        part.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_.+-".contains(c))
    };
    let place = format!("{inside}:{line}");
    (inside.ends_with(".rs")
        && (2..=12).contains(&inside.split('/').count())
        && inside.split('/').all(named)
        && (1..1_000_000).contains(&line)
        && place.len() <= 120)
        .then_some(place)
}

/// Called by the panic hook. Only a crash on the main thread ends the program;
/// a background task that fails leaves it running, and nobody saw it stop.
pub fn stopped(location: Option<&std::panic::Location>) {
    let part = RUNNING.load(Ordering::Relaxed);
    let Some(part) = Part::ALL.into_iter().find(|p| *p as u8 == part) else {
        return;
    };
    if std::thread::current().name() != Some("main") {
        return;
    }
    let Some(path) = path() else { return };
    let mut log = Log::load(&path);
    let new = log.add(Crash {
        version: env!("CARGO_PKG_VERSION").into(),
        part,
        place: location.and_then(|l| place(l.file(), l.line())),
        times: 1,
        answered: false,
    });
    // One notice for each crash, so a program that keeps failing stays quiet.
    if log.save(&path).is_ok()
        && new
        && let Ok(program) = std::env::current_exe()
    {
        // The notice has to outlive this process and the widgets' service.
        let _ = crate::settings_lifecycle::independent_command(
            &program,
            &[NOTICE.into(), part.key().into()],
            crate::settings_lifecycle::in_widget_service_now(),
        )
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .spawn();
    }
}

pub const NOTICE: &str = "--crash-notice";
/// Long enough for the widgets to be back before saying they stopped.
const SETTLE: Duration = Duration::from_secs(2);
const NOTICE_LIFETIME: Duration = Duration::from_secs(600);

/// The short-lived process that tells someone, and opens the report on a click.
pub fn notice_main(part: Option<&str>) -> ! {
    let part = Part::ALL.into_iter().find(|p| Some(p.key()) == part);
    let clicked = part.is_some_and(|part| {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .is_ok_and(|runtime| {
                runtime.block_on(async {
                    tokio::time::sleep(SETTLE).await;
                    tokio::time::timeout(NOTICE_LIFETIME, notice(part))
                        .await
                        .is_ok_and(|result| result.unwrap_or(false))
                })
            })
    });
    if clicked && let Ok(program) = std::env::current_exe() {
        let _ = std::process::Command::new(program)
            .args(["--settings", crate::settings::HELP_PAGE])
            .spawn();
    }
    std::process::exit(0)
}
/// Shows the notice and waits; true when it was clicked.
async fn notice(part: Part) -> Result<bool, String> {
    use cosmic::iced::futures::StreamExt;
    const NAME: &str = "org.freedesktop.Notifications";
    if crate::screen_sharing::active() {
        return Ok(false);
    }
    let text = |error: zbus::Error| error.to_string();
    let connection = crate::tools::music::connection().await?;
    let proxy = zbus::Proxy::new(&connection, NAME, "/org/freedesktop/Notifications", NAME)
        .await
        .map_err(text)?;
    // Listen first, so a quick click isn't missed.
    let mut clicks = proxy.receive_signal("ActionInvoked").await.map_err(text)?;
    let mut closes = proxy
        .receive_signal("NotificationClosed")
        .await
        .map_err(text)?;
    let hints: std::collections::HashMap<&str, zbus::zvariant::Value<'_>> =
        std::collections::HashMap::from([(
            "desktop-entry",
            zbus::zvariant::Value::from("io.github.profilaz3.Halcyon"),
        )]);
    let shown: u32 = proxy
        .call(
            "Notify",
            &(
                "Halcyon",
                0u32,
                "io.github.profilaz3.Halcyon",
                part.stopped(),
                "Click to tell us what happened. You see the report before it’s sent.",
                vec!["default", "Open"],
                hints,
                -1i32,
            ),
        )
        .await
        .map_err(text)?;
    loop {
        tokio::select! {
            Some(click) = clicks.next() => {
                if click.body().deserialize::<(u32, String)>().is_ok_and(|(id, _)| id == shown) {
                    return Ok(true);
                }
            }
            Some(close) = closes.next() => {
                // Reason 1 is a banner that timed out; it can still be clicked
                // in the notification list.
                if close.body().deserialize::<(u32, u32)>().is_ok_and(|(id, reason)| id == shown && reason != 1) {
                    return Ok(false);
                }
            }
            else => return Ok(false),
        }
    }
}

/// Exactly what is sent. The card shows `lines` first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Report {
    schema: u8,
    kind: &'static str,
    version: String,
    pub part: Part,
    place: Option<String>,
    times: u32,
    package_format: &'static str,
    distro: Option<String>,
    distro_version: Option<String>,
    cosmic: Option<String>,
    gpu: Option<Vec<&'static str>>,
}
impl Report {
    async fn new(crash: Crash) -> Self {
        let system = crate::usage::system::observe().await;
        Self {
            schema: 1,
            kind: "crash",
            version: crash.version,
            part: crash.part,
            place: crash.place,
            times: crash.times,
            package_format: crate::installation::reporting_observation()
                .await
                .package_format,
            distro: system.distro,
            distro_version: system.distro_version,
            cosmic: system.cosmic,
            gpu: system.gpu,
        }
    }
    pub fn lines(&self) -> Vec<(&'static str, String)> {
        let known = |value: Option<String>| value.unwrap_or_else(|| "Not known".into());
        vec![
            ("What stopped", self.part.title().into()),
            ("Where in the code", known(self.place.clone())),
            ("How many times", self.times.to_string()),
            (
                "Halcyon",
                format!("{} ({})", self.version, self.package_format),
            ),
            (
                "System",
                known(self.distro.clone().map(|name| match &self.distro_version {
                    Some(version) => format!("{name} {version}"),
                    None => name,
                })),
            ),
            ("COSMIC", known(self.cosmic.clone())),
            (
                "Graphics",
                known(self.gpu.as_ref().map(|makers| makers.join(", "))),
            ),
        ]
    }
    fn is_about(&self, crash: &Crash) -> bool {
        (&self.version, self.part, &self.place) == (&crash.version, crash.part, &crash.place)
    }
    #[cfg(test)]
    pub fn sample(part: Part) -> Self {
        Self {
            schema: 1,
            kind: "crash",
            version: "0.9.6".into(),
            part,
            place: Some("src/settings/view/pages.rs:210".into()),
            times: 2,
            package_format: "deb",
            distro: Some("pop".into()),
            distro_version: Some("24.04".into()),
            cosmic: Some("1.12.0".into()),
            gpu: Some(vec!["amd", "nvidia"]),
        }
    }
}

/// The latest crash nobody answered yet.
pub async fn pending() -> Option<Report> {
    let path = path()?;
    let crash = tokio::task::spawn_blocking(move || Log::load(&path).pending().cloned())
        .await
        .ok()??;
    Some(Report::new(crash).await)
}
/// Don't ask about this crash again.
pub fn answer(report: &Report) {
    if let Some(path) = path() {
        let _ = answer_at(&path, report);
    }
}
fn answer_at(path: &Path, report: &Report) -> Result<(), String> {
    let mut log = Log::load(path);
    for crash in log.crashes.iter_mut().filter(|c| report.is_about(c)) {
        crash.answered = true;
    }
    log.save(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crash(place: &str) -> Crash {
        Crash {
            version: "0.9.6".into(),
            part: Part::Settings,
            place: Some(place.into()),
            times: 1,
            answered: false,
        }
    }

    #[test]
    fn a_place_never_says_where_the_source_was_built() {
        for (file, expected) in [
            ("src/settings/view.rs", Some("src/settings/view.rs:7")),
            (
                "vendor/iced_winit/src/lib.rs",
                Some("vendor/iced_winit/src/lib.rs:7"),
            ),
            (
                "/home/ana/.cargo/registry/src/index.crates.io-6f17d22bba15001f/zbus-5.17.0/src/lib.rs",
                Some("zbus-5.17.0/src/lib.rs:7"),
            ),
            (
                "/home/ana/.cargo/git/checkouts/iced-3f2a/22c073b/core/src/widget/tree.rs",
                Some("iced/core/src/widget/tree.rs:7"),
            ),
            (
                "/home/ana/halcyon/vendor/iced_winit/src/lib.rs",
                Some("vendor/iced_winit/src/lib.rs:7"),
            ),
            (
                "/rustc/4a4ef493e3a1488c6e321570238084b7bbe8/library/core/src/option.rs",
                Some("library/core/src/option.rs:7"),
            ),
            (
                "library/std/src/io/stdio.rs",
                Some("library/std/src/io/stdio.rs:7"),
            ),
            ("/home/ana/secret/main.rs", None),
            ("/home/ana/vendor/my file.rs", None),
            ("src/../../ana.rs", None),
            ("src/main.txt", None),
        ] {
            let found = place(file, 7);
            assert_eq!(found.as_deref(), expected, "{file}");
            assert!(!found.unwrap_or_default().contains("ana"), "{file}");
        }
        assert_eq!(place("src/main.rs", 0), None);
    }

    #[test]
    fn each_crash_is_announced_once_and_counted_after_that() {
        let mut log = Log::default();
        assert!(log.add(crash("src/a.rs:1")));
        assert!(log.add(crash("src/b.rs:1")));
        assert!(!log.add(crash("src/a.rs:1")), "seen before");
        assert_eq!(log.pending().unwrap().place.as_deref(), Some("src/a.rs:1"));
        assert_eq!(log.pending().unwrap().times, 2);
        for line in 1..20 {
            log.add(crash(&format!("src/c.rs:{line}")));
        }
        assert_eq!(log.crashes.len(), MAX_CRASHES);
    }

    #[tokio::test]
    async fn an_answer_lasts_and_the_next_crash_is_still_offered() {
        let dir = std::env::temp_dir().join(format!("halcyon-crash-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("crashes.json");
        std::fs::write(&path, b"damaged").unwrap();
        let mut log = Log::load(&path);
        log.add(crash("src/a.rs:1"));
        log.add(crash("src/b.rs:1"));
        log.save(&path).unwrap();
        let report = Report::new(crash("src/b.rs:1")).await;
        answer_at(&path, &report).unwrap();
        let mut log = Log::load(&path);
        assert_eq!(log.pending().unwrap().place.as_deref(), Some("src/a.rs:1"));
        assert!(!log.add(crash("src/b.rs:1")), "answered crashes stay quiet");
        assert_eq!(log.pending().unwrap().place.as_deref(), Some("src/a.rs:1"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The collector accepts these keys and no others (worker/src/crash.js).
    #[test]
    fn the_report_holds_what_the_card_shows_and_nothing_else() {
        let report = Report::sample(Part::Settings);
        let sent = serde_json::to_value(&report).unwrap();
        let mut keys: Vec<_> = sent.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        let collector = include_str!("../scripts/usage/worker/src/crash.js");
        assert!(collector.contains(&format!("'{}'", keys.join(","))));
        let shown: String = report.lines().into_iter().map(|(_, v)| v + "\n").collect();
        for (key, value) in sent.as_object().unwrap() {
            let values = match value {
                serde_json::Value::Array(items) => items.clone(),
                other => vec![other.clone()],
            };
            for value in values {
                let text = value.as_str().map_or(value.to_string(), str::to_lowercase);
                assert!(
                    matches!(key.as_str(), "schema" | "kind")
                        || shown.to_lowercase().contains(&text),
                    "{key}: {text}"
                );
            }
        }
    }
}
