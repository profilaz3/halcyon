//! Arrange holds a companion lease. Only Apply writes the sidecar.
use super::*;
use crate::desktop::islands::Client;
use dock_islands_core::{Handle, Layout, Placement, Request, Response, Section, Settings, Span};

#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    Enabled(bool),
    Placement(Placement),
    CenterGroup,
    Gap(u16),
    GapText(String),
    GapFinished,
    Select(Section),
    Arrange,
    Done,
    Cancel,
    Check,
    Sync,
    Move(i32),
    End(bool),
    Group(bool),
    /// Back to start, middle, end, on the display being edited.
    ResetOrder,
}
/// How a bar's three parts read on screen. A plain bar reads start to end;
/// islands follow their saved order once the Islands panel shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenOrder {
    order: [Region; 3],
    islands: bool,
    horizontal: bool,
}
impl ScreenOrder {
    /// The parts, first on screen first.
    pub fn regions(self) -> [Region; 3] {
        self.order
    }
    /// Islands are on screen and not in their natural order.
    pub fn rearranged(self) -> bool {
        self.islands && self.order != Region::ALL
    }
    /// What the screen shows there: “Left island” for whichever part sits
    /// first along a top or bottom bar, “Left” on a plain bar.
    pub fn name(self, region: Region) -> &'static str {
        if !self.islands {
            return region.title(self.horizontal);
        }
        match (
            self.order.iter().position(|r| *r == region),
            self.horizontal,
        ) {
            (Some(0), true) => "Left island",
            (Some(0), false) => "Top island",
            (Some(2), true) => "Right island",
            (Some(2), false) => "Bottom island",
            _ => "Middle island",
        }
    }
}
fn region(section: Section) -> Region {
    match section {
        Section::Start => Region::Start,
        Section::Center => Region::Center,
        Section::End => Region::End,
    }
}
/// Puts the islands back as start, middle, end. Separate islands keep the
/// places they were spread to; only which island sits where changes.
fn reset_order(s: &mut Settings, output: &str) {
    let mode = s.placement;
    let layout = match s.outputs.get_mut(output) {
        Some(layout) => layout,
        None => &mut s.default_layout,
    };
    match mode {
        Placement::Together => layout.together.order = Section::ALL,
        Placement::Separate => {
            let separate = &mut layout.separate;
            let mut places = separate.order.map(|id| separate.positions[id.index()]);
            places.sort_unstable();
            separate.order = Section::ALL;
            separate.positions = places;
        }
    }
}
#[derive(Default)]
pub struct State {
    pub installation: crate::desktop::islands::Installation,
    pub compatible: bool,
    pub status: Option<String>,
    pub selected: Option<Section>,
    pub group: bool,
    pub gap_text: Option<String>,
    pub lease: Option<Lease>,
    pub geometry: Option<Layout>,
    pub measured_output: Option<(PanelKind, Output, String)>,
}
pub struct Lease {
    client: Client,
    token: u64,
    revision: u64,
    pub(super) before: Settings,
    pub(super) kind: PanelKind,
}
impl DesktopEditor {
    /// The order `kind`'s bar shows its parts in right now.
    pub fn screen_order(&self, kind: PanelKind) -> ScreenOrder {
        let draft = self.draft(kind);
        let horizontal = draft
            .and_then(|d| d.anchor().known().copied())
            .is_none_or(|anchor| anchor.horizontal());
        let settings = draft
            .and_then(|d| d.islands().known().cloned())
            .filter(|s| {
                s.enabled && self.islands.compatible && self.islands.installation.installed()
            });
        let Some(settings) = settings else {
            return ScreenOrder {
                order: Region::ALL,
                islands: false,
                horizontal,
            };
        };
        let output = if kind == self.selected {
            self.island_output()
        } else {
            match draft.map(PanelDraft::output) {
                Some(Setting::Known(Output::Name(name))) => name,
                _ => String::new(),
            }
        };
        ScreenOrder {
            order: settings
                .layout(&output)
                .order(settings.placement)
                .map(region),
            islands: true,
            horizontal,
        }
    }
    pub fn arranging(&self) -> bool {
        self.islands.lease.is_some()
    }
    pub fn requested_island_output(&self) -> String {
        match self.current().map(PanelDraft::output) {
            Some(Setting::Known(Output::Name(name))) => name,
            _ => String::new(),
        }
    }
    pub fn island_output(&self) -> String {
        if let Some((kind, configured, actual)) = &self.islands.measured_output
            && *kind == self.selected
            && self
                .current()
                .and_then(|d| d.output().known().cloned())
                .as_ref()
                == Some(configured)
        {
            return actual.clone();
        }
        self.requested_island_output()
    }
    fn remember_island_output(&mut self, actual: String) {
        self.islands.measured_output = self
            .current()
            .and_then(|d| d.output().known().cloned())
            .map(|configured| (self.selected, configured, actual));
    }
    pub fn check_islands(&mut self) {
        if self.store().is_some_and(|s| {
            crate::desktop::islands::Installation::on_native_thread()
                && crate::desktop::islands::Installation::needs_worker(s)
        }) {
            // The event handler only consumes the structured background result.
            if !self.islands.installation.installed() {
                self.penumbra_supported = false;
                self.islands.lease = None;
                self.islands.geometry = None;
                self.islands.measured_output = None;
                self.islands.compatible = false;
                self.islands.status = None;
            }
            return;
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(6);
        if let Some(store) = self.store() {
            self.islands.installation =
                crate::desktop::islands::Installation::discover_until(store, deadline);
        }
        if !self.islands.installation.installed() {
            self.penumbra_supported = false;
            self.islands.lease = None;
            self.islands.geometry = None;
            self.islands.measured_output = None;
            self.islands.compatible = false;
            self.islands.status = None;
            return;
        }
        let mut result = self
            .store()
            .ok_or_else(|| "Desktop settings are unavailable".to_string())
            .and_then(|store| {
                if crate::desktop::islands::Installation::on_native_thread() {
                    // Isolated fixtures do not run a production helper.
                    Client::connect(store)
                } else {
                    Client::connect_observed(store, &self.islands.installation, deadline)
                }
            })
            .and_then(|mut client| {
                client.capabilities()?;
                Ok(client)
            });
        self.islands.compatible = result.is_ok();
        self.penumbra_supported = result
            .as_mut()
            .is_ok_and(|client| client.penumbra_supported());
        self.islands.status = result.as_ref().err().cloned();
        if !self.arranging() {
            self.islands.geometry = None;
            self.islands.measured_output = None;
            if let Ok(mut client) = result
                && let Ok(Response::Draft { layout, view, .. }) =
                    client.request(&Request::Inspect {
                        panel: self.selected.entry().into(),
                        output: self.requested_island_output(),
                    })
            {
                self.islands.geometry = Some(layout);
                self.remember_island_output(view.output);
            }
        }
    }
    pub fn islands_can_apply(&self) -> bool {
        !self.arranging()
            && self.drafts.values().all(|d| {
                !d.edited().any(|name| name == "islands") || self.islands.installation.installed()
            })
    }
    fn sync_island_lease(&mut self) -> bool {
        let Some(lease) = &mut self.islands.lease else {
            return true;
        };
        let result = lease.client.request(&Request::Read { token: lease.token });
        match result {
            Ok(Response::Draft {
                revision,
                settings,
                layout,
                view,
                ..
            }) => {
                lease.revision = revision;
                if let Some(handle) = view.selected {
                    self.islands.group = handle == Handle::Group;
                    self.islands.selected = match handle {
                        Handle::Island(id) => Some(id),
                        Handle::Group => None,
                    };
                }
                self.islands.geometry = Some(layout);
                if let Some(draft) = self.drafts.get_mut(&lease.kind) {
                    draft.set_islands(settings);
                }
                true
            }
            response => {
                let lease = self.islands.lease.take().unwrap();
                if let Some(draft) = self.drafts.get_mut(&lease.kind) {
                    draft.set_islands(lease.before);
                }
                let error = response
                    .err()
                    .unwrap_or("The arrangement session ended".into());
                self.notice = Some(if error == "The arrangement session ended" {
                    Notice::Done("Arrangement cancelled".into())
                } else {
                    Notice::Error(error)
                });
                self.check_islands();
                false
            }
        }
    }
    fn select_island_handle(&mut self, handle: Handle) {
        if let Some(lease) = &mut self.islands.lease {
            if let Err(error) = lease.client.request(&Request::Select {
                token: lease.token,
                handle,
            }) {
                self.notice = Some(Notice::Error(error));
            }
        }
    }
    fn set_island_draft(&mut self, change: impl FnOnce(&mut Settings)) {
        if !self.sync_island_lease() {
            return;
        }
        let Some(Setting::Known(mut s)) = self.current().map(PanelDraft::islands) else {
            return;
        };
        change(&mut s);
        if let Err(e) = s.validate() {
            self.notice = Some(Notice::Error(e));
            return;
        }
        if let Some(lease) = &mut self.islands.lease {
            let response = lease.client.request(&Request::Update {
                token: lease.token,
                revision: lease.revision,
                draft: s.clone(),
            });
            match response {
                Ok(Response::Draft {
                    revision, layout, ..
                }) => {
                    lease.revision = revision;
                    self.islands.geometry = Some(layout);
                }
                Ok(_) => {
                    self.notice = Some(Notice::Error("Unexpected panel reply".into()));
                    return;
                }
                Err(e) => {
                    self.notice = Some(Notice::Error(e));
                    return;
                }
            }
        }
        self.edit(|d| d.set_islands(s));
    }
    pub fn island_edit(&mut self, edit: Edit) {
        if !matches!(edit, Edit::Cancel | Edit::Check) {
            let observed = self
                .store()
                .map(crate::desktop::islands::Installation::discover)
                .unwrap_or_default();
            // Keep the observation used to admit this edit. A separate status
            // query must not be required just to make the draft manageable.
            self.islands.installation = observed;
            if !self.islands.installation.installed() {
                self.check_islands();
                return;
            }
        }
        match edit {
            Edit::Enabled(enabled) => {
                if self.arranging() {
                    self.island_edit(Edit::Cancel);
                }
                self.set_island_draft(|s| s.enabled = enabled);
                // Apply validates the change; don't repeat discovery and IPC
                // between drafting this value and immediately applying it.
            }
            Edit::Placement(mode) => {
                self.set_island_draft(|s| s.placement = mode);
                self.islands.group = false;
            }
            Edit::CenterGroup => {
                let output = self.island_output();
                self.set_island_draft(|s| crate::desktop::panels::center_island_group(s, &output));
                self.islands.group = false;
            }
            Edit::Gap(gap) => {
                self.set_island_draft(|s| s.gap = gap.min(64));
                self.islands.gap_text = None;
            }
            Edit::GapText(text) => {
                let text: String = text.chars().filter(char::is_ascii_digit).take(2).collect();
                if let Ok(gap) = text.parse::<u16>()
                    && gap <= 64
                {
                    self.set_island_draft(|s| s.gap = gap);
                }
                self.islands.gap_text = Some(text);
            }
            Edit::GapFinished => {}
            Edit::Select(s) => {
                self.select_island_handle(Handle::Island(s));
                self.islands.selected = Some(s);
                self.islands.group = false;
                self.focus = Some(Slot {
                    region: region(s),
                    index: 0,
                });
            }
            Edit::Group(group) => {
                self.islands.group = group;
                if group {
                    self.islands.selected = None;
                    self.select_island_handle(Handle::Group);
                }
            }
            Edit::ResetOrder => {
                let output = self.island_output();
                self.set_island_draft(|s| reset_order(s, &output));
            }
            Edit::Check => self.check_islands(),
            Edit::Sync => {
                self.sync_island_lease();
            }
            Edit::Arrange => {
                if self.arranging() {
                    return;
                }
                let result = (|| {
                    let draft = self.current().ok_or("No panel selected")?;
                    if draft.edited().any(|key| key != "islands") {
                        return Err(
                            "Apply screen edge and applet changes before arranging on screen"
                                .into(),
                        );
                    }
                    let settings = draft
                        .islands()
                        .known()
                        .cloned()
                        .ok_or("Island settings cannot be read")?;
                    let base = draft
                        .islands_base()
                        .ok_or("Island settings cannot be read")?;
                    let mut client = Client::connect(self.store().ok_or("Desktop unavailable")?)?;
                    client.capabilities()?;
                    let response = client.request(&Request::Begin {
                        panel: self.selected.entry().into(),
                        output: self.requested_island_output(),
                        base,
                        draft: settings.clone(),
                    })?;
                    match response {
                        Response::Draft {
                            token,
                            revision,
                            layout,
                            view,
                            ..
                        } => Ok((
                            Lease {
                                client,
                                token,
                                revision,
                                before: settings,
                                kind: self.selected,
                            },
                            layout,
                            view.output,
                        )),
                        _ => Err("The panel did not start Arrange".into()),
                    }
                })();
                match result {
                    Ok((lease, layout, output)) => {
                        self.remember_island_output(output);
                        self.islands.lease = Some(lease);
                        self.islands.geometry = Some(layout);
                        self.notice = None;
                    }
                    Err(e) => self.notice = Some(Notice::Error(e)),
                }
            }
            Edit::Done | Edit::Cancel => {
                let Some(mut lease) = self.islands.lease.take() else {
                    return;
                };
                let cancel = edit == Edit::Cancel;
                let response = lease.client.request(&if cancel {
                    Request::Cancel { token: lease.token }
                } else {
                    Request::Done { token: lease.token }
                });
                match response {
                    Ok(Response::Draft { settings, .. }) if !cancel => {
                        if let Some(d) = self.drafts.get_mut(&lease.kind) {
                            d.set_islands(settings);
                        }
                        self.notice = None;
                    }
                    Ok(Response::Cancelled) if cancel => {
                        if let Some(d) = self.drafts.get_mut(&lease.kind) {
                            d.set_islands(lease.before);
                        }
                        self.notice = None;
                    }
                    result => {
                        if let Some(d) = self.drafts.get_mut(&lease.kind) {
                            d.set_islands(lease.before);
                        }
                        self.notice = Some(Notice::Error(
                            result
                                .err()
                                .unwrap_or("Arrange ended without a result".into()),
                        ));
                    }
                }
                self.check_islands();
            }
            Edit::Move(_) | Edit::End(_) => {
                if !self.sync_island_lease() {
                    return;
                }
                let output = self.island_output();
                let handle = if self.islands.group {
                    Handle::Group
                } else {
                    Handle::Island(self.islands.selected.unwrap_or(Section::Center))
                };
                let Some(d) = self.current() else {
                    return;
                };
                let Some(mut s) = d.islands().known().cloned() else {
                    return;
                };
                let mode = s.placement;
                if mode == Placement::Together
                    && let Handle::Island(id) = handle
                {
                    let present = preview_lengths(d, &self.catalog).map(|length| length > 0.);
                    let steps = match edit {
                        Edit::End(false) => -3,
                        Edit::End(true) => 3,
                        Edit::Move(n) => n.signum() as i8,
                        _ => unreachable!(),
                    };
                    s.layout_mut(&output)
                        .reorder_visible(mode, id, present, steps);
                } else {
                    let measured = self.islands.geometry.as_ref();
                    let natural = measured.map_or_else(
                        || preview_lengths(d, &self.catalog),
                        |l| l.spans.map(|s| s.map_or(0., |s| s.length)),
                    );
                    let layout = dock_islands_core::resolve(
                        &s,
                        &output,
                        measured.map_or(
                            Span {
                                start: 0.,
                                length: 1024.,
                            },
                            |l| l.bounds,
                        ),
                        natural,
                        32.,
                    );
                    let span = match handle {
                        Handle::Group => Some(layout.group),
                        Handle::Island(id) => layout.spans[id.index()],
                    };
                    if let Some(span) = span {
                        let wanted = match edit {
                            Edit::End(false) => layout.bounds.start,
                            Edit::End(true) => layout.bounds.end() - span.length,
                            Edit::Move(n) => span.start + 8. * n as f64,
                            _ => unreachable!(),
                        };
                        dock_islands_core::move_handle(
                            &mut s, &output, &layout, handle, wanted, false,
                        );
                    }
                }
                self.set_island_draft(|current| *current = s);
            }
        }
    }
    pub fn acknowledge_islands(&mut self) -> Result<(), String> {
        let store = self.store().ok_or("Desktop unavailable")?;
        let mut client = Client::connect(store)?;
        for d in self.drafts.values() {
            let Some(settings) = d.islands().known().cloned() else {
                continue;
            };
            if !d.listed() {
                continue;
            }
            if !matches!(client.request(&Request::Activate{panel:d.kind().entry().into(),expected:settings.clone()})?,Response::Applied{settings:ack} if ack==settings)
            {
                return Err("The panel did not acknowledge the saved layout".into());
            }
        }
        Ok(())
    }
}
/// Natural length before the running panel supplies a measurement.
/// Measure the icons people see, including pins in either app list.
pub fn preview_lengths(draft: &PanelDraft, catalog: &AppletCatalog) -> [f64; 3] {
    let applets = draft.applets();
    let Some(regions) = applets.known() else {
        return [0.; 3];
    };
    let bar = draft.size().known().cloned().unwrap_or(PanelSize::M);
    let size = bar.thickness() as f64;
    let padding = draft.padding().known().copied().unwrap_or(4) as f64;
    let spacing = draft.spacing().known().copied().unwrap_or(4) as f64;
    let horizontal = draft
        .anchor()
        .known()
        .is_none_or(|anchor| anchor.horizontal());
    // A resting Activity island fills a track title, and the time and the menu
    // buttons are words. Everything else is a square, or one for each app.
    let applet = |id: &String| {
        if horizontal && id == crate::activity_island::APPLET_ID {
            f64::from(crate::activity_island::COMPACT_WIDTH)
        } else if horizontal && let Some(words) = catalog.words(id, &bar, true) {
            words_length(&words)
        } else {
            let slots = catalog.preview_slots(id) as f64;
            slots * size + (slots - 1.) * spacing
        }
    };
    Region::ALL.map(|r| {
        let applets = regions.list(r);
        if applets.is_empty() {
            return 0.;
        }
        applets.iter().map(applet).sum::<f64>()
            + (applets.len() - 1) as f64 * spacing
            + padding * 2.
    })
}

/// About how long COSMIC draws an applet's words, with the space around them.
pub(in crate::settings) fn words_length(words: &str) -> f64 {
    words.chars().count() as f64 * 7. + 24.
}

#[derive(Clone, Debug, Default)]
pub struct RuntimeStatus {
    pub panel: Option<PanelKind>,
    pub requested_output: String,
    pub compatible: bool,
    pub material: bool,
    pub penumbra: bool,
    pub status: Option<String>,
    pub geometry: Option<Layout>,
    pub output: Option<String>,
}
impl RuntimeStatus {
    pub fn read(
        store: &DesktopStore,
        installation: &crate::desktop::islands::Installation,
        panel: PanelKind,
        output: String,
        deadline: std::time::Instant,
    ) -> Self {
        if !installation.installed() || installation.needs_recheck() {
            return Self::default();
        }
        let mut result = Self {
            panel: Some(panel),
            requested_output: output.clone(),
            ..Self::default()
        };
        match Client::connect_observed(store, installation, deadline).and_then(|mut c| {
            c.capabilities()?;
            Ok(c)
        }) {
            Ok(mut client) => {
                result.compatible = true;
                result.penumbra = client.penumbra_supported();
                result.material = matches!(
                    client.request(&Request::MaterialSupport),
                    Ok(Response::MaterialSupport { version: 1 })
                );
                if let Ok(Response::Draft { layout, view, .. }) =
                    client.request(&Request::Inspect {
                        panel: panel.entry().into(),
                        output,
                    })
                {
                    result.geometry = Some(layout);
                    result.output = Some(view.output);
                }
            }
            Err(error) => result.status = Some(error),
        }
        result
    }
}
impl DesktopEditor {
    pub fn accept_runtime(&mut self, status: RuntimeStatus) {
        self.penumbra_supported = status.penumbra;
        self.islands.compatible = status.compatible;
        self.islands.status = status.status;
        if !self.arranging()
            && status.panel == Some(self.selected)
            && status.requested_output == self.requested_island_output()
        {
            self.islands.geometry = status.geometry;
            if let Some(output) = status.output {
                self.remember_island_output(output);
            } else {
                self.islands.measured_output = None;
            }
        }
    }
}
/// The Islands panel is missing; it ships with Halcyon, so this is the one
/// way to get it.
pub(in crate::settings) use crate::desktop::islands::MISSING;
impl State {
    /// Installation is the background worker's observation, independent of a
    /// per-user generation or live socket. Prefer it to legacy IPC diagnostics
    /// that can mistake an installed-but-disabled add-on for a missing one.
    pub fn availability_message(&self) -> Option<&str> {
        use crate::desktop::islands::{CompatibilityStatus, Installation};
        match &self.installation {
            Installation::Pending
            | Installation::Installed {
                status: Some(CompatibilityStatus::Checking),
                ..
            } => Some("Checking Islands compatibility…"),
            Installation::Absent => Some(MISSING),
            Installation::Installed {
                compatible: Some(false),
                ..
            } => Some(
                "The Islands panel is installed but unavailable on this desktop. See Settings › Updates.",
            ),
            Installation::Installed { enabled: false, .. } if self.compatible => {
                Some("Islands is running now. The standard panel returns at your next sign-in.")
            }
            Installation::Installed { enabled: false, .. } => Some(
                "The Islands panel is installed but disabled. Choose “Turn on” in panel setup.",
            ),
            Installation::Installed {
                status:
                    Some(CompatibilityStatus::LogoutRequired | CompatibilityStatus::ReleaseChanged),
                ..
            } => Some("Islands start the next time you sign in."),
            Installation::Installed { .. } => self.status.as_deref(),
        }
    }

