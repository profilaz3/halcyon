# Editing the widgets in a setup preview

## Context

Matching a theme previews an optional arrangement over the user's own
widget choices. Turning it off restores those choices. Editing the visible
widgets should start from the picture, including its positions and sizes.

## Decision

Keep the reversible match until the first widget edit. Copy the pictured
selection into the setup draft on that edit. An optional `placement_theme`
records which built-in layout supplied the positions, even if the user
later changes colors. Accept only a known arrangement in an edited draft.
Existing saved drafts omit this field.

Recompute the remaining slots for each display using the same work area
as the original layout. Fit additions in free space. An explicit reorder
supersedes the slots on that display. Preview and Apply share the plan.
The desktop receives ordinary widget settings in the existing transaction.
No setup metadata or sample content goes into the applied profile.

## Alternatives

Saving raw coordinates would tie the draft to the monitor where it started.
Rebuilding every position after each edit would move widgets the user
already liked. Keeping the source arrangement avoids both problems.

## Consequences

This avoids saving pixel coordinates tied to one monitor. A single undo
snapshot stays in memory during editing. The existing desktop undo still
owns the complete change after Apply. The optional dock and panel editor
continues to accept the saved `bars` step from earlier versions.
