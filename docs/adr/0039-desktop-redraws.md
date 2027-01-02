# Limiting desktop repaints to the windows that changed

## Context

The window runtime requested a redraw for messages before applying them
and again after rebuilding the views. An ordinary sensor update reached
every card and even the full-size background. View construction, input
handling and buffer submission have different responsibilities.

## Decision

Keep window events, layout changes and widget animation requests
independent. Schedule message-driven repaints once, after applying the
batch. The application can identify which windows a synchronous update
changes. An empty selection means a job started without a visual change.
Combine the requests in that batch only. Fall back to all windows for
an unmarked update or an invalidated interface. Preserve the normal
subscription and view lifetime rules.

Use this only for updates with known visible owners. Leave interactions,
configuration changes, privacy transitions, output changes and uncertain
geometry on the normal path. Check actual submissions, current values
and input on the affected and unaffected windows. The public sharing bar
owns its timer. Starting or ending sharing always repaints every surface.

A running focus timer and a playing song wake the widgets every second.
Such a wake names the cards whose time moved on: the clock when it
ticked, Focus while its round runs, Music while it shows the position. A
network reading names the Network card, a disk reading the Storage card.
Once a minute the cards that list meetings are named, as long as they keep
their size: a row more or less can move the cards around them. One batch
can name several windows. A wake on which a fetch, an automatic switch or a scene change is
due, or on which a round ends, still repaints every window.

Glass behind the cards is a surface of its own. It is painted again when a
card it lies behind changed its place, size or look, not because a card
shows a new time or reading.

When a stack covers System Monitor or a sharing mask hides it, suspend
unused sampling until its next visible frame. Keep collecting readings
for enabled history graphs, and keep both readings and service status
current in a visible detail view. Keep the original deadlines so an
overdue sample starts immediately when demand returns.

## Alternatives and consequences

Slower polling makes measurements stale. A time-based throttle can drop
a real redraw, including one that hides private data. Limiting a known
update lets an unrelated widget request its own frame at any time. Review
the owner list when another view starts using the same data. Remove this
patch if the toolkit provides equivalent update invalidation.