    /// Display snapshot while the sole lease owner is executing on a worker.
    pub fn display_snapshot(&self) -> Self {
        Self {
            installation: self.installation.clone(),
            compatible: self.compatible,
            status: self.status.clone(),
            selected: self.selected,
            group: self.group,
            gap_text: self.gap_text.clone(),
            lease: None,
            geometry: self.geometry.clone(),
            measured_output: self.measured_output.clone(),
        }
    }
}

#[cfg(test)]
mod runtime_tests {
    use super::*;

    fn warning_observation(
        enabled: bool,
        compatible: Option<bool>,
        status: crate::desktop::islands::CompatibilityStatus,
    ) -> crate::desktop::islands::Installation {
        let fixture = crate::desktop::store::tests::Fixture::new("islands-warning-observation");
        std::fs::write(
            fixture.0.join("islands-installation.json"),
            serde_json::to_vec(&serde_json::json!({
                "format": "halcyon-islands-installation", "version": 1,
                "installation": "installed", "provenance": "package",
                "enabled": enabled, "compatible": compatible,
                "status_version": 2, "status": status.label(),
            }))
            .unwrap(),
        )
        .unwrap();
        crate::desktop::islands::Installation::discover(&fixture.store())
    }

    #[test]
    fn installed_islands_warning_uses_observed_state_instead_of_legacy_socket_error() {
        use crate::desktop::islands::CompatibilityStatus;
        let installed = warning_observation;
        let mut state = State {
            // This is the contradictory diagnostic seen in the r3 screenshot:
            // the package exists, but no per-user generation was ever enabled.
            status: Some("Install and enable the Islands add-on to use this style.".into()),
            ..Default::default()
        };
        state.compatible = true;
        state.installation = installed(false, None, CompatibilityStatus::Disabled);
        assert!(
            state
                .availability_message()
                .unwrap()
                .contains("standard panel returns")
        );
        state.compatible = false;
        for (observation, expected) in [
            (
                installed(false, Some(false), CompatibilityStatus::Disabled),
                "installed but unavailable",
            ),
            (
                installed(false, Some(true), CompatibilityStatus::Disabled),
                "installed but disabled",
            ),
            (
                installed(false, None, CompatibilityStatus::Checking),
                "Checking Islands compatibility",
            ),
            (
                installed(true, Some(true), CompatibilityStatus::LogoutRequired),
                "next time you sign in",
            ),
        ] {
            state.installation = observation.clone();
            let warning = state.availability_message().unwrap();
            assert!(warning.contains(expected), "{warning}");
            assert!(!warning.contains("Install and enable"));
            assert_eq!(
                state.installation, observation,
                "copy does not change admission"
            );
            assert!(!state.compatible, "copy does not enable Arrange");
        }
    }

