# Bounded motion and the final drawing size

## Context

[ADR 0019](0019-activity-experience.md) records a mismatch between a
popup viewport and the software drawing buffer. A focused hover popup
can disappear for several frames while the panel replaces its surface.
An isolated COSMIC test reproduced a crash on the first live resize.
The window runtime configured the buffer before processing redraw
messages. A message can rebuild the UI and synchronize a newer viewport
before the renderer presents that same frame.

## Decision

Use fixed-duration monotone curves, sampled by elapsed time. Begin an
interrupted change at its current position and stop requesting frames
after the endpoint. Direct manipulation follows the pointer. Reduced
motion shows the final state immediately. The standalone dock build copies
the same dependency-free timing module alongside its other source files.

In the pinned iced window runtime, configure the drawing buffer for
the final physical viewport after redraw messages settle. Keep hover
previews small. Allow a click inside a focused panel popup to enlarge
the native surface once when it can keep focus and dismissal. Animate
subsequent height changes inside the available area. Use the painted
bottom edge as the animation target. The space reserved below a compact
track differs from the expanded player's padding. Interpolating the full
window height made the card dip before expanding.

Direct opens from the panel still request the native grab. A click inside
the preview uses the panel's existing popup focus. Clicking a regular
app, the COSMIC file desktop or the transparent popup margin dismisses the
card. On a bare compositor with no desktop client, clicking empty space
sends no focus change. Escape and Collapse remain available.

## Alternatives and consequences

Resizing a popup for each frame puts the compositor on the critical path
for every animation. Reserving the largest area on hover can block input
to windows beneath it. Replacing every preview interrupts continuous
interaction. Keep the runtime patch small and retest software and GPU
drawing, outside clicks, keyboard dismissal and file drops on upgrades.
