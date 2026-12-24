# ADR 0043: Switch the Islands panel without signing out

## Context

Turning Islands on or off took effect at the next sign-in. `defer_session`
held the new host back, and the launcher returned 0 when it was stopped.

`cosmic-session` starts `cosmic-panel` by name and starts it again when it
fails. It then looks the name up in its `PATH` again, makes a new socket pair
for the panel and `cosmic-notifications`, and restarts both. The path that
replaces a crashed Islands host with the standard panel already relies on it.
Exit code 0 counts as finished: the session then has no panel at all.

Through COSMIC 1.11 the wait before a restart doubles with every restart
(10 ms at first, random up to that) and never resets. From 1.12 it resets
after a minute of uptime and stops at a minute.

## Decision

`halcyon-islands enable` and `disable` apply the change to the running session
when they can prove it is safe, and otherwise at the next sign-in as before.

- **What runs now.** The panel must be a direct child of this user's
  `cosmic-session` on the same Wayland display. Nothing else is ever stopped.
- **What starts next.** `cosmic-panel`, looked up in the `PATH` that panel was
  started with, must be the selector after `enable` and must not be after
  `disable`.
- **How it stops.** The standard panel gets SIGTERM, which its session counts
  as a failure. The Islands launcher gets SIGUSR1: it stops its host and
  applets, releases the panel lock and exits 75. SIGTERM still means the
  session is ending, and still exits 0.
- **Who understands SIGUSR1.** The launcher writes its process ID and the
  signal number to the panel lock file it holds. A launcher from an earlier
  release leaves the file empty and would die from the signal while its host
  kept running, so it is never sent one. That session switches at sign-in. A
  launcher that started less than five seconds ago gets that long to write.
- **When staging defers.** Staging still defers to the next sign-in. Only a
  switch that passed the checks clears the deferral, in its own journaled
  record. An interrupted switch leaves a valid "next sign-in" state.
- **How often.** At most 8 switches for each `cosmic-session` process, which
  bounds the wait on COSMIC 1.11 and earlier to about 2.5 seconds.
- **When it is done.** The command waits for the new panel. If Islands does
  not start, the launcher records it and the standard panel returns, exactly
  as at sign-in.

An update that was staged in the background never restarts the panel by
itself. Settings offers to do it.

## Alternatives

- *Run both panels and remove the old one when the new one is ready.* No gap,
  but two hosts would share one notification stream and reserve screen edges
  twice.
- *Let the launcher swap hosts inside itself.* It cannot start from the
  standard panel, and a used notification stream cannot be handed on.
- *Restart `cosmic-session`.* That ends every open app.

## Consequences

The panel, dock and their applets are gone for about a second, and
`cosmic-notifications` restarts, so notifications still on screen are
dismissed. Open windows are not touched. Tray apps register again with the new
panel. The first switch after updating from 0.9.5 or earlier with Islands
running still needs one sign-in.