    #[test]
    fn islands_warning_preserves_absence_pending_and_live_host_errors() {
        use crate::desktop::islands::{CompatibilityStatus, Installation};
        let mut state = State::default();
        assert!(
            state
                .availability_message()
                .unwrap()
                .starts_with("Checking")
        );
        state.installation = Installation::Absent;
        assert!(
            state
                .availability_message()
                .unwrap()
                .starts_with("The Islands panel isn’t installed")
        );
        state.installation = warning_observation(true, Some(true), CompatibilityStatus::Standard);
        state.status = Some("The panel socket is not owned by this user".into());
        assert_eq!(state.availability_message(), state.status.as_deref());
        state.status = None;
        state.compatible = true;
        assert_eq!(state.availability_message(), None);
    }

    #[test]
    fn task2r1_runtime_result_is_bound_to_the_requested_panel() {
        let mut editor = DesktopEditor::default();
        editor.selected = PanelKind::Panel;
        let status = RuntimeStatus {
            panel: Some(PanelKind::Dock),
            geometry: Some(Layout::default()),
            output: Some("dock-output".into()),
            ..Default::default()
        };
        editor.accept_runtime(status.clone());
        assert!(
            editor.islands.geometry.is_none(),
            "late Dock geometry cannot become Panel geometry"
        );
        editor.accept_runtime(RuntimeStatus {
            panel: Some(PanelKind::Panel),
            requested_output: "old-output".into(),
            ..status.clone()
        });
        assert!(
            editor.islands.geometry.is_none(),
            "late output geometry cannot replace the selected output"
        );
        editor.accept_runtime(RuntimeStatus {
            panel: Some(PanelKind::Panel),
            ..status
        });
        assert!(editor.islands.geometry.is_some());
    }
}

#[cfg(test)]
mod order_tests {
    use super::*;

