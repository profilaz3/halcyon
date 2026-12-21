# Seven independent desktop widgets

## Context

People already use Projects to open local work. A GitHub view has a different
job. A layout must never grant access to an account or enable clipboard
collection. Small widgets need to fit without internal scrollbars.

## Decision

Use existing tool identities and visibility, placement and Undo paths.
Add `mixer`, `storage`, `github`, `network`, `clipboard`, `countdown` and
`habits`, all initially off. Keep these personal options local and out of
shared themes and reporting. The desktop and Settings use the same renderer.
Settings uses synthetic readings and labels them.

- Mixer reads PulseAudio-compatible streams with `pactl` and follows changes.
  A control must still identify the selected stream when the command runs.
- Storage uses mount capacity and an explicitly requested bounded folder scan.
  A result opens its location. There is no delete operation.
- Network keeps short rate history in memory. Only a deliberate latency test
  sends a ping to the local gateway.
- `github.repository` names one owner and repository. Read public commits,
  pull requests and workflow runs from GitHub. An explicit GitHub CLI choice
  enables private access and the viewer's contributions. Never read its token
  into Halcyon or write private responses to disk.
- `clipboard.capture` needs an explicit local opt-in as well as visibility.
  Accept bounded text and PNG offers only. Ignore sensitive offers, hide on
  lock and forget history on clear, disable or exit. Never log item contents.
- `countdown.event` holds a title, local date, optional time and creation time.
  `habits.items` holds short names with stable IDs. Keep completions in a
  bounded owner-only data file. Names and dates stay on this machine.

Keep each card's one display preference local too. The quick editor and
Settings share the same switch for microphone visibility, used space,
GitHub activity, network totals, clipboard previews, countdown progress
or habit streaks. Clipboard previews start hidden and are independent of
permission to collect. Only visibility and geometry are portable.

## Alternatives

An external plug-in service would need a new installation, permissions and
a lifecycle. Replacing Projects would discard the checkout launcher.

## Consequences

Use existing dependencies, stop collection when hidden and surface unsupported
backends on the card. Check partial configurations, stale results, changed
device IDs, day boundaries, keyboard controls and small and wide renders.
