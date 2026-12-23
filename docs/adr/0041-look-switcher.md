# Switching Looks from the keyboard

## Context

Changing the whole desktop takes a trip to Settings, an edge menu item made
for one Look, or `halcyon --look NAME`, which needs the name. None of them
shows the choices over the current window.

## Decision

Add `looks` as a `halcyon --toggle` target, with the mailbox action
`look-switcher`. It opens one overlay on the display in use, showing the
starter covers followed by saved Looks. Arrow keys browse, Enter applies and
Escape leaves the desktop alone. Browsing writes nothing.

Applying sends the existing `ApplyLook` message, so held settings, failures,
Undo and history behave as they do from the edge menu. The overlay closes
first, which leaves the widget transition visible.

Peek and the switcher are never open together. The switcher closes when the
display is removed, the session locks or screen sharing mode starts. Its
messages are ignored in that mode, since saved names can be private.

## Alternatives

Applying each Look while browsing would rewrite COSMIC settings on every key
press and fill the history. A page in Settings would open a window first.

## Consequences

Starter covers are compiled in and appear at once. Saved Looks are read in a
worker and join the end of the row. One built from a picture on disk shows a
bounded preview, and one without a picture shows its name. Frames are
requested only while the row moves or the overlay fades in.
