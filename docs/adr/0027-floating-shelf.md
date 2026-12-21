# 0027. Drag from a floating Shelf

## Context

COSMIC hosts the Activity Island behind the panel's Wayland proxy. A file
drag started by the applet can be cancelled when it crosses into an application.
Copy and paste works, but requires the destination to support pasting files.

## Decision

A user pressing **Float Shelf** sends `open_shelf` and the panel output name
on version 7 of the private island connection. Halcyon's desktop process opens
a single compact layer on that display. It reads and watches the existing
session Shelf while open. Only an explicit drag offers a reference to a drop
target, with copy as the only action. No paths cross the island connection.
Offer a single group drag only for a list containing exclusively local files
and folders. During a drag the layer takes keyboard focus for Escape and
returns to on-demand focus at drop or cancellation.

## Alternatives

Replacing the user's panel would affect unrelated applets. A second store
would need conflict handling and could retain items past sign-out.

## Consequences

The shelf can stay above Files while the user changes folders. Closing the
layer leaves the list intact. Locking, sleep, disabling Shelf or losing its
display dismisses the layer. The installed applet and desktop upgrade together.
