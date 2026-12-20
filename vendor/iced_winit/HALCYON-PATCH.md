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

On native Wayland layer surfaces, clear the window's cached pointer
position when SCTK sends Leave. Ordinary winit windows already do this.
Verify by moving directly from a widget action to the wallpaper. Its
highlight and tooltip should disappear without a second pointer move.
See [ADR 0035](../../docs/adr/0035-widget-presentation.md).

For regular windows and layer surfaces, record the cursor at each mouse
button event. A motion or leave in the same frame must not move a click
or release to its new position. Check a Quick Launch reorder followed
immediately by a move away, a drag released outside, and Undo.

On shutdown, the Wayland backend stops and joins its dispatch worker
before releasing winit’s owned display handle. All borrowed connections
and queues must finish while the display is still alive. Dispatch also
returns on a broken display connection, which can fail before calloop
polls its shutdown channel. Check repeated Settings opens, resizes and
closes with animations enabled, including closing during the first few
frames. Terminate a nested compositor with Settings and the desktop
open and check that both exit without a repeated flush error.

Remove this patch once a pinned toolkit update passes the isolated
[setup walkthrough](../../scripts/native/setup-accessibility.py) and an
Orca check of focus, actions, scrolling and idle behavior. Retain the
separate image atlas patch until it has landed upstream too.
