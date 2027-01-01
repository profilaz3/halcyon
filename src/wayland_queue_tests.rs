//! What Halcyon needs from wayland-client while two threads share a window's
//! connection. See ADR 0065 and `vendor/wayland-client/HALCYON-PATCH.md`.

use cosmic::cctk::wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, protocol::wl_callback::WlCallback,
};
use std::{io::Write, os::unix::net::UnixStream};

#[derive(Default)]
struct Window {
    answers: usize,
}

impl Dispatch<WlCallback, ()> for Window {
    fn event(
        window: &mut Self,
        _: &WlCallback,
        _: <WlCallback as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        window.answers += 1;
    }
}

#[test]
fn a_window_does_not_sleep_on_an_event_another_thread_already_read() {
    let (ours, mut compositor) = UnixStream::pair().unwrap();
    let connection = Connection::from_socket(ours).unwrap();
    let mut queue = connection.new_event_queue::<Window>();
    let sync = connection.display().sync(&queue.handle(), ());
    connection.flush().unwrap();

    // The compositor answers with `wl_callback.done`: object, size and opcode,
    // then one number.
    for word in [sync.id().protocol_id(), 12 << 16, 0] {
        compositor.write_all(&word.to_ne_bytes()).unwrap();
    }
    // The other thread empties the socket. The answer now waits in the queue.
    connection.prepare_read().unwrap().read().unwrap();

    assert!(
        queue.prepare_read().is_none(),
        "the window would wait for the socket with its answer unread"
    );
    let mut window = Window::default();
    queue.dispatch_pending(&mut window).unwrap();
    assert_eq!(window.answers, 1);
    assert!(
        queue.prepare_read().is_some(),
        "with nothing waiting, the window may sleep"
    );
}
