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

Place a single slot for members visible on the same output. Keep the
first available member’s native window and render the selected page in it.
The page owns its controls, keyboard actions and context menu. A lone member
uses its own placement. A playback start may temporarily show Music. A manual page
change ends that override, and playback updates never change the saved page.

The page uses the entire saved slot. Inset markers share the right padding
and supply the only extra input area on click-through pages. The active
widget receives input first. Unhandled swipes and scrolls can change pages.
While a new page settles, draw only that page so sensitive content from
the previous one disappears as soon as the selection changes.

## Alternatives

Reusing a widget's size and position loses its previous placement. Turning
other pages off also stops their data providers. Keeping all pages open
behind the front card risks invisible input targets. Switching windows
on each step lost keyboard focus and left a blank frame in COSMIC.

## Consequences

Existing desktops have no stacks. Removing one restores separate widgets
with the usual collision and display fitting rules. Moving a member to a
different output or hiding it can suspend sharing without deleting the
saved group.

Settings and desktop Arrange edit the same stack list. A canvas draft carries
the original and edited groups alongside the ordinary layout maps. Old drafts
without groups are still readable. Stack-only changes leave the separate
positions and sizes alone. Validate saved groups on restore and reject stale
changes when a different editor has already moved the stack.
