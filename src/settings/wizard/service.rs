//! Apply and Undo write the desktop once. Starting or restoring the widget
//! service is a separate, retryable operation with one final result.
use super::Service;
use crate::settings::{Message, Task, setup_restore_steps, setup_start_steps};
use std::{path::Path, time::Duration};

pub(in crate::settings) const RETRY_BUTTON: &str = "wizard-retry-service";

/// Retry disappears during the request. When it comes back, keep the
/// keyboard near the error unless the user has moved to another control.
pub(in crate::settings) fn focus_retry() -> Task<Message> {
    use cosmic::iced::{advanced::widget::operation::focusable, runtime::task};
    task::widget(focusable::count()).then(|count| {
        if count.focused.is_some() {
            Task::none()
        } else {
            cosmic::widget::button::focus(RETRY_BUTTON.into())
        }
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    Start(bool),
    Restore(Service),
}

impl Goal {
    pub fn target(self) -> Service {
        match self {
            Self::Start(startup) => Service {
                running: true,
                startup,
            },
            Self::Restore(before) => before,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub id: u64,
    pub goal: Goal,
}

#[derive(Clone, Debug)]
pub struct Failure {
    pub shown: &'static str,
    pub details: String,
}

#[derive(Clone, Debug, Default)]
pub enum Change {
    #[default]
    Idle,
    Pending(Request),
    Failed(Request, Failure),
}

impl Change {
    pub fn busy(&self) -> bool {
        matches!(self, Self::Pending(_))
    }

    pub fn failure(&self) -> Option<&Failure> {
        match self {
            Self::Failed(_, failure) => Some(failure),
            _ => None,
        }
    }

    pub fn begin(&mut self, goal: Goal) -> Task<Message> {
        let request = Request {
            id: super::next_view(),
            goal,
        };
        *self = Self::Pending(request);
        cosmic::task::future(async move {
            let result = change(Path::new("/usr/bin/systemctl"), goal).await;
            Message::SetupServiceDone(request, result)
        })
    }
}

async fn systemctl(program: &Path, args: &[&str]) -> Result<std::process::Output, String> {
    let command = tokio::process::Command::new(program)
        .arg("--user")
        .args(args)
        .arg(crate::paths::SERVICE)
        .kill_on_drop(true)
        .output();
    tokio::time::timeout(Duration::from_secs(15), command)
        .await
        .map_err(|_| format!("systemctl {} timed out", args[0]))?
        .map_err(|e| e.to_string())
}

fn diagnostic(output: &std::process::Output) -> String {
    let error = String::from_utf8_lossy(&output.stderr);
    if error.trim().is_empty() {
        return format!(
            "{} ({})",
            String::from_utf8_lossy(&output.stdout).trim(),
            output.status
        );
    }
    error.trim().into()
}

async fn change(program: &Path, goal: Goal) -> Result<(), Failure> {
    let target = goal.target();
    let steps = match goal {
        Goal::Start(startup) => setup_start_steps(startup),
        Goal::Restore(before) => setup_restore_steps(before),
    };
    let running = if target.running {
        "The widgets couldn’t start."
    } else {
        "The widgets couldn’t stop."
    };
    let startup = "Halcyon couldn’t update the widget sign-in preference.";
    // Even if saving the sign-in preference fails, try to restore the
    // current session. A successful second step must not hide the first.
    let mut failure = None;
    for (args, _) in steps {
        let shown = if args.contains(&"--now") || matches!(args[0], "start" | "stop") {
            running
        } else {
            startup
        };
        let details = match systemctl(program, &args).await {
            Ok(out) if out.status.success() => continue,
            Ok(out) => diagnostic(&out),
            Err(details) => details,
        };
        failure = Some(Failure { shown, details });
    }
    if let Some(failure) = failure {
        return Err(failure);
    }

    // A systemctl command can succeed while the service exits immediately.
    // A missing session bus is not evidence of an inactive or disabled unit.
    for (verb, wanted, shown) in [
        ("is-active", target.running, running),
        ("is-enabled", target.startup, startup),
    ] {
        let out = systemctl(program, &[verb])
            .await
            .map_err(|details| Failure { shown, details })?;
        let state = String::from_utf8_lossy(&out.stdout);
        let confirmed = match (verb, wanted) {
            ("is-active", true) => matches!(state.trim(), "active" | "reloading"),
            ("is-active", false) => state.trim() == "inactive",
            (_, true) => state.trim() == "enabled",
            (_, false) => state.trim() == "disabled",
        };
        if out.status.success() != wanted || !confirmed {
            return Err(Failure {
                shown,
                details: diagnostic(&out),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_env::TempPath;
    use std::{fs, os::unix::fs::PermissionsExt};

    /// The test never invokes the session's systemctl.
    fn fixture() -> TempPath {
        let program = TempPath::new("setup-service").at("systemctl");
        fs::write(
            &program,
            r#"#!/bin/sh
set -eu
cd "$(dirname "$0")"
test "$1" = --user
echo "$2" >> calls
case "$2" in
    enable) touch enabled; if [ "$3" = --now ]; then touch active; fi ;;
    disable) if [ -f blocked ]; then echo 'denied' >&2; exit 1; fi; rm -f enabled ;;
    start) touch active ;;
    stop) rm -f active ;;
    is-active)
        if [ -f offline ]; then echo 'no bus' >&2; exit 1; fi
        if [ -f active ] && [ ! -f crashed ]; then echo active; else echo inactive; exit 3; fi ;;
    is-enabled)
        if [ -f enabled ]; then echo enabled; else echo disabled; exit 1; fi ;;
    *) exit 2 ;;
esac
"#,
        )
        .unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
        program
    }

    #[tokio::test]
    async fn apply_and_restore_check_running_and_sign_in_independently() {
        let unit = fixture();
        for startup in [true, false] {
            change(&unit, Goal::Start(startup)).await.unwrap();
            assert!(unit.root().join("active").exists());
            assert_eq!(unit.root().join("enabled").exists(), startup);
            for running in [false, true] {
                change(&unit, Goal::Restore(Service { running, startup }))
                    .await
                    .unwrap();
                assert_eq!(unit.root().join("active").exists(), running);
                assert_eq!(unit.root().join("enabled").exists(), startup);
            }
        }
    }

    #[tokio::test]
    async fn partial_success_crash_and_unavailable_bus_never_report_ready() {
        let unit = fixture();
        let flag = |name: &str| unit.root().join(name);
        fs::write(flag("blocked"), "").unwrap();
        let failed = change(&unit, Goal::Start(false)).await.unwrap_err();
        assert_eq!(failed.details, "denied");
        assert!(failed.shown.contains("sign-in"));
        assert_eq!(
            fs::read_to_string(flag("calls")).unwrap(),
            "disable\nstart\n"
        );
        fs::remove_file(flag("blocked")).unwrap();
        fs::write(flag("crashed"), "").unwrap();
        let failed = change(&unit, Goal::Start(true)).await.unwrap_err();
        assert!(failed.details.contains("inactive"));
        fs::write(flag("offline"), "").unwrap();
        let failed = change(&unit, Goal::Restore(Service::default()))
            .await
            .unwrap_err();
        assert_eq!(failed.details, "no bus");
    }
}
