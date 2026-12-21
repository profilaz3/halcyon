//! Settings ownership belongs to the binary, shared by every launch path.
//! Locks are scoped to the same configuration directory as the command mailbox.
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process::{Command, ExitStatus};
use std::time::{Duration, Instant};

const HANDOFF_TIMEOUT: Duration = Duration::from_secs(15);

fn in_widget_service(cgroup: &str) -> bool {
    cgroup.lines().any(|line| {
        line.splitn(3, ':')
            .nth(2)
            .is_some_and(|path| path.split('/').any(|part| part == "halcyon.service"))
    })
}

/// Whether this process runs inside the widgets' service.
pub fn in_widget_service_now() -> bool {
    fs::read_to_string("/proc/self/cgroup").is_ok_and(|cgroup| in_widget_service(&cgroup))
}

fn scope() -> Command {
    let mut command = Command::new("/usr/bin/systemd-run");
    // A scope moves the new process out of halcyon.service's cgroup while
    // retaining the caller's environment (Wayland, config overrides, etc.).
    // Unlike setsid, this survives the widget service's control-group stop.
    command.args([
        "--user",
        "--scope",
        "--collect",
        "--quiet",
        "--slice=app.slice",
    ]);
    command
}

fn scope_command(executable: &Path, args: impl Iterator<Item = std::ffi::OsString>) -> Command {
    let mut command = scope();
    command.arg(format!(
        "--unit=halcyon-settings-{}.scope",
        std::process::id()
    ));
    command.arg("--").arg(executable).args(args);
    command
}

/// `program` with `args`, in an application scope of its own when started
/// from inside the widgets' service. Stopping or restarting the service
/// (after an upgrade, say) ends everything in its control group, and a
/// browser or editor opened from a widget must outlive it.
pub fn independent_command(program: &Path, args: &[String], in_service: bool) -> Command {
    let mut command = if in_service {
        let mut command = scope();
        command.arg("--").arg(program);
        command
    } else {
        Command::new(program)
    };
    command.args(args);
    command
}

/// Only service descendants need moving. Direct desktop/terminal launches
/// already have an independent lifetime. The scope child sees its new cgroup
/// and continues through normal ownership, without a bypass flag or env marker.
pub fn independent_scope() -> io::Result<Option<ExitStatus>> {
    if !in_widget_service(&fs::read_to_string("/proc/self/cgroup")?) {
        return Ok(None);
    }
    scope_command(&std::env::current_exe()?, std::env::args_os().skip(1))
        .status()
        .map(Some)
}

// An exec keeps its PID. Another Settings launched by a descendant must
// ignore this hint, even if it inherited a copy of the environment.
const REOPEN: &str = "HALCYON_SETTINGS_REOPEN";

#[derive(Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RestartView {
    pub size: [u32; 2],
    pub maximized: bool,
    pub scroll: u32,
}

impl RestartView {
    fn decode(raw: &str) -> Option<Self> {
        let (owner, view) = serde_json::from_str::<(u32, Self)>(raw).ok()?;
        (owner == std::process::id()).then_some(view)
    }

    pub fn for_current_process() -> Option<Self> {
        Self::decode(&std::env::var(REOPEN).ok()?)
    }
}

/// Exec from the open window. On failure the same process still owns its
/// lock, its editors and its Wayland connection. Never search PATH for an
/// unrelated copy when an update goes away during the handoff.
pub fn restart(new: &crate::upgrade::Program, page: &str, view: RestartView) -> io::Error {
    use std::os::unix::process::CommandExt;
    if !new.is_installed_replacement() {
        return io::Error::other("The installed program changed during restart.");
    }
    let Ok(hint) = serde_json::to_string(&(std::process::id(), view)) else {
        return io::Error::other("Could not prepare the Settings window.");
    };
    Command::new(&new.path)
        .args(["--settings", page])
        .env(REOPEN, hint)
        .exec()
}

fn lock_file(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(path)
}

