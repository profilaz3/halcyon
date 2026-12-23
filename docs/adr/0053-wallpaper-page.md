# Wallpaper keeps its picture in view

## Context

Wallpaper opened with the picture and its options across the window and the
pictures to choose from below them. In a small window one row of pictures was
in view, and the picture was gone as soon as the rest scrolled in, so a choice
could not be seen as it was made. Weather effects had the picture at the other
side, and both pages had a large title under Back.

## Decision

Both pages use the layout of a widget's page (ADR 0052). At the right, always
in view: the wallpaper as this display shows it, then what belongs to it:
picture size or the slideshow's timing, the displays, and the way to Weather
effects with the one that is on. The pictures to choose from scroll at the
left. Weather effects has the picture and its power switch at the right and
the effects at the left.

"Choose picture…" is an action beside the title, as "Save look" is on Looks,
and Undo sits before it. A choice still applies as it is made; a typed color
still waits for Apply.

Tiles are smaller here, at least three in a row beside the picture.

## Alternatives

The mockup had the options beside the picture and the pictures below both, all
in one view. That needs tiles about 60 pixels wide, too small to choose from.
Paging the pictures would hide most of them behind a button.

## Consequences

The pictures still scroll in a small window, with the result next to them.
When the window or the text size leaves too little room for both, the picture
moves above and scrolls with the rest, as on a widget's page.