    #[test]
    fn screen_names_follow_the_island_order_on_each_edge() {
        let moved = [Region::Center, Region::Start, Region::End];
        let across = ScreenOrder {
            order: moved,
            islands: true,
            horizontal: true,
        };
        assert_eq!(across.name(Region::Center), "Left island");
        assert_eq!(across.name(Region::Start), "Middle island");
        assert_eq!(across.name(Region::End), "Right island");
        assert!(across.rearranged());
        let down = ScreenOrder {
            horizontal: false,
            ..across
        };
        assert_eq!(down.name(Region::Center), "Top island");
        assert_eq!(down.name(Region::End), "Bottom island");
        // A plain bar keeps its own words and never offers a reset.
        let plain = ScreenOrder {
            islands: false,
            ..across
        };
        assert_eq!(plain.name(Region::Center), "Middle");
        assert!(!plain.rearranged());
        let natural = ScreenOrder {
            order: Region::ALL,
            ..across
        };
        assert!(!natural.rearranged());
        assert_eq!(natural.name(Region::Start), "Left island");
    }

    #[test]
    fn reset_order_touches_only_the_order_of_the_display_in_use() {
        let mut s = Settings {
            enabled: true,
            placement: Placement::Together,
            ..Default::default()
        };
        s.default_layout.together.order = [Section::Center, Section::Start, Section::End];
        s.default_layout.together.position = 7000;
        s.default_layout.separate.order = [Section::End, Section::Start, Section::Center];
        let mut other = s.default_layout.clone();
        other.together.order = [Section::End, Section::Center, Section::Start];
        s.outputs.insert("HDMI-A-1".into(), other.clone());

        let mut reset = s.clone();
        reset_order(&mut reset, "DP-1");
        assert!(!reset.outputs.contains_key("DP-1"), "no entry is made up");
        assert_eq!(reset.default_layout.together.order, Section::ALL);
        assert_eq!(reset.default_layout.together.position, 7000);
        assert_eq!(reset.default_layout.separate, s.default_layout.separate);
        assert_eq!(reset.outputs["HDMI-A-1"], other);

        let mut reset = s.clone();
        reset_order(&mut reset, "HDMI-A-1");
        assert_eq!(reset.outputs["HDMI-A-1"].together.order, Section::ALL);
        assert_eq!(reset.default_layout, s.default_layout);
        assert!(reset.validate().is_ok());
    }

