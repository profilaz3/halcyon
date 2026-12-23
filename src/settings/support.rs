//! Read-only local observations. Reports are an allowlisted projection, never config dumps.
use super::{AppSettingsPage, Message as AppMessage, Page, Settings, Task};
use super::view::Host;
use crate::desktop::islands::Installation;
use crate::desktop::store::activity::RecentChanges;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Health {
    Attention,
    Unknown,
    Neutral,
    Healthy,
}
#[derive(Clone, Copy, Debug)]
pub enum Destination {
    Updates,
    Background,
    Islands,
    Calendar,
    Displays,
    Automation,
    Recovery,
}
#[derive(Clone, Debug)]
pub struct Component {
    pub name: &'static str,
    pub state: &'static str,
    pub health: Health,
    pub action: Destination,
}
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub captured: String,
    pub version: String,
    pub installed_version: Option<String>,
    pub platform: Option<(String, String)>,
    pub channel: &'static str,
    pub components: Vec<Component>,
    pub displays: Vec<(i32, i32, i32)>,
}
impl Snapshot {
    /// Same text is previewed, copied and exported. No caller-provided messages.
    pub fn report(&self) -> String {
        let mut s = format!(
            "Halcyon support report · version 1\nCaptured: {}\nHalcyon: {}\nUpdate channel: {}\nSettings renderer: wgpu; GPU device not recorded\n\nCached local observations (not a connectivity test)\n",
            self.captured,
            safe_version(&self.version),
            self.channel
        );
        if let Some(version) = &self.installed_version {
            s.push_str(&format!("Installed package: {}\n", safe_version(version)));
        }
        if let Some((name, version)) = &self.platform {
            s.push_str(&format!(
                "Platform: {} {}\n",
                safe_version(name),
                safe_version(version)
            ));
        }
        for c in &self.components {
            s.push_str(&format!("{}: {}\n", c.name, c.state));
        }
        s.push_str("\nDisplays (logical pixels)\n");
        if self.displays.is_empty() {
            s.push_str("Not observed\n");
        }
        for (i, (width, height, scale)) in self.displays.iter().take(32).enumerate() {
            s.push_str(&format!(
                "Display {}: {} × {}, scale {}\n",
                i + 1,
                width,
                height,
                scale
            ));
        }
        s.push_str("\nNo account details, URLs, notes, file paths, commands or change history are included.\nUsage report delivery: not checked.\n");
        s
    }
}
fn safe_version(value: &str) -> &str {
    if !value.is_empty()
        && value.len() <= 80
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".+:~-".contains(&b))
    {
        value
    } else {
        "Unknown"
    }
}
#[derive(Clone, Debug, Default)]
pub struct Local {
    pub store: Option<crate::desktop::DesktopStore>,
    pub recent: RecentChanges,
    pub automation: crate::automation::State,
    pub automation_enabled: Option<bool>,
    pub paused: bool,
    pub skipping: bool,
    pub platform: Option<(String, String)>,
    pub problem: bool,
}
#[derive(Clone, Debug)]
pub enum Message {
    Refresh,
    Changed,
    Loaded(u64, Local),
    Filter(Filter),
    /// Opens the setting a recorded change was made in.
    OpenChange(String),
    Details(Option<String>),
    Preview(bool),
    Copy,
    Save,
    Saved(Result<bool, ()>),
    Open(Destination),
    ReportProblem,
    /// Opens one of the project's own help pages in the browser.
    Guide(&'static str),
    Crash(Option<Box<crate::crash::Report>>),
    CrashDetails(bool),
    SendCrash,
    CrashSent(Result<(), String>),
    DismissCrash,
}
/// The report offered after a crash. Nothing is sent before Send report.
#[derive(Debug, Default)]
pub struct CrashCard {
    pub report: Option<crate::crash::Report>,
    pub details: bool,
    pub stage: CrashStage,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CrashStage {
    #[default]
    Offered,
    Sending,
    Failed,
    Sent,
}
/// The Help page links: label, an address the project already publishes,
/// and whether it needs a GitHub account. Both guides are sections of the
/// project's README on GitHub.
pub const GUIDES: [(&str, &str, bool); 3] = [
    (
        "README on GitHub ↗",
        "https://github.com/profilaz3/halcyon#readme",
        false,
    ),
    (
        "Keyboard and command line ↗",
        "https://github.com/profilaz3/halcyon#command-line-and-shortcuts",
        false,
    ),
    (
        "Send feedback ↗",
        "https://github.com/profilaz3/halcyon/issues",
        true,
    ),
];
/// Said beside every link that ends on GitHub's issue pages.
pub const NEEDS_ACCOUNT: &str = "Needs a free GitHub account";
const NEW_ISSUE: &str = "https://github.com/profilaz3/halcyon/issues/new";
/// Well under the address length browsers and GitHub accept.
const MAX_ISSUE_URL: usize = 6000;
/// Opening the URL shares the report with GitHub when it fits in the query.
/// The user still chooses whether to publish the issue.
pub fn issue_url(report: &str) -> String {
    let Ok(mut url) = reqwest::Url::parse(NEW_ISSUE) else {
        return NEW_ISSUE.into();
    };
    url.query_pairs_mut().append_pair("body", report);
    if url.as_str().len() <= MAX_ISSUE_URL {
        url.into()
    } else {
        NEW_ISSUE.into()
    }
}
/// Use the same encoded URL limit as the action, including for non-ASCII text.
pub(super) fn issue_hint(report: &str) -> &'static str {
    if issue_url(report) == NEW_ISSUE {
        "This report is too long to include in a link. Opening a draft copies it for you to paste into GitHub."
    } else {
        "Opening a draft sends this report to GitHub and copies it to your clipboard. You choose whether to post."
    }
}

/// Which changes the Changes page lists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    You,
    Automatic,
}
impl Filter {
    pub fn title(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::You => "You",
            Self::Automatic => "Automatic",
        }
    }
}
#[derive(Default)]
pub struct Support {
    pub local: Local,
    pub loading: bool,
    pub observed: Option<chrono::DateTime<chrono::Local>>,
    pub filter: Filter,
    pub expanded: Option<String>,
    pub report: Option<String>,
    pub notice: Option<&'static str>,
    pub crash: CrashCard,
    generation: u64,
}
/// The page a recorded change was made on; `Changes` when it has no
/// other home (a restore made from Changes itself).
pub(in crate::settings) fn change_page(entry: &crate::desktop::store::activity::Summary) -> Page {
    use crate::desktop::Owner;
    use crate::desktop::store::activity::Cause;
    if entry.effect_setting().is_some() && entry.cause == Cause::You {
        return Page::WeatherEffects;
    }
    match entry.cause {
        Cause::Schedule | Cause::DisplayRule => Page::DesktopAutomation,
        Cause::WallpaperColors => Page::Themes,
        Cause::You => owner_page(
            Owner::parse(&entry.owner),
            entry.applied,
            entry.widgets.first().map(String::as_str),
        ),
    }
}
/// The page that makes a change of yours, by who recorded it.
pub(in crate::settings) fn owner_page(
    owner: Option<crate::desktop::Owner>,
    applied: Option<crate::desktop::store::activity::Applied>,
    widgets: Option<&str>,
) -> Page {
    use crate::desktop::Owner;
    use crate::desktop::store::activity::Applied;
    match owner {
        Some(Owner::DockPanel) => Page::DesktopDock,
        // Styles and their colors are chosen on Appearance.
        Some(Owner::Profile) if applied == Some(Applied::Style) => Page::Themes,
        Some(Owner::Profile) => Page::DesktopProfiles,
        Some(Owner::Wallpaper) => Page::DesktopWallpaper,
        Some(Owner::Appearance) => Page::Themes,
        Some(Owner::Windows) => Page::DesktopWindows,
        Some(Owner::Workspaces) => Page::DesktopWorkspaces,
        Some(Owner::WindowRules) => Page::DesktopWindowRules,
        Some(Owner::Shortcuts) => Page::DesktopShortcuts,
        Some(Owner::DesktopIcons) => Page::DesktopIcons,
        Some(Owner::Preferences) => widget_page(widgets),
        Some(Owner::Recovery) | None => Page::Changes,
    }
}
fn named_choice(label: &str) -> Option<String> {
    // A name in quotes, then how it was applied, if not by hand:
    // "Profile “Calm”", "Look “Calm” (automatic)", "Look “Calm” (edge menu)".
    let quoted = |prefix: &str| {
        let (name, how) = label.strip_prefix(prefix)?.rsplit_once('”')?;
        matches!(how, "" | " (automatic)" | " (edge menu)").then_some((name, how))
    };
    if let Some((name, how)) = quoted("Profile “").or_else(|| quoted("Look “")) {
        return Some(format!("look “{name}”{how}"));
    }
    if let Some((name, how)) = quoted("Style “") {
        return Some(format!("style “{name}”{how}"));
    }
    None
}

