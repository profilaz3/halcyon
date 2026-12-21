# Responsive desktop widgets

## Context

A line of shortcuts, a scratch note and a full list need different amounts
of space. Fixed card padding, permanent controls and uniform minimum heights
prevent useful compact layouts.

## Decision

Use the available inner rectangle to choose the content, spacing and visible
actions. Keep a single renderer for Settings and the desktop. Preserve saved
sizes, palettes, type choices and the existing transparent surface. Interactive
rows expose the same actions on pointer hover and keyboard focus. A first
touch reveals hidden controls so a tap on a summary cannot erase a clip.

Shortcuts can move by drag or Alt plus an arrow. Only a completed move
changes their order. The existing preferences writer checks both shortcuts
against the current list. A drop never activates a shortcut.

A Scratchpad edit belongs to the existing in-memory session. Retain the
original until a successful save. Close drafts when privacy or visibility
changes. Hidden previews cannot be revealed via the editor.

## Alternatives and consequences

Separate compact variants would add settings and split preview behavior.
A single layout instead needs checks at the transition sizes as well as the
extremes. Sample data stays synthetic. Test the controls with native input
and check the rendered cards over light and dark backgrounds.
