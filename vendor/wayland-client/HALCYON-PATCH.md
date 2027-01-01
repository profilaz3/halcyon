# Halcyon's wayland-client 0.31.14 patch

This is the published `wayland-client` 0.31.14 source. The root manifest selects
it through `[patch.crates-io]`.

- Upstream: <https://github.com/smithay/wayland-rs>, revision
  `a3d7927d87799b2955bf491b51c7c2a3a82da661`.
- Published crate SHA-256: `645c7c96bb74690c3189b5c9cb4ca1627062bb23693a4fad9d8c3de958260144`.
- License: MIT, file kept.
- Copied: `src/`, `build.rs`, `wayland.xml`, `README.md` and `Cargo.toml` without
  its examples and their dependencies.

The one source change is in `src/event_queue.rs`. `EventQueue::prepare_read`
promises to return `None` while the queue still holds events, but it only asked
the connection, which knows nothing about the queues. Another thread can read the
socket just before, and put an event into this queue. The caller then slept with
its event unread until something else arrived. `prepare_read` now looks into the
queue after it announced the read, and `blocking_dispatch` uses it. See
[ADR 0065](../../docs/adr/0065-no-sleep-with-an-event-waiting.md). Drop this copy
once a release of wayland-client does the same.
