// SPDX-License-Identifier: GPL-3.0-only
//! The compositor writes a full-resolution buffer for a requested window.
//! Keep only one such buffer in flight, including while paging rapidly.
use super::*;
use std::sync::mpsc::{self, SyncSender, TrySendError};

struct Page {
    epoch: Weak<()>,
    windows: Vec<ExtForeignToplevelHandleV1>,
}

pub(super) struct Worker {
    pending: Arc<Mutex<Option<Page>>>,
    wake: SyncSender<()>,
}

impl Worker {
    fn start(app: &AppData) -> std::io::Result<Self> {
        let capture = CaptureData {
            qh: app.queue_handle.clone(),
            conn: app.conn.clone(),
            wl_shm: app.shm_state.wl_shm().clone(),
            capturer: app.screencopy_state.capturer().clone(),
        };
        let tx = app.tx.clone();
        let pending = Arc::new(Mutex::new(None));
        let next = Arc::clone(&pending);
        let (wake, ready) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("dock-previews".into())
            .spawn(move || {
                while ready.recv().is_ok() {
                    // Release the lock before talking to the compositor.
                    let page = next.lock().unwrap().take();
                    if let Some(Page { epoch, windows }) = page {
                        for window in windows {
                            if epoch.strong_count() == 0 {
                                break;
                            }
                            let frame = capture.preview(&window, &epoch);
                            if epoch.strong_count() == 0
                                || tx
                                    .unbounded_send(WaylandUpdate::Image(
                                        epoch.clone(),
                                        window,
                                        frame,
                                    ))
                                    .is_err()
                            {
                                break;
                            }
                        }
                    }
                }
            })?;
        Ok(Self { pending, wake })
    }

    // Only the most recent page is useful. Never block Wayland dispatch on a
    // busy worker, since it relies on that same loop to deliver its frame.
    fn schedule(&self, page: Page) -> Option<Page> {
        *self.pending.lock().unwrap() = Some(page);
        match self.wake.try_send(()) {
            Ok(()) | Err(TrySendError::Full(())) => None,
            Err(TrySendError::Disconnected(())) => self.pending.lock().unwrap().take(),
        }
    }
}

impl AppData {
    pub(super) fn send_images(
        &mut self,
        epoch: Weak<()>,
        windows: Vec<ExtForeignToplevelHandleV1>,
    ) {
        if epoch.strong_count() == 0 || windows.is_empty() {
            return;
        }
        if self.previews.is_none() {
            self.previews = Worker::start(self).ok();
        }
        let page = Page { epoch, windows };
        let unavailable = match &self.previews {
            Some(worker) => worker.schedule(page),
            None => Some(page),
        };
        if let Some(page) = unavailable {
            self.previews = None;
            for window in page.windows {
                let _ =
                    self.tx
                        .unbounded_send(WaylandUpdate::Image(page.epoch.clone(), window, None));
            }
        }
    }
}

pub(super) fn format(formats: &[wl_shm::Format]) -> Option<wl_shm::Format> {
    use wl_shm::Format::*;
    [Abgr8888, Argb8888, Xbgr8888, Xrgb8888]
        .into_iter()
        .find(|f| formats.contains(f))
}

pub(super) fn buffer_length(width: u32, height: u32) -> Option<u32> {
    let bytes = width.checked_mul(height)?.checked_mul(4)?;
    (1..=128 * 1024 * 1024).contains(&bytes).then_some(bytes)
}

impl CaptureData {
    fn preview(
        &self,
        window: &ExtForeignToplevelHandleV1,
        epoch: &Weak<()>,
    ) -> Option<WaylandImage> {
        let fd = rustix::fs::memfd_create(c"app-list-screencopy", rustix::fs::MemfdFlags::CLOEXEC)
            .ok()?;
        let source = self.capture_source_shm_fd(window, fd)?;
        if epoch.strong_count() == 0 {
            return None;
        }
        // The ready event means the compositor is done writing. Retain the
        // private mapping only until the small RGBA thumbnail has been made.
        let pixels = unsafe { memmap2::Mmap::map(&source.fd).ok()? };
        let img = image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(
            source.width,
            source.height,
            pixels,
        )?;
        let (w, h) = thumbnail_size(source.width, source.height);
        let mut small = if (w, h) == img.dimensions() {
            image::RgbaImage::from_raw(w, h, img.as_raw().to_vec())?
        } else {
            image::imageops::thumbnail(&img, w, h)
        };
        rgba(&mut small, source.format);
        Some(WaylandImage::new(small))
    }
}

fn thumbnail_size(width: u32, height: u32) -> (u32, u32) {
    let ratio = (width.max(height) as f32 / 384.).max(1.);
    let scale = |dimension| ((dimension as f32 / ratio).round() as u32).max(1);
    (scale(width), scale(height))
}

fn rgba(image: &mut image::RgbaImage, format: wl_shm::Format) {
    use wl_shm::Format::*;
    // The source's native little-endian words become RGBA bytes in iced.
    let swap = matches!(format, Argb8888 | Xrgb8888);
    let opaque = matches!(format, Xbgr8888 | Xrgb8888);
    if swap || opaque {
        for pixel in image.pixels_mut() {
            if swap {
                pixel.0.swap(0, 2);
            }
            if opaque {
                pixel.0[3] = 255;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn odd_aspects_keep_nonzero_dimensions_and_large_buffers_are_rejected() {
        assert_eq!(thumbnail_size(100, 80), (100, 80));
        assert_eq!(thumbnail_size(3840, 2160), (384, 216));
        assert_eq!(thumbnail_size(1, 8192), (1, 384));
        assert_eq!(buffer_length(3840, 2160), Some(33_177_600));
        assert_eq!(buffer_length(0, 128), None);
        assert_eq!(buffer_length(u32::MAX, 2), None);
        assert_eq!(buffer_length(8192, 8192), None);
    }

    #[test]
    fn use_advertised_four_channel_formats_and_respect_opaque_alpha() {
        use wl_shm::Format::*;
        assert_eq!(format(&[]), None);
        assert_eq!(format(&[Rgb565]), None);
        assert_eq!(format(&[Xrgb8888, Abgr8888]), Some(Abgr8888));
        for (format, expected) in [
            (Abgr8888, [11, 22, 33, 44]),
            (Argb8888, [33, 22, 11, 44]),
            (Xbgr8888, [11, 22, 33, 255]),
            (Xrgb8888, [33, 22, 11, 255]),
        ] {
            let mut img = image::RgbaImage::from_raw(1, 1, vec![11, 22, 33, 44]).unwrap();
            rgba(&mut img, format);
            assert_eq!(img.get_pixel(0, 0).0, expected);
        }
    }

    #[test]
    fn a_busy_worker_only_keeps_the_latest_selection() {
        let (wake, ready) = mpsc::sync_channel(1);
        let worker = Worker {
            pending: Arc::default(),
            wake,
        };
        let owners: Vec<_> = (0..100).map(|_| Arc::new(())).collect();
        for owner in &owners {
            assert!(
                worker
                    .schedule(Page {
                        epoch: Arc::downgrade(owner),
                        windows: vec![],
                    })
                    .is_none()
            );
        }
        assert!(ready.try_recv().is_ok());
        assert!(ready.try_recv().is_err());
        let page = worker.pending.lock().unwrap().take().unwrap();
        assert!(page.epoch.ptr_eq(&Arc::downgrade(owners.last().unwrap())));
        assert_eq!(Arc::weak_count(&owners[0]), 0);
        drop(ready);
        assert!(worker.schedule(page).is_some());
    }
}
