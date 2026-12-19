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
previews small. Animate height changes inside the available area. Use
the painted bottom edge as the animation target. The space reserved below
a compact track differs from the expanded player's padding. Interpolating
the full window height made the card dip before expanding.

Clicking a regular app, the COSMIC file desktop or the transparent popup
margin dismisses the card. On a bare compositor with no desktop client,
clicking empty space sends no focus change. Escape and Collapse remain
available.

## Native handoff

A renderer can present the new size correctly while the panel's EGL proxy
still submits one frame from its old, smaller buffer. Repeated captures
showed the wallpaper through the entire card during two of twelve opens.
COSMIC takes the applet's input region when creating a popup. Reserving a
large rectangle on hover would intercept clicks below the preview.

Keep the original small popup mapped. On a deliberate interaction inside
it, ask for a child at the same origin with room to navigate. Transfer
keyboard control and reset the pointer state. Focus can arrive before
the compositor configures the child. Keep the preview visible until the
child has submitted its first frame. Then only the child renders the
card. Closing the root also closes the child. A direct open still takes
one surface with the normal grab. Verify repeated opens, outside clicks,
the initial input region and keyboard focus on both panels.

## Alternatives and consequences

Resizing a popup for each frame puts the compositor on the critical path
for every animation. Reserving the largest area on hover can block input
to windows beneath it. Replacing every preview interrupts continuous
interaction. Keep the runtime patch small and retest software and GPU
drawing, outside clicks, keyboard dismissal and file drops on upgrades.
