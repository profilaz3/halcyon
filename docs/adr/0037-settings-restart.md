# Keeping Settings usable during a local or package update

## Context

A reinstall can replace a running executable without changing its version.
The previous Settings window could then run indefinitely. An explicit
restart closed the window before trying the new program and used the page
from the original command. Some drafts already survive closing, while
credentials, unfinished widget forms and gestures belong to the window.

## Decision

Use the same executable replacement signal as the widgets. An untouched
landing page can reopen after a visible grace period. Input cancels that
automatic action. Leave the user in control during editing, setup,
sharing and pending operations. Offer a later restart in App settings.

Before replacing the process, verify the program at the original path
again and recheck the UI. Save recoverable drafts through their existing
stores. Keep the current window when a form needs attention, a write fails
or the program cannot run. Reopen the current destination. Pass the
window size, maximization and page offset only to this process via an
exec environment value scoped to its PID. The compositor has final say
over placement. Keep search strings and editor content out of that value.
A successful exec releases the Settings lock. If exec fails, the existing
process keeps it.

## Alternatives and consequences

A blanket restart can lose work. Serializing the entire UI could copy
private inputs to disk. Comparing version strings misses local rebuilds.
An older window from before this change still requires a manual restart.
The restart check can detect a missing or invalid executable, but cannot
guarantee that a different build will draw its first frame.
