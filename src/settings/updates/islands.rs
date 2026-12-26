//! Included Islands payload. The guarded helper switches the running session
//! when it can, and otherwise the next one (ADR 0043).
use super::{Failure, Identity, Settings, SettingsMessage, Task, identity, packagekit};
use crate::desktop::islands::{CompatibilityStatus, Installation, Provenance};
use crate::settings::view::Host;
use std::{process::Stdio, time::Duration};
use tokio::sync::watch;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Idle,
    Enabling,
    Disabling,
    Failed(Failure),
    DisableFailed(Failure),
}
#[derive(Default)]
pub struct State {
    pub phase: Phase,
    /// Why the last change waits for a sign-in, if it does.
    pub waiting: Option<&'static str>,
    /// Whether the last choice needs Islands or COSMIC's own panel, until the
    /// package check has answered and nothing is switching.
    wanted: Option<bool>,
    generation: u64,
    cancellation: Option<watch::Sender<bool>>,
}
impl State {
    pub fn busy(&self) -> bool {
        matches!(self.phase, Phase::Enabling | Phase::Disabling)
    }
    fn reset(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        if let Some(cancel) = self.cancellation.take() {
            let _ = cancel.send(true);
        }
        self.phase = Phase::Idle;
        self.waiting = None;
    }
}
impl Drop for State {
    fn drop(&mut self) {
        if let Some(cancel) = self.cancellation.take() {
            let _ = cancel.send(true);
        }
    }
}
#[derive(Clone, Debug)]
pub enum Message {
    Enable,
    Disable,
    Enabled(u64, Activation),
    Recheck,
}
fn message(value: Message) -> SettingsMessage {
    SettingsMessage::Updates(super::Message::Islands(value))
}
/// Choosing floating groups is asking for the panel that draws them, and
/// undoing that choice for the panel from before (ADR 0060).
pub(in crate::settings) fn want(settings: &mut Settings, on: bool) -> Task<SettingsMessage> {
    settings.updates.islands.wanted = Some(on);
    follow(settings)
}
/// Starts the wanted panel as soon as that can be decided.
pub(in crate::settings) fn follow(settings: &mut Settings) -> Task<SettingsMessage> {
    let host = settings.panel_host();
    if matches!(host, Host::Checking | Host::Switching) {
        return Task::none();
    }
    // `update` refuses what this installation can't do. The row then says why.
    let task = match settings.updates.islands.wanted.take() {
        Some(true) if host != Host::Running => update(settings, Message::Enable),
        Some(false) => update(settings, Message::Disable),
        _ => return Task::none(),
    };
    if settings.updates.islands.phase == Phase::Enabling {
        settings.profiles.islands_starting();
    }
    task
}
pub(super) fn update(settings: &mut Settings, value: Message) -> Task<SettingsMessage> {
    let state = &mut settings.updates.islands;
    match value {
        Message::Enable
            if !state.busy()
                && !settings.installation_busy
                && can_start(&settings.desktop.islands.installation)
                && settings
                    .updates
                    .identity
                    .as_ref()
                    .is_some_and(Identity::can_enable_islands) =>
        {
            state.reset();
            state.phase = Phase::Enabling;
            let (sender, cancel) = watch::channel(false);
            state.cancellation = Some(sender);
            let token = state.generation;
            return cosmic::task::future(async move {
                message(Message::Enabled(token, enable(cancel).await))
            });
        }
        Message::Disable
            if !state.busy()
                && !settings.installation_busy
                && can_disable(&settings.desktop.islands.installation)
                && settings
                    .updates
                    .identity
                    .as_ref()
                    .is_some_and(Identity::can_enable_islands) =>
        {
            state.reset();
            state.phase = Phase::Disabling;
            let (sender, cancel) = watch::channel(false);
            state.cancellation = Some(sender);
            let token = state.generation;
            return cosmic::task::future(async move {
                message(Message::Enabled(token, disable(cancel).await))
            });
        }
        Message::Enabled(token, result) if token == state.generation && state.busy() => {
            state.cancellation = None;
            state.waiting = result.waiting;
            if let Some(failure) = &result.failure {
                failure.count("islands");
            }
            let chose_standard = state.phase == Phase::Disabling
                && result.failure.is_none()
                && matches!(
                    result.observed,
                    Some(Installation::Installed { enabled: false, .. })
                );
            state.phase = match result.failure {
                Some(failure) if state.phase == Phase::Disabling => Phase::DisableFailed(failure),
                Some(failure) => Phase::Failed(failure),
                None => Phase::Idle,
            };
            if let Some(installation) = result.observed {
                settings.desktop.islands.installation = installation;
            }
            // A deliberate switch back is also a choice to keep the standard
            // panel. Don't offer to re-enable it on every visit to Home.
            if chose_standard && !settings.config.islands_offer_dismissed {
                settings.save(serde_json::json!({"islands_offer_dismissed": true}));
            }
            return refresh_installation(settings);
        }
        Message::Recheck if !state.busy() => {
            state.reset();
            return refresh_installation(settings);
        }
        _ => {}
    }
    Task::none()
}
fn refresh_installation(settings: &mut Settings) -> Task<SettingsMessage> {
    // RefreshInstallation already starts package inspection. A second
    // Inspect would invalidate the first result and duplicate the probe.
    settings.handle(SettingsMessage::RecheckInstallation)
}
pub fn can_enable(installation: &Installation) -> bool {
    let Installation::Installed {
        provenance: Provenance::Package,
        enabled: false,
        compatible,
        status,
        ..
    } = installation
    else {
        return false;
    };
    // Disabled packages intentionally skip native measurement. Offer the explicit
    // request, then let the guarded helper qualify/stage it under its own lock.
    // An earlier failure doesn't outlast turning Islands off (ADR 0044).
    // Ownership warnings must not become a generic retry button.
    matches!(
        (compatible, status),
        (Some(true), None)
            | (
                None | Some(true),
                Some(CompatibilityStatus::Disabled | CompatibilityStatus::PreviousFailure)
            )
    )
}
/// Turned on, but it stopped or never started, so the standard panel runs
/// until someone asks for another try.
pub fn can_retry(installation: &Installation) -> bool {
    matches!(
        installation,
        Installation::Installed {
            provenance: Provenance::Package,
            enabled: true,
            compatible: None | Some(true),
            status: Some(CompatibilityStatus::PreviousFailure | CompatibilityStatus::Standard),
            ..
        }
    )
}
/// Whether the helper may be asked to start Islands now.
pub fn can_start(installation: &Installation) -> bool {
    can_enable(installation) || can_switch(installation) || can_retry(installation)
}
/// Turned on, or updated, for the next sign-in. The same helper can bring it
/// into this session.
pub fn can_switch(installation: &Installation) -> bool {
    matches!(
        installation,
        Installation::Installed {
            provenance: Provenance::Package,
            enabled: true,
            status: Some(CompatibilityStatus::LogoutRequired),
            ..
        }
    )
}
pub fn can_disable(installation: &Installation) -> bool {
    matches!(
        installation,
        Installation::Installed {
            provenance: Provenance::Package,
            enabled: true,
            ..
        }
    )
}
async fn disable(cancel: watch::Receiver<bool>) -> Activation {
    if identity::isolated()
        || !identity::inspect().await.can_enable_islands()
        || !identity::islands_cli_verified()
    {
        return Failure::InstallationChanged.into();
    }
    if !discover().await.as_ref().is_ok_and(can_disable) {
        return Failure::InstallationChanged.into();
    }
    let mut command = tokio::process::Command::new("/usr/bin/halcyon-islands");
    command.arg("disable");
    let operation = run_activation(command, cancel, Duration::from_secs(60)).await;
    match discover().await {
        Ok(observed) => {
            let off = matches!(observed, Installation::Installed { enabled: false, .. });
            Activation {
                observed: Some(observed),
                waiting: operation.as_ref().ok().copied().flatten(),
                failure: if off {
                    None
                } else {
                    Some(operation.err().unwrap_or(Failure::Activation))
                },
            }
        }
        Err(error) => operation.err().unwrap_or(error).into(),
    }
}
async fn discover() -> Result<Installation, Failure> {
    tokio::task::spawn_blocking(|| {
        crate::desktop::DesktopStore::from_env()
            .map(|store| Installation::discover(&store))
            .map_err(|_| Failure::Failed)
    })
    .await
    .map_err(|_| Failure::Failed)?
}
#[derive(Clone, Debug)]
pub struct Activation {
    observed: Option<Installation>,
    waiting: Option<&'static str>,
    failure: Option<Failure>,
}
impl From<Failure> for Activation {
    fn from(failure: Failure) -> Self {
        Self {
            observed: None,
            waiting: None,
            failure: Some(failure),
        }
    }
}
fn activation_result(
    operation: Result<Option<&'static str>, Failure>,
    observed: Result<Installation, Failure>,
) -> Activation {
    match observed {
        Ok(installation) => {
            // A helper can finish staging just before its deadline. Conversely,
            // an interrupted journal is not proof that nothing changed.
            let staged = matches!(
                installation,
                Installation::Installed {
                    provenance: Provenance::Package,
                    enabled: true,
                    status: Some(
                        CompatibilityStatus::Ready
                            | CompatibilityStatus::LogoutRequired
                            | CompatibilityStatus::ReleaseChanged
                    ),
                    ..
                }
            );
            Activation {
                observed: Some(installation),
                waiting: operation.as_ref().ok().copied().flatten(),
                failure: if staged {
                    None
                } else {
                    Some(operation.err().unwrap_or(Failure::Activation))
                },
            }
        }
        Err(error) => operation.err().unwrap_or(error).into(),
    }
}
async fn run_activation(
    mut command: tokio::process::Command,
    mut cancel: watch::Receiver<bool>,
    limit: Duration,
) -> Result<Option<&'static str>, Failure> {
    // This owner outlives a dropped UI future. State::drop closes/signals the
    // watch, so it still kills and reaps the helper before exiting. kill_on_drop
    // is the final guard for runtime teardown, not the timeout implementation.
    tokio::spawn(async move {
        if *cancel.borrow() || cancel.has_changed().is_err() {
            return Err(Failure::Cancelled);
        }
        let mut child = command
            .kill_on_drop(true)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|_| Failure::Failed)?;
        let (running, ended) = watch::channel(());
        let stdout = tokio::spawn(bounded_output(child.stdout.take(), ended.clone()));
        let stderr = tokio::spawn(bounded_output(child.stderr.take(), ended));
        let status = tokio::select! {
            biased;
            _ = packagekit::cancelled(&mut cancel) => Err(Failure::Cancelled),
            _ = tokio::time::sleep(limit) => Err(Failure::Timeout),
            result = child.wait() => result.map_err(|_| Failure::Failed),
        };
        drop(running);
        match status {
            Ok(status) if status.success() => Ok(waiting(&stdout.await.unwrap_or_default())),
            Ok(_) => {
                let stdout = stdout.await.unwrap_or_default();
                let stderr = stderr.await.unwrap_or_default();
                Err(refusal(&stdout, &stderr).map_or(Failure::Activation, Failure::IslandsRefused))
            }
            Err(error) => {
                child.kill().await.map_err(|_| Failure::Activation)?;
                Err(error)
            }
        }
    })
    .await
    .map_err(|_| Failure::Activation)?
}
/// Reads at most 64 KiB while the helper runs. Once it has ended, a stray
/// descendant that keeps the pipe open is waited for no longer than a second.
async fn bounded_output<R: tokio::io::AsyncRead + Unpin>(
    pipe: Option<R>,
    mut ended: watch::Receiver<()>,
) -> String {
    use tokio::io::AsyncReadExt;
    let Some(pipe) = pipe else {
        return String::new();
    };
    let mut bytes = Vec::new();
    let mut pipe = pipe.take(64 * 1024);
    tokio::select! {
        _ = pipe.read_to_end(&mut bytes) => {}
        // Nothing is ever sent: the channel closes when the helper has ended.
        _ = async {
            let _ = ended.changed().await;
            tokio::time::sleep(Duration::from_secs(1)).await;
        } => {}
    }
    String::from_utf8_lossy(&bytes).into_owned()
}
pub const RELEASE_CHANGED: &str = "COSMIC was updated to a new release while you were signed in. Sign out and back in once to use Islands.";
/// Why the helper left a change for the next sign-in, or `None` when the
/// running session already took it.
fn waiting(stdout: &str) -> Option<&'static str> {
    let waits = |reason: &str| stdout.contains(reason);
    Some(if waits("panel_predates_switching") {
        "This panel started before Halcyon was updated. Sign out and back in once. After that, switching is instant."
    } else if waits("session_path") {
        "This session started before Halcyon’s panel was set up. Sign out and back in once. After that, switching is instant."
    } else if waits("cosmic_release_changed") {
        RELEASE_CHANGED
    } else if waits("switch_limit") {
        "You’ve switched panels many times since signing in. Sign out and back in to use this change."
    } else if waits(r#""next_login": true"#) || waits("Sign out and back in") {
        "Sign out and back in to use this change."
    } else {
        return None;
    })
}
/// Turns the helper's machine-readable refusal into something a person can act on.
/// Unknown reasons keep the generic message rather than guessing.
fn refusal(stdout: &str, stderr: &str) -> Option<&'static str> {
    if stderr.contains("PATH must put ~/.local/bin before /usr/bin") {
        return Some(
            "Islands needs ~/.local/bin ahead of /usr/bin in your session PATH. Fix your shell profile, sign out and back in, then try again.",
        );
    }
    if stderr.contains("previous Islands failure") {
        return Some(
            "Islands failed at an earlier sign-in, so the standard panel stays in use. Check Islands diagnostics before retrying.",
        );
    }
    let reason = stdout
        .lines()
        .rev()
        .find_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())?
        .get("reason")?
        .as_str()?
        .to_owned();
    Some(match reason.as_str() {
        "unowned_selector" => {
            "Another program put its own cosmic-panel in ~/.local/bin. Move it away, then try again."
        }
        "owned_files_changed" | "generation_missing" => {
            "Islands files in your home folder were changed outside Halcyon. Check Islands diagnostics before retrying."
        }
        "startup_failed" => {
            "Islands didn’t start, so the standard panel is back. You can try again."
        }
        "busy" => "Islands is already being changed. Try again in a moment.",
        "session_unknown" => {
            "Couldn’t identify the COSMIC session for this display. Open Halcyon from COSMIC’s app launcher and try again."
        }
        "not_cosmic_session" => {
            "Islands needs a COSMIC desktop session. Open Halcyon in COSMIC and try again."
        }
        "unsupported_data_location" => {
            "Islands needs the default data folder. Unset XDG_DATA_HOME for your session, then try again."
        }
        "unsupported_cosmic_family" | "no_qualified_cohort" | "installed_runtime_unqualified" => {
            "This Islands release doesn’t support your COSMIC version yet. The standard panel stays in use."
        }
        "package_absent"
        | "package_version_mismatch"
        | "package_changed_during_staging"
        | "not_installed_package"
        | "non_monotonic_version" => Failure::IslandsMismatch.label(),
        _ => return None,
    })
}
async fn enable(cancel: watch::Receiver<bool>) -> Activation {
    enable_checked(cancel)
        .await
        .unwrap_or_else(Activation::from)
}
async fn enable_checked(cancel: watch::Receiver<bool>) -> Result<Activation, Failure> {
    if identity::isolated() {
        return Err(Failure::InstallationChanged);
    }
    if !identity::inspect().await.can_enable_islands() || !identity::islands_cli_verified() {
        return Err(Failure::IslandsMismatch);
    }
    let installation = discover().await?;
    if !can_start(&installation) {
        return Err(Failure::InstallationChanged);
    }
    // No sudo or alternate activation path. The helper owns the record of an
    // earlier failure, locking, source/ABI admission, ownership, rollback and the panel restart.
    let mut command = tokio::process::Command::new("/usr/bin/halcyon-islands");
    command.arg("enable");
    let operation = run_activation(command, cancel, Duration::from_secs(60)).await;
    // Inspect only after the owned helper has exited, including interruption.
    Ok(activation_result(operation, discover().await))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    struct Fixture(std::path::PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    /// The helper's own words, so a reworded message can't silently turn into
    /// "Islands is on" while the old panel still runs.
    #[test]
    fn a_change_that_waits_for_sign_in_says_why() {
        let helper = include_str!("../../../packaging/islands/halcyon-islands");
        let session = include_str!("../../../companion/runtime_compatibility.py");
        for (source, reason) in [
            (helper, "panel_predates_switching"),
            (helper, "session_path"),
            (helper, "switch_limit"),
            (session, "cosmic_release_changed"),
        ] {
            assert!(source.contains(&format!("'{reason}'")), "{reason}");
            for stdout in [
                format!(r#"{{"state": "staged", "reason": "{reason}", "next_login": true}}"#),
                format!(
                    "The Islands panel is turned off. Sign out and back in to use the standard panel ({reason})."
                ),
            ] {
                let text = waiting(&stdout).unwrap();
                assert_ne!(text, "Sign out and back in to use this change.", "{reason}");
            }
        }
        for stdout in [
            r#"{"state": "staged", "reason": "panel_not_found", "next_login": true}"#,
            "The Islands panel is turned off. Sign out and back in to use the standard panel (panel_not_found).",
        ] {
            assert_eq!(
                waiting(stdout),
                Some("Sign out and back in to use this change.")
            );
        }
        for stdout in [
            r#"{"state": "running", "reason": "switched", "next_login": false}"#,
            "The Islands panel is turned off. The standard panel is running.",
        ] {
            assert_eq!(waiting(stdout), None);
        }
        assert!(helper.contains("'The standard panel is running.'"));
        assert!(refusal(r#"{"state": "blocked", "reason": "startup_failed"}"#, "").is_some());
    }
    #[test]
    fn only_a_packaged_panel_that_waits_can_switch() {
        let installation = |provenance, enabled, status| Installation::Installed {
            provenance,
            enabled,
            compatible: Some(true),
            status: Some(status),
            diagnostics: String::new(),
        };
        use CompatibilityStatus::{LogoutRequired, Ready, ReleaseChanged, Standard};
        assert!(can_switch(&installation(
            Provenance::Package,
            true,
            LogoutRequired
        )));
        for other in [
            installation(Provenance::Manual, true, LogoutRequired),
            installation(Provenance::Package, false, LogoutRequired),
            installation(Provenance::Package, true, Ready),
            installation(Provenance::Package, true, Standard),
            installation(Provenance::Package, true, ReleaseChanged),
            Installation::Absent,
        ] {
            assert!(!can_switch(&other), "{other:?}");
        }
    }
    #[tokio::test]
    async fn activation_helper_is_reaped_on_timeout_cancel_and_ui_drop() {
        for mode in ["timeout", "cancel", "drop"] {
            let root = Fixture(std::env::temp_dir().join(format!(
                    "halcyon-activation-{}-{mode}-{}",
                    std::process::id(),
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_nanos()
                )));
            std::fs::create_dir(&root.0).unwrap();
            let ready = root.0.join("ready");
            let changed = root.0.join("changed");
            let mut command = tokio::process::Command::new("/usr/bin/python3");
            command.arg("-c").arg(
                "import os,sys,time; from pathlib import Path; Path(sys.argv[1]).write_text(str(os.getpid())); time.sleep(30); Path(sys.argv[2]).write_text('late change')"
            ).arg(&ready).arg(&changed);
            let (sender, cancel) = watch::channel(false);
            let limit = Duration::from_secs(if mode == "timeout" { 1 } else { 30 });
            let task = tokio::spawn(run_activation(command, cancel, limit));
            let pid = tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if let Ok(value) = std::fs::read_to_string(&ready) {
                        if let Ok(pid) = value.parse::<i32>() {
                            break pid;
                        }
                    }
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            })
            .await
            .expect("fixture never started");
            if mode == "drop" {
                task.abort();
                drop(sender);
            } else {
                if mode == "cancel" {
                    sender.send(true).unwrap();
                }
                assert_eq!(
                    task.await.unwrap(),
                    Err(if mode == "timeout" {
                        Failure::Timeout
                    } else {
                        Failure::Cancelled
                    })
                );
            }
            tokio::time::timeout(Duration::from_secs(3), async {
                while Path::new(&format!("/proc/{pid}")).exists() {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            })
            .await
            .expect("activation helper survived or was not reaped");
            assert!(!changed.exists());
        }
    }
    #[tokio::test]
    async fn activation_helper_exit_and_prelaunch_cancellation() {
        let (sender, cancel) = watch::channel(false);
        assert_eq!(
            run_activation(
                tokio::process::Command::new("/bin/true"),
                cancel.clone(),
                Duration::from_secs(2)
            )
            .await,
            Ok(None)
        );
        assert_eq!(
            run_activation(
                tokio::process::Command::new("/bin/false"),
                cancel.clone(),
                Duration::from_secs(2)
            )
            .await,
            Err(Failure::Activation)
        );
        drop(sender);
        assert_eq!(
            run_activation(
                tokio::process::Command::new("/does/not/exist"),
                cancel,
                Duration::from_secs(2)
            )
            .await,
            Err(Failure::Cancelled)
        );
    }
    #[test]
    fn helper_refusals_become_actionable_messages() {
        let refused = |stdout: &str, stderr: &str| refusal(stdout, stderr);
        assert!(
            refused(
                r#"{"state": "external_change", "reason": "unowned_selector", "generation": null}"#,
                ""
            )
            .unwrap()
            .contains("~/.local/bin")
        );
        assert!(
            refused(
                "",
                "Islands: The session PATH must put ~/.local/bin before /usr/bin"
            )
            .unwrap()
            .contains("PATH")
        );
        assert!(refused(
            "",
            "Islands: A previous Islands failure selects the stock panel. Activation was not changed."
        )
        .unwrap()
        .contains("earlier sign-in"));
        assert_eq!(
            refused(r#"{"reason": "package_absent"}"#, ""),
            Some(Failure::IslandsMismatch.label())
        );
        assert_eq!(refused(r#"{"reason": "something_new"}"#, ""), None);
        assert_eq!(refused("not json", "Traceback ..."), None);
    }
    #[tokio::test]
    async fn activation_failure_reports_the_helper_reason() {
        let (_sender, cancel) = watch::channel(false);
        let mut command = tokio::process::Command::new("/bin/sh");
        command
            .arg("-c")
            .arg(r#"echo '{"state": "blocked", "reason": "busy"}'; exit 1"#);
        assert_eq!(
            run_activation(command, cancel, Duration::from_secs(5)).await,
            Err(Failure::IslandsRefused(
                "Islands is already being changed. Try again in a moment."
            ))
        );
    }
    /// Switching the panel takes the helper two or three seconds, and it answers last.
    #[tokio::test]
    async fn an_answer_that_takes_seconds_is_still_heard() {
        let (_sender, cancel) = watch::channel(false);
        let helper = |script: &str| {
            let mut command = tokio::process::Command::new("/bin/sh");
            command.arg("-c").arg(script);
            run_activation(command, cancel.clone(), Duration::from_secs(20))
        };
        let (waits, refused, stray) = tokio::join!(
            helper(r#"sleep 1.5; echo '{"state": "staged", "reason": "cosmic_release_changed"}'"#),
            helper(r#"sleep 1.5; echo '{"state": "blocked", "reason": "busy"}'; exit 1"#),
            // Something it started may keep the pipe open for good.
            helper(r#"echo '{"state": "staged", "reason": "switch_limit"}'; sleep 15 &"#),
        );
        assert_eq!(waits, Ok(Some(RELEASE_CHANGED)));
        assert_eq!(
            refused,
            Err(Failure::IslandsRefused(
                "Islands is already being changed. Try again in a moment."
            ))
        );
        assert!(stray.unwrap().unwrap().contains("many times"));
    }
    #[test]
    fn activation_completion_uses_observed_state_after_interruption() {
        for status in [
            CompatibilityStatus::LogoutRequired,
            CompatibilityStatus::UpdateNeeded,
            CompatibilityStatus::Disabled,
        ] {
            let installation = Installation::Installed {
                provenance: Provenance::Package,
                enabled: status != CompatibilityStatus::Disabled,
                compatible: None,
                status: Some(status),
                diagnostics: "fixture".into(),
            };
            let result = activation_result(Err(Failure::Timeout), Ok(installation.clone()));
            assert_eq!(result.observed, Some(installation));
            assert_eq!(
                result.failure,
                if status == CompatibilityStatus::LogoutRequired {
                    None
                } else {
                    Some(Failure::Timeout)
                }
            );
        }
        let result = activation_result(Ok(None), Err(Failure::Failed));
        assert_eq!(result.failure, Some(Failure::Failed));
        assert!(result.observed.is_none());
    }
    #[tokio::test]
    async fn isolated_flows_cannot_activate_or_disable() {
        let (_sender, cancel) = watch::channel(false);
        assert_eq!(
            disable(cancel).await.failure,
            Some(Failure::InstallationChanged)
        );
        let (_sender, cancel) = watch::channel(false);
        assert_eq!(
            enable(cancel).await.failure,
            Some(Failure::InstallationChanged)
        );
    }
    #[test]
    fn only_a_confirmed_switch_off_dismisses_the_home_offer() {
        use super::super::tests::{apt, isolated_ui};
        use crate::{config::Config, settings::Page};
        use cosmic::{Application, app::Core};
        if isolated_ui(
            "settings::updates::islands::tests::only_a_confirmed_switch_off_dismisses_the_home_offer",
        ) {
            return;
        }
        let (mut app, init) = Settings::init(Core::default(), Page::Home);
        drop(init);
        let observed = |on| Installation::Installed {
            provenance: Provenance::Package,
            enabled: on,
            compatible: on.then_some(true),
            status: Some(if on {
                CompatibilityStatus::Ready
            } else {
                CompatibilityStatus::Disabled
            }),
            diagnostics: String::new(),
        };
        app.desktop.islands.installation = observed(true);
        let start = |app: &mut Settings| {
            app.updates.identity = Some(apt());
            app.installation_busy = false;
            drop(update(app, Message::Disable));
            assert_eq!(app.updates.islands.phase, Phase::Disabling);
            drop(app.handle(SettingsMessage::RefreshInstallation));
            assert!(!app.installation_busy);
            app.updates.islands.generation
        };
        let path = Config::path().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let previous = start(&mut app);
        drop(update(
            &mut app,
            Message::Enabled(previous, Failure::Activation.into()),
        ));
        assert!(!Config::load().islands_offer_dismissed);
        let current = start(&mut app);
        let completed = |generation| {
            Message::Enabled(
                generation,
                Activation {
                    waiting: None,
                    observed: Some(observed(false)),
                    failure: None,
                },
            )
        };
        drop(update(&mut app, completed(previous)));
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        drop(update(&mut app, completed(current)));
        assert!(Config::load().islands_offer_dismissed);
        assert!(app.config.islands_offer_dismissed);
        assert!(app.installation_busy);
    }

    #[test]
    fn activation_requires_disabled_package_and_defers_unknown_measurement_to_helper() {
        for provenance in [Provenance::Package, Provenance::Manual] {
            for enabled in [false, true] {
                for compatible in [None, Some(false), Some(true)] {
                    for status in [
                        None,
                        Some(CompatibilityStatus::Disabled),
                        Some(CompatibilityStatus::UpdateNeeded),
                        Some(CompatibilityStatus::PreviousFailure),
                    ] {
                        let state = Installation::Installed {
                            provenance,
                            enabled,
                            compatible,
                            status,
                            diagnostics: String::new(),
                        };
                        assert_eq!(
                            can_enable(&state),
                            provenance == Provenance::Package
                                && !enabled
                                && (compatible == Some(true) && status.is_none()
                                    || compatible != Some(false)
                                        && matches!(
                                            status,
                                            Some(
                                                CompatibilityStatus::Disabled
                                                    | CompatibilityStatus::PreviousFailure
                                            )
                                        ))
                        );
                        assert_eq!(
                            can_retry(&state),
                            provenance == Provenance::Package
                                && enabled
                                && compatible != Some(false)
                                && status == Some(CompatibilityStatus::PreviousFailure)
                        );
                    }
                }
            }
        }
    }
    #[tokio::test]
    async fn cancellation_invalidates_in_flight_results() {
        let mut state = State::default();
        let token = state.generation;
        let (sender, mut receiver) = watch::channel(false);
        state.cancellation = Some(sender);
        state.phase = Phase::Enabling;
        state.reset();
        receiver.changed().await.unwrap();
        assert!(*receiver.borrow());
        assert_ne!(state.generation, token);
        assert_eq!(state.phase, Phase::Idle);
    }
}