/// Use the same local name as Undo only for that exact record. The
/// content-free history stays generic when the Undo label is unavailable.
pub(in crate::settings) fn change_headline(
    entry: &crate::desktop::store::activity::Summary,
    latest: Option<&(crate::desktop::Owner, String, String)>,
) -> String {
    use crate::desktop::store::activity::{Action, Applied};
    if entry.action == Action::Changed
        && let Some((crate::desktop::Owner::Profile, label, id)) = latest
        && id == &entry.id
        && entry.applied.is_some()
        && entry.applied == Applied::of_label(label)
        && let Some(name) = named_choice(label)
    {
        return format!("Applied {name}");
    }
    entry.headline()
}

/// What a recorded change is called beside its Undo, in the middle of a
/// sentence: the Changes page's own words when they name one setting or
/// widget, a look or style by its name, else the record's label.
pub(in crate::settings) fn change_name(
    summary: Option<&crate::desktop::store::activity::Summary>,
    label: &str,
) -> String {
    use crate::desktop::store::activity::Summary;
    if let Some(name) = named_choice(label) {
        return name;
    }
    if label == "Style changes" {
        return "style changes".into();
    }
    // A Dock or Panel item edit: "Added Sound", as Changes titles it.
    if let Some(name) = summary.and_then(Summary::item_title) {
        return name;
    }
    if let Some(name) = summary.and_then(|s| s.value_line().or_else(|| s.widget_names())) {
        return name;
    }
    // Labels that only name a page; Changes says which part changed.
    if !matches!(label, "Dock & Panel" | "Dock and panel" | "Appearance" | "Settings") {
        return label.into();
    }
    summary
        .map(Summary::title)
        .and_then(|title| title.strip_prefix("Changed ").map(|area| format!("{area} change")))
        .unwrap_or_else(|| format!("{label} change"))
}
/// `change_name` at the start of a line.
pub(in crate::settings) fn capitalized(name: &str) -> String {
    let mut chars = name.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}
