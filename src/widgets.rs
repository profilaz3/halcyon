//! Read-only providers and private state for personal desktop widgets (ADR 0022).
pub mod clipboard;
pub mod countdown;
pub mod desk;
pub mod github;
pub mod habits;
pub mod mixer;
pub mod network;
pub mod runtime;
pub mod storage;

use std::{process::Stdio, time::Duration};
use tokio::io::AsyncReadExt;

use crate::{config::Config, drawer::Widget};

/// Display switches are shared by Settings and the desktop quick editor.
pub fn display_option(
    config: &Config,
    widget: Widget,
) -> Option<(&'static str, &'static str, bool)> {
    Some(match widget {
        Widget::Mixer => (
            "Microphone",
            "show_microphone",
            config.mixer.show_microphone,
        ),
        Widget::Storage => ("Used space", "show_used", config.storage.show_used),
        Widget::Github => ("Activity graph", "show_chart", config.github.show_chart),
        Widget::Network => ("Traffic totals", "show_totals", config.network.show_totals),
        Widget::Clipboard => (
            "Show previews",
            "show_preview",
            config.clipboard.show_preview,
        ),
        Widget::Countdown => (
            "Progress bar",
            "show_progress",
            config.countdown.show_progress,
        ),
        Widget::Briefing => (
            "Calendar agenda",
            "show_agenda",
            config.briefing.show_agenda,
        ),
        Widget::QuickLaunch => ("Labels", "show_labels", config.quick_launch.show_labels),
        Widget::Scratchpad => (
            "Show previews",
            "show_preview",
            config.scratchpad.show_preview,
        ),
        Widget::Habits => ("Streaks", "show_streaks", config.habits.show_streaks),
        _ => return None,
    })
}

pub fn validate(config: &Config) -> Result<(), String> {
    if !github::valid(&serde_json::json!(config.github.repository)) {
        return Err("Choose a repository on github.com.".into());
    }
    if !countdown::valid(&serde_json::json!(config.countdown.event)) {
        return Err("Check the countdown title, date and time.".into());
    }
    if !desk::valid(&serde_json::json!(config.quick_launch.items)) {
        return Err("Check your Quick Launch shortcuts.".into());
    }
    if !habits::valid(&serde_json::json!(config.habits.items)) {
        return Err("Check your list of habits.".into());
    }
    Ok(())
}

fn valid_label(name: &str, limit: usize) -> bool {
    !name.trim().is_empty() && name.chars().count() <= limit && !name.chars().any(char::is_control)
}

/// Fixed program and separate arguments, never a command line. Kill a stalled
/// reader on cancellation, cap each response and never display stderr from a
/// third-party program (it may include account or device information).
async fn run(program: &str, args: &[&str], max: usize, seconds: u64) -> Result<Vec<u8>, ()> {
    let (success, data) = bounded_output(program, args, max, seconds).await?;
    success.then_some(data).ok_or(())
}

// GitHub CLI can put a structured API error on stdout and exit nonzero.
// Return the status separately so the caller can recognize a rate limit
// without ever reading, logging or showing third-party stderr.
async fn bounded_output(
    program: &str,
    args: &[&str],
    max: usize,
    seconds: u64,
) -> Result<(bool, Vec<u8>), ()> {
    let mut cmd = tokio::process::Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .env("LC_ALL", "C")
        .kill_on_drop(true);
    if program == "gh" {
        cmd.env("GH_PROMPT_DISABLED", "1")
            .env("GH_NO_UPDATE_NOTIFIER", "1")
            .env("GH_PAGER", "cat");
    }
    tokio::time::timeout(Duration::from_secs(seconds), async {
        let mut child = cmd.spawn().map_err(|_| ())?;
        let mut data = Vec::new();
        child
            .stdout
            .take()
            .ok_or(())?
            .take(max as u64 + 1)
            .read_to_end(&mut data)
            .await
            .map_err(|_| ())?;
        if data.len() > max {
            return Err(());
        }
        Ok((child.wait().await.map_err(|_| ())?.success(), data))
    })
    .await
    .map_err(|_| ())?
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run explicitly on a desktop. No writes, device changes, clipboard
    /// access, active probes or use of anyone's signed-in account.
    #[test]
    #[ignore = "requires a desktop with pactl, an active network and github.com"]
    fn live_read_only_providers() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let disks = storage::volumes();
            assert!(!disks.is_empty());
            eprintln!("local disks: {}", disks.len());
            let mut traffic = network::Traffic::default();
            traffic.record(network::sample());
            tokio::time::sleep(Duration::from_millis(300)).await;
            traffic.record(network::sample());
            assert!(traffic.points.back().is_some_and(Option::is_some));
            eprintln!("network rate measured: yes");
            let mix = mixer::read().await.unwrap();
            assert!(mix.main(mixer::Kind::Output).is_some());
            eprintln!("audio channels: {}", mix.channels.len());
            let snapshot = github::fetch(
                &github::Repository::new("profilaz3/halcyon", false).unwrap(),
                true,
            )
            .await
            .unwrap();
            eprintln!(
                "public repository: {} PRs, workflow {}, chart {}, warning {:?}",
                snapshot.pulls.len(),
                snapshot.run.is_some(),
                snapshot.chart.is_some(),
                snapshot.warning
            );
            assert!(snapshot.chart.is_some());
        });
    }
}
