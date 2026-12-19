//! Bind v1 deliberately. The primary (mouse selection) protocol is v2.
use super::{Clip, Event, IMAGE_LIMIT, TEXT_LIMIT};
use cosmic::cctk::wayland_client::{
    self, Connection, Dispatch, Proxy, QueueHandle,
    protocol::{wl_callback, wl_registry, wl_seat},
};
use std::{os::fd::AsFd, time::Duration};
use tokio::{io::AsyncReadExt, net::UnixStream, sync::mpsc::Sender};
use wayland_protocols_wlr::data_control::v1::client::{
    zwlr_data_control_device_v1 as device, zwlr_data_control_manager_v1 as manager,
    zwlr_data_control_offer_v1 as offer, zwlr_data_control_source_v1 as source,
};

#[derive(Default)]
struct Offers {
    text: Option<String>,
    image: Option<String>,
    private: bool,
}
impl Offers {
    fn add(&mut self, mime: String) {
        if mime.len() > 256 {
            self.private = true;
            return;
        }
        let key = mime.to_ascii_lowercase();
        if [
            "password",
            "secret",
            "private",
            "sensitive",
            "concealed",
            "ignore",
            "transient",
            "exclude",
            "keepass",
            "bitwarden",
            "1password",
        ]
        .iter()
        .any(|flag| key.contains(flag))
        {
            self.private = true;
        }
        match key.replace(' ', "").as_str() {
            "text/plain;charset=utf-8" => self.text = Some(mime),
            "text/plain" | "utf8_string" if self.text.is_none() => self.text = Some(mime),
            "image/png" => self.image = Some(mime),
            _ => {}
        }
    }
    fn choice(self) -> Option<(String, bool)> {
        if self.private {
            None
        } else {
            self.image
                .map(|m| (m, true))
                .or_else(|| self.text.map(|m| (m, false)))
        }
    }
}

#[derive(Default)]
struct State {
    seat: Option<wl_seat::WlSeat>,
    manager: Option<manager::ZwlrDataControlManagerV1>,
    device: Option<device::ZwlrDataControlDeviceV1>,
    globals: Vec<u32>,
    ready: bool,
    once: bool,
    seen_selection: bool,
    finished: bool,
    offer: Option<(offer::ZwlrDataControlOfferV1, Offers)>,
    read: Option<(UnixStream, bool)>,
    output: Option<Clip>,
    sends: tokio::task::JoinSet<()>,
}
wayland_client::delegate_noop!(State: ignore wl_seat::WlSeat);
wayland_client::delegate_noop!(State: ignore manager::ZwlrDataControlManagerV1);
impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        c: &Connection,
        q: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name, interface, ..
            } => {
                match interface.as_str() {
                    "wl_seat" if state.seat.is_none() => {
                        state.seat = Some(registry.bind(name, 1, q, ()))
                    }
                    "zwlr_data_control_manager_v1" if state.manager.is_none() => {
                        state.manager = Some(registry.bind(name, 1, q, ()))
                    }
                    _ => return,
                }
                state.globals.push(name);
                if let (Some(seat), Some(manager)) = (&state.seat, &state.manager) {
                    let device = manager.get_data_device(seat, q, ());
                    if let Some(output) = state.output.as_ref() {
                        let source = manager.create_data_source(q, ());
                        for mime in output.mimes() {
                            source.offer((*mime).to_owned());
                        }
                        device.set_selection(Some(&source));
                    }
                    state.device = Some(device);
                    // For a reader this skips the initial selection. For a
                    // writer wait for the compositor to process set_selection.
                    c.display().sync(q, true);
                }
            }
            wl_registry::Event::GlobalRemove { name } if state.globals.contains(&name) => {
                state.finished = true
            }
            _ => {}
        }
    }
}
impl Dispatch<wl_callback::WlCallback, bool> for State {
    fn event(
        state: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        device: &bool,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if *device {
            state.ready = true;
        } else if state.device.is_none() {
            state.finished = true;
        }
    }
}
impl Dispatch<offer::ZwlrDataControlOfferV1, ()> for State {
    fn event(
        state: &mut Self,
        o: &offer::ZwlrDataControlOfferV1,
        event: offer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let offer::Event::Offer { mime_type } = event
            && let Some((id, known)) = &mut state.offer
            && id.id() == o.id()
        {
            known.add(mime_type);
        }
    }
}
impl Dispatch<device::ZwlrDataControlDeviceV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &device::ZwlrDataControlDeviceV1,
        event: device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            device::Event::DataOffer { id } => {
                if let Some((old, _)) = state.offer.replace((id, Offers::default())) {
                    old.destroy();
                }
            }
            device::Event::Selection { id } => {
                let accept = if state.once {
                    !state.ready && !std::mem::replace(&mut state.seen_selection, true)
                } else {
                    state.ready
                };
                let Some((offer, types)) = state.offer.take() else {
                    return;
                };
                if accept
                    && state.output.is_none()
                    && id.as_ref() == Some(&offer)
                    && let Some((mime, png)) = types.choice()
                    && let Ok((input, output)) = std::os::unix::net::UnixStream::pair()
                    && input.set_nonblocking(true).is_ok()
                    && let Ok(stream) = UnixStream::from_std(input)
                {
                    offer.receive(mime, output.as_fd());
                    state.read = Some((stream, png));
                }
                offer.destroy();
            }
            device::Event::Finished => state.finished = true,
            _ => {}
        }
    }
    wayland_client::event_created_child!(State,device::ZwlrDataControlDeviceV1,[0=>(offer::ZwlrDataControlOfferV1,())]);
}

