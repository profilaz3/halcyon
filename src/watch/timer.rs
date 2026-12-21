//! Cancellable, one-shot Linux wall-clock alarms for long idle waits.
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::time::Duration;

/// Linux realtime timers become readable after suspend, and CANCEL_ON_SET
/// wakes us on a wall-clock step so the deadline can be recomputed.
/// This never sets the system clock or wakes a suspended computer.
pub(crate) async fn wall_deadline(at: Duration) -> io::Result<()> {
    let at = at.max(Duration::from_nanos(1));
    let seconds = libc::time_t::try_from(at.as_secs()).map_err(|_| io::ErrorKind::InvalidInput)?;
    // SAFETY: timerfd_create takes only the clock ID and flags.
    let raw = unsafe {
        libc::timerfd_create(libc::CLOCK_REALTIME, libc::TFD_NONBLOCK | libc::TFD_CLOEXEC)
    };
    if raw < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the non-negative descriptor is newly allocated and owned here.
    let fd = unsafe { OwnedFd::from_raw_fd(raw) };
    let spec = libc::itimerspec {
        it_interval: libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        },
        // Zero would disarm the timer; a past positive deadline fires at once.
        it_value: libc::timespec {
            tv_sec: seconds,
            tv_nsec: at.subsec_nanos().into(),
        },
    };
    // SAFETY: spec lives for this call. No old value is requested.
    let result = unsafe {
        libc::timerfd_settime(
            fd.as_raw_fd(),
            libc::TFD_TIMER_ABSTIME | libc::TFD_TIMER_CANCEL_ON_SET,
            &spec,
            std::ptr::null_mut(),
        )
    };
    if result < 0 {
        return Err(io::Error::last_os_error());
    }
    let timer = tokio::io::unix::AsyncFd::new(fd)?;
    loop {
        let mut readable = timer.readable().await?;
        match readable.try_io(|timer| {
            let mut expirations = 0u64;
            // SAFETY: a timerfd writes one u64 to this aligned local.
            let result = unsafe {
                libc::read(
                    timer.get_ref().as_raw_fd(),
                    (&mut expirations as *mut u64).cast(),
                    std::mem::size_of::<u64>(),
                )
            };
            if result >= 0 {
                return Ok(());
            }
            let error = io::Error::last_os_error();
            if error.raw_os_error() == Some(libc::ECANCELED) {
                Ok(())
            } else {
                Err(error)
            }
        }) {
            Ok(result) => return result,
            Err(_) => continue,
        }
    }
}
