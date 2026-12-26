# Halcyon desktop experience

Reviewed 14 December 2026. All six changes received a native interaction check and a second design pass. The scores are engineering and design self-reviews. There has been no user study.

| Step | What a person should be able to do | Progress | Review |
| --- | --- | --- | --- |
| 1. [Edit widgets in place](#1-edit-widgets-in-place) | Change a widget’s appearance, content, size or position from the desktop and undo a mistake. | Reviewed | 9/10 |
| 2. [Appearance](#2-appearance) | Find themes, materials, colors and typography. Tell which widgets inherit a change before applying it. | Reviewed | 9/10 |
| 3. [Interactive Home](#3-interactive-home) | Edit in one click, preview a look on the current arrangement, compare and move widgets without losing work. | Reviewed | 9/10 |
| 4. [Activity island](#4-activity-island) | Choose Essential, Balanced or Everything and try music, a meeting, a notification and a file transfer safely. | Reviewed | 9/10 |
| 5. [Find my widget](#5-find-my-widget) | See why a widget is missing, find its display or take the right recovery action. | Reviewed | 9/10 |
| 6. [Visual feedback](#6-visual-feedback) | See smooth resizing, changing finishes, coordinated theme transitions, wallpaper accents and subtle pointer feedback. | Reviewed | 9/10 |

The [follow-up design audit](DESIGN-AUDIT.md) covers first launch, displays, Settings and a complete desktop look. The [walkthrough](screenshots/atelier/README.md) shows the changes in running windows.

## Try the changes

Start with a visible Clock. If it is missing, use the action beside it in **Widgets**.

1. **Edit in place.** Right-click the time and choose **Edit widget…**. Pick **Polished**, then **Undo**. Under **Content**, toggle **Date** and choose **Undo content**.
2. **Check who shares a finish.** Open **Appearance → Backgrounds**. Check which widgets follow the shared background. Open Weather’s own glass controls to see the difference in scope.
3. **Try a theme.** On **Home**, drag Clock and undo the move. Select **Racing Orange**, use **Hold to compare**, then cancel. Neither preview should change your saved theme.
4. **Try the island.** In **Activity island**, pause the sample song or join the sample meeting. Both are local. Choosing a different preset saves it immediately. Use **Undo** to restore your sources.
5. **Find a widget.** In **Widgets**, click Clock and choose **Find it**. The clock should appear briefly over Settings, then return to its original layer. If Weather needs a city, click it, choose **Set up** and start typing.
6. **Check motion and colors.** On a widget, open **Edit widget… → Size & move**, try a size and undo it in Arrange. With reduced motion the size should change immediately. In **Colors & fonts**, open **Accent color** to follow the wallpaper or keep one of its colors.

The captures use Halcyon’s own renderer with sample data. The COSMIC captures use an isolated desktop and temporary preferences. The app windows, widgets and controls in those images are running instances.

## How to review

Score each dimension from 0 to 2. Give 2 for a convincing result with evidence, 1 for a working result with a specific limitation, 0 for a missing or unreliable outcome.

- **Clarity** — A person can find the action and predict its effect.
- **Interaction** — The action works in context, including the relevant keyboard or pointer paths.
- **Visual quality** — Inspect native renders for contrast, hierarchy, fit and clipping at compact and larger sizes.
- **Recovery** — Preserve existing preferences and provide an appropriate way back, including cancellation or Undo.
- **Efficiency and access** — Avoid unnecessary background work and respect reduced motion, focus and existing desktop conventions.

The acceptance threshold is 9/10 with no broken primary path. Record the weakness found, the change it led to, the verification and any remaining limitations. Recheck earlier steps when later work touches them.

## 1. Edit widgets in place

Baseline — Music has a finish editor. Most other widget menus send the user to Settings. Preserve the existing Projects checkout actions, Music sharing, menu positioning and arrangement controls.

**9/10** — Clarity 2, interaction 2, visual quality 2, recovery 2, efficiency and access 1.

Right-click any desktop widget and choose **Edit widget…**. Appearance changes only the selected widget until you copy the finish. Content exposes the relevant switches. Size & move starts Arrange on the widget’s display for a preset, a custom size or a move. The normal Done, Undo and cancellation paths apply.

The first review found low-contrast text in the dark popup, a scrollbar over Calendar switches, too much empty space on simple widgets and a focus scope specific to Music. The revised popup uses theme ink, whole labeled toggles, a shorter Content pane for short lists and a shared focus scope. A private override keeps its named finish underneath. A conflicting external edit blocks a stale Undo.

77 focused tests passed, including all 14 widget menus and their configuration keys, named finish recovery, size presets, keyboard cancellation and display arrangement. Native light and dark captures are below. Keyboard and popup placement still merit a hands-on check with several physical monitors and a screen reader.

A compositor test found a crash on older Wayland servers when the editor resized a popup. The menu and editor now share a fixed surface and the visible panel adapts within it. Arrow keys and Enter reach the editor. The time on a bare clock is a right-click target and its unused margins pass clicks through. To restore full click-through for clock faces, use **Clock → Pass clicks through clock faces**. The seven faces, keyboard operation, dismissal, connected display labels and the saved preference have regression coverage.

The Widgets page now explains both ways to edit. When widgets are hidden or stopped the hint points to the preview alone. The compact and wide tests check that it fits and that the desktop shortcut disappears in both unavailable states.

[Clock menu in COSMIC](screenshots/desktop-experience/wayland-cc-keyboard-menu.png) · [Keyboard selection](screenshots/desktop-experience/wayland-cc-keyboard-edit.png)

[Appearance](screenshots/desktop-experience/music-finish-on-desktop.png) · [Fine-tune](screenshots/desktop-experience/edit-weather-tune.png) · [Calendar content](screenshots/desktop-experience/edit-calendar-content.png) · [Projects content](screenshots/desktop-experience/edit-projects-content.png) · [Size & move](screenshots/desktop-experience/edit-weather-layout.png)

## 2. Appearance

Baseline — “Glass and transparency”, “Widget glass” and “Glass finish” take different routes. Keep existing settings and links working while bringing related decisions together.

**9/10** — Clarity 2, interaction 2, visual quality 2, recovery 2, efficiency and access 1.

Appearance starts with Themes, Materials and Colors & typography. On a compact display the four smaller cards fit in two rows. Materials shows its scope, live samples and which visible widgets have a separate glass finish. Each widget page shows its own source. Colors & typography shows the current accent and opens the coordinated palette. Back restores the type page.

The first pass exposed search regressions for “icons” and “widget colors”. The corrected search keeps the former titles as shortcuts, favors matching controls over incidental category matches and still finds “desktop icons” separately. The widgets list now has a single Materials row. “Widget glass” remains a searchable detail of that destination. The existing preview, conflict and Undo behavior is shared by every entry point.

The inherited finish summary follows saved visibility, so a widget hidden temporarily by another window can still be in the list. The shared accent picker stays in Themes to keep a single draft across widgets and COSMIC. 25 focused navigation and appearance tests passed, along with the two screen-wide search index checks.

Following a desktop edit into Settings exposed a scope mismatch. Opening Glass finish from a widget now edits just that widget. **Follow** restores its linked or shared finish. Saved finishes and shared glass remain separate choices. The Weather test changes a tint, confirms Clock still uses Studio, restores the link, undoes that change and saves a copy. It also undoes the copy with the editor open. The editor offers a way back without silently switching to the shared target. Local edits leave snow and other wallpaper effects alone.

In COSMIC, a first visit to Materials from Clock could show gray samples until the pointer moved. Settings now fits the cached scene into 960 × 540, below the renderer’s asynchronous upload threshold. This uses 44% less pixel memory than 1280 × 720. Clock preserves other display shapes within the same budget. The desktop wallpaper, source decode and exports keep their existing resolution. The GPU regression check requires the scene on the first frame. The worker output and 500 screen shapes have automated checks.

The optimized build also passed the original Clock → Appearance → Materials sequence in COSMIC. The picture was visible with the pointer left still over the page. Four sampled points that all showed the same gray before the fix now showed different wallpaper colors immediately.

[First visit to Materials](screenshots/desktop-experience/wayland-cc-cold-release.png) · [Weather only](screenshots/desktop-experience/finish-scope-weather.png) · [Compact Appearance](screenshots/desktop-experience/appearance-directory-compact.png) · [Finish ownership](screenshots/desktop-experience/appearance-inheritance.png) · [Colors & typography](screenshots/desktop-experience/appearance-type.png)

## 3. Interactive Home

Baseline — A widget opens on the first click, but a panel or dock needs another click. Keep wallpaper and layout edits reversible. Preserve keyboard access to small targets.

**9/10** — Clarity 2, interaction 2, visual quality 1, recovery 2, efficiency and access 2.

Click a panel, dock, widget or empty wallpaper to open its editor. Pointer hover names the target. Drag a widget to place it, press Escape or release outside to cancel, or Undo after the drop. Buttons still accept keyboard activation. The three starter looks use the current layout, pane links and eligible theme fields. Hold to compare temporarily brings the original back. Review changes leads to the normal theme review.

The first screenshots showed clipped starter choices in the compact window and a cyan sample window on Racing Orange. The compact choices now sit beside the desktop, and the window projects the matching COSMIC colors. The miniature still illustrates applets, time and widget content with sample data. It does not capture open applications.

11 focused tests passed. Native input checked one-click navigation, a move with Undo, canceled gestures, three looks, compare and review. Reading the settings file before and after the previews confirmed no saved changes.

In a compact COSMIC window, the sample Files window covered the center of the clock. Home now gives more space to the desktop and finds a clear spot for the sample. It stays still during a drag and yields to real widgets if there is no free space. The same clock can be grabbed by its center and dropped on the other side of the preview. In the live session, Undo restored both coordinates exactly. Holding Compare and canceling Racing Orange preserved the settings file byte for byte.

[Home in COSMIC](screenshots/desktop-experience/wayland-prod-home-wide.png) · [Hover over Clock](screenshots/desktop-experience/wayland-cc-home-discover.png) · [Drop and undo](screenshots/desktop-experience/wayland-cc-home-dropped.png) · [Preview Racing Orange](screenshots/desktop-experience/wayland-cc-home-racing.png) · [See the original](screenshots/desktop-experience/wayland-cc-home-compare.png)

[Panel target](screenshots/desktop-experience/home-820x600-dark-desktop-panel.png) · [Theme preview](screenshots/desktop-experience/home-preview-racing-orange.png) · [Hold to compare](screenshots/desktop-experience/home-compare-current.png) · [Compact Home](screenshots/desktop-experience/home-preview-compact.png)

## 4. Activity island

Baseline — A long list of switches and a static picture make it hard to predict the result. Examples must stay local and must never trigger real notifications, calls, meetings or file transfers.

**9/10** — Clarity 2, interaction 1, visual quality 2, recovery 2, efficiency and access 2.

Essential keeps music, timers and battery and privacy indicators. Balanced adds the shelf, meetings, notifications, devices and updates. Everything adds the remaining system sources. The individual controls stay available in four groups. All presets leave phone access, reminder time, style, per-app rules, popup preferences and notification text alone. A change to the sources can show **Custom sources**. Each preset has a single Undo.

The first review caught a crowded compact preview, outside clicks that could dismiss the example and a warning about an optional panel on an otherwise working standard panel. The revised layout puts the four samples beside the actual Activity island renderer, shows a way to turn on a missing source and distinguishes the optional panel from applet placement.

110 tests passed. Native clicks covered transport, meeting time and Join, hidden notification text, dismiss and replay, transfer progress, source recovery and Undo. Playing with examples left the settings file byte-for-byte unchanged. The preview starts with the selected card open for inspection. It simulates controls locally, describes automatic reveals and explains external actions such as Join. It has no running service, file shelf, subscriptions or live popup timing.

A second pass with a real pointer in COSMIC checked all four samples and the Essential preset. The meeting’s **Join** button explained its effect locally. Samples left the settings file unchanged. Selecting Essential changed eight source flags in the test configuration. Undo restored the original values. The preset heading now says **Saves immediately**. When a source is off, the sample explains that enabling it changes saved settings.

[Compact player](screenshots/desktop-experience/island-preview-compact.png) · [15-minute reminder](screenshots/desktop-experience/island-preview-meeting.png) · [Private notification](screenshots/desktop-experience/island-notification-private.png) · [Source switched off](screenshots/desktop-experience/island-preview-off.png)

## 5. Find my widget

Baseline — “Show widgets” can be on while widgets are stopped. Distinguish the service, visibility, missing data, grouped widgets and display placement.

**9/10** — Clarity 2, interaction 2, visual quality 2, recovery 2, efficiency and access 1.

The Widgets list and each detail page explain what is running and where. Locate briefly outlines the actual card, including a section’s Daily overview host. When appropriate the action becomes Show, Start, Retry, Set up, Arrange or Recover. Recover uses the available display while remembering the preferred display. Undo restores the original disconnected-display behavior.

The first review found uneven action columns, a clipped recovery label, repeated group names and a highlight that needed to work for individual cards in a shared column. The revised view keeps switches aligned and makes space for the recovery action. Updates use the existing layout snapshot. Provider readiness is published only on change and carries no message text, account or file details.

44 focused checks passed, including search, toggling, recovery and Undo with simulated display removal, a city search, grouped cards, and a desktop render with timed highlight removal. Locate requests a highlight without writing settings or starting a stopped service. Testing under nested COSMIC confirmed the real card comes forward over Settings and then returns to the desktop. Switching a virtual output off and on restored the assigned widget with no change to the settings file. No physical monitor was disconnected.

Settings also checks the existing widgets lock when the user service is off. A manually launched copy now offers Locate. A stale lock file no longer counts as a running process. Eight additional integration checks covered these cases and Home.

Weather now centers one **Choose your city** action on the empty card. Short cards omit the cloud to keep the action readable. The preview uses the same layout and leaves clicks to its host. The clock also strengthens its date and AM/PM text as its glass becomes more transparent. Twenty checks covered the revised widgets, including empty Weather cards from 360 × 96 to 610 × 310.

Clicking **Choose your city** used to open a sample above an offscreen search field. An automatic scroll passed the native test but a new COSMIC window could reset the scroll before the first keystroke. When the city is missing, Location now appears before the sample. Focus waits for the first frame. Opening an existing window reuses the city search action. The usual layout returns after setup. Ten checks passed, including an explicit scroll reset. In the optimized desktop build, typing went into the visible field on both a cold and a warm launch. Back returned to Home and the test left the settings file unchanged.

[City field at compact size](screenshots/desktop-experience/widget-weather-city.png) · [Weather from Home](screenshots/desktop-experience/wayland-prod-weather-wide.png)

[Locate Clock in COSMIC](screenshots/desktop-experience/wayland-cosmic-locate-click.png) · [Weather setup](screenshots/desktop-experience/weather-setup-220.png) · [Weather on glass](screenshots/desktop-experience/wayland-prod-card-weather.png) · [Clock on glass](screenshots/desktop-experience/wayland-prod-card-clock.png)

[Status and actions](screenshots/desktop-experience/widget-recovery-compact.png) · [Disconnected display](screenshots/desktop-experience/widget-recovery-disconnected.png) · [Grouped Clock](screenshots/desktop-experience/widget-recovery-on-page.png) · [Locate Projects](screenshots/desktop-experience/widget-locate-in-column.png)

## 6. Visual feedback

Baseline — Keep static surfaces at rest. Check the reduced-motion path, interruption, preview cancellation, contrast and frame scheduling.

**9/10** — Clarity 2, interaction 2, visual quality 2, recovery 2, efficiency and access 1.

In Arrange, a direct drag follows the pointer. Keyboard changes, presets and Undo settle in 145 ms. A 210 ms transition coordinates the palette, corners and glass on Halcyon widgets, including widgets with their own finish. Navigation and tiles have distinct hover, press and focus states. In Colors & typography, open Accent color to follow the wallpaper or keep a named color after the picture changes.

Review caught an abrupt change of glass mode, a tight accent row at compact widths and a risk of losing text contrast between light and dark themes. The shader now blends the optical effects. The controls show their actual colors, and the text retains contrast throughout the transition. Reversing an edit starts from the last visible frame. Disabling motion stops ongoing movement. The animation clock stops when the last edit settles. It does not write settings or request a new wallpaper analysis on each frame.

66 focused checks passed, including native resizing, color suggestions, neutral and single-color wallpapers, Undo, keyboard use, interrupted edits, contrast and reduced motion. Five additional checks ran the shader on Mesa’s software Vulkan driver. The examples below use a test wallpaper and sample messages. Timing on physical GPUs and across separately managed COSMIC surfaces such as the wallpaper and panel still needs a hardware check.

A second review at 820 × 600 found a gap under the desktop preview. The color palettes now sit level with that preview. Dock layout and Panel layout share a row below them. Ten follow-up checks passed, including measured alignment in compact and wide windows.

The final keyboard and search review exposed missing focus stops for Home and widget recovery actions, two content preferences without an Undo owner and no search target for fixed wallpaper colors. The new controls have names, keyboard actions and search targets. Hiding device names also gives the rings more space.

[Compact Themes](screenshots/desktop-experience/theme-palette-layout-1.png) · [Color entry](screenshots/desktop-experience/wallpaper-colors-entry.png) · [Keep or follow a color](screenshots/desktop-experience/wallpaper-accents-4.png) · [Smoked](screenshots/desktop-experience/glass-transition-smoked.png) · [Halfway](screenshots/desktop-experience/glass-transition-half.png) · [Polished](screenshots/desktop-experience/glass-transition-polished.png)

## Integration check

The integration pass used an isolated home directory, a private session bus, two virtual Wayland outputs and a nested COSMIC session. It exercised an older Wayland popup protocol as well as the COSMIC desktop. All settings and display changes were confined to that environment.

An integration run exposed a regression in the image worker. Settings needs 960 × 540 previews but sharing still sends 1280 × 720 images. The worker now validates each against its own dimensions. The seven follow-up checks passed, including a full-size PNG round trip, cancellation and a confined save that left the desktop intact.

The optimized application built successfully with compiler warnings. The final serial run passed **2,500 app tests with zero failures** in 675 seconds. It ignored 39 tests. The focused checks listed above overlap the full suite and are not added to its total.

The supporting suites passed 620 checks across the dock core (12), JavaScript services (97) and Python tooling (511). The Python suites skipped another 18. Desktop entry and AppStream validation passed, with one pedantic AppStream note.

The 23 capture and shader checks passed on the final build. Four of the ignored renderer and responsiveness diagnostics also passed when selected separately. Mesa Lavapipe handled Vulkan. Screen-reader behavior, physical display hot-plugging and frame pacing on discrete GPUs remain unverified.

With Clock and unconfigured Weather visible and Materials idle, the widgets process used 0.01 CPU seconds in 19.53 seconds. Settings used less than one measurable 0.01-second tick. No configuration write occurred. This short check for a runaway animation loop excludes the compositor and other processes.

### Checks for the next release

- [ ] On a physical two-display setup, open the editor near a screen edge. Check focus and dismissal, unplug the assigned display, recover the widget and reconnect the display.
- [ ] With a screen reader, verify that keyboard focus announces each widget’s name, setting state and recovery action.
- [ ] On a hardware GPU, interrupt a theme change and resize a widget. Check frame pacing, reduced motion and that idle rendering stops.
- [ ] When this ships, update the released instructions in README section 7 to point to **Appearance → Backgrounds** and **Edit widget…** on any widget.

### Reproduce the main checks

Run the optimized suite serially. Some checks put a real time limit on isolated wallpaper workers. On Linux with Mesa Lavapipe installed, the optional GPU checks also work without a physical GPU.

~~~sh
cargo +1.93.0 build --release --offline --locked
HALCYON_RAIN_GPU_TEST=1 WGPU_BACKEND=vulkan cargo +1.93.0 test --release --offline --locked -- --test-threads=1
cargo +1.93.0 test --offline --locked --manifest-path companion/dock-islands-core/Cargo.toml
~~~

For the native layout screenshots, set `DESKTOP_CARDS_LAYOUT_EVIDENCE` to an empty output directory before the test run. The separately captured COSMIC windows came from the interactive checks above.

The main suite skips opt-in diagnostics and private worker entry points. Select the four noninteractive diagnostics separately with the same Vulkan backend.

~~~sh
WGPU_BACKEND=vulkan cargo +1.93.0 test --release --offline --locked -- --ignored --test-threads=1 --nocapture measure_island_renderers responsiveness_probe rendering_probe gpu_images_draw_on_a_fresh_renderer
~~~