// Some clients request the same selection for a preview and for paste.
// Keep slow receivers off the Wayland event queue and bound their lifetime.
impl Dispatch<source::ZwlrDataControlSourceV1, ()> for State {
    fn event(
        state: &mut Self,
        source: &source::ZwlrDataControlSourceV1,
        event: source::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            source::Event::Cancelled => {
                source.destroy();
                state.finished = true;
            }
            source::Event::Send { mime_type, fd } => {
                let Some(clip) = state.output.clone() else {
                    return;
                };
                while state.sends.try_join_next().is_some() {}
                if state.sends.len() < 4 && clip.bytes(&mime_type).is_some() {
                    state.sends.spawn(async move {
                        if let Some(bytes) = clip.bytes(&mime_type) {
                            let _ = tokio::time::timeout(Duration::from_secs(3), serve(fd, bytes))
                                .await;
                        }
                    });
                }
            }
            _ => {}
        }
    }
}

async fn serve(fd: std::os::fd::OwnedFd, bytes: &[u8]) -> std::io::Result<()> {
    use std::os::unix::fs::FileTypeExt;
    use tokio::io::AsyncWriteExt;
    let file = std::fs::File::from(fd);
    if file.metadata()?.file_type().is_socket() {
        let stream = std::os::unix::net::UnixStream::from(std::os::fd::OwnedFd::from(file));
        stream.set_nonblocking(true)?;
        UnixStream::from_std(stream)?.write_all(bytes).await
    } else {
        tokio::net::unix::pipe::Sender::from_file(file)?
            .write_all(bytes)
            .await
    }
}

pub(super) async fn run(tx: Sender<Event>, output: Option<Clip>) -> Option<()> {
    transfer(tx, output, false).await
}

/// An explicit Paste consumes the initial selection and immediately disconnects.
/// A later copy can never satisfy an earlier, empty paste.
pub(crate) async fn paste() -> Option<Clip> {
    let (tx, mut rx) = tokio::sync::mpsc::channel(2);
    tokio::time::timeout(Duration::from_secs(4), transfer(tx, None, true))
        .await
        .ok()??;
    while let Some(event) = rx.recv().await {
        if let Event::Item(clip) = event {
            return Some(clip);
        }
    }
    None
}

