# Activity Island actions

## Context

Downloads, the floating Shelf, music playback and calendar reminders already
share a desktop session. Short completions often disappear before someone
can do anything with them. COSMIC routes outgoing drags from the desktop's
own Wayland connection.

## Decision

Let completed files enter the existing session Shelf by explicit action.
Offer a separate, opt-in Screenshots folder source. Observe only new images
and never add them to the Shelf or clipboard automatically. Respect source
preferences, quiet sessions and the lock screen.

Use the floating Shelf for operations that need keyboard input, space or a
drag to another app. Open a selected file by its session identity and check
it again when acting. Direct actions create new files beside the original.
Never overwrite a file. Renaming needs a deliberate confirmation. Limit
archive expansion, reject unsafe paths, and keep incomplete work private.
Save annotations to a new PNG. Sharing always uses an explicit destination.

Expose meeting time, default input mute and quick notes from the live event.
Check the current event and device before changing either. Keep note text
out of panel snapshots. Offer expanded playback with existing transport,
artwork and scrubbing. Timed lyrics can come from an adjacent local LRC file
when requested. Live audio levels use only the opt-in output visualizer.

Version the private user-session socket with the new commands and fields.
File contents, full lyrics and notes stay off the bridge. Avoid sending paths
for file operations. Use only the shared Shelf as the source of allowed files.

## Alternatives and consequences

Running a general command in the panel or passing arbitrary filesystem paths
would widen the permission boundary. Separate history databases would lose
the current session's item order across monitors. External media and lyrics
services would require extra requests. Unsupported sources simply omit an
action. The applet and desktop need to run matching versions.
