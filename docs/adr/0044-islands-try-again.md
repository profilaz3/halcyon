# ADR 0044: Try Islands again after it stops

## Context

When the Islands host crashes, the launcher writes
`~/.local/state/desktop-cards-panel/failed` and COSMIC's panel runs from then
on, across sign-ins and updates. `halcyon-islands enable` refused to continue
while that file existed, and Settings asked people to check diagnostics without
offering a way back. The only way out was to delete a hidden file.

The refusal dates from when a change needed a new sign-in: a second crash could
have met someone at the start of their session. Since
[ADR 0043](0043-islands-live-switch.md) a failed start returns the standard
panel to the running session within seconds.

## Decision

Asking for Islands is asking for another try. Once `enable` has staged a valid
bundle, it removes `failed` and `fallback-session` and starts Islands in the
running session. If it stops again, the launcher writes the file again and the
standard panel returns.

- Only an explicit `enable` does this. Sign-ins, updates and `refresh` still
  respect the file, so a crash never repeats on its own.
- A refused `enable` (missing package, changed files) leaves the file alone.
- `enable` also starts Islands when it is staged but another panel runs, which
  is the state a crash leaves behind.
- Tries count toward the existing limit of eight switches per session.

Settings shows **Stopped** with **Try again** and **Turn off**. Turned off, an
earlier failure no longer needs attention and the switch reads **Off**.

## Alternatives

- **Retry by itself after an update.** The update may not fix the crash, and
  the panel would disappear without anyone asking.
- **Forget the failure after a while.** Same problem, at a random moment.

## Consequences

A host that always crashes can be tried again and again by hand. Each try costs
a few seconds without a panel.
