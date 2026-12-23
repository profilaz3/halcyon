# Every widget on one page

## Context

Widgets showed large previews in rows, a search field and a filter between the
ones on the desktop and all of them. Most widgets were below the fold or
behind the filter, and the settings they share came after the last row. People
didn't find what they couldn't see.

## Decision

The page is a grid of all 24 widgets with a pane beside it. The grid picks the
number of columns that gives the largest pictures and still fits, so nothing
scrolls from the smallest window up. The order is fixed: adding or removing a
widget never moves another.

A tile shows its widget in the pane; the badge on it adds or removes the widget
at once, with Undo in the title. The badge turns into a warning when the widget
is on and can't show yet. The pane has the widget's switch, what it is waiting
for, and the way to its own page. With nothing picked, it has the layout now
and what every widget shares.

The page's search and filter are gone, with their search entries. The sidebar
search still finds a widget by name or purpose and opens its page.

The title of Looks, Widgets, and Dock and panel sits beside Back and stays in
view.

## Alternatives

Keeping the filter would hide widgets again. Opening a widget's page from its
tile would lose the grid for a look at one widget. A tab for the shared
settings would put them behind a click.

## Consequences

Opening a widget's page from here takes two clicks instead of one. A widget
added later needs no layout work until the grid passes 30 tiles, six columns
of five rows. Which widget is shown isn't stored: it lasts as long as the
window.
