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
