# ADR 0059: Start Islands after COSMIC was updated under a running session

## Context

Before it starts Islands, the launcher checks that this session's compositor,
session manager and settings daemon are the installed files, by device, inode,
size and time. An update replaces those files while the programs keep running
until the next sign-in. From then on every start was refused with
`required_process_unavailable`, and the standard panel ran instead.

COSMIC packages change several times a week, and many people stay signed in for
days. Turning Islands on, trying again after a crash and switching to an updated
Halcyon all failed for them. `halcyon-islands enable` then waited 25 seconds
for a host that had already been declined and gave no reason.

An Islands host that was already running was never affected: the check ends once
the host is ready. The standard panel has no such check and starts next to an
older compositor after every update.

Two more places compared the running compositor with its file. Finding the login
session of an app without `XDG_SESSION_ID` failed after an update, and the
status command judged the panel by the library paths of the terminal it was
started from.

## Decision

A running core program is accepted when it is the installed file, or when the
kernel says that it ran from the same path and that file is gone (`/proc/<pid>/exe`
reads `/usr/bin/cosmic-comp (deleted)`). Only the package manager can replace
files there.

- **Same release only.** If any of the three was replaced, the session's COSMIC
  release must be the installed one, compared as major and minor version. The
  session states it: `cosmic-session` gives `COSMIC_VERSION` to everything it
  starts, and the check reads it from the settings daemon it already inspects.
  Another release, or no statement, is refused as `cosmic_release_changed`.
  Status then reads **Log out to activate**, and Settings asks for one sign-in.
- **The probe still decides.** The Islands binary still connects to the running
  compositor and checks what it offers before it starts.
- **Everything else stays.** One of each program in this login session, the same
  user, no library overrides, and no file change during the check.

`halcyon-islands enable` stops waiting once the launcher has started COSMIC's
own panel, and passes on the reason that the status command measures.

## Alternatives

- *Keep asking for a sign-in, with a better message.* Correct, but it asks for it
  several times a week, for a mismatch the standard panel lives with.
- *Drop the check of running programs.* It would also accept a compositor started
  from somewhere else, which no policy covers.
- *Accept any release the policy lists.* The panel would be from one release and
  the compositor from another. That pair was never exercised.

## Consequences

Islands can meet a compositor that is some builds older than the installed one,
as COSMIC's own panel already does. If the probe fails or the host doesn't
become ready, the standard panel returns as before.
