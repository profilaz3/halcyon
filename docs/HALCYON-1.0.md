# Halcyon V1 release tracker

Someone should be able to try a desktop, make it theirs and get back to it
after an update or a change of monitor. The other test is daily use. Can
someone glance at an activity, act on it and get back to work without
losing their place?

**20 December.** Items 01 through 13 passed local review. Items 15 through 24 passed
[focused local checks](#next-desktop-work-19-december) in the development
build. [Settings and screen sharing](#settings-and-screen-sharing-20-december)
passed local checks and are installed on this system. The
[daily use review](#daily-use-review-20-december) tracks the five follow-ups,
their local installation and the physical checks still open. The
[optimization review](#optimization-review-20-december) records the local
installation, desktop costs and interaction timings on this workstation.
The [0.9.9 release checks](releases/0.9.9-acceptance.md) cover the current
packages. The [0.9.5 checks](releases/0.9.5-acceptance.md) include two clean
Pop!_OS logins and the update tests. Check the
[release decision](#release-decision) before scheduling V1.

## Working agreement

**First and between features, check free space.** Remove obsolete Halcyon
build outputs, duplicate test fixtures and disposable caches. Reuse one
current build cache. Keep source, local edits, personal files, active jobs,
signing material, release evidence and anything needed to continue. Record
the space recovered below. Never purge a user's setup.

Use this file for handoffs. Work down the list. For each item, check what
already exists, build the shortest useful interaction, inspect real small
and wide renders, try failure and recovery, refine, then record evidence.
Mark **Reviewed** only after the interaction works and scores at least 9/10
for clarity, appearance and control. **Ready** also needs the relevant
hardware or desktop checks. Keep unverified claims visible.

## V1 scope, agreed 19 December

The [V1 widget guide](WIDGETS.md) covers first use, shortcuts and local data.

| ID | Goal and acceptance check | Status |
| --- | --- | --- |
| 00 | Reclaim disk space before building. Record initial and final free space and repeat the check between features. | Complete |
| 01 | **Activity Island**. Keep a quiet glance in the panel. Hover for a forgiving peek, click for a roomy view that stays open. Fit content to the display, keep controls steady as the view grows, and return home in one step. Test diagonal pointer travel, interrupted animations, keyboard, reduced motion and both panel hosts. | Reviewed |
| 02 | **Widget stacks**. Drop one widget onto another to share a slot. Use the full card, choose pages from the right edge, swipe, scroll or use the keyboard. Unstack without losing settings. Optional automatic selection can surface Music when playback starts. Manual choices win. | Reviewed |
| 03 | **Live Activities**. Discover real progress from existing notifications, launcher signals, transfers and suitable local sources. Deduplicate, show running, finished and failed work, link back where possible and respect privacy. No required developer integration or new public API. | Reviewed |
| 04 | **Dock**. Give grouped windows a usable chooser with previews where available, keyboard switching, relevant actions, transfer progress and theme-aware running marks. Magnification follows the pointer smoothly and settles at idle. | Reviewed |
| 05 | **Audio Mixer**. Control app volumes, mute, microphone and output from one card. Handle unplugging, inactive streams and unavailable audio without moving the wrong slider. | Reviewed |
| 06 | **Storage**. Show mounted disks, free space and large folders on demand. Let people inspect candidates safely before any cleanup. Never scan continuously or remove personal data automatically. | Reviewed |
| 07 | **GitHub**. A separate widget for contributions, repositories, pull requests and checks. Make the next action obvious. Handle offline, rate limits and private access. Keep Projects and its local editor, terminal and resume actions until a replacement preserves those workflows and old setups. | Reviewed |
| 08 | **Network**. Show upload and download history, interface and connection quality. Make any active latency probe explicit. Label gaps and the period covered by traffic totals. | Reviewed |
| 09 | **Clipboard**. Opt-in, local recent text, links and images with copy, remove, pause and clear. Exclude sensitive formats, bound retention and hide previews while locked. Explain unsupported sessions. | Reviewed |
| 10 | **Countdown**. Choose a dated event, see remaining time and a clear ending. Handle local dates, time changes and editing. Avoid a per-second timer for distant dates. | Reviewed |
| 11 | **Habits**. Check off today's small list, see a readable streak and undo a mistaken tap. Keep history local and handle midnight and missed days. | Reviewed |
| 12 | **Living themes**. Compare 27 styles on the current or suggested wallpaper. Tune tint independently of opacity, keep custom card settings or use style defaults, and undo one combined change. Preserve contrast, manual choices, optional evening warmth and a quiet idle desktop. | Reviewed |
| 13 | **Workspace identities**. Associate a layout and look with a workspace. Switch without overwriting the previous setup, recover on reconnect and provide a simple off switch. Test Work, Personal and a widget-free Gaming space. | Reviewed |
| 14 | **Release check**. Repeat setup, recovery and upgrade checks below. Verify hidden widgets stop work, accessibility, performance, compatibility and package builds. Record outstanding issues before recommending release. | 0.9.5 package checks passed. V1 hardware and user checks remain open |

World Clock and Photo Frame are out of scope. Do not replace saved Projects
widgets or require anyone to install a Halcyon integration for progress.

## Next desktop work, 19 December

| ID | Goal and acceptance check | Status |
| --- | --- | --- |
| 15 | **Power in System Monitor**. Show battery state, watts and an estimate when hardware supplies enough information. Distinguish battery flow from wall consumption. Preserve saved orders. | Local checks passed |
| 16 | **Daily Briefing**. Show the local day, weather, next calendar event and reminders using existing sources. Offer a useful next action when a source is missing. | Local checks passed |
| 17 | **Quick Launch**. Make a compact grid of the apps, folders and web links a person chooses. Open them without shell evaluation. | Local checks passed |
| 18 | **Scratchpad**. Catch temporary text, links and pictures. Make removing an item easy and keep private contents out of shared looks. | Local checks passed |
| 19 | **Assisted widget design**. Investigate Linux widget creators. Let installed coding assistants propose a bounded native widget, preview it, refine it and use the normal save path. No generated programs. | Local checks passed |
| 20 | **Adaptive Glass**. Smoked Glass and Frosted Silk follow the wallpaper under each card. Keep labels readable when dragging, resizing or changing pictures. Preserve custom settings when opening retired finishes. | Local checks passed |
| 21 | **Visual editor**. Preview the actual arrangement, adjust card appearance, compare with the original and save or discard deliberately. Keep individual overrides and reusable looks. | Local checks passed |
| 22 | **Activity Island**. Act on completed downloads and screenshots, work with files in Shelf, join and manage calls, and expand music with artwork, progress and local lyrics. Preserve privacy and the original files. | Local checks passed |
| 23 | **Motion**. Coordinate transitions across widgets, Settings and Islands. Use bounded curves, continuous reversals and immediate input. Avoid springs and overshoot. Respect reduced motion. | Local checks passed |
| 24 | **Responsive widgets**. Give all 24 widgets readable layouts at small and large sizes. Let people reorder shortcuts and edit notes directly, reveal actions on demand and choose borderless backgrounds without losing their saved look. | Local checks passed |

## Settings and screen sharing, 20 December

| ID | Goal and acceptance check | Status |
| --- | --- | --- |
| 25 | **Settings**. Make the current desktop the focus of Home. Show active widgets and a searchable library before scrolling. Check both a compact window and a maximized one. | Local checks passed |
| 26 | **Appearance**. Keep one desktop preview in reach while choosing wallpaper, materials, palette and type. Make scope and the point of application clear. Preserve existing looks, comparison and undo. | Local checks passed |
| 27 | **Live editing**. Show the current draft wherever it is safe to do so. Test Countdown, shortcut order, the builder and private content. Keep invalid changes off the desktop. | Local checks passed |
| 28 | **Activity Island and Shelf**. Make the standard panel action obvious, separate optional floating groups and make file actions easier to use. Keep incoming and outgoing file workflows intact. | Local checks passed |
| 29 | **Dock and panel**. Reorder directly in the preview with clear targets, retaining keyboard control, review and cancellation. | Local checks passed |
| 30 | **First run**. Let someone keep their desktop and go straight to choosing widgets without applying a theme or replacing their bars. | Local checks passed |
| 31 | **Motion**. Make transitions respond immediately, reverse continuously and settle without springs. Verify reduced motion and idle behavior. | Local checks passed |
| 32 | **Screen sharing mode**. One shortcut masks sensitive Halcyon content and thumbnails. Keep time, timers and sound controls available, show how to exit and restore the session without losing work. | Local checks passed |

Only screen sharing is approved from the new feature proposals. Keep other
ideas outside this pass. Follow the space and verification checks above.

## 0.9.9 release review, 29 December

**0.9.9 passed the [package checks](releases/0.9.9-acceptance.md).**
The release brings updates back for people who removed Halcyon and installed
it again, gives each setting one place, and opens Settings sooner. Computers
that already lost their updates need this version by hand once. See the
[release notes](releases/0.9.9.md) for user-facing changes.

## 0.9.8 release review, 26 December

**0.9.8 passed the [package checks](releases/0.9.8-acceptance.md).**
The release puts Appearance on one page that applies each choice at once,
shortens the wording in Settings and setup, and starts Islands from every
place that offers it. Islands also starts after COSMIC was updated under a
running session, where 0.9.7 gave up after 26 seconds. See the
[release notes](releases/0.9.8.md) for user-facing changes.

## 0.9.7 release review, 24 December

**0.9.7 passed the [package checks](releases/0.9.7-acceptance.md).**
The release redraws Settings, switches Islands on without signing out and
adds crash reports that people choose to send. A last candidate still showed
a crash notice after the Islands switch in four of six runs on COSMIC 1.11.
The final packages showed none. See the [release notes](releases/0.9.7.md)
for user-facing changes.

## 0.9.5 release review, 21 December

**0.9.5 passed the [package checks](releases/0.9.5-acceptance.md).**
The release fixes a blocked Activity popup, missing first widget frames
and an Islands sign-in failure. Two clean Pop!_OS guests switched in both
directions. See the [release notes](releases/0.9.5.md) for user-facing changes.

**CI follow-up**

Fixed keyboard focus feedback on library cards and kept Appearance links
reachable during design recovery. The eight failing tests passed on AMD
and software rendering. We repeated the package checks and verified both
Islands sign-ins with the rebuilt application.

**Welcome and privacy follow-up**

- The [welcome screen](screenshots/098/welcome.png) shows only
  **Welcome to Halcyon** and the three setup actions over the purple wallpaper.
  Setup and Privacy show **Help improve Halcyon** with
  **Share usage data** beneath it. The information button explains the
  report. The catalog now names the current reporting service.
- Fixed clipped review text and a false placement warning on a crowded
  desktop. Checked both information states at 575 sizes. Verified keyboard
  search, AT-SPI, offline opt-out, 12 draft resumes and two 0.9.0 round trips.
- The same 251 Rust tests passed in both build modes, plus three optimized
  rendering and responsiveness checks. 142 Python and 24 JavaScript tests
  passed. One historical approval check still needs its original receipt.
- Cleanup recovered 6.21 GiB, bringing free space back to 34.43 GiB from
  28.22 GiB after testing. Kept the local3 review package, its evidence and
  the shared Cargo dependencies. The running install remains on 0.9.0.
- The local4 package matched the updated screenshot and passed both
  AT-SPI runs. Recheck the intermittent debug repaint delay before release.
  Removing temporary builds recovered 9.69 GiB and left 34.35 GiB free.

**Earlier candidate**

- Fixed an Activity Island crash while notifications change, update
  handoffs reported as failures, and panel setup controls hidden behind
  Undo. Checked 26 window sizes and all six links in **What’s new**.
- Passed 136 focused Rust checks in each build mode and 35 Python checks.
  On private desktops, 25 successive Settings exits across two scenarios
  finished cleanly. Setup resumed 12 times with the saved choices intact.
  The dock hid previews through a restart in screen sharing mode.
- Rehearsed fresh DEB installation and upgrades from 0.8.5 and 0.9.0.
  Reopened customized profiles and saved setup drafts in the older versions.
  Verify the active executable on machines with per-user installs.
- Removed temporary builds, extracted packages and duplicate captures.
  The final cleanup recovered 3.44 GiB. Free space was 21.66 GiB at the
  start of the review and about 21 GiB after cleanup. Kept the development
  DEB, local evidence and one reusable Cargo cache. The installed apps and
  user preferences stayed unchanged.

## Optimization review, 20 December

Compared the installed build `630656071` with the optimized release build
using the same layouts, scale, refresh intervals and animation settings.
These are local measurements on one workstation. The battery check
covers pause and resume behavior. Battery life was not measured.

| ID | Goal | Acceptance check | Status |
| --- | --- | --- | --- |
| 38 | **Desktop redraws** | Count each surface's submissions at rest, on a clock tick and on a sensor update. Unchanged cards should stay still. Recheck input, privacy, stacks, output changes and animation. | Locally verified |
| 39 | **CPU, graphics and memory** | Measure with tracing off. Compare a single widget, a populated desktop and an animated background. Verify readings and motion stay current. | Locally verified |
| 40 | **Everyday interactions** | Measure opening and using Settings and the Island. Follow bottlenecks that reproduce, verify responsiveness and check that resources settle after closing. | Measured locally |

### Optimization evidence

- **38.** On a private COSMIC desktop at 2560 × 1600 and 150% scale,
  eight Wayland surfaces submitted 416 buffers in 24 seconds with a
  one-second System Monitor interval. The same layout submitted 41 after
  [targeting repaints](adr/0039-desktop-redraws.md). After Snow went idle,
  a separate 24-second sample fell from 112 submissions to eight, one
  per new reading. The [display check](../scripts/native/display-recovery.py)
  now counts actual buffer attachments after startup. With tracing off,
  two runs per build in opposite orders averaged 1.38% of one CPU core
  before and 0.62% after for the desktop process, a 55% reduction.
  A quiet layout without the monitor stayed near 0.04% in both builds.
- **38, visibility.** Scrolling System Monitor out of a stack stopped
  its redraws. Returning to it resumed readings on the shared window.
  An enabled history graph keeps collecting samples in the background.
  In sharing mode only the public timer drew during five countdown
  ticks. Pause stopped updates and ending sharing restored the monitor.
  Attempts to open Peek or the drawer revealed no private content.
- **39, Snow.** On the integrated Radeon, GPU timestamp measurements of
  the effect alone improved across all 12 workloads. At 4K, median time
  fell from 2.98 to 1.64 ms and the 95th percentile from 3.30 to 1.93 ms.
  One pass draws the wallpaper, then only cells with potential flakes
  need shading. Tiny previews and the hourly crossfade still shade the
  full image. Of 75.7 million pixels in 50 fixed frames, six differed by
  more than two color levels. The largest difference was three out of 255.
  Stationary flakes matched exactly on a photographic background.
- **39, desktop.** Both builds animated at 30 fps, paused on battery and
  after inactivity, then resumed on power or pointer activity. In the
  active sample the desktop process used the graphics engine 3.73% of
  the time, down from 5.35%, and used 152 MiB of resident memory, down
  from 168 MiB. Without Snow the difference was about 3 MiB.
- **39, wallpaper.** The worker produced identical bytes in 12 matched
  cases. At 150%, the active display mode replaced the rounded 2× estimate.
  For the bundled Eclipse picture that meant 2560 × 1600 pixels in place
  of 3414 × 2134. Across three runs the median peak resident memory fell
  from 160 to 101 MiB and the median time from 379 to 249 ms. Horizontal
  and vertical gradients at that size took 28 ms, down from 185–197 ms.
  The diagonal gradient stayed around 182 ms. Worker limits are unchanged.
- **40.** In an isolated COSMIC session, the median time to the first
  Settings Home frame was 1.34 s before and 1.30 s after. Themes took
  1.46 s and 1.49 s. In a direct Sway session on the same GPU, Home
  took 382 and 370 ms. Traces showed repeated display and graphics
  queries during startup. With three Home launches and two Themes
  launches per session, these results do not establish a speedup.
  The Island took 191 ms from hover to the first popup frame in both
  builds, including the hover delay, across five trials each.
- **40, sustained use.** After ten rounds through Home, Overview and
  Appearance, Settings still held 59 file descriptors. Private dirty
  memory settled at 53.5 MiB by round five. Settings submitted no
  buffers during ten idle seconds or eight seconds behind the privacy
  mask. It closed cleanly with no preference changes. Normal transitions
  used four to seven frames and reduced motion used one or two. Both
  stopped at rest. Keyboard navigation and sharing passed at 820 × 638.
- **Verification.** Build and type checks passed, along with 116 focused
  Rust checks. Both tiny-skia and wgpu submitted five monitor frames and
  zero frames for the other three cards in the native display check.
  Two simulated outputs handled rotation, fractional scaling, disconnect
  and return. Setup passed accessibility checks at 1024 × 700 and
  1280 × 800. Physical hotplug and other GPUs remain unverified.
- **Local installation.** Backed up the previous executable. The desktop
  picked up the new build automatically. The collapsed Island remained
  on the old build for an unknown reason. Isolated panels picked up the
  change on their own when idle and after leaving an open popup. Tested
  a separate applet restart on both panel versions before reloading only
  the collapsed applet. Both components now run the verified release
  build. The panel, dock and open Settings window stayed running. All five
  settings and wallpaper files matched the pre-install checks. The open
  Settings window will use the new code when reopened.
- **Live check.** The desktop process averaged 0.68% of one core over
  an idle minute before installation. The first minute after the Island
  reload included active animation and averaged 2.04%. Activity dropped
  at the ten-minute idle deadline. The next full minute at rest averaged
  0.30%, with resident memory at 166 MiB versus 180 MiB before. Treat
  these as observations. Use the isolated runs above for comparisons.
- **Space.** Removed 8.09 GiB of temporary builds, incremental work and
  redundant captures over the course of the review. Free space was
  22.2 GiB at the start and 21.7 GiB after cleanup. Kept one reusable
  build cache, the previous installation and the test evidence.

## Daily use review, 20 December

Start from the locally installed build `569ce3b4e`. Check the same
workloads before and after. Record a failure, its fix and the independent
check below. Keep hardware and sign-in results separate from simulations.

| ID | Goal | Acceptance check | Status |
| --- | --- | --- | --- |
| 33 | **Updates without losing work** | Replace the executable while Settings is idle and during a draft, including a rebuild with the same version. Show which copy is running. Preserve edits, page, privacy mode and pending work. Handle a failed restart and retry. | Passed 8 isolated upgrade scenarios |
| 34 | **Displays** | Make the preview's display clear. Test different scales, rotation, output order, disconnection and return. Keep controls visible, respect each widget's fallback choice and recover the saved layout. | Virtual displays passed. Physical handoff open |
| 35 | **Performance** | Measure idle CPU, memory and wakeups in repeatable sessions. Find what keeps running with no input. Exercise active animation and repeated previews. Check that the work stops when hidden and still resumes on demand. | Measured on the same hardware. Physical latency open |
| 36 | **Recovery** | Check cold start, repeated launch, suspend and wake, panel and service loss, a crash and a broken display connection. Recover without duplicate windows, stale private content, lost settings or a restart loop. | Isolated sessions passed. Real login and sleep open |
| 37 | **Visual and interaction audit** | Inspect setup, Settings, widget editors and live surfaces at compact and large sizes. Test scaling, light and dark colors, longer text, keyboard focus, disabled states and reduced motion. Correct the failures and repeat the same views. | Native checks passed. Audible speech open |

### Daily use evidence

- **Baseline.** Both installed programs matched the previous checks.
  An older Settings window stayed open to preserve possible edits.
  Used isolated profiles for changes, simulated failures and screenshots.
  Installed only after checking the new binary in those sessions.
- **33, Settings handoff.** See [the decision](adr/0037-settings-restart.md).
  In a private COSMIC session, replace the executable with another copy
  bearing the same version. An untouched Home restarts once after 20
  seconds. Tab leaves the original process running. Switch to Countdown
  after opening Home and restart. Settings returns to Countdown. An
  invalid target leaves the window open for a successful retry. An
  incomplete installation also leaves the original window running.
- **33, work in progress.** Type an event, replace the build and turn
  screen sharing on and off. The field originally lost focus. It now
  accepts Enter after the privacy screen closes. A separate widget
  builder run restored the identical unapplied draft, kept the saved
  layout unchanged and returned maximized. This required waiting for the
  first frame. No typed text is included in the restart command.
- **34, virtual monitors.** Connect two 1920 × 1080 outputs. Mix 100% and
  150%, rotate one at 125%, disconnect, return at 175%, swap sides and
  repeat rapid disconnects. For each of two fallback policies all 11
  phases kept visible cards inside the usable area and separated. Original
  rectangles and the four saved preferences returned unchanged. Home
  incorrectly combined cards from both screens. A new control switches
  its preview independently of the default and per-widget assignments.
  Home now remembers the selected display even while it is disconnected.
  At 175%, two cards overlapped in Home even though they were separate on
  the desktop. Preview and drag now use the same fitted positions. The
  13-view walkthrough exposed an intermittent crash in the Wayland
  dispatcher as it read data for a retired layer. The [window runtime
  decision](adr/0038-wayland-surface-lifetime.md) explains the dependency
  update and shutdown behavior. The walkthrough covers 13 views plus
  eight repetitions of rotate, remove, reconnect at 175% and return to
  100%.
- **34, rapid reconnection.** Two further problems appeared when a
  monitor returned immediately. Rebuilding windows also recreated the
  clipboard worker, which could crash during output changes. Keep one
  clipboard for the display and retire only the old drop targets.
  Separately, a new set of window IDs canceled the input listener and
  could lose a queued display event. The compositor reported two screens
  while Halcyon still had one after 15 seconds. Keep the display and
  size listener independent of the input targets. The regression test
  queues the new display, replaces the window IDs, then polls the old
  listener. It previously got no message. It now gets the new display
  exactly once. The optimized build passed 240 unpaced reconnects on
  each renderer, plus 60 more on each with Wayland tracing enabled.
- **35, Folder.** A 60-second sample identified a watcher that woke
  frequently on the installed desktop. In an isolated session, reading a
  sibling file 600 times produced about 112 scheduled thread runs per
  second. An independent comparison of 1,000 opens found 1,000 callbacks
  through the old watcher and zero through the change-only watcher. The
  optimized desktop spent no measurable CPU time on either 600 reads
  inside the folder or 600 reads nearby. Writing an excluded file 240
  times reduced submitted buffers from 100 to zero and CPU use from
  3.72% to 0.83% of one core. Adding and renaming visible files still
  refreshed the card. Moving the folder away revealed its missing state
  and recreating it restored the listing.
- **35, clipboard.** In the same 16 monitor reconnects, the number of
  Wayland data device requests went from 49 to one. On COSMIC, drop a
  document from Files onto Shelf and verify its bytes after pasting it
  into Files and after dragging it out of Float Shelf. Both transfers
  passed. Scratchpad also copied both text and an image.
- **35, scheduling.** Use the earliest deadline on the monotonic and
  wall clocks. A change to the system clock interrupts the wait. Keep
  the previous 20-second limit only where the clock notification is
  unavailable. The combined display, layout and timer run passed 93 tests.
- **35, rendering cost.** Instrumenting the same 13-view walkthrough plus
  eight extra cycles counted 1,681 graphics surface configurations across
  299 window IDs. Reuse the existing buffers if the pixel size is the same.
  This reduced the count to 577. The compositor event and the toolkit size
  query also disagreed about rounding a one-pixel strip at 125%. Rounding
  both up reduced the count to 377. These are configuration calls during
  monitor changes. They do not measure frame rate.
- **35, first frame.** Compare the previous local executable and this
  build with fresh profiles on the same Radeon GPU. On nested COSMIC,
  median launch to first Home buffer went from 1,499 to 1,316 ms. Themes
  went from 1,613 to 1,412 ms. On Sway, Home went from 383 to 366 ms and
  Themes from 490 to 499 ms. Island hover to first popup went from 188 to
  193 ms on the standard panel. Each build had three Home starts and two
  Themes starts per session, plus five Island opens. The small samples
  and different compositor costs do not support a general speed claim.
- **35, repeated use.** On Radeon Vulkan with a 1280 × 860 nested COSMIC
  session, Settings on Home and the desktop each submitted zero buffers
  over 16 seconds. Desktop resident memory was 131.4 MiB with Home open
  versus 131.3 MiB before. Settings used 160.4 versus 160.1 MiB.
  Ten trips from Home to Widgets, Appearance and back kept 59 file
  descriptors open. Proportional memory rose from 107.5 to 109.5 MiB
  and settled at 109.4 MiB. No frames were submitted over ten more
  seconds. Saved appearance and layout were unchanged.
- **35, motion.** Nine page changes submitted 51 buffers with motion
  enabled and 17 with system reduced motion, with zero during either
  four-second idle sample. Median time between submissions was 32.2 ms
  in nested COSMIC and 15.4 ms on a direct virtual Sway display at 150%.
  These measurements include compositor pacing. They do not establish
  physical display latency.
- **35, animated wallpaper.** A 60-second desktop sample just after
  installation measured 4.13% of one core with Snow running. At the
  ten-minute idle timeout, CPU use fell to 0.55% over the next minute.
  The earlier idle reading was 0.66%. Scheduled thread runs fell from
  69.6 to 39.9 per second between those idle samples. Resident memory
  was 178.2 and 179.5 MiB respectively. Both the Dock and Activity Island
  recorded zero measurable CPU time in the last minute.
- **35, controlled comparison.** Repeat with the previous and installed
  builds in separate COSMIC sessions at 2560 × 1600, 150% scale. Show
  Glance, System Monitor, Devices and Folder. Snow ran at about 30 frames
  per second on both builds, using 4.23% and 3.90% of one core. Switching
  to battery stopped all snow submissions for 12 seconds. With a one-minute
  idle timeout, the animation stopped but widget updates still redrew
  the static background. Pointer movement restored 30 frames per second.
  These short samples compare the two animation states on this machine.
- **36, isolated recovery.** The companion passed 55 process, sign-in,
  restart, wake and display checks in a private process namespace. A
  private COSMIC session kept one desktop through five launch requests
  and one Settings window through page changes. Kill each test app in
  turn, relaunch and repeat. Sharing protection and preferences survived.
- **36, session services.** The original effects stopped on loss of the
  login service and missed its return. Watch for the service name to
  change. Start without a login service, add it, sleep, wake, lock,
  unlock and switch power sources. Then restart the login service, sleep
  and wake again, and restart the power service independently. Over 14
  phases the effect submitted zero frames in the seven inactive intervals
  and resumed in all seven active intervals. This uses controlled session
  signals. The user's machine stayed awake and signed in.
- **36, unfinished work.** Kill the separate Settings process after
  dragging part of a widget in the builder. A manual relaunch recovered
  the draft byte for byte. A same-version upgrade preserved it again and
  left the active design unchanged. On the Dock page the maximized window
  returned to the same controls after scrolling down and restarting.
  Of 660 sampled rows in the editor, 645 changed on scroll and none
  changed between the scrolled view and the restarted one.
- **36, display loss after reconnect.** The desktop crashed in a queued
  redraw after the display worker released its layer connection. Reproduced
  with software Vulkan in development and optimized builds. Retaining that
  connection on the UI thread fixed the crash. Five full runs of the
  [display regression](../scripts/native/display-recovery.py) passed on
  the optimized build with tiny-skia and wgpu. In ten separate COSMIC
  sessions on Radeon Vulkan, interrupt startup, maximization or return
  from screen sharing. Both processes reported the display loss and
  exited with status 1 within 31–130 ms. No panic or graphics validation
  errors appeared. A separate test still propagates genuine driver
  failures.
- **37, small and large windows.** In a 640 × 480 Settings window,
  Themes now gives its explanation its own line. The library uses the
  display numbers above it. Each editor keeps the full display name.
  Checked long Croatian titles and similar filenames, Paper cards on
  dark and light backgrounds and the selected Quick Launch shortcut.
  Selecting the third tile moved the outline and controls from Files to
  Terminal and left the saved list untouched. Folder symbols use the
  card's foreground even when the system theme has the opposite tone.
  Verify light mode before launching COSMIC. Changing the test file
  after startup initially left the window dark. A second run confirmed
  light mode through the desktop portal and the captured window.
- **37, keyboard and accessibility.** Ctrl+F, typing and a single
  Escape returned to Home. Previously the input lost focus and left
  the results open. Checked both sidebar widths. The [screen reader
  test](../scripts/native/setup-accessibility.py) passed at 1024 × 700
  and 1280 × 800. It reached the last option, resolved a disabled Next
  button, compared previews and resumed setup after closing.
- **33–37, installation.** All 226 focused app checks, the separate
  watcher measurement, three runtime tests and six installer tests
  passed. Checked 32 isolated scenarios plus the light session,
  clipboard, setup accessibility, direct display and timing runs. The
  per-user installer backed up and replaced only the main executable.
  The desktop and panel applet each moved to the new binary once and
  reconnected. The existing Dock kept its process. All five saved
  configuration, design and wallpaper files were byte-identical.
  An older Settings window predates the restart offer. Save its edits
  and reopen it once before relying on screen sharing.
- **00, cleanup.** Removed 20.65 GB of build outputs, temporary fixtures
  and diagnostics over several passes, including 7.49 GB after verifying
  the installation. This total counts files generated during testing.
  The filesystem had 26.50 GB free before this review and 24.00 GB free
  at the end. Kept one dependency cache, the previous installation backup,
  saved user data and the evidence needed to repeat the checks.

<details>
<summary>Feature decisions, test evidence and space recovered</summary>

## Decisions and evidence

- **25 through 31, Settings, 20 December.** See the [decision](adr/0036-screen-sharing-and-settings.md)
  and [editing guide](WIDGETS.md#preview-and-edit). Home opens on the current
  layout. The library keeps the order stable while changing visibility.
  First run can keep the existing desktop. Appearance uses one preview and
  reviews the edited parts together. Tried Outline on a Soft desktop and
  restored it with Undo. A bad Countdown date kept the last valid preview.
  Cancel, save with Enter and Undo each left the expected event on disk.
  In the builder, moved the clock below the date and back. Quick Launch
  preserved the drop target even when the pointer left immediately. Four
  moves and four undos restored the original order. Dropping outside
  cancelled the move. Tested direct applet moves across panel groups and
  a vertical dock. Checked interrupted motion and reduced motion.
- **32, [screen sharing](WIDGETS.md#screen-sharing-mode).** The shield and
  Ctrl+Shift+S work in Settings. A global binding is opt-in. Tested a
  private player, no player, a running timer, a protected Settings launch
  and a draft across a mode change. In isolated COSMIC sessions, dragged a
  file into Shelf from Files and preserved an edit through sharing with
  both panel layouts. The Halcyon magnifier closed open previews and
  showed numbered windows in both layouts. Wallpaper, other apps, system
  notifications and the stock dock remain outside [this protection](PRIVACY.md#screen-sharing-mode).
- **Window shutdown.** One Settings exit fault in the Wayland client
  library did not recur in 36 attempts before the worker change. Its cause
  remains unconfirmed. The worker now stops before its display is
  released. All 24 rapid closes and 12 regular closes exited cleanly on
  the final build. Separately, terminating a nested COSMIC session
  reproduced a loop of failed writes. Both processes now report
  disconnection and exit.
- **Local verification.** Checked the optimized application in isolated
  COSMIC sessions at 820 × 646 and 1280 × 860. The first sharing toggle
  could reposition a floating Settings window. Its page and draft
  survived. Confirmed Daily overview has a readable preview with its
  own transparent background in light and dark modes. The 201 focused
  app tests and ten follow-ups covered 202 distinct cases. The window
  event regression, ten dock tests and nine installer tests also passed.
  Leave the [hardware and release checks](#release-decision) open.
- **25 through 32, local installation.** All 222 focused tests and 19
  isolated COSMIC sessions passed. Backed up both executables and verified
  the running desktop, Activity Island and Halcyon magnifying dock against
  the installed build. Sharing mode was off. The configuration, saved look
  and wallpaper files were unchanged. Save any edits and restart older
  Settings windows before sharing. Cleanup removed 10.2 GB of temporary
  outputs over the course of this work. The drive had 26.7 GB available
  after installation.
- **24, desktop widgets, 20 December.** [Design decisions](adr/0035-widget-presentation.md)
  and [controls](WIDGETS.md#work-directly-on-the-desktop). A 365 × 66 Quick
  Launch fits eight icons. Drag between visible slots or use Alt and an
  arrow key. Scratchpad at 266 × 94 shows one entry with paging. Edit a
  visible single line of up to 2,000 characters. Longer clips, multiline
  text and images remain available to copy. The first touch reveals
  controls before they can remove an entry. In the visual editor, try
  Surfaces → Background → Borderless. Panel restores saved glass finishes.
  All 181 focused tests passed, including simulated touch, private
  previews, saving a look, applying it and undoing it. Inspected native
  previews of 24 widgets in seven sizes and styles. Rechecked three
  editor and preview cases using software Vulkan. Seven isolated COSMIC
  runs of the optimized build covered light, dark, compact and borderless
  layouts, drag cancellation, keyboard moves, copying, editing and undo.
  Verified the desktop and Island after installing locally. Layout,
  design and COSMIC wallpaper files were unchanged. Removed 8.4 GiB
  of temporary builds and superseded test captures. Free space went
  from 19.9 GiB before this work to 25.7 GiB after cleanup.
- **20 and 21, Settings backdrops, 19 December.** When COSMIC uses its
  default nebula or another Pop!_OS picture, show Focus or Paper behind
  Settings examples to suit the wallpaper contrast. Keep personal pictures
  and Halcyon looks. Wallpaper → System, Compare styles → My wallpaper,
  clock depth, contrast warnings and color matching use the real source.
  Tested identical pictures in a system folder and a personal folder,
  applying the system picture, switching contrast and fitting a portrait
  display. Checked the visual editor and glass controls at 820 and 1280 px.
  All 31 focused checks passed. One clock depth check missed the map on a
  parallel run and passed both serially and alongside the resize check on
  repeat. In isolated COSMIC sessions, Orion stayed on the desktop while
  the editor and widget pages used Focus. A light COSMIC picture showed
  Paper. The installed build kept a personal sunset intact. Verified the
  desktop and Activity Island picked up the update and the saved layout
  and wallpaper settings were unchanged. Cleared 5.30 GB of temporary
  builds. The drive had about 23 GiB free at the start and 20 GiB at the end.

- **20 and 21, 19 December.** Retired Liquid Glass from the widget menu,
  Settings, the visual editor and rendering. Older designs open as Smoked
  Glass. Shared, linked and individual choices keep their stored values.
  The two remaining adaptive previews show the full pane at 820 and
  1280 px. All 34 focused checks passed, covering saved looks, editing,
  undo, desktop menus and rendering on bright, dark and sunset pictures.
  In the sunset test, an old individual Quick Launch finish and a linked
  Scratchpad finish matched the Smoked Glass reference pixel for pixel.
  Both launching and copying worked. [Decision](adr/0031-adaptive-glass.md).
  The optimized editor also restored the exact draft on releasing Compare.
  Installed the updated executable locally and repeated the sunset check
  with the original shared finish. Verified the desktop and Activity Island
  loaded the update. The saved layout and wallpaper settings were unchanged.
  Two cleanup passes freed 5.41 GB of temporary test and release files.

- **19 December, local installation.** The last 94 focused Island checks
  passed. Repeated playback with the standard and Islands panels. Both
  released audio capture on pause, output selection and close. Rechecked
  the file tools, original screenshot preservation, meeting notes and
  simulated mute. Installed the optimized development build and matching
  magnifying dock in the user account. The package version remains 0.9.0.
  Verified both binaries, the running desktop and panel applets, an active
  v8 connection, and unchanged hashes for configuration, design and the
  three wallpaper settings. An existing Settings window can restart when
  the user is ready. No system panel restart or public release.
- **23, idle.** In an isolated session with desktop widgets hidden and a
  test song playing, observed the installed desktop and panel applet for
  eight seconds before opening the player and eight seconds after closing
  it. Both periods showed zero new Wayland buffers and no measurable CPU
  time for either process.
- **00, cleanup after installation.** Removed 9.27 GB of generated builds,
  intermediate objects and superseded test captures. Available space rose
  from 19.64 to 28.91 GB in this pass. Kept shared build dependencies,
  final evidence, source, settings and the installer's two recent backups.

- **23, native motion checks.** Compared the standard panel on disk, a
  private copy of the running panel and the Islands host. The optimized
  build passed 6, 6 and 12 expansion and collapse cycles respectively.
  Across 1,966 samples the edge never vanished or moved backwards. All
  48 surfaces closed. Separate captures covered opening, the large player,
  lyrics, returning to the small card, closing and reduced motion. The
  underlying desktop received a click directly below a hover preview.
- **Local upgrade rehearsal.** Four focused installer checks passed. In
  a temporary home, checked a first install, replacing both binaries and
  installing the same version again. Preserved previous program bytes,
  custom preferences and the existing service unit.

- **23, dock motion.** Six focused tests and both optimized dock runs
  passed. On the standard and Islands panels the test icon grew from
  24 to 35 px. Turning motion off held it at 32 px. Both processes used
  0.00 CPU seconds over four idle seconds. Checked preview refresh, focus,
  keyboard and wheel navigation, narrow and vertical layouts, completion
  and watcher shutdown. Removed 2.63 GiB of temporary dock build files.
- **16–18, live data and updates.** Opened a fixture app from Quick Launch,
  read the most recent Scratchpad entry back via Wayland, and showed two
  appointments from a local calendar file with a countdown and cached
  weather. 21 focused checks cover the small offline label and waiting to
  restart until temporary entries are cleared. The monitor showed 21.0 W
  AMD SoC on a full battery during that check.
- **20–21, regression checks.** 99 checks passed with software Vulkan,
  including contrast on bright, dark and sunset pictures. The separate
  export check passed for all 12 fixtures. Six checks also passed with
  hardware Vulkan on the AMD Radeon GPU. Verified the desktop running
  on that GPU with the panel's default software renderer.

- **23, window runtime.** A mapped Wayland resize reproduced a tiny-skia
  crash. Configuring after the final layout fixed it. The panel still
  briefly submitted its old buffer at the new size during two of twelve
  opens. A focused preview now keeps its own small surface while a child
  submits the first expanded frame. A bare compositor without a desktop
  client sends no focus change for a background click. Escape and Collapse
  still work. [Details](adr/0034-bounded-motion.md).
- **23, renderers.** The normal Radeon desktop and tiny-skia applet worked
  together. Software Vulkan also drew the panel popup. Forcing a hardware
  Vulkan applet inside the COSMIC panel's private display failed in the
  isolated test. Leave the applet on its default renderer.

- **15, plugged-in power.** The system's battery was full and reporting no flow. The AMD hwmon interface supplied live SoC power, including an 8.0 W sample in this session. The monitor uses that separately labeled number when battery watts are missing or idle. Fixtures cover two batteries, sleeping devices, primary device selection and average power. [Sensor coverage](adr/0029-power-and-personal-widgets.md).

- **22, expanded playback.** A private MPRIS player with a local track, cover and matching LRC file showed artwork, live bars and timed text. With two isolated PipeWire sinks, seeking reached 128 seconds and changing output returned to the same song and lines. The panel used one monitor while playing and none when paused, collapsed or choosing an output. Local lyrics read only on request. Streaming lyrics are unavailable. The combined motion and playback run passed 95 checks, plus the separate private audio checks.

- **21, comparison.** In a maximized 1280 × 860 Settings window, selected Quick Launch, changed Smoked Glass blur to 22 px and held Compare. The card pixels changed during the hold and returned exactly to the draft on release or on leaving the button. Wallpaper matching, Cards, Type and review left the desktop configuration unchanged.

- **22, meetings.** Tested the COSMIC popup against an isolated calendar event and simulated default input. Mute switched the simulated headset, the verified state changed to Unmute and Enter saved a typed line to the isolated Notes file. The first focused run passed 105 checks including the file actions. Private events expose no meeting controls. The real microphone was untouched.

- **22, files.** In an isolated COSMIC session with Files and the panel, dragged a file into Shelf, compressed it, extracted to a new folder, renamed that folder and checked the contents. Opt-in Screenshots saw a new 3840 × 2160 image. The arrow and box preview matched the drags, the edited PNG kept its dimensions and the source bytes stayed unchanged. The focused run passed 86 checks. Screenshots watches new PNG, JPEG and WebP files in Pictures/Screenshots. Sharing requires a connected device or an explicit drop.

- **21, Visual editor.** Open Themes → Visual editor or the editor inside an existing look. Select a card in the desktop picture, try its glass, adjust shared card style and type, pick or match the wallpaper colors, and hold to compare. Save and review use the existing studio. Checked real COSMIC selection and staging on Quick Launch, plus isolated Apply and Undo, stale picture results, compact controls, and the same collision resolution as the desktop.

- **20, Adaptive Glass.** Each card samples its own area of the wallpaper. Sampling is cached while the card remains still. Shared, linked and local choices use the same renderer. Checked switching finishes with identical slider values and the compact finish picker. The thumbnails come from the renderer.

- **19, assisted designs.** 37 focused checks covered eight native types,
  undo, rejection of executable fields and stale replies, response limits,
  timeout and cancellation. Codex 0.179.0 and Claude Code 2.1.353 returned
  designs from test services on isolated loopback with no model tools.
  Ran the COSMIC Builder with both installed tools, reviewed the clock,
  undid it, then pasted a second design. Neither draft changed the desktop.
  No online account was used. OpenCode was absent.
  [Decision and sources](adr/0030-assisted-widget-design.md).

- **18, first click.** Request keyboard focus on the initial Scratchpad
  press. A fresh COSMIC session accepted typing from the first click,
  copied the note to a second Wayland client, cleared it, and returned
  a pasted PNG byte for byte. Removed 955 MiB of superseded test binaries.

- **16–18, desktop tools.** 112 focused checks covered native rendering at
  three sizes, settings, data visibility, stacks, input, late results,
  private data and export boundaries. A disposable COSMIC session confirmed
  a real clipboard offer reached Scratchpad only after Paste. Simulated
  login state kept private items hidden before unlock. Quick Launch showed
  eight shortcuts and Daily Briefing offered weather and calendar setup
  beside an existing countdown. [Decision](adr/0029-power-and-personal-widgets.md).

- **15, Power.** An optional reading in System Monitor and the widget
  builder. 62 focused checks passed. With the battery full this laptop
  reported 100% charge, 91% health and no battery flow. Fixtures verified
  charging watts from current and voltage, discharge time, two packs,
  absent sensors and a 360 px desktop card. [Decision](adr/0029-power-and-personal-widgets.md).

- **00, 19 December.** Free space rose from 2.10 GB to 29.54 GB (decimal).
  Removed old Go compiler and lint caches, cached installers, stale Halcyon
  targets and 97 local release build artifacts. Kept test evidence, the 0.9
  installer for comparison and one shared Rust target. Other projects,
  application data and unrelated worktrees remain untouched.
- **00, between builds.** The dock runs retired 2.15 GB of debug and
  1.61 GB of regenerated release intermediates. Replaced duplicate screenshots
  and fixtures with final evidence. Clearing stale profile builds before
  the accessibility work recovered another 5.30 GB. After verification,
  clearing obsolete compiler output and extracted packages returned
  7.53 GB. Final free space was 32.8 GB. The build cache, optimized
  executable, current package and review evidence remain available.
- **00, after the Shelf and stack update.** Removing temporary builds
  and duplicate test captures recovered 7.37 GB, leaving 23.0 GB free.
  Retained the optimized executable, shared dependencies and evidence.
- **00, after wallpaper styles.** Clearing release intermediates, obsolete
  debug builds and duplicate captures recovered 7.33 GB, leaving 29.19 GB
  free. Kept the installed build, shared dependencies and final captures.
- **01, 03.** `abe7c068d` and `2c7e145b7`. Standard and Together passed
  diagonal travel, interrupted hover, click to stay open, outside dismissal
  and 15 rapid chooser/Escape cycles each. A stable popup surface fixed
  a resize crash. 232 focused tests plus isolated discovery and failure
  checks. The idle launcher observer recorded zero wakes in 12 seconds.
  Sources need a progress signal or recognized temporary download. Up to
  eight active jobs, two minutes of silence before expiry, six seconds
  for results. After `1e6b81931`, a failed transfer colors its own warning
  without making an unrelated task look broken. Verified in rendered pixels.
- **01, File shelf.** In isolated COSMIC sessions, Standard and Together
  both accepted successive folder and file drops from Files. Idle hover
  opened the saved items. Copy and paste preserved the original and the
  copied file matched byte for byte. Both panel hosts cancelled direct
  drags out of the popup. [Float Shelf](adr/0027-floating-shelf.md)
  (`e48da165e`) now starts the drag from a separate surface. Files received
  single files, folders and a mixed group. Escape, release outside a drop
  target and a second drag all worked. Removing a row on the island updated
  the floating list. Closing the window kept the session list intact.
- **02.** `c41f85be3`, `07a512820`, `25dfbd3fd`. 122 focused checks
  passed, including two input deadlines repeated under lower load. A nested
  COSMIC session kept one window across switches, edits and Unstack. A
  private MPRIS player surfaced Music and restored Focus on stop without
  changing the saved choice. In `fab9ebc09`, the page regained 34 logical
  pixels. The right-edge dots, swipe, Page Up and Page Down, scroll,
  Arrange and Unstack preserved the individual layouts. Simulated finger
  scrolling in both axes ignored jitter and momentum. Check physical
  trackpad and touchscreen feel before release.
- **01 and 02, local preview.** 74 focused tests and 14 isolated COSMIC runs
  passed with the new interactions, including reduced motion and pasting
  from both Shelf views. After installation the desktop service and island
  ran the same optimized build and connected on the v7 socket. Settings
  and both panel applet lists were unchanged. The development package
  below predates these changes.
- **04.** `12100be02`. Optimized applet, 19 tests and both hosts passed
  for previews, switching, progress, actions, light/dark and reduced motion.
  Zero measured CPU time in four idle seconds. On the stock panel, click the
  keyboard hint or header to focus keys. Islands accepts them immediately.
- **05–11.** `25dfbd3fd`, `2de01b80e`. See [local data decisions](adr/0022-personal-widgets.md).
  All start off. 21 native card views and Settings at 820 × 600 and
  1240 × 810 passed. The 20 standalone widgets fit the setup test.
  Visibility, validation, cancellation and stale responses are covered.
  A read-only check found disks, streams, network readings and public
  repository activity. Private accounts still need an authorized session.
- **05, 09.** A disposable PipeWire server verified real clicks, dragging,
  microphone mute, app volume and output changes. A private Wayland session
  caught a false copy confirmation. The data-control source now returns
  identical text and PNG bytes to another client. Lock, pause, remove,
  resume and clear passed with synthetic selections. Unmarked passwords
  can evade filtering. Clipboard history and previews start disabled.
- **07–11.** The GitHub editor keeps Projects intact. A simulated GitHub
  CLI covered private responses, rate limits and expired access. Network
  graphs leave gaps for missing samples. The Countdown checks cover
  local daylight saving changes. Personal editor visits stay out of usage
  reports. See [personal widget privacy](PRIVACY.md#personal-widgets).
- **12.** [Living themes](adr/0024-living-themes.md). 27 checks covered
  18 palettes, four accents, three opacity levels, contrast, reduced
  motion and per-widget glass. Evening warmth follows Day and Night,
  otherwise 19:00–07:00 local time. No new timer in the traced scenarios.
- **12, wallpaper styles.** [Widget tint and picture choices](adr/0028-wallpaper-styles.md).
  Ink, Mist, Edge, Orbit, Aurora, Signal, Folio Print, Soda and Air join
  the original 18 styles. 287 focused checks passed, including the two
  render exports, keyboard access to all styles and comparison windows
  from 640 × 540 to 1180 × 965. In isolated COSMIC sessions, Signal kept
  the wallpaper and layout. Aurora followed Night → Sunwake → Treeline
  at 79% tint with Settings closed. On the installed build, Undo restored
  the three wallpaper files and custom Dark glass cards. Quick changes
  preserved the layout and card settings. Orbit shows each GPU separately,
  including memory capacities below 1 GB.
- **13.** [Workspace identities](adr/0023-workspace-identities.md). 27
  checks plus Work → Personal → empty Gaming → Work on nested COSMIC.
  Returning preserved the file. Turning identities off restored the base.
  Arrange waits for Done or Cancel before switching. Both selectors
  stayed reachable by keyboard in compact Settings.
- **14.** 38 compatibility checks covered older looks, Clean desktop and
  Undo with [format 31](adr/0025-portable-widget-layouts.md). The new
  widgets share only layout and visibility. History, collection permission
  and personal preferences stay local. 19 setup and recovery checks passed.
- **Setup.** All 14 starter themes passed compact Review checks with
  and without a city, visible Music and a ready panel. Weather can be
  changed from Review. Leaving a widget out also leaves out its pending
  choices. The last screen links unfinished widgets to the right editor.
  See `0ccc61ee4`, `cc2a045c1` and `008126c07`. COSMIC gave the app
  an 852 × 532 tile. A shorter heading now keeps the privacy disclosure
  and relevant hints visible there. See `16fcd198d`.
- **Accessibility.** [Window runtime decision](adr/0026-window-accessibility.md).
  A private AT-SPI session found an empty frame and a crash on reopening.
  The pinned iced window runtime now sends the actual controls and routes
  actions by target. Orca's speech log identified buttons and toggle state
  with sound off. Still check speech and braille on a physical desktop.
- **Review scores.** For items marked Reviewed, clarity, appearance and
  control each scored at least 9/10 in the isolated interactions above.
  These are developer assessments. They do not represent user research.
- **Existing setups.** Add optional features with conservative defaults.
  Store personal selections locally and keep secrets, private content and
  machine-specific state out of shared themes. Reusing a widget's identity
  for another purpose would break saved layouts. Test old and partial files.
- **Baseline.** The built-in System monitor and new builder designs group
  CPU, Memory, Disk and GPU above Network and Uptime. Existing orders remain
  intact. Halcyon and Treeline covers reflect the new order. See
  `22d046a67` and `d4825a5fe`.

</details>

## Development package check, 19 December

**Local review only.** Build `49f6889a4` is an unsigned amd64 development
DEB. It conflicts with the stable package. We ran its extracted binaries.
It includes the dock, with no bundled Islands host or APT enrollment. Both
panel hosts were available separately. The build worktree keeps the
package, its SHA-256 file and `Halcyon-V1-review-49f6889a4.zip` under
`.task-100/v1/packages/`. The archive contains 33 screenshots and test results.

- **Package.** All 64 payload hashes matched. Desktop entries, AppStream,
  three manuals, 64 installation checks and 38 package policy checks
  passed. Lintian flagged existing reads of the dpkg database. The dock
  now ships stripped with its own manual.
- **Upgrade.** Going from 0.9.0 to the preview and back preserved an
  unfinished setup, opt-out and Notes. A second profile kept all nine
  files, including custom monitor order and panel configuration. Both
  original screens matched pixel for pixel on return.
- **Interaction.** All 89 interaction checks and 56 additional compatibility,
  privacy and display checks passed. AT-SPI read and activated controls
  at 1024 × 700 and 1280 × 800, including three reopens per size.
  With the service unavailable, keyboard retry kept focus and left
  all 68 files unchanged. Undo restored the previous settings and
  recorded the undo in the setup draft.
- **Idle.** In 30 seconds on nested COSMIC at 1280 × 800, the Ryzen 5
  5600H with software Vulkan recorded 0.46 CPU seconds and 323 MiB RSS
  on 0.9.0 Review, 0.49 and 234 MiB on preview Review, 0.35 and 275 MiB
  on Compare. No other build ran. These single samples cannot establish
  a performance gain.

<details>
<summary>Background from 0.9.0</summary>

## What we learned from 0.9.0

The [release](https://github.com/profilaz3/halcyon/releases/tag/v0.9.0) already
has a theme gallery, optional layouts, changes you can review and Undo. The
[package checks](releases/0.9.0-acceptance.md) cover fresh installs, upgrades
and switching panel hosts. These are a useful baseline for 1.0.

On 17 December 2026 we walked through Racing Orange on a 1280 × 800 nested
COSMIC desktop. With the initial Settings window, the last setup step showed
the proposed desktop in about 170 × 107 pixels. The separate Appearance review
showed it in about 256 × 160. Neither was large enough to tell which side the
weather details occupied or whether the widgets still left room for windows.
Holding the small picture in Appearance already showed the current layout.

The [anonymous reports](https://halcyon-reports.profilaz3.workers.dev/api/summary.json)
at the time covered 42 installations with detailed reports in 28 days.
Fourteen reported a panic and eleven an Islands refusal. The groups can
overlap. A caught panic need not close the app, and a refusal can protect an
unsupported desktop. Only two installations reported 0.9.0 in that sample.
Neither reported either event under that version. Reproduce problems before
assigning causes or making claims about the new release.

On a nested 1920 × 1080 COSMIC desktop at 150% scaling, the installed
0.9.0 package left the desktop blank. The top measuring strip can
report a thickness of 1.33 logical pixels. Halcyon accepted this as the
screen height and asked for one-pixel-high Clock, Calendar, Weather and
System windows. Prioritize the isolated display measurement fix for a
0.9.1 maintenance release. No change to the settings format is required.

The first run also exposed a misleading ending. In an isolated session
without a widget service, setup said the desktop was ready while reporting
that the widgets had failed to start. Undo restored the bar and theme
settings but could not confirm the service state either. A saved layout and
a working desktop need separate checks.

</details>

## Setup and release checklist

### 1. See the desktop before committing

- [x] Let people inspect a theme at window size from setup, Home and the
  Appearance review. Include a direct comparison with their current desktop.
- [x] Use the same draft, display, bar settings, widget selection and wallpaper
  as the small preview. Make the comparison usable without a mouse.
- [x] Exit to the same choices. Keep the desktop, sign-in preferences, pending
  changes and Undo history untouched. Label simulated content as a preview.

Open **Preview** from setup, or use the expand button next to a theme
on Home or in Appearance. **Compare** reveals the saved layout on the
left. Drag, press the arrow keys or use Home and End. **Back** or Escape
returns to the prior controls. The preview uses sample content and loads
one higher-resolution picture on demand. Closing it cancels the request.

### 2. Make every setup explain what will actually appear

Generate the summary from the same selected parts as the preview.
Keep the happy path short. Show a step only
when it changes what the person will see, and let them return to the same
draft. Never request location, start a player or switch panels just to
preview a theme.

| What the person chose | When extra help matters | What Review should offer |
| --- | --- | --- |
| Weather | No city selected | Choose a city or leave it for later |
| Music | No track loaded | Explain that Music appears when a track loads |
| Islands | Host change needed | Show when it takes effect and a way to keep the current panel |
| A full layout | Some cards cannot fit | Name the affected cards and offer Arrange or the current layout |
| One change to a theme | Other parts excluded | Leave unrelated setup instructions out |

- [x] Distinguish a saved layout from running widgets and a live Islands
  panel. When a widget operation fails after Apply or Undo, keep the error
  and a retry together. Retry just that operation. Check both widget startup
  and the sign-in preference before reporting success.
- [x] Review all starter themes with and without a running music player,
  a weather city and a compatible Islands host. For missing content, point
  to the relevant action from Review. Keep quiet when everything is ready.
- [ ] Verify the same recipe through first launch, Home and Appearance. Test
  keeping an existing layout, matching the cover and undoing both. Preserve
  Notes, private widget data, pinned apps and changes made outside Halcyon.
- [ ] Exercise both directions of the panel switch across sign-in, including
  cancellation and unsupported hosts. Distinguish a safe refusal from an
  unexpected failure. Give the user a useful next step in each case.

### 3. Keep a familiar desktop as displays change

- [x] Measure the width and height with their respective surfaces. Accept
  both dimensions from the full Arrange overlay and ignore a stale
  measurement strip in the runtime cache. Preserve the user's saved sizes
  and positions through fractional scale changes.
- [x] Check the free space beside other widgets, including narrow gaps a
  coarse grid misses. If a saved side stack would lose a card, move the
  stack within the desktop and shorten cards only as needed. Use each
  card's minimum height. Keep the saved layout intact when space returns.
  If the cards still cannot fit, keep the existing no-room guidance.
- [x] Keep the closed Arrange toolbar clear of the top card controls and
  the lower resize grips. Show dimensions beside their controls. Open
  tips and shortcuts on demand and let Escape dismiss them.
- [x] Preserve the unedited axis when snapping, moving or resizing a
  fitted card. Undo restores the original preference, including automatic
  sizing. Validate the saved file as well as the visible layout.
- [x] Check a virtual portrait output, a left dock and centered Islands.
  Return to landscape and verify all four cards stay in the usable area.
- [x] Disconnect and reconnect virtual displays at different scales.
  Verify fallback placement, hiding on disconnect, and exact restoration
  of both monitor assignments and visible rectangles.
- [ ] Walk a saved setup from a laptop to a physical external screen and back.
  Show which screen a preview uses. With a maximized window, compare the
  actual widget bounds against the preview on both displays.
  No card may strand its controls off-screen or cover a reserved bar.

### 4. Make daily use dependable

- [ ] Reproduce the top error paths by build and operation. Start with local
  diagnostics and regression tests. Keep report data anonymous and bounded.
- [x] Sample the idle review and repeat entering and leaving Compare.
- [ ] On the same machine, compare 0.9.0 and the candidate for cold launch,
  idle CPU and memory on real hardware, first preview, theme switches and
  Activity Island expansion. Record the hardware, renderer and raw samples.
  Investigate regressions and check that idle previews have no frame timer.
- [x] Use the keyboard alone for setup, Compare, Apply, retry, Undo and
  return to Home. Verify focus return, reduced motion and light and dark
  colors. Exercise screen reader actions on a private accessibility bus.
- [ ] Check large type, audible speech and keyboard navigation on a physical
  desktop. Include first-time users before calling this flow easy to use.

<details>
<summary>Initial measurements and profiling notes from 17 December</summary>

## Initial measurements, 17 December

The 17 December development build passed 2,658 optimized Rust tests
with 41 ignored by default. Three of those rendering and responsiveness
checks passed when run explicitly. The 12 Islands core tests, 427 Python
tests and 97 reporting tests passed as well. Eighteen Python tests were
skipped. The desktop entry and AppStream metadata validated locally.

These are local checks on a Ryzen 5 5600H using nested COSMIC and llvmpipe
at 1280 × 800. A build was running concurrently. Treat these short samples
as a baseline for detecting large regressions. They cannot establish a
performance improvement, power use or GPU memory costs.

| Stationary Settings view | Duration | CPU as a share of one core | Resident memory at end |
| --- | ---: | ---: | ---: |
| 0.9.0 Review | 30 s | 2.0% | 313 MiB |
| Candidate Review | 30 s | 1.9% | 322 MiB |
| Candidate Compare, maximized | 30 s | 2.2% | 375 MiB |

Ten trips between maximized Review and Compare left the saved preferences
unchanged. Resident memory ranged from 373 to 375 MiB with Compare open
and 361 to 367 MiB back on Review. Check the retained memory on hardware.
Do not compare the maximized and smaller windows as equal workloads.

For a compatibility check, we saved a 0.9.0 setup at Review with sign-in,
usage sharing and the edge handle turned off. We resumed it in the candidate,
opened Compare, dragged the divider and closed Settings. Reopening 0.9.0
gave the same Review image, pixel for pixel. The draft, app settings and
23 COSMIC files were byte-for-byte unchanged. This covers a saved draft.
The package upgrade and rollback checks below are still required.

With the user service manager unavailable, both Apply and Undo offered
**Try again**. We then simulated service recovery in a separate session. The
first retry started widgets with sign-in still off. The second restored the
original stopped state. Neither retry rewrote the draft, layout or bar files.
Undo itself restored the 23 COSMIC files exactly. In the fresh profile it
left an empty `edge_menu` object in the app configuration. This has the
same default behavior as an absent object.

We also exercised 11 display states in a separate headless Sway session.
Clock and Calendar started on a 150% display, Weather and System on a 100%
display. Removing either screen temporarily moved the affected widgets to
the other screen. When Weather was set to hide on disconnect, only Weather
disappeared. We tested 150% and 175% together, and all four widgets on a
single 200% display. The saved preferences stayed unchanged. Reconnecting
and restoring the original scales returned every card to its exact rectangle.

### Where to profile next

We ran the Settings rendering probe five times at 1280 × 800. Each number
is the median of five runs, with 30 scroll, draw and pixel readback cycles
per run, divided by 30. Both renderers used the CPU. The WGPU backend used
Vulkan on Mesa's software driver. The Rust tests were running concurrently.

| Page | Tiny Skia, ms per cycle | WGPU, ms per cycle |
| --- | ---: | ---: |
| General | 14.8 | 8.8 |
| Themes | 25.4 | 20.1 |
| Dock | 21.7 | 33.0 |

Profile the Dock on a physical GPU and Themes on a software renderer first.
Measure presentation separately from pixel readback and compare the cost of
the live preview with the controls. This probe cannot tell us the frame rate
people see. To repeat one run, use the optimized test binary.

```sh
cargo test --release --locked -- settings::wizard_tests::rendering_probe --ignored --nocapture
```

</details>

<details>
<summary>Manual steps for preview, display changes and recovery</summary>

## How to check this increment

1. In a fresh profile, choose Halcyon and match its layout. Open Preview
   on the theme, bars, widgets and review steps. At the minimum window size,
   verify the title, three modes and Back are reachable. Compare, resize
   and exit. Check the same choices are still selected. Change themes
   quickly and verify the previous picture never replaces the new one.
2. On Home, preview Racing Orange, compare and toggle the sample windows.
   In Appearance, leave Wallpaper out of the plan. Both sides should keep
   the same wallpaper. Escape should return focus to the expand button.
   Applying and undoing remain separate actions in the review.
3. Launch with four widgets on a 1920 × 1080 virtual output at 150%.
   The widget service should report 1280 × 720 usable pixels with no
   reserved bars. Change the scale through 100%, 125%, 150%, 175%, 200%
   and back to 150%. Check both the windows and the saved preferences.
4. At 200%, open Arrange from the Calendar menu. Move Calendar, then
   cancel. Check the four cards return and the saved settings are unchanged.
   Repeat and choose Done. Only Calendar's position should change. Check
   the buttons on the uppermost cards and the lower resize handles with
   and without a selection.
5. With snapping enabled, widen Calendar, shorten it, then undo twice.
   At each step check the height stored on disk. In this fixture Calendar
   is 305 pixels high on the larger screen and 275 on the smaller one.
   After Undo and Done the stored height should be 305 again. Switching
   back to 150% should restore the original positions and sizes.
6. In a disposable session, make the widget service unavailable. Apply a
   theme. Check the saved layout, the error and **Try again** at 820 × 600.
   Expand **Details** and verify the button stays put. Restore the service,
   retry and check the setup receipt has the same ID. Repeat for Undo.
   Confirm an inactive Islands host still has its own next action.

The tests under `expanded_preview_`, `settings::view::inspect`,
`fractional_strip_thickness`, `stale_strip_sizes`, `side_stacks_`,
`arrange_toolbars_`, `settings::wizard::service` and
`ending_retries_only_widget_service` exercise these paths.

</details>

## Release decision

**Keep V1 in review.** The [0.9.9 checks](releases/0.9.9-acceptance.md)
cover the packages and private desktops. For V1, check trackpad input,
suspend and resume, physical mixed-scale displays and GPU behavior.
Test with an authorized private GitHub account and listen to screen reader
output. Observe first-time users going through setup.

Repeat the [package matrix](releases/0.9.9-acceptance.md#installation-and-upgrades)
on the V1 candidate. Include upgrades from 0.9.9, switching panels on a
physical desktop and recovery after a failed apply. Attach screenshots,
test logs and known limits. Block release on lost settings, inaccessible
controls, unrecoverable panel switches or a reproducible crash in these flows.
