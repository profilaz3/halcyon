# A widget's page keeps its picture in view

## Context

Each widget's page had a large picture across the window, with its settings
below. In a small window the picture took more than half the height: one or two
settings were in view, none for Clock and Notes, and the picture was gone as
soon as they scrolled. Music, Markets and three other pages had two-column
layouts of their own, so the same things were in different places.

## Decision

All 24 pages have one layout. At the right, always in view: the widget on the
person's wallpaper, its switch, how it is doing with the button that helps, and
"Move or resize". That is the pane the Widgets page shows, on the same side, so
"Settings" there swaps the grid for the widget's settings and the rest stays.
The settings scroll at the left. The title and Undo sit beside Back.

The picture has the same size for every widget, so the switch never moves. A
card is drawn as large as on the desktop and scaled to fit. Notes, Focus timer,
Music and Quick Launch can be used in the picture, so they keep their real text
size and get less room instead. Clock has a wider picture of the whole screen,
where the clock is dragged and resized.

Weather's layout tiles are small and the picture shows the picked one, so
"Larger previews" is gone. Arranging in this window replaces the page with the
arranging view, as it does from Widgets.

## Alternatives

A picture above the settings that shrinks while scrolling would move the
settings under the pointer. A second scroll area for the pane would give the
window two scrollbars; the pane is part of the page and only drawn in place.

## Consequences

The settings column is 40% narrower. A row whose control doesn't fit beside its
label puts it below, as before in narrow windows. When the window or the text
size leaves too little room for both, the picture moves above the settings and
scrolls with them.
