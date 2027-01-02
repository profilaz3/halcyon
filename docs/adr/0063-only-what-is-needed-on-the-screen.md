# ADR 0063: Only what is needed on the screen

## Context

Settings grew one good idea at a time. A look at all 54 pages showed the same few
causes of clutter everywhere:

- almost every row had a "?" beside its title, up to a dozen on one page;
- the same setting could be changed in several places. The screen edge, size,
  visibility and see-through of the dock were on Dock and panel and again on the
  dock's own page, in another form;
- pages linked to each other in circles: Widgets, Backgrounds, Looks and Wallpaper
  each repeated rows that only led to the others;
- titles carried two or three buttons for variants of one action, and a "⋯" for
  the rest;
- notes explained things the picture or the control already shows.

## Decision

**A setting is changed in one place.** Other pages may show its value or link to
it, but do not repeat its control. What the dock and the panel both have is in the
table on Dock and panel. Their own pages keep only what differs: shape, display,
Islands, floating, magnification and applets.
Looks is the one exception. Its card has the accent, the background and see-through
beside the big picture, because these are what people change on a look they just
picked. Appearance has them too, with the finer settings.

**An explanation waits on the title.** Pointing at a setting's title shows what it
does, and screen readers read it with the title. The "?" is gone. "Show
explanations" on Accessibility puts every explanation under its title, as before.
What the state is, what went wrong and what to do next are never hidden.

**A title has at most one action of its own.** All looks has "Add a look…", which
opens the five ways to make one. Widgets has "Arrange", which opens the desktop
itself: the widgets are dragged, resized and stacked where they are, with the mouse
or the keyboard. The editor in the Settings window has the same widgets as a list
and a small picture. It opens by itself when the desktop cannot take over, and from
Accessibility. Themes has the visual editor, or the unfinished look if there is one.

**A link is on the page above, not on every neighbour.** Rows that only led
sideways are gone. Search still finds every setting and opens it where it is now.

**A button that can do nothing is not there.** "Restore…" on Changes appears once
there is something to restore.

**A card is flat.** Rows are divided by lines, without a second frame around them.

No feature and no stored setting is removed.

## Alternatives

- **A simple and an advanced mode** hides settings behind a choice people have to
  understand first, and doubles what has to be tested.
- **Fold more sections.** The page gets shorter, but the same rows are still there
  twice, and what is inside has to be guessed.
- **Keep the "?" and show it only near the pointer.** It cannot be found with the
  keyboard or by touch, and rows move when it appears.

## Consequences

- Someone used to changing the dock's size on the dock's own page finds it on Dock
  and panel, one step up. Search leads there too.
- On a touch screen a tooltip cannot be opened; "Show explanations" is the way to
  read them.
- A new setting needs a decision about its one place, and its explanation has to be
  worth reading, because it is no longer on the page.