    #[test]
    fn centered_islands_target_an_existing_display_without_overwriting_the_others() {
        let mut s = Settings {
            enabled: true,
            placement: Placement::Separate,
            ..Default::default()
        };
        s.default_layout.together.position = 1200;
        s.layout_mut("DP-1").together.position = 8500;
        s.layout_mut("DP-2").together.position = 900;
        let mut expected = s.clone();
        expected.placement = Placement::Together;
        expected.layout_mut("DP-1").together.position = dock_islands_core::BASIS / 2;
        crate::desktop::panels::center_island_group(&mut s, "DP-1");
        assert_eq!(s, expected);
        crate::desktop::panels::center_island_group(&mut s, "DP-3");
        expected.default_layout.together.position = dock_islands_core::BASIS / 2;
        assert_eq!(s, expected);
    }

    #[test]
    fn reset_order_keeps_where_separate_islands_were_spread() {
        let mut s = Settings {
            enabled: true,
            placement: Placement::Separate,
            ..Default::default()
        };
        // Middle island pushed to the left edge, the start one a third in.
        s.default_layout.separate.order = [Section::Center, Section::Start, Section::End];
        s.default_layout.separate.positions = [3000, 0, 10000];
        reset_order(&mut s, "");
        assert_eq!(s.default_layout.separate.order, Section::ALL);
        assert_eq!(s.default_layout.separate.positions, [0, 3000, 10000]);
        assert_eq!(s.default_layout.together.order, Section::ALL);
        assert!(s.validate().is_ok());
    }
}
