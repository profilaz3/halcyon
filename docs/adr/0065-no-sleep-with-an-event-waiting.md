# ADR 0065: A window does not sleep with an event waiting

## Context

Settings sometimes froze during the setup. The picture stood still until the
pointer moved, and then went on as if nothing had happened.

A window shares its connection to the compositor with the graphics driver, which
waits for its own answers on another thread. Whichever thread reads the socket
puts every event into the queue it belongs to. A thread that wants to sleep
announces that it will read, and then waits for the socket.

The window emptied its queue, announced the read and slept. When the graphics
thread read the socket between the first two steps, the window's event was already
in its queue and the socket was empty. The window slept on. If that event was the
compositor's "you may draw now", nothing else was due and the window stood still.

The Wayland library says that announcing a read fails while events are waiting.
It only asked the connection, and the connection does not know the queues of the
library.

In eight pairs of setup runs, side by side, one run without the change froze and
none with it. In three of the eight runs with it the library found an event left
behind just before the sleep.

## Decision

`vendor/wayland-client` is a copy of the locked source in which
`EventQueue::prepare_read` keeps that promise. It announces the read first, waits
for another thread that is handing out events, and then looks into the queue.
With an event there it takes the announcement back and returns nothing. The event
loop then handles the event at once, as it already does for that answer.

The order matters: after the announcement no other thread can read the socket, so
nothing can slip in between the look and the sleep.

## Alternatives

- **Wake the window regularly.** It would hide the freeze behind a short pause and
  cost power all day.
- **Draw on the thread of the window only.** The graphics driver reads the socket
  by itself; Halcyon cannot choose the thread.
- **Look into the queue in the event loop.** The queue is private to the library,
  and every other user of the loop would keep the fault.
- **Wait for the library to change.** The change does not depend on Halcyon and can
  go upstream. Until then the setup can freeze.

## Consequences

- The same applies to every window of Halcyon: the widgets, the Islands and
  Arrange on the desktop, where a key once took effect only when the pointer moved.
- One more library copy has to be updated together with libcosmic.
  `HALCYON-PATCH.md` says what was changed and when to drop it.
- CI runs the test in `src/wayland_queue_tests.rs`. It fails with the published
  library.
