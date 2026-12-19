# Adaptive widget glass

## Context

A single wallpaper accent misses the difference between a bright sky and
a dark foreground. Halcyon already renders the wallpaper for each output
and knows the visible rectangle of each pane.

## Decision

Offer two opt-in finishes in the existing glass preferences. Smoked Glass
tones down busy backgrounds. Frosted Silk diffuses them and softens the
surface. Keep classic optics and existing saved finish links intact.
Individual choices continue to take precedence.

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

## Retiring Liquid Glass

The curved highlight gave small cards a wide, muddy rim on warm pictures.
Remove the finish from the pickers and the shader. Read the old
`liquid_glass` value as Smoked Glass, the remaining darker adaptive finish.
This keeps the saved tint, shape, opacity and links without keeping the
old rendering path. Rejecting the value would invalidate whole layouts.
Write the current name on the next finish edit. Leave untouched files alone.
