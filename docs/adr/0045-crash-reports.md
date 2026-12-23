# ADR 0045: Tell people about a crash and let them report it

## Context

After a crash the widgets came back in five seconds without a word, and
Settings simply closed. **Report a problem** needs a GitHub account and can't say
what crashed. Usage sharing counts crashes, but the privacy page promises it
never records where they happened, so we know that Halcyon crashes and not why.

## Decision

A crash is remembered on the computer, announced once, and reported only when
someone presses **Send report**.

- **Record.** The panic hook of the widgets, Settings and Activity Island writes
  `~/.local/state/halcyon/crashes.json`: version, part, source file and line,
  and how often. It keeps the last eight. It never keeps the crash message, which can hold names
  or paths. Paths outside Halcyon, its libraries and Rust are left out, and so
  is the folder the program was built in. Only a crash on the main thread counts, because
  only that ends the program.
- **Notice.** A new crash starts `halcyon --crash-notice <part>`, which shows one
  notification and opens Help when it's clicked. The same crash in the same
  version is never announced again.
- **Report.** Home and Help show a card with **Send report**, **What's in it?** and
  **Don't send**. The card lists every value that is sent: the record, the
  package format, the distribution, the COSMIC version and the graphics makers.
- **Collector.** `POST /v1/crash` takes exactly those keys. There is no
  installation token, so it adds reports to totals and can't link two of them. New
  combinations are limited to 500 a day, and totals expire after 90 days. The
  public page lists the most reported crashes.
- **Restart.** `halcyon.service` restarts after about 1 second instead of 5. If the
  program keeps failing, the wait grows to 10 seconds.

Sending doesn't depend on **Help improve Halcyon**, and usage reports don't change.

## Alternatives

- **Add the location to usage reports.** People turned those on under a promise
  that it isn't collected.
- **Only prefill a GitHub issue.** Most people have no account there. The draft
  stays for anyone who wants an answer.
- **Send the message or a stack trace.** Messages can hold personal data, and
  release builds have no symbols to make a trace readable.

## Consequences

- The collector must be deployed, with migration `0004_crashes.sql`, before a
  release that sends these reports. Until then sending fails and says so.
- Crashes outside Rust, such as in a graphics driver, leave no record.
- Without a token, made-up reports can't be told from real ones.
