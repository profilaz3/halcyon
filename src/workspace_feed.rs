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
            // COSMIC uses one-based names and coordinates. Ignore unsupported
            // identifiers instead of attributing an unrelated workspace.
            let Some(number) = workspace.name.parse::<u8>().ok().filter(|n| *n > 0) else {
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
