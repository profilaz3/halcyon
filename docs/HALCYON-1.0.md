# Halcyon V1 release tracker

Someone should be able to try a desktop, make it theirs and get back to it
after an update or a change of monitor. The other test is daily use. Can
someone glance at an activity, act on it and get back to work without
losing their place?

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

| ID | Goal and acceptance check | Status |
| --- | --- | --- |
| 00 | Reclaim disk space before building. Record initial and final free space and repeat the check between features. | Initial cleanup done |
| 01 | **Activity Island**. Keep a quiet glance in the panel. Hover for a forgiving peek, click for a roomy view that stays open. Fit content to the display, keep controls steady as the view grows, and return home in one step. Test diagonal pointer travel, interrupted animations, keyboard, reduced motion and both panel hosts. | In progress |
| 02 | **Widget stacks**. Drop one widget onto another to share a slot. Show a position indicator, cycle by wheel or keyboard and separate without losing settings. Optional automatic selection can surface Music when playback starts. Manual choices win. | In progress |
| 03 | **Live Activities**. Discover real progress from existing notifications, launcher signals, transfers and suitable local sources. Deduplicate, show running, finished and failed work, link back where possible and respect privacy. No required developer integration or new public API. | In progress |
| 04 | **Dock**. Give grouped windows a usable chooser with previews where available, keyboard switching, relevant actions, transfer progress and theme-aware running marks. Magnification follows the pointer smoothly and settles at idle. | In progress |
| 05 | **Audio Mixer**. Control app volumes, mute, microphone and output from one card. Handle unplugging, inactive streams and unavailable audio without moving the wrong slider. | In progress |
| 06 | **Storage**. Show mounted disks, free space and large folders on demand. Let people inspect candidates safely before any cleanup. Never scan continuously or remove personal data automatically. | In progress |
| 07 | **GitHub**. A separate widget for contributions, repositories, pull requests and checks. Make the next action obvious. Handle offline, rate limits and private access. Keep Projects and its local editor, terminal and resume actions until a replacement preserves those workflows and old setups. | In progress |
| 08 | **Network**. Show upload and download history, interface and connection quality. Make any active latency probe explicit. Label gaps and the period covered by traffic totals. | In progress |
| 09 | **Clipboard**. Opt-in, local recent text, links and images with copy, remove, pause and clear. Exclude sensitive formats, bound retention and hide previews while locked. Explain unsupported sessions. | In progress |
| 10 | **Countdown**. Choose a dated event, see remaining time and a clear ending. Handle local dates, time changes and editing. Avoid a per-second timer for distant dates. | In progress |
| 11 | **Habits**. Check off today's small list, see a readable streak and undo a mistaken tap. Keep history local and handle midnight and missed days. | In progress |
| 12 | **Living themes**. Extend existing album light, glass and schedules with optional wallpaper accents, evening warmth, subtle pointer highlights and coordinated displays. Preserve contrast, manual choices and a quiet idle desktop. | Planned |
| 13 | **Workspace identities**. Associate a layout and look with a workspace. Switch without overwriting the previous setup, recover on reconnect and provide a simple off switch. Test Work, Personal and a widget-free Gaming space. | In progress |
| 14 | **Release check**. Repeat setup, recovery and upgrade checks below. Verify hidden widgets stop work, accessibility, performance, compatibility and package builds. Record outstanding issues before recommending release. | Planned |

World Clock and Photo Frame are out of scope. Do not replace saved Projects
widgets or require anyone to install a Halcyon integration for progress.

## Decisions and evidence

- **00, 19 December.** Free space rose from 2.10 GB to 29.54 GB (decimal).
  Removed old Go compiler and lint caches, cached installers, stale Halcyon
  targets and 97 local release build artifacts. Kept test evidence, the 0.9
  installer for comparison and one shared Rust target. Other projects,
  application data and unrelated worktrees remain untouched.

- **01–04.** Both Island hosts passed the initial pointer and click
  checks in an isolated COSMIC session. A fixed popup surface resolved a
  resize crash. Both passed 15 rapid navigation cycles with no replacements
  or idle animation frames. Stacks kept a single surface
  through keyboard and wheel changes. Arrange, Done and Unstack restored
  independent cards. The Dock chooser passed 16 hover and click cycles
  and window switching on both hosts.
- **05–11.** All seven cards start off. See [local data decisions](adr/0022-personal-widgets.md).
  Native renders cover 21 card sizes and the first round of control and
  failure checks passed. Slider keys now follow stream identity. Seven-day
  rows fit the standard Habits card. Setup fits every standalone widget on the
  desktop. A separate read-only check found mounted disks, sound streams,
  network readings and a public repository. Still check settings, privacy,
  stale responses, appearance and recovery before review.
- **Existing setups.** Add optional features with conservative defaults.
  Store personal selections locally and keep secrets, private content and
  machine-specific state out of shared themes. Reusing a widget's identity
  for another purpose would break saved layouts. Test old and partial files.
- **Baseline.** The built-in System monitor and new builder designs group
  CPU, Memory, Disk and GPU above Network and Uptime. Existing orders remain
  intact. See `22d046a67` and the setup work below.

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

## Delivery order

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
- [ ] Review all starter themes with and without a running music player,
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
  Activity island expansion. Record the hardware, renderer and raw samples.
  Investigate regressions and check that idle previews have no frame timer.
- [ ] Follow a keyboard-only path through setup, desktop changes and recovery.
  Check focus return, reduced motion, light and dark colors, large type and a
  screen reader. Include first-time users in validation before claiming that
  a flow is easy to understand.

## Initial measurements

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

## Release decision

Repeat the [0.9.0 package matrix](releases/0.9.0-acceptance.md) from a clean
install and an existing personalized desktop. Include upgrades from 0.8.5
and 0.9.0, real sign-out and sign-in, physical mixed-scale outputs and a
failed apply followed by recovery. Attach screenshots, test logs and known
limits to the candidate. Block release on lost settings, inaccessible
controls, unrecoverable panel switches or a reproducible crash in these flows.
