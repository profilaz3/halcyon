# Halcyon's iced window runtime patch

This is the MIT-licensed `winit/` directory and `LICENSE` from the
[locked iced revision](https://github.com/profilaz3/iced/tree/22c073b9e305d1d4738fd21547763cfcdf852b74/winit).
The manifest expands the workspace metadata, lints and dependency pins.
The two root Cargo patches keep iced and libcosmic on the same runtime.
Commit `0050a690c` contains the baseline before source edits.

The change in `src/a11y.rs`, `src/lib.rs`, `src/window.rs` and
`src/conversion.rs` connects the existing AccessKit adapter to the actual
window. See [ADR 0026](../../docs/adr/0026-window-accessibility.md).

- Keep the adapter with the window so closing a layer also drops its tree.
- Queue window creation, accessibility events and exit in order. Closing
  the last window from an AT-SPI action can finish the application.
  Reentering its event loop used to poll the completed future and panic.
- On activation, request a frame. Only an active adapter walks the layout.
  Give each named control a stable identity across refreshes. Include
  the current focus, display scale and nested scroll translations.
- Resolve actions against the current tree, check for a matching focus
  target and use its normal keyboard action. The locked COSMIC button
  consumes a broadcast click without checking the requested node ID.
  Let subscriptions reveal the target after the action.

The redraw path in `src/lib.rs` also configures the buffer after the
last UI rebuild of a frame. A Wayland size change during redraw could
otherwise present the new viewport into the old allocation. See
[ADR 0034](../../docs/adr/0034-bounded-motion.md). Check an in-frame
resize with tiny-skia and wgpu when updating iced. The Island now keeps
the small preview mapped while its expanded popup receives a frame.

Request a message-driven frame after updating the views. A second request
before the update can race the Wayland worker. The opt-in redraw hint in
`src/redraw.rs` only narrows that automatic repaint within a synchronous
update to the windows it names, one or several. Unmarked messages and
invalidated interfaces repaint every window.
Keep independent input, animation and compositor redraws intact. See
[ADR 0039](../../docs/adr/0039-desktop-redraws.md). Verify the number of
Wayland buffer submissions on a desktop with multiple cards, including
the right column, a stack, the sharing bar and a running wallpaper.

On native Wayland layer surfaces, clear the window's cached pointer
position when SCTK sends Leave. Ordinary winit windows already do this.
Verify by moving directly from a widget action to the wallpaper. Its
highlight and tooltip should disappear without a second pointer move.
See [ADR 0035](../../docs/adr/0035-widget-presentation.md).

For regular windows and layer surfaces, record the cursor at each mouse
button event. A motion or leave in the same frame must not move a click
or release to its new position. Check a Quick Launch reorder followed
immediately by a move away, a drag released outside, and Undo.

Use winit's active Wayland connection for the layer and window queues.
The dispatcher reads from the display. A queue waker signals the layer
thread when it has work, including events delivered as winit reads.
Independent backends on one display did not synchronize the lifetime
of shared output objects. Keep the connection through window teardown,
then stop and join dispatch. Report worker errors to the event loop.

Let early redraws return to winit while waiting for a popup configure
or accessibility adapter. An immediate retry can starve the display reader
and freeze the whole applet. The first configure requests a fresh frame.
If a configured window gets its frame before the adapter arrives, resume
it once when the adapter is installed. Waiting for another frame callback
can leave a layer without a first buffer on a static desktop. Test by
repeatedly opening Activity Island, choosing Activities, pressing Escape
and clicking outside. Confirm both the initial popup and an expanded
popup render when the first frame callback precedes the configure.

Use the owned display handle for the Wayland clipboard. A layout change
can replace every widget. Unregister each old drop target and leave the
clipboard running. The worker must outlive the windows it serves. Reuse
the original Wayland surface for layer redraws. Ignore work for removed
outputs and retire closed layers, their dependents and their frame state
whether Halcyon or the compositor initiated the close.

Run the [display check](../../scripts/native/display-recovery.py) on
tiny-skia and wgpu after changes. Keep both apps open through rapid
unplug and return. Check that the clipboard binds once. Also verify
that Files can drop into Shelf, copy and paste, and receive a drag back
from Float Shelf. Test an ordinary Settings close during the first few
frames and a display shutdown with both apps open.

Create rendering surfaces on the first ready redraw. Only configure a
swapchain when its physical dimensions change or presentation reports
it as lost or outdated. Layer and popup size queries round up just like
their configure events. A one-pixel probe must stay at a consistent
physical size on a 125% display.

The Wayland worker can dispatch a final event while the main thread
retires a layer. Require the client proxy lifetime corrections in
wayland-backend 0.3.16 or later. Avoid requeuing redraws on a closed
display. If the driver loses its connection during configuration,
report a failed event loop and drop the renderer. See [ADR 0038](../../docs/adr/0038-wayland-surface-lifetime.md)
for the specific driver diagnostics and the tests on disconnect.

Remove this patch once a pinned toolkit update passes the isolated
[setup walkthrough](../../scripts/native/setup-accessibility.py) and an
Orca check of focus, actions, scrolling and idle behavior. Retain the
separate image atlas patch until it has landed upstream too.
