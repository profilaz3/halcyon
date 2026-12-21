# Window selection and progress in the magnifying dock

## Context

Halcyon's optional dock uses COSMIC's favorites, workspace filters, activation
tokens and window handles. The upstream chooser requests an image for every
window and keeps the images on long-lived items. Large groups can extend past
the display. Clicking the active window in a group can also minimize it.

## Decision

Keep the pinned applet and its existing settings. Keep each button and
running mark in place while its icon grows toward the pointer. Follow the
desktop's reduced motion setting. Use a longer mark for the focused app
and up to three marks for running windows.

Pause on an icon for 550 ms to see the visible windows without taking
keyboard focus. Allow 520 ms to cross the gap to the preview. Click a
group to hold the chooser open with a native popup grab. A single window
retains the dock's minimize and restore behavior. Choosing a window always
activates it. Middle-click an icon to request a new window using the app's
desktop action when available. Right-click for actions, pinning and quit.

Show one to three cards based on the output size and dock edge. Scroll to
turn a page. Arrow keys select a window, Home and End jump to the ends,
Page Up and Page Down change pages, Enter activates and Escape dismisses.
Keep selection by window handle across changes to the group. The keyboard
button shows hints and lets the stock panel give the popup keyboard focus.
Halcyon's Islands panel also delivers keys directly after a group click.

Request compositor-provided images for the visible page only. A single
worker holds at most one full-size buffer and one pending page. Refresh
successful previews every 1.2 seconds while open. Discard off-page images
and ignore late results. Keep the app icon, title and controls usable if
the compositor declines capture. Images stay in memory. Closing the popup
stops refreshes, and replacing the panel ends the applet and its settings
watcher.

Read the session bus signal `com.canonical.Unity.LauncherEntry.Update` by
desktop entry ID. Show the percentage in the header and trace a progress
outline around the icon. Clear hidden and complete transfers immediately
and expire abandoned updates after two minutes.

## Alternatives

An always-on thumbnail cache would hold private content after the chooser
closes. Matching jobs by window title or filename could attribute transfers
to the wrong app. A global keyboard listener would compete with other apps.

## Consequences

Previews depend on the compositor's per-window protocol. Progress depends
on signals sent by the app. Neither feature needs an open Halcyon window.
The stock COSMIC app list remains selectable. The existing build script
applies the patch and includes the added modules in the source archive.
