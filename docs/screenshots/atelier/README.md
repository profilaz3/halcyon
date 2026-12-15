# From first launch to a finished desktop

[Design audit](../../DESIGN-AUDIT.md) · [Settings guide](../../DEVELOPMENT.md#settings) · [Activity island](#the-activity-island-in-use) · [Live glass](#prism-on-the-desktop) · [Before and after](#before-and-after) · [Resume setup](#finding-a-saved-setup) · [Build your own look](#build-your-own-look)

## Four looks on the same desktop

These are 1440 × 900 captures of a running COSMIC desktop. Follow the music player, clock, pinned apps and three panel groups across the changes. The two widgets kept their custom positions. The music player used a local test track with sample artwork.

### Violet Hour

![Violet sky reflected in a lake, with a plum dock, three panel groups, a clock and a glass music player](violet-hour.png)

### Racing Orange

![The same arrangement on a black and orange background with orange playback controls](racing-orange.png)

### Tidal Jade

![A moonlit coast, mint accents, deep teal bars and a frosted music player](tidal-jade.png)

### Dune Paper

![Dunes, paper music controls, copper accents and ivory bars with dark icons](dune-paper-after.png)

The first pass left pale icons against ivory. Compare the [original panel](dune-paper-before.png) with the clock and status icons above. Both shots used dark system mode. The panel now requests the native light palette, including its dark text.

### After Undo

![Undo restores a turquoise night seascape, teal accent and the same applets and widgets](after-undo.png)

## Prism on the desktop

Compare the horizon as it passes through the music player. Opening the images at full size makes the curved edge easier to see. The wallpaper, player, tint settings, text and controls are the same. Turning on Prism adds a soft blur and refracts the wallpaper near the edge. Open windows are never sampled.

| Glass off | Violet Hour with Prism |
| --- | --- |
| [![The shoreline is visible through the tinted player](prism-off.png)](prism-off.png) | [![Prism softens the shoreline inside the card and bends it at the rim](violet-hour.png)](violet-hour.png) |

## The Activity island in use

Here the Activity island takes the place of the center clock. In both rows the test player is playing *Blue Hour*. The right side shows **Desktop → Activity island** in the opposite Settings color mode. The sample follows the panel and has its own playback controls. You can pause it without interrupting the real player.

| On the desktop | In Settings |
| --- | --- |
| [![Violet Hour with a dark plum island above the matching Music widget](activity-violet.png)](activity-violet.png) | [![The same plum player in a light Settings window](violet-sample.png)](violet-sample.png) |
| [![Dune Paper with a light player, dark buttons and matching bars](activity-paper.png)](activity-paper.png) | [![The ivory player in a dark Settings window](paper-sample.png)](paper-sample.png) |

Open the list beside the collapse button to reach **Activities**. Choose **New timer**, then use the list again to go back to the track. The island adjusts to each view.

| All activities | New timer |
| --- | --- |
| [![The open island lists the current track, timer, Do not disturb, File shelf and Activity settings](activities.png)](activities.png) | [![Timer presets and a Start button in the expanded island](timer.png)](timer.png) |

## Before and after

Open a capture to see the original pixels. The baseline is commit `06375b3e8`. Both sessions started with empty settings and chose Slow morning. Welcome is 1280 × 800. The other eight pairs in this table use an 820 × 600 window.

| Task | Before | After |
| --- | --- | --- |
| **Welcome**<br>The launch screen now leads with the product and the two available actions. | [![Welcome before](welcome-before.png)](welcome-before.png) | [![Welcome after](welcome-after.png)](welcome-after.png) |
| **Choosing a look**<br>Three cards fit across the compact window and the selected look stays named beside Next. | [![Choosing a look before](look-compact-before.png)](look-compact-before.png) | [![Choosing a look after](look-compact-after.png)](look-compact-after.png) |
| **Reviewing first use**<br>Startup and sharing are visible before Apply. Sharing is saved immediately, as the screen explains. | [![Reviewing first use before](review-compact-before.png)](review-compact-before.png) | [![Reviewing first use after](review-compact-after.png)](review-compact-after.png) |
| **Home**<br>The selected display, four starter looks and quick appearance controls stay together. | [![Home before](home-small-before.png)](home-small-before.png) | [![Home after](home-small-after.png)](home-small-after.png) |
| **Widgets**<br>The display map and widget controls share the screen. A single action starts stopped widgets. | [![Widgets before](widgets-small-before.png)](widgets-small-before.png) | [![Widgets after](widgets-small-after.png)](widgets-small-after.png) |
| **Desktop**<br>Recognizable previews separate bars and menus from workspace settings. | [![Desktop before](desktop-controls-small-before.png)](desktop-controls-small-before.png) | [![Desktop after](desktop-controls-small-after.png)](desktop-controls-small-after.png) |
| **Materials**<br>The current surface and controls replace a grid of repeated weather readings. | [![Materials before](appearance-small-before.png)](appearance-small-before.png) | [![Materials after](appearance-small-after.png)](appearance-small-after.png) |
| **Activity island**<br>Try local examples and see the Add action without first scrolling past configuration. | [![Activity island before](island-small-before.png)](island-small-before.png) | [![Activity island after](island-small-after.png)](island-small-after.png) |
| **Time of day**<br>Choose sunrise or sunset, a fixed time or a connected screen. Only the first option needs a location. | [![Time of day before](schedules-small-before.png)](schedules-small-before.png) | [![Time of day after](schedules-small-after.png)](schedules-small-after.png) |

### A second pass at 150% scale

These comparisons follow three later fixes in a light Settings window. The Activity island pair starts at `aecf097dc` on a 1024 × 720 display. The Home and Widgets pairs start at `da648a0fa` and `27ba3c3ec` at 820 × 600. Both sizes are in logical pixels.

| Task | Before | After |
| --- | --- | --- |
| **Previewing Violet Hour**<br>The Activity island now follows the chosen panel tint even in a light Settings window. | [![The gray sample capsule over a purple lake](island-light-before.png)](island-light-before.png) | [![The same sample with the plum panel finish and light playback controls](island-light-after.png)](island-light-after.png) |
| **Choosing Set up later**<br>Home leaves room for the widgets when the sample window cannot fit. | [![The Files window under the clock and two overlapping widgets](skip-before.png)](skip-before.png) | [![Home after skipping setup, with the clock and three distinct cards on the right](skip-after.png)](skip-after.png) |
| **Opening the Widgets menu**<br>Keep the controls next to the two displays while the submenu is open. | [![A desktop illustration and two display numbers take the whole page](widgets-menu-before.png)](widgets-menu-before.png) | [![The same displays beside the first four widgets and their switches](widgets-menu-after.png)](widgets-menu-after.png) |

### Dock and panel at 1080p

Both screens show **After hours** with a floating dock, rounded corners and auto-hide. The earlier version put the preview and **Next** at opposite ends of the screen. The revised layout keeps them in the same frame. It also distinguishes **Hide if covered** from **Auto-hide**.

| Earlier development build | After centering the steps and separating the two modes |
| --- | --- |
| [![Preview at the very top of a large window, with a single Hide if covered switch](maximized-before.png)](maximized-before.png) | [![Centered preview with Auto-hide selected and a lilac surround](maximized-after.png)](maximized-after.png) |

At 820 × 600, **Keep mine** leaves the dock and panel alone. Choose **Use look and edit** to see the look’s settings and adjust them. Both examples use a standard COSMIC panel. **Why?** explains how to get Islands on a supported desktop.

| Slow morning with a floating dock | Violet Hour with auto-hide |
| --- | --- |
| [![Slow morning with pill corners and Always visible selected](setup-bars.png)](setup-bars.png) | [![Violet Hour with rounded corners and a label explaining how to reveal the hidden dock](setup-violet.png)](setup-violet.png) |

### Going back after setup

These 1920 × 1080 captures show **After hours** with Music, Clock and Weather in two development builds. In the first one, Undo reported a conflicting change after reading back a saved widget position. In the second, the original empty desktop came back and the setup choices were still available. **Change choices** returns to Review without applying them.

| Earlier development build | After fixing the position round trip |
| --- | --- |
| [![Setup stays on its completion page with a conflict warning after Undo](undo-setup-before.png)](undo-setup-before.png) | [![Setup undone with the saved look, Close setup and Change choices](undo-setup-after.png)](undo-setup-after.png) |

### Reopening on a smaller display

**Change choices** reopened the same setup on an 820 × 600 desktop. The first attempt showed five default widgets. The corrected one keeps Clock, Music and Weather. It also keeps the rounded dock and auto-hide.

| Task | Earlier development build | After |
| --- | --- | --- |
| **Resume a draft** | [![Review reopens with Calendar, System monitor and Projects in place of Music](restore-widgets-before.png)](restore-widgets-before.png) | [![Review remembers Clock, Music and Weather, and Apply is available](restore-widgets-after.png)](restore-widgets-after.png) |
| **Fit the three widgets** | [![The wizard incorrectly says Weather needs more room](compact-widgets-before.png)](compact-widgets-before.png) | [![Music and Weather sit side by side under Clock with Next available](compact-widgets-after.png)](compact-widgets-after.png) |
| **Turn on Data tiles** | [![The 1280 × 800 completion page lists Data tiles but only shows Clock and Music](setup-tiles-before.png)](setup-tiles-before.png) | [![The same setup now includes the Data tiles card beneath Music](setup-tiles-after.png)](setup-tiles-after.png) |

The last row uses a separate fresh desktop. No data sources were attached, so Data tiles starts empty. I checked the saved switch after Apply and checked that Undo removed the new preferences.

### Finding a saved setup

These pairs compare two development builds after the first round of layout changes. Both use an 820 × 600 display with a second 1024 × 768 display. The names HEADLESS-1 and HEADLESS-2 come from the virtual monitors.

| Task | Before | After |
| --- | --- | --- |
| **Return from Home** | [![A second Resume control covers the bottom of the setup card](resume-home-before.png)](resume-home-before.png) | [![One Resume setup action with the full explanation in view](resume-home-after.png)](resume-home-after.png) |
| **Find a saved draft** | [![The sidebar counts a pending change while Unfinished changes says Nothing waiting](resume-changes-before.png)](resume-changes-before.png) | [![Unfinished changes lists Setup choices beside a Resume action](resume-changes-after.png)](resume-changes-after.png) |
| **Preview the second display** | [![Choosing screen two leaves the dropdown on Automatic](resume-screen-before.png)](resume-screen-before.png) | [![Screen two is selected. The preview is empty and lists where the widgets are now](resume-screen-after.png)](resume-screen-after.png) |

Selecting a display changes the preview. **Move selected widgets here** stages Clock, Music and Data tiles on that screen. This is what you see before pressing **Next** to review the move.

![Clock, Music and Data tiles previewed on the second display while setup is still on step three](move-to-second.png)

## Build your own look

**Try a starter on Home.** Hold to compare it with your current desktop. On Review, clear a part to keep your own settings. The sample windows in the preview illustrate the COSMIC palette. Applying the look does not open those windows.

**Try it with the keyboard.** Press Ctrl+F, type `Violet Hour`, and press Enter. The preview opens with the comparison button focused. Press Enter to switch between the two pictures. Tab moves to **Review changes**. Escape cancels the preview.

| Violet Hour from search | Current desktop during comparison |
| --- | --- |
| [![Violet Hour is selected beside a purple preview, with keyboard focus on Hold to compare](preview-from-search.png)](preview-from-search.png) | [![The same widgets and windows with the current teal colors and wallpaper](compare-current.png)](compare-current.png) |

![Reviewing Violet Hour with dock, panel, appearance, wallpaper and widget style checked](look-review.png)

**Open Appearance → Themes → Create a look…** If you left a draft unfinished, select **Resume look**. Choose a wallpaper, glass and colors, then use **Match bars to widgets** to match the light or dark tone and adjust transparency. Use the theme’s window colors to choose the shade of each native palette. **Save to my looks** puts a copy in your library. **Review and apply…** lets you choose what changes on your desktop.

![Look studio with a sample desktop, its four most common controls, and the matched bars](look-studio.png)

The Sea Glass example was saved, reopened after a Settings restart, applied and undone. The glass and four bar values changed. Applet lists stayed intact.

| Choose Frosted | Sea Glass on the desktop |
| --- | --- |
| [![Frosted is selected among the glass and weather finishes](sea-frost.png)](sea-frost.png) | [![Music and an open Activity island over a turquoise coast with dark bars](sea-desktop.png)](sea-desktop.png) |

| Find a saved look | Review its parts |
| --- | --- |
| [![Sea Glass with its thumbnail, swatch and description in the compact library](saved-library.png)](saved-library.png) | [![Previewing Sea Glass with Frosted widget glass and the existing panel groups](saved-review.png)](saved-review.png) |

A separate test used a recovered draft to change only the glass. Review identifies the finish even when the draft spans just one part.

| Choose a finish | Change just one part |
| --- | --- |
| [![A resumed draft shows the current Prism finish, a separate Skip option and a selected Crystal finish](glass-picker.png)](glass-picker.png) | [![Reviewing a one-part change that explicitly names Crystal glass](finish-review.png)](finish-review.png) |

### Review only the parts you want

For this compact test I started with a blank look, added Prism and chose **Match bars to widgets**. Selecting **Style only** leaves both bars unchanged. The revised review puts the checkboxes alongside the preview so you can see the selected finish before applying.

| Earlier review | Preview and selected part together |
| --- | --- |
| [![The two excluded bars are above the fold and the selected finish is below it](review-parts-before.png)](review-parts-before.png) | [![The selected Prism finish and both excluded bars remain visible beside the preview](review-parts-after.png)](review-parts-after.png) |

**Use the materials each surface supports.** Prism bends the cached wallpaper at the edge of a widget. The dock and panel use native tint, opacity and highlights. A suitable Islands host can split the panel into groups. An ordinary COSMIC bar keeps its native controls.

| Set the dock independently | Choose Islands for the panel |
| --- | --- |
| [![Dock material and transparency preview](bar-material.png)](bar-material.png) | [![Look studio panel picker with Use Islands on](native-panel.png)](native-panel.png) |

A copy of **Violet Hour** with Islands enabled shows all five parts at once. To keep a current bar, clear its checkbox. Use **Back to editing** to change a different part of the draft.

[![Review your look in a compact light window with the Violet Hour preview beside five checked parts](islands-review.png)](islands-review.png)

| Compare glass in Settings | Prism on Messages |
| --- | --- |
| [![The Widget glass editor with Music, Weather and Messages samples](widget-glass.png)](widget-glass.png) | [![Example conversations on dark, refracting glass over the evening wallpaper](prism.png)](prism.png) |

### Why the sample can look different on battery

These 820 × 600 captures use the private power service to report battery power. The desktop effect is paused in both. The editor now marks the sample as a preview and shows the shared power preference. The switch affects both glass and weather effects. When plugged in, open **Customize finish…** to see it.

| Earlier editor | With the battery state visible |
| --- | --- |
| [![Widget glass shows a Prism sample without the reason for the difference on the desktop](battery-before.png)](battery-before.png) | [![The preview explains that glass is paused and shows the Pause on battery switch](battery-after.png)](battery-after.png) |

The success message and Undo name the preference. **Changes → Open** returns to it even after you reconnect power. You can also press Ctrl+F and search for **Pause on battery**.

| Turning off automatic pause | Returning from Changes while plugged in |
| --- | --- |
| [![Saved and Undo both say Pause on battery](battery-saved.png)](battery-saved.png) | [![Widget glass opens the shared switch under Customize finish](battery-open.png)](battery-open.png) |

### When text gets lost in the wallpaper

On **Slow morning**, a bright reflection runs through the Calendar sample. Turn on **Appearance → Materials → Easier to read** to give the text a background, including when Calendar shares Daily overview. Turning it off brings back your own choice of background.

| Transparent Daily overview | Easier to read |
| --- | --- |
| [![The meeting names overlap a bright reflection on the water](calendar-transparent.png)](calendar-transparent.png) | [![A dark translucent backing separates the sample meetings from the lake](calendar-readable.png)](calendar-readable.png) |

### On dark and bright wallpapers

The music player and timer use the same Prism finish in both samples. These are offscreen Vulkan draws. Both GPUs ran both tests.

| Ocean on AMD Radeon | Sand on NVIDIA GeForce |
| --- | --- |
| [![Music and Focus on dark blue ocean wallpaper](prism-ocean.png)](prism-ocean.png) | [![The same Music and Focus cards on bright dunes](prism-sand.png)](prism-sand.png) |

## Capture notes

- The desktop captures use a nested COSMIC compositor, the Islands panel host, COSMIC applets, the background service and a source build of Halcyon. Settings ran on a second virtual output. The media player, test profile and desktop configuration were isolated.
- For the glass captures a private test bus reported a ready, unlocked session on external power. This allowed the real desktop lens to run inside the isolated session. The [panel alignment test](../../DESIGN-AUDIT.md#fitting-the-actual-panel-and-dock) changes only refraction and measures the affected pixels.
- The Settings pairs are Wayland window captures with sample content. The **Fixture · desktop** indicator identifies a desktop settings tree created for the walkthrough. Empty app lists in that fixture stay empty.
- The one-part and five-part reviews, dock material, grouped panel and standalone Messages pictures come from tests of the native renderer. Their data is synthetic. These are development captures, including separate runs at different times. They have no added UI, captions or simulated effects.
