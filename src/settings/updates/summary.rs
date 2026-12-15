//! One presentation decision from the already-measured package and runtime state.
use super::{Check, Identity, UpdateChannel, identity::IslandsMatch};
use crate::desktop::islands::Installation;

pub(in crate::settings) struct Summary {
    pub title: String,
    pub detail: String,
    pub system_action: bool,
    /// Settings runs an older copy than the one installed; reopening it fixes that.
    pub restart: bool,
}
pub(super) fn channel_title(channel: UpdateChannel) -> &'static str {
    match channel {
        UpdateChannel::Apt | UpdateChannel::Dnf => "Managed by your system",
        UpdateChannel::ManualDeb | UpdateChannel::ManualRpm => "Manual installation",
        UpdateChannel::Source => "Local development build",
        UpdateChannel::Unknown => "Update source unknown",
    }
}

impl Summary {
    pub fn new(identity: &Identity, check: &Check, islands: &Installation) -> Self {
        let result = |title: &str, detail: String, system_action| Self {
            title: title.into(),
            detail,
            system_action,
            restart: false,
        };
        if identity
            .installed_version
            .as_ref()
            .is_some_and(|v| *v != identity.running_version)
        {
            return Self {
                restart: true,
                ..result(
                    "Update installed",
                    format!(
                        "Restart Settings to switch from {} to {}.",
                        identity.running_version,
                        identity.installed_version.as_deref().unwrap()
                    ),
                    false,
                )
            };
        }
        if matches!(
            identity.islands_match,
            IslandsMatch::VersionMismatch | IslandsMatch::HelperMismatch
        ) {
            return result(
                "Islands needs attention",
                identity
                    .islands_activation_notice()
                    .unwrap_or("Update or reinstall Halcyon in your system package manager.")
                    .into(),
                true,
            );
        }
        if super::pending_islands(islands) {
            return result("Islands start the next time you sign in","Save your work, then sign out and back in when convenient. The current panel keeps running until then.".into(),false);
        }
        match check {
            Check::Checking => result(
                "Checking system updates…",
                "Your desktop’s package service is checking the configured sources.".into(),
                false,
            ),
            Check::Failed(error) => Self {
                restart: *error == super::Failure::InstallationChanged,
                ..result("Update check failed", error.label().into(), false)
            },
            Check::Available(version) => result(
                &format!("Update {version} available"),
                if identity.islands_version.is_some() {
                    "Halcyon and Islands update together in your system package manager."
                } else {
                    "Install the update in your system package manager. Islands remains optional."
                }
                .into(),
                true,
            ),
            Check::Current => result(
                "No updates found",
                if identity.islands_version.is_some() {
                    "Halcyon, including Islands, is up to date in the configured sources."
                } else {
                    "Halcyon has no newer package in the configured sources."
                }
                .into(),
                false,
            ),
            Check::NotChecked => result(
                channel_title(identity.channel),
                match identity.channel {
                    UpdateChannel::Apt | UpdateChannel::Dnf => {
                        "Check here for updates, then install them in your package manager."
                    }
                    UpdateChannel::Source => "Update from your source checkout.",
                    _ => identity.reason,
                }
                .into(),
                false,
            ),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::islands::{CompatibilityStatus, Provenance};
    fn identity() -> Identity {
        Identity {
            channel: UpdateChannel::Apt,
            running_version: "0.4.1".into(),
            installed_version: Some("0.4.1".into()),
            islands_version: Some("0.4.1".into()),
            islands_match: IslandsMatch::Ready,
            ..Default::default()
        }
    }
    #[test]
    fn update_source_follows_the_measured_installation_before_a_check() {
        let mut updates = super::super::Updates::default();
        assert_eq!(updates.summary_line(), "Version and release notes");
        for (channel, label) in [
            (UpdateChannel::ManualDeb, "Manual installation"),
            (UpdateChannel::ManualRpm, "Manual installation"),
            (UpdateChannel::Source, "Local development build"),
            (UpdateChannel::Apt, "Managed by your system"),
            (UpdateChannel::Dnf, "Managed by your system"),
            (UpdateChannel::Unknown, "Update source unknown"),
        ] {
            let id = Identity {
                channel,
                ..identity()
            };
            let status = Summary::new(&id, &Check::NotChecked, &Installation::Absent);
            assert_eq!(status.title, label);
            if channel == UpdateChannel::Unknown {
                assert_eq!(status.detail, id.reason);
                assert!(!status.system_action);
            }
            updates.identity = Some(id);
            assert_eq!(updates.summary_line(), label);
        }
    }
    #[test]
    fn unified_updates_prioritize_replaced_app_mismatch_and_pending_login() {
        let mut id = identity();
        let pending = Installation::Installed {
            provenance: Provenance::Package,
            enabled: true,
            compatible: Some(true),
            status: Some(CompatibilityStatus::LogoutRequired),
            diagnostics: String::new(),
        };
        // pending_islands requires validated generation evidence; an unproven label cannot qualify it.
        let current = Summary::new(&id, &Check::Current, &Installation::Absent);
        assert_eq!(current.title, "No updates found");
        id.installed_version = Some("0.5.0".into());
        assert_eq!(
            Summary::new(&id, &Check::Current, &pending).title,
            "Update installed"
        );
        id.installed_version = Some("0.4.1".into());
        id.islands_match = IslandsMatch::VersionMismatch;
        assert!(Summary::new(&id, &Check::Current, &pending).system_action);
        assert_eq!(
            Summary::new(&id, &Check::Current, &pending).title,
            "Islands needs attention"
        );
        id.islands_match = IslandsMatch::Absent;
        id.islands_version = None;
        assert!(
            Summary::new(
                &id,
                &Check::Available("0.5.0".into()),
                &Installation::Absent
            )
            .detail
            .contains("optional")
        );
        assert_eq!(
            Summary::new(
                &id,
                &Check::Failed(super::super::Failure::Offline),
                &Installation::Absent
            )
            .title,
            "Update check failed"
        );
        // Only a newer installed copy, or one that changed meanwhile, offers a restart.
        let failed = |failure| Summary::new(&id, &Check::Failed(failure), &Installation::Absent);
        assert!(!failed(super::super::Failure::Offline).restart);
        assert!(failed(super::super::Failure::InstallationChanged).restart);
        id.installed_version = Some("0.5.0".into());
        let installed = Summary::new(&id, &Check::Current, &Installation::Absent);
        assert!(installed.restart);
        assert_eq!(
            installed.detail,
            "Restart Settings to switch from 0.4.1 to 0.5.0."
        );
    }
}
