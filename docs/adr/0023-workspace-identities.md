# 0023. Workspace identities

## Context

A desk for work, one for home and a clear space for games can share the
same widgets and accounts. Switching between them should leave the previous
arrangement intact. COSMIC can number workspaces separately on each screen.

## Decision

Keep an optional `workspace_identities` preference, off by default. Work,
Personal and Gaming each have a distinct workspace number, a widget style
and a layout. The layout holds only widget geometry, stacks, snap and
visibility. It cannot grant access, enable a provider, change an account
or contain widget content. A hidden desktop always stays hidden.

Follow completed `ext-workspace-v1` updates on Halcyon’s chosen display.
Use COSMIC’s one-based position, even for a named pinned workspace. A
numeric name is a fallback for an absent position. Protocol handles live
only for one connection. Apply the corresponding layout and style in
memory. Keep Arrange edits and stack changes scoped to their original
identity. A request to arrange a workspace includes its role and number.
If a switch happens before the request arrives, the desktop ignores it.
A switch while arranging takes effect when editing ends.

## Alternatives

Reapplying a complete saved look on every switch would rewrite unrelated
desktop settings. Polling compositor state would add idle work and could
miss short visits. A workspace handle cannot survive a reconnect.

## Consequences

Switching workspaces creates no history entries. Changing an assignment
or editing its layout uses the usual guarded saves and Undo. Unassigned
numbers, unavailable workspace data and the off switch show the default
desktop. A reconnect can restore the matching identity. Assignments
follow workspace numbers when COSMIC reorders dynamic workspaces.
