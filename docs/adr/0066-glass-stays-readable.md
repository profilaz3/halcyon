# ADR 0066: Glass stays readable without its lens

## Context

A card of widget glass is two things. The widget's window paints the text and a
thin fill, about 10 % for clear glass. A window below it, one for each display,
paints the lens: the bent and blurred wallpaper that carries the text.

Without the lens the text lay on the bare wallpaper. This happened whenever the
lens window was gone:

- on battery, on the lock screen and until the session service answered, because
  glass paused together with the weather effects
- while the wallpaper was still loading, after the start and after sleep
- always on a computer that draws windows by software, which leaves a shader out
  without an error

Inside a clear card there was a second fault. Boxes, bar tracks and the selected
day mixed their color with the card's color as if the card were solid, and came
out nearly black. The text on the selected day took the thin fill as its color
and could not be read.

## Decision

- The card uses the thin fill only while the lens is drawn behind it. Otherwise it
  keeps the full fill of its look. The desktop knows this after every change and
  hands it to the cards as `Config::lens_missing`, which is never saved.
- Only sleep stops a lens. It draws one frame and rests, so a pause saves no
  power. Sleep stays, because some graphics drivers lose pictures during it.
- **Pause on battery** belongs to weather effects. Widget glass no longer shows
  the switch or a reason for a pause.
- The lens window reports that it is drawn by software. The desktop then removes
  the effect windows and makes none until the next start.
- A tint on a see-through card is a layer of ink, and the card stays see-through.
  Code that needs one solid color uses `widget_style::blend`.

## Alternatives

- **A thicker fill for all glass.** It would be readable without the lens and
  would no longer look like glass with it.
- **Keep the pause on battery and only change the fill.** The cards would change
  their look every time the charger is pulled, without saving anything.
- **Ask for a graphics card at the start.** The window system chooses the way of
  drawing for itself, and may fall back later. The window knows the answer.

## Consequences

- A card changes from its full fill to glass when the wallpaper has been read. The
  place and size of the card stay the same.
- A private finish on one widget keeps its lens while a weather effect is paused.
- A glass look needs a full fill that is readable by itself, since this is what a
  computer without a graphics card shows all the time.
