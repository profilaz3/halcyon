# 0025. Portable V1 widget layouts

## Context

A shared look has to open on a desktop where the seven new cards have never
been configured. An older build cannot interpret their names or a stack.
Applying an older look should leave newer cards alone.

## Decision

Write look format 31 only for layouts containing a stack, an explicit stack
reset, or visibility, size or position for a new card. Keep the earlier
minimum versions for all other records, including Devices designs at 30.
Reject newer layout members in a record marked as an earlier version.

Carry geometry, visibility and stack membership. Never include widget
contents, permissions, personal display preferences or workspace identities.
Use the shared tool catalog to omit unconfigured tools from captured looks.
The built-in Clean desktop action explicitly hides every card. Its Undo
restores the previous visible set while preserving private settings.

## Verification

Round-trip a layout, import its portable form onto another desktop and
undo. Inspect the exported JSON and reject personal options, unknown stack
members and incorrect version declarations. Open an older look and check
that its missing members leave current tools alone.
