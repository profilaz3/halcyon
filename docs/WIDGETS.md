# Widgets in the V1 development build

On first launch, choose **Keep my desktop** to go straight to Widgets
with your wallpaper, bars and layout intact. **Home** shows your current
arrangement. Select a widget in the picture to open its controls. Use
**Show windows** to see how a window would fit.

**Widgets** shows every widget at once. Click one to see it larger, with
its switch and settings beside the grid, or use the badge on its picture to
add or remove it. Pictures use sample data. The ten widgets in the table
below start disabled.

## Work across displays

On **Home**, select a number beside **Preview** to inspect that display.
Switching the preview leaves your widgets in place. Open **Widgets** and
choose **Identify** to match the numbers to the displays on your desk.
Click a running widget to see its display number, and open its settings to
see the full display name.

If you unplug the display you were previewing, Home shows an available
display. Reconnect the original display to return to its preview. Each
widget keeps its own choice to move or hide while its display is away.

## Preview and edit

* **Appearance** keeps the desktop in view while you change the theme,
  wallpaper, surface, accent or type. Select **Color → Match wallpaper**
  to follow the picture. Select a widget in the preview to adjust its
  lens separately. Check the scope below the picture. **Hold to compare**
  shows the original. Review the selected parts before applying them.
  Use **Save as…** to keep a reusable Look. **More** links to the detailed
  desktop controls.
* **Countdown** previews the event as you type. An invalid date keeps
  the last valid preview. Correct the highlighted field or cancel the edit.
* **Quick Launch** lets you drag shortcuts inside the preview. The outline
  follows the selected tile. **Shortcut 3 of 8**, for example, means the
  move and remove buttons act on the third tile. Selecting a tile here
  never launches the shortcut.
* In **Widget builder**, select a part in the picture to edit it or drag
  it onto another part to change the order. Use Undo to reverse a move.
* In **Desktop → Panel** or **Desktop → Dock**, select an applet in the
  picture to move it one step, or drag it onto another applet or one of
  the group labels. The pinned apps move together. The list below also
  supports keyboard editing.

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
| Daily Briefing | Choose **Weather**, **Calendar** or **Countdown** to set up a source. | Today's forecast, upcoming appointments and your active countdown share one card. You can use it with just one source. |
| Quick Launch | Pick **Add app**, **Folder…** or **Link or path**. | Give each shortcut a short label. Click a tile on the desktop to open it. The grid holds up to 16 shortcuts. |
| Scratchpad | Write a note or drop a link, text or a picture onto the card. **Paste** takes the current clipboard item. | Click an entry to copy it. The last ten entries stay in memory until you clear them, turn off Scratchpad or quit Halcyon. |

## Work directly on the desktop

Drag a **Quick Launch** shortcut onto another visible slot to move it.
Press Escape or drop outside the grid to cancel. For keyboard control,
right-click the title, select **Use widget controls**, then Tab to a
shortcut and press Alt with an arrow key. In **Arrange**, make the widget
shorter to turn it into a single row of icons.

Hover over **Scratchpad** to add or paste something. On a touchscreen,
tap the title or a row once to reveal its controls. Select a row to copy
it, use the pencil to edit it or use the × to remove it. The pencil is
available for single lines of up to 2,000 characters when previews are on.
Multiline text, longer clips and pictures stay intact for copying.
In a short widget, use the page controls to reach older entries.

Scratchpad is temporary. While it holds entries, the desktop widgets wait
to restart automatically after an update. Save anything you need elsewhere
before you clear the pad, quit Halcyon or sign out.

Open **System Monitor** to include **Power** in the list of readings and
choose its position. Watts show how fast the battery is charging or
discharging. A full battery can be idle even when the computer is using
power. If battery watts are missing or idle, **AMD SoC** shows an active
AMD chip's power where supported. On an APU this includes the CPU.
Neither reading measures the whole computer's consumption at the wall.

## Design with an assistant

In **Widget builder**, choose Clock, Weather, Calendar, System monitor,
Music, Focus, Notes or Devices. Select **Design with AI**. For System
monitor, try “Put Power first, then CPU and memory. Leave out the other
readings.” Use **Example** for a starting point specific to each widget.

* With Codex or Claude Code installed and signed in, select the assistant
  and choose **Draft design**. The tool may use an online, paid account.
* For OpenCode or any other assistant, choose **Copy prompt**, give the
  prompt to the tool, copy its JSON answer and choose **Paste design**.

