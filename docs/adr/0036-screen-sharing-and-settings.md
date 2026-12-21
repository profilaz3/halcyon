# Screen sharing mode and Settings drafts

## Context

Sharing a screen can expose a Halcyon window title, a clipboard entry or
an activity even if desktop widgets have been hidden. The widget process,
Settings, the Activity Island and the magnifying dock run independently.
People must also be able to cancel an edit or stop sharing without losing
the desktop they started with.

## Decision

Use a per-user session marker under the Halcyon runtime directory. Its
presence means screen sharing mode is on. Read it at startup and watch
changes in each Halcyon process. A keyboard shortcut can invoke
`halcyon --toggle screen-sharing`. Offer a visible exit even when
the Activity Island is absent. Keep the marker outside profiles, history,
usage reporting and exported looks.

Mask content at the presentation boundary and suppress private actions.
Do not clear personal data, rewrite widget visibility or modify the
compositor. Preserve useful time, timer and audio controls. Exclude
private app details and thumbnails from the Halcyon dock chooser.
Only Halcyon can be covered by this switch.

Settings uses public sample data for browsing. Local editors can render
their own current draft, without saving it, starting a provider, reading
personal clipboard contents or changing export previews. Layout edits
from the preview use the same validation and persistence as the list.

Appearance owns a separate kind of local preview in the existing Settings
draft store. Opening the page is read-only. The first edit creates a sparse
Look, so Review includes only the parts the user touched. Leaving to browse
Looks parks that draft separately from a saved Look the user is editing.
Existing Theme, Setup and Adaptive drafts keep their serialized names.

## Alternatives and consequences

Changing to a different saved profile could remove temporary data and
miss other processes. Polling screen capture services would miss some
recorders and require extra permissions. Manual activation keeps control
with the person sharing. Check startup, a change while open and exit,
including windows, secondary surfaces and keyboard access.
