# 0021. Desktop widget stacks

## Context

Arrange saves a widget's placement separately from its preferences. People
want to share a small area of the desktop and later separate the widgets,
including after restarting Halcyon or changing displays.

## Decision

Store an optional `widget_stacks` list in the existing desktop configuration.
Each stack has ordered `members` using the existing singleton widget keys,
a manual `selected` member, a normalized `position`, a logical pixel `size`
and an optional `follow_music` flag that defaults to false. Each widget can
belong to one stack. Arrange edits the list with the existing guarded layout
transaction and Undo history. The stack has its own geometry so joining,
moving, resizing and separating leave individual preferences intact.

Place a single slot for members visible on the same output. Keep the usual
widget surface and controls for the visible member. A lone member uses its
own placement. A playback start may temporarily show Music. A manual page
change ends that override, and playback updates never change the saved page.

## Alternatives

Reusing a widget's size and position loses its previous placement. Turning
other pages off also stops their data providers. Keeping all pages open
behind the front card risks invisible input targets.

## Consequences

Existing desktops have no stacks. Removing one restores separate widgets
with the usual collision and display fitting rules. Moving a member to a
different output or hiding it can suspend sharing without deleting the
saved group.
