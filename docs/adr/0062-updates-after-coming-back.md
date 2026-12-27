# ADR 0062: Coming back to Halcyon turns updates on again

## Context

Installing Halcyon sets up its update source once. A source that somebody edits,
turns off or deletes afterwards is never restored. A receipt under
`/var/lib/halcyon/updates` remembers that.

Removing Halcyon used the same memory for its own work. It renamed the source it
had written to `halcyon.sources.removed.*` (`halcyon.repo.removed.*` on Fedora)
and recorded updates as disabled. The next install could not tell this from a
person's choice:

- after `apt remove` or `dnf remove`, the receipt said disabled;
- after `apt purge`, the receipt was gone, but the renamed file counted as
  somebody's own source.

Halcyon then installed and ran normally, without updates. Only Settings said that
system updates were disabled. Every version from 0.3.0 to 0.9.8 does this on
Pop!_OS, and every Fedora version up to 0.9.8.

## Decision

**Removing Halcyon takes back what it wrote.** If the source is still exactly as
Halcyon wrote it, updates were on. Removal deletes the source, the key and, on
Pop!_OS, the pins, and then the receipt. Nothing is left, so the next install is a
first install. The renamed copy is no longer made: the package contains the same file.

**A person's choice is kept.** If the source was edited or deleted, removal
changes no file and records it as disabled, as before. If only the pins or the key
were edited, or another file mentions Halcyon, removal deletes just its own source
and records the rest as disabled. `apt purge` still forgets a deleted source, and
an edited file still counts when Halcyon is installed again.

**An interrupted removal is finished.** The receipt says pending while files are
deleted, so a second run does not take the missing source for a deletion by hand.

**The next install or update repairs what earlier versions left.** A renamed copy
is proof that updates were on at removal if its name has the form that only our
package used and its content is what the receipt or the package recorded. With such
a copy, and no changed source, the copy is deleted and updates are set up again.
The separate bootstrap package of 0.2.5 names its copy differently. Removing that
package was a decision about updates, so its copy changes nothing.

## Alternatives

- **A new receipt state for "removed with Halcyon"** needs the old key and pins to
  match the next package. After a key change, coming back would end in a conflict.
- **Fix only new removals.** People who removed 0.9.8 or earlier, and those who
  already came back, would stay without updates and would not get this fix either.
- **Always set up updates on install** overrides people who turned them off.

## Consequences

- People who are already without updates get no offer of this version. They get
  updates back when they next install a Halcyon package by hand.
- The repair can be deleted once nobody is expected to come from 0.9.8 or earlier.
- Someone who removed Halcyon to stop its updates, and installs it again, has
  updates on. Turning the source off is the way to stop them, and it is kept.
