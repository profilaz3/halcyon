//! Wayland can disappear while the GPU driver is waiting for a reply.
//! See ADR 0038 for the failure contract and removal criteria.

use rustix::event::{PollFd, PollFlags, poll};
use std::any::Any;
use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use wayland_client::Connection;

use crate::Error;

pub(crate) fn disconnected(conn: &Connection) -> bool {
    // Inspect the shared socket without consuming events.
    let mut fds = [PollFd::new(conn, PollFlags::RDHUP)];
    let closed =
        PollFlags::RDHUP | PollFlags::HUP | PollFlags::ERR | PollFlags::NVAL;
    matches!(poll(&mut fds, 0), Ok(1)) && fds[0].revents().intersects(closed)
}

thread_local! {
    static CONFIGURING: RefCell<Option<Connection>> = const { RefCell::new(None) };
}

/// Share this classification with the application's panic reporter. Only
/// recognize failures observed during the driver's surface capability query.
pub fn display_lost_during_configure(payload: &(dyn Any + Send)) -> bool {
    let Some(message) = payload.downcast_ref::<String>() else {
        return false;
    };
    let Some(detail) = message
        .strip_prefix("wgpu error: Validation Error\n\nCaused by:\n  In Surface::configure\n    ")
    else {
        return false;
    };
    let detail = detail.trim_end();
    let missing_surface = matches!(
        detail,
        "Invalid surface"
            | "Surface does not support the adapter's queue family"
    ) || (detail.starts_with("Requested format ")
        && detail.ends_with(" is not in list of supported formats: []"));

    missing_surface
        && CONFIGURING
            .try_with(|slot| {
                slot.try_borrow()
                    .is_ok_and(|c| c.as_ref().is_some_and(disconnected))
            })
            .unwrap_or(false)
}

pub(crate) fn configure(
    conn: &Connection,
    apply: impl FnOnce(),
) -> Result<(), Error> {
    if !disconnected(conn) {
        // The pinned renderer exposes no fallible configure method or
        // device error scope. The caller drops the entire renderer on
        // failure. No unwound state is used to render another frame.
        let old = CONFIGURING.replace(Some(conn.clone()));
        let result = catch_unwind(AssertUnwindSafe(apply));
        let lost = result
            .as_ref()
            .is_err_and(|e| display_lost_during_configure(e.as_ref()));
        CONFIGURING.set(old);
        match result {
            Ok(()) => return Ok(()),
            Err(error) if !lost => resume_unwind(error),
            Err(_) => {}
        }
    }
    Err(Error::EventLoop(winit::error::EventLoopError::ExitFailure(
        1,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixStream;

    fn pair() -> (Connection, UnixStream) {
        let (client, server) = UnixStream::pair().unwrap();
        (Connection::from_socket(client).unwrap(), server)
    }

    fn validation(detail: &str) -> String {
        format!(
            "wgpu error: Validation Error\n\nCaused by:\n  In Surface::configure\n    {detail}\n\n"
        )
    }

    #[test]
    fn a_dead_display_never_configures_a_surface() {
        let (conn, peer) = pair();
        drop(peer);
        assert!(configure(&conn, || panic!("unexpected configure")).is_err());
    }

    #[test]
    fn loss_during_the_driver_query_ends_the_session() {
        for detail in [
            "Invalid surface",
            "Surface does not support the adapter's queue family",
            "Requested format Bgra8Unorm is not in list of supported formats: []",
        ] {
            let (conn, peer) = pair();
            let result = configure(&conn, || {
                drop(peer);
                assert!(display_lost_during_configure(&validation(detail)));
                std::panic::panic_any(validation(detail))
            });
            assert!(matches!(result, Err(Error::EventLoop(_))));
            assert!(!display_lost_during_configure(&validation(detail)));
        }
    }

    #[test]
    fn real_rendering_failures_propagate() {
        for (closed, detail) in [
            (false, "Invalid surface"),
            (
                true,
                "Requested format Bgra8Unorm is not in list of supported formats: [Rgba8Unorm]",
            ),
            (true, "Texture is too large"),
        ] {
            let (conn, peer) = pair();
            let panic = catch_unwind(AssertUnwindSafe(|| {
                configure(&conn, || {
                    // Keep the peer alive through the unwind in the
                    // connected case, as in a real compositor process.
                    if closed {
                        peer.shutdown(std::net::Shutdown::Both).unwrap();
                    }
                    std::panic::panic_any(validation(detail))
                })
            }))
            .unwrap_err();
            assert_eq!(
                panic.downcast_ref::<String>(),
                Some(&validation(detail))
            );
            assert!(!display_lost_during_configure(&validation(detail)));
        }
    }
}
