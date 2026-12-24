# One title row on every page

## Context

The redrawn pages (ADR 0048 to 0054) have their title beside Back, with the
page's own actions and Undo at the right. The other pages still had a large
title below Back, a sentence under it and Undo in a bar at the bottom, so the
same thing was in a different place depending on the page.

## Decision

Every page uses the same row: Back, the title, Undo, then the page's own
actions. It stays while the page scrolls. `Settings::page_title` is the one
place that says which title and actions a page has, including states that take
over a page, such as comparing styles or reviewing a look.

A sentence under a title is gone where the controls already say it. Where it
says something they cannot, it is one quiet line at the top of the page.

Undo is only in this row, and stays pressable while a change is being saved: it
waits its turn and refuses if that change made it stale. The bar at the bottom
appears for errors, a running change, an unfinished layout and questions about
Undo, and no longer for "Saved".

## Alternatives

Keeping the large titles on long pages. They take a tenth of a small window and
scroll away with Undo's context.

Keeping "Saved · …" at the bottom. The control and the picture show the new
state, and Undo appearing beside the title says that it can be taken back.

## Consequences

A new page gets its title from its name without extra code. Actions in the row
use the quiet title style and look dimmed while they cannot be used, so at most
one page action should stand out in the page itself.
