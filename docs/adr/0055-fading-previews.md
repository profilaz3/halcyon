# Desktop pictures fade into each other

## Context

Pages of Settings already move in and out ([ADR 0034](0034-bounded-motion.md)),
but the sections of the Settings page did not, and the picture of the desktop
jumped from one wallpaper to the next while pointing at looks or picking a
wallpaper.

## Decision

One widget, `crossfade`, draws the wallpaper of every preview. A new picture
fades in over the old one in 180 ms. A change midway adds the next picture on
top, so the mix on screen never jumps. A picture that is fully covered is let
go, and no frames are asked for once the last one has settled.

Only the wallpaper fades. Text, widgets and controls change at once, so a
choice is readable immediately and takes no input twice. The sections of
Settings move like pages.

The clock of a move or fade starts with the frame after its first one
(`paced`). Opening a page for the first time can take longer than a frame, and
a clock that starts with the click would spend the movement on that wait and
show a jump.

One question, `Settings::moves()`, decides whether anything is animated: the
switch in Interface, the desktop's animation setting and reduced motion.

## Alternatives

Fading whole pages needs every widget drawn into a layer with its own opacity,
which the renderer does not offer, or a copy of the old page's pixels, which
would show controls that no longer work.

Fading the widgets in the picture as well would draw two sets of cards for
each change and blur the difference the person is looking for.

## Consequences

For up to 180 ms a preview holds two or more decoded pictures. A preview that
draws a wallpaper should use this widget rather than the plain image.
A wrapper around it that comes and goes drops what it is fading from, so a
preview keeps the same wrappers whether or not it can be clicked, and every
wrapper passes frames on.
