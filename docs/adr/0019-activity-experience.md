# Activity Island geometry and live work

## Context

The panel owns a compact slot. A popup can outgrow its display, steal a
click while resizing, or lose the pointer between the slot and the card.
One task may also appear as both a launcher update and a notification.

## Decision

Keep the slot fixed during an interaction. Size the card in logical pixels
on the panel's output, using the space its contents need. Lay out controls
at their destination and animate the visible bounds separately. Keep the
Wayland grab for deliberate opens so outside clicks can dismiss them.
A peek reserves its own height. A deliberate open can navigate and gets
one fixed native surface up to the notification list or display limit.
The visible card animates within that surface. Rapid in-place Wayland
resizes can give tiny-skia a viewport larger than its pending buffer.

Track work in bounded, process-local state. Use existing notification,
launcher and Downloads events. Keep independently identifiable work
separate and combine matching observations for presentation. Preserve
source actions and apply privacy rules before displaying them. Only
explicit evidence can turn running work into a failure. For a progress
notification, use the freedesktop [transfer categories](https://specifications.freedesktop.org/notification-spec/latest/categories.html)
from the same owner and notification ID. A confirmed rename or 100%
also completes work. Never infer a result from the notification text.

A matching desktop entry and consistent progress can identify a launcher
aggregate for a more specific notification or browser file. Keep individual
jobs distinct. Bind controls to a single run even when an application
reuses an ID. Keep names private when session privacy is unknown.

## Alternatives

Recreating the popup for every resize loses focus. Polling processes
would reveal unrelated work. A new submission API would require changes
to applications that already report their progress.

## Consequences

No new settings, public protocol or activity history. Work without a
reliable source remains invisible. A cancelled or missing signal alone
cannot establish why a task ended.
