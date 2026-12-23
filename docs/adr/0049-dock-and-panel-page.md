# Dock and panel on one page

## Context

The dock and the panel each had a page. The picture on it showed one bar, or
both only when they shared an edge, and scrolled away with the settings.
Matching the two meant going back and forth.

## Decision

Add the page `dock-and-panel`. A picture of both bars stays at the top, and
one table below has a column for each: Islands, visibility, screen edge, size,
see-through and applets. It fits the smallest window without scrolling. Every
change applies at once, with Undo in the title.

What only one bar needs stays on the Dock and Panel pages, which now lead back
here and keep the same picture in view. Their addresses, `desktop-dock` and
`desktop-panel`, still work.

An edit from the table names its bar (`desktop::Message::On`), so one that
waits for another save still reaches the right one. Nothing new is stored: the
page writes the same COSMIC panel keys through the same `Apply`.

## Alternatives

One long page with every option of both bars would scroll and hide the common
ones. A switch between dock and panel over one table would hide half of what
is being compared.

## Consequences

The Desktop menu has one entry in place of two. The picture has one height for
every size, shape and edge, so a change never moves the control that made it.
Changes and Undo call a bar's opacity "See-through", as its slider does;
stored history keeps its old names.
