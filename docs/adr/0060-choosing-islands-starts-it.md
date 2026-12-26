# ADR 0060: Choosing Islands starts Islands

## Context

Floating groups are drawn only by the Islands panel. Setup, Looks and the
**Islands** choices under Dock and panel could save a layout with groups while
COSMIC's panel was running. The panel then stayed as it was, and a second
control had to be found: "Finish and turn on" on the last page of setup, or
"Turn on" under Panel. With a layout without groups, **Turn on** itself started
the panel and nothing looked different. People finished setup and reported that
Islands can't be turned on.

The second step dates from when a change needed a new sign-in. Since
[ADR 0043](0043-islands-live-switch.md) the panel changes in about a second.

## Decision

Choosing floating groups is asking for the panel that draws them.

- **Setup.** Applying setup with Islands among the choices starts Islands with
  the same guarded `halcyon-islands enable` as the switch. The last page shows
  it happening, and the reason with **Try again** if it can't.
  When only a new sign-in can start it ([ADR 0059](0059-islands-after-a-cosmic-update.md)),
  that comes first on the page, with **Sign out…**.
- **Looks.** Applying a look whose groups can't show does the same, unless the
  person went back to COSMIC's panel before (`islands_offer_dismissed`).
- **Dock and panel.** The **Islands** switches and the **Islands** shape do the
  same as soon as the choice is saved, also after someone turned Islands off
  before: this choice names it. **Turn off** still brings back COSMIC's panel
  and keeps the layout.
- **Turn on.** It promises floating groups, so without any it first chooses the
  **Islands** shape for the panel, or for the dock if there is no panel. A
  layout that already has groups or blends into the wallpaper stays as it is.
- **When it is decided.** Settings waits for its package check, so a fast click
  is not lost. It never asks for what the check rules out.
- **Undo.** Undoing or cancelling setup turns Islands off again if that setup
  turned it on. Undoing a look or a shape only restores the layout.

Looks that change by themselves, on a schedule or with a display, never restart
the panel. "Keep mine" in setup doesn't either.

If Islands is turned on but COSMIC's panel runs, because a start was refused or
failed, Settings offers **Try again** and **Turn off**.

## Alternatives

- *Make the second step more visible.* It is still a step that nobody expects
  after choosing Islands.
- *Ask in a dialog.* The choice was already made, and Undo is on the same page.

## Consequences

The panel and dock are gone for about a second at the end of setup, and
notifications on screen are dismissed.
