# Keep rendering and the Wayland session in step

## Context

During output changes the display worker can still be dispatching an
event while a different thread retires its layer. In an isolated Sway
session the dispatcher crashed cloning data for that layer. The system
backend in wayland-backend 0.3.16 fixed access to these objects.

The GPU can also be waiting for a reply from the compositor inside
surface configuration when the session ends. The pinned iced backend
keeps its device private. It reports no result from this call. The recorded
failures report an invalid surface, no supported formats or an unsupported
queue family.
A socket check before the call cannot detect a disconnect during it.

After a second display returned, closing a private software-rendered
session exposed another lifetime issue. The dispatch thread was the last
owner of the connection that created the layers. When it exited, Wayland
freed its proxies while the UI was still drawing a queued frame. Holding
the underlying display open did not keep those proxies alive.

Rapidly disabling and restoring an output can deliver a surface event
that names an output owned by another event queue. Independent backends
for one display have independent object locks. Keeping the display
alive alone cannot synchronize their lifetimes.

## Decision

Require the corrected Wayland backend. Lay out a window before allocating
its rendering buffers and reconfigure them only when the physical size
changes or the backend asks. Never queue another resize on a dead socket.
Use the connection from the active winit dispatcher for the UI and the
layer worker. This gives both queues one owner and synchronization for
proxies. Keep a connection on the UI thread through window teardown and
worker shutdown. Winit reads the socket and wakes the layer queue when
messages arrive. Ignore requests for outputs removed in transit and use
one layer retirement path on both unplug and explicit close.

The clipboard also owns a Wayland queue. Keep it bound to the display
while the application is running. Closing the first widget can happen
during every layout change. That should unregister the widget as a drop
target without restarting the clipboard worker or its output tracking.

Keep the subscription to display and geometry events alive across
window replacements. Input routing can change with the window IDs,
but canceling the display listener also drops a reconnect already in
its queue. Match measurements to their window IDs on delivery.

Treat a loss during graphics setup as a failed display connection only
when the active thread is inside that call, the specific wgpu diagnostic
matches and a non-consuming socket check confirms the disconnect. Report
the disconnect and return an event loop error to the service manager.
Do not reuse the failed renderer. The application panic hook and runtime
use the same test. Other failures still go through normal crash handling.

## Alternatives and consequences

Waiting a fixed time on logout cannot make a blocking call safe. A global
exception for graphics errors would hide genuine driver failures. Prefer a
fallible configuration API or a device error scope once the pinned
renderer exposes one. Recheck the diagnostic on toolkit updates. A changed
message will follow ordinary panic handling until verified.

Test with mixed scales, repeated removal and restoration, ordinary window
close and compositor loss while maximizing or leaving screen sharing.
Use a disposable display session and compare the saved layout before and
after. A normal close should still succeed.
