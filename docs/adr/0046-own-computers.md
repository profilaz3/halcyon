# ADR 0046: Leave our own computers out of the public numbers

## Context

The public page counts every installation that shares usage data, ours included.
With about 45 active in four weeks that matters: on 15 December seven of the eight
new installations were our own test runs.

## Decision

The summary and the daily totals leave out two things:

- everyone in our own country, set as `own_country` in `meta`. Every installation
  seen there so far was ours, and this covers new test runs, virtual machines and
  reinstalls without any work;
- the installations listed in a new table, `own`, for our computers elsewhere, such as
  a rented server.

Changing either rebuilds every day whose activity is still retained (90 days).
Older totals stay as they are. The page says that we do this.

An ID is the SHA-256 of the installation's random token, as in `installations`.
IDs and the country are set by hand and aren't written to the repository. The reports
themselves are still stored, so undoing either brings those computers back.

## Alternatives

- **Turn sharing off on our computers.** It deletes their reports, doesn't correct the
  days already counted, and each test run with a new home folder starts counting again.
- **Only list our computers.** Each reinstall and each test run has a new token, so
  the list would always be behind.
- **Mark a computer in the report.** It needs a release, and says nothing about the
  days before it.

## Consequences

- Real people in our country aren't counted. Look at that country's installations
  now and then, and drop the country rule once someone there isn't us.
- A test machine in another country has to be added by hand.
- Crash reports have no token, so one we send ourselves still counts.
- GitHub downloads are separate counters and don't change.