fn try_lock(file: &File) -> io::Result<bool> {
    match file.try_lock() {
        Ok(()) => Ok(true),
        Err(TryLockError::WouldBlock) => Ok(false),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

fn wait(deadline: Instant) -> io::Result<()> {
    if Instant::now() >= deadline {
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "Settings did not accept the page request. Try again when the window responds.",
        ));
    }
    std::thread::sleep(Duration::from_millis(20));
    Ok(())
}

/// Returns the lifetime lock for the sole window owner, or None after the
/// existing owner consumes this request. Hold the returned file until UI exit.
pub fn prepare(config: &Path, request: &[u8]) -> io::Result<Option<File>> {
    prepare_until(config, request, Instant::now() + HANDOFF_TIMEOUT)
}

fn prepare_until(config: &Path, request: &[u8], deadline: Instant) -> io::Result<Option<File>> {
    let directory = config
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(directory)?;
    // Serialize writers until consumption, so simultaneous launchers cannot
    // overwrite a page that the owner has not read yet. This is a request lock,
    // not a second ownership mechanism. Stable inodes are never removed.
    let requests = lock_file(&directory.join("settings-requests.lock"))?;
    while !try_lock(&requests)? {
        wait(deadline)?;
    }
    let owner = lock_file(&directory.join("settings.lock"))?;
    let mailbox = directory.join("settings-command.json");
    let mut sent = false;
    loop {
        if sent && !mailbox.try_exists()? {
            return Ok(None);
        }
        if try_lock(&owner)? {
            match fs::remove_file(&mailbox) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
            return Ok(Some(owner));
        }
        if !sent && !mailbox.try_exists()? {
            let temporary = directory.join(format!(".settings-command-{}.tmp", std::process::id()));
            let result = (|| {
                let mut file = OpenOptions::new()
                    .write(true)
                    .create(true)
                    .truncate(true)
                    .mode(0o600)
                    .open(&temporary)?;
                file.write_all(request)?;
                file.sync_all()?;
                fs::rename(&temporary, &mailbox)
            })();
            let _ = fs::remove_file(temporary);
            result?;
            sent = true;
        }
        wait(deadline)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct Fixture(std::path::PathBuf);
    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "halcyon-lifecycle-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn config(&self) -> std::path::PathBuf {
            self.0.join("config.json")
        }
        fn consume(&self) -> Vec<u8> {
            let path = self.0.join("settings-command.json");
            let deadline = Instant::now() + Duration::from_secs(5);
            while !path.exists() {
                wait(deadline).unwrap();
            }
            let bytes = fs::read(&path).unwrap();
            fs::remove_file(path).unwrap();
            bytes
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn reopening_a_window_never_affects_another_process() {
        let view = RestartView {
            size: [1080, 720],
            maximized: true,
            scroll: 302,
        };
        let encode = |owner| serde_json::to_string(&(owner, &view)).unwrap();
        assert_eq!(RestartView::decode(&encode(0)), None);
        assert_eq!(RestartView::decode("invalid"), None);
        assert_eq!(RestartView::decode(&encode(std::process::id())), Some(view));
    }

    #[test]
    fn restart_rejects_an_unrelated_executable_without_leaving_the_owner() {
        let fixture = Fixture::new();
        let owner = prepare(&fixture.config(), b"{}").unwrap().unwrap();
        let program = fixture.0.join("halcyon");
        fs::write(&program, b"unrelated").unwrap();
        let other = crate::upgrade::Program::at(&program).unwrap();
        assert_eq!(
            restart(&other, "home", RestartView::default()).kind(),
            io::ErrorKind::Other
        );
        assert!(!try_lock(&lock_file(&fixture.0.join("settings.lock")).unwrap()).unwrap());
        drop(owner);
    }

    #[test]
    fn widget_descendants_use_an_independent_application_scope() {
        for group in [
            "0::/user.slice/halcyon.service",
            "1:name=systemd:/user/halcyon.service/child",
        ] {
            assert!(in_widget_service(group));
        }
        for group in [
            "0::/user.slice/app.slice/halcyon-settings-123.scope",
            "0::/user.slice/app-terminal.scope",
            "0::/halcyon.service-other",
        ] {
            assert!(!in_widget_service(group));
        }
        let command = scope_command(
            Path::new("/private/bin/halcyon"),
            ["--settings", "calendar"].into_iter().map(Into::into),
        );
        let args: Vec<_> = command.get_args().map(|s| s.to_str().unwrap()).collect();
        assert!(args.contains(&"--scope"));
        assert!(args.contains(&"--slice=app.slice"));
        assert!(args.ends_with(&["--", "/private/bin/halcyon", "--settings", "calendar"]));
        assert_eq!(
            command.get_envs().count(),
            0,
            "inherit the session/config environment"
        );
    }

    #[test]
    fn programs_opened_from_the_widget_service_outlive_it() {
        let args = vec!["https://example.com/a b".to_string()];
        let program = Path::new("/usr/bin/xdg-open");
        let inside = independent_command(program, &args, true);
        assert_eq!(inside.get_program(), "/usr/bin/systemd-run");
        let inside: Vec<_> = inside.get_args().map(|s| s.to_str().unwrap()).collect();
        assert!(inside.contains(&"--scope") && inside.contains(&"--slice=app.slice"));
        assert!(
            !inside.iter().any(|arg| arg.starts_with("--unit=")),
            "each opened program gets a scope name of its own"
        );
        assert!(inside.ends_with(&["--", "/usr/bin/xdg-open", "https://example.com/a b"]));
        // Started from a terminal or Settings: nothing to move out of.
        let outside = independent_command(program, &args, false);
        assert_eq!(outside.get_program(), "/usr/bin/xdg-open");
        let outside: Vec<_> = outside.get_args().map(|s| s.to_str().unwrap()).collect();
        assert_eq!(outside, ["https://example.com/a b"]);
    }

    #[test]
    fn repeated_launches_keep_one_owner_and_deliver_every_page() {
        let fixture = Fixture::new();
        let owner = prepare(&fixture.config(), br#"{"page":"overview"}"#)
            .unwrap()
            .unwrap();
        let launches: Vec<_> = ["calendar", "weather", "projects"]
            .into_iter()
            .map(|page| {
                let config = fixture.config();
                std::thread::spawn(move || {
                    let request = format!("{{\"page\":\"{page}\"}}");
                    assert!(prepare(&config, request.as_bytes()).unwrap().is_none());
                })
            })
            .collect();
        let mut delivered: Vec<_> = (0..3)
            .map(|_| String::from_utf8(fixture.consume()).unwrap())
            .collect();
        delivered.sort();
        assert_eq!(
            delivered,
            [
                r#"{"page":"calendar"}"#,
                r#"{"page":"projects"}"#,
                r#"{"page":"weather"}"#
            ]
        );
        for launch in launches {
            launch.join().unwrap();
        }
        drop(owner);
        assert!(prepare(&fixture.config(), b"{}").unwrap().is_some());
    }

    #[test]
    fn owner_exit_during_handoff_promotes_waiting_launch() {
        let fixture = Fixture::new();
        let owner = prepare(&fixture.config(), b"{}").unwrap().unwrap();
        let config = fixture.config();
        let launch =
            std::thread::spawn(move || prepare(&config, br#"{"page":"calendar"}"#).unwrap());
        let deadline = Instant::now() + Duration::from_secs(5);
        while !fixture.0.join("settings-command.json").exists() {
            wait(deadline).unwrap();
        }
        drop(owner);
        let replacement = launch.join().unwrap().unwrap();
        assert!(!fixture.0.join("settings-command.json").exists());
        drop(replacement);
    }

    #[test]
    fn unresponsive_owner_times_out_without_overwriting_pending_request() {
        let fixture = Fixture::new();
        let _owner = prepare(&fixture.config(), b"{}").unwrap().unwrap();
        let mailbox = fixture.0.join("settings-command.json");
        fs::write(&mailbox, b"earlier request").unwrap();
        let result = prepare_until(
            &fixture.config(),
            b"new request",
            Instant::now() + Duration::from_millis(40),
        );
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::TimedOut);
        assert_eq!(fs::read(mailbox).unwrap(), b"earlier request");
    }
}
