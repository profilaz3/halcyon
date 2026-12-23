# Your own data in the Settings pictures

## Context

Widget pages drew made-up readings, events and devices even when the real ones
were a file away. The picture on Looks kept the old wallpaper and bars after a
change made outside Halcyon, and the panel's clock ignored COSMIC's own format.

## Decision

A picture shows what the desktop shows wherever that is already at hand:

- Every page with a picture of the desktop watches the wallpaper, the bars and
  the time applet's settings, and reads them again when one changes.
- System monitor takes this computer's readings, only while its page is open.
- Calendar and Daily overview use the events the desktop last saved. Settings
  fetches nothing.
- Devices lists what is connected, only while its page is open.
- Widget tiles sit on the person's wallpaper.

Without anything to show, the examples and the word "Sample" stay. Messages
always uses examples: its texts are never drawn in Settings. Shared pictures
of looks and the small picture on Looks keep to examples as well. Screen
sharing mode still covers the whole Settings window.

## Alternatives

Asking the running widgets for their data would add a channel between the two
programs for the same result. Live mute, Bluetooth and battery icons and open
apps in the dock would each need a watcher of their own, so they stay as drawn.

## Consequences

Settings can show event titles and device names on their own pages. "Hide
device names" and private calendar events apply there as on the desktop.
