# ADR 0068: Setup opens once, for someone new

## Context

Setup opened by itself when Settings started without a page and nothing spoke
against it: setup not finished, reminder not hidden, no look chosen, and no file
`settings-destination`, which remembered the last page visited. That guess was
wrong both ways:

- Someone who had used the widgets for months, but never setup, another look or
  Settings, was welcomed as if they were new.
- Someone new who started the widgets first met no welcome at all. Only Settings
  asked the question, and the widgets never open Settings.
- An unfinished setup opened itself on every start until it was finished or
  forgotten, also for someone who had just closed the window.

## Decision

**The start that creates the settings is the one that opens setup.** Halcyon
already knows this moment: it writes the first design only when nothing of it
exists yet, neither settings nor saved state, and not under the earlier name
either. That start now says so, and no other start can.

- `halcyon --settings` opens setup instead of Home on that start. Asked for a
  certain page, it opens that page.
- The widgets open setup as a program of its own on that start, so it stays when
  the widgets restart.

**After that, setup only opens when asked.** An unfinished setup keeps its choices
in `setup-wizard.json` as before. Home offers **Resume setup**; it no longer opens
itself. `settings-destination` is neither written nor read.

## Alternatives

- **Keep guessing from the saved settings** and add more conditions. Every
  condition is a state somebody else can be in too, and the widgets would need the
  same list.
- **Save a mark "welcomed".** Everyone who already uses Halcyon lacks it, so an
  update would welcome them, or the mark would need the same guess once.
- **Open setup until it is finished.** Closing a window is an answer. Home keeps
  the offer in sight without asking again.

## Consequences

- If the first start fails before the window appears, setup does not open again by
  itself. Home offers it until it is finished or **Hide reminder** is chosen.
- Copied settings from another computer count as an existing desktop, not as
  someone new.
- A left over `settings-destination` is ignored and can be deleted.