/// The page that owns a widget setting group.
fn widget_page(group: Option<&str>) -> Page {
    match group {
        Some("Clock") => Page::Clock,
        Some("Daily overview") => Page::Glance,
        Some("Weather") => Page::Weather,
        Some("Calendar") => Page::Calendar,
        Some("System monitor") => Page::Devbox,
        Some("Music") => Page::Music,
        Some("Notes") => Page::Notes,
        Some("Focus") => Page::Focus,
        Some("Devices") => Page::Devices,
        Some("Messages") => Page::Messages,
        Some("Projects") => Page::Projects,
        Some("Activity") => Page::ActivityIsland,
        Some("Time of day") => Page::DesktopAutomation,
        Some("Wallpaper effects") => Page::WeatherEffects,
        Some("Recipes") => Page::Builder,
        Some("Dock and panel style") => Page::DesktopDock,
        Some("Widget arrangement") => Page::Widgets,
        Some("Settings app") => Page::General,
        _ => Page::Appearance,
    }
}
impl Settings {
    /// Opens where a change was made: the changed setting itself, picked
    /// out as a search result would be, or else its page.
    fn open_change(&mut self, id: &str) -> Task<AppMessage> {
        let Some(entry) = self.support.local.recent.entries.iter().find(|e| e.id == id) else {
            return Task::none();
        };
        let page = change_page(entry);
        if entry.effect_setting() == Some(crate::rain::BATTERY_LABEL)
            && page == Page::WeatherEffects
        {
            let prefs = self.wallpaper.effect().unwrap_or(&self.config.rain);
            let hit = if prefs.enabled && prefs.effect == crate::rain::Effect::Lens {
                super::navigation::GLASS_POWER
            } else {
                super::navigation::EFFECT_POWER
            };
            return self.handle(AppMessage::SearchResult(hit));
        }
        if entry.is_widget_glass() && page == Page::WeatherEffects {
            let edit = if crate::desktop::Owner::parse(&entry.owner) == Some(crate::desktop::Owner::Preferences) {
                super::rain::Edit::OpenWidgetFinish(crate::drawer::Widget::Music)
            } else {
                super::rain::Edit::OpenGlass
            };
            return self.handle(AppMessage::Rain(edit));
        }
        if page == Page::Changes {
            return Task::none();
        }
        // Widget preferences span several pages, so their setting decides.
        let any_page = crate::desktop::Owner::parse(&entry.owner)
            == Some(crate::desktop::Owner::Preferences);
        // The change's own page first, then its sibling bar pages. Bar
        // settings are recorded as “Bar spacing” and so on; the page names
        // which bar.
        let query = |setting: &str| match setting.strip_prefix("Bar ") {
            Some(rest) if page.bar().is_some() => format!("{} {rest}", page.nav_title()),
            None if setting == "Clock format" => "24-hour time".into(),
            _ => setting.to_string(),
        };
        let hit = entry
            .details
            .iter()
            .find_map(|detail| {
                super::navigation::search(&query(&detail.setting))
                    .into_iter()
                    .find(|hit| any_page || hit.target() == page)
            })
            .or_else(|| {
                entry.details.iter().find_map(|detail| {
                    super::navigation::search(&detail.setting)
                        .into_iter()
                        .find(|hit| hit.page.undo_group() == page.undo_group())
                })
            });
        match hit {
            Some(hit) => self.handle(AppMessage::SearchResult(hit)),
            None => {
                self.remember_route();
                self.handle(AppMessage::Page(page))
            }
        }
    }
    pub(super) fn help_snapshot(&self) -> Snapshot {
        use super::updates::{Check, UpdateChannel};
        use Destination::*;
        use Health::*;
        let mut components = vec![];
        let (state, health) = if !self.service_known {
            ("Not checked", Unknown)
        } else if self.service.standalone {
            ("Running outside the service", Healthy)
        } else if self.service.running {
            ("On", Healthy)
        } else if self.service.startup {
            ("Off, but set to start at sign-in", Attention)
        } else {
            ("Off", Neutral)
        };
        components.push(Component {
            name: "Running in the background",
            state,
            health,
            action: Background,
        });
        // Same words as the Panel page and Updates.
        let (state, health) = match self.panel_host() {
            Host::Running => ("Running", Healthy),
            Host::Checking => ("Checking…", Unknown),
            Host::Switching => ("Getting ready…", Unknown),
            Host::Switch => (
                "Off. Turn on the Islands panel under Panel or Dock",
                Neutral,
            ),
            Host::Restoring => (
                "COSMIC starts at your next sign-in. Your layout stays saved",
                Attention,
            ),
            Host::SignIn => ("Ready. Open Panel to switch to it", Attention),
            Host::Stopped => (
                "Stopped. Open Panel to try again. COSMIC’s panel is running",
                Attention,
            ),
            Host::Failed(reason) => (reason, Attention),
            Host::Unavailable(reason) => (
                reason,
                match self.desktop.islands.installation {
                    Installation::Absent => Neutral,
                    _ => Attention,
                },
            ),
        };
        components.push(Component {
            name: "Islands panel",
            state,
            health,
            action: Islands,
        });
        let (state, health) =
            if self.calendar.error.is_some() || self.calendar.connection.cleanup_pending() {
                ("Needs attention", Attention)
            } else if self.calendar.connection.connected()
                || !self.calendar.connection.subscriptions.is_empty()
            {
                ("Connected", Neutral)
            } else {
                ("No calendar connected", Neutral)
            };
        components.push(Component {
            name: "Calendar",
            state,
            health,
            action: Calendar,
        });
        let (state, health) = match self.updates.check {
            Check::Failed(_) => ("Last update check failed", Attention),
            Check::Available(_) => ("Update available", Attention),
            Check::Checking => ("Checking…", Unknown),
            Check::Current => ("Up to date", Healthy),
            Check::NotChecked => (
                self.updates.source_label().unwrap_or("Not checked"),
                Neutral,
            ),
        };
        components.push(Component {
            name: "Updates",
            state,
            health,
            action: Updates,
        });
        let (state, health) =
            match self.support.local.automation_enabled {
                None => ("Not checked", Unknown),
                Some(false) => ("Off", Neutral),
                Some(true) => {
                    if self.support.local.paused {
                        ("Paused", Neutral)
                    } else if self.support.local.skipping {
                        ("Skipping the next switch", Neutral)
                    } else if self.support.local.automation.pending.is_some() {
                        ("Waiting for unsaved changes", Attention)
                    } else if self.support.local.automation.last().is_some_and(|o| {
                        matches!(o.effect, crate::automation::Effect::Failed { .. })
                    }) {
                        ("Last switch failed", Attention)
                    } else {
                        ("On", Neutral)
                    }
                }
            };
        components.push(Component {
            name: Page::DesktopAutomation.title(),
            state,
            health,
            action: Automation,
        });
        let displays = self
            .displays
            .outputs()
            .iter()
            .take(32)
            .filter_map(|d| {
                let (w, h) = d.info.logical_size?;
                (w > 0 && h > 0 && w <= 100000 && h <= 100000).then_some((
                    w,
                    h,
                    d.info.scale_factor,
                ))
            })
            .collect::<Vec<_>>();
        components.push(Component {
            name: "Displays",
            state: if displays.is_empty() {
                "None found"
            } else {
                "Connected"
            },
            health: if displays.is_empty() {
                Unknown
            } else {
                Healthy
            },
            action: Displays,
        });
        if self.support.local.problem {
            components.push(Component {
                name: "Changes",
                state: "History can't be read",
                health: Attention,
                action: Recovery,
            });
        }
        components.sort_by_key(|c| match c.health {
            Attention => 0,
            Unknown => 1,
            Neutral => 2,
            Healthy => 3,
        });
        Snapshot {
            captured: chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            version: env!("CARGO_PKG_VERSION").into(),
            installed_version: self
                .updates
                .identity
                .as_ref()
                .and_then(|i| i.installed_version.clone()),
            platform: self.support.local.platform.clone(),
            channel: match self.updates.identity.as_ref().map(|i| i.channel) {
                Some(UpdateChannel::Apt | UpdateChannel::Dnf) => "System packages",
                Some(UpdateChannel::ManualDeb | UpdateChannel::ManualRpm) => "Manual package",
                Some(UpdateChannel::Source) => "Source build",
                _ => "Not verified",
            },
            components,
            displays,
        }
    }
    pub(super) fn load_support(&mut self) -> Task<AppMessage> {
        self.support.generation = self.support.generation.wrapping_add(1);
        let token = self.support.generation;
        // Only the first read shows "Reading…"; later refreshes swap the
        // list in place so nothing flickers after every save.
        self.support.loading = self.support.observed.is_none();
        let store = self.desktop.store().cloned();
        let crash = cosmic::task::future(async {
            AppMessage::Support(Message::Crash(crate::crash::pending().await.map(Box::new)))
        });
        let local = cosmic::task::future(async move {
            let worker = tokio::task::spawn_blocking(move || {
                let Some(store) = store.or_else(|| crate::desktop::DesktopStore::from_env().ok())
                else {
                    return Local {
                        problem: true,
                        ..Default::default()
                    };
                };
                let recent = store.recent_changes();
                let automation = crate::automation::load(&store).ok();
                let now = chrono::Utc::now().timestamp();
                Local {
                    store: Some(store.clone()),
                    problem: recent.is_err(),
                    recent: recent.unwrap_or_default(),
                    automation: crate::automation::load_state(&store),
                    automation_enabled: automation.as_ref().map(|a| a.enabled),
                    paused: automation
                        .as_ref()
                        .is_some_and(|a| a.paused_at(now).is_some()),
                    skipping: automation
                        .as_ref()
                        .is_some_and(|a| a.skipping_at(now).is_some()),
                    platform: read_platform(),
                }
            });
            let local = tokio::time::timeout(std::time::Duration::from_secs(6), worker)
                .await
                .ok()
                .and_then(Result::ok)
                .unwrap_or_else(|| Local {
                    problem: true,
                    ..Default::default()
                });
            AppMessage::Support(Message::Loaded(token, local))
        });
        Task::batch([crash, local])
    }
    pub(super) fn update_support(&mut self, message: Message) -> Task<AppMessage> {
        match message {
            Message::Changed => return self.load_support(),
            Message::Refresh => {
                let load = self.load_support();
                self.support.loading = true;
                return Task::batch([
                    load,
                    super::service_task(),
                    self.handle(AppMessage::RecheckInstallation),
                ]);
            }
            Message::Loaded(token, local) if token == self.support.generation => {
                self.support.local = local;
                self.support.loading = false;
                self.support.observed = Some(chrono::Local::now());
            }
            Message::Filter(filter) => {
                self.support.filter = filter;
                self.support.expanded = None;
            }
            Message::OpenChange(id) => return self.open_change(&id),
            Message::Details(id) => self.support.expanded = id,
            Message::Preview(open) => {
                if open && self.support.report.is_none() {
                    self.remember_route();
                }
                self.support.report = open.then(|| self.help_snapshot().report());
                self.support.notice = None;
            }
            Message::Copy => {
                if let Some(report) = &self.support.report {
                    self.support.notice = Some("Report copied");
                    return cosmic::iced::clipboard::write(report.clone());
                }
            }
            Message::Save => {
                if let Some(report) = self.support.report.clone() {
                    let confine = self
                        .support
                        .local
                        .store
                        .as_ref()
                        .or_else(|| self.desktop.store())
                        .and_then(|s| s.fixture_root())
                        .map(std::path::Path::to_path_buf);
                    return cosmic::task::future(async move {
                        let result = async {
                            let response = cosmic::dialog::file_chooser::save::Dialog::new()
                                .title("Save support report".into())
                                .file_name("halcyon-support.txt".into())
                                .save_file()
                                .await;
                            let response = match response {
                                Ok(v) => v,
                                Err(cosmic::dialog::file_chooser::Error::Cancelled) => {
                                    return Ok(false);
                                }
                                Err(_) => return Err(()),
                            };
                            let Some(url) = response.url() else {
                                return Ok(false);
                            };
                            let path = url.to_file_path().map_err(|_| ())?;
                            tokio::task::spawn_blocking(move || {
                                crate::desktop::recovery::write_export(
                                    &path,
                                    report.as_bytes(),
                                    confine.as_deref(),
                                )
                            })
                            .await
                            .map_err(|_| ())?
                            .map_err(|_| ())?;
                            Ok(true)
                        }
                        .await;
                        AppMessage::Support(Message::Saved(result))
                    });
                }
            }
            Message::Saved(result) => {
                self.support.notice = match result {
                    Ok(true) => Some("Report saved"),
                    Ok(false) => None,
                    Err(()) => Some("Couldn’t save the report. Choose another location."),
                }
            }
            Message::Open(destination) => {
                return self.handle(match destination {
                    Destination::Updates | Destination::Islands => {
                        AppMessage::AppSettingsPage(AppSettingsPage::Updates)
                    }
                    Destination::Background => {
                        AppMessage::AppSettingsPage(AppSettingsPage::Operation)
                    }
                    Destination::Recovery => AppMessage::Page(Page::Changes),
                    Destination::Calendar => AppMessage::Page(super::Page::Calendar),
                    Destination::Displays => AppMessage::Page(super::Page::Overview),
                    Destination::Automation => AppMessage::Page(super::Page::DesktopAutomation),
                });
            }
            Message::ReportProblem => {
                // The report the person just read goes along: copied, and
                // filled in when it fits. They still submit it themselves.
                let Some(report) = self.support.report.clone() else {
                    return super::run_command(
                        "/usr/bin/xdg-open".into(),
                        vec![NEW_ISSUE.into()],
                        "Issue page opened",
                    );
                };
                let url = issue_url(&report);
                self.support.notice = Some(if url == NEW_ISSUE {
                    "Report copied. Paste it into the issue."
                } else {
                    "Report copied and filled in. Check the issue before you submit it."
                });
                return Task::batch([
                    cosmic::iced::clipboard::write(report),
                    super::run_command("/usr/bin/xdg-open".into(), vec![url], "Issue page opened"),
                ]);
            }
            // A report being sent, or just sent, keeps its card.
            Message::Crash(report) if matches!(self.support.crash.stage, CrashStage::Offered | CrashStage::Failed) => {
                self.support.crash.report = report.map(|report| *report);
            }
            Message::CrashDetails(open) => self.support.crash.details = open,
            Message::SendCrash if self.support.crash.stage != CrashStage::Sending => {
                if let Some(report) = self.support.crash.report.clone() {
                    self.support.crash.stage = CrashStage::Sending;
                    return cosmic::task::future(async move {
                        let sent = crate::usage::send_crash(&report).await;
                        if sent.is_ok() {
                            crate::crash::answer(&report);
                        }
                        AppMessage::Support(Message::CrashSent(sent))
                    });
                }
            }
            Message::CrashSent(result) => {
                self.support.crash.details = false;
                self.support.crash.stage = match result {
                    Ok(()) => CrashStage::Sent,
                    Err(_) => CrashStage::Failed,
                };
            }
            Message::DismissCrash => {
                let card = std::mem::take(&mut self.support.crash);
                if card.stage != CrashStage::Sent && let Some(report) = &card.report {
                    crate::crash::answer(report);
                }
            }
            Message::Guide(url) => {
                return super::run_command(
                    "/usr/bin/xdg-open".into(),
                    vec![url.into()],
                    "Help page opened",
                );
            }
            _ => {}
        }
        Task::none()
    }
}

fn read_platform() -> Option<(String, String)> {
    use std::io::Read;
    let mut text = String::new();
    std::fs::File::open("/etc/os-release")
        .ok()?
        .take(8193)
        .read_to_string(&mut text)
        .ok()?;
    if text.len() > 8192 {
        return None;
    }
    let field = |key: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(key))
            .map(|v| v.trim_matches('"').to_string())
            .filter(|v| safe_version(v) != "Unknown")
    };
    Some((field("ID=")?, field("VERSION_ID=")?))
}