Halcyon checks the returned parts and shows the draft with example data.
Refine it, adjust the parts yourself or undo the change. Saving is a
separate action. The assistant can arrange the selected widget's existing
parts. New data sources and executable code are outside the format.
[What leaves the computer](PRIVACY.md#widget-builder).

## Share a space

From a widget's settings, use **Add to stack**, choose another widget,
then review their shared position and apply or cancel the layout. Use
**Pin to edge menu** to make a widget reachable from the edge of the screen.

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

Open **Looks → Appearance → Themes** and try **Aurora**. In **Color**, select
**Match wallpaper** to follow the colors of each new picture. Choose a
swatch for a fixed accent.

To compare several styles side by side, open **Looks → Appearance → More →
Quick themes and system colors → Compare styles**. Choose **My wallpaper**.
Set **Accent** to **Wallpaper** and drag **Tint** to change how much
color reaches the widgets without changing their opacity.

If you use a Pop!_OS wallpaper, most Settings previews use a quiet
landscape to keep the controls easy to read. **My wallpaper** shows
the real picture. Find the full Pop!_OS collection in **Wallpaper →
System**. Color matching and clock depth still use the actual wallpaper.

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

## Edit the desktop in the picture

In **Appearance**, select a widget in the desktop picture to open
**Lens**. Try **Smoked Glass** or **Frosted Silk**.
Each finish samples the part of the wallpaper under that widget. Move it
from sky to shadow in Arrange to see the difference. **Use shared** removes
the individual finish. Older Liquid Glass designs open as Smoked Glass
and keep their custom adjustments.

Under **Surfaces → Background**, choose **Borderless** to place widgets
directly on your wallpaper. **Easier to read** adds a backing if you need
more contrast. **Panel** brings back your saved backgrounds and glass.
**Auto** follows the style. Individual widget overrides still apply.

Use **Surfaces** for shape, outline and shadow, and **Type** for text.
Press **Hold to compare** and keep the button down to see the original. Release it or
move away to return to the draft.
**Save as…** keeps a reusable Look. Choose **Review and apply…**
to see which parts of the desktop will change before applying them.

Open a saved look and expand its export options. **Save image…** makes
a preview with sample content. Select **Look file (.json)…** for settings
or **Portable package (.halcyon)…** to include a wallpaper you can share.

## Use the panel

Open **Activity Island** in Settings and choose **Add Activity Island**.
This works immediately on the standard COSMIC panel. If activities are
paused, choose **Start Halcyon**. Hover for a glance, click to keep the
island open, and click outside or press Escape to dismiss it. Use the
activity list to switch tasks. **Floating panel groups** is a separate
layout option. Changing the panel host takes effect after signing out
and back in. Check its status in Settings after the next sign-in.

With no activity in front, the open island shows the day and its weather
beside buttons for a timer, a Focus session, the shelf and Do Not Disturb.
When your calendar has something on now or later today, that event takes the
place of the day. Select it for its details.

With **File shelf** on, drag files or folders over the island. Shelf opens
automatically. Release on the island or anywhere in the open Shelf. It
keeps references for this session and leaves the originals in place.
When there are no live activities or notifications, hover to see your
items. Select a row to copy it, or use **More actions** to open the
item, show its folder or use file tools. Click the Shelf heading to
return to Quick actions.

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

### Files and screenshots

When a completed download has a known local file, add it to Shelf.
Open **File tools** from a Shelf item. Compress creates a tar.gz archive.
Extract writes into a new folder. Conversion and annotation create new
images. Rename changes the original name after confirmation.

Turn on **Screenshots** in the Activity Island settings to see new pictures
in Pictures/Screenshots. With File shelf on, add an arrow or rectangle
and save a new PNG. You can copy or drag the result to its destination.

### Meetings and music

Open a meeting for its time, joining link when available, microphone
control and a quick note. Notes go to the existing Notes store. Private
calendar entries keep their details hidden.

On **Now playing**, click the expand icon to see artwork and transport
controls. Choose **Lyrics** on a local song with a known duration. Put a
timed UTF-8 file beside the track, for example `Harbour.lrc` beside
`Harbour.flac`. Each line starts with a timestamp such as `[01:24.50]`.
The Island shows the current and next lines. Enable the audio visualizer
in Music for live levels.

### Panel and dock

For floating groups, open **Desktop → Panel → Islands**. Sign out and
back in to switch. Turn Islands off and sign out and back in to restore
the standard panel. **Undo switch** cancels a pending change.

When a dock icon represents several windows, open its chooser and select
a preview. On the standard panel, click the keyboard hint inside the
chooser to give it keyboard focus.

## After an update

If Settings is open when Halcyon updates, choose **Restart Settings**
to return to the current page. **Later** leaves the window open. You
can restart from **Settings → Updates** when you're ready.
An untouched landing page can reopen automatically after a 20-second
notice. Press Tab or move the pointer in Settings to keep working.

Finish any edit named in the notice first. Settings waits during saves,
setup and screen sharing. If the new program can't start, the current
window stays open so you can retry once the installation finishes.

## Screen sharing mode

After an upgrade, save unfinished edits, close any older Settings windows
and reopen Settings. If **Settings → Updates → Restart Settings** is
available, you can use that button. Older windows may still show private
content.

Before you start sharing, press **Ctrl+Shift+S** in Halcyon Settings
or select the shield in the title bar. Check for the sharing indicator.
To use a key combination from any app, open **Settings → Privacy →
Set global shortcut…**, choose the keys and apply the shortcut. The
command is `halcyon --toggle screen-sharing`.

Halcyon hides its widgets, Shelf, private activity details and Settings
content. Its magnifying dock closes previews and numbers the windows.
The desktop bar keeps the time, timer and media controls available.
Other apps, wallpaper, desktop icons, system notifications and the
standard COSMIC dock remain visible. This mode doesn't start, detect or
stop a broadcast. Stop broadcasting before you restore private content.

Choose **End mode** on the desktop, open Settings and choose **End
screen sharing mode**, or press the shortcut again. For scripts, use
`halcyon --screen-sharing on`, `off` or `status`. The controller accepts
the same actions with `halcyon-ctl screen-sharing`. To switch modes,
use `halcyon-ctl toggle screen-sharing`. Both commands work even when
the widgets are stopped. See the [privacy details](PRIVACY.md#screen-sharing-mode).

## Keyboard shortcuts

In Settings, press **Ctrl+F** to find a setting. **Enter** opens the
first result. **Escape** leaves the search and returns to your page.

Bind `halcyon --toggle drawer` to a COSMIC keyboard shortcut. Use Tab
or the arrow keys to move, Enter to change visibility, and Shift+Enter
to reach a visible widget’s controls or full reading. Escape releases
focus. In Audio mixer, Tab to a slider, then use the arrows to adjust
its volume. Shift+Tab moves back. You can also hold Ctrl and scroll
over a slider.

Run `halcyon --help` for all widget names. For example,
`halcyon --settings github` opens the repository editor.
