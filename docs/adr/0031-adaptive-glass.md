# Adaptive widget glass

## Context

A single wallpaper accent misses the difference between a bright sky and
a dark foreground. Halcyon already renders the wallpaper for each output
and knows the visible rectangle of each pane.

## Decision

Add three opt-in finishes to the existing glass preferences. Liquid Glass
carries the local hue into a curved edge. Smoked Glass attenuates busy
backgrounds. Frosted Silk diffuses them and softens the surface. Keep
classic optics and existing saved finish links intact. Individual choices
continue to take precedence.

Measure a bounded set of colors from the wallpaper pixels in the pane's
own output coordinates. Reuse the estimate until the rectangle or picture
changes. Pass the color and local contrast to the existing renderer.
Adapt the amount of backing for light and dark ink, retain user tint,
blur, opacity and radius controls, and interpolate the new finishes during
look changes. Use the same renderer for previews.

## Alternatives and consequences

A desktop screenshot could include private windows. Polling it during
moves would also consume power. A single global sample misses local
detail. The wallpaper itself is sufficient, needs no new permissions and
adds no idle animation. The existing pause and fallback behavior applies
when a wallpaper layer cannot be drawn.
