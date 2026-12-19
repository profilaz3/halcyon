//! Read-only, bounded observation of the panel that owns this applet.
//! Islands mode is verified with the companion; every other top Panel,
//! including stock COSMIC, uses the attached-card shape.
use cosmic::iced::{Subscription, futures::SinkExt, stream};
use dock_islands_core::{MAX_WIRE_BYTES, Request, Response};
use std::{path::PathBuf, time::Duration};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

const GEOMETRY_KEYS: [&str; 8] = [
    "padding",
    "border_radius",
    "opacity",
    "padding_override",
    "border_radius_override",
    "anchor_gap",
    "expand_to_edges",
    "autohide",
];

/// Applet extent and the panel's own outer padding/corners. These are read once
/// per host observation, never in the animation or view path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub height: f32,
    pub padding: f32,
    pub radius: f32,
    /// A Standard bar: the title stays in the bar and the details hang
    /// beneath it as an attached card, instead of the island growing.
    pub attached: bool,
    /// The bar's own opacity, so an attached card reads as part of it.
    pub opacity: f32,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            height: super::COMPACT_HEIGHT,
            padding: 0.,
            radius: 16.,
            attached: false,
            opacity: 1.,
        }
    }
}
impl Frame {
    pub fn inset(self) -> f32 {
        (self.height - super::COMPACT_HEIGHT).max(0.) / 2.
    }
    /// The bar's lower edge in popup coordinates, where an attached card starts.
    pub fn bar(self) -> f32 {
        self.height + 2. * self.padding
    }
    #[cfg(test)]
    pub fn popup_width(self) -> f32 {
        self.outer_width(super::WIDTH)
    }
    pub fn outer_width(self, width: f32) -> f32 {
        if self.attached {
            width + 2. * super::surface::SHOULDER
        } else {
            width + 2. * self.padding
        }
    }
    pub fn popup_height(self) -> f32 {
        if self.attached {
            self.bar() + super::surface::CARD_ROOM
        } else {
            (super::HEIGHT + self.inset() + self.padding).max(self.bar())
        }
    }
    fn load(height: u32, attached: bool) -> Self {
        let store = crate::desktop::store::DesktopStore::from_env().ok();
        Self::from_store(store.as_ref(), height, attached)
    }
    fn from_store(
        store: Option<&crate::desktop::store::DesktopStore>,
        height: u32,
        attached: bool,
    ) -> Self {
        use crate::desktop::panels::{MAX_PADDING, MAX_RADIUS, PanelDraft, PanelKind};
        use crate::desktop::store::ConfigKey;
        use cosmic::applet::cosmic_panel_config::CosmicPanelConfig;
        let defaults = CosmicPanelConfig::default();
        let keys = GEOMETRY_KEYS.map(|key| {
            ConfigKey::new("com.system76.CosmicPanel.Panel", 1, key).expect("fixed panel key")
        });
        // Stock COSMIC can inherit padding and corners from the theme, while
        // older hosts read numeric fields. A stale legacy value leaves a
        // strip of wallpaper between the bar and the attached card.
        let panel = store.and_then(|store| {
            if attached {
                let snapshot = store.load(&keys).ok()?;
                Some(PanelDraft::from_store_snapshot(
                    store,
                    PanelKind::Panel,
                    snapshot,
                ))
            } else {
                // A verified Islands host reads the original numeric fields.
                // Do not depend on a second socket probe to rediscover it.
                let snapshot = store.load(&keys[..3]).ok()?;
                Some(PanelDraft::from_snapshot(PanelKind::Panel, snapshot))
            }
        });
        let panel = panel.as_ref();
        let padding = panel
            .and_then(|p| p.padding().known().copied())
            .unwrap_or(defaults.padding);
        let radius = panel
            .and_then(|p| p.radius().known().copied())
            .unwrap_or(defaults.border_radius);
        Self {
            height: (height as f32).clamp(super::COMPACT_HEIGHT, 512.),
            padding: padding.min(MAX_PADDING) as f32,
            radius: radius.min(MAX_RADIUS) as f32,
            attached,
            opacity: panel
                .and_then(|p| p.opacity().known().copied())
                .filter(|o| o.is_finite())
                .unwrap_or(defaults.opacity)
                .clamp(0., 1.),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Observation {
    pub reveals_allowed: bool,
    pub enabled: bool,
    pub frame: Frame,
}

#[derive(Clone, Debug, Hash)]
struct Host {
    socket: Option<PathBuf>,
    config: Option<PathBuf>,
    panel: bool,
    output: String,
    pid: u32,
    height: u32,
}
impl Host {
    fn context(context: &cosmic::applet::Context) -> Self {
        Self {
            socket: std::env::var_os("XDG_RUNTIME_DIR")
                .map(|p| PathBuf::from(p).join("desktop-cards-islands-v1.sock")),
            config: dirs::config_dir().map(|p| {
                p.join("cosmic")
                    .join(dock_islands_core::NAMESPACE)
                    .join("v1/Panel")
            }),
            panel: matches!(context.panel_type, cosmic::applet::PanelType::Panel),
            output: context.output_name.clone(),
            pid: unsafe { libc::getppid() } as u32,
            height: context.suggested_window_size().1.get(),
        }
    }
    async fn enabled(&self) -> bool {
        if !self.panel || self.output.is_empty() {
            return false;
        }
        tokio::time::timeout(Duration::from_millis(300), async {
            let socket = self.socket.as_ref()?;
            let mut stream = tokio::net::UnixStream::connect(socket).await.ok()?;
            let peer = stream.peer_cred().ok()?;
            if peer.uid() != unsafe { libc::geteuid() }
                || peer.pid().map(|p| p as u32) != Some(self.pid)
            {
                return None;
            }
            let mut request = serde_json::to_vec(&Request::Inspect {
                panel: "Panel".into(),
                output: self.output.clone(),
            })
            .ok()?;
            request.push(b'\n');
            stream.write_all(&request).await.ok()?;
            let mut line = Vec::new();
            BufReader::new(stream)
                .take((MAX_WIRE_BYTES + 1) as u64)
                .read_until(b'\n', &mut line)
                .await
                .ok()?;
            if line.len() > MAX_WIRE_BYTES || !line.ends_with(b"\n") {
                return None;
            }
            match serde_json::from_slice::<Response>(&line).ok()? {
                Response::Draft { settings, view, .. } => Some(
                    settings.validate().is_ok() && settings.enabled && view.output == self.output,
                ),
                _ => None,
            }
        })
        .await
        .ok()
        .flatten()
        .unwrap_or(false)
    }
}

impl Host {
    /// Islands grow the island in place. Any other top Panel, including stock
    /// COSMIC without the companion, gets the attached card.
    async fn observe(&self, islands: bool) -> Observation {
        let height = self.height;
        let frame = tokio::task::spawn_blocking(move || Frame::load(height, !islands))
            .await
            .unwrap_or(Frame {
                attached: !islands,
                ..Frame::default()
            });
        Observation {
            enabled: true,
            reveals_allowed: reveals_allowed(),
            frame,
        }
    }
}

pub(super) fn subscription(context: &cosmic::applet::Context) -> Subscription<Observation> {
    Subscription::run_with(Host::context(context), |host| observe(host.clone()))
}
fn observe(host: Host) -> impl cosmic::iced::futures::Stream<Item = Observation> {
    stream::channel(1, async move |mut out| {
        if !host.panel {
            let _ = out
                .send(Observation {
                    reveals_allowed: false,
                    enabled: false,
                    frame: Frame::default(),
                })
                .await;
            std::future::pending::<()>().await;
        }
        let mut paths = host
            .socket
            .iter()
            .chain(host.config.iter())
            .cloned()
            .collect::<Vec<_>>();
        if let Some(config) = dirs::config_dir() {
            paths.extend(GEOMETRY_KEYS.map(|key| {
                config
                    .join("cosmic/com.system76.CosmicPanel.Panel/v1")
                    .join(key)
            }));
        }
        // Not `notify`: it asks for open events, and the panel reads these
        // folders constantly, so each read woke the island.
        let mut watcher = crate::watch::dir::DirWatch::new().ok();
        let mut registered = std::collections::BTreeSet::new();
        let mut last = None;
        let mut startup_retries = 8;
        loop {
            // Watch parents as well as namespaces so first creation and atomic
            // replacements work without creating any desktop-owned files.
            if let Some(w) = &mut watcher {
                for path in &paths {
                    for parent in path.ancestors().skip(1).take(3) {
                        if !registered.contains(parent) && w.watch(parent).is_ok()
                        {
                            registered.insert(parent.to_path_buf());
                        }
                    }
                }
            }
            let islands = host.enabled().await;
            // The companion can start after the applet. Give it a moment before
            // settling on the Standard bar, so Islands users never see the
            // attached card flash first.
            if startup_retries > 0 && !islands {
                startup_retries -= 1;
                tokio::time::sleep(Duration::from_millis(250)).await;
                continue;
            }
            startup_retries = 0;
            let enabled = host.observe(islands).await;
            if last != Some(enabled) {
                last = Some(enabled);
                if out.send(enabled).await.is_err() {
                    break;
                }
            }
            tokio::select! {
                woke = changed(&mut watcher, &paths), if watcher.is_some() => {
                    if woke.is_err() { watcher = None; }
                    // Native reload and config events are independent. Allow a
                    // short settle, then retry once so their ordering cannot
                    // leave the applet in the previous mode until the fallback.
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    let islands = host.enabled().await;
                    let enabled = host.observe(islands).await;
                    if last != Some(enabled) {
                        last = Some(enabled);
                        if out.send(enabled).await.is_err() { break; }
                    }
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    registered.clear();
                }
                _ = tokio::time::sleep(Duration::from_secs(30)) => {}
            }
        }
    })
}

/// Waits for a change to one of `paths` or a folder above it.
async fn changed(
    watcher: &mut Option<crate::watch::dir::DirWatch>,
    paths: &[std::path::PathBuf],
) -> std::io::Result<()> {
    match watcher {
        Some(w) => {
            w.changed(|changed| paths.iter().any(|p| p.starts_with(changed)))
                .await
        }
        None => std::future::pending().await,
    }
}

#[cfg(test)]
mod tests;

fn reveals_allowed() -> bool {
    use crate::desktop::store::{ConfigKey, DesktopStore};
    use cosmic::applet::cosmic_panel_config::AutoHide;
    let Ok(key) = ConfigKey::new("com.system76.CosmicPanel.Panel", 1, "autohide") else {
        return false;
    };
    DesktopStore::from_env()
        .ok()
        .and_then(|s| s.load(std::slice::from_ref(&key)).ok())
        .is_some_and(|s| {
            s.effective(&key)
                .and_then(|v| v.decode::<AutoHide>().ok())
                .is_some_and(|v| matches!(v, AutoHide::Never))
        })
}
