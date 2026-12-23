# ADR 0046: Leave our own computers out of the public numbers

## Context

The public page counts every installation that shares usage data, ours included.
With about 45 active in four weeks that matters: on 15 December seven of the eight
new installations were our own test runs.

## Decision

The collector keeps a list of our installations in a new table, `own`. The summary and
the daily totals leave them out. Changing the list rebuilds every day whose
activity is still retained (90 days). Older totals stay as they are.

An ID is the SHA-256 of the installation's random token, as in `installations`.
IDs are added by hand from the computer itself and aren't written to the repository.
The reports themselves are still stored, so taking a computer off the list brings it back.

## Alternatives

- **Turn sharing off on our computers.** It deletes their reports, doesn't correct the
  days already counted, and each test run with a new home folder starts counting again.
- **Leave out a country.** It would drop real people who live there.
- **Mark a computer in the report.** It needs a release, and says nothing about the
  days before it.

## Consequences

- Each reinstall and each test run that shares usage data has a new token and must be
  added too.
- Crash reports have no token, so one we send ourselves still counts.
- GitHub downloads are separate counters and don't change.
