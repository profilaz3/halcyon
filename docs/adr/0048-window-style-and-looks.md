# A window style, and looks that apply when chosen

## Context

Settings opened on a page with a wide picture, a card of links and a few
looks. The controls that change a look lived elsewhere, the page scrolled on
small windows, and a look needed a second step before anything changed. The
window also looked like neither COSMIC nor a design of its own.

## Decision

Settings opens on **Looks**: a small live desktop, the accent, finish,
see-through and tint beside it, and every look, widget style or layout below.
It fits the smallest window without scrolling.

Pointing at a look shows it in the picture and writes nothing. Choosing one
applies it through the existing `Apply`, with its history and safety checks,
and the title offers Undo. A look the checks hold back opens for review.

Add the config key `window_style`, either `cosmic` or `softer`, `softer` when
missing. It sets the color and corners inside Halcyon's own windows and
nothing else: pages, words, order and spacing are the same in both. Softer is built
from COSMIC's current theme, so light, dark and the accent still come from
COSMIC, and it is built again when COSMIC changes. In high contrast it keeps
COSMIC's theme as it is. COSMIC cuts and outlines the window itself, so its
outer corners match every other window. A look never sets the window style.

## Alternatives

Copying COSMIC alone would leave the pages about looks as plain as a list of
toggles. A fixed theme of our own would stop following the desktop. A third,
playful style was drawn and dropped. Keeping a review step for every look
protects little that Undo does not.

## Consequences

Settings opens in Softer after an update; COSMIC is one choice away under App
settings › Interface. Every page must hold up in both styles, light and dark.
The hold-to-compare button is gone, since pointing and Undo do its work.