async fn transfer(tx: Sender<Event>, output: Option<Clip>, once: bool) -> Option<()> {
    let path = std::path::PathBuf::from(std::env::var_os("WAYLAND_DISPLAY")?);
    let path = if path.is_absolute() {
        path
    } else {
        std::path::PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join(path)
    };
    let socket = tokio::time::timeout(Duration::from_secs(2), UnixStream::connect(path))
        .await
        .ok()?
        .ok()?
        .into_std()
        .ok()?;
    let connection = Connection::from_socket(socket).ok()?;
    let fd = tokio::io::unix::AsyncFd::new(connection.as_fd().try_clone_to_owned().ok()?).ok()?;
    let mut queue = connection.new_event_queue::<State>();
    let q = queue.handle();
    let _registry = connection.display().get_registry(&q, ());
    connection.display().sync(&q, false);
    let mut state = State {
        once,
        output,
        ..State::default()
    };
    loop {
        let was_ready = state.ready;
        queue.dispatch_pending(&mut state).ok()?;
        connection.flush().ok()?;
        if state.finished {
            return None;
        }
        if !was_ready && state.ready {
            tx.send(Event::Ready).await.ok()?;
        }
        if let Some((input, png)) = state.read.take() {
            let mut data = Vec::new();
            let max = if png { IMAGE_LIMIT } else { TEXT_LIMIT };
            if let Ok(Ok(_)) = tokio::time::timeout(
                Duration::from_secs(1),
                input.take(max as u64 + 1).read_to_end(&mut data),
            )
            .await
                && let Ok(Some(clip)) =
                    tokio::task::spawn_blocking(move || Clip::decode(data, png)).await
            {
                tx.send(Event::Item(clip)).await.ok()?;
            }
        }
        if once && state.ready {
            return Some(());
        }
        let mut ready = if state.ready {
            fd.readable().await.ok()?
        } else {
            tokio::time::timeout(Duration::from_secs(3), fd.readable())
                .await
                .ok()?
                .ok()?
        };
        let Some(read) = queue.prepare_read() else {
            continue;
        };
        match read.read() {
            Ok(_) => {}
            Err(wayland_client::backend::WaylandError::Io(e))
                if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => return None,
        }
        ready.clear_ready();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn copy_to_another_app_supports_pipes_and_sockets_without_a_keyboard_grab() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let bytes = vec![0x63; 196_608];
            let (mut reader, writer) = UnixStream::pair().unwrap();
            let mut output = Vec::new();
            let (sent, received) = tokio::join!(
                serve(writer.into_std().unwrap().into(), &bytes),
                reader.read_to_end(&mut output)
            );
            sent.unwrap();
            assert_eq!(received.unwrap(), bytes.len());
            assert_eq!(output, bytes);
            let (writer, mut reader) = tokio::net::unix::pipe::pipe().unwrap();
            output.clear();
            let (sent, received) = tokio::join!(
                serve(writer.into_nonblocking_fd().unwrap(), &bytes),
                reader.read_to_end(&mut output)
            );
            sent.unwrap();
            assert_eq!(received.unwrap(), bytes.len());
            assert_eq!(output, bytes);
        });
    }

    #[test]
    fn ignored_or_sensitive_mimes_override_even_a_valid_offer() {
        for marker in [
            "x-kde-passwordManagerHint",
            "application/x-keepassxc",
            "application/x-kde-clipboardhistory-ignore",
            "application/x-sensitive",
        ] {
            let mut types = Offers::default();
            types.add("text/plain".into());
            types.add(marker.into());
            types.add("image/png".into());
            assert!(types.choice().is_none());
        }
        let mut types = Offers::default();
        types.add("text/html".into());
        types.add("text/plain;charset=UTF-8".into());
        assert_eq!(
            types.choice().unwrap(),
            ("text/plain;charset=UTF-8".into(), false)
        );
    }
}
