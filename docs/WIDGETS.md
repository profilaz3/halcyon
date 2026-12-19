# Widgets in the V1 development build

Open **Widgets** in Halcyon Settings. Select a widget to see an example
and its controls. All seven widgets below are off by default. The examples
use sample data, so you can try a layout before connecting anything.

## Pick a widget

| Widget | First step | What to expect |
| --- | --- | --- |
| Audio mixer | Start audio in an app. Drag its slider or click its speaker to mute it. | Switch outputs at the bottom. The microphone has its own volume and mute. Audio controls need a PulseAudio-compatible service and `pactl`. |
| Storage | Choose a disk, or select **Scan Home** for a folder breakdown. | The scan skips symlinks and other mounts. It stops after 12 seconds or 350,000 entries and labels partial results. Select a folder to inspect it in Files. Halcyon never deletes files here. |
| GitHub | Enter `owner/repository` or a GitHub URL and select **Follow repository**. | Click the name, a pull request or the latest workflow to open it. Public mode shows repository commits. **Use GitHub CLI** uses the account already signed in with `gh` for private access and your contribution graph. Use Projects for local checkouts, editors and terminals. |
| Network | Show the card to start measuring. | The arrows show download and upload rates. Totals include only traffic measured today while visible in this session. **Test router** makes one request to the local IPv4 gateway with `ping`. |
| Clipboard | Enable **Remember new copies** separately. | Select an item to copy it again. Previews are optional. **Pause** stops collection. **Clear** forgets all entries. Pause before copying secrets. See [Clipboard privacy](PRIVACY.md#personal-widgets). |
| Countdown | Give the event a name and date. Add a local time if the hour matters. | An all-day event shows **Today** on its date. A timed event counts down to the chosen minute. Use the pencil to edit it. |
| Habits | Add up to eight daily goals. Click a row to mark it done, then click again to undo. | An unfinished day breaks a streak only after local midnight. A rename keeps the streak. |

## Share a space

In **Arrange**, drag a widget onto the middle of another one on the same
display. Wait for **Release to stack**, release, then choose **Done**.
Hover over a dot on the right edge to see the widget name. Click it to
jump to that page. You can also scroll, swipe across an empty part of the
card or use Page Up and Page Down while the stack has focus. Lists and
controls keep their own gestures. On a click-through page, use the dots.
Choose **Unstack** in Arrange to restore the individual widgets.

If the stack includes Music, try **Show Music on play**. Starting playback
can surface Music. Choosing another page takes priority. When playback
ends, the saved page returns. Hiding Clipboard, including by changing
stack pages, erases its history.

To keep different arrangements for work and play, search Settings for
**Workspace identities**. Assign Work, Personal and Gaming to COSMIC
workspace numbers. Turn off **Show widgets** on any one of them for a
clear desktop. Assignments follow workspace numbers, including after a
reorder. Turning identities off restores the default layout.

## Match widgets to your wallpaper

Open **Appearance → Edit theme → Compare styles**. Choose **My wallpaper**
and try **Aurora**. Set **Accent** to **Wallpaper** to follow the colors
of each new picture. Drag **Tint** to change how much color reaches the
cards without changing their opacity. The samples use example data.

Choose **Suggested** to see a pairing for each new style, or click a
picture to keep it while switching styles. **More styles** includes
Soft and the other original designs. If you customized your cards,
**Keep mine** preserves their background, opacity, corners and outline.
Try **Style defaults** to see the designer’s settings. Individual widget
overrides still take priority.

**Apply style** keeps the wallpaper. **Apply style and picture** changes
both together. **Undo** restores the previous choices. Press Escape to
leave a comparison without applying it.

Search for **Living themes** to try **Evening warmth** or **Pointer
highlight**. Warmth follows an active Day or Night choice, otherwise
19:00 to 07:00 local time. Contrast and motion preferences take priority.

## Use the panel

Open **Activity island** in Settings and choose **Add Activity island**.
This works immediately on the standard COSMIC panel. If activities are
paused, choose **Start Halcyon**. Hover for a glance, click to keep the
island open, and click outside or press Escape to dismiss it. Use the
activity list to switch tasks.

With **File shelf** on, drag files or folders over the island. Shelf opens
automatically. Release on the island or anywhere in the open Shelf. It
keeps references for this session and leaves the originals in place.
When there are no live activities or notifications, hover to see your
items. Click the Shelf heading to return to Quick actions.

COSMIC can cancel a drag that starts inside the panel.
Choose **Float Shelf** to keep a small list above your windows while you
open a destination. Drag a row into Files or another app that accepts it.
When everything on Shelf is a local file or folder, **Drag all** lets you
take several together. Escape cancels an active drag. The close button
dismisses the list and keeps your items for later. You can also choose
**Copy file** or **Copy folder** in the island and paste in Files.

Halcyon can show progress from notifications, launcher updates and
recognized temporary downloads. Some apps never provide these signals.
A download with an unknown total can show bytes and speed. A quiet app
can disappear without a completion message.

For floating groups, open **Desktop → Panel → Islands**. Sign out and
back in to switch. Turn Islands off and sign out and back in to restore
the standard panel. **Undo switch** cancels a pending change.

When a dock icon represents several windows, open its chooser and select
a preview. On the standard panel, click the keyboard hint inside the
chooser to give it keyboard focus.

## Keyboard shortcuts

Bind `halcyon --toggle drawer` to a COSMIC keyboard shortcut. Use Tab
or the arrow keys to move, Enter to change visibility, and Shift+Enter
to reach a visible widget’s controls or full reading. Escape releases
focus. In Audio mixer, Tab to a slider, then use the arrows to adjust
its volume. Shift+Tab moves back. You can also hold Ctrl and scroll
over a slider.

Run `halcyon --help` for all widget names. For example,
`halcyon --settings github` opens the repository editor.
