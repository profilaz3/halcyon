# Visual editing in Look studio

## Context

The existing look planner knows the selected display, wallpaper, panels,
visible widgets, reversible writes and portable look format. Choosing glass
on a generic example makes it hard to see how several cards work together.

## Decision

Use the studio's actual projected desktop as the editor. Selecting a card
changes the target of glass adjustments. Shared typography and card controls
remain clearly identified. Reuse existing appearance, glass and font settings.
Add an optional `/appearance/widget_shadow` choice for filled card styles.
An absent value follows the family's shadow. Keep glass edges clear and
transparent cards transparent.

Continuous controls project a candidate in memory. Releasing commits one
edit to the studio's bounded undo history. Holding a compare control shows
the applied desktop. Save, review, apply, discard, share and conflict handling
remain the studio's own. Use synthetic readings, even with active accounts.
Processing a palette from the wallpaper does not change the wallpaper.

## Alternatives and consequences

A duplicate theme file or a second settings writer would lose staged edits
and the relationship between individual glass and saved finishes. Keeping
one planner also preserves the preview-only path on a read-only desktop.
Selections and in-progress slider positions are disposable. Persisted looks
carry only the settings chosen for their included components.
