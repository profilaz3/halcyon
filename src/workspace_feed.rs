//! A read-only subscription to COSMIC’s numbered workspaces. The toolkit
//! commits pending handles atomically on ext_workspace_manager_v1.done.
use crate::{config::Config, displays::Registry};
use cosmic::cctk::{
    self, sctk,
    sctk::{
        output::{OutputHandler, OutputState},
        registry::{ProvidesRegistryState, RegistryState},
    },
    wayland_client::{
        self, Connection, QueueHandle, globals::registry_queue_init, protocol::wl_output::WlOutput,
    },
    wayland_protocols::ext::workspace::v1::client::ext_workspace_handle_v1::State as Flags,
    workspace::{WorkspaceHandler, WorkspaceState},
};
use cosmic::iced::{
    Subscription,
    futures::{SinkExt, Stream},
};
use std::{collections::BTreeMap, os::fd::AsFd, time::Duration};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    by_output: BTreeMap<String, u8>,
}

impl Frame {
    /// Automatic follows the same screen as the desktop widgets. If the
    /// user picked a specific screen, wait for that screen to come back.
    pub fn current(&self, config: &Config, displays: &Registry) -> Option<u8> {
        let output = match config.widget_display.as_deref() {
            Some(pin) => displays.unique(pin)?,
            None => displays.selected(None)?,
        };
        self.by_output.get(output.name()?).copied()
    }

    #[cfg(test)]
    pub fn single(name: &str, number: u8) -> Self {
        Self {
            by_output: [(name.to_string(), number)].into(),
        }
    }
}

struct Listener {
    registry: RegistryState,
    outputs: OutputState,
    workspaces: WorkspaceState,
    dirty: bool,
}

// COSMIC reports a one-based position even if a pinned workspace has a
// custom name. Prefer that position to a label that might itself be a number.
fn workspace_number(coordinates: &[u32], name: &str) -> Option<u8> {
    match coordinates {
        [index] => u8::try_from(*index).ok(),
        [] => name.parse().ok(),
        _ => None,
    }
    .filter(|n| *n > 0)
}

impl Listener {
    fn frame(&self) -> Frame {
        let mut frame = Frame::default();
        for group in self.workspaces.workspace_groups() {
            let mut active = self.workspaces.workspaces().filter(|space| {
                group.workspaces.contains(&space.handle) && space.state.contains(Flags::Active)
            });
            let Some(workspace) = active.next() else {
                continue;
            };
            if active.next().is_some() {
                continue;
            }
            let Some(number) = workspace_number(&workspace.coordinates, &workspace.name) else {
                continue;
            };
            for output in &group.outputs {
                if let Some(name) = self.outputs.info(output).and_then(|info| info.name) {
                    frame.by_output.insert(name, number);
                }
            }
        }
        frame
    }
}

impl ProvidesRegistryState for Listener {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    sctk::registry_handlers!(OutputState);
}

impl OutputHandler for Listener {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {
        self.dirty = true;
    }
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {
        self.dirty = true;
    }
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {
        self.dirty = true;
    }
}

impl WorkspaceHandler for Listener {
    fn workspace_state(&mut self) -> &mut WorkspaceState {
        &mut self.workspaces
    }
    fn done(&mut self) {
        self.dirty = true;
    }
}

sctk::delegate_output!(Listener);
sctk::delegate_registry!(Listener);
cctk::delegate_workspace!(Listener);

fn connect() -> Option<(Connection, wayland_client::EventQueue<Listener>, Listener)> {
    let connection = Connection::connect_to_env().ok()?;
    let (globals, queue) = registry_queue_init::<Listener>(&connection).ok()?;
    let registry = RegistryState::new(&globals);
    let outputs = OutputState::new(&globals, &queue.handle());
    let workspaces = WorkspaceState::new(&registry, &queue.handle());
    workspaces.workspace_manager().get().ok()?;
    Some((
        connection,
        queue,
        Listener {
            registry,
            outputs,
            workspaces,
            dirty: false,
        },
    ))
}

async fn listen(out: &mut cosmic::iced::futures::channel::mpsc::Sender<Frame>) -> Option<()> {
    // Registry discovery includes a round trip. Do not block the UI or
    // a Tokio worker while the compositor is starting up.
    let (connection, mut queue, mut state) = tokio::task::spawn_blocking(connect).await.ok()??;
    let fd = tokio::io::unix::AsyncFd::new(connection.as_fd().try_clone_to_owned().ok()?).ok()?;
    let mut previous = None;
    loop {
        queue.dispatch_pending(&mut state).ok()?;
        connection.flush().ok()?;
        if std::mem::take(&mut state.dirty) {
            let frame = state.frame();
            if previous.as_ref() != Some(&frame) {
                out.send(frame.clone()).await.ok()?;
                previous = Some(frame);
            }
        }
        let mut ready = fd.readable().await.ok()?;
        let Some(reader) = queue.prepare_read() else {
            continue;
        };
        match reader.read() {
            Ok(_) => {}
            Err(wayland_client::backend::WaylandError::Io(e))
                if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => return None,
        }
        ready.clear_ready();
    }
}

fn frames() -> impl Stream<Item = Frame> {
    cosmic::iced::stream::channel(1, async move |mut out| {
        loop {
            let _ = listen(&mut out).await;
            if out.send(Frame::default()).await.is_err() {
                return;
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    })
}

pub fn watch() -> Subscription<Frame> {
    Subscription::run(frames)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::displays::{
        OutputEvent,
        test_support::{Wire, info},
    };

    #[test]
    fn named_workspace_uses_position_and_unavailable_numbers_do_not_alias() {
        assert_eq!(workspace_number(&[2], "Reports"), Some(2));
        assert_eq!(workspace_number(&[3], "1"), Some(3));
        assert_eq!(workspace_number(&[], "2"), Some(2));
        assert_eq!(workspace_number(&[], "Reports"), None);
        assert_eq!(workspace_number(&[0], "1"), None);
        assert_eq!(workspace_number(&[257], "1"), None);
        assert_eq!(workspace_number(&[1, 2], "1"), None);
    }

    #[test]
    fn chosen_display_recovers_without_following_the_other_monitors_workspace() {
        let wire = Wire::new();
        let mut screens = Registry::default();
        let connect = |screens: &mut Registry, name, id| {
            screens.update(
                OutputEvent::Created(Some(info(Some(name), (1920, 1080)))),
                wire.output(id),
            );
        };
        connect(&mut screens, "DP-1", 1);
        connect(&mut screens, "eDP-1", 2);
        let frame = Frame {
            by_output: [("DP-1".into(), 3), ("eDP-1".into(), 1)].into(),
        };
        let mut cfg = Config::default();
        assert_eq!(frame.current(&cfg, &screens), Some(1));
        cfg.widget_display = Some("DP-1".into());
        assert_eq!(frame.current(&cfg, &screens), Some(3));
        let handle = screens.unique("DP-1").unwrap().handle.clone();
        screens.update(OutputEvent::Removed, handle);
        assert_eq!(frame.current(&cfg, &screens), None);
        connect(&mut screens, "DP-1", 3);
        assert_eq!(frame.current(&cfg, &screens), Some(3));
    }
}
